# senqua

A super-light **anonymous YouTube Music player** for Linux, written in
[Blood](https://github.com/anomalyco/blood). The player process is a thin
orchestrator: **yt-dlp** searches and resolves, **ffmpeg** decodes, **aplay**
sinks, and the Blood binary itself only renders terminal cells and spawns those
tools. Memory footprint: CI proves the player's process RSS with
`/usr/bin/time -v` (the *Memory proof* step). Measured: **≈3 MB RSS** (3,056 KB),
inside the 5–20 MB target with headroom for the TUI's cell buffers.

## Anonymity model

senqua never signs in. There are **no cookies, no accounts, no browser
profiles** — everything is fetched anonymously, in the documented order:

1. **Door 1 — own innertube request.** A throwaway **visitor id** is fetched
   from `/youtubei/v1/visitor_id` (kept in memory only), then a `player` POST
   is made to `https://www.youtube.com/youtubei/v1/player` as the **VISIONOS**
   client (`clientName VISIONOS`, `clientVersion 1.02`, Safari UA,
   `X-YouTube-Client-Name: 101`). The highest-bitrate audio-only URL is taken
   from `adaptiveFormats`.
2. **Door 2 — yt-dlp pinned to `visionos`.** `yt-dlp --extractor-args
   youtube:player_client=visionos` (also skips the ~5 s ad wait).
3. **Door 3 — yt-dlp default chain**, including the m3u8 audio fallback.

A door that refuses falls through to the next; if all three refuse, the track
is skipped with a status line. `--ignore-config` is always passed so your local
yt-dlp config can never add cookies. Regional walls are **not** bypassed —
if YouTube refuses a region, senqua shows it and moves on.

## Layout

```
package.blood      manifest (http + tls.awslc deps)
src/main.blood     entry: argv, capability provide block
src/state.blood    Track / Ctl / Player, pure queue + time logic (tested)
src/search.blood   yt-dlp flat search -> tracks (tested)
src/stream.blood   the three doors + pipeline lifecycle (tested)
src/uiv.blood       TUI drawing and key handling
src/app.blood      task wiring: watcher owns pipelines, foreground owns terminal
```

## Keys

| Key | Action |
|---|---|
| `q` | quit |
| `space` | pause / resume (SIGSTOP/SIGCONT — instant, no rebuffer) |
| `n` / `b` | next / previous |
| `j` / `k` | move selection |
| `enter` | play selection |
| `h` / `l` | seek −10 s / +10 s |
| `+` / `-` | volume ±5% |
| `r` | repeat: off → one → all |
| `s` | shuffle on/off |

## Download a ready-built binary

Every CI run uploads a Linux x86-64 build as the `senqua-linux-x86_64` artifact
([CI runs](https://github.com/fatplatypus0/senqua/actions/workflows/ci.yml) →
Artifacts). Versioned releases land in
[Releases](https://github.com/fatplatypus0/senqua/releases) automatically whenever
the `version` in `package.blood` changes and reaches `main` (each version is
published once; existing tags are skipped):

```sh
gh release download v0.1.0 -R fatplatypus0/senqua -p senqua-linux-x86_64
chmod +x senqua-linux-x86_64
./senqua-linux-x86_64 --version
```

The binary still needs the playback tools on your PATH: `yt-dlp` (with `deno`
available), `ffmpeg`, and `aplay` (alsa-utils).

## Run

You need `yt-dlp` (with `deno` available — yt-dlp runs YouTube's player JS for
nsig), `ffmpeg`, and `aplay` on your PATH.

```sh
blood pkg lock
blood check .
blood test .
blood build .
# then, with the built binary:
senqua "adas sunset driver"
```

Or straight from source: `blood run` is for single files, so use `blood build .`
and run the produced binary. `senqua --version` prints the version (this is also
what CI's memory proof runs under `/usr/bin/time -v`).

## Notes and v1 limits

- Search uses yt-dlp's `ytsearchN:` form: the same flat-entry JSON as a
  `music.youtube.com` search URL, without hand-rolling URL percent-encoding.
- In-app search is not in v1: the query comes from the command line.
- Volume is an ffmpeg filter, so it applies on the next (re)start; senqua
  restarts the pipeline at the current position (one short buffer gap).
- Shuffle is a deterministic forward walk, not a seeded RNG pick.
- Resolve happens in the watcher task, so the UI stays responsive; the status
  line shows `resolving` while doors are tried.
