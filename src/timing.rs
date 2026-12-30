#![cfg(debug_assertions)]
#![allow(clippy::print_stdout, reason = "the console is this module's output")]

use std::sync::Mutex;
use std::time::Instant;

pub(crate) fn start() -> Instant {
    Instant::now()
}

pub(crate) fn done(label: &str, t: Instant) {
    report(label, t, Instant::now());
}

fn report(label: &str, start: Instant, end: Instant) {
    let ms = end.duration_since(start).as_secs_f64() * 1000.0;
    println!("@@TIME@@{label}@@{ms:.3}");
}

pub(crate) fn replay_resolved(prefix: &str, start: Instant, returned: Instant) {
    let drained = Instant::now();
    report(&format!("{prefix}.rpc-return"), start, returned);
    report(&format!("{prefix}.resolve"), start, drained);
}

struct Replay {
    session_id: String,
    label: &'static str,
    at: Instant,
}

static REPLAY: Mutex<Option<Replay>> = Mutex::new(None);

pub(crate) fn watch_replay(label: &'static str, session_id: &str, at: Instant) {
    if let Ok(mut slot) = REPLAY.lock() {
        *slot = Some(Replay {
            session_id: session_id.to_string(),
            label,
            at,
        });
    }
}

pub(crate) fn replay_frame(session_id: &str) -> Option<impl FnOnce()> {
    let hit = REPLAY.lock().ok().and_then(|mut slot| {
        if slot.as_ref().is_some_and(|r| r.session_id == session_id) {
            slot.take()
        } else {
            None
        }
    });
    hit.map(|r| {
        let entered = Instant::now();
        move || {
            let folded = Instant::now();
            report(&format!("{}.first-frame", r.label), r.at, entered);
            report(&format!("{}.first-fold", r.label), r.at, folded);
        }
    })
}
