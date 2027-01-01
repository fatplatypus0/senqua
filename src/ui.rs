//! GUI: the senqua desktop client, styled after limusic: a left sidebar with
//! nav pills and recently played; a home screen with greeting, mood chips and
//! cover-card rows; search results as a cover-card grid; library rows; a
//! synced-lyrics side panel; and a full play bar with a circular accent play
//! button. egui 0.38.1 APIs verified from source (port/README.md). Actions are
//! methods on `SenquaApp`.
use std::time::Instant;

use eframe::egui::{self, Align, Align2, Button, CornerRadius, FontId, Image, Key, Label, Rect, RichText, ScrollArea, Sense, Slider, Vec2};

use crate::app::SenquaApp;
use crate::lyrics;
use crate::net;
use crate::state::{self, Track};
use crate::theme;
use crate::watcher;

/// Which central tab is visible.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Tab {
    Home,
    Search,
    Queue,
    Library,
}

/// UI-only state: search box, tabs, lyrics cache for the current track,
/// in-flight drag values.
#[derive(Debug)]
pub struct UiState {
    pub search: String,
    pub last_query: String,
    pub tab: Tab,
    pub results: Vec<Track>,
    pub searching: bool,
    pub search_focused: bool,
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
            lyrics: None,
            lyrics_for: None,
            lyrics_loading: false,
            active_line: None,
            lyric_scrolled: None,
            seek_drag: None,
            vol_drag: None,
        }
    }
}

