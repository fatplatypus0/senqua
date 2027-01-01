//! GUI: the senqua desktop client, translated from limusic's UI sources
//! (`native/src/ui/{home,bar,cards,sidebar,detail}.rs` + `theme.css`): a
//! sidebar with nav pills and recents; a top bar with the global search
//! (Ctrl-K); a home screen with greeting + mood chips + Top picks cards;
//! search as a card grid; queue and library as list rows; an artist page
//! with a hero; a full-screen player with karaoke lyrics; and the floating
//! play-bar card. egui 0.38.1 APIs verified from source (port/README.md).
//! Actions are methods on `SenquaApp`.
use std::time::Instant;

use eframe::egui::{self, Align, Button, Color32, CornerRadius, FontId, Image, Key, Label, Rect, RichText, ScrollArea, Sense, Slider, Stroke, Vec2};

use crate::app::SenquaApp;
use crate::lyrics;
use crate::net;
use crate::state::{self, Track};
use crate::theme::{self, FG, MUTED_FG, ON_ACCENT};
use crate::watcher;

/// Which central view is visible.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Tab {
    Home,
    Search,
    Queue,
    Library,
    Artist,
    /// The full-screen player (cover + Queue/Lyrics tabs, image 3).
    Player,
}

/// Which half of the full-screen player's right column is shown.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub enum PlayerTab {
    #[default]
    Lyrics,
    Queue,
}

/// Which half of the library is shown.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub enum LibTab {
    #[default]
    Liked,
    History,
}

/// UI-only state: search box, tabs, lyrics cache, in-flight drags, artist
/// view data, home feed.
#[derive(Debug)]
pub struct UiState {
    pub search: String,
    pub last_query: String,
    pub tab: Tab,
    pub results: Vec<Track>,
    pub searching: bool,
    pub search_focused: bool,
    /// The mood chip feeding the home screen; `None` is "All".
    pub chip: Option<String>,
    /// Lyrics for `lyrics_for` (the current track), when loaded.
    pub lyrics: Option<lyrics::Lyrics>,
    pub lyrics_for: Option<String>,
    pub lyrics_loading: bool,
    pub active_line: Option<usize>,
    pub lyric_scrolled: Option<usize>,
    /// Seek slider value while the user is dragging it.
    pub seek_drag: Option<f64>,
    /// Volume slider value while the user is dragging it.
    pub vol_drag: Option<u64>,
    /// The artist view: whose songs and what a `{artist} songs` search sent.
    pub artist: Option<String>,
    pub artist_query: String,
    pub artist_results: Vec<Track>,
    pub artist_loading: bool,
    pub player_tab: PlayerTab,
    pub lib_tab: LibTab,
}

impl Default for UiState {
    fn default() -> Self {
        UiState {
            search: String::new(),
            last_query: String::new(),
            tab: Tab::Home,
            results: Vec::new(),
            searching: false,
            search_focused: false,
            chip: None,
            lyrics: None,
            lyrics_for: None,
            lyrics_loading: false,
            active_line: None,
            lyric_scrolled: None,
            seek_drag: None,
            vol_drag: None,
            artist: None,
            artist_query: String::new(),
            artist_results: Vec::new(),
            artist_loading: false,
            player_tab: PlayerTab::Lyrics,
            lib_tab: LibTab::Liked,
        }
    }
}

impl SenquaApp {
    // ------------------------------------------------------------ actions

    /// Runs a search through the net worker (never blocks the UI thread).
    pub fn do_search(&mut self) {
        let q = self.st.search.trim().to_string();
        if q.is_empty() {
            return;
        }
        self.st.last_query = q.clone();
        self.st.tab = Tab::Search;
        self.st.searching = true;
        let _ = self.tx_net.send(net::Job::Search { query: q });
    }

    /// Fills the home feed (chips / Top picks) without leaving the view.
    pub fn feed_search(&mut self, q: &str) {
        if q.trim().is_empty() {
            return;
        }
        self.st.last_query = q.to_string();
        self.st.searching = true;
        let _ = self.tx_net.send(net::Job::Search { query: q.to_string() });
    }

    /// The artist view: a `{artist} songs` search feeds the hero page.
    pub fn open_artist(&mut self, name: &str) {
        let name = name.trim();
        if name.is_empty() {
            return;
        }
        let q = format!("{name} songs");
        self.st.artist = Some(name.to_string());
        self.st.artist_query = q.clone();
        self.st.artist_results.clear();
        self.st.artist_loading = true;
        self.st.tab = Tab::Artist;
        let _ = self.tx_net.send(net::Job::Search { query: q });
    }

    /// Plays a track: jumps to it if it is already queued, else appends it.
    pub fn play_track(&mut self, t: &Track) {
        let idx = self
            .p
            .queue
            .iter()
            .position(|x| x.id == t.id)
            .unwrap_or_else(|| {
                self.p.queue.push(t.clone());
                self.p.queue.len() - 1
            });
        state::start_index(&mut self.p, idx, &self.tx_cmd);
    }

    /// Adds a track to the queue without playing it.
    pub fn add_to_queue(&mut self, t: &Track) {
        if state::add_track(&mut self.p, t.clone()) {
            self.p.status = "added to queue".to_string();
        } else {
            self.p.status = "already in queue".to_string();
        }
    }

    pub fn skip_next(&mut self) {
        if self.p.queue.is_empty() {
            return;
        }
        let n = state::next_index(&self.p);
        state::start_index(&mut self.p, n, &self.tx_cmd);
    }

    pub fn skip_prev(&mut self) {
        if self.p.queue.is_empty() {
            return;
        }
        let n = state::prev_index(&self.p);
        state::start_index(&mut self.p, n, &self.tx_cmd);
    }

    pub fn toggle_pause(&mut self) {
        if !self.p.playing {
            return;
        }
        if self.p.paused {
            self.p.started = Some(Instant::now());
            self.p.paused = false;
            let _ = self.tx_cmd.send(watcher::Cmd::Resume);
        } else {
            self.p.pos_s = state::elapsed_s(&self.p, Instant::now());
            self.p.started = None;
            self.p.paused = true;
            let _ = self.tx_cmd.send(watcher::Cmd::Pause);
        }
    }

    /// Seeks to an absolute position in seconds.
    pub fn seek_to(&mut self, secs: f64) {
        let pos = secs.round().max(0.0) as u64;
        state::restart_at(&mut self.p, pos, &self.tx_cmd);
    }

    /// Seeks relative to the current position.
    pub fn seek_delta(&mut self, delta: i64) {
        if !self.p.playing {
            return;
        }
        let e = state::elapsed_s(&self.p, Instant::now()) as i64;
        let mut pos = (e + delta).max(0) as u64;
        if let Some(t) = self.p.queue.get(self.p.cur) {
            if t.seconds > 0 && pos > t.seconds {
                pos = t.seconds;
            }
        }
        state::restart_at(&mut self.p, pos, &self.tx_cmd);
    }

    /// Sets the volume (0..=100); applies at the next pipeline restart.
    pub fn set_volume(&mut self, v: u64) {
        let v = v.clamp(0, 100);
        if v == self.p.volume {
            return;
        }
        self.p.volume = v;
        let pos = state::elapsed_s(&self.p, Instant::now());
        state::restart_at(&mut self.p, pos, &self.tx_cmd);
    }

