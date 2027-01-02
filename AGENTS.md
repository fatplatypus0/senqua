# AGENTS.md — working on senqua

Rules for AI agents (and humans) changing this repository. The language is
**Rust** (edition 2021, MSRV 1.74); the GUI is **egui 0.38 / eframe** (glow
renderer). senqua is a desktop client: search, queue, library, cover art,
synced lyrics.

## Hard workflow rules

1. **No hunches.** Every external API used (std, crate, or protocol constant)
   must come from real source reads (GitHub tags of the crate repos, yt-dlp
   master, the lrclib server source) or be proven by a unit test.
   `port/README.md` carries the provenance ledger — extend it when you add
   new external facts.
2. **CI is the compiler** for agents without a local toolchain: push a branch,
   open a PR, and let the `CI` workflow (build → test → clippy `-D warnings`
   → memory proof) arbitrate. Fix and re-push; never leave a red PR. Step
   failures surface as `::error::` annotations (log blobs are unreachable from
   the sandbox; read them with the check-runs annotations API). CI installs
   the eframe Linux dev packages before building.
3. The executable ports `port/state_sim.py` (state machine) and
   `port/lyrics_sim.py` (LRC + title cleanup + record picking) mirror the
   Rust modules. When you change those behaviors, change both and keep them
   passing together (they run with no toolchain: `python3 port/*.py`).
4. Finish every change with build, test, and clippy green; the memory proof
   reports RSS on `--version` every run.

## Files

| File | Role |
|---|---|
| `src/main.rs` | argv (`--version`/`--help`/query) + `run_native` (Renderer::Glow) |
| `src/state.rs` | `Track`/`Player`, pure logic — **no I/O** |
| `src/search.rs` | yt-dlp flat search → `Track`s |
| `src/stream.rs` | three anonymous doors; direct-spawn pipeline + signalling |
| `src/lyrics.rs` | LRC parsing + active-line lookup (pure, tested) |
| `src/net.rs` | worker thread: LRCLIB lyrics, cover art, search jobs |
| `src/art.rs` | thumbnail URL, image decode, texture cache |
| `src/library.rs` | persisted likes/history (XDG data dir JSON) |
| `src/ui.rs` | egui panels + actions (methods on `SenquaApp`), `UiState` |
| `src/theme.rs` | limusic-derived tokens (palette/metrics/fonts/icons), nav/chip/card/gradient helpers |
| `src/fonts.rs` | font registration (Oxanium/IBM Plex/Material Icons as named families), dark visuals |
| `src/update.rs` | self-updater: GitHub Releases poll, checksum-verified download, pkexec/apt or in-place install |
| `packaging/deb.sh` | builds the Debian package (binary + desktop entry + hicolor icons) |
| `senqua.desktop` | the app-menu entry shipped in the .deb |
| `assets/` | the app icon (512 px master + `assets/icons/` hicolor set) |
| `src/app.rs` | struct, eframe `App::ui`, channel polling, shortcuts |
| `src/watcher.rs` | the only thread that spawns/signals playback processes |
| `port/` | mapping, provenance ledger, executable ports |

## Architecture invariants

- **Anonymous only.** No cookies, no accounts, no browser data. Visitor data
  comes from `responseContext.visitorData` of the server's own response and
  lives in memory. `--ignore-config` is always passed to yt-dlp.
- **Door order is fixed:** innertube VISIONOS → yt-dlp `visionos` → yt-dlp
  default. Failures fall through, never abort.
- **Thread ownership is strict:** the UI thread never blocks (network and
  processes live in the watcher + net worker threads); all cross-thread talk
  uses `Cmd`/`Msg`/`Job`/`Update` channels; generation counters filter stale
  notifications.
- **Lyrics behaviours to preserve:** centered lines via a computed `dx`
  (never galley halign); click-to-seek counts only inside the painted text
  rect; the active line auto-scrolls once per change.
- **Sliders preview while dragging, apply on release** (one pipeline restart).
- Keep the player process allocation-light: heavy work belongs to the external
  tools. CI reports RSS every run.

## egui 0.38 pitfalls worth remembering

- **`eframe::App`'s required method is `fn ui(&mut self, ui: &mut Ui, frame)`**
  — there is no `update(&ctx)`; panels then take that root `&mut Ui`
  (`CentralPanel::default().show(ui, |ui| ...)`), not `&Context`.
- Use `SidePanel::right("id").exact_size(330.0)` — in 0.38 `exact_size` covers
  both axes of the unified `Panel` (there is no `exact_width`).
- `ui.input(|i| i.key_pressed(Key::Space))` is the official single-key
  pattern; `Key` has all letters.
