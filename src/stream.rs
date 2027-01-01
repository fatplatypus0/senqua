//! Streaming doors for one video, in the documented anonymous order, plus the
//! ffmpeg | aplay pipeline lifecycle. Nothing here touches browser cookies.
//!
//! Door order (constants verified against yt-dlp master, `_base.py`):
//! 1. Own innertube `player` POST as the VISIONOS client (client name 101),
//!    re-sending the `responseContext.visitorData` the server returns as
//!    `X-Goog-Visitor-Id` on a second pass (yt-dlp's visitor bootstrap flow).
//! 2. yt-dlp pinned to `youtube:player_client=visionos`.
//! 3. yt-dlp's own default client chain (including the m3u8 audio fallback).
//!
//! A door that refuses falls through to the next; `None` means every door
//! refused. `--ignore-config` is always passed so a local config can never add
//! cookies. Regional walls are not bypassed.
use serde::Deserialize;
use std::process::{Child, Command, Stdio};

const CLIENT_NAME_NUM: &str = "101";
const CLIENT_VERSION: &str = "1.02";
const DEVICE_MAKE: &str = "Apple";
const DEVICE_MODEL: &str = "RealityDevice17,1";
const OS_NAME: &str = "visionOS";
const OS_VERSION: &str = "26.5.23O471";
const USER_AGENT: &str = "Mozilla/5.0 (Macintosh; Intel Mac OS X 15_7_3) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/26.0 Safari/605.1.15";

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct PlayerResp {
    playability_status: Option<PlayStatus>,
    streaming_data: Option<StreamingData>,
    response_context: Option<ResponseContext>,
}

