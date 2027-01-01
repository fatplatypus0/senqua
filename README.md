# senqua

A super-light **anonymous YouTube Music client** for Linux — a real desktop
GUI (egui/eframe, glow renderer) with **in-app search, queue management, a
persisted library, cover art and synced lyrics with click-to-seek**. The
player process stays a thin orchestrator: **yt-dlp** searches and resolves,
**ffmpeg** decodes, **aplay** sinks, and senqua itself only renders pixels
and signals those tools. Memory: the CI proof measures the player's
`--version` RSS every run — currently **≈3.7 MB (3,796 KB)**, inside the
5–20 MB target.

This is the continuation of the senqua rewrite line (v0.1.0 Blood terminal
app, v0.2.0 Rust terminal app) — same name, same idea, now a GUI client.
Not a rollback to any earlier codebase: everything is new, verified from
sources (see `port/README.md` for the full provenance ledger).

## What's in the client

| Panel | What it does |
|---|---|
| **Search bar** | In-app YouTube Music search (top of the central panel, Enter or button) |
| **Results** | Play now / add to queue for each hit |
| **Queue** | Reorder (↑/↓), remove, clear; the playing track is marked |
| **Library** | Liked tracks + recently played, persisted to `$XDG_DATA_HOME/senqua/library.json` (or `~/.local/share/senqua/`) |
| **Lyrics** (right) | Synced lyrics from LRCLIB: the active line is highlighted and auto-centered; **click any line to seek there** (clicks count only on the text itself); plain lyrics as a fallback |
| **Play bar** (bottom) | Cover art, title/uploader/status, prev/pause/next, seek slider (preview while dragging), volume slider, like, repeat (off → one → all), shuffle |

Keyboard: `Space` pause/resume · `n`/`b` next/prev · `h`/`l` seek ±10 s
(inactive while you type in the search box).

## Anonymity model

senqua never signs in. There are **no cookies, no accounts, no browser
profiles** — everything is fetched anonymously, in the documented order:

1. **Door 1 — own innertube request.** A `player` POST to
   `https://www.youtube.com/youtubei/v1/player` as the **VISIONOS** client
   (constants verified against yt-dlp master: `clientName VISIONOS`,
   `clientVersion 1.02`, `deviceModel RealityDevice17,1`, Safari UA,
   `X-YouTube-Client-Name: 101`). The server's `responseContext.visitorData`
   is kept in memory and re-sent as `X-Goog-Visitor-Id` on a second pass —
   exactly yt-dlp's visitor bootstrap flow. The highest-bitrate audio-only URL
   is taken from `adaptiveFormats`.
2. **Door 2 — yt-dlp pinned to `visionos`.** `yt-dlp --extractor-args
   youtube:player_client=visionos` (also skips the ~5 s ad wait).
3. **Door 3 — yt-dlp default chain**, including the m3u8 audio fallback.

A door that refuses falls through to the next; if all three refuse, the track
is skipped with a status line. `--ignore-config` is always passed so your local
yt-dlp config can never add cookies. Regional walls are **not** bypassed —
if YouTube refuses a region, senqua shows it and moves on.

Lyrics come from **LRCLIB** (free, no auth): `/api/get` with the best-guess
artist/track (split on `" - "`, YouTube packaging like `(Official Video)`
stripped), falling back to `/api/search` with a duration-closest match.
Cover art comes from the standard YouTube thumbnail CDN
(`i.ytimg.com/vi/<id>/hqdefault.jpg`, pattern verified from yt-dlp master).

## Threading

- **UI thread** — egui; owns the `Player`; never blocks.
- **Watcher thread** — the only one that spawns/signals playback processes
  (`ffmpeg | aplay` piped directly, SIGSTOP/SIGCONT pause, TERM/KILL stop).
- **Net worker thread** — search subprocess, LRCLIB lyrics, cover art.

All communication crosses channels; generation counters filter stale
notifications from either worker.

## Download a ready-built binary

Every CI run uploads a Linux x86-64 build as the `senqua-linux-x86_64` artifact
([CI runs](https://github.com/fatplatypus0/senqua/actions/workflows/ci.yml) →
Artifacts). Versioned releases land in
[Releases](https://github.com/fatplatypus0/senqua/releases) automatically whenever
the `version` in `Cargo.toml` changes and reaches `main` (each version is
published once; existing tags are skipped):

```sh
gh release download v0.3.0 -R fatplatypus0/senqua -p senqua-linux-x86_64
chmod +x senqua-linux-x86_64
./senqua-linux-x86_64          # opens the GUI (a desktop session is needed)
./senqua-linux-x86_64 "adas sunset driver"   # pre-fills the first search
```

The binary still needs the playback tools on your PATH: `yt-dlp` (with `deno`
available), `ffmpeg`, and `aplay` (alsa-utils). For a desktop without working
GPU/GL drivers, egui's glow renderer falls back to software GL via mesa.

## Build from source

You need a Rust toolchain (1.74+) and the usual Linux GUI dev packages
(`libxcb-render0-dev libxcb-shape0-dev libxcb-xfixes0-dev libxkbcommon-dev
libssl-dev` per eframe's docs). To play, `yt-dlp` (with `deno` available),
`ffmpeg`, and `aplay` on your PATH.

```sh
cargo build --release
cargo test
# then:
./target/release/senqua
```

## Notes and limits

- Volume is an ffmpeg filter, so it applies on the next (re)start; senqua
  restarts the pipeline at the current position (one short buffer gap), and
  the sliders preview while dragging so you pick the value before it applies.
- Shuffle is a deterministic forward walk, not a seeded RNG pick.
- The memory proof measures the `--version` path (a GUI window needs a
  display, which CI lacks); the engine stays allocation-light — heavy work
  belongs to the external tools.
