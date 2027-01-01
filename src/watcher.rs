//! The watcher thread: the only place that spawns, signals and waits on
//! processes. One request runs at a time; everything else queues behind it.
use std::process::Child;
use std::sync::mpsc::{Receiver, Sender};
use std::thread::JoinHandle;

use crate::stream;

/// Control requests from the UI thread.
pub enum Cmd {
    /// Play (or restart) one track.
    Play {
        gen: u64,
        id: String,
        seek_s: u64,
        volume: u64,
    },
    Pause,
    Resume,
    Stop,
}

/// Notifications from the watcher to the UI thread.
pub enum Msg {
    /// The pipeline for `gen` is up and playing.
    Started(u64),
    /// The pipeline for `gen` finished playing naturally.
    TrackEnded(u64),
    /// Every door refused `gen`'s track.
    Failed(u64),
}

struct Pipeline {
    pids: stream::Pids,
}

/// Spawns the watcher thread; it exits (killing any running pipeline) when the
/// command channel closes.
pub fn spawn(rx: Receiver<Cmd>, tx: Sender<Msg>, agent: ureq::Agent) -> JoinHandle<()> {
    std::thread::spawn(move || watcher_loop(rx, tx, agent))
}

fn watcher_loop(rx: Receiver<Cmd>, tx: Sender<Msg>, agent: ureq::Agent) {
    let mut cur: Option<Pipeline> = None;
    while let Ok(cmd) = rx.recv() {
        match cmd {
            Cmd::Play {
                gen,
                id,
                seek_s,
                volume,
            } => {
                stop(&mut cur);
                match stream::resolve(&agent, &id) {
                    Some(url) => match stream::spawn_pipeline(&url, seek_s, volume) {
                        Ok((pids, ff, ap)) => {
                            let _ = tx.send(Msg::Started(gen));
                            spawn_monitor(gen, ff, ap, tx.clone());
                            cur = Some(Pipeline { pids });
                        }
                        Err(_) => {
                            let _ = tx.send(Msg::Failed(gen));
                        }
                    },
                    None => {
                        let _ = tx.send(Msg::Failed(gen));
                    }
                }
            }
            Cmd::Pause => {
                if let Some(p) = &cur {
                    stream::pause_pipeline(&p.pids);
                }
            }
            Cmd::Resume => {
                if let Some(p) = &cur {
                    stream::resume_pipeline(&p.pids);
                }
            }
            Cmd::Stop => stop(&mut cur),
        }
    }
    stop(&mut cur);
}

fn stop(cur: &mut Option<Pipeline>) {
    if let Some(p) = cur.take() {
        stream::stop_pids(&p.pids);
    }
}

/// Waits for the pipeline's children; on a clean ffmpeg exit the UI is told the
/// track ended. Killed children (seek/stop/quit) produce nothing — the
/// generation counter would filter it anyway.
fn spawn_monitor(gen: u64, mut ff: Child, mut ap: Child, tx: Sender<Msg>) {
    std::thread::spawn(move || {
        let ended = matches!(ff.wait(), Ok(s) if s.success());
        let _ = ap.wait();
        if ended {
            let _ = tx.send(Msg::TrackEnded(gen));
        }
    });
}
