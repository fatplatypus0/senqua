# Ports: provenance ledger and executable ports

senqua's history: sonavelt (Rust, original) → Blood rewrite (v0.1.0) → this
Rust GUI rewrite (v0.2.0 TUI → v0.3.0 GUI). Same name, same idea
(super-light anonymous YouTube Music client), same architecture — the GUI era
adds an in-app search, a persisted library, cover art and synced lyrics.

This directory documents the port: what maps to what, and the exact
provenance of every external fact. Two executable ports run without any
toolchain:

```
python3 port/state_sim.py    # player state machine (mirrors src/state.rs)
python3 port/lyrics_sim.py   # LRC parsing, active line, title cleanup, record picking
```

(The v0.4.0 UI round added no state-machine logic — same ports, still passing.)

Both passed before the Rust code was compiled; `cargo test` must keep
agreeing with them.

## Module mapping (TUI v0.2.0 → GUI v0.3.0)

| v0.2.0 (TUI) | v0.3.0 (GUI) | Notes |
|---|---|---|
| `src/ui.rs` (ratatui draw+keys) | `src/ui.rs` + `src/app.rs` (egui panels) | panels: playbar (bottom), lyrics (right, 330 px), central tabs |
| — | `src/lyrics.rs` | LRC parse + active-line lookup |
| — | `src/net.rs` | worker thread: LRCLIB lyrics, cover art, in-app search |
| — | `src/art.rs` | thumbnail URL + decode + texture cache |
| — | `src/library.rs` | persisted likes/history (XDG data dir JSON) |
| `src/state.rs` | `src/state.rs` | + queue ops: add/append/remove/move/clear |
| `src/search.rs` | `src/search.rs` | now called from the net worker; 25 results |
| `src/stream.rs`, `src/watcher.rs` | unchanged | three anonymous doors + pipeline lifecycle |
| `src/util.rs` | `src/util.rs` | + RFC 3986 `query_value` percent-encoding |

## GUI design invariants

- Same playback engine and anonymity model as v0.2.0/v0.1.0 (three doors,
  no cookies, `--ignore-config`, regional walls not bypassed).
- Only the watcher thread touches playback processes; only the net worker
  thread touches network fetches; the UI thread never blocks.
- Lyrics: synced lines painted centered via a computed `dx` (never galley
  halign — egui centers galleys around the paint origin); clicks count only
  inside the painted text rect (the v0.1 "text-rect-only clicks" behaviour);
  the active line auto-scrolls once per change, centered.
- Volume/seek sliders preview while dragging and apply on release (one
  pipeline restart — volume is an ffmpeg filter).
- Library saves on every change to `$XDG_DATA_HOME/senqua/library.json`
  (or `$HOME/.local/share/senqua/`), history deduped and capped at 200.

## Provenance ledger (no hunches)

