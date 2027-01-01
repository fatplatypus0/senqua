//! Cell rendering and key handling. Keys mutate the player directly or hand a
//! `Cmd` request to the watcher; nothing here blocks on network or processes.
use std::sync::mpsc::Sender;
use std::time::Instant;

use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::Paragraph;
use ratatui::Frame;

use crate::state::{self, Player};
use crate::watcher::Cmd;

pub fn draw(f: &mut Frame, p: &Player) {
    let dim = Style::new().add_modifier(Modifier::DIM);
    let bold = Style::new().add_modifier(Modifier::BOLD);
    let mut lines: Vec<Line> = Vec::new();
    lines.push(Line::from(Span::styled(
        "senqua — anonymous YouTube Music player",
        bold,
    )));
    lines.push(Line::from(Span::styled(status_line(p), dim)));
    if p.queue.is_empty() {
        lines.push(Line::from(Span::styled(
            "queue is empty — run: senqua <search terms>",
            dim,
        )));
    } else if p.cur < p.queue.len() {
        let t = &p.queue[p.cur];
        lines.push(Line::from(Span::styled(format!("▶ {}", t.title), bold)));
        let pos = state::elapsed_s(p, Instant::now());
        let frac = if t.seconds > 0 {
            pos as f64 / t.seconds as f64
        } else {
            0.0
        };
        lines.push(Line::from(Span::styled(
            format!(
                "[{}] {} / {}",
                state::bar(frac, 30),
                state::fmt_time(pos),
                state::fmt_time(t.seconds)
            ),
            dim,
        )));
        lines.push(Line::from(Span::styled(format!("   {}", t.uploader), dim)));
        lines.push(Line::from(Span::raw(String::new())));
        for (i, tr) in p.queue.iter().enumerate() {
            let mark = if i == p.cur && p.playing {
                "▶ "
            } else if i == p.sel {
                "> "
            } else {
                "  "
            };
            let style = if i == p.sel || i == p.cur {
                Style::new()
            } else {
                dim
            };
            lines.push(Line::from(Span::styled(
                format!(
                    "{mark}{}. {} — {} ({})",
                    i + 1,
                    tr.title,
                    tr.uploader,
                    state::fmt_time(tr.seconds)
                ),
                style,
            )));
        }
        lines.push(Line::from(Span::raw(String::new())));
    }
    lines.push(Line::from(Span::styled(
        "q quit · space pause · n next · b prev · j/k select · enter play · h/l seek ±10s · +/- volume · r repeat · s shuffle",
        dim,
    )));
    f.render_widget(Paragraph::new(lines), f.area());
}

fn status_line(p: &Player) -> String {
    let mut s = if p.playing && p.paused {
        "paused".to_string()
    } else if p.playing {
        "playing".to_string()
    } else {
        "stopped".to_string()
    };
    match p.repeat {
        1 => s.push_str(" · repeat one"),
        2 => s.push_str(" · repeat all"),
        _ => {}
    }
    if p.shuffle {
        s.push_str(" · shuffle");
    }
    s.push_str(&format!(" · vol {}%", p.volume));
    if !p.status.is_empty() {
        s.push_str(&format!(" · {}", p.status));
    }
    s
}

/// Handles one key press; returns `true` when the app should quit.
pub fn on_key(p: &mut Player, key: &KeyEvent, tx: &Sender<Cmd>) -> bool {
    match key.code {
        KeyCode::Char('q') => return true,
        KeyCode::Char('c') if key.modifiers.contains(KeyModifiers::CONTROL) => return true,
        KeyCode::Char(' ') => toggle_pause(p, tx),
        KeyCode::Char('n') => next_track(p, tx),
        KeyCode::Char('b') => prev_track(p, tx),
        KeyCode::Down | KeyCode::Char('j') => select_down(p),
        KeyCode::Up | KeyCode::Char('k') => select_up(p),
        KeyCode::Enter => state::start_index(p, p.sel, tx),
        KeyCode::Left | KeyCode::Char('h') => seek(p, tx, -10),
        KeyCode::Right | KeyCode::Char('l') => seek(p, tx, 10),
        KeyCode::Char('+') | KeyCode::Char('=') => volume(p, tx, 5),
        KeyCode::Char('-') => volume(p, tx, -5),
        KeyCode::Char('r') => p.repeat = (p.repeat + 1) % 3,
        KeyCode::Char('s') => p.shuffle = !p.shuffle,
        _ => {}
    }
    false
}

fn select_down(p: &mut Player) {
    if p.sel + 1 < p.queue.len() {
        p.sel += 1;
    }
}

fn select_up(p: &mut Player) {
    if p.sel > 0 {
        p.sel -= 1;
    }
}

fn toggle_pause(p: &mut Player, tx: &Sender<Cmd>) {
    if !p.playing {
        return;
    }
    if p.paused {
        p.started = Some(Instant::now());
        p.paused = false;
        let _ = tx.send(Cmd::Resume);
    } else {
        p.pos_s = state::elapsed_s(p, Instant::now());
        p.started = None;
        p.paused = true;
        let _ = tx.send(Cmd::Pause);
    }
}

fn seek(p: &mut Player, tx: &Sender<Cmd>, delta: i64) {
    if !p.playing {
        return;
    }
    let e = state::elapsed_s(p, Instant::now()) as i64;
    let mut pos = (e + delta).max(0) as u64;
    if p.cur < p.queue.len() {
        let s = p.queue[p.cur].seconds;
        if s > 0 && pos > s {
            pos = s;
        }
    }
    state::restart_at(p, pos, tx);
}

