//! Track / Player types and the pure state machine: queue navigation, elapsed
//! time, generation filtering. No services here — this module is fully
//! unit-testable (mirrored by `port/state_sim.py`).
use std::sync::mpsc::Sender;
use std::time::Instant;

use crate::watcher::{self, Cmd};

/// One playable item: a flat search entry, resolved to a stream only when played.
#[derive(Debug, Clone)]
pub struct Track {
    pub id: String,
    pub title: String,
    pub uploader: String,
    pub seconds: u64,
}

/// Everything the UI draws and every key acts on. Owned by the UI thread;
/// the watcher talks back only through `Msg` values.
#[derive(Debug)]
pub struct Player {
    pub queue: Vec<Track>,
    pub sel: usize,
    pub cur: usize,
    pub playing: bool,
    pub paused: bool,
    /// 0 off, 1 repeat one, 2 repeat all.
    pub repeat: u8,
    pub shuffle: bool,
    pub volume: u64,
    /// Bumped on every intentional transport change; stale watcher
    /// notifications carry an older generation and are ignored.
    pub gen: u64,
    /// Elapsed seconds frozen at the last pause/restart.
    pub pos_s: u64,
    /// Clock start for the current stretch; `None` while paused/stopped.
    pub started: Option<Instant>,
    pub status: String,
}

impl Player {
    pub fn new() -> Self {
        Player {
            queue: Vec::new(),
            sel: 0,
            cur: 0,
            playing: false,
            paused: false,
            repeat: 0,
            shuffle: false,
            volume: 80,
            gen: 1,
            pos_s: 0,
            started: None,
            status: "empty queue".to_string(),
        }
    }
}

impl Default for Player {
    fn default() -> Self {
        Self::new()
    }
}

/// Two-digit zero pad: `7` -> `07`.
pub fn pad2(n: u64) -> String {
    let s = n.to_string();
    if n < 10 {
        format!("0{s}")
    } else {
        s
    }
}

/// `81` -> `1:21`; minutes grow unbounded.
pub fn fmt_time(s: u64) -> String {
    format!("{}:{}", s / 60, pad2(s % 60))
}

/// Seconds heard so far: the frozen base plus wall time since the clock
/// started. Frozen while paused or stopped.
pub fn elapsed_s(p: &Player, now: Instant) -> u64 {
    let mut out = p.pos_s;
    if p.playing && !p.paused {
        if let Some(t) = p.started {
            out = p.pos_s + now.duration_since(t).as_secs();
        }
    }
    out
}

/// Text progress bar cells: filled blocks then empty cells.
pub fn bar(frac: f64, width: usize) -> String {
    let frac = frac.clamp(0.0, 1.0);
    let filled = ((frac * width as f64) as usize).min(width);
    format!("{}{}", "#".repeat(filled), "-".repeat(width - filled))
}

/// Index played after the current one ends. Shuffle walks forward (cheap and
/// deterministic); repeat all wraps; repeat off stops at the end.
pub fn next_index(p: &Player) -> usize {
    let n = p.queue.len();
    if n == 0 {
        return 0;
    }
    if p.shuffle {
        return (p.cur + 1) % n;
    }
    if p.cur + 1 < n {
        return p.cur + 1;
    }
    if p.repeat == 2 {
        return 0;
    }
    p.cur
}

/// Index reached when the user steps back; the queue wraps.
pub fn prev_index(p: &Player) -> usize {
    let n = p.queue.len();
    if n == 0 {
        return 0;
    }
    if p.cur > 0 {
        p.cur - 1
    } else {
        n - 1
    }
}

/// Starts (or restarts) track `i` from zero: new generation, fresh clock base.
pub fn start_index(p: &mut Player, i: usize, tx: &Sender<Cmd>) {
    if p.queue.is_empty() || i >= p.queue.len() {
        return;
    }
    p.gen += 1;
    p.cur = i;
    p.sel = i;
    p.playing = true;
    p.paused = false;
    p.pos_s = 0;
    p.started = Some(Instant::now());
    p.status = "resolving".to_string();
    let c = Cmd::Play {
        gen: p.gen,
        id: p.queue[i].id.clone(),
        seek_s: 0,
        volume: p.volume,
    };
    let _ = tx.send(c);
}

/// Restarts the current track at `pos_s` (seek or volume change): new
/// generation, fresh clock base.
pub fn restart_at(p: &mut Player, pos_s: u64, tx: &Sender<Cmd>) {
    if !p.playing || p.queue.is_empty() || p.cur >= p.queue.len() {
        return;
    }
    p.gen += 1;
    p.pos_s = pos_s;
    p.started = Some(Instant::now());
    p.paused = false;
    let c = Cmd::Play {
        gen: p.gen,
        id: p.queue[p.cur].id.clone(),
        seek_s: pos_s,
        volume: p.volume,
    };
    let _ = tx.send(c);
}

