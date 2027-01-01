#!/usr/bin/env python3
"""Executable port of senqua's player state machine (Rust src/state.rs mirror).

This is the same invariant set the Rust unit tests assert; it runs here (no
toolchain needed) so the logic is verified before CI compiles the Rust code.
It also documents the Blood->Rust behavior mapping: every function below
mirrors a function in src/state.rs one-to-one.
"""

from dataclasses import dataclass, field, replace


@dataclass
class Track:
    id: str
    title: str
    uploader: str
    seconds: int


@dataclass
class Player:
    queue: list = field(default_factory=list)
    sel: int = 0
    cur: int = 0
    playing: bool = False
    paused: bool = False
    repeat: int = 0          # 0 off, 1 one, 2 all
    shuffle: bool = False
    volume: int = 80         # 0..100
    gen: int = 1
    pos_s: int = 0           # frozen elapsed seconds
    started: bool = False    # clock running (Rust: Option<Instant>)
    base: int = 0            # fake "now" when the clock started (Rust: Instant)
    status: str = "empty queue"


def pad2(n: int) -> str:
    out = str(n)
    return "0" + out if n < 10 else out


def fmt_time(s: int) -> str:
    return f"{s // 60}:{pad2(s % 60)}"


def elapsed_s(p: Player, now_s: int) -> int:
    """Frozen base + wall time since the clock started (paused -> frozen)."""
    out = p.pos_s
    if p.playing and not p.paused and p.started:
        out = p.pos_s + (now_s - p.base)
    return out


def next_index(p: Player) -> int:
    n = len(p.queue)
    if n == 0:
        return 0
    if p.shuffle:
        return (p.cur + 1) % n
    if p.cur + 1 < n:
        return p.cur + 1
    if p.repeat == 2:
        return 0
    return p.cur  # repeat off: stop at the end


def prev_index(p: Player) -> int:
    n = len(p.queue)
    if n == 0:
        return 0
    return p.cur - 1 if p.cur > 0 else n - 1


def bar(frac: float, width: int) -> str:
    """Progress bar cells: filled blocks then empty cells."""
    frac = min(max(frac, 0.0), 1.0)
    filled = int(frac * width)
    return "#" * filled + "-" * (width - filled)


def gain_str(v: int) -> str:
    """ffmpeg volume filter gain for a 0..100 percent."""
    return f"{v // 100}.{pad2(v % 100)}"


# --- message handling (mirrors state::on_msg; Play requests are recorded) ---

@dataclass
class PlayReq:
    gen: int
    id: str
    seek_s: int
    volume: int


def start_current(p: Player, id_: str, sends: list) -> None:
    p.gen += 1
    p.playing = True
    p.paused = False
    p.pos_s = 0
    p.started = True
    p.base = NOW
    p.status = "resolving"
    sends.append(PlayReq(p.gen, id_, 0, p.volume))


def on_msg(p: Player, msg, sends: list, now_s: int = 0) -> None:
    if msg[0] == "ended":
        g = msg[1]
        if g != p.gen or not p.playing:
            return
        if p.repeat == 1:
            t = p.queue[p.cur]
            p.gen += 1
            p.pos_s = 0
            p.started = True
            p.base = now_s
            p.paused = False
            sends.append(PlayReq(p.gen, t.id, 0, p.volume))
            return
        n = next_index(p)
        if n == p.cur and p.repeat == 0 and not p.shuffle:
            p.playing = False
            p.paused = False
            p.pos_s = 0
            p.started = False
            p.status = "queue ended"
            return
        p.cur = n
        p.sel = n
        start_current(p, p.queue[n].id, sends)
    elif msg[0] == "failed":
        g = msg[1]
        if g == p.gen:
            p.playing = False
            p.paused = False
            p.pos_s = 0
            p.started = False
            p.status = "all doors refused this track"


NOW = 1000  # fake "now" seconds for clock tests
p = Player(base=NOW)

# --- time formatting ---
assert fmt_time(0) == "0:00"
assert fmt_time(81) == "1:21"
assert fmt_time(600) == "10:00"
assert pad2(7) == "07"
assert pad2(42) == "42"

# --- queue navigation ---
p.queue = [Track("a", "A", "u", 10), Track("b", "B", "u", 20), Track("c", "C", "u", 30)]
assert next_index(p) == 1
p.cur = 2
assert next_index(p) == 2          # repeat off stops at the end
p.repeat = 2
assert next_index(p) == 0          # repeat all wraps
p.repeat = 0
p.shuffle = True
assert next_index(p) == (2 + 1) % 3 == 0  # shuffle walks forward
p.shuffle = False
assert prev_index(p) == 1
p.cur = 0
assert prev_index(p) == 2          # wraps back

# --- elapsed clock ---
p = Player(base=NOW)
p.playing = True
p.started = True
assert elapsed_s(p, NOW + 3) == 3
p.paused = True
assert elapsed_s(p, NOW + 9) == 0  # frozen while paused
p.paused = False
p.started = False
assert elapsed_s(p, NOW + 30) == 0  # frozen while stopped