const CARD: f32 = 132.0;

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

    // ------------------------------------------------------------ sidebar

    /// Left sidebar: brand, nav pills, recently played, version.
    pub fn sidebar(&mut self, ui: &mut egui::Ui) {
        egui::Panel::left("sidebar")
            .exact_size(228.0)
            .resizable(false)
            .show(ui, |ui| {
                ui.add_space(10.0);
                theme::brand(ui);
                ui.add_space(14.0);
                if theme::pill(ui, self.st.tab == Tab::Home, "Home").clicked() {
                    self.st.tab = Tab::Home;
                }
                if theme::pill(ui, self.st.tab == Tab::Search, "Search").clicked() {
                    self.st.tab = Tab::Search;
                }
                if theme::pill(ui, self.st.tab == Tab::Queue, "Queue").clicked() {
                    self.st.tab = Tab::Queue;
                }
                if theme::pill(ui, self.st.tab == Tab::Library, "Library").clicked() {
                    self.st.tab = Tab::Library;
                }
                ui.add_space(12.0);
                ui.separator();
                ui.add_space(4.0);
                ui.strong("Recently played");
                let recent: Vec<Track> = self.lib.history.iter().take(6).cloned().collect();
                if recent.is_empty() {
                    ui.weak("Nothing yet");
                } else {
                    for t in recent {
                        let liked = self.lib.is_liked(&t.id);
                        let mark = if liked { "♥" } else { "·" };
                        let label = RichText::new(format!("{mark} {}", truncate(&t.title, 20)))
                            .size(13.0);
                        let r = ui.add(
                            Button::new(label)
                                .fill(egui::Color32::TRANSPARENT)
                                .min_size(Vec2::new(192.0, 22.0)),
                        );
                        if r.clicked() {
                            self.play_track(&t);
                        }
                    }
                }
                ui.add_space(8.0);
                match &self.upd.available {
                    Some(rel) => {
                        let label = match &self.upd.status {
                            Some(s) if self.upd.busy => s.clone(),
                            _ => format!("Update to v{}", rel.version),
                        };
                        if ui
                            .add(
                                Button::new(RichText::new(label).size(13.5)).fill(theme::ACCENT),
                            )
                            .clicked()
                        {
                            self.start_update(rel.clone());
                        }
                        if let Some(st) = &self.upd.status {
                            if !self.upd.busy {
                                ui.weak(RichText::new(st).size(11.0));
                            }
                        }
                    }
                    None => {
                        ui.weak(concat!("senqua v", env!("CARGO_PKG_VERSION")));
                        if let Some(st) = &self.upd.status {
                            ui.weak(RichText::new(st).size(11.0));
                        }
                    }
                }
            });
    }

    // ------------------------------------------------------------ panels

    /// Right side panel: synced lyrics with click-to-seek on the text rect
    /// only, centered via a computed dx (never galley halign).
    pub fn lyrics_panel(&mut self, ui: &mut egui::Ui) {
        egui::Panel::right("lyrics")
            .exact_size(330.0)
            .show(ui, |ui| {
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    ui.strong("Lyrics");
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
                    ScrollArea::vertical().auto_shrink([false, false]).show(
                        ui,
                        |ui| {
                            ui.label(plain);
                        },
                    );
                } else {
                    ui.weak("No lyrics found for this track.");
                }
            });
    }

    fn synced_lyrics(&mut self, ui: &mut egui::Ui, lines: &[lyrics::LrcLine]) {
        let elapsed = state::elapsed_s(&self.p, Instant::now()) as f64;
        let act = lyrics::active_line(lines, elapsed);
        if act != self.st.active_line {
            self.st.active_line = act;
            self.st.lyric_scrolled = None;
        }
        ScrollArea::vertical().auto_shrink([false, false]).show(
            ui,
            |ui| {
                for (i, line) in lines.iter().enumerate() {
                    let active = Some(i) == self.st.active_line;
                    let color = if active {
                        ui.visuals().strong_text_color()
                    } else {
                        ui.visuals().weak_text_color()
                    };
                    let font = FontId::proportional(if active { 19.0 } else { 16.5 });
                    let gal = ui.painter().layout_no_wrap(line.text.clone(), font, color);
                    let gsize = gal.size();
                    let row_h = (gsize.y + 10.0).max(22.0);
                    let (rect, resp) = ui
                        .allocate_exact_size(Vec2::new(ui.available_width(), row_h), Sense::click());
                    // Center via a computed dx; galley Center would center
                    // around the paint origin instead (egui 0.36+ fact).
                    let dx = ((rect.width() - gsize.x) / 2.0).max(0.0);
                    let text_rect =
                        Rect::from_min_size(rect.left_top() + Vec2::new(dx, 5.0), gsize);
                    if active {
                        ui.painter().rect_filled(
                            text_rect.expand(8.0),
                            6.0,
                            ui.visuals().selection.bg_fill,
                        );
                    }
                    ui.painter().galley(text_rect.left_top(), gal, color);
                    if resp.clicked() {
                        if let Some(pos) = resp.interact_pointer_pos() {
                            // Clicks count only inside the painted text rect.
                            if text_rect.contains(pos) {
                                self.seek_to(line.t);
                            }
                        }
                    }
                    // Follow the active line, centered, once per change.
                    if active && self.st.lyric_scrolled != self.st.active_line {
                        ui.scroll_to_rect(text_rect, Some(Align::Center));
                        self.st.lyric_scrolled = self.st.active_line;
                    }
                }
            },
        );
    }

    // ------------------------------------------------------------ central

    /// Central area: per-tab views.
    pub fn central_panel(&mut self, ui: &mut egui::Ui) {
        egui::CentralPanel::default().show(ui, |ui| match self.st.tab {
            Tab::Home => self.home_view(ui),
            Tab::Search => self.search_view(ui),
            Tab::Queue => self.queue_view(ui),
            Tab::Library => self.library_view(ui),
        });
    }

    fn home_view(&mut self, ui: &mut egui::Ui) {
        ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            ui.add_space(4.0);
            ui.label(RichText::new(theme::greeting()).size(28.0).strong());
            ui.add_space(6.0);
            ui.horizontal_wrapped(|ui| {
                ui.weak("Moods:");
                for c in theme::CHIPS {
                    if theme::chip(ui, c).clicked() {
                        self.st.search = c.to_string();
                        self.do_search();
                    }
                }
            });
            ui.add_space(10.0);

            let recent: Vec<Track> = self.lib.history.iter().take(10).cloned().collect();
            if !recent.is_empty() {
                ui.strong("Recently played");
                self.card_row(ui, ("recent", &recent));
                ui.add_space(10.0);
            }
            let picks: Vec<Track> = self.st.results.iter().take(10).cloned().collect();
            if !picks.is_empty() {
                ui.strong(format!("From your search — {}", self.st.last_query));
                self.card_row(ui, ("picks", &picks));
            }
            if recent.is_empty() && picks.is_empty() {
                ui.weak(
                    "Search for music (mood chips above or the Search tab), play something, and it will show up here.",
                );
            }
        });
    }

    fn search_view(&mut self, ui: &mut egui::Ui) {
        self.search_bar(ui);
        ui.add_space(6.0);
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
        ui.weak(format!("{} results", results.len()));
        ui.add_space(4.0);
        ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            egui::Grid::new("results_grid")
                .num_columns(5)
                .min_col_width(150.0)
                .spacing([14.0, 14.0])
                .show(ui, |ui| {
                    for chunk in results.chunks(5) {
                        for t in chunk {
                            self.cover_card(ui, ("grid", t.id.as_str(), ""), t);
                        }
                        ui.end_row();
                    }
                });
        });
    }

    fn queue_view(&mut self, ui: &mut egui::Ui) {
        let queue = self.p.queue.clone();
        let (cur, playing) = (self.p.cur, self.p.playing);
        if queue.is_empty() {
            ui.weak("Queue is empty — add tracks from Results, your Library, or the Home cards.");
            return;
        }
        ui.horizontal(|ui| {
            if ui.add(egui::Button::new("Clear queue").small()).clicked() {
                self.clear_queue();
            }
            ui.weak(format!("{} tracks", queue.len()));
        });
        ui.separator();
        ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            for (i, t) in queue.iter().enumerate() {
                ui.push_id(("q", i, ""), |ui| {
                    ui.horizontal(|ui| {
                        let mark = if i == cur && playing {
                            "▶ "
                        } else if i == cur {
                            "· "
                        } else {
                            "  "
                        };
                        self.thumb(ui, &t.id, 44.0);
                        ui.vertical(|ui| {
                            ui.strong(RichText::new(format!(
                                "{mark}{}",
                                t.title
                            )).size(14.5));
                            ui.weak(format!(
                                "{} · {}",
                                t.uploader,
                                state::fmt_time(t.seconds)
                            ));
                        });
                        if i == cur {
                            ui.weak("now");
                        } else if ui.add(Button::new("Play").small()).clicked() {
                            self.play_track(t);
                        }
                        if ui.add(Button::new("↑").small()).clicked() {
                            state::move_up(&mut self.p, i);
                        }
                        if ui.add(Button::new("↓").small()).clicked() {
                            state::move_down(&mut self.p, i);
                        }
                        if ui.add(Button::new("✕").small()).clicked() {
                            state::remove_at(&mut self.p, i, &self.tx_cmd);
                        }
                    });
                    ui.separator();
                });
            }
        });
    }

    fn library_view(&mut self, ui: &mut egui::Ui) {
        let likes = self.lib.likes.clone();
        let history = self.lib.history.clone();
        ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            ui.add_space(2.0);
            ui.strong("Liked tracks");
            ui.add_space(2.0);
            if likes.is_empty() {
                ui.weak("Nothing liked yet — use ♥ in the play bar.");
            } else {
                for (i, t) in likes.iter().enumerate() {
                    self.lib_row(ui, ("like", i, ""), t);
                }
            }
            ui.add_space(10.0);
            ui.strong("Recently played");
            ui.add_space(2.0);
            if history.is_empty() {
                ui.weak("Nothing played yet.");
            } else {
                for (i, t) in history.iter().enumerate() {
                    self.lib_row(ui, ("hist", i, ""), t);
                }
            }
        });
    }

    fn lib_row(&mut self, ui: &mut egui::Ui, salt: (&str, usize, &str), t: &Track) {
        ui.push_id(salt, |ui| {
            ui.horizontal(|ui| {
                self.thumb(ui, &t.id, 44.0);
                ui.vertical(|ui| {
                    ui.strong(RichText::new(&t.title).size(14.5));
                    ui.weak(format!(
                        "{} · {}",
                        t.uploader,
                        state::fmt_time(t.seconds)
                    ));
                });
                if ui.add(Button::new("Play").small()).clicked() {
                    self.play_track(t);
                }
                if ui.add(Button::new("+ Queue").small()).clicked() {
                    self.add_to_queue(t);
                }
                if ui
                    .add(Button::new(if self.lib.is_liked(&t.id) { "♥" } else { "♡" }).small())
                    .clicked()
                {
                    self.toggle_like(t);
                }
            });
            ui.separator();
        });
    }

    fn search_bar(&mut self, ui: &mut egui::Ui) {
        let mut submit = false;
        ui.horizontal(|ui| {
            let r = ui.add(
                egui::TextEdit::singleline(&mut self.st.search)
                    .hint_text("Search YouTube Music…  (Enter)")
                    .desired_width(420.0),
            );
            self.st.search_focused = r.has_focus();
            submit |= r.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
            if ui.add(Button::new("Search").fill(theme::ACCENT)).clicked() {
                submit = true;
            }
            if self.st.searching {
                ui.spinner();
            }
        });
        if submit {
            self.do_search();
        }
    }

    // ------------------------------------------------------------ widgets

    /// A row of cover cards in a horizontal scroll area.
    fn card_row(&mut self, ui: &mut egui::Ui, salt: (&str, &[Track])) {
        let items: Vec<Track> = salt.1.to_vec();
        ScrollArea::horizontal()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    for t in &items {
                        self.cover_card(ui, (salt.0, t.id.as_str(), ""), t);
                    }
                });
            });
    }

    /// One cover card: art, title, uploader, actions.
    fn cover_card(&mut self, ui: &mut egui::Ui, salt: (&str, &str, &str), t: &Track) {
        ui.push_id(salt, |ui| {
            ui.vertical(|ui| {
                self.thumb(ui, &t.id, CARD);
                ui.add_sized(
                    [CARD, 18.0],
                    Label::new(RichText::new(&t.title).size(13.5).strong()).truncate(),
                );
                ui.add_sized(
                    [CARD, 16.0],
                    Label::new(RichText::new(&t.uploader).size(12.0).weak()).truncate(),
                );
                ui.horizontal(|ui| {
                    if ui.add(Button::new("▶").small()).clicked() {
                        self.play_track(t);
                    }
                    if ui.add(Button::new("+").small()).clicked() {
                        self.add_to_queue(t);
                    }
                });
            });
            ui.add_space(2.0);
        });
    }

    /// Cover art thumbnail (cached texture) or a charcoal placeholder box.
    fn thumb(&mut self, ui: &mut egui::Ui, id: &str, size: f32) {
        let tex = self.art.get(id).cloned();
        match tex {
            Some(tex) => {
                ui.add(
                    Image::new(&tex)
                        .max_size(Vec2::splat(size))
                        .corner_radius(8),
                );
            }
            None => {
                let (rect, _) = ui.allocate_exact_size(Vec2::splat(size), Sense::hover());
                ui.painter().rect_filled(rect, 8, theme::CARD_BG);
                ui.painter().text(
                    rect.center(),
                    Align2::CENTER_CENTER,
                    "♪",
                    FontId::proportional(size * 0.42),
                    ui.visuals().weak_text_color(),
                );
            }
        }
    }

    // ------------------------------------------------------------ playbar

    /// Bottom play bar: cover + info + like | transport + seek | modes + volume.
    pub fn playbar(&mut self, ui: &mut egui::Ui) {
        egui::Panel::bottom("playbar")
            .exact_size(96.0)
            .show(ui, |ui| {
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    self.playbar_left(ui);
                    ui.separator();
                    self.playbar_middle(ui);
                    ui.separator();
                    self.playbar_right(ui);
                });
            });
    }

    fn playbar_left(&mut self, ui: &mut egui::Ui) {
        let cur = self.p.queue.get(self.p.cur).cloned();
        let Some(t) = cur else {
            self.thumb(ui, "", 56.0);
            ui.weak("Nothing playing");
            return;
        };
        self.thumb(ui, &t.id, 56.0);
        ui.vertical(|ui| {
            ui.strong(RichText::new(&t.title).size(14.5));
            ui.weak(&t.uploader);
            let mut s = if self.p.playing && self.p.paused {
                "paused".to_string()
            } else if self.p.playing {
                String::new()
            } else {
                "stopped".to_string()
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
            if !s.is_empty() {
                ui.weak(RichText::new(s).size(11.5));
            }
        });
        let liked = self.lib.is_liked(&t.id);
        if ui
            .add(Button::new(if liked { "♥" } else { "♡" }).small())
            .clicked()
        {
            self.toggle_like(&t);
        }
    }

    fn playbar_middle(&mut self, ui: &mut egui::Ui) {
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
        ui.vertical(|ui| {
            // Transport row with the big circular accent play button.
            ui.horizontal(|ui| {
                if ui.add(Button::new("⏮").small()).clicked() {
                    self.skip_prev();
                }
                let playing = self.p.playing;
                let paused = self.p.paused;
                let label = if playing && !paused { "⏸" } else { "▶" };
                let r = ui.add(
                    Button::new(RichText::new(label).size(19.0))
                        .fill(theme::ACCENT)
                        .corner_radius(CornerRadius::same(21))
                        .min_size(Vec2::splat(42.0)),
                );
                if r.clicked() && playing {
                    self.toggle_pause();
                }
                if ui.add(Button::new("⏭").small()).clicked() {
                    self.skip_next();
                }
                let shown = self.st.seek_drag.unwrap_or(elapsed).round() as u64;
                ui.weak(format!(
                    "{} / {}",
                    state::fmt_time(shown),
                    state::fmt_time(dur.round() as u64)
                ));
            });
            // Seek slider: preview while dragging, apply on release.
            let mut v = self.st.seek_drag.unwrap_or(elapsed);
            let r = ui.add(
                Slider::new(&mut v, 0.0..=dur.max(1.0))
                    .show_value(false)
                    .text(""),
            );
            if r.changed() {
                self.st.seek_drag = Some(v);
            }
            let release = r.drag_stopped()
                || (self.st.seek_drag.is_some()
                    && !r.dragged()
                    && !r.is_pointer_button_down_on());
            if release {
                if let Some(d) = self.st.seek_drag.take() {
                    self.seek_to(d);
                }
            }
        });
    }

    fn playbar_right(&mut self, ui: &mut egui::Ui) {
        ui.vertical(|ui| {
            ui.horizontal(|ui| {
                let rep = match self.p.repeat {
                    0 => "Repeat: off",
                    1 => "Repeat: one",
                    _ => "Repeat: all",
                };
                if ui
                    .add(
                        Button::new(RichText::new(rep).size(12.5))
                            .fill(if self.p.repeat != 0 { theme::ACCENT } else { theme::CARD_BG })
                            .small(),
                    )
                    .clicked()
                {
                    self.p.repeat = (self.p.repeat + 1) % 3;
                }
                let sh = if self.p.shuffle {
                    "Shuffle: on"
                } else {
                    "Shuffle: off"
                };
                if ui
                    .add(
                        Button::new(RichText::new(sh).size(12.5))
                            .fill(if self.p.shuffle { theme::ACCENT } else { theme::CARD_BG })
                            .small(),
                    )
                    .clicked()
                {
                    self.p.shuffle = !self.p.shuffle;
                }
            });
            ui.horizontal(|ui| {
                ui.weak("vol");
                let mut v = self.st.vol_drag.unwrap_or(self.p.volume);
                let r = ui.add_sized(
                    [110.0, 18.0],
                    Slider::new(&mut v, 0..=100).show_value(false).text(""),
                );
                if r.changed() {
                    self.st.vol_drag = Some(v);
                }
                let release = r.drag_stopped()
                    || (self.st.vol_drag.is_some()
                        && !r.dragged()
                        && !r.is_pointer_button_down_on());
                if release {
                    if let Some(nv) = self.st.vol_drag.take() {
                        self.set_volume(nv);
                    }
                }
                ui.weak(format!("{}%", self.p.volume));
            });
        });
    }

    pub fn clear_queue(&mut self) {
        state::clear_queue(&mut self.p, &self.tx_cmd);
    }
}

/// Truncates for display in tight rows.
fn truncate(s: &str, max_chars: usize) -> String {
    if s.chars().count() <= max_chars {
        return s.to_string();
    }
    let cut: String = s.chars().take(max_chars.saturating_sub(1)).collect();
    format!("{cut}…")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn truncate_adds_an_ellipsis() {
        assert_eq!(truncate("hi", 10), "hi");
        assert_eq!(truncate("abcdefghijk", 10), "abcdefghi…");
        assert_eq!(truncate("üüüüüüüüüü", 5), "üüüü…");
    }

    #[test]
    fn ui_state_defaults_to_home() {
        let st = UiState::default();
        assert_eq!(st.tab, Tab::Home);
        assert!(!st.searching);
        assert_eq!(st.seek_drag, None);
    }
}
