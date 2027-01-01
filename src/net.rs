//! The net worker thread: lyrics (LRCLIB), cover art (yt-dlp thumbnail CDN)
//! and search (yt-dlp subprocess). Everything network-y except stream
//! resolution lives here; playback processes belong to the watcher thread.
use std::io::Read;
use std::sync::mpsc::{Receiver, Sender};
use std::thread::JoinHandle;

use serde::Deserialize;

use crate::art;
use crate::lyrics::{self, Lyrics};
use crate::search;
use crate::state::Track;

const API: &str = "https://lrclib.net";
const CLIENT: &str = "senqua/0.3 (github.com/fatplatypus0/senqua)";

/// Requests for the net worker.
pub enum Job {
    /// In-app search via yt-dlp.
    Search { query: String },
    /// Lyrics for the track `gen` started.
    Lyrics {
        gen: u64,
        id: String,
        title: String,
        uploader: String,
        seconds: u64,
    },
    /// Cover art for a video id; `big` = the player's 720p cover,
    /// otherwise the 320x180 card thumb.
    Cover { id: String, big: bool },
}

/// Results from the net worker.
pub enum Update {
    Results {
        query: String,
        result: Result<Vec<Track>, String>,
    },
    Lyrics {
        gen: u64,
        id: String,
        lyrics: Option<Lyrics>,
    },
    Cover {
        id: String,
        big: bool,
        image: Option<egui::ColorImage>,
    },
}

/// One LRCLIB record. The service serialises camelCase
/// (`plainLyrics`, `syncedLyrics`) — verified from its server source.
#[derive(Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct LrcRecord {
    pub plain_lyrics: Option<String>,
    pub synced_lyrics: Option<String>,
    pub duration: Option<f64>,
}

/// Spawns the net worker; it exits when the job channel closes.
pub fn spawn(rx: Receiver<Job>, tx: Sender<Update>, agent: ureq::Agent) -> JoinHandle<()> {
    std::thread::spawn(move || {
        while let Ok(job) = rx.recv() {
            match job {
                Job::Search { query } => {
                    let result = search::find(&query, crate::search::SEARCH_COUNT)
                        .map_err(|e| e.to_string());
                    let _ = tx.send(Update::Results { query, result });
                }
                Job::Lyrics {
                    gen,
                    id,
                    title,
                    uploader,
                    seconds,
                } => {
                    let (artist, track) = guess_artist_track(&uploader, &title);
                    let mut found = get_by_metadata(&agent, &artist, &track, seconds);
                    if found.is_none() {
                        found = search_best(
                            &agent,
                            &artist,
                            &track,
                            &format!("{artist} {track}"),
                            seconds,
                        );
                        if found.is_none() {
                            found = search_best(&agent, "", "", &title, seconds);
                        }
                    }
                    let _ = tx.send(Update::Lyrics {
                        gen,
                        id,
                        lyrics: found,
                    });
                }
                Job::Cover { id, big } => {
                    let image = if big {
                        // 720p cover when YouTube has it; mqdefault fallback.
                        match http_get_bytes(&agent, &art::big_url(&id)) {
                            Some(b) => art::decode(&b).or_else(|| art::decode_thumb(&b)),
                            None => http_get_bytes(&agent, &art::thumb_url(&id))
                                .and_then(|b| art::decode_thumb(&b)),
                        }
                    } else {
                        http_get_bytes(&agent, &art::thumb_url(&id))
                            .and_then(|b| art::decode_thumb(&b))
                    };
                    let _ = tx.send(Update::Cover { id, image, big });
                }
            }
        }
    })
}

/// GET a URL as JSON, `None` on any error or non-200.
fn http_get_json<T: serde::de::DeserializeOwned>(agent: &ureq::Agent, url: &str) -> Option<T> {
    let resp = agent
        .get(url)
        .set("User-Agent", CLIENT)
        .set("Lrclib-Client", CLIENT)
        .timeout(std::time::Duration::from_secs(15))
        .call()
        .ok()?;
    if resp.status() != 200 {
        return None;
    }
    resp.into_json::<T>().ok()
}

