//! Search via yt-dlp: anonymous, no cookies, no config file. One flat JSON
//! line per hit from `ytsearchN:`.
use serde::Deserialize;

use crate::state::Track;
use crate::util::stderr_tail;

/// One flat playlist entry from `yt-dlp -j --flat-playlist`. Unknown fields are
/// ignored; absent optional fields become `None`.
#[derive(Deserialize)]
struct FlatEntry {
    id: String,
    title: String,
    uploader: Option<String>,
    duration: Option<u64>,
}

/// How many results an in-app search loads.
pub const SEARCH_COUNT: u64 = 25;

/// Search YouTube for up to `n` songs.
pub fn find(query: &str, n: u64) -> std::io::Result<Vec<Track>> {
    let out = std::process::Command::new("yt-dlp")
        .arg("--ignore-config")
        .arg("--flat-playlist")
        .arg("-j")
        .arg("-I")
        .arg(format!("1:{n}"))
        .arg(format!("ytsearch{n}:{query}"))
        .output()?;
    if !out.status.success() {
        return Err(std::io::Error::other(format!(
            "yt-dlp search failed: {}",
            stderr_tail(&out.stderr)
        )));
    }
    Ok(parse_tracks(&String::from_utf8_lossy(&out.stdout)))
}

/// Parses flat JSON lines; junk lines are skipped, missing fields default.
pub fn parse_tracks(text: &str) -> Vec<Track> {
    let mut out = Vec::new();
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        if let Ok(e) = serde_json::from_str::<FlatEntry>(line) {
            out.push(Track {
                id: e.id,
                title: e.title,
                uploader: e.uploader.unwrap_or_default(),
                seconds: e.duration.unwrap_or(0),
            });
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_flat_entries_and_skips_junk() {
        let text = "{\"id\":\"a1\",\"title\":\"Song One\",\"duration\":200,\"uploader\":\"U1\"}\nnot json\n{\"id\":\"a2\",\"title\":\"Song Two\"}\n\n";
        let ts = parse_tracks(text);
        assert_eq!(ts.len(), 2);
        assert_eq!(ts[0].id, "a1");
        assert_eq!(ts[0].seconds, 200);
        assert_eq!(ts[0].uploader, "U1");
        assert_eq!(ts[1].title, "Song Two");
        assert_eq!(ts[1].uploader, "");
        assert_eq!(ts[1].seconds, 0);
    }
}
