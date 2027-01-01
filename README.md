# senqua

A super-light **anonymous YouTube Music client** for Linux — a real desktop
GUI (egui/eframe, glow renderer) whose interface is translated view-for-view
from [limusic](https://github.com/SimoHypers/limusic)'s own sources: the
palette is limusic's `theme.css` (dark, hue 326: `#0c090c` ground, `#ff2056`
pink), the metrics are limusic's (`bar.rs` 68px play card, `sidebar.rs` 240px
nav, `cards.rs` 192px Top-pick cards), and the fonts are the faces limusic
bundles (Oxanium body, IBM Plex Sans headings — both OFL) with Material Icons
(Apache-2.0) for glyphs. You get in-app search (Ctrl-K), a home feed with mood
chips, Top picks cover cards, queue management, a persisted library, artist
pages with a hero, a full-screen player with **word-by-word karaoke lyrics**,
and the floating play-bar card with a circular pink play button. The player
process stays a thin orchestrator: **yt-dlp** searches and resolves,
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
| **Sidebar** (left, 240px) | `senqua.` brand, Home / Search / Queue / Library nav pills with Material icons, recently played mini-list |
| **Top bar** | The centered global search ("Search or paste a link", **Ctrl-K** focuses it) |
| **Home** | The greeting on a gradient hero (36px, limusic's), mood chips (All, Focus, Workout, Chill, … — tap to refeed), **Top picks** tall cover cards, Recently played card row, Quick picks list rows |
| **Search** | Results as Top-pick-style cover cards; click plays, right-click queues |
| **Queue** | Numbered list rows (64px, 48px art) with play / ↑ / ↓ / remove; clear |
| **Library** | Liked / History pills over art rows; persisted to `$XDG_DATA_HOME/senqua/library.json` (or `~/.local/share/senqua/`) |
| **Artist** | Click any artist line: a hero page (gradient, 42px name, songs found, big circular play button) fed by an anonymous `{artist} songs` search |
| **Player** (full-screen) | The big cover left; **Queue | Lyrics** tabs right; **word-by-word karaoke** when LRCLIB has enhanced-LRC timings (sung words pink, future words grey, click a word to seek); karaoke mini-title footer; Esc or ← leaves |
| **Lyrics** (side panel) | Synced lyrics with the active line highlighted and auto-centered; click a line to seek; plain fallback |
| **Play bar** (bottom card) | The floating 68px card: cover + title + heart + add | shuffle, prev, **32px circular pink play**, next, repeat — over the seek row with times | lyrics/queue buttons, volume |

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

## Install as a real desktop app (.deb)

Versioned releases land in
[Releases](https://github.com/fatplatypus0/senqua/releases) automatically whenever
the `version` in `Cargo.toml` changes and reaches `main` (each version is
published once; existing tags are skipped):

```sh
gh release download v0.4.0 -R fatplatypus0/senqua -p "senqua_0.4.0_amd64.deb"
sudo apt install ./senqua_0.4.0_amd64.deb
```

The package installs `/usr/bin/senqua`, an **app-menu entry** and the hicolor
icon set — it looks like a full desktop app. `ffmpeg`/`alsa-utils` come in as
dependencies; `yt-dlp` is recommended (install it if apt doesn't) and `deno`
is suggested (yt-dlp uses it for nsig):

```sh
python3 -m pip install --break-system-packages yt-dlp   # if not already present
senqua                              # from the menu, or:
senqua "adas sunset driver"         # pre-fills the first search
```

Builds are pinned to **Ubuntu 24.04 runners** so the binary requires glibc
2.39 (Ubuntu 24.04+/Debian 13+/Zorin 18) — never a newer glibc than your
distro has. The raw `senqua-linux-x86_64` binary is also on every release for
non-debian distros, and every CI run uploads both as artifacts. For a desktop
without working GPU/GL drivers, egui's glow renderer falls back to software
GL via mesa.

## Automatic updates

senqua updates itself. It checks GitHub Releases anonymously (once at
startup, then every 5 minutes) — when a merge to `main` publishes a new
version, an **"Update to vX.Y.Z"** button appears in the sidebar within
minutes. One click: the new asset is downloaded, its checksum is verified
against the release's `SHA256SUMS.txt`, and it is installed —

- `.deb` install → `pkexec apt-get install -y <new .deb>` (a polkit password
  dialog appears), then senqua relaunches itself as the new version;
- raw binary → the running executable is replaced in place (checksum-verified
  first) and senqua relaunches.

Nothing is polled with an account, nothing auto-installs without your click.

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