- Center galleys via a computed `dx` (`layout_no_wrap` + `painter.galley`);
  galley `Align::Center` centers around the paint origin, not the row.
- `CornerRadius: From<f32>`, so `rect_filled(rect, 6.0, color)` is fine;
  `SizedTexture: From<&TextureHandle>`, so `ui.image(&tex)` works.
- Sliders: gate apply-on-release on `drag_stopped()` plus
  `(!dragged() && !is_pointer_button_down_on())` to catch click-and-release
  without drag.
- `clippy -D warnings` is the gate: no `len() == 0`, no needless returns,
  `Default` when you add `pub fn new()`, `.ok()?` over manual `match`.
- ureq 2: `.set(header, value)` never fails; `send_string`/`call` return
  `Result<Response, ureq::Error>`; `into_json` returns `io::Result`;
  `status()` is a plain `u16` check for LRCLIB's 200-or-404 contract.
- serde: `Option<T>` fields default to `None` on missing keys — structure the
  innertube/yt-dlp/LRCLIB types so unknown shapes can never panic.

## UI invariants (v0.6.0, limusic-derived)

- **Every `FontFamily::Name` used in `theme.rs` must be registered in
  `fonts.rs::definitions()`** — in v0.6.0 the `icons` family was named but
  never registered and every icon rendered as tofu; the fonts.rs unit tests
  fail on any unregistered family now.
- **The builtin emoji font must stay at the end of every fallback chain**
  (`fonts.rs::builtin_fallbacks()` reads egui's own `FontDefinitions` so it
  follows the `monochrome_emoji_fonts` feature) — emoji in titles are tofu
  without it.
- **Painter/mesh colors are premultiplied** (epaint mesh.rs:22): washes over
  meshes/fills go through `theme::pm()`, never `theme::wash()` (unmultiplied
  — it rendered the home hero as a hard red banner). `port/ui_sim.py::pm`
  mirrors the math.

- Palette constants come from limusic's `theme.css` via oklch→sRGB;
  `port/ui_sim.py` recomputes them and asserts equality — never hand-pick a
  color without adding it there.
- Icon glyphs are **Material Icons codepoints** (`\u{e0xx}`), not ligatures:
  egui's rasterizer does no GSUB. Add new icons from
  `font/MaterialIcons-Regular.codepoints` only.
- Fonts are registered as named families (`oxanium-med`, `plex-semi`, …);
  address weights with `theme::text(s, size, family, color)`, never `strong`
  (no bold face is wired to egui's strong handling).
- The karaoke word parser (`lyrics.rs::parse_words`) treats `<mm:ss.xx>` tags
  as marking the words after them; keep `port/ui_sim.py::parse_words` in sync.
- Panel order each frame: sidebar, topbar, (playbar + lyrics panel unless
  Tab::Player), central. The player view hides the bottom/right panels.

## Self-update invariants

- `update.rs` checks `api.github.com/repos/fatplatypus0/senqua/releases/latest`
  anonymously (UA required), startup + every 300 s + on `Cmd::Manual`.
- Downloads always go with `SHA256SUMS.txt` and are verified with
  `sha256sum --check --strict --ignore-missing` **before** any install step.
- .deb installs use `pkexec apt-get install -y <file>`; raw-binary installs
  stage to `<exe>.new` then `rename` (never write a running file — ETXTBSY).
- A release is only offered when `is_newer(CARGO_PKG_VERSION, tag)`; equality
  never nags. The checker thread dies with its channel (or process exit).

## Packaging & compat

- The .deb (built by `packaging/deb.sh` in CI) ships `/usr/bin/senqua`, the
  desktop entry, and `assets/icons/` into `/usr/share/icons/hicolor/...`.
- **Runners are pinned to ubuntu-24.04** (CI and Release) so binaries require
  glibc 2.39 — matching Ubuntu 24.04+/Debian 13+/Zorin 18. Never build release
  binaries on a newer runner: it embeds a newer glibc requirement and users
  get `version 'GLIBC_2.xx' not found`.
- Window icon comes from the embedded 512 px PNG (`with_icon`, `IconData`).

## Release flow

The `Release` workflow publishes a Linux x86-64 binary to GitHub Releases
whenever the `version` in `Cargo.toml` changes and reaches `main`. It tests,
builds, computes a SHA256SUMS.txt, and creates the `v$VERSION` release —
unless that tag already exists, in which case it skips. To cut a release:
bump `version`, merge, wait for the workflow. Every CI run also uploads the
binary as the `senqua-linux-x86_64` artifact.
