//! senqua: a super-light anonymous YouTube Music player.
//!
//! The player process is a thin orchestrator: yt-dlp searches and resolves,
//! ffmpeg decodes, aplay sinks, and senqua itself only renders terminal cells,
//! spawns those tools and signals their process ids. No cookies, no accounts:
//! streams come from anonymous innertube requests and yt-dlp client doors, in
//! the documented order.
use std::process::ExitCode;

mod app;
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
                println!("senqua — anonymous YouTube Music player");
                println!();
                println!("usage: senqua [search terms]");
                println!();
                println!("keys: q quit · space pause · n next · b prev · j/k select · enter play · h/l seek ±10s · +/- volume · r repeat · s shuffle");
                return ExitCode::SUCCESS;
            }
            other => query = other.to_string(),
        }
    }
    match app::run(&query) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("senqua: {e}");
            ExitCode::FAILURE
        }
    }
}