#[derive(Deserialize)]
struct PlayStatus {
    status: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct StreamingData {
    adaptive_formats: Option<Vec<Format>>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Format {
    url: Option<String>,
    mime_type: Option<String>,
    bitrate: Option<u64>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ResponseContext {
    visitor_data: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Video {
    url: Option<String>,
    /// yt-dlp emits this key with an underscore.
    #[serde(rename = "manifest_url")]
    manifest_url: Option<String>,
}

/// The innertube request body for the VISIONOS client.
fn innertube_body(video_id: &str) -> String {
    format!(
        r#"{{"context":{{"client":{{"clientName":"VISIONOS","clientVersion":"{CLIENT_VERSION}","deviceMake":"{DEVICE_MAKE}","deviceModel":"{DEVICE_MODEL}","userAgent":"{USER_AGENT}","osName":"{OS_NAME}","osVersion":"{OS_VERSION}"}}}},"videoId":"{video_id}","contentCheckOk":true,"racyCheckOk":true}}"#
    )
}

fn player_post(agent: &ureq::Agent, body: &str, visitor: Option<&str>) -> Option<PlayerResp> {
    let mut req = agent
        .post("https://www.youtube.com/youtubei/v1/player?prettyPrint=false")
        .set("Content-Type", "application/json")
        .set("User-Agent", USER_AGENT)
        .set("X-YouTube-Client-Name", CLIENT_NAME_NUM)
        .set("X-YouTube-Client-Version", CLIENT_VERSION)
        .set("Origin", "https://www.youtube.com");
    if let Some(v) = visitor {
        req = req.set("X-Goog-Visitor-Id", v);
    }
    let resp = match req.send_string(body) {
        Ok(r) => r,
        Err(_) => return None,
    };
    match resp.into_json::<PlayerResp>() {
        Ok(v) => Some(v),
        Err(_) => None,
    }
}

/// Highest-bitrate audio-only url from `adaptiveFormats`; `None` when the
/// player response is not playable or has no direct audio url.
fn extract_audio(r: &PlayerResp) -> Option<String> {
    let ok = r
        .playability_status
        .as_ref()?
        .status
        .as_deref()?
        == "OK";
    if !ok {
        return None;
    }
    let fmts = r
        .streaming_data
        .as_ref()?
        .adaptive_formats
        .as_ref()?;
    let mut best_url = String::new();
    let mut best_br = 0u64;
    for f in fmts {
        let is_audio = f
            .mime_type
            .as_deref()
            .map(|m| m.starts_with("audio/"))
            .unwrap_or(false);
        let br = f.bitrate.unwrap_or(0);
        if is_audio {
            if let Some(u) = &f.url {
                if br > best_br {
                    best_br = br;
                    best_url = u.clone();
                }
            }
        }
    }
    if best_url.is_empty() {
        None
    } else {
        Some(best_url)
    }
}

/// Door 1: our own innertube `player` POST as the anonymous VISIONOS client.
/// The visitor id is fetched from the server's own first response
/// (`responseContext.visitorData`) and lives in memory only; no cookies ever.
pub(crate) fn innertube_url(agent: &ureq::Agent, video_id: &str) -> Option<String> {
    let body = innertube_body(video_id);
    let first = player_post(agent, &body, None)?;
    if let Some(u) = extract_audio(&first) {
        return Some(u);
    }
    let visitor = first.response_context?.visitor_data?;
    if visitor.is_empty() {
        return None;
    }
    let second = player_post(agent, &body, Some(&visitor))?;
    extract_audio(&second)
}

/// Doors 2 and 3: yt-dlp resolves the watch page, first pinned to its
/// visionos client (which also skips the ~5 s ad wait), then with yt-dlp's
/// own default client chain including the m3u8 audio fallback.
pub(crate) fn ytdlp_url(video_id: &str, visionos: bool) -> Option<String> {
    let mut cmd = Command::new("yt-dlp");
    cmd.arg("--ignore-config").arg("--no-playlist").arg("-j");
    if visionos {
        cmd.arg("--extractor-args")
            .arg("youtube:player_client=visionos");
    }
    cmd.arg(format!("https://www.youtube.com/watch?v={video_id}"));
    let out = cmd.output().ok()?;
    if !out.status.success() {
        return None;
    }
    let v: Video =
        serde_json::from_str(String::from_utf8_lossy(&out.stdout).trim()).ok()?;
    v.url.or(v.manifest_url)
}

/// The full anonymous chain in documented order.
pub(crate) fn resolve(agent: &ureq::Agent, video_id: &str) -> Option<String> {
    if let Some(u) = innertube_url(agent, video_id) {
        return Some(u);
    }
    if let Some(u) = ytdlp_url(video_id, true) {
        return Some(u);
    }
    ytdlp_url(video_id, false)
}

/// Process ids of the running pipeline, kept by the watcher for signalling.
pub(crate) struct Pids {
    pub ffmpeg: i32,
    pub aplay: i32,
}

/// Starts `ffmpeg -i URL | aplay` directly (no shell, no quoting hazards) and
/// returns the pids plus the children, which the monitor thread owns.
pub(crate) fn spawn_pipeline(
    url: &str,
    seek_s: u64,
    volume: u64,
) -> std::io::Result<(Pids, Child, Child)> {
    let mut ff = Command::new("ffmpeg")
        .arg("-nostdin")
        .arg("-hide_banner")
        .arg("-loglevel")
        .arg("error")
        .arg("-ss")
        .arg(seek_s.to_string())
        .arg("-i")
        .arg(url)
        .arg("-vn")
        .arg("-af")
        .arg(format!("volume={}", gain_str(volume)))
        .arg("-f")
        .arg("s16le")
        .arg("-ar")
        .arg("44100")
        .arg("-ac")
        .arg("2")
        .arg("pipe:1")
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()?;
    let ff_out = ff
        .stdout
        .take()
        .ok_or_else(|| std::io::Error::other("ffmpeg stdout not captured"))?;
    let ap = Command::new("aplay")
        .arg("-q")
        .arg("-t")
        .arg("raw")
        .arg("-f")
        .arg("S16_LE")
        .arg("-r")
        .arg("44100")
        .arg("-c")
        .arg("2")
        .stdin(Stdio::from(ff_out))
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()?;
    let pids = Pids {
        ffmpeg: ff.id() as i32,
        aplay: ap.id() as i32,
    };
    Ok((pids, ff, ap))
}

fn kill(pid: i32, sig: i32) {
    unsafe {
        libc::kill(pid, sig);
    }
}

/// Freezes the pipeline: no gap, no rebuffer.
pub(crate) fn pause_pipeline(pids: &Pids) {
    kill(pids.ffmpeg, libc::SIGSTOP);
    kill(pids.aplay, libc::SIGSTOP);
}

/// Unfreezes it again.
pub(crate) fn resume_pipeline(pids: &Pids) {
    kill(pids.ffmpeg, libc::SIGCONT);
    kill(pids.aplay, libc::SIGCONT);
}

/// Terminates the pipeline: TERM, a grace beat, then KILL for stragglers.
pub(crate) fn stop_pids(pids: &Pids) {
    kill(pids.ffmpeg, libc::SIGTERM);
    kill(pids.aplay, libc::SIGTERM);
    std::thread::sleep(std::time::Duration::from_millis(200));
    kill(pids.ffmpeg, libc::SIGKILL);
    kill(pids.aplay, libc::SIGKILL);
}

/// ffmpeg volume-filter gain for a 0..100 percent.
pub(crate) fn gain_str(v: u64) -> String {
    format!("{}.{:02}", v / 100, v % 100)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn body_is_valid_json_with_the_visionos_client() {
        let body = innertube_body("abc123");
        let v: serde_json::Value = serde_json::from_str(&body).unwrap();
        assert_eq!(v["videoId"], "abc123");
        assert_eq!(v["context"]["client"]["clientName"], "VISIONOS");
        assert_eq!(v["context"]["client"]["clientVersion"], "1.02");
        assert_eq!(v["context"]["client"]["deviceModel"], "RealityDevice17,1");
        assert_eq!(v["context"]["client"]["osName"], "visionOS");
        assert_eq!(v["contentCheckOk"], true);
    }

    #[test]
    fn picks_the_highest_bitrate_audio_url() {
        let json = r#"{"playabilityStatus":{"status":"OK"},"streamingData":{"adaptiveFormats":[{"url":"v1","mimeType":"video/mp4","bitrate":900},{"mimeType":"audio/webm","bitrate":160},{"url":"a1","mimeType":"audio/webm; codecs=\"opus\"","bitrate":160},{"url":"a2","mimeType":"audio/mp4","bitrate":129},{"url":"a3","mimeType":"audio/mp4","bitrate":320}]}}"#;
        let r: PlayerResp = serde_json::from_str(json).unwrap();
        assert_eq!(extract_audio(&r).as_deref(), Some("a3"));
    }

    #[test]
    fn refuses_when_not_playable() {
        let json = r#"{"playabilityStatus":{"status":"LOGIN_REQUIRED"},"streamingData":{"adaptiveFormats":[{"url":"a1","mimeType":"audio/mp4","bitrate":320}]}}"#;
        let r: PlayerResp = serde_json::from_str(json).unwrap();
        assert_eq!(extract_audio(&r), None);
    }

    #[test]
    fn refuses_without_a_direct_url() {
        let json = r#"{"playabilityStatus":{"status":"OK"},"streamingData":{"adaptiveFormats":[{"mimeType":"audio/webm","bitrate":160}]}}"#;
        let r: PlayerResp = serde_json::from_str(json).unwrap();
        assert_eq!(extract_audio(&r), None);
    }

    #[test]
    fn gain_strings_are_ffmpeg_safe() {
        assert_eq!(gain_str(100), "1.00");
        assert_eq!(gain_str(80), "0.80");
        assert_eq!(gain_str(7), "0.07");
        assert_eq!(gain_str(0), "0.00");
    }

    #[test]
    fn yt_dlp_video_keys_are_parsed() {
        let v: Video = serde_json::from_str(r#"{"url":"u1"}"#).unwrap();
        assert_eq!(v.url.as_deref(), Some("u1"));
        let v2: Video = serde_json::from_str(r#"{"manifest_url":"m1"}"#).unwrap();
        assert_eq!(v2.manifest_url.as_deref(), Some("m1"));
        let v3: Video = serde_json::from_str(r#"{}"#).unwrap();
        assert_eq!(v3.url, None);
        assert_eq!(v3.manifest_url, None);
    }
}
