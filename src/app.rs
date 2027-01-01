//! App wiring: the UI thread owns the `Player` and all GUI state; one watcher
//! thread owns playback processes (resolve + ffmpeg | aplay), one net worker
//! thread owns search / lyrics / cover art. Everything crosses via channels.
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, Sender};
use std::time::Duration;

use eframe::egui;

use crate::art;
use crate::fonts;
use crate::library;
use crate::net;
use crate::state;
use crate::ui::UiState;
use crate::update;
use crate::watcher::{self, Msg};

pub struct SenquaApp {
    pub p: state::Player,
    pub st: UiState,
    pub lib: library::Library,
    pub art: art::TextureCache,
    pub big: art::BigCover,
    pub tx_cmd: Sender<watcher::Cmd>,
    pub rx_msg: Receiver<watcher::Msg>,
    pub tx_net: Sender<net::Job>,
    pub rx_net: Receiver<net::Update>,
    pub tx_check: Sender<update::Cmd>,
    pub rx_upd_evt: Receiver<update::Event>,
    pub upd: update::UiState,
    pub lib_path: Option<PathBuf>,
}

impl SenquaApp {
    pub fn new(cc: &eframe::CreationContext<'_>, query: &str) -> Self {
        fonts::install(&cc.egui_ctx);
        fonts::apply_visuals(&cc.egui_ctx);
        let agent = ureq::AgentBuilder::new()
            .timeout_read(Duration::from_secs(15))
            .timeout_write(Duration::from_secs(15))
            .build();

        let (tx_cmd, rx_cmd) = std::sync::mpsc::channel::<watcher::Cmd>();
        let (tx_msg, rx_msg) = std::sync::mpsc::channel::<watcher::Msg>();
        // Worker threads are governed purely by their channels: when the app
        // (and its senders) drops, both exit; Drop below stops the pipeline.
        watcher::spawn(rx_cmd, tx_msg, agent.clone());

        let (tx_job, rx_job) = std::sync::mpsc::channel::<net::Job>();
        let (tx_upd, rx_upd) = std::sync::mpsc::channel::<net::Update>();
        net::spawn(rx_job, tx_upd, agent);

        // Self-update checker: anonymous GitHub Releases poll (startup +
        // every 5 min) plus one-shot apply commands from the UI.
        let (tx_check, rx_check) = std::sync::mpsc::channel::<update::Cmd>();
        let (tx_uev, rx_uev) = std::sync::mpsc::channel::<update::Event>();
        update::spawn(rx_check, tx_uev);

        let lib_path = library::library_path();
        let lib = lib_path
            .as_deref()
            .map(library::Library::load)
            .unwrap_or_default();

        let mut app = SenquaApp {
            p: state::Player::new(),
            st: UiState::default(),
            lib,
            art: art::TextureCache::new(24),
            big: art::BigCover::new(),
            tx_cmd,
            rx_msg,
            tx_net: tx_job,
            rx_net: rx_upd,
            tx_check,
            rx_upd_evt: rx_uev,
            upd: update::UiState::default(),
            lib_path,
        };
        if !query.trim().is_empty() {
            app.st.search = query.trim().to_string();
            app.do_search();
        } else {
            // The home feed starts alive: Top picks from a default search,
            // exactly how limusic greets with content (home.rs fetch(None)).
            app.feed_search("top music hits");
        }
        app
    }

    pub fn save_library(&mut self) {
        if let Some(path) = &self.lib_path {
            self.lib.save(path);
        }
    }

    /// One-click self-update: the checker thread downloads, verifies and
    /// installs; events land in `poll`.
    pub fn start_update(&mut self, rel: update::Release) {
        if self.upd.busy {
            return;
        }
        self.upd.busy = true;
        self.upd.status = Some("starting…".to_string());
        let _ = self.tx_check.send(update::Cmd::Apply(rel));
    }

