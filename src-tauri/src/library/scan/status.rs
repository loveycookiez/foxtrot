//! CONTRACT (orchestrator): the shared scan/match progress, emitted as `library:scan`.
//! Both the scanner and the online matcher update it through [`update`].
use std::sync::LazyLock;
use std::time::{Duration, Instant};

use parking_lot::Mutex;
use tauri::{AppHandle, Emitter};

use crate::models::ScanStatus;

struct Inner {
    status: ScanStatus,
    last_emit: Option<Instant>,
}

static STATUS: LazyLock<Mutex<Inner>> = LazyLock::new(|| {
    Mutex::new(Inner { status: ScanStatus { phase: "idle".into(), ..Default::default() }, last_emit: None })
});

/// Current status snapshot.
pub fn get() -> ScanStatus {
    STATUS.lock().status.clone()
}

/// Mutate the status and emit `library:scan`. Emits are throttled to ~8/s, except when the
/// phase changes or `force` is set (use it for the final update of a phase).
pub fn update(app: &AppHandle, force: bool, f: impl FnOnce(&mut ScanStatus)) {
    let snapshot = {
        let mut g = STATUS.lock();
        let before = g.status.phase.clone();
        f(&mut g.status);
        let due = g.last_emit.is_none_or(|t| t.elapsed() >= Duration::from_millis(125));
        if !(force || due || before != g.status.phase) {
            return;
        }
        g.last_emit = Some(Instant::now());
        g.status.clone()
    };
    let _ = app.emit("library:scan", &snapshot);
}
