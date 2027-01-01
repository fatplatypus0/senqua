# senqua

A super-light **anonymous YouTube Music player** for Linux, written in **Rust**
(ratatui terminal UI). The player process is a thin orchestrator: **yt-dlp**
searches and resolves, **ffmpeg** decodes, **aplay** sinks, and the senqua
binary itself only renders terminal cells and signals those tools. Memory
footprint: CI proves the player's process RSS with `/usr/bin/time -v` on every
run — measured: **≈2.6 MB RSS (2,676 KB)**, inside the 5–20 MB target with
headroom for the UI's cell buffers.

This is a full rewrite of the v0.1.0 (Blood) implementation: same name, same
idea, new language, new code — not a rollback to any earlier app.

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

## Layout

```
Cargo.toml         manifest (ratatui, serde, ureq, libc)
src/main.rs        entry: argv (--version/--help/query)
src/state.rs       Track / Player, pure queue + time logic (tested, ported in port/state_sim.py)
src/search.rs      yt-dlp flat search -> tracks (tested)
src/stream.rs      the three anonymous doors + pipeline lifecycle (tested)
src/ui.rs          TUI drawing and key handling (tested)
src/watcher.rs     the only thread that spawns/signals processes (Cmd/Msg channel interface)
src/app.rs         channel wiring + the ratatui event loop
port/              Blood->Rust port mapping, provenance ledger, executable state-machine port
```

## Keys

| Key | Action |
|---|---|
| `q`, Ctrl-C | quit |
| `space` | pause / resume (SIGSTOP/SIGCONT — instant, no rebuffer) |
| `n` / `b` | next / previous |
| `j`/`k`, up/down | move selection |
| `enter` | play selection |
| `h`/`l`, left/right | seek −10 s / +10 s |
| `+` / `-` | volume ±5% |
| `r` | repeat: off → one → all |
| `s` | shuffle on/off |

## Download a ready-built binary

Every CI run uploads a Linux x86-64 build as the `senqua-linux-x86_64` artifact
([CI runs](https://github.com/fatplatypus0/senqua/actions/workflows/ci.yml) →
Artifacts). Versioned releases land in
[Releases](https://github.com/fatplatypus0/senqua/releases) automatically whenever
the `version` in `Cargo.toml` changes and reaches `main` (each version is
published once; existing tags are skipped):

```sh
gh release download v0.2.0 -R fatplatypus0/senqua -p senqua-linux-x86_64
chmod +x senqua-linux-x86_64
./senqua-linux-x86_64 --version
```

The binary still needs the playback tools on your PATH: `yt-dlp` (with `deno`
available), `ffmpeg`, and `aplay` (alsa-utils).

## Build from source

You need a Rust toolchain (1.74+). To play, `yt-dlp` (with `deno` available —
yt-dlp runs YouTube's player JS for nsig), `ffmpeg`, and `aplay` on your PATH.

```sh
cargo build --release
cargo test
# then:
./target/release/senqua "adas sunset driver"
```

## Notes and limits

- Search uses yt-dlp's `ytsearchN:` form; the query comes from the command
  line (in-app search input is a natural next step).
- Volume is an ffmpeg filter, so it applies on the next (re)start; senqua
  restarts the pipeline at the current position (one short buffer gap).
- Shuffle is a deterministic forward walk, not a seeded RNG pick.
- Resolve happens in the watcher thread, so the UI stays responsive; the
  status line shows `resolving` while doors are tried.
