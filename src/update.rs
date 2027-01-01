//! Self-updates: senqua checks GitHub Releases anonymously for a newer
//! version, downloads the matching asset plus `SHA256SUMS.txt`, verifies the
//! checksum with coreutils' `sha256sum`, then installs it:
//!
//! - `.deb`-installed apps (`/usr/bin|/usr/local/bin/senqua`): downloads the
//!   new `.deb` and runs `pkexec apt-get install -y <deb>` — a polkit password
//!   dialog appears, exactly like a GUI updater.
//! - Raw binaries: replaces the running executable (copy to `<name>.new` +
//!   rename, since writing a running file would be ETXTBSY), falling back to
//!   `pkexec install` when the location is not writable.
//!
//! One checker thread: checks at startup, every [`POLL_SECS`], or on demand;
//! a dropped command channel ends it (and process exit would anyway).
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, Sender};
use std::time::Duration;

use serde::Deserialize;

const LATEST_URL: &str = "https://api.github.com/repos/fatplatypus0/senqua/releases/latest";
/// Check at startup and this often afterwards, so a merged release lands
/// within minutes (12 req/h, far under GitHub's anonymous 60/h limit).
const POLL_SECS: u64 = 300;
const DL_AGENT_SECS: u64 = 60;

/// What the UI asks the checker to do. (Periodic checks happen on the
/// thread's own timeout; only installs are commanded.)
pub enum Cmd {
    /// Download, verify and install this release, then relaunch.
    Apply(Release),
}

/// What the checker reports back.
pub enum Event {
    Available(Release),
    UpToDate,
    Progress(String),
    Installed,
    Failed(String),
}

/// UI-side mirror of the updater state.
#[derive(Default)]
pub struct UiState {
    pub available: Option<Release>,
    pub status: Option<String>,
    pub busy: bool,
}

/// A release worth installing: `version` without the leading `v`, assets as
/// `(name, browser_download_url)` pairs.
#[derive(Debug, Clone, PartialEq)]
pub struct Release {
    pub version: String,
    pub assets: Vec<(String, String)>,
}

#[derive(Deserialize)]
struct Latest {
    tag_name: String,
    assets: Vec<LatestAsset>,
}

#[derive(Deserialize)]
struct LatestAsset {
    name: String,
    browser_download_url: String,
}

/// Parses `v0.10.3` / `0.10.3` into three numbers.
pub fn parse_version(tag: &str) -> Option<(u64, u64, u64)> {
    let t = tag.trim().trim_start_matches('v');
    let mut it = t.split('.');
    let major = it.next()?.trim().parse().ok()?;
    let minor = it.next()?.trim().parse().ok()?;
    let patch = it.next()?.trim().parse().ok()?;
    Some((major, minor, patch))
}

/// True when `remote` is strictly newer than `current`.
pub fn is_newer(current: &str, remote: &str) -> bool {
    match (parse_version(current), parse_version(remote)) {
        (Some(c), Some(r)) => r > c,
        _ => false,
    }
}

/// Finds an asset by exact file name.
pub fn pick_asset(rel: &Release, name: &str) -> Option<(String, String)> {
    rel.assets
        .iter()
        .find(|(n, _)| n == name)
        .cloned()
}

fn agent() -> ureq::Agent {
    ureq::AgentBuilder::new()
        .timeout_read(Duration::from_secs(DL_AGENT_SECS))
        .timeout_write(Duration::from_secs(DL_AGENT_SECS))
        .build()
}

/// Asks GitHub (anonymously) for the latest release; `Some` when it is newer
/// than the running version.
pub fn check(a: &ureq::Agent) -> Result<Option<Release>, String> {
    let latest: Latest = a
        .get(LATEST_URL)
        .set("User-Agent", concat!("senqua/", env!("CARGO_PKG_VERSION")))
        .set("Accept", "application/vnd.github+json")
        .call()
        .map_err(|e| e.to_string())?
        .into_json()
        .map_err(|e| e.to_string())?;
    let version = latest.tag_name.trim().trim_start_matches('v').to_string();
    let rel = Release {
        version: version.clone(),
        assets: latest
            .assets
            .into_iter()
            .map(|asr| (asr.name, asr.browser_download_url))
            .collect(),
    };
    if is_newer(env!("CARGO_PKG_VERSION"), &version) {
        Ok(Some(rel))
    } else {
        Ok(None)
    }
}

fn update_dir() -> Result<PathBuf, String> {
    let base = std::env::var("XDG_DATA_HOME")
        .ok()
        .filter(|s| !s.is_empty())
        .map(PathBuf::from)
        .or_else(|| {
            std::env::var("HOME")
                .ok()
                .map(|h| PathBuf::from(h).join(".local/share"))
        })
        .ok_or_else(|| "no HOME or XDG_DATA_HOME".to_string())?;
    let dir = base.join("senqua").join("update");
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    Ok(dir)
}

/// Streams an asset to a file (12 MB class — no slurping).
fn download(a: &ureq::Agent, url: &str, dest: &PathBuf) -> Result<(), String> {
    let mut reader = a
        .get(url)
        .set("User-Agent", concat!("senqua/", env!("CARGO_PKG_VERSION")))
        .call()
        .map_err(|e| e.to_string())?
        .into_reader();
    let mut f = std::fs::File::create(dest).map_err(|e| e.to_string())?;
    std::io::copy(&mut reader, &mut f).map_err(|e| e.to_string())?;
    Ok(())
}