/// GET a URL as raw bytes, `None` on any error or non-200.
fn http_get_bytes(agent: &ureq::Agent, url: &str) -> Option<Vec<u8>> {
    let resp = agent
        .get(url)
        .set("User-Agent", CLIENT)
        .timeout(std::time::Duration::from_secs(15))
        .call()
        .ok()?;
    if resp.status() != 200 {
        return None;
    }
    let mut buf = Vec::new();
    resp.into_reader().read_to_end(&mut buf).ok()?;
    Some(buf)
}

/// GET `/api/get` with required `track_name` + `artist_name` (verified route:
/// both validated non-empty) and optional `duration`.
fn get_by_metadata(
    agent: &ureq::Agent,
    artist: &str,
    track: &str,
    seconds: u64,
) -> Option<Lyrics> {
    if artist.trim().is_empty() || track.trim().is_empty() {
        return None;
    }
    let mut url = format!(
        "{API}/api/get?track_name={}&artist_name={}",
        crate::util::query_value(track),
        crate::util::query_value(artist)
    );
    if seconds > 0 {
        url.push_str(&format!("&duration={seconds}"));
    }
    let r: LrcRecord = http_get_json(agent, &url)?;
    record_to_lyrics(&r)
}

/// `/api/search` (params `q`, `track_name`, `artist_name`, `album_name`),
/// picking the record with synced lyrics closest to the track duration.
fn search_best(
    agent: &ureq::Agent,
    artist: &str,
    track: &str,
    q: &str,
    seconds: u64,
) -> Option<Lyrics> {
    let url = if !artist.trim().is_empty() && !track.trim().is_empty() {
        format!(
            "{API}/api/search?track_name={}&artist_name={}",
            crate::util::query_value(track),
            crate::util::query_value(artist)
        )
    } else {
        format!("{API}/api/search?q={}", crate::util::query_value(q))
    };
    let records: Vec<LrcRecord> = http_get_json(agent, &url)?;
    pick_record(&records, seconds).and_then(record_to_lyrics)
}

/// Distance between a record's duration and the track's duration; records
/// without a duration sort last.
fn record_distance(r: &LrcRecord, seconds: u64) -> f64 {
    match (r.duration, seconds) {
        (Some(d), s) if s > 0 => (d - s as f64).abs(),
        _ => f64::MAX,
    }
}

fn has_text(s: &Option<String>) -> bool {
    s.as_deref().map(|v| !v.trim().is_empty()).unwrap_or(false)
}

/// Prefer synced records; within that pool, the closest duration.
pub fn pick_record(records: &[LrcRecord], seconds: u64) -> Option<&LrcRecord> {
    let usable = records.iter().filter(|r| has_text(&r.synced_lyrics) || has_text(&r.plain_lyrics));
    let synced: Vec<&LrcRecord> = usable
        .clone()
        .filter(|r| has_text(&r.synced_lyrics))
        .collect();
    let pool: Vec<&LrcRecord> = if synced.is_empty() {
        usable.collect()
    } else {
        synced
    };
    pool.into_iter().min_by(|a, b| {
        record_distance(a, seconds)
            .partial_cmp(&record_distance(b, seconds))
            .unwrap_or(std::cmp::Ordering::Equal)
    })
}

fn record_to_lyrics(r: &LrcRecord) -> Option<Lyrics> {
    let synced = r
        .synced_lyrics
        .as_deref()
        .filter(|s| !s.trim().is_empty())
        .map(lyrics::parse_lrc);
    let plain = r
        .plain_lyrics
        .clone()
        .filter(|s| !s.trim().is_empty());
    let out = Lyrics { synced, plain };
    if out.is_empty() {
        None
    } else {
        Some(out)
    }
}

