//! The threads this crate starts and doesn't wait for: a loader's as it's let go, each maybe in the middle of a request,
//! and the one that looks for a shape's balls. Kept here for a host whose code is taken out of memory as it closes
//! (Godot's: its crate's threads.rs), which must see them end first.

use std::sync::{Mutex, MutexGuard};
use std::thread::JoinHandle;

static LEFT: Mutex<Vec<JoinHandle<()>>> = Mutex::new(Vec::new());

fn left() -> MutexGuard<'static, Vec<JoinHandle<()>>> {
    LEFT.lock().unwrap_or_else(|e| e.into_inner())
}

/// Threads nobody here waits for any more, each on its way to its end
pub(crate) fn let_go(threads: impl IntoIterator<Item = JoinHandle<()>>) {
    let mut left = left();
    // (the ones over since the last: joined, as one that has finished may still be on its way out)
    let (over, on): (Vec<_>, Vec<_>) = std::mem::take(&mut *left).into_iter().partition(JoinHandle::is_finished);
    left.extend(on.into_iter().chain(threads));
    for thread in over {
        let _ = thread.join();
    }
}

/// The threads let go since the last asking
pub fn take_left() -> Vec<JoinHandle<()>> {
    std::mem::take(&mut left())
}
