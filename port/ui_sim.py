#!/usr/bin/env python3
"""Executable port of senqua's limusic-style UI decision logic (src/theme.rs,
src/ui.rs). Mirrors: the theme.css oklch->sRGB palette conversion, the
limusic layout metrics, Top-picks grid chunking, the play-bar card geometry,
the artist query builder, and the karaoke word slicing the player uses.
Run:  python3 port/ui_sim.py
"""

import math
from typing import Optional


# --- the palette: recomputed from limusic native/src/theme.css (default
# preset, dark, hue 326) with the standard oklch->sRGB conversion ----------
def oklch_to_srgb(l: float, c: float, h_deg: float) -> str:
    h = math.radians(h_deg)
    a = (math.cos(h) * c, math.sin(h) * c)
    l_ = l + 0.3963377774 * a[0] + 0.2158037573 * a[1]
    m_ = l - 0.1055613458 * a[0] - 0.0638541728 * a[1]
    s_ = l - 0.0894841775 * a[0] - 1.2914855480 * a[1]
    L, M, S = l_ ** 3, m_ ** 3, s_ ** 3
    r = 4.0767416621 * L - 3.3077115913 * M + 0.2309699292 * S
    g = -1.2684380046 * L + 2.6097574011 * M - 0.3413193965 * S
    b = -0.0041960863 * L - 0.7034186147 * M + 1.7076147010 * S

    def gam(x: float) -> float:
        x = max(0.0, min(1.0, x))
        return 12.92 * x if x <= 0.0031308 else 1.055 * (x ** (1 / 2.4)) - 0.055

    return "#%02x%02x%02x" % tuple(round(gam(v) * 255) for v in (r, g, b))


HUE = 326
TOKENS = {
    "BG": oklch_to_srgb(0.145, 0.008, HUE),
    "SIDEBAR": oklch_to_srgb(0.21, 0.006, HUE),
    "CARD": oklch_to_srgb(0.212, 0.019, HUE),
    "SECONDARY": oklch_to_srgb(0.274, 0.006, HUE),
    "MUTED": oklch_to_srgb(0.263, 0.024, HUE),
    "MUTED_FG": oklch_to_srgb(0.711, 0.019, HUE),
    "FG": oklch_to_srgb(0.985, 0.0, 0),
    "PRIMARY": oklch_to_srgb(0.455, 0.188, 13.697),
    "ACCENT": oklch_to_srgb(0.645, 0.246, 16.439),  # sidebar-primary
    "ON_ACCENT": oklch_to_srgb(0.969, 0.015, 12.422),
}

EXPECTED = {  # the constants src/theme.rs ships
    "BG": "#0c090c",
    "SIDEBAR": "#1a171a",
    "CARD": "#1d161d",
    "SECONDARY": "#292629",
    "MUTED": "#2b212b",
    "MUTED_FG": "#a89ea8",
    "FG": "#fafafa",
    "PRIMARY": "#a50036",
    "ACCENT": "#ff2056",
    "ON_ACCENT": "#fff1f2",
}


# --- layout metrics (limusic bar.rs / sidebar.rs / cards.rs / ui/mod.rs) ----
CARD_H, CARD_TOP, CARD_SIDE = 68.0, 8.0, 12.0
BAR_H = CARD_H + CARD_TOP + CARD_SIDE
BAR_COVER = CARD_H - 24.0
SIDEBAR_W = 240.0
PICK_W, PICK_TEXT = 192.0, 72.0
LIST_H, LIST_ART = 64.0, 48.0
BAR_CARD_MAX = 1120.0
GREET_SIZE = 36.0


def card_geometry(avail_w: float) -> tuple:
    """The play-bar card: (left pad, width) — bar.rs card_box, simplified."""
    card_w = min(avail_w - 24.0, BAR_CARD_MAX)
    pad = max((avail_w - card_w) / 2.0, 0.0)
    return (pad, card_w)


def grid_per_row(avail_w: float) -> int:
    """Cards per row: floor(avail / (PICK_W + 14)), at least 1 (ui.rs)."""
    return max(int(math.floor(avail_w / (PICK_W + 14.0))), 1)


def artist_query(name: str) -> str:
    """The artist view's feed (ui.rs open_artist)."""
    return f"{name.strip()} songs"


def greeting(hour_utc: int) -> str:
    if 5 <= hour_utc <= 11:
        return "Good morning"
    if 12 <= hour_utc <= 17:
        return "Good afternoon"
    return "Good evening"