/// Removes bracketed groups that are YouTube packaging, not song info:
/// `(Official Video)`, `[4K]`, `(Lyrics)`, …
pub fn strip_junk_groups(s: &str) -> String {
    let mut out = s.to_string();
    const JUNK: [&str; 12] = [
        "official", "video", "audio", "lyric", "hd", "4k", "mv", "m/v", "visualizer",
        "remaster", "explicit", "clean",
    ];
    loop {
        let mut removed = false;
        for (open, close) in [('(', ')'), ('[', ']')] {
            while let Some(a) = out.find(open) {
                let Some(rel) = out[a..].find(close) else {
                    break;
                };
                let b = a + rel;
                let inner = out[a + 1..b].to_lowercase();
                if inner.is_empty() {
                    break;
                }
                if JUNK.iter().any(|k| inner.contains(k)) {
                    out.replace_range(a..=b, " ");
                    removed = true;
                } else {
                    break;
                }
            }
        }
        if !removed {
            break;
        }
    }
    out.split_whitespace().collect::<Vec<&str>>().join(" ")
}

/// Best-effort artist/track guess from a YouTube title: split on `" - "`
/// when present, else fall back to the uploader (stripping ` - Topic`).
pub fn guess_artist_track(uploader: &str, title: &str) -> (String, String) {
    let t = strip_junk_groups(title);
    let up = uploader.trim().trim_end_matches("- Topic").trim();
    if let Some((a, b)) = t.split_once(" - ") {
        let (a, b) = (a.trim(), b.trim());
        if !a.is_empty() && !b.is_empty() {
            return (a.to_string(), b.to_string());
        }
    }
    let artist = if up.is_empty() { uploader.trim() } else { up };
    (artist.to_string(), t.trim().to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rec(synced: Option<&str>, plain: Option<&str>, duration: Option<f64>) -> LrcRecord {
        LrcRecord {
            plain_lyrics: plain.map(String::from),
            synced_lyrics: synced.map(String::from),
            duration,
        }
    }

    #[test]
    fn junk_groups_are_stripped() {
        assert_eq!(strip_junk_groups("Song (Official Video)"), "Song");
        assert_eq!(strip_junk_groups("Song [4K Remaster] (Audio)"), "Song");
        assert_eq!(strip_junk_groups("Song (feat. Someone)"), "Song (feat. Someone)");
        assert_eq!(strip_junk_groups("  A   B  "), "A B");
    }

    #[test]
    fn artist_track_guesses() {
        assert_eq!(
            guess_artist_track("Whatever", "Artist - Song (Official Video)"),
            ("Artist".to_string(), "Song".to_string())
        );
        assert_eq!(
            guess_artist_track("Radiohead - Topic", "Weird Fishes/Arpeggi"),
            ("Radiohead".to_string(), "Weird Fishes/Arpeggi".to_string())
        );
        assert_eq!(
            guess_artist_track("", "Just A Song"),
            ("".to_string(), "Just A Song".to_string())
        );
    }

    #[test]
    fn pick_prefers_synced_then_closest_duration() {
        let records = vec![
            rec(None, Some("plain"), Some(200.0)),
            rec(Some("lrc"), None, Some(190.0)),
            rec(Some("lrc"), None, Some(205.0)),
        ];
        let p = pick_record(&records, 204).unwrap();
        assert_eq!(p.synced_lyrics.as_deref(), Some("lrc"));
        assert!((record_distance(p, 204) - 1.0).abs() < 1e-9);
        // No synced anywhere: falls back to plain.
        let plain_only = vec![rec(None, Some("plain"), Some(200.0))];
        let p2 = pick_record(&plain_only, 200).unwrap();
        assert!(p2.synced_lyrics.is_none());
        // Nothing usable at all.
        let empty = vec![rec(None, None, None)];
        assert!(pick_record(&empty, 100).is_none());
    }

    #[test]
    fn record_to_lyrics_parses_synced() {
        let r = rec(Some("[00:05] a\n[00:12] b"), None, Some(30.0));
        let l = record_to_lyrics(&r).unwrap();
        assert_eq!(l.synced.unwrap().len(), 2);
        assert!(l.plain.is_none());
        let empty = rec(None, None, None);
        assert!(record_to_lyrics(&empty).is_none());
    }
}