/// Watcher notifications: a generation-matched end advances the queue; anything
/// stale is ignored.
pub fn on_msg(p: &mut Player, m: watcher::Msg, tx: &Sender<Cmd>) {
    match m {
        watcher::Msg::Started(g) => {
            if g == p.gen && p.status == "resolving" {
                p.status = String::new();
            }
        }
        watcher::Msg::TrackEnded(g) => {
            if g != p.gen || !p.playing {
                return;
            }
            if p.repeat == 1 {
                start_index(p, p.cur, tx);
                return;
            }
            let n = next_index(p);
            let stop = n == p.cur && p.repeat == 0 && !p.shuffle;
            if stop {
                p.playing = false;
                p.paused = false;
                p.pos_s = 0;
                p.started = None;
                p.status = "queue ended".to_string();
            } else {
                start_index(p, n, tx);
            }
        }
        watcher::Msg::Failed(g) => {
            if g == p.gen {
                p.playing = false;
                p.paused = false;
                p.pos_s = 0;
                p.started = None;
                p.status = "all doors refused this track".to_string();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::watcher::Cmd;
    use std::sync::mpsc;

    fn tr(id: &str, secs: u64) -> Track {
        Track {
            id: id.to_string(),
            title: format!("t{id}"),
            uploader: "u".to_string(),
            seconds: secs,
        }
    }

    fn expect_play(got: Cmd) -> (u64, String, u64, u64) {
        let Cmd::Play { gen, id, seek_s, volume } = got else {
            panic!("expected a Play command");
        };
        (gen, id, seek_s, volume)
    }

    #[test]
    fn time_formats() {
        assert_eq!(fmt_time(0), "0:00");
        assert_eq!(fmt_time(81), "1:21");
        assert_eq!(fmt_time(600), "10:00");
        assert_eq!(pad2(7), "07");
        assert_eq!(pad2(42), "42");
    }

    #[test]
    fn progress_bar_cells() {
        assert_eq!(bar(0.0, 10), "----------");
        assert_eq!(bar(0.4, 10), "####------");
        assert_eq!(bar(1.0, 10), "##########");
        assert_eq!(bar(2.0, 10), "##########");
        assert_eq!(bar(-1.0, 10), "----------");
    }

    #[test]
    fn queue_navigation() {
        let mut p = Player::new();
        p.queue = vec![tr("a", 10), tr("b", 20), tr("c", 30)];
        assert_eq!(next_index(&p), 1);
        p.cur = 2;
        assert_eq!(next_index(&p), 2); // repeat off stops at the end
        p.repeat = 2;
        assert_eq!(next_index(&p), 0); // repeat all wraps
        p.repeat = 0;
        p.shuffle = true;
        assert_eq!(next_index(&p), 0); // shuffle walks forward
        p.shuffle = false;
        assert_eq!(prev_index(&p), 1);
        p.cur = 0;
        assert_eq!(prev_index(&p), 2); // wraps back
    }

    #[test]
    fn elapsed_clock() {
        let base = Instant::now();
        let mut p = Player::new();
        p.playing = true;
        p.started = Some(base);
        let later = base + std::time::Duration::from_secs(3);
        assert_eq!(elapsed_s(&p, later), 3);
        p.paused = true;
        assert_eq!(elapsed_s(&p, later), 0); // frozen while paused
        p.paused = false;
        p.started = None;
        assert_eq!(elapsed_s(&p, later), 0); // frozen while stopped
    }

    #[test]
    fn stale_notifications_are_ignored() {
        let (tx, rx) = mpsc::channel();
        let mut p = Player::new();
        let stale = p.gen - 1;
        on_msg(&mut p, watcher::Msg::TrackEnded(stale), &tx);
        on_msg(&mut p, watcher::Msg::Failed(stale), &tx);
        assert!(rx.try_recv().is_err());
        assert!(!p.playing);
    }

    #[test]
    fn track_end_advances_and_last_track_stops() {
        let (tx, rx) = mpsc::channel();
        let mut p = Player::new();
        p.queue = vec![tr("a", 10), tr("b", 20)];
        p.playing = true;
        let g = p.gen;
        on_msg(&mut p, watcher::Msg::TrackEnded(g), &tx);
        let (gen, id, seek, vol) = expect_play(rx.try_recv().unwrap());
        assert_eq!(gen, 2);
        assert_eq!(id, "b");
        assert_eq!(seek, 0);
        assert_eq!(vol, 80);
        assert_eq!(p.cur, 1);
        // Last track, repeat off: the queue ends.
        let g = p.gen;
        on_msg(&mut p, watcher::Msg::TrackEnded(g), &tx);
        assert!(rx.try_recv().is_err());
        assert!(!p.playing);
        assert_eq!(p.status, "queue ended");
    }

    #[test]
    fn repeat_one_restarts_the_same_track() {
        let (tx, rx) = mpsc::channel();
        let mut p = Player::new();
        p.queue = vec![tr("a", 10)];
        p.playing = true;
        p.repeat = 1;
        let g = p.gen;
        on_msg(&mut p, watcher::Msg::TrackEnded(g), &tx);
        let (gen, id, seek, _) = expect_play(rx.try_recv().unwrap());
        assert_eq!(gen, 2);
        assert_eq!(id, "a");
        assert_eq!(seek, 0);
        assert!(p.playing);
    }

    #[test]
    fn refusal_stops_with_status() {
        let (tx, rx) = mpsc::channel();
        let mut p = Player::new();
        p.queue = vec![tr("a", 10)];
        p.playing = true;
        let g = p.gen;
        on_msg(&mut p, watcher::Msg::Failed(g), &tx);
        assert!(rx.try_recv().is_err());
        assert!(!p.playing);
        assert_eq!(p.status, "all doors refused this track");
    }

    #[test]
    fn restart_at_carries_position_and_volume() {
        let (tx, rx) = mpsc::channel();
        let mut p = Player::new();
        p.queue = vec![tr("a", 100)];
        p.playing = true;
        p.volume = 55;
        restart_at(&mut p, 37, &tx);
        let (gen, id, seek, vol) = expect_play(rx.try_recv().unwrap());
        assert_eq!(gen, 2);
        assert_eq!(id, "a");
        assert_eq!(seek, 37);
        assert_eq!(vol, 55);
    }
}