    /// Relaunches senqua and closes this instance (after an update install).
    fn relaunch(&self, ctx: &egui::Context) {
        if let Ok(exe) = std::env::current_exe() {
            let _ = std::process::Command::new(exe).spawn();
        }
        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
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
        self.st.tab = crate::ui::Tab::Artist;
        let _ = self.tx_net.send(net::Job::Search { query: q });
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

    /// Drains watcher notifications and net-worker updates. Never blocks.
    fn poll(&mut self, ctx: &egui::Context) {
        while let Ok(e) = self.rx_upd_evt.try_recv() {
            match e {
                update::Event::Available(r) => self.upd.available = Some(r),
                update::Event::UpToDate => {}
                update::Event::Progress(s) => self.upd.status = Some(s),
                update::Event::Installed => {
                    self.upd.busy = false;
                    self.upd.status = Some("installed — restarting…".to_string());
                    self.relaunch(ctx);
                }
                update::Event::Failed(e) => {
                    self.upd.busy = false;
                    self.upd.status = Some(format!("update failed: {e}"));
                }
            }
        }
        while let Ok(m) = self.rx_msg.try_recv() {
            if let Msg::Started(g) = &m {
                if *g == self.p.gen {
                    // A track actually started: fetch lyrics + cover, record
                    // history, reset in-flight drag values.
                    self.st.seek_drag = None;
                    self.st.vol_drag = None;
                    if let Some(t) = self.p.queue.get(self.p.cur).cloned() {
                        self.lib.push_history(&t);
                        self.save_library();
                        self.st.lyrics = None;
                        self.st.lyrics_for = None;
                        self.st.lyrics_loading = true;
                        self.st.active_line = None;
                        self.st.lyric_scrolled = None;
                        let _ = self.tx_net.send(net::Job::Lyrics {
                            gen: *g,
                            id: t.id.clone(),
                            title: t.title.clone(),
                            uploader: t.uploader.clone(),
                            seconds: t.seconds,
                        });
                        let _ = self.tx_net.send(net::Job::Cover {
                            id: t.id.clone(),
                            big: false,
                        });
                    }
                }
            }
            state::on_msg(&mut self.p, m, &self.tx_cmd);
        }
        while let Ok(u) = self.rx_net.try_recv() {
            match u {
                net::Update::Results { query, result } => {
                    let artist_q = self.st.artist_query.clone();
                    if !artist_q.is_empty() && query == artist_q {
                        self.st.artist_loading = false;
                        self.st.artist_results = result.unwrap_or_default();
                    } else if query == self.st.last_query {
                        self.st.searching = false;
                        match result {
                            Ok(ts) => {
                                self.st.results = ts;
                                if self.st.results.is_empty() {
                                    self.p.status = "no results".to_string();
                                }
                            }
                            Err(e) => {
                                self.st.results = Vec::new();
                                self.p.status = format!("search failed: {e}");
                            }
                        }
                    }
                }
                net::Update::Lyrics { gen, id, lyrics } => {
                    self.st.lyrics_loading = false;
                    let current = self
                        .p
                        .queue
                        .get(self.p.cur)
                        .map(|t| t.id.clone())
                        .unwrap_or_default();
                    if gen == self.p.gen && id == current {
                        self.st.lyrics = lyrics;
                        self.st.lyrics_for = Some(id);
                        self.st.active_line = None;
                        self.st.lyric_scrolled = None;
                    }
                }
                net::Update::Cover { id, big, image } => {
                    if let Some(img) = image {
                        if big {
                            self.big.put(ctx, &id, img);
                        } else {
                            self.art.put(ctx, &id, img);
                        }
                    }
                }
            }
        }
    }

    /// Global keyboard shortcuts (inactive while the search box is focused).
    fn shortcuts(&mut self, ui: &egui::Ui) {
        let esc = ui.input(|i| i.key_pressed(egui::Key::Escape));
        if esc && self.st.tab == crate::ui::Tab::Player {
            self.st.tab = crate::ui::Tab::Home;
            return;
        }
        if self.st.search_focused {
            return;
        }
        let (space, n, b, h, l) = ui.input(|i| {
            (
                i.key_pressed(egui::Key::Space),
                i.key_pressed(egui::Key::N),
                i.key_pressed(egui::Key::B),
                i.key_pressed(egui::Key::H),
                i.key_pressed(egui::Key::L),
            )
        });
        if space {
            self.toggle_pause();
        }
        if n {
            self.skip_next();
        }
        if b {
            self.skip_prev();
        }
        if h {
            self.seek_delta(-10);
        }
        if l {
            self.seek_delta(10);
        }
    }
}

impl eframe::App for SenquaApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        // The progress bar ticks without any input.
        ui.ctx()
            .request_repaint_after(Duration::from_millis(200));
        let ctx = ui.ctx().clone();
        self.poll(&ctx);
        self.shortcuts(ui);
        self.sidebar(ui);
        self.topbar(ui);
        if self.st.tab != crate::ui::Tab::Player {
            self.playbar(ui);
            self.lyrics_panel(ui);
        }
        self.central_panel(ui);
    }
}

impl Drop for SenquaApp {
    fn drop(&mut self) {
        // Ask the watcher to kill any running pipeline, and give it a beat to
        // do so before the channel closes and the thread exits anyway.
        let _ = self.tx_cmd.send(watcher::Cmd::Stop);
        std::thread::sleep(Duration::from_millis(250));
    }
}
