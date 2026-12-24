//! Meshes made once each and kept, by key: asked of the build workers, uploaded a surface a tick once they're back,
//! and drawn from then on. Until one is there its asker draws a stand-in of its choice among those made (a mesh
//! nearly the same); with none, it's made at once on the frame's thread.
//!
//! (Each made on the frame's thread in the tick it was first wanted, as they were till 18 December 2026, held that
//! tick: a cells floor's patch 33 to 69 ms in the headset, four times in the first 30 s of the user's Inferno torus
//! flight; a supertile's 35 and 53 ms on their Darb torus.)
//!
//! Kept up to HELD bytes: past that the ones longest unused are let go (and made again if wanted again). Kept for
//! good, as they were, a flight's meshes only grew, 99 of them some 100 MB 16 s into that Inferno torus flight, and
//! the renderer's memory for buffers grew with them a block at a time, each new block a wait: 17 ms in the headset
//! at the third (Vulkan's allocator, its blocks 32, 64, 128 and then 256 MB).

use crate::mesh_data::{MeshData, Upload};
use crate::workers::Lane;
use godot::classes::ArrayMesh;
use godot::prelude::*;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::Instant;

/// The frame's thread's time for uploads a tick (s): a surface at least, more while they're quick
const UPLOAD_BUDGET: f64 = 0.001;
/// The meshes' bytes kept, and the ticks one unused is kept whatever they come to (a second: one drawn is never
/// let go)
const HELD: usize = 32 << 20;
const KEPT_TICKS: u64 = 72;

/// A mesh made: its triangles, its bytes and the tick it was last asked for
struct Made {
    mesh: Gd<ArrayMesh>,
    triangles: usize,
    bytes: usize,
    used: u64,
}

pub struct Meshes<K> {
    made: BTreeMap<K, Made>,
    /// The bytes of those made, and the ticks so far
    held: usize,
    ticks: u64,
    asked: BTreeSet<K>,
    uploads: Vec<(K, Upload)>,
    back: (Sender<(K, MeshData)>, Receiver<(K, MeshData)>),
    /// The frame's thread's time on them this tick (s): those made at once, and the uploads
    pub spent: f64,
    /// Those made at once this tick
    pub at_once: usize,
}

impl<K> Default for Meshes<K> {
    fn default() -> Self {
        Meshes {
            made: BTreeMap::new(),
            held: 0,
            ticks: 0,
            asked: BTreeSet::new(),
            uploads: Vec::new(),
            back: channel(),
            spent: 0.0,
            at_once: 0,
        }
    }
}

impl<K: Ord + Copy + Send + 'static> Meshes<K> {
    /// A tick's: the time counted anew, the meshes back from the workers uploaded on (those all there, made), and
    /// the ones longest unused let go while they're over HELD bytes
    pub fn tick(&mut self) {
        (self.spent, self.at_once) = (0.0, 0);
        self.ticks += 1;
        while self.held > HELD {
            let Some((&key, _)) = self
                .made
                .iter()
                .filter(|(_, made)| made.used + KEPT_TICKS < self.ticks)
                .min_by_key(|(_, made)| made.used)
            else {
                break;
            };
            self.held -= self.made.remove(&key).map_or(0, |made| made.bytes);
        }
        self.uploads.extend(self.back.1.try_iter().map(|(key, data)| (key, Upload::new(data))));
        let began = Instant::now();
        while let Some((key, upload)) = self.uploads.first_mut() {
            if let Some(mesh) = upload.finished() {
                let made = Made {
                    mesh: mesh.unwrap_or_else(ArrayMesh::new_gd),
                    triangles: upload.triangles(),
                    bytes: upload.bytes(),
                    used: self.ticks,
                };
                self.held += made.bytes;
                self.made.insert(*key, made);
                self.asked.remove(key);
                self.uploads.remove(0);
                continue;
            }
            // (no corners: the frame's uploads are all the renderer takes, mesh_data::STAGING)
            if upload.step().0 == 0 || began.elapsed().as_secs_f64() > UPLOAD_BUDGET {
                break;
            }
        }
        self.spent += began.elapsed().as_secs_f64();
    }

    /// The mesh of this key (and its triangles), if it's made: used this tick
    pub fn get(&mut self, key: &K) -> Option<(Gd<ArrayMesh>, usize)> {
        let made = self.made.get_mut(key)?;
        made.used = self.ticks;
        Some((made.mesh.clone(), made.triangles))
    }

    /// The keys of those made: a stand-in is chosen among them
    pub fn keys(&self) -> impl Iterator<Item = &K> {
        self.made.keys()
    }

    /// Asked of the workers, unless it's asked already: `make` runs there. False with no workers to ask.
    pub fn ask(&mut self, lane: Option<&Lane>, key: K, make: impl FnOnce() -> MeshData + Send + 'static) -> bool {
        let Some(lane) = lane else { return false };
        if self.asked.insert(key) {
            let back = self.back.0.clone();
            lane.run(Box::new(move || {
                // (its asker gone, a map let go: nobody to take it)
                let _ = back.send((key, make()));
            }));
        }
        true
    }

    /// Whether every mesh asked is made
    pub fn settled(&self) -> bool {
        self.asked.is_empty()
    }

    /// Made now, on the frame's thread, from its bytes
    pub fn make(&mut self, key: K, data: impl FnOnce() -> MeshData) -> (Gd<ArrayMesh>, usize) {
        let began = Instant::now();
        let data = data();
        let made = Made { mesh: data.mesh(), triangles: data.triangles(), bytes: data.bytes(), used: self.ticks };
        let out = (made.mesh.clone(), made.triangles);
        self.held += made.bytes;
        self.made.insert(key, made);
        self.spent += began.elapsed().as_secs_f64();
        self.at_once += 1;
        out
    }
}
