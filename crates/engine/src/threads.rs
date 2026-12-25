//! The threads this crate starts and doesn't wait for: a smooth chart's old pieces freed off its lock (smooth.rs), its
//! supplier's old nodes off that one's (supply.rs), what a frame's thread has worked out ahead of when it's needed
//! ([`Ahead`]). Kept here for a host whose code is taken out of memory as it closes (Godot's: its crate's threads.rs),
//! which must see them end first.

use std::sync::mpsc::{Receiver, TryRecvError, channel};
use std::sync::{Mutex, MutexGuard};
use std::thread::{Builder, JoinHandle};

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

/// Something worked out on a thread of its own, taken by the frame's thread once it's there. Let go before that, the
/// thread ends by itself.
pub(crate) struct Ahead<T> {
    thread: Option<JoinHandle<()>>,
    made: Receiver<T>,
}

impl<T: Send + 'static> Ahead<T> {
    /// None with no thread to be had
    pub(crate) fn begin(name: &str, work: impl FnOnce() -> T + Send + 'static) -> Option<Ahead<T>> {
        let (give, made) = channel();
        let working = move || {
            let _ = give.send(work());
        };
        let thread = Builder::new().name(name.into()).spawn(working).ok()?;
        Some(Ahead { thread: Some(thread), made })
    }

    /// What the one there came to, and None in its place; None while it's at work
    pub(crate) fn taken(there: &mut Option<Ahead<T>>) -> Option<T> {
        let made = match there.as_ref()?.made.try_recv() {
            Ok(made) => Some(made),
            Err(TryRecvError::Empty) => return None,
            // (its thread fell over: nothing's coming)
            Err(TryRecvError::Disconnected) => None,
        };
        *there = None;
        made
    }
}

impl<T> Drop for Ahead<T> {
    fn drop(&mut self) {
        let_go(self.thread.take());
    }
}