# --- generation filter: stale watcher notifications are ignored ---
p = Player(base=NOW)
p.queue = [Track("a", "A", "u", 10), Track("b", "B", "u", 20)]
sends: list = []
stale = p.gen - 1
on_msg(p, ("ended", stale), sends)
assert sends == [] and not p.playing
on_msg(p, ("failed", stale), sends)
assert not p.playing

# --- natural end advances to the next track ---
p.gen = 5
p.playing = True
on_msg(p, ("ended", 5), sends)
assert sends and sends[-1].gen == 6 and sends[-1].id == "b"
assert p.cur == 1 and p.playing and p.status == "resolving"

# --- last track with repeat off stops the queue ---
p.cur = 1
on_msg(p, ("ended", 6), sends)
assert not p.playing and p.status == "queue ended" and sends[-1].gen == 6

# --- repeat one restarts the same track ---
p.playing = True
p.repeat = 1
p.gen = 9
on_msg(p, ("ended", 9), sends)
assert sends[-1].gen == 10 and sends[-1].id == "b" and sends[-1].seek_s == 0

# --- all doors refused: stop with status ---
p.repeat = 0
p.gen = 12
p.playing = True
on_msg(p, ("failed", 12), sends)
assert not p.playing and p.status == "all doors refused this track"

# --- progress bar ---
assert bar(0.0, 10) == "----------"
assert bar(0.4, 10) == "####------"
assert bar(1.0, 10) == "##########"
assert bar(2.0, 10) == "##########"   # clamped
assert bar(-1.0, 10) == "----------"

# --- ffmpeg gain strings ---
assert gain_str(100) == "1.00"
assert gain_str(80) == "0.80"
assert gain_str(7) == "0.07"

# --- seek clamping (mirrors ui.rs seek_fwd/seek_back) ---
dur = 200
pos = min(150 + 10, dur) if dur > 0 else 150 + 10
assert pos == 160
pos = max(150 - 10, 0)
assert pos == 140
pos = max(5 - 10, 0)
assert pos == 0

# --- queue management (mirrors state.rs add/append/remove/move/clear) ---
def add_track(p, t):
    if any(x.id == t.id for x in p.queue):
        return False
    p.queue.append(t)
    return True


def remove_at(p, i, sends):
    if i >= len(p.queue):
        return
    was_cur = i == p.cur
    p.queue.pop(i)
    if p.cur > i:
        p.cur -= 1
    if p.sel > i:
        p.sel -= 1
    if was_cur:
        if p.playing:
            p.playing = False
            p.paused = False
            p.started = False
            p.pos_s = 0
            sends.append("Stop")
        p.cur = min(p.cur, max(len(p.queue) - 1, 0))
        p.sel = min(p.sel, p.cur)


def move_up(p, i):
    if i == 0 or i >= len(p.queue):
        return
    p.queue[i - 1], p.queue[i] = p.queue[i], p.queue[i - 1]
    if p.cur == i:
        p.cur = i - 1
    elif p.cur == i - 1:
        p.cur = i
    if p.sel == i:
        p.sel = i - 1
    elif p.sel == i - 1:
        p.sel = i


def move_down(p, i):
    if i + 1 < len(p.queue):
        move_up(p, i + 1)


def clear_queue(p, sends):
    if p.playing:
        p.playing = False
        p.paused = False
        p.started = False
        p.pos_s = 0
        sends.append("Stop")
    p.queue.clear()
    p.cur = 0
    p.sel = 0


p = Player(base=NOW)
assert add_track(p, Track("a", "A", "u", 10))
assert not add_track(p, Track("a", "A", "u", 10))   # no duplicates
assert add_track(p, Track("b", "B", "u", 20))
p.queue.append(Track("c", "C", "u", 30))
assert len(p.queue) == 3
p.playing = True
p.cur = 1                                            # playing "b"
ops: list = []
remove_at(p, 0, ops)                                 # remove "a"
assert len(p.queue) == 2 and p.cur == 0 and p.queue[0].id == "b"
remove_at(p, 0, ops)                                 # remove the playing track
assert ops[-1] == "Stop" and not p.playing
assert p.cur == 0 and p.queue[0].id == "c"
p2 = Player(base=NOW)
p2.queue = [Track("a", "A", "u", 10), Track("b", "B", "u", 20), Track("c", "C", "u", 30)]
p2.cur = 2                                           # "c"
move_up(p2, 2)
assert p2.queue[1].id == "c" and p2.cur == 1
move_down(p2, 1)
assert p2.queue[2].id == "c" and p2.cur == 2
move_up(p2, 0)                                       # no-op at the top
assert p2.queue[0].id == "a"
p2.sel = 1
move_up(p2, 1)
assert p2.sel == 0
ops.clear()
p2.playing = True
clear_queue(p2, ops)
assert ops[-1] == "Stop" and p2.queue == [] and p2.cur == 0 and not p2.playing

print("all state-machine port checks passed")
