//! App wiring: one watcher thread owns every pipeline (resolve + ffmpeg | aplay),
//! the foreground thread owns the terminal. The two talk over channels only.
use std::sync::mpsc::{self, Receiver, Sender};
use std::time::Duration;

use ratatui::crossterm::event::{self, Event, KeyEventKind};
use ratatui::DefaultTerminal;

use crate::{search, state, ui, watcher};

/// Progress redraws happen on every poll timeout, like ratatui's tick pattern.
const TICK: Duration = Duration::from_millis(200);
const SEARCH_COUNT: u64 = 6;

pub fn run(query: &str) -> std::io::Result<()> {
    let agent = ureq::AgentBuilder::new()
        .timeout_read(Duration::from_secs(15))
        .timeout_write(Duration::from_secs(15))
        .build();

    let mut p = state::Player::new();
    load_queue(&mut p, query);

    let (tx_msg, rx_msg) = mpsc::channel::<watcher::Msg>();
    let (tx_cmd, rx_cmd) = mpsc::channel::<watcher::Cmd>();
    let handle = watcher::spawn(rx_cmd, tx_msg, agent);

    let mut terminal = ratatui::init();
    let result = run_loop(&mut terminal, &mut p, &rx_msg, &tx_cmd);
    ratatui::restore();

    let _ = tx_cmd.send(watcher::Cmd::Stop);
    drop(tx_cmd);
    let _ = handle.join();
    result
}

fn run_loop(
    terminal: &mut DefaultTerminal,
    p: &mut state::Player,
    rx: &Receiver<watcher::Msg>,
    tx_cmd: &Sender<watcher::Cmd>,
) -> std::io::Result<()> {
    loop {
        while let Ok(m) = rx.try_recv() {
            state::on_msg(p, m, tx_cmd);
        }
        if event::poll(TICK)? {
            if let Event::Key(key) = event::read()? {
                if key.kind == KeyEventKind::Press && ui::on_key(p, &key, tx_cmd) {
                    return Ok(());
                }
            }
        }
        terminal.draw(|f| ui::draw(f, p))?;
    }
}

fn load_queue(p: &mut state::Player, query: &str) {
    let q = query.trim();
    if q.is_empty() {
        p.status = "no search — run: senqua <search terms>".to_string();
        return;
    }
    p.status = "searching".to_string();
    match search::find(q, SEARCH_COUNT) {
        Ok(ts) if !ts.is_empty() => {
            p.queue = ts;
            p.status = format!("loaded {} tracks — enter plays", p.queue.len());
        }
        Ok(_) => {
            p.status = "no results".to_string();
        }
        Err(e) => {
            p.status = format!("search failed: {e}");
        }
    }
}