| Fact | Source |
|---|---|
| eframe 0.38.1 `App` trait: **required method is `fn ui(&mut self, ui: &mut egui::Ui, frame: &mut Frame)`** (not `update(&ctx)`); `run_native(name, NativeOptions, creator)`; `NativeOptions { viewport, renderer, .. }`; `Renderer::Glow` | `emilk/egui` tag `0.38.1`: `crates/eframe/src/epi.rs` (App trait line 164, `fn ui` line 197, NativeOptions line 325, Renderer line 667) + `examples/hello_world/src/main.rs` |
| egui 0.38.1 panels: **`Panel::show(self, ui: &mut Ui, ...)`** (unified Panel struct, takes the root `&mut Ui`, not `&Context`); `TopBottomPanel::bottom("id")`, `SidePanel::right("id")`, `.exact_size(f32)` (width for vertical panels, height for horizontal) | `crates/egui/src/containers/panel.rs` (Panel struct fields line 214+, `show` line 425/1370, `exact_size` line 408, constructors line 249+) |
| `ui.input(\|i\| i.key_pressed(Key::Q))` is the official single-key pattern; `InputState::key_pressed` line 767; `Key` enum includes all letters + `Space`/`Enter`/arrows | `examples/keyboard_events/src/main.rs` line 36; `crates/egui/src/input_state/mod.rs`; `crates/egui/src/data/key.rs` (`Q` line 138, `Space` line 19) |
| `ui.scroll_to_rect(rect, Option<Align>)` line 1649 | `crates/egui/src/ui.rs` |
| `Painter::layout_no_wrap` line 503, `Painter::galley(pos, galley, fallback_color)` line 529 (three args) | `crates/egui/src/painter.rs` |
| `ColorImage::from_rgba_unmultiplied([usize; 2], &[u8])` line 120 | `crates/epaint/src/image.rs` |
| `ui.image(source: impl Into<ImageSource>)` line 2283; `Image::new`/`.max_size` lines 64/151; `ImageSource: From<T> where T: Into<SizedTexture>` line 818; **`SizedTexture: From<&TextureHandle>`** (via `from_handle`) | `crates/egui/src/widgets/image.rs`, `crates/egui/src/load.rs` (lines 481-494) |
| `Response::{clicked, interact_pointer_pos, has_focus, lost_focus, dragged, drag_stopped, changed, is_pointer_button_down_on}` | `crates/egui/src/response.rs` (lines 188/631/405/450/471/511/523/680) |
| `Slider::new(&mut Num, range)` line 77, `.text/.show_value` lines 119/279 | `crates/egui/src/widgets/slider.rs` |
| `TextEdit::singleline(&mut dyn TextBuffer)` line 127, `.hint_text` 224, `.desired_width` 340 | `crates/egui/src/widgets/text_edit/builder.rs` |
| `Button::new(impl IntoAtoms)` line 60, `.small()` 174; `ui.button/heading/strong/selectable_value/horizontal_centered/push_id/monospace/weak` | `crates/egui/src/widgets/button.rs`, `crates/egui/src/ui.rs` |
| `Painter::rect_filled(rect, rounding, color)` accepts `impl Into<CornerRadius>`; **`CornerRadius: From<f32>`** line 41 | `crates/epaint/src/corner_radius.rs` |
| `ctx.load_texture(name, image, TextureOptions)` line 2833; `ctx.set_visuals`; `ctx.request_repaint_after`; `TextureOptions::LINEAR` | `crates/egui/src/context.rs`, `crates/epaint/src/image.rs` |
| eframe Linux build/run needs `libxcb-render0-dev libxcb-shape0-dev libxcb-xfixes0-dev libxkbcommon-dev libssl-dev`; default renderer is wgpu — **glow is opt-in** (`feature "glow"` + `NativeOptions::renderer`) | `crates/eframe/README.md` at `0.38.1`; `crates/eframe/Cargo.toml` `[features] default` |
| eframe features used: `default-features = false` + `glow, default_fonts, clipboard, links, x11, wayland` (feature names from the default list) | `crates/eframe/Cargo.toml` at `0.38.1` |
| LRCLIB: `GET /api/get` requires `track_name` + `artist_name` (validated non-empty), optional `album_name`/`duration`; `GET /api/search` accepts `q`/`track_name`/`artist_name`/`album_name`; records serialise **camelCase** `plainLyrics`/`syncedLyrics`/`duration`; both routes mounted under `/api` | `tranxuanthang/lrclib` `main`: `server/src/routes/get_lyrics_by_metadata.rs`, `server/src/routes/search_lyrics.rs`, `server/src/router.rs` (`.nest("/api", ...)`) |
| Cover art: `https://i.ytimg.com/vi/{video_id}/{name}.jpg` construction, `hqdefault` among the standard variants | `yt-dlp/yt-dlp` master `yt_dlp/extractor/youtube/_video.py` lines 4274-4284 |
| `image` crate 0.25.10 (latest 0.25.x); `load_from_memory`, `to_rgba8`, `DynamicImage::write_to` (round-trip test) | `image-rs/image` tags; stable 0.25 API |
| ureq 2.12.1: `.get(url).set(h,v).timeout(d).call()`, `Request::query` line 382, `Response::{status, into_reader, into_string, into_json}` lines 149/284/456/532 | `algesten/ureq` tag `2.12.1`: `src/request.rs`, `src/response.rs` |
| Playback engine (three anonymous doors, VISIONOS constants, visitor bootstrap via `responseContext.visitorData`, libc signalling, direct ffmpeg→aplay spawn) | carried over from v0.2.0 — see the v0.2.0 ledger rows in git history (`yt-dlp/yt-dlp` master `_base.py` lines 313-328 + 970-1023; `rust-lang/libc` `src/unix/mod.rs` kill line 1312) |

## v0.4.0 additions (limusic-style UI, .deb, glibc pin)

