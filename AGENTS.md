# AGENTS.md — working on senqua

Rules for AI agents (and humans) changing this repository. The language is
**Rust** (edition 2021, MSRV 1.74); the UI is ratatui 0.29.

## Hard workflow rules

1. **No hunches.** Every external API used (std, crate, or protocol constant)
   must come from real source reads (GitHub tags of the crate repos, yt-dlp
   master) or be proven by a unit test. `port/README.md` carries the
   provenance ledger — extend it when you add new external facts.
2. **CI is the compiler** for agents without a local toolchain: push a branch,
   open a PR, and let the `CI` workflow (build → test → clippy `-D warnings`
   → memory proof) arbitrate. Fix and re-push; never leave a red PR. Step
   failures surface as `::error::` annotations (log blobs are unreachable from
   the sandbox; read them with the check-runs annotations API).
3. The executable port `port/state_sim.py` mirrors `src/state.rs`. When you
   change state-machine behavior, change both and keep them passing together
   (`python3 port/state_sim.py` runs with no toolchain).
4. Finish every change with build, test, and clippy green; the memory proof
   must stay inside the 5–20 MB RSS target.

## Files

| File | Role |
|---|---|
| `src/main.rs` | argv (`--version`/`--help`/query) |
| `src/state.rs` | `Track`/`Player`, pure logic — **no I/O** |
| `src/search.rs` | yt-dlp flat search → `Track`s |
| `src/stream.rs` | three anonymous doors; direct-spawn pipeline + signalling |
| `src/ui.rs` | TUI draw + keys; mutates `Player`, sends `Cmd` |
| `src/watcher.rs` | the only thread that spawns/signals processes |
| `src/app.rs` | channel wiring + ratatui event loop |
| `port/` | Blood→Rust mapping, provenance ledger, executable state port |

## Architecture invariants

- **Anonymous only.** No cookies, no accounts, no browser data. Visitor data
  comes from `responseContext.visitorData` of the server's own response and
  lives in memory. `--ignore-config` is always passed to yt-dlp.
- **Door order is fixed:** innertube VISIONOS → yt-dlp `visionos` → yt-dlp
  default. Failures fall through, never abort.
- **Only the watcher thread touches processes.** Keys and messages send `Cmd`
  requests over channels; the watcher resolves and runs the pipeline (direct
  ffmpeg→aplay spawn, signalled by pid via `libc::kill`).
- **Generation counter:** every intentional transport change bumps
  `Player.gen`; watcher notifications carry the generation that started them,
  so stale notifications are ignored.
- Keep the player process allocation-light: heavy work belongs to the external
  tools. CI proves RSS on `--version` every run.

## Rust pitfalls worth remembering

- `clippy -D warnings` is the gate: no `len() == 0` (use `is_empty()`), no
  needless returns, bundle long parameter lists into structs, `Default` when
  you add `pub fn new()`.
- ratatui re-exports crossterm: use `ratatui::crossterm::event::*` so the
  backend and your events share one crate instance.
- ureq 2: `.set(header, value)` never fails; `send_string` returns
  `Result<Response, ureq::Error>`; `into_json` returns `io::Result`; match both
  `Error::Status` and `Error::Transport` explicitly.
- serde: `Option<T>` fields default to `None` on missing keys — structure the
  innertube/yt-dlp types so unknown shapes can never panic.
- The CI event loop redraws on every `event::poll` timeout (200 ms) — that is
  the tick mechanism; don't add threads for redraws.

## Release flow

The `Release` workflow publishes a Linux x86-64 binary to GitHub Releases
whenever the `version` in `Cargo.toml` changes and reaches `main`. It tests,
builds, computes a SHA256SUMS.txt, and creates the `v$VERSION` release —
unless that tag already exists, in which case it skips. To cut a release:
bump `version`, merge, wait for the workflow. Every CI run also uploads the
binary as the `senqua-linux-x86_64` artifact.
