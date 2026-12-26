//! A lock taken by threads that can wait and by one that can't, which goes next whenever it asks.

use std::ops::{Deref, DerefMut};
use std::sync::{Mutex, MutexGuard};

/// What several threads share, one at a time: the host's frame, which can't wait (first()), and its builders, which
/// can, and take it again and again for a small part of their work each time (after()). A plain lock let go and taken
/// straight back is hardly ever handed over: the thread waiting for it has yet to wake. Here a builder can't take it
/// back while the frame waits, so the frame waits for one part of a builder's work at most, and a builder with nobody
/// waiting doesn't stop.
#[derive(Debug)]
pub struct Turns<T> {
    /// Held by a builder all its turn: one builder at a time comes to the two below
    builders: Mutex<()>,
    /// Held by whoever has the next turn, till theirs begins
    next: Mutex<()>,
    shared: Mutex<T>,
}

/// A thread's turn: what's shared is its own while it has this
pub struct Turn<'a, T> {
    // (let go in this order: the next builder finds what's shared free)
    shared: MutexGuard<'a, T>,
    _builders: Option<MutexGuard<'a, ()>>,
}

/// (a thread that panicked in its turn leaves what's shared as it was: the others go on with it)
fn take<T>(lock: &Mutex<T>) -> MutexGuard<'_, T> {
    lock.lock().unwrap_or_else(|e| e.into_inner())
}

impl<T> Turns<T> {
    pub fn new(shared: T) -> Turns<T> {
        Turns { builders: Mutex::new(()), next: Mutex::new(()), shared: Mutex::new(shared) }
    }

    /// The turn of the thread that can't wait: the next, before any builder's
    pub fn first(&self) -> Turn<'_, T> {
        let _next = take(&self.next);
        Turn { shared: take(&self.shared), _builders: None }
    }

    /// A builder's turn, after that of the thread that can't wait
    pub fn after(&self) -> Turn<'_, T> {
        let builders = take(&self.builders);
        let _next = take(&self.next);
        Turn { shared: take(&self.shared), _builders: Some(builders) }
    }
}

impl<T> Deref for Turn<'_, T> {
    type Target = T;

    fn deref(&self) -> &T {
        &self.shared
    }
}

impl<T> DerefMut for Turn<'_, T> {
    fn deref_mut(&mut self) -> &mut T {
        &mut self.shared
    }
}

#[cfg(test)]
mod tests {
    use super::Turns;
    use std::sync::TryLockError;

    /// A builder that lets go and takes the lock straight back, with the frame waiting: the frame's turn comes first,
    /// each of 50 times, and with another builder waiting too
    #[test]
    fn a_thread_that_cant_wait_goes_before_a_builder_that_takes_the_lock_straight_back() {
        for round in 0..50 {
            let turns = Turns::new(Vec::new());
            std::thread::scope(|s| {
                let mut turn = turns.after();
                turn.push("a builder");
                s.spawn(|| turns.after().push("another builder"));
                s.spawn(|| turns.first().push("the frame"));
                // (until the frame has the next turn: nobody else can come to it while this builder's lasts)
                while !matches!(turns.next.try_lock(), Err(TryLockError::WouldBlock)) {
                    std::thread::yield_now();
                }
                // (and asleep, waiting for this turn to end: awake it would find the lock free in time by itself)
                std::thread::sleep(std::time::Duration::from_millis(1));
                drop(turn);
                turns.after().push("a builder again");
            });
            let order = turns.first().clone();
            assert_eq!(order[..2], ["a builder", "the frame"], "round {round}: {order:?}");
            assert_eq!(order.len(), 4, "round {round}: everyone's turn came");
        }
    }
}