| Fact | Source |
|---|---|
| `ViewportBuilder::with_icon(impl Into<Arc<IconData>>)` line 440; `IconData { rgba, width, height }` (square, multiples of 4) lines 189-199 | `emilk/egui` tag `0.38.1` `crates/egui/src/viewport.rs` |
| `egui::Panel::left/right/top/bottom(id_salt)` — 0.38 unified the panel API (no `TopBottomPanel`/`SidePanel`); confirmed by compiler error, then `Panel::left` line 253 / `right` 260 / `bottom` 277 of `containers/panel.rs` | `crates/egui/src/containers/panel.rs` |
| `Button::{image, fill, min_size, corner_radius}` lines 102/156/217/224 (circular play button = `.fill(ACCENT).corner_radius(21).min_size(42)`) | `crates/egui/src/widgets/button.rs` |
| `RichText::{size, heading, strong, weak, color}` lines 148/233/252/259/320 (defined in `widget_text.rs`) | `crates/egui/src/widget_text.rs` |
| `Label::new(impl Into<WidgetText>)` line 35, `.truncate()` line 71 | `crates/egui/src/widgets/label.rs` |
| `egui::Grid::new(id_salt)` line 378, `.num_columns(n)` 404, `.min_col_width(f32)` 427, `.spacing(Vec2)` 454, `.show(ui, ...)` 492; rows end with `ui.end_row()` (doc example lines 350-359) | `crates/egui/src/grid.rs` |
| `ui.horizontal_wrapped` line 2626; `ui.weak`/`monospace`/`spinner`/`push_id` | `crates/egui/src/ui.rs` |
| `Painter::text(pos, anchor: Align2, text, font_id, color)` lines 469-477; `Align2::CENTER_CENTER` line 167 | `crates/egui/src/painter.rs`, `crates/emath/src/align.rs` at `0.38.1` |
| `Image::corner_radius(impl Into<CornerRadius>)` line 256 (rounded cover cards) | `crates/egui/src/widgets/image.rs` |
| Build runners pinned to `ubuntu-24.04` (glibc 2.39) after a real breakage: a 2.43-glibc binary failed on a Zorin 18 (noble) system | user install log (`GLIBC_2.43' not found`) + GitHub runner images docs |
| .deb layout: `/usr/bin/senqua`, `/usr/share/applications/senqua.desktop`, `/usr/share/icons/hicolor/{32,64,128,256,512}x{...}/apps/senqua.png`, `/usr/share/doc/senqua/copyright`, `DEBIAN/control` (Depends ffmpeg+alsa-utils, Recommends yt-dlp, Suggests deno); `dpkg-deb --build --root-owner-group` | Debian Policy menu/desktop-entry conventions; `dpkg-deb(1)` |
| limusic UI reference (layout inspiration only — sidebar pills, greeting + mood chips, cover-card rows, bottom play bar): seen in its banner screenshot; no code copied (limusic is GPUI; senqua is egui, GPL-3.0 vs MIT) | `SimoHypers/limusic` README + banner (`assets/docs/limusic-github-image.png`) |

## v0.5.0 additions (self-updater)

| Fact | Source |
|---|---|
| `GET /repos/{owner}/{repo}/releases/latest` (anonymous, `User-Agent` required, `Accept: application/vnd.github+json`) returns `{ tag_name, assets: [{ name, browser_download_url }] }` — verified **live** against `fatplatypus0/senqua` v0.4.0 | GitHub REST API, called in-session |
| Anonymous API rate limit 60 req/h per IP; senqua polls 12 req/h (startup + 5 min) | GitHub REST API docs (rate limiting) |
| `ctx.send_viewport_cmd(&self, command: ViewportCommand)` context.rs:4585; `ViewportCommand::Close` viewport.rs:1090 | `emilk/egui` tag `0.38.1` |
| Writing a running executable fails with `ETXTBSY` — install by staging `<exe>.new` then `rename(2)` (replaces the directory entry; the running process keeps the old inode) | POSIX/Linux semantics; design note in `src/update.rs` |
| `sha256sum --check --strict --ignore-missing SHA256SUMS.txt` verifies only the downloaded asset(s) | coreutils `sha256sum(1)` (GNU, ≥ 8.25 for `--ignore-missing`) |
| `pkexec apt-get install -y <local .deb>` — apt ≥ 1.1 accepts local deb paths and resolves deps; pkexec shows the desktop polkit dialog | apt (Debian) changelog; polkit docs |
| Release-asset naming pinned: `senqua_{ver}_amd64.deb`, `senqua-linux-x86_64`, `SHA256SUMS.txt` | our `.github/workflows/release.yml` |

