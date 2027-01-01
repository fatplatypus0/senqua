//! senqua: a super-light anonymous YouTube Music client with lyrics.
//!
//! The player process is a thin orchestrator: yt-dlp searches and resolves,
//! ffmpeg decodes, aplay sinks, and senqua itself renders the GUI (egui/eframe,
//! glow renderer), spawns those tools and signals their pids. No cookies, no
//! accounts: streams come from anonymous innertube requests and yt-dlp client
//! doors, in the documented order. Lyrics come from LRCLIB; cover art from the
//! standard YouTube thumbnail CDN.
use std::process::ExitCode;

mod app;
mod art;
mod library;
mod lyrics;
mod net;
mod search;
mod state;
mod stream;
mod ui;
mod util;
mod watcher;

fn main() -> ExitCode {
    let mut args = std::env::args().skip(1);
    let mut query = String::new();
    if let Some(a) = args.next() {
        match a.as_str() {
            "--version" => {
                println!("senqua {}", env!("CARGO_PKG_VERSION"));
                return ExitCode::SUCCESS;
            }
            "--help" => {
                println!("senqua — anonymous YouTube Music client with lyrics");
                println!();
                println!("usage: senqua [search terms]");
                println!();
                println!("In-app search, queue, library, synced lyrics with click-to-seek.");
                println!("Playback is anonymous: no cookies, no accounts.");
                return ExitCode::SUCCESS;
            }
            other => query = other.to_string(),
        }
    }
    let options = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default()
            .with_inner_size([1180.0, 740.0])
            .with_min_inner_size([900.0, 560.0])
            .with_title("senqua"),
        renderer: eframe::Renderer::Glow,
        ..Default::default()
    };
    match eframe::run_native(
        "senqua",
        options,
        Box::new(move |cc| Ok(Box::new(app::SenquaApp::new(cc, &query)))),
    ) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("senqua: {e}");
            ExitCode::FAILURE
        }
    }
}
