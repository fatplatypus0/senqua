//! Lyrics: LRC parsing, active-line lookup, and the LRCLIB data shape.
//! Parsing and lookup are mirrored by `port/lyrics_sim.py`.
//!
//! LRCLIB API shape verified from the service's own source
//! (tranxuanthang/lrclib, `server/src/routes/*.rs`): records carry
//! `plainLyrics` and `syncedLyrics` (serde camelCase) — free, no auth.

/// One timed line of a synced LRC lyric.
#[derive(Debug, Clone)]
pub struct LrcLine {
    /// Seconds from the start of the track.
    pub t: f64,
    pub text: String,
    /// Word-level timings when the record is word-synced (enhanced LRC):
    /// `[mm:ss.xx] word <mm:ss.xx> word …`. Empty for line-only records.
    pub words: Vec<LrcWord>,
}

/// One word group with its start time (enhanced-LRC karaoke).
#[derive(Debug, Clone, PartialEq)]
pub struct LrcWord {
    pub t: f64,
    pub text: String,
}

/// Lyrics for one track: synced lines when available, plain text otherwise.
#[derive(Debug, Clone, Default)]
pub struct Lyrics {
    pub synced: Option<Vec<LrcLine>>,
    pub plain: Option<String>,
}

impl Lyrics {
    pub fn is_empty(&self) -> bool {
        self.synced.is_none() && self.plain.is_none()
    }
}

/// Parse an LRC payload: `[mm:ss.xx] text` lines, several timestamps per line
/// allowed. Metadata tags (`[ar:…]`) and lines with no timestamp are skipped;
/// duplicate timestamps from multi-tag lines are all kept and sorted.
pub fn parse_lrc(text: &str) -> Vec<LrcLine> {
    let mut out = Vec::new();
    for raw in text.lines() {
        let line = raw.trim_end();
        if !line.starts_with('[') {
            continue;
        }
        let mut times: Vec<f64> = Vec::new();
        let mut at = 0usize;
        while let Some(rel) = line[at..].find(']') {
            let close = at + rel;
            let tag = &line[at + 1..close];
            match parse_ts(tag) {
                Some(t) => {
                    times.push(t);
                    at = close + 1;
                }
                None => break,
            }
        }
        if times.is_empty() {
            continue;
        }
        let text_part = line[at..].trim();
        if text_part.is_empty() {
            continue;
        }
        for t in times {
            out.push(LrcLine {
                t,
                text: text_part.to_string(),
                words: parse_words(t, text_part),
            });
        }
    }
    out.sort_by(|a, b| a.t.partial_cmp(&b.t).unwrap_or(std::cmp::Ordering::Equal));
    out
}

/// `mm:ss`, `mm:ss.xx` or `mm:ss.xxx` -> seconds. Rejects metadata tags
/// (`ar:Artist` — the minutes part is not a number).
fn parse_ts(tag: &str) -> Option<f64> {
    let (mm, rest) = tag.split_once(':')?;
    let mins: f64 = mm.trim().parse().ok()?;
    let (ss, frac) = match rest.split_once('.') {
        Some((s, f)) => (s, Some(f)),
        None => (rest, None),
    };
    let secs: f64 = ss.trim().parse().ok()?;
    let fr = match frac {
        Some(f) if !f.is_empty() => {
            let mut s = String::from("0.");
            s.push_str(f);
            s.parse::<f64>().ok()?
        }
        _ => 0.0,
    };
    Some(mins * 60.0 + secs + fr)
}

/// Index of the line currently being sung (the last with `t <= secs`).
pub fn active_line(lines: &[LrcLine], secs: f64) -> Option<usize> {
    if lines.is_empty() {
        return None;
    }
    let mut idx = None;
    for (i, l) in lines.iter().enumerate() {
        if l.t <= secs {
            idx = Some(i);
        } else {
            break;
        }
    }
    idx
}