/// `sha256sum --check --strict --ignore-missing` against SHA256SUMS.txt.
fn verify(dir: &PathBuf) -> Result<(), String> {
    let out = std::process::Command::new("sha256sum")
        .args(["--check", "--strict", "--ignore-missing", "SHA256SUMS.txt"])
        .current_dir(dir)
        .output()
        .map_err(|e| e.to_string())?;
    if out.status.success() {
        Ok(())
    } else {
        Err(format!(
            "checksum mismatch: {}",
            String::from_utf8_lossy(&out.stderr).trim()
        ))
    }
}

/// True when the running executable lives where a .deb would have put it.
fn deb_install() -> bool {
    let exe = match std::env::current_exe() {
        Ok(e) => e,
        Err(_) => return false,
    };
    exe.starts_with("/usr/bin") || exe.starts_with("/usr/local/bin")
}

/// Downloads + verifies + installs `rel`, reporting progress. Returns after
/// the install step; the app relaunches itself.
pub fn apply(a: &ureq::Agent, rel: &Release, tx: &Sender<Event>) -> Result<(), String> {
    let dir = update_dir()?;
    let (asset_name, is_deb) = if deb_install() {
        (
            format!("senqua_{}_amd64.deb", rel.version),
            true,
        )
    } else {
        ("senqua-linux-x86_64".to_string(), false)
    };
    let (name, url) = pick_asset(rel, &asset_name)
        .ok_or_else(|| format!("release has no {asset_name} asset"))?;
    let sums = pick_asset(rel, "SHA256SUMS.txt")
        .ok_or_else(|| "release has no SHA256SUMS.txt asset".to_string())?;

    tx.send(Event::Progress(format!("downloading {name}…")))
        .ok();
    let file = dir.join(&name);
    download(a, &url, &file)?;
    let sums_path = dir.join("SHA256SUMS.txt");
    download(a, &sums.1, &sums_path)?;

    tx.send(Event::Progress("verifying checksum…".to_string()))
        .ok();
    verify(&dir)?;

    if is_deb {
        tx.send(Event::Progress(
            "installing — enter your password in the dialog…".to_string(),
        ))
        .ok();
        let out = std::process::Command::new("pkexec")
            .args(["apt-get", "install", "-y"])
            .arg(&file)
            .output()
            .map_err(|e| format!("pkexec: {e}"))?;
        if !out.status.success() {
            return Err(format!(
                "apt-get: {}",
                String::from_utf8_lossy(&out.stderr).trim()
            ));
        }
    } else {
        tx.send(Event::Progress("installing…".to_string())).ok();
        let target = std::env::current_exe().map_err(|e| e.to_string())?;
        let staged = target.with_extension("new");
        std::fs::copy(&file, &staged).map_err(|e| e.to_string())?;
        if std::fs::rename(&staged, &target).is_err() {
            let out = std::process::Command::new("pkexec")
                .args(["install", "-m755"])
                .arg(&file)
                .arg(&target)
                .output()
                .map_err(|e| format!("pkexec: {e}"))?;
            if !out.status.success() {
                return Err(format!(
                    "install: {}",
                    String::from_utf8_lossy(&out.stderr).trim()
                ));
            }
        }
        let _ = std::fs::remove_file(&file);
    }
    let _ = std::fs::remove_file(&sums_path);
    Ok(())
}

/// The checker thread: startup check, then poll / commands forever.
pub fn spawn(rx_cmd: Receiver<Cmd>, tx_evt: Sender<Event>) {
    let a = agent();
    std::thread::Builder::new()
        .name("senqua-update".to_string())
        .spawn(move || {
            loop {
                match rx_cmd.recv_timeout(Duration::from_secs(POLL_SECS)) {
                    Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => return,
                    Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {
                        // Periodic check: announce a newer release; stay
                        // quiet about "up to date" flukes and offline errors.
                        match check(&a) {
                            Ok(Some(rel)) => {
                                tx_evt.send(Event::Available(rel)).ok();
                            }
                            Ok(None) => {
                                tx_evt.send(Event::UpToDate).ok();
                            }
                            Err(_) => {}
                        }
                    }
                    Ok(Cmd::Apply(rel)) => {
                        match apply(&a, &rel, &tx_evt) {
                            Ok(()) => {
                                tx_evt.send(Event::Installed).ok();
                            }
                            Err(e) => {
                                tx_evt.send(Event::Failed(e)).ok();
                            }
                        }
                    }
                }
            }
        })
        .ok();
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rel(version: &str, assets: &[(&str, &str)]) -> Release {
        Release {
            version: version.to_string(),
            assets: assets
                .iter()
                .map(|(n, u)| (n.to_string(), u.to_string()))
                .collect(),
        }
    }

    #[test]
    fn versions_compare_numerically() {
        assert!(is_newer("0.4.0", "0.5.0"));
        assert!(is_newer("0.4.0", "0.4.1"));
        assert!(is_newer("0.9.9", "1.0.0"));
        assert!(!is_newer("0.4.0", "0.4.0"));
        assert!(!is_newer("0.4.1", "0.4.0"));
        assert!(!is_newer("1.0.0", "0.9.9"));
        assert!(parse_version("v1.2.3").unwrap() == (1, 2, 3));
        assert_eq!(parse_version("not-a-version"), None);
    }

    #[test]
    fn assets_are_picked_by_name() {
        let r = rel(
            "0.4.1",
            &[
                ("senqua-linux-x86_64", "u1"),
                ("senqua_0.4.1_amd64.deb", "u2"),
                ("SHA256SUMS.txt", "u3"),
            ],
        );
        assert_eq!(
            pick_asset(&r, "senqua_0.4.1_amd64.deb").unwrap().1,
            "u2"
        );
        assert_eq!(pick_asset(&r, "SHA256SUMS.txt").unwrap().1, "u3");
        assert_eq!(pick_asset(&r, "senqua_9.9.9_amd64.deb"), None);
    }
}