    /// Likes/unlikes the track; returns the new state.
    pub fn toggle_like(&mut self, t: &Track) -> bool {
        let liked = self.lib.toggle_like(t);
        self.save_library();
        liked
    }

    pub fn clear_queue(&mut self) {
        state::clear_queue(&mut self.p, &self.tx_cmd);
    }

    /// One-click self-update: the checker thread downloads, verifies and
    /// installs; events land in `poll`.
    pub fn start_update(&mut self, rel: crate::update::Release) {
        if self.upd.busy {
            return;
        }
        self.upd.busy = true;
        self.upd.status = Some("starting…".to_string());
        let _ = self.tx_check.send(crate::update::Cmd::Apply(rel));
    }

    /// Relaunches senqua and closes this instance (after an update install).
    fn relaunch(&self, ctx: &egui::Context) {
        if let Ok(exe) = std::env::current_exe() {
            let _ = std::process::Command::new(exe).spawn();
        }
        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
    }

    /// The big cover for the player view, fetched once per track.
    pub fn request_big_cover(&mut self, id: &str) {
        if !self.big.matches(id) {
            let _ = self.tx_net.send(net::Job::Cover {
                id: id.to_string(),
                big: true,
            });
        }
    }

    // ------------------------------------------------------------ sidebar

    /// Left sidebar (sidebar.rs WIDE = 240): brand, nav pills, recents,
    /// version + update pill.
    pub fn sidebar(&mut self, ui: &mut egui::Ui) {
        egui::Panel::left("sidebar")
            .exact_size(theme::SIDEBAR_W)
            .resizable(false)
            .frame(
                egui::Frame::default()
                    .fill(theme::SIDEBAR)
                    .stroke(Stroke::NONE)
                    .inner_margin(egui::Margin::same(10)),
            )
            .show(ui, |ui| {
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    ui.label(theme::text("senqua", 24.0, theme::sans_bold(), FG));
                    ui.label(theme::text(".", 24.0, theme::sans_bold(), theme::ACCENT));
                });
                ui.add_space(10.0);
                if theme::nav_row(ui, self.st.tab == Tab::Home, theme::I_HOME, "Home").clicked() {
                    self.st.tab = Tab::Home;
                }
                if theme::nav_row(ui, self.st.tab == Tab::Search, theme::I_SEARCH, "Search").clicked() {
                    self.st.tab = Tab::Search;
                }
                if theme::nav_row(ui, self.st.tab == Tab::Queue, theme::I_QUEUE, "Queue").clicked() {
                    self.st.tab = Tab::Queue;
                }
                if theme::nav_row(ui, self.st.tab == Tab::Library, theme::I_LIBRARY, "Library").clicked() {
                    self.st.tab = Tab::Library;
                }
                ui.add_space(8.0);
                ui.separator();
                ui.add_space(6.0);
                ui.label(theme::text("RECENTLY PLAYED", 11.0, theme::sans_med(), MUTED_FG));
                ui.add_space(2.0);
                let recent: Vec<Track> = self.lib.history.iter().take(5).cloned().collect();
                if recent.is_empty() {
                    ui.weak("Nothing yet");
                }
                for t in &recent {
                    if self.recent_row(ui, t).clicked() {
                        self.play_track(t);
                    }
                }
                ui.add_space(6.0);
                ui.separator();
                match &self.upd.available {
                    Some(rel) => {
                        let label = match &self.upd.status {
                            Some(s) if self.upd.busy => s.clone(),
                            _ => format!("Update to v{}", rel.version),
                        };
                        if ui
                            .add(
                                Button::new(theme::text(&label, 13.0, theme::sans_med(), ON_ACCENT))
                                    .fill(theme::ACCENT)
                                    .corner_radius(CornerRadius::same(9))
                                    .min_size(Vec2::new(ui.available_width(), 30.0)),
                            )
                            .clicked()
                        {
                            self.start_update(rel.clone());
                        }
                        if let Some(st) = &self.upd.status {
                            if !self.upd.busy {
                                ui.weak(theme::text(st, 11.0, theme::sans(), MUTED_FG));
                            }
                        }
                    }
                    None => {
                        ui.weak(theme::text(
                            concat!("senqua v", env!("CARGO_PKG_VERSION")),
                            11.0,
                            theme::sans(),
                            MUTED_FG,
                        ));
                        if let Some(st) = &self.upd.status {
                            ui.weak(theme::text(st, 11.0, theme::sans(), MUTED_FG));
                        }
                    }
                }
            });
    }

    /// A recents row: small cover, title (plays), artist line.
    fn recent_row(&mut self, ui: &mut egui::Ui, t: &Track) -> egui::Response {
        let tex = self.art.get(&t.id).cloned();
        let liked = self.lib.is_liked(&t.id);
        ui.horizontal(|ui| {
            let art = match tex {
                Some(tex) => ui.add(
                    Image::new(&tex)
                        .max_size(Vec2::splat(36.0))
                        .corner_radius(6),
                ),
                None => {
                    let (rect, _) = ui.allocate_exact_size(Vec2::splat(36.0), Sense::hover());
                    ui.painter().rect_filled(rect, 6.0, theme::CARD);
                    theme::paint_centered(ui.painter(), rect, theme::I_MUSIC_NOTE, 15.0, theme::icons(), MUTED_FG);
                    let _ = rect;
                    None
                }
            };
            let _ = art;
            ui.vertical(|ui| {
                let fg = if liked { theme::ACCENT } else { FG };
                ui.label(theme::text(&theme::truncate(&t.title, 22), 13.0, theme::sans_med(), fg));
                ui.label(theme::text(&theme::truncate(&t.uploader, 22), 11.0, theme::sans(), MUTED_FG));
            });
        })
        .inner
    }

    // ------------------------------------------------------------ top bar

    /// Top bar: back chevron on sub-views, the centered global search
    /// (Ctrl-K), the search spinner.
    pub fn topbar(&mut self, ui: &mut egui::Ui) {
        egui::Panel::top("topbar")
            .exact_size(theme::TOPBAR_H)
            .resizable(false)
            .frame(
                egui::Frame::default()
                    .fill(theme::BG)
                    .stroke(Stroke::NONE)
                    .inner_margin(egui::Margin::symmetric(10, 0)),
            )
            .show(ui, |ui| {
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    if self.st.tab == Tab::Player || self.st.tab == Tab::Artist {
                        if theme::icon_btn(ui, theme::I_CHEVRON_LEFT, 22.0, FG).clicked() {
                            self.st.tab = Tab::Home;
                        }
                    }
                    ui.add_space(ui.available_width() * 0.16);
                    let field_w = (ui.available_width() * 0.6).min(560.0);
                    let search = egui::TextEdit::singleline(&mut self.st.search)
                        .id(egui::Id::new("senqua-search"))
                        .hint_text("Search or paste a link  (Ctrl-K)")
                        .desired_width(field_w.max(240.0))
                        .font(FontId::new(14.0, theme::sans()));
                    let r = ui.add(search);
                    self.st.search_focused = r.has_focus();
                    let ctrl_k = ui.input(|i| i.key_pressed(Key::K) && i.modifiers.ctrl);
                    if ctrl_k {
                        r.request_focus();
                    }
                    if r.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
                        self.do_search();
                    }
                    if ui
                        .add(
                            Button::new(theme::icon(theme::I_SEARCH, 16.0, ON_ACCENT))
                                .fill(theme::PRIMARY)
                                .corner_radius(CornerRadius::same(8))
                                .min_size(Vec2::new(36.0, 30.0)),
                        )
                        .clicked()
                    {
                        self.do_search();
                    }
                    if self.st.searching {
                        ui.spinner();
                    }
                });
            });
    }

    // ------------------------------------------------------------ lyrics

    /// Right side panel: synced lyrics with click-to-seek on the text rect
    /// only, centered via a computed dx (never galley halign).
    pub fn lyrics_panel(&mut self, ui: &mut egui::Ui) {
        egui::Panel::right("lyrics")
            .exact_size(330.0)
            .frame(
                egui::Frame::default()
                    .fill(theme::BG)
                    .stroke(Stroke::NONE)
                    .inner_margin(egui::Margin::same(10)),
            )
            .show(ui, |ui| {
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    ui.label(theme::text("Lyrics", 16.0, theme::head_semi(), FG));
                    ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                        ui.weak("click a line to seek");
                    });
                });
                ui.separator();

                let cur = self
                    .p
                    .queue
                    .get(self.p.cur)
                    .map(|t| (t.id.clone(), t.seconds));
                let ly = self.st.lyrics.clone();
                let for_id = self.st.lyrics_for.clone();
                let loading = self.st.lyrics_loading;

                let Some((id, _secs)) = cur else {
                    ui.weak("Play something to see lyrics.");
                    return;
                };
                if self.st.lyrics_for.as_deref() != Some(id.as_str()) && loading {
                    ui.spinner();
                    ui.weak("Fetching lyrics from LRCLIB…");
                    return;
                }
                let Some(ly) = ly else {
                    if for_id.as_deref() == Some(id.as_str()) {
                        ui.weak("No lyrics found for this track.");
                    } else {
                        ui.weak("Play something to see lyrics.");
                    }
                    return;
                };
                if let Some(lines) = &ly.synced {
                    self.synced_lyrics(ui, lines);
                } else if let Some(plain) = &ly.plain {
                    ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                        ui.label(theme::text(plain, 15.0, theme::head(), FG));
                    });
                } else {
                    ui.weak("No lyrics found for this track.");
                }
            });
    }

    /// Synced lyrics: the active line highlighted, word-by-word when the
    /// record carries enhanced-LRC word timings (image 3's karaoke).
    fn synced_lyrics(&mut self, ui: &mut egui::Ui, lines: &[lyrics::LrcLine]) {
        let elapsed = state::elapsed_s(&self.p, Instant::now()) as f64;
        let act = lyrics::active_line(lines, elapsed);
        if act != self.st.active_line {
            self.st.active_line = act;
            self.st.lyric_scrolled = None;
        }
        let lines_owned: Vec<lyrics::LrcLine> = lines.to_vec();
        let mut seek: Option<f64> = None;
        ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            for (i, line) in lines_owned.iter().enumerate() {
                let active = Some(i) == self.st.active_line;
                if active && !line.words.is_empty() {
                    if let Some(s) = self.karaoke_line(ui, line, elapsed) {
                        seek = Some(s);
                    }
                } else {
                    let (size, color) = if active {
                        (19.0, FG)
                    } else {
                        (16.5, MUTED_FG)
                    };
                    let family = if active { theme::head_semi() } else { theme::head() };
                    let font = FontId::new(size, family);
                    let gal = ui.painter().layout_no_wrap(line.text.clone(), font, color);
                    let gsize = gal.size();
                    let row_h = (gsize.y + 10.0).max(22.0);
                    let (rect, resp) =
                        ui.allocate_exact_size(Vec2::new(ui.available_width(), row_h), Sense::click());
                    // Center via a computed dx; galley Center would center
                    // around the paint origin instead (egui 0.36+ fact).
                    let dx = ((rect.width() - gsize.x) / 2.0).max(0.0);
                    let text_rect = Rect::from_min_size(rect.left_top() + Vec2::new(dx, 5.0), gsize);
                    if active {
                        ui.painter()
                            .rect_filled(text_rect.expand(8.0), 6.0, theme::wash(theme::PRIMARY, 110));
                    }
                    ui.painter().galley(text_rect.left_top(), gal, color);
                    if resp.clicked() {
                        if let Some(pos) = resp.interact_pointer_pos() {
                            // Clicks count only inside the painted text rect.
                            if text_rect.contains(pos) {
                                seek = Some(line.t);
                            }
                        }
                    }
                    // Follow the active line, centered, once per change.
                    if active && self.st.lyric_scrolled != self.st.active_line {
                        ui.scroll_to_rect(text_rect, Some(Align::Center));
                        self.st.lyric_scrolled = self.st.active_line;
                    }
                }
            }
        });
        if let Some(s) = seek {
            self.seek_to(s);
        }
    }

    /// One karaoke line: sung words bright/accent, future words muted
    /// (image 3). Clicking a word seeks to it. Returns a seek on click.
    fn karaoke_line(&mut self, ui: &mut egui::Ui, line: &lyrics::LrcLine, elapsed: f64) -> Option<f64> {
        let word_idx = lyrics::active_word(&line.words, elapsed);
        let font = FontId::new(19.0, theme::head_semi());
        let mut seek: Option<f64> = None;
        let mut widths = Vec::new();
        for w in &line.words {
            let g = ui.painter().layout_no_wrap(w.text.clone(), font.clone(), FG);
            widths.push(g.size());
        }
        let space_w = ui
            .painter()
            .layout_no_wrap(" ".to_string(), font.clone(), FG)
            .size()
            .x;
        let total: f32 = widths.iter().map(|s| s.x).sum::<f32>()
            + space_w * line.words.len().saturating_sub(1) as f32;
        let rows = ((total / ui.available_width().max(100.0)).ceil() as usize).max(1);
        let row_h = 19.0 * 1.35 * rows as f32 + 14.0;
        let (rect, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), row_h), Sense::click());
        if self.st.lyric_scrolled != self.st.active_line {
            ui.scroll_to_rect(rect, Some(Align::Center));
            self.st.lyric_scrolled = self.st.active_line;
        }
        let mut x = rect.left();
        let mut y = rect.top() + 6.0;
        for (i, w) in line.words.iter().enumerate() {
            let color = if Some(i) == word_idx {
                theme::ACCENT
            } else if word_idx.is_some_and(|k| i < k) {
                FG
            } else {
                MUTED_FG
            };
            let size = widths[i];
            if x + size.x > rect.right() && x > rect.left() {
                x = rect.left();
                y += 19.0 * 1.35;
            }
            let wrect = Rect::from_min_size(egui::Pos2::new(x, y), size);
            let gal = ui.painter().layout_no_wrap(w.text.clone(), font.clone(), color);
            ui.painter().galley(wrect.min, gal, color);
            if resp.clicked() {
                if let Some(p) = resp.interact_pointer_pos() {
                    if wrect.expand(2.0).contains(p) {
                        seek = Some(w.t);
                    }
                }
            }
            x += size.x + space_w;
        }
        seek
    }

    // ------------------------------------------------------------ central

    /// Central area: per-tab views.
    pub fn central_panel(&mut self, ui: &mut egui::Ui) {
        egui::CentralPanel::default()
            .frame(
                egui::Frame::default()
                    .fill(theme::BG)
                    .stroke(Stroke::NONE)
                    .inner_margin(egui::Margin::same(14)),
            )
            .show(ui, |ui| match self.st.tab {
                Tab::Home => self.home_view(ui),
                Tab::Search => self.search_view(ui),
                Tab::Queue => self.queue_view(ui),
                Tab::Library => self.library_view(ui),
                Tab::Artist => self.artist_view(ui),
                Tab::Player => self.player_view(ui),
            });
    }

    /// Home (home.rs): the hero greeting on a gradient, mood chips, Top
    /// picks cards, recents cards, quick picks rows.
    fn home_view(&mut self, ui: &mut egui::Ui) {
        ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            // The hero: the greeting on the cover's light (home.rs: 36px).
            let hero_h = 92.0;
            let (hero_rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), hero_h), Sense::hover());
            theme::gradient(ui.painter(), hero_rect, theme::wash(theme::PRIMARY, 115), Color32::TRANSPARENT);
            ui.painter().galley(
                egui::Pos2::new(hero_rect.left() + 4.0, hero_rect.top() + 24.0),
                ui.painter().layout_no_wrap(
                    theme::greeting().to_string(),
                    FontId::new(theme::GREET_SIZE, theme::head_semi()),
                    FG,
                ),
                FG,
            );
            ui.add_space(6.0);

            // Mood chips (home.rs: CHIP 28); "All" selected by default.
            ui.horizontal_wrapped(|ui| {
                let selected = self.st.chip.clone();
                let mut click: Option<String> = None;
                let mut sel_all = selected.is_none();
                if theme::chip(ui, sel_all, "All").clicked() {
                    click = Some("All".to_string());
                }
                for c in theme::CHIPS {
                    sel_all = false;
                    let is_sel = selected.as_deref() == Some(c);
                    if theme::chip(ui, is_sel, c).clicked() {
                        click = Some(c.to_string());
                    }
                }
                let _ = sel_all;
                if let Some(c) = click {
                    if c == "All" {
                        self.st.chip = None;
                        self.feed_search("top music hits");
                    } else {
                        self.st.chip = Some(c.clone());
                        self.feed_search(&c);
                    }
                }
            });
            ui.add_space(10.0);

            // Top picks (cards.rs: PICK_W 192 / PICK_TEXT 72).
            let picks: Vec<Track> = self.st.results.iter().take(12).cloned().collect();
            let searching = self.st.searching;
            if picks.is_empty() && searching {
                ui.spinner();
                ui.weak("Loading the feed…");
            } else if !picks.is_empty() {
                theme::section(ui, "Top picks");
                self.pick_grid(ui, ("picks", &picks));
            }

            // Recently played as tall cards.
            let recent: Vec<Track> = self.lib.history.iter().take(10).cloned().collect();
            if !recent.is_empty() {
                ui.add_space(8.0);
                theme::section(ui, "Recently played");
                self.pick_row(ui, ("recent", &recent));
            }

            // Quick picks: what the queue will play next (list rows).
            let start = self.p.cur + 1;
            if self.p.queue.len() > start {
                ui.add_space(8.0);
                theme::section(ui, "Quick picks");
                let queue: Vec<Track> = self.p.queue.iter().skip(start).take(5).cloned().collect();
                for (i, t) in queue.iter().enumerate() {
                    let acts = self.list_row(ui, ("quick", i, ""), i + 1, t, false, false);
                    if acts.play.clicked() {
                        self.play_track(t);
                    }
                }
            }
            if picks.is_empty() && recent.is_empty() && !searching {
                ui.weak("Loading the feed…");
            }
        });
    }

    fn search_view(&mut self, ui: &mut egui::Ui) {
        let results = self.st.results.clone();
        let searching = self.st.searching;
        let last = self.st.last_query.clone();
        if results.is_empty() {
            if searching {
                ui.spinner();
                ui.weak(format!("Searching for “{last}”…"));
            } else if last.is_empty() {
                ui.weak("Search YouTube Music — no sign-in, no cookies.");
            } else {
                ui.weak(format!("No results for “{last}”."));
            }
            return;
        }
        ui.label(theme::text(
            &format!("{} results for “{last}”", results.len()),
            14.0,
            theme::sans_med(),
            MUTED_FG,
        ));
        ui.add_space(6.0);
        ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            self.pick_grid(ui, ("search", &results));
        });
    }

    fn queue_view(&mut self, ui: &mut egui::Ui) {
        let queue = self.p.queue.clone();
        let cur = self.p.cur;
        if queue.is_empty() {
            ui.weak("Queue is empty — add tracks from Results, your Library, or the Home cards.");
            return;
        }
        ui.horizontal(|ui| {
            if ui
                .add(
                    Button::new(theme::text("Clear queue", 13.0, theme::sans_med(), ON_ACCENT))
                        .fill(theme::PRIMARY)
                        .corner_radius(CornerRadius::same(9))
                        .min_size(Vec2::new(0.0, 28.0)),
                )
                .clicked()
            {
                self.clear_queue();
            }
            ui.weak(format!("{} tracks", queue.len()));
        });
        ui.add_space(6.0);
        ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            for (i, t) in queue.iter().enumerate() {
                let acts = self.list_row(ui, ("q", i, ""), i + 1, t, true, i == cur);
                if acts.play.clicked() {
                    self.play_track(t);
                }
                if acts.up.clicked() {
                    state::move_up(&mut self.p, i);
                }
                if acts.down.clicked() {
                    state::move_down(&mut self.p, i);
                }
                if acts.remove.clicked() {
                    state::remove_at(&mut self.p, i, &self.tx_cmd);
                }
            }
        });
    }

    fn library_view(&mut self, ui: &mut egui::Ui) {
        // Library tabs as pills (limusic's Playlists/Albums/Artists chips).
        let mut switch = None;
        ui.horizontal(|ui| {
            if theme::chip(ui, self.st.lib_tab == LibTab::Liked, "Liked").clicked() {
                switch = Some(LibTab::Liked);
            }
            if theme::chip(ui, self.st.lib_tab == LibTab::History, "History").clicked() {
                switch = Some(LibTab::History);
            }
        });
        if let Some(t) = switch {
            self.st.lib_tab = t;
        }
        ui.add_space(6.0);
        ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            match self.st.lib_tab {
                LibTab::Liked => {
                    let likes = self.lib.likes.clone();
                    if likes.is_empty() {
                        ui.weak("Nothing liked yet — use ♥ in the play bar.");
                    }
                    for (i, t) in likes.iter().enumerate() {
                        let acts = self.list_row(ui, ("like", i, ""), i + 1, t, false, false);
                        if acts.play.clicked() {
                            self.play_track(t);
                        }
                    }
                }
                LibTab::History => {
                    let history = self.lib.history.clone();
                    if history.is_empty() {
                        ui.weak("Nothing played yet.");
                    }
                    for (i, t) in history.iter().enumerate() {
                        let acts = self.list_row(ui, ("hist", i, ""), i + 1, t, false, false);
                        if acts.play.clicked() {
                            self.play_track(t);
                        }
                    }
                }
            }
        });
    }

    /// Artist page (artists.rs / image 4): hero with gradient, big name,
    /// facts chip, a big circular accent play button; then numbered songs.
    fn artist_view(&mut self, ui: &mut egui::Ui) {
        let name = self.st.artist.clone().unwrap_or_default();
        let songs = self.st.artist_results.clone();
        let loading = self.st.artist_loading;
        if name.is_empty() {
            ui.weak("No artist selected.");
            return;
        }
        let hero_h = 200.0;
        let (hero_rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), hero_h), Sense::hover());
        theme::gradient(ui.painter(), hero_rect, theme::wash(theme::PRIMARY, 150), Color32::TRANSPARENT);
        ui.painter().galley(
            egui::Pos2::new(hero_rect.left() + 8.0, hero_rect.bottom() - 118.0),
            ui.painter().layout_no_wrap(name.clone(), FontId::new(42.0, theme::head_bold()), FG),
            FG,
        );
        ui.painter().galley(
            egui::Pos2::new(hero_rect.left() + 12.0, hero_rect.bottom() - 64.0),
            ui.painter().layout_no_wrap(
                format!("{len} songs found", len = songs.len()),
                FontId::new(12.0, theme::sans_med()),
                MUTED_FG,
            ),
            MUTED_FG,
        );
        let play_c = egui::Pos2::new(hero_rect.left() + 34.0, hero_rect.bottom() - 26.0);
        let play_rect = Rect::from_center_size(play_c, Vec2::splat(44.0));
        let play_resp = ui
            .allocate_rect(play_rect, Sense::click());
        ui.painter().circle_filled(play_c, 22.0, theme::ACCENT);
        theme::paint_centered(ui.painter(), play_rect, theme::I_PLAY, 22.0, theme::icons(), ON_ACCENT);
        ui.add_space(8.0);
        if play_resp.clicked() {
            // Play the artist: queue the first few songs.
            for (i, t) in songs.iter().enumerate().take(5) {
                if i == 0 {
                    self.play_track(t);
                } else {
                    self.add_to_queue(t);
                }
            }
            if !songs.is_empty() {
                self.p.status = format!("playing {name}");
            }
        }
        theme::section(ui, "Songs");
        if songs.is_empty() {
            if loading {
                ui.spinner();
                ui.weak("Searching the artist…");
            } else {
                ui.weak("No songs found.");
            }
            return;
        }
        ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            for (i, t) in songs.iter().enumerate() {
                let acts = self.list_row(ui, ("artist", i, ""), i + 1, t, false, false);
                if acts.play.clicked() {
                    self.play_track(t);
                }
            }
        });
    }

    /// The full-screen player (detail + image 3): the big cover left,
    /// Queue | Lyrics tabs over the right column, karaoke mini-title +
    /// artist footer.
    fn player_view(&mut self, ui: &mut egui::Ui) {
        let Some(t) = self.p.queue.get(self.p.cur).cloned() else {
            ui.weak("Nothing playing.");
            return;
        };
        self.request_big_cover(&t.id);
        let elapsed = state::elapsed_s(&self.p, Instant::now()) as f64;
        let lyrics_data = self.st.lyrics.clone();
        let lyrics_for = self.st.lyrics_for.clone();
        let loading = self.st.lyrics_loading;
        let liked = self.lib.is_liked(&t.id);
        let queue = self.p.queue.clone();
        let cur = self.p.cur;
        let player_tab = self.st.player_tab;

        let mut switch_tab = None;
        let mut heart = false;
        let mut artist_click = false;
        let mut play_row: Option<Track> = None;
        let mut cover_rect: Option<Rect> = None;

        ui.columns(2, |cols| {
            // ---- left column: reserve the cover's centered rect
            let left = &mut cols[0];
            left.with_layout(
                egui::Layout::centered_and_justified(egui::Direction::TopDown),
                |l| {
                    let avail_w = (l.available_width() - 40.0).max(200.0);
                    let avail_h = (l.available_height() - 40.0).max(150.0);
                    let w = avail_w.min(avail_h * 16.0 / 9.0);
                    let h = w * 9.0 / 16.0;
                    let (rect, _) = l.allocate_exact_size(Vec2::new(w, h), Sense::hover());
                    cover_rect = Some(rect);
                },
            );
            // ---- right column: tabs, lyrics/queue, footer
            let right = &mut cols[1];
            right.vertical(|r| {
                r.horizontal(|r| {
                    if pill_tab(r, "Lyrics", theme::I_LYRICS, player_tab == PlayerTab::Lyrics).clicked() {
                        switch_tab = Some(PlayerTab::Lyrics);
                    }
                    if pill_tab(r, "Queue", theme::I_QUEUE, player_tab == PlayerTab::Queue).clicked() {
                        switch_tab = Some(PlayerTab::Queue);
                    }
                });
                r.add_space(4.0);
                let right_h = (r.available_height() - 92.0).max(120.0);
                r.allocate_ui(Vec2::new(r.available_width(), right_h), |r| match player_tab {
                    PlayerTab::Lyrics => match (&lyrics_data, lyrics_for.as_deref() == Some(t.id.as_str())) {
                        (Some(ly), true) => {
                            if let Some(lines) = &ly.synced {
                                self.synced_lyrics(r, lines);
                            } else if let Some(plain) = &ly.plain {
                                ScrollArea::vertical().auto_shrink([false, false]).show(r, |r| {
                                    r.label(theme::text(plain, 16.0, theme::head(), FG));
                                });
                            } else {
                                r.weak("No lyrics found for this track.");
                            }
                        }
                        (None, _) if loading => {
                            r.spinner();
                            r.weak("Fetching lyrics from LRCLIB…");
                        }
                        _ => {
                            r.weak("No lyrics found for this track.");
                        }
                    },
                    PlayerTab::Queue => {
                        ScrollArea::vertical().auto_shrink([false, false]).show(r, |r| {
                            for (i, qt) in queue.iter().enumerate() {
                                let acts = self.list_row(r, ("playerq", i, ""), i + 1, qt, false, i == cur);
                                if acts.play {
                                    play_row = Some(qt.clone());
                                }
                            }
                        });
                    }
                });
                r.separator();
                r.horizontal(|r| {
                    r.vertical(|r| {
                        // The karaoke mini-title (image 3's bottom strip).
                        let now_line = lyrics_data
                            .as_ref()
                            .and_then(|ly| ly.synced.as_ref())
                            .and_then(|lines| lyrics::active_line(lines, elapsed).map(|i| (i, lines)));
                        match now_line {
                            Some((i, lines)) if !lines[i].words.is_empty() => {
                                let words = &lines[i].words;
                                let widx = lyrics::active_word(words, elapsed);
                                let mut sung = String::new();
                                let mut rest = String::new();
                                for (k, w) in words.iter().enumerate() {
                                    if widx.is_some_and(|x| k <= x) {
                                        sung.push_str(&w.text);
                                        sung.push(' ');
                                    } else {
                                        rest.push_str(&w.text);
                                        rest.push(' ');
                                    }
                                }
                                r.label(theme::text(sung.trim(), 15.0, theme::sans_semi(), theme::ACCENT));
                                r.label(theme::text(rest.trim(), 15.0, theme::sans_semi(), MUTED_FG));
                            }
                            _ => {
                                r.label(theme::text(&t.title, 22.0, theme::head_bold(), FG));
                            }
                        }
                        let artist = theme::text(&t.uploader, 13.0, theme::sans_med(), MUTED_FG);
                        if r
                            .add(
                                Button::new(artist)
                                    .fill(Color32::TRANSPARENT)
                                    .min_size(Vec2::new(0.0, 22.0)),
                            )
                            .clicked()
                        {
                            artist_click = true;
                        }
                    });
                    r.with_layout(egui::Layout::right_to_left(Align::Center), |r| {
                        if theme::icon_btn(
                            r,
                            if liked { theme::I_FAV } else { theme::I_FAV_BORDER },
                            22.0,
                            if liked { theme::ACCENT } else { MUTED_FG },
                        )
                        .clicked()
                        {
                            heart = true;
                        }
                    });
                });
            });
        });

        // The big cover paints over its column (on top, after layout).
        if let Some(rect) = cover_rect {
            match self.big.tex.clone().filter(|_| self.big.matches(&t.id)) {
                Some(tex) => {
                    ui.painter().rect_filled(
                        rect.expand(16.0),
                        18.0,
                        Color32::from_rgba_unmultiplied(0, 0, 0, 130),
                    );
                    ui.painter().image(
                        tex.id(),
                        rect,
                        Rect::from_min_max(egui::Pos2::ZERO, egui::Pos2::new(1.0, 1.0)),
                        Color32::WHITE,
                    );
                }
                None => {
                    ui.painter().rect_filled(rect, 12.0, theme::CARD);
                    theme::paint_centered(ui.painter(), rect, theme::I_MUSIC_NOTE, 42.0, theme::icons(), MUTED_FG);
                }
            }
        }

        if let Some(t2) = switch_tab {
            self.st.player_tab = t2;
        }
        if heart {
            self.toggle_like(&t);
        }
        if artist_click {
            let up = t.uploader.clone();
            self.open_artist(&up);
        }
        if let Some(qt) = play_row {
            self.play_track(&qt);
        }
    }

    // ------------------------------------------------------------ widgets

    /// The seek slider: preview while dragging, apply on release (the
    /// carried release-catch logic).
    fn seek_slider(&mut self, ui: &mut egui::Ui, drag: &mut Option<f64>, elapsed: f64, dur: f64, w: f32) {
        let mut v = drag.unwrap_or(elapsed);
        let r = ui.add_sized(
            Vec2::new(w, 16.0),
            Slider::new(&mut v, 0.0..=dur.max(1.0))
                .show_value(false)
                .text(""),
        );
        if r.changed() {
            *drag = Some(v);
        }
        let release =
            r.drag_stopped() || (drag.is_some() && !r.dragged() && !r.is_pointer_button_down_on());
        if release {
            if let Some(d) = drag.take() {
                self.seek_to(d);
            }
        }
    }

    fn volume_slider(&mut self, ui: &mut egui::Ui) {
        let mut v = self.st.vol_drag.unwrap_or(self.p.volume);
        let r = ui.add_sized(
            Vec2::new(96.0, 16.0),
            Slider::new(&mut v, 0..=100).show_value(false).text(""),
        );
        if r.changed() {
            self.st.vol_drag = Some(v);
        }
        let release = r.drag_stopped()
            || (self.st.vol_drag.is_some() && !r.dragged() && !r.is_pointer_button_down_on());
        if release {
            if let Some(nv) = self.st.vol_drag.take() {
                self.set_volume(nv);
            }
        }
    }

    /// A grid of tall cards (cards.rs PICK_W 192), as many per row as fit.
    fn pick_grid(&mut self, ui: &mut egui::Ui, salt: (&str, &[Track])) {
        let items: Vec<Track> = salt.1.to_vec();
        let per = ((ui.available_width() / (theme::PICK_W + 14.0)).floor() as usize).max(1);
        for chunk in items.chunks(per) {
            ui.horizontal(|ui| {
                for t in chunk {
                    self.pick_card(ui, (salt.0, t.id.as_str(), ""), t);
                }
            });
            ui.add_space(4.0);
        }
    }

    /// A horizontal row of tall cards.
    fn pick_row(&mut self, ui: &mut egui::Ui, salt: (&str, &[Track])) {
        let items: Vec<Track> = salt.1.to_vec();
        ScrollArea::horizontal()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    for t in &items {
                        self.pick_card(ui, (salt.0, t.id.as_str(), ""), t);
                    }
                });
            });
    }

    /// One tall card (cards.rs): cover on top, kicker + title + sub under.
    /// Click plays; right-click adds to the queue.
    fn pick_card(&mut self, ui: &mut egui::Ui, salt: (&str, &str, &str), t: &Track) {
        ui.push_id(salt, |ui| {
            let cover_h = theme::PICK_W * 9.0 / 16.0;
            let (rect, resp) = ui.allocate_exact_size(
                Vec2::new(theme::PICK_W, cover_h + theme::PICK_TEXT),
                Sense::click(),
            );
            let cover = Rect::from_min_size(rect.min, Vec2::new(theme::PICK_W, cover_h));
            let text = Rect::from_min_max(cover.left_bottom(), rect.max);
            ui.painter().rect_filled(rect, 10.0, theme::CARD);
            self.paint_cover(ui, cover, &t.id);
            if resp.hovered() {
                ui.painter()
                    .rect_filled(cover, 10.0, Color32::from_rgba_unmultiplied(0, 0, 0, 70));
                let c = cover.center();
                ui.painter().circle_filled(c, 18.0, theme::ACCENT);
                theme::paint_centered(
                    ui.painter(),
                    Rect::from_center_size(c, Vec2::splat(36.0)),
                    theme::I_PLAY,
                    18.0,
                    theme::icons(),
                    ON_ACCENT,
                );
            }
            let kicker = theme::truncate("From search", 30);
            let title = theme::truncate(&t.title, 28);
            let sub = theme::truncate(&t.uploader, 28);
            let mut y = text.top() + 7.0;
            for (s, sz, fam, col) in [
                (kicker, 10.5, theme::sans(), MUTED_FG),
                (title, 14.0, theme::sans_semi(), FG),
                (sub, 12.0, theme::sans(), MUTED_FG),
            ] {
                let gal = ui
                    .painter()
                    .layout_no_wrap(s, FontId::new(sz, fam), col);
                ui.painter().galley(egui::Pos2::new(text.left() + 8.0, y), gal, col);
                y += gal.size().y + 2.0;
            }
            if resp.clicked() {
                self.play_track(t);
            }
            if resp.secondary_clicked() {
                self.add_to_queue(t);
            }
        });
    }

    /// List row (cards.rs LIST_H 64 / LIST_ART 48): index, art, title,
    /// artist (clickable, opens the artist view), duration, actions.
    fn list_row(
        &mut self,
        ui: &mut egui::Ui,
        salt: (&str, usize, &str),
        index: usize,
        t: &Track,
        show_updown: bool,
        is_cur: bool,
    ) -> RowActions {
        let tex = self.art.get(&t.id).cloned();
        let (mut play, mut up, mut down, mut remove, mut artist_clicked) =
            (false, false, false, false, false);
        ui.push_id(salt, |ui| {
            ui.allocate_ui(Vec2::new(ui.available_width(), theme::LIST_H), |ui| {
                ui.with_layout(egui::Layout::left_to_right(Align::Center), |ui| {
                    let num_c = if is_cur { theme::ACCENT } else { MUTED_FG };
                    theme::paint_centered(
                        ui.painter(),
                        Rect::from_min_size(ui.cursor().min, Vec2::new(26.0, 20.0)),
                        &index.to_string(),
                        13.0,
                        theme::sans_med(),
                        num_c,
                    );
                    ui.allocate_exact_size(Vec2::new(26.0, 20.0), Sense::hover());
                    match tex.clone() {
                        Some(tex) => {
                            ui.add(
                                Image::new(&tex)
                                    .max_size(Vec2::splat(theme::LIST_ART))
                                    .corner_radius(6),
                            );
                        }
                        None => {
                            let (rect, _) =
                                ui.allocate_exact_size(Vec2::splat(theme::LIST_ART), Sense::hover());
                            ui.painter().rect_filled(rect, 6.0, theme::CARD);
                            theme::paint_centered(
                                ui.painter(),
                                rect,
                                theme::I_MUSIC_NOTE,
                                20.0,
                                theme::icons(),
                                MUTED_FG,
                            );
                        }
                    }
                    ui.add_space(10.0);
                    ui.vertical(|ui| {
                        ui.set_max_width(ui.available_width().max(120.0));
                        let title_c = if is_cur { theme::ACCENT } else { FG };
                        ui.add(
                            Label::new(theme::text(
                                &theme::truncate(&t.title, 46),
                                14.0,
                                theme::sans_med(),
                                title_c,
                            ))
                            .truncate(),
                        );
                        let artist = theme::text(
                            &theme::truncate(&t.uploader, 46),
                            12.0,
                            theme::sans(),
                            MUTED_FG,
                        );
                        if ui
                            .add(
                                Button::new(artist)
                                    .fill(Color32::TRANSPARENT)
                                    .min_size(Vec2::new(0.0, 18.0)),
                            )
                            .clicked()
                        {
                            artist_clicked = true;
                        }
                    });
                    ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                        ui.weak(theme::text(&state::fmt_time(t.seconds), 12.0, theme::sans(), MUTED_FG));
                        if theme::icon_btn(ui, theme::I_PLAY, 18.0, FG).clicked() {
                            play = true;
                        }
                        if show_updown {
                            if theme::icon_btn(ui, theme::I_UP, 16.0, FG).clicked() {
                                up = true;
                            }
                            if theme::icon_btn(ui, theme::I_DOWN, 16.0, FG).clicked() {
                                down = true;
                            }
                        }
                        if theme::icon_btn(ui, theme::I_CLOSE, 16.0, MUTED_FG).clicked() {
                            remove = true;
                        }
                    });
                });
            });
        });
        RowActions {
            play,
            up,
            down,
            remove,
            artist: artist_clicked.then(|| t.uploader.clone()),
        }
    }

    /// Paints a square thumbnail inline (recents), placeholder when missing.
    fn paint_thumb_inline(&mut self, ui: &mut egui::Ui, size: f32, id: &str) {
        match self.art.get(id).cloned() {
            Some(tex) => {
                ui.add(Image::new(&tex).max_size(Vec2::splat(size)).corner_radius(6));
            }
            None => {
                let (rect, _) = ui.allocate_exact_size(Vec2::splat(size), Sense::hover());
                ui.painter().rect_filled(rect, 6.0, theme::CARD);
                theme::paint_centered(
                    ui.painter(),
                    rect,
                    theme::I_MUSIC_NOTE,
                    size * 0.42,
                    theme::icons(),
                    MUTED_FG,
                );
            }
        }
    }

    /// Paints a 16:9 cover into `rect` (cards).
    fn paint_cover(&mut self, ui: &mut egui::Ui, rect: Rect, id: &str) {
        match self.art.get(id).cloned() {
            Some(tex) => {
                ui.painter().image(
                    tex.id(),
                    rect,
                    Rect::from_min_max(egui::Pos2::ZERO, egui::Pos2::new(1.0, 1.0)),
                    Color32::WHITE,
                );
            }
            None => {
                ui.painter().rect_filled(rect, 10.0, theme::SECONDARY);
                theme::paint_centered(ui.painter(), rect, theme::I_MUSIC_NOTE, 30.0, theme::icons(), MUTED_FG);
            }
        }
    }

    // ------------------------------------------------------------ playbar

    /// Bottom play bar (bar.rs): the floating card — cover + title + heart |
    /// transport over the seek row | lyrics/queue buttons + volume.
    pub fn playbar(&mut self, ui: &mut egui::Ui) {
        egui::Panel::bottom("playbar")
            .exact_size(theme::BAR_H)
            .resizable(false)
            .frame(
                egui::Frame::default()
                    .fill(theme::BG)
                    .stroke(Stroke::NONE)
                    .inner_margin(egui::Margin::same(0)),
            )
            .show(ui, |ui| {
                let avail = ui.available_width();
                let card_w = (avail - 24.0).min(theme::BAR_CARD_MAX);
                let pad = ((avail - card_w) / 2.0).max(0.0);
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    ui.add_space(pad);
                    theme::bar_card_frame().show(ui, |ui| {
                        ui.set_height(theme::BAR_CARD_H);
                        ui.columns(3, |cols| {
                            let left = &mut cols[0];
                            left.allocate_ui(
                                Vec2::new(left.available_width(), theme::BAR_CARD_H),
                                |l| {
                                    l.with_layout(egui::Layout::left_to_right(Align::Center), |l| {
                                        self.bar_left(l);
                                    });
                                },
                            );
                            let mid = &mut cols[1];
                            mid.allocate_ui(
                                Vec2::new(mid.available_width(), theme::BAR_CARD_H),
                                |m| {
                                    m.with_layout(egui::Layout::top_down(Align::Center), |m| {
                                        self.bar_middle(m);
                                    });
                                },
                            );
                            let right = &mut cols[2];
                            right.allocate_ui(
                                Vec2::new(right.available_width(), theme::BAR_CARD_H),
                                |r| {
                                    r.with_layout(egui::Layout::right_to_left(Align::Center), |r| {
                                        self.bar_right(r);
                                    });
                                },
                            );
                        });
                    });
                    ui.add_space(pad);
                });
            });
    }

    fn bar_left(&mut self, ui: &mut egui::Ui) {
        let cur = self.p.queue.get(self.p.cur).cloned();
        let Some(t) = cur else {
            self.paint_thumb_inline(ui, theme::BAR_COVER, "");
            ui.weak("Nothing playing");
            return;
        };
        let liked = self.lib.is_liked(&t.id);
        let mut heart = false;
        let mut artist_click = false;
        self.paint_thumb_inline(ui, theme::BAR_COVER, &t.id);
        ui.add_space(8.0);
        ui.vertical(|ui| {
            ui.set_max_width(240.0);
            let title = theme::text(&theme::truncate(&t.title, 34), 14.0, theme::sans_semi(), FG);
            ui.add(Label::new(title).truncate());
            let artist = theme::text(&theme::truncate(&t.uploader, 34), 12.0, theme::sans(), MUTED_FG);
            if ui
                .add(
                    Button::new(artist)
                        .fill(Color32::TRANSPARENT)
                        .min_size(Vec2::new(0.0, 18.0)),
                )
                .clicked()
            {
                artist_click = true;
            }
            let status = {
                let mut s = if self.p.playing && self.p.paused {
                    "paused".to_string()
                } else if !self.p.playing {
                    "stopped".to_string()
                } else {
                    String::new()
                };
                match self.p.repeat {
                    1 => s.push_str(" · repeat one"),
                    2 => s.push_str(" · repeat all"),
                    _ => {}
                }
                if self.p.shuffle {
                    s.push_str(" · shuffle");
                }
                if !self.p.status.is_empty() {
                    if !s.is_empty() {
                        s.push_str(" · ");
                    }
                    s.push_str(&self.p.status);
                }
                s
            };
            if !status.is_empty() {
                ui.weak(theme::text(&status, 10.5, theme::sans(), MUTED_FG));
            }
        });
        ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
            if theme::icon_btn(
                ui,
                if liked { theme::I_FAV } else { theme::I_FAV_BORDER },
                18.0,
                if liked { theme::ACCENT } else { MUTED_FG },
            )
            .clicked()
            {
                heart = true;
            }
            if theme::icon_btn(ui, theme::I_ADD, 18.0, MUTED_FG).clicked() {
                self.add_to_queue(&t);
            }
        });
        if heart {
            self.toggle_like(&t);
        }
        if artist_click {
            let up = t.uploader.clone();
            self.open_artist(&up);
        }
    }

    fn bar_middle(&mut self, ui: &mut egui::Ui) {
        let (elapsed, dur) = {
            let e = state::elapsed_s(&self.p, Instant::now());
            let d = self
                .p
                .queue
                .get(self.p.cur)
                .map(|t| t.seconds)
                .unwrap_or(0);
            (e as f64, d as f64)
        };
        // Transport row (bar.rs: shuffle, prev, PLAY 32 round accent, next, repeat).
        ui.horizontal(|ui| {
            let sh_on = self.p.shuffle;
            if theme::icon_btn(ui, theme::I_SHUFFLE, 20.0, if sh_on { theme::ACCENT } else { MUTED_FG }).clicked() {
                self.p.shuffle = !self.p.shuffle;
            }
            if theme::icon_btn(ui, theme::I_PREV, 20.0, FG).clicked() {
                self.skip_prev();
            }
            let playing = self.p.playing;
            let paused = self.p.paused;
            let label = if playing && !paused { theme::I_PAUSE } else { theme::I_PLAY };
            let r = ui.add(
                Button::new(theme::icon(label, 20.0, ON_ACCENT))
                    .fill(theme::ACCENT)
                    .corner_radius(CornerRadius::same(16))
                    .min_size(Vec2::splat(theme::PLAY_BTN)),
            );
            if r.clicked() && playing {
                self.toggle_pause();
            }
            if theme::icon_btn(ui, theme::I_NEXT, 20.0, FG).clicked() {
                self.skip_next();
            }
            let rep = match self.p.repeat {
                0 => (theme::I_REPEAT, MUTED_FG),
                1 => (theme::I_REPEAT_ONE, theme::ACCENT),
                _ => (theme::I_REPEAT, theme::ACCENT),
            };
            if theme::icon_btn(ui, rep.0, 20.0, rep.1).clicked() {
                self.p.repeat = (self.p.repeat + 1) % 3;
            }
        });
        // Seek row (bar.rs: 1.25rem high, times text_xs).
        ui.horizontal(|ui| {
            let shown = self.st.seek_drag.unwrap_or(elapsed).round() as u64;
            ui.weak(theme::text(&state::fmt_time(shown), 11.0, theme::sans(), MUTED_FG));
            let w = (ui.available_width() - 96.0).max(80.0);
            let mut drag = self.st.seek_drag.take();
            self.seek_slider(ui, &mut drag, elapsed, dur, w);
            self.st.seek_drag = drag;
            let _ = self.st.seek_drag.unwrap_or(elapsed);
            ui.weak(theme::text(&state::fmt_time(dur.round() as u64), 11.0, theme::sans(), MUTED_FG));
        });
    }

    fn bar_right(&mut self, ui: &mut egui::Ui) {
        // Lyrics + queue buttons open the full-screen player's tabs.
        if theme::icon_btn(
            ui,
            theme::I_LYRICS,
            20.0,
            if self.st.player_tab == PlayerTab::Lyrics { theme::ACCENT } else { FG },
        )
        .clicked()
        {
            self.st.player_tab = PlayerTab::Lyrics;
            self.st.tab = Tab::Player;
        }
        if theme::icon_btn(
            ui,
            theme::I_QUEUE,
            20.0,
            if self.st.player_tab == PlayerTab::Queue { theme::ACCENT } else { FG },
        )
        .clicked()
        {
            self.st.player_tab = PlayerTab::Queue;
            self.st.tab = Tab::Player;
        }
        let muted = self.p.volume == 0;
        if theme::icon_btn(ui, if muted { theme::I_VOLUME_OFF } else { theme::I_VOLUME }, 20.0, MUTED_FG).clicked() {
            let nv = if muted { 80u64 } else { 0 };
            self.set_volume(nv);
        }
        self.volume_slider(ui);
        ui.weak(theme::text(&format!("{}%", self.p.volume), 11.0, theme::sans(), MUTED_FG));
    }
}