# --- karaoke words (mirror of lyrics.rs parse_words/active_word) ------------
def parse_ts(tag: str) -> Optional[float]:
    try:
        mm, rest = tag.split(":", 1)
        mins = float(mm.strip())
        if "." in rest:
            ss, frac = rest.split(".", 1)
            secs = float(ss.strip())
            fr = float("0." + frac)
        else:
            secs = float(rest.strip())
            fr = 0.0
        return mins * 60.0 + secs + fr
    except ValueError:
        return None


def parse_words(line_start: float, text: str):
    """Enhanced-LRC word groups: `<mm:ss.xx>` marks the words after it."""
    out = []
    current_t = line_start
    seg = ""
    i = 0
    while i < len(text):
        if text[i] == "<":
            close = text.find(">", i)
            if close != -1:
                t = parse_ts(text[i + 1 : close])
                if t is not None:
                    if seg.strip():
                        out.append((current_t, seg.strip()))
                    seg = ""
                    current_t = t
                    i = close + 1
                    continue
        seg += text[i]
        i += 1
    if seg.strip():
        out.append((current_t, seg.strip()))
    if len(out) == 1 and out[0][0] == line_start:
        return []  # not word-synced
    return out


def active_word(words, secs: float) -> Optional[int]:
    idx = None
    for i, (t, _) in enumerate(words):
        if t <= secs:
            idx = i
        else:
            break
    return idx


# --- palette provenance ------------------------------------------------------
for k, v in EXPECTED.items():
    assert TOKENS[k] == v, f"{k}: recomputed {TOKENS[k]} != shipped {v}"

# --- metrics -----------------------------------------------------------------
assert BAR_H == 88.0
assert BAR_COVER == 44.0
assert SIDEBAR_W == 240.0
assert PICK_W == 192.0 and PICK_TEXT == 72.0
assert LIST_H == 64.0 and LIST_ART == 48.0

# --- play-bar card geometry --------------------------------------------------
pad, w = card_geometry(1355.0)
assert abs(w - 1120.0) < 1e-9 and abs(pad - 117.5) < 1e-9
pad, w = card_geometry(900.0)
assert abs(w - 876.0) < 1e-9 and pad == 12.0

# --- grid chunking -----------------------------------------------------------
assert grid_per_row(1180.0) == 5     # 1180 / 206 -> 5.7 -> 5
assert grid_per_row(200.0) == 1      # tiny window
assert grid_per_row(412.0) == 2

# --- artist queries ----------------------------------------------------------
assert artist_query("  Ado ") == "Ado songs"
assert artist_query("True North") == "True North songs"

def pm(r: int, g: int, b: int, alpha: int) -> tuple:
    """Premultiplied color (epaint/src/mesh.rs:22: vertex colors are
    'sRGBA with premultiplied alpha') — mirrors theme.rs::pm."""
    return (r * alpha // 255, g * alpha // 255, b * alpha // 255, alpha)


def card_width(avail_w: float, gap: float = 14.0) -> tuple:
    """(per_row, card_w) — ui.rs pick_grid: cards stretch to fill the row,
    capped at PICK_W * 1.25, floored at PICK_W."""
    per = max(int(avail_w // (PICK_W + gap)), 1)
    w = max(min((avail_w - (per - 1) * gap) / per, PICK_W * 1.25), PICK_W)
    return (per, w)


# --- premultiplied washes (the v0.6.0 hard-red-banner bug) -------------------
assert pm(165, 0, 54, 128) == (82, 0, 27, 128)   # PRIMARY #a50036 at half alpha
assert pm(165, 0, 54, 0) == (0, 0, 0, 0)         # fully transparent
assert pm(255, 255, 255, 255) == (255, 255, 255, 255)

# --- flex card grid ----------------------------------------------------------
per, w = card_width(1180.0)
assert per == 5 and abs(w - 224.8) < 0.2, (per, w)   # (1180 - 4*14) / 5
per, w = card_width(412.0)
assert per == 2 and abs(w - 199.0) < 0.2, (per, w)   # (412 - 14) / 2
per, w = card_width(180.0)
assert per == 1 and w == PICK_W                       # tiny window floors at 192


# --- greeting -------------------------------------------------------------
assert greeting(9) == "Good morning"
assert greeting(14) == "Good afternoon"
assert greeting(23) == "Good evening"

# --- karaoke words -------------------------------------------------------------
W = parse_words(10.0, "hello <00:10.50> world <00:11.20> foo bar")
assert W == [(10.0, "hello"), (10.5, "world"), (11.2, "foo bar")], W
assert active_word(W, 10.4) == 0
assert active_word(W, 10.6) == 1
assert active_word(W, 99.0) == 2
assert parse_words(10.0, "just a line") == []
assert parse_words(10.0, "a <nope> b <00:11.00> c") == [(10.0, "a <nope> b"), (11.0, "c")]

print("all ui port checks passed")
