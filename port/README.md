# Ports: Blood → Rust mapping and the verification ledger

senqua was first implemented in Blood (PR #5, released as v0.1.0), then
rewritten in Rust per the owner's decision — same name, same idea
(super-light anonymous YouTube Music player), same architecture. This
directory documents the port: what maps to what, and the exact provenance of
every external fact. `state_sim.py` is an executable port of the state machine
that runs without any toolchain.

## Executable port

```
python3 port/state_sim.py
```

Mirrors `src/state.rs` one-to-one (time formatting, queue navigation, elapsed
clock, generation filtering, progress bar, ffmpeg gain strings, seek clamping)
and asserts the same invariants the Rust unit tests assert. It passed before
the Rust code was ever compiled; `cargo test` must keep agreeing with it.

## Module mapping

| Blood (v0.1.0) | Rust (v0.2.0) | Notes |
|---|---|---|
| `package.blood` | `Cargo.toml` | ratatui 0.29, crossterm via ratatui re-export, serde_json, ureq 2.12 (json), libc |
| `src/state.blood` | `src/state.rs` | `Track`/`Player`, gen counters, `elapsed_s`, `next_index`/`prev_index`, `on_msg` |
| `src/search.blood` | `src/search.rs` | yt-dlp `ytsearchN:` flat JSON lines → `Track`s |
| `src/stream.blood` | `src/stream.rs` | three anonymous doors + pipeline lifecycle |
| `src/uiv.blood` | `src/ui.rs` | draw + key handling (adds arrow keys, Ctrl-C) |
| `src/app.blood` | `src/app.rs` + `src/watcher.rs` | watcher loop extracted into its own module |
| `src/main.blood` | `src/main.rs` | argv (`--version`/`--help`/query) |

## Architecture deltas (deliberate improvements, idea unchanged)

1. **Direct child spawn instead of a shell pipeline.** Blood ran
   `sh -c 'ffmpeg … | aplay …'` through `setsid` with a pidfile. Rust spawns
   ffmpeg and aplay as real children and pipes stdout→stdin via
   `Stdio::from(ChildStdout)`. No shell → no URL-quoting hazards, no pidfile,
   and signalling targets the exact pids (`libc::kill` SIGSTOP/SIGCONT/SIGTERM/
   SIGKILL). Same UX: pause is instant, stop is clean.
2. **Visitor bootstrap follows yt-dlp exactly.** Blood guessed a
   `/youtubei/v1/visitor_id` endpoint. yt-dlp master never calls it: it takes
   `responseContext.visitorData` from the first API response and re-sends it as
   `X-Goog-Visitor-Id`. Door 1 now does precisely that (two-pass).
3. **Client constants updated to yt-dlp master** (`osVersion 26.5.23O471`,
   Safari 26.0 UA, `deviceMake`) instead of the older guesses.
4. **Status message for pipeline start** (`Msg::Started`) so the UI stops
   showing "resolving" as soon as the pipeline is actually up.

## Provenance ledger (no hunches)

| Fact | Source |
|---|---|
| ratatui 0.29.0: `ratatui::init/restore/DefaultTerminal`, `Frame::area`, `Paragraph::new/.style/.block`, `Line/Span::styled`, `Style::new().add_modifier` | `ratatui/ratatui` tag `v0.29.0`: `src/lib.rs` (re-exports line 336), `examples/hello_world.rs`, `examples/paragraph.rs`, `src/style.rs`, `src/text/{span,line}.rs` |
| ratatui default features include the crossterm backend; crossterm pinned 0.28.1 | `ratatui/ratatui` tag `v0.29.0` `Cargo.toml` (`[features] default`, `crossterm = 0.28.1`) |
| `ratatui::crossterm` re-export used instead of a separate dep | `examples/hello_world.rs` imports `ratatui::crossterm::event` |
| crossterm 0.28.1: `Event::Key`, `KeyEvent{code,modifiers,kind,state}`, `KeyEventKind::Press`, `enable_raw_mode/disable_raw_mode` | `crossterm-rs/crossterm` tag `0.28.1`: `src/event.rs` (lines 547, 700-760), `src/terminal.rs` (122/129) |
| ureq 2.12.1: `AgentBuilder::new().timeout_read/.timeout_write/.build()`, `agent.post(url).set(h,v).send_string(body) -> Result<Response, Error>`, `into_json::<T>() -> io::Result<T>`, `Error::{Status(u16,Response), Transport(Transport)}` | `algesten/ureq` tag `2.12.1`: `README.md`, `src/request.rs` (78/243/310), `src/response.rs` (532), `src/error.rs` (81) |
| ureq 2.12.1 default features are `tls` (rustls + webpki-roots) + `gzip`; `json` must be enabled explicitly | `algesten/ureq` tag `2.12.1` `Cargo.toml` `[features] default` |
| VISIONOS client constants: clientName/clientVersion 1.02/deviceMake Apple/deviceModel RealityDevice17,1/UA Safari 26.0/osName visionOS/osVersion 26.5.23O471/client name 101 | `yt-dlp/yt-dlp` master `yt_dlp/extractor/youtube/_base.py` lines 313-328 |
| `X-Goog-Visitor-Id` header and `responseContext.visitorData` bootstrap | `yt-dlp/yt-dlp` master `_base.py` lines 970-1023 (`_extract_visitor_data`, `generate_api_headers`) |
| `libc::kill(pid_t, c_int) -> c_int`; SIGSTOP/SIGCONT/SIGTERM/SIGKILL | `rust-lang/libc` `src/unix/mod.rs` (kill at line 1312) |
| `std::process` child spawn + `Stdio::from(ChildStdout)` piped into aplay; `Child::wait/id/kill` | stable std API (rust-lang/rust `library/std/src/process.rs`) |
| serde `Option` fields: missing JSON key → `None`; `null` → `None` | bedrock serde behavior; proven by `search.rs`/`stream.rs` unit tests on CI |
| Flat-entry fields `id/title/uploader/duration`, `Video{url, manifest_url}` | carried over from the documented sonavelt/Blood design; absent fields tolerated via `Option` |
| yt-dlp door args: `--ignore-config`, `--no-playlist`, `-j`, `--extractor-args youtube:player_client=visionos`; search `--flat-playlist -I 1:N` | carried over from the documented design (unchanged) |

## Invariants kept from the Blood version

- Anonymous only: no cookies, no accounts, in-memory visitor data,
  `--ignore-config` always. Regional walls are not bypassed.
- Door order is fixed: innertube VISIONOS → yt-dlp `visionos` → yt-dlp default.
  Failures fall through, never abort.
- Only the watcher thread touches processes; the UI thread talks via channels.
- Every intentional transport change bumps `Player.gen`; stale watcher
  notifications are ignored.
- Memory target 5–20 MB RSS, proven in CI with `/usr/bin/time -v`.