/// The row's hover actions, filled by `list_row`.
#[derive(Default)]
pub struct RowActions {
    pub play: bool,
    pub up: bool,
    pub down: bool,
    pub remove: bool,
    pub artist: Option<String>,
}

/// A player tab pill with its icon (detail.rs Queue | Lyrics).
fn pill_tab(ui: &mut egui::Ui, label: &str, icon: &str, selected: bool) -> egui::Response {
    let col = if selected { theme::ACCENT } else { MUTED_FG };
    ui.horizontal(|ui| {
        ui.label(theme::icon(icon, 16.0, col));
        ui.add(
            Button::new(theme::text(label, 14.0, theme::sans_semi(), if selected { theme::ACCENT } else { FG }))
                .fill(Color32::TRANSPARENT)
                .min_size(Vec2::new(0.0, 26.0)),
        )
    })
    .inner
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ui_state_defaults_to_home() {
        let st = UiState::default();
        assert_eq!(st.tab, Tab::Home);
        assert_eq!(st.player_tab, PlayerTab::Lyrics);
        assert_eq!(st.lib_tab, LibTab::Liked);
        assert!(!st.searching);
        assert_eq!(st.seek_drag, None);
        assert!(st.artist_query.is_empty());
        assert!(st.chip.is_none());
    }

    #[test]
    fn tabs_cover_all_views() {
        let all = [
            Tab::Home,
            Tab::Search,
            Tab::Queue,
            Tab::Library,
            Tab::Artist,
            Tab::Player,
        ];
        assert_eq!(all.len(), 6);
        assert_ne!(Tab::Home, Tab::Player);
    }
}
