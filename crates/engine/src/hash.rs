//! A fast hash for the engine's own maps (rustc's Fx hash): its keys are small whole numbers and paths, never a
//! stranger's, so the standard library's SipHash, made to stand up to keys picked to collide, isn't needed, and it
//! was an eighth of a smooth map's corner finding.

use std::collections::{HashMap, HashSet};
use std::hash::{BuildHasherDefault, Hash, Hasher};

const SEED: u64 = 0x51_7c_c1_b7_27_22_0a_95;

/// The Fx hash: each word rotated into the last, times a constant.
#[derive(Default, Clone, Copy)]
pub struct Fx {
    hash: u64,
}

impl Fx {
    #[inline]
    fn add(&mut self, word: u64) {
        self.hash = (self.hash.rotate_left(5) ^ word).wrapping_mul(SEED);
    }
}

impl Hasher for Fx {
    #[inline]
    fn write(&mut self, bytes: &[u8]) {
        let mut chunks = bytes.chunks_exact(8);
        for chunk in &mut chunks {
            self.add(u64::from_le_bytes(chunk.try_into().unwrap()));
        }
        let rest = chunks.remainder();
        if !rest.is_empty() {
            let mut last = [0u8; 8];
            last[..rest.len()].copy_from_slice(rest);
            self.add(u64::from_le_bytes(last));
        }
    }

    #[inline]
    fn write_u8(&mut self, i: u8) {
        self.add(i as u64);
    }

    #[inline]
    fn write_u32(&mut self, i: u32) {
        self.add(i as u64);
    }

    #[inline]
    fn write_u64(&mut self, i: u64) {
        self.add(i);
    }

    #[inline]
    fn write_i64(&mut self, i: i64) {
        self.add(i as u64);
    }

    #[inline]
    fn write_usize(&mut self, i: usize) {
        self.add(i as u64);
    }

    #[inline]
    fn finish(&self) -> u64 {
        self.hash
    }
}

pub type Map<K, V> = HashMap<K, V, BuildHasherDefault<Fx>>;
pub type Set<K> = HashSet<K, BuildHasherDefault<Fx>>;

/// An empty map with room for `capacity`.
pub fn map_with<K, V>(capacity: usize) -> Map<K, V> {
    Map::with_capacity_and_hasher(capacity, BuildHasherDefault::default())
}

/// Answers kept up to a number, for a store many threads share under one lock: when there are that many, all are
/// forgotten, but let go two at each answer kept after that, not at once, so that none of those who wait for the lock
/// waits for thousands to be let go. (There are never more than that many held: two go for each that comes.)
#[derive(Debug)]
pub struct Kept<K, V> {
    most: usize,
    now: Map<K, V>,
    /// Those forgotten and not let go yet
    going: Option<std::collections::hash_map::IntoIter<K, V>>,
}

impl<K: Eq + Hash, V> Kept<K, V> {
    /// An empty store of at most `most` answers.
    pub fn new(most: usize) -> Kept<K, V> {
        Kept { most, now: Map::default(), going: None }
    }

    pub fn get(&self, key: &K) -> Option<&V> {
        self.now.get(key)
    }

    /// An answer kept. What it gives back is let go: do that once the lock is.
    #[must_use = "let go of it after the lock"]
    pub fn insert(&mut self, key: K, value: V) -> [Option<(K, V)>; 2] {
        if self.now.len() >= self.most {
            self.going = Some(std::mem::take(&mut self.now).into_iter());
        }
        let gone = match self.going.as_mut() {
            Some(going) => [going.next(), going.next()],
            None => [None, None],
        };
        if gone[1].is_none() {
            self.going = None;
        }
        self.now.insert(key, value);
        gone
    }

    /// How many are held, those not let go yet counted.
    pub fn held(&self) -> usize {
        self.now.len() + self.going.as_ref().map_or(0, |going| going.len())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;

    /// A full store forgets all it has, lets go no more than two at a time, never holds more than its most, and has
    /// let all of the old ones go by the time it's full again
    #[test]
    fn kept_lets_go_two_at_a_time() {
        let most = 100;
        let mut kept = Kept::new(most);
        let one = Arc::new(());
        let mut before = 0;
        for i in 0..10 * most {
            drop(kept.insert(i, one.clone()));
            let held = Arc::strong_count(&one) - 1;
            assert_eq!(held, kept.held(), "at {i}");
            assert!(held <= most && held + 1 >= before, "{before} held, then {held}, at {i}");
            before = held;
            assert!(kept.get(&i).is_some());
            // (those since the last time it was full, and no others)
            let first = i / most * most;
            assert!(kept.get(&first).is_some());
            assert!(first == 0 || kept.get(&(first - 1)).is_none());
        }
    }
}