## v0.6.0 additions (the limusic UI, fonts, icons, karaoke words)

Every token below is transcribed from limusic's own sources
(`SimoHypers/limusic`, branch `main`), then converted/ported:

| Fact | Source |
|---|---|
| Palette (dark, default preset, `--hue: 326`): `--background oklch(0.145 0.008 326)` → `#0c090c`, `--card 0.212 0.019 326` → `#1d161d`, `--sidebar 0.21 0.006 326` → `#1a171a`, `--secondary 0.274 0.006 326` → `#292629`, `--muted-foreground 0.711 0.019 326` → `#a89ea8`, `--foreground 0.985` → `#fafafa`, `--primary oklch(0.455 0.188 13.697)` → `#a50036`, `--sidebar-primary oklch(0.645 0.246 16.439)` → `#ff2056` (the pink), `--primary-foreground` → `#fff1f2`, `--border` white 10% | `native/src/theme.css` lines 5-17 (default) and the `.dark` block (lines 63-95); oklch→sRGB by Björn Ottoson's algorithm, verified by `port/ui_sim.py` |
| Play-bar: `CARD_H 68, CARD_TOP 8, CARD_SIDE 12, COVER = CARD_H-24, PLAY 32, CHIP 28, NEAR 28`; strip `BAR_H = CARD_H+CARD_TOP+CARD_SIDE = 88`; title 14px semibold, artist 12px (`text_xs`); seek row `1.25rem` | `native/src/ui/bar.rs` lines 55-72, `native/src/ui/mod.rs` line 115, title block bar.rs:830-880 |
| Sidebar `WIDE = 240`; nav item = 18px icon + `text_sm` (14) name in a rounded pill | `native/src/ui/sidebar.rs` lines 47, 983-1067 |
| Cards: `CARD_W 160, PICK_W 192, PICK_TEXT 72, LIST_H 64, LIST_ART 48, WIDE_W 256`; badge text 10.5px; card title `text_lg`, sub `text_xs` white/75% | `native/src/ui/cards.rs` lines 41-74, 550-555, 649-655 |
| Home: greeting 36px/40px line-height on the playing cover's light; chips row; Top picks = tall cards; shelves as headers | `native/src/ui/home.rs` lines 892-942, 1-2 |
| Fonts: body = Oxanium (`--font-sans`), headings/lyrics = IBM Plex Sans (`--font-heading`); bundled as static 400/500/600/700 TTFs under OFL (license files shipped alongside) | `native/src/theme.css` lines 51-52 + `native/assets/fonts/` (Oxanium-*.ttf, IBMPlexSans-*.ttf, OFL-*.txt) |
| Icons: Material Icons, `MaterialIcons-Regular.ttf` (Apache-2.0), addressed by codepoint from `font/MaterialIcons-Regular.codepoints` (play_arrow e037, pause e034, skip_next e044, skip_previous e045, shuffle e043, repeat e040, repeat_one e041, favorite e87d, favorite_border e87e, search e8b6, home e88a, library_music e030, queue_music e03d, volume_up e050, volume_off e04f, lyrics ec0b, music_note e405, graphic_eq e1b8, chevron_left e5cb, add e145, history e889, close e5cd, arrow_upward e5d8, arrow_downward e5db). Codepoints, not ligatures: egui's rasterizer does no GSUB | `google/material-design-icons` `font/` at `master`; LICENSE shipped at `assets/fonts/LICENSE-MaterialIcons.txt` |
| egui 0.38.1 font API: `FontData::from_static` (font_data.rs:31), `FontTweak` (font_tweak.rs:12, Default :101), `FontDefinitions { font_data, families }` (font_definitions.rs:47-59), `FontFamily::Name(Arc<str>)` (font_id.rs:80), `Context::set_fonts` (context.rs:2524), `set_visuals_of(Theme, visuals)` (context.rs:2710); Visuals fields panel_fill/window_fill/extreme_bg_color/faint_bg_color/selection/widgets (visuals.rs:66-111), `Widgets::{noninteractive, inactive, hovered, active}` + `WidgetVisuals::{bg_fill, bg_stroke, fg_stroke}` (widget_visuals.rs:11-72), `Stroke::NONE` (epaint/src/stroke.rs:20) | `emilk/egui` tag `0.38.1` |
| egui 0.38.1 layout APIs used this round: `Ui::allocate_rect` (ui.rs:1506), `allocate_ui(Vec2, …)` (ui.rs:1558), `set_height` (ui.rs:861), `columns(n, |uis: &mut [Ui]|)` (ui.rs:2788), `centered_and_justified` (ui.rs:2743), `Response::request_focus` (response.rs:455), `secondary_clicked` (response.rs:215), `Mesh::{colored_vertex, add_triangle(a,b,c)}` (mesh.rs:169/179), `Shape::mesh(impl Into<Arc<Mesh>>)` (shapes/shape.rs:391), `Margin::same(i8)/symmetric(i8,i8)` (epaint margin.rs:23-29), `Painter::circle_filled` (painter.rs:356), `TextureHandle::id()` (epaint texture_handle.rs:64), `TextEdit::font(impl Into<FontSelection>)` (builder.rs:264) | `emilk/egui` tag `0.38.1` |
| Enhanced LRC (word-synced): `<mm:ss.xx>` tags inside a line mark the words after them; the text before the first tag starts at the line's time; lines without tags are not word-synced | mirrored in `src/lyrics.rs::parse_words` + `port/ui_sim.py::parse_words` |
| Covers: `mqdefault` = 320×180 16:9, no letterbox bars (cards/thumbs); `hq720` = 1280×720 16:9 (player's big cover, 404s sometimes → mqdefault fallback) | yt-dlp `_video.py` thumbnail pattern + YouTube thumbnail CDN naming |
| `saturating_sub`/`abs_diff` removed in favor of plain layout math in ui.rs (clippy) | CI clippy run |

## v0.6.1 fixes (the tofu-screenshot round)

| Fact | Source |
|---|---|
| egui's builtin font names are feature-dependent: with `monochrome_emoji_fonts` `["Ubuntu-Light", "egui-icons", "NotoEmoji-Regular", "emoji-icon-font", "Hack"]`, else `["Ubuntu-Light", "egui-icons", "Hack"]` — so `fonts.rs` reads them from `FontDefinitions::default()` at runtime instead of hardcoding | `epaint/src/text/font_definitions.rs:210-228` (`builtin_font_names`) at tag `0.38.1` |
| A `FontFamily::Name` that is not in `FontDefinitions::families` renders every glyph as missing (tofu) — `FontProvider::fonts_for_family` returns no fonts for it | `epaint/src/text/font_definitions.rs:237-242` |
| **Mesh/painter vertex colors are "sRGBA with premultiplied alpha"** — an unmultiplied wash fed into a `Mesh` renders far stronger than intended (the v0.6.0 hard red hero banner); `theme::pm()` converts | `epaint/src/mesh.rs:22` (field `color` doc) |
| `Color32::from_rgba_premultiplied` is `const` (usable in const contexts) | `ecolor/src/color32.rs:122` |
| All senqua Material-Icons codepoints re-verified against the upstream `.codepoints` file (home e88a, search e8b6, queue_music e03d, library_music e030, play_arrow e037, pause e034, skip_next e044, skip_previous e045, shuffle e043, repeat e040, repeat_one e041, favorite e87d, favorite_border e87e, volume_up e050, volume_off e04f, lyrics ec0b, music_note e405, chevron_left e5cb, add e145, close e5cd, arrow_upward e5d8, arrow_downward e5db) | `google/material-design-icons` `font/MaterialIcons-Regular.codepoints` at `master` |
| Card rows stretch to fill the window (`pick_grid`: `card_w = min((avail-(per-1)*gap)/per, PICK_W*1.25)`) — mirrors limusic's full-width shelves | our `ui.rs` + `port/ui_sim.py::card_width` |

## Invariants kept from earlier versions

- Anonymous only: no cookies, no accounts, in-memory visitor data,
  `--ignore-config` always. Regional walls are not bypassed.
- Door order is fixed: innertube VISIONOS → yt-dlp `visionos` → yt-dlp
  default. Failures fall through, never abort.
- Only the watcher thread touches playback processes; the UI talks via
  channels.
- Generation counter: every intentional transport change bumps `Player.gen`;
  stale watcher notifications are ignored.
- Memory: the CI memory proof reports RSS on `--version` every run (a GUI
  window needs a display, so CI measures the `--version` path; the target
  stays 5–20 MB and the number is reported honestly).