/// Splits a line into timed word groups for karaoke highlighting. Enhanced
/// LRC puts `<mm:ss.xx>` tags before the words they mark; anything before
/// the first tag belongs to the line's own start time. Lines without tags
/// yield one untimed group.
pub fn parse_words(line_start: f64, text: &str) -> Vec<LrcWord> {
    let mut out: Vec<LrcWord> = Vec::new();
    let mut current_t = line_start;
    let mut seg = String::new();
    let bytes = text.as_bytes();
    let mut i = 0usize;
    while i < bytes.len() {
        if bytes[i] == b'<' {
            if let Some(rel) = text[i..].find('>') {
                let tag = &text[i + 1..i + rel];
                if let Some(t) = parse_ts(tag) {
                    let seg_text = seg.trim();
                    if !seg_text.is_empty() {
                        out.push(LrcWord {
                            t: current_t,
                            text: seg_text.to_string(),
                        });
                    }
                    seg = String::new();
                    current_t = t;
                    i += rel + 1;
                    continue;
                }
            }
        }
        let ch = text[i..].chars().next().unwrap();
        seg.push(ch);
        i += ch.len_utf8();
    }
    let seg_text = seg.trim();
    if !seg_text.is_empty() {
        out.push(LrcWord {
            t: current_t,
            text: seg_text.to_string(),
        });
    }
    if out.len() == 1 && out[0].t == line_start {
        // Not word-synced: one untimed group.
        return Vec::new();
    }
    out
}

/// Index of the word group currently sung within a line (the last with
/// `t <= secs`); `None` when the line has no word timings.
pub fn active_word(words: &[LrcWord], secs: f64) -> Option<usize> {
    if words.is_empty() {
        return None;
    }
    let mut idx = None;
    for (i, w) in words.iter().enumerate() {
        if w.t <= secs {
            idx = Some(i);
        } else {
            break;
        }
    }
    idx
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_timestamps_and_sorts() {
        let lrc = "[ar:Someone]\n[00:12.00] second\n[00:05.50] first\n[00:12.00][00:30] repeated\nno tag\n[bad:tag] skip";
        let lines = parse_lrc(lrc);
        let ts: Vec<f64> = lines.iter().map(|l| l.t).collect();
        assert_eq!(ts, vec![5.5, 12.0, 12.0, 30.0]);
        assert_eq!(lines[0].text, "first");
        assert_eq!(lines[2].text, "repeated");
    }

    #[test]
    fn timestamp_formats() {
        assert_eq!(parse_ts("01:23"), Some(83.0));
        assert_eq!(parse_ts("01:23.45"), Some(83.45));
        assert_eq!(parse_ts("00:05.500"), Some(5.5));
        assert_eq!(parse_ts("ar:Artist"), None);
        assert_eq!(parse_ts("nope"), None);
    }

    #[test]
    fn active_line_lookup() {
        let lines = parse_lrc("[00:05] a\n[00:12] b\n[00:30] c");
        assert_eq!(active_line(&lines, 0.0), None);
        assert_eq!(active_line(&lines, 4.9), None);
        assert_eq!(active_line(&lines, 5.0), Some(0));
        assert_eq!(active_line(&lines, 11.9), Some(0));
        assert_eq!(active_line(&lines, 29.0), Some(1));
        assert_eq!(active_line(&lines, 100.0), Some(2));
    }

    #[test]
    fn empty_payloads() {
        assert!(parse_lrc("").is_empty());
        assert!(parse_lrc("[ar:x]").is_empty());
        let empty: Vec<LrcLine> = Vec::new();
        assert_eq!(active_line(&empty, 10.0), None);
    }

    #[test]
    fn word_synced_lines_parse() {
        let lines = parse_lrc("[00:10.00] hello <00:10.50> world <00:11.20> foo bar");
        assert_eq!(lines.len(), 1);
        let w = &lines[0].words;
        assert_eq!(w.len(), 3);
        assert_eq!(w[0].t, 10.0);
        assert_eq!(w[0].text, "hello");
        assert_eq!(w[1].t, 10.5);
        assert_eq!(w[2].t, 11.2);
        assert_eq!(w[2].text, "foo bar");
        assert_eq!(active_word(w, 10.4), Some(0));
        assert_eq!(active_word(w, 10.6), Some(1));
        assert_eq!(active_word(w, 99.0), Some(2));
    }

    #[test]
    fn plain_lines_have_no_word_timings() {
        let lines = parse_lrc("[00:10.00] just a line");
        assert!(lines[0].words.is_empty());
        assert_eq!(active_word(&lines[0].words, 12.0), None);
    }

    #[test]
    fn bogus_word_tags_are_literal_text() {
        let lines = parse_lrc("[00:10.00] a <nope> b <00:11.00> c");
        assert_eq!(lines[0].text, "a <nope> b <00:11.00> c");
        assert_eq!(lines[0].words.len(), 2);
        assert_eq!(lines[0].words[0].text, "a <nope> b");
        assert_eq!(lines[0].words[1].text, "c");
    }
}
