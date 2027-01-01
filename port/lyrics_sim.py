#!/usr/bin/env python3
"""Executable port of senqua's lyrics logic (Rust src/lyrics.rs + src/net.rs).

Runs here without any toolchain; mirrors the unit tests the Rust code asserts:
LRC parsing, active-line lookup, artist/track guessing from YouTube titles,
junk-group stripping, and the LRCLIB record picker.
"""

import re


# --- LRC parsing (mirrors lyrics::parse_lrc / parse_ts) ---

TS = re.compile(r"^(\d+):(\d+)(?:\.(\d+))?$")


def parse_ts(tag: str):
    m = TS.match(tag.strip())
    if not m:
        return None
    mins, secs, frac = m.groups()
    f = 0.0
    if frac:
        f = float("0." + frac)
    return int(mins) * 60.0 + int(secs) + f


def parse_lrc(text: str):
    out = []
    for raw in text.splitlines():
        line = raw.rstrip()
        if not line.startswith("["):
            continue
        times = []
        at = 0
        while True:
            if at >= len(line) or line[at] != "[":
                break
            close = line.find("]", at)
            if close < 0:
                break
            t = parse_ts(line[at + 1:close])
            if t is None:
                break
            times.append(t)
            at = close + 1
        if not times:
            continue
        text_part = line[at:].strip()
        if not text_part:
            continue
        for t in times:
            out.append({"t": t, "text": text_part})
    out.sort(key=lambda l: l["t"])
    return out


def active_line(lines, secs):
    if not lines:
        return None
    idx = None
    for i, l in enumerate(lines):
        if l["t"] <= secs:
            idx = i
        else:
            break
    return idx


# --- YouTube title cleanup (mirrors net::strip_junk_groups / guess_artist_track) ---

JUNK = ["official", "video", "audio", "lyric", "hd", "4k",
        "mv", "m/v", "visualizer", "remaster", "explicit", "clean"]


def strip_junk_groups(s: str) -> str:
    out = s
    changed = True
    while changed:
        changed = False
        for open_c, close_c in (("(", ")"), ("[", "]")):
            while True:
                a = out.find(open_c)
                if a < 0:
                    break
                b = out.find(close_c, a)
                if b < 0:
                    break
                inner = out[a + 1:b].lower()
                if not inner:
                    break
                if any(k in inner for k in JUNK):
                    out = out[:a] + " " + out[b + 1:]
                    changed = True
                else:
                    break
    return " ".join(out.split())


def guess_artist_track(uploader: str, title: str):
    t = strip_junk_groups(title)
    up = uploader.strip()
    if up.endswith("- Topic"):
        up = up[: -len("- Topic")].strip()
    if " - " in t:
        a, b = t.split(" - ", 1)
        a, b = a.strip(), b.strip()
        if a and b:
            return a, b
    artist = up if up else uploader.strip()
    return artist, t.strip()


# --- LRCLIB record picking (mirrors net::pick_record / record_distance) ---

def record_distance(rec, seconds):
    d = rec.get("duration")
    if d is not None and seconds > 0:
        return abs(d - seconds)
    return float("inf")


def has_text(s):
    return bool(s and s.strip())


def pick_record(records, seconds):
    usable = [r for r in records if has_text(r.get("syncedLyrics")) or has_text(r.get("plainLyrics"))]
    synced = [r for r in usable if has_text(r.get("syncedLyrics"))]
    pool = synced if synced else usable
    if not pool:
        return None
    return min(pool, key=lambda r: record_distance(r, seconds))


# --- asserts (same invariants as the Rust unit tests) ---

lrc = "[ar:Someone]\n[00:12.00] second\n[00:05.50] first\n[00:12.00][00:30] repeated\nno tag\n[bad:tag] skip"
lines = parse_lrc(lrc)
assert [l["t"] for l in lines] == [5.5, 12.0, 12.0, 30.0]
assert lines[0]["text"] == "first"
assert lines[2]["text"] == "repeated"

assert parse_ts("01:23") == 83.0
assert parse_ts("01:23.45") == 83.45
assert parse_ts("00:05.500") == 5.5
assert parse_ts("ar:Artist") is None
assert parse_ts("nope") is None

lines2 = parse_lrc("[00:05] a\n[00:12] b\n[00:30] c")
assert active_line(lines2, 0.0) is None
assert active_line(lines2, 4.9) is None
assert active_line(lines2, 5.0) == 0
assert active_line(lines2, 11.9) == 0
assert active_line(lines2, 29.0) == 1
assert active_line(lines2, 100.0) == 2

assert parse_lrc("") == []
assert parse_lrc("[ar:x]") == []
assert active_line([], 10.0) is None

assert strip_junk_groups("Song (Official Video)") == "Song"
assert strip_junk_groups("Song [4K Remaster] (Audio)") == "Song"
assert strip_junk_groups("Song (feat. Someone)") == "Song (feat. Someone)"
assert strip_junk_groups("  A   B  ") == "A B"

assert guess_artist_track("Whatever", "Artist - Song (Official Video)") == ("Artist", "Song")
assert guess_artist_track("Radiohead - Topic", "Weird Fishes/Arpeggi") == ("Radiohead", "Weird Fishes/Arpeggi")
assert guess_artist_track("", "Just A Song") == ("", "Just A Song")

recs = [
    {"syncedLyrics": None, "plainLyrics": "plain", "duration": 200.0},
    {"syncedLyrics": "lrc", "plainLyrics": None, "duration": 190.0},
    {"syncedLyrics": "lrc", "plainLyrics": None, "duration": 205.0},
]
p = pick_record(recs, 204)
assert p["syncedLyrics"] == "lrc" and record_distance(p, 204) == 1.0
plain_only = [{"syncedLyrics": None, "plainLyrics": "plain", "duration": 200.0}]
assert pick_record(plain_only, 200)["syncedLyrics"] is None
empty = [{"syncedLyrics": None, "plainLyrics": None, "duration": None}]
assert pick_record(empty, 100) is None

print("all lyrics port checks passed")