fn volume(p: &mut Player, tx: &Sender<Cmd>, delta: i64) {
    let v = (p.volume as i64 + delta).clamp(0, 100) as u64;
    if v == p.volume {
        return;
    }
    p.volume = v;
    let pos = state::elapsed_s(p, Instant::now());
    state::restart_at(p, pos, tx);
}

fn next_track(p: &mut Player, tx: &Sender<Cmd>) {
    if p.queue.is_empty() {
        return;
    }
    state::start_index(p, state::next_index(p), tx);
}

fn prev_track(p: &mut Player, tx: &Sender<Cmd>) {
    if p.queue.is_empty() {
        return;
    }
    state::start_index(p, state::prev_index(p), tx);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::Track;
    use std::sync::mpsc;

    fn player() -> Player {
        let mut p = Player::new();
        p.status = String::new();
        p.queue = vec![Track {
            id: "a".into(),
            title: "A".into(),
            uploader: "u".into(),
            seconds: 200,
        }];
        p
    }

    #[test]
    fn status_line_pieces() {
        let p = player();
        assert_eq!(status_line(&p), "stopped · vol 80%");
        let mut p = player();
        p.playing = true;
        assert_eq!(status_line(&p), "playing · vol 80%");
        p.paused = true;
        assert_eq!(status_line(&p), "paused · vol 80%");
        p.repeat = 2;
        assert_eq!(status_line(&p), "paused · repeat all · vol 80%");
    }

    #[test]
    fn q_and_ctrl_c_quit() {
        let (tx, _rx) = mpsc::channel();
        let mut p = player();
        let q = KeyEvent::new(KeyCode::Char('q'), KeyModifiers::NONE);
        assert!(on_key(&mut p, &q, &tx));
        let c = KeyEvent::new(KeyCode::Char('c'), KeyModifiers::CONTROL);
        assert!(on_key(&mut p, &c, &tx));
    }

    #[test]
    fn volume_clamps_and_restarts_at_position() {
        let (tx, rx) = mpsc::channel();
        let mut p = player();
        p.playing = true;
        p.started = Some(Instant::now());
        assert!(on_key(&mut p, &KeyEvent::new(KeyCode::Char('-'), KeyModifiers::NONE), &tx));
        assert_eq!(p.volume, 75);
        let Cmd::Play { seek_s, volume, .. } = rx.try_recv().unwrap() else {
            panic!("expected a Play command");
        };
        assert_eq!(volume, 75);
        assert_eq!(seek_s, 0);
        for _ in 0..6 {
            let _ = on_key(&mut p, &KeyEvent::new(KeyCode::Char('-'), KeyModifiers::NONE), &tx);
        }
        while rx.try_recv().is_ok() {}
        assert_eq!(p.volume, 45);
        let mut p2 = player();
        p2.volume = 0;
        let _ = on_key(&mut p2, &KeyEvent::new(KeyCode::Char('-'), KeyModifiers::NONE), &tx);
        assert_eq!(p2.volume, 0); // clamped, no restart sent
        assert!(rx.try_recv().is_err());
    }

    #[test]
    fn seek_clamps_to_zero_and_duration() {
        let (tx, rx) = mpsc::channel();
        let mut p = player();
        p.playing = true;
        p.started = Some(Instant::now());
        let _ = on_key(&mut p, &KeyEvent::new(KeyCode::Char('h'), KeyModifiers::NONE), &tx);
        let Cmd::Play { seek_s, .. } = rx.try_recv().unwrap() else {
            panic!("expected a Play command");
        };
        assert_eq!(seek_s, 0); // elapsed 0 - 10 clamps to 0
        let mut p2 = player();
        p2.playing = true;
        p2.pos_s = 195;
        p2.started = Some(Instant::now());
        let _ = on_key(&mut p2, &KeyEvent::new(KeyCode::Char('l'), KeyModifiers::NONE), &tx);
        let Cmd::Play { seek_s, .. } = rx.try_recv().unwrap() else {
            panic!("expected a Play command");
        };
        assert_eq!(seek_s, 200); // clamped to the track duration
    }

    #[test]
    fn pause_freezes_the_clock_and_sends_pause() {
        let (tx, rx) = mpsc::channel();
        let mut p = player();
        p.playing = true;
        p.started = Some(Instant::now());
        let _ = on_key(&mut p, &KeyEvent::new(KeyCode::Char(' '), KeyModifiers::NONE), &tx);
        assert!(matches!(rx.try_recv().unwrap(), Cmd::Pause));
        assert!(p.paused);
        assert_eq!(state::elapsed_s(&p, Instant::now()), 0);
        let _ = on_key(&mut p, &KeyEvent::new(KeyCode::Char(' '), KeyModifiers::NONE), &tx);
        assert!(matches!(rx.try_recv().unwrap(), Cmd::Resume));
        assert!(!p.paused);
    }

    #[test]
    fn keys_do_not_crash_on_an_empty_queue() {
        let (tx, rx) = mpsc::channel();
        let mut p = Player::new();
        for code in [
            KeyCode::Char('n'),
            KeyCode::Char('b'),
            KeyCode::Char('j'),
            KeyCode::Char('k'),
            KeyCode::Char(' '),
            KeyCode::Enter,
            KeyCode::Char('h'),
            KeyCode::Char('l'),
        ] {
            assert!(!on_key(&mut p, &KeyEvent::new(code, KeyModifiers::NONE), &tx));
        }
        assert!(rx.try_recv().is_err());
    }
}
