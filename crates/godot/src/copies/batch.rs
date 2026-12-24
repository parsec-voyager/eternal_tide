//! What of a copies map is drawn, picked on a thread of its own (the engine's copies::pick()) and laid out as the
//! levels of detail's MultiMeshes take it: a solid an instance, its transform and custom data the numbers
//! copies.gdshaderinc works its corners out from. A batch is good for any eye near the one it was picked for, so the
//! thread is asked for the next one while the last is still whole, and the frame never waits for it.

use super::cells::{self, whole_kinds};
use super::mesh::{LEVELS, Seen, disk_level_of, level_of};
use crate::panic_message;
use crate::workers::slowed;
use eternal_return_engine::chart::V3;
use eternal_return_engine::copies::cells::Cell;
use eternal_return_engine::copies::{Ask, Rules, Shown, pick};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::thread::JoinHandle;
use std::time::Instant;

/// An instance's floats in a MultiMesh's buffer: a 3 x 4 transform, row by row, and its custom data
pub(super) const FLOATS: usize = 16;
/// Lengths past this many units are as good as endless (a GPU's float32 still holds their squares)
const ENDLESS: f64 = 1.0e15;
/// How far off a solid's side is over how far off its axis, both as if they went on for ever: under 1 for what's seen
/// of a straight one from beside it (half of it), up to 2 for a pointed one from past its point (all of it)
const ROUND: f64 = 1.1;

/// What a batch is asked for by: what the engine picks by, how many map units its own unit is, and how far the view's
/// near plane reaches (map units: a solid nearer than that is drawn from inside too)
pub(super) struct Order {
    pub ask: Ask,
    pub size: f64,
    pub near: f64,
}

/// A batch picked: the order it's for, how far from its eye it's good (map units), how fine it is (Picked::thin), its
/// instances by level of detail, how many of how many pieces, those of the pieces with a whole shape by their kind
/// (cells::whole_kinds()), the nearest first, and the time it took (s)
pub(super) struct Batch {
    pub order: Order,
    pub slack: f64,
    pub thin: f64,
    pub instances: [Vec<f32>; LEVELS],
    pub solids: usize,
    pub pieces: usize,
    pub cells: Vec<Vec<f32>>,
    pub took: f64,
}

/// (y up, as drone::godot_axes())
pub(super) fn axes(v: V3) -> [f32; 3] {
    [v[0] as f32, v[2] as f32, -v[1] as f32]
}

fn instance(shown: &Shown, size: f64) -> [f32; FLOATS] {
    let length = |x: f64| (x / size).clamp(-ENDLESS, ENDLESS) as f32;
    let (out, axis) = (axes(shown.out), axes(shown.axis));
    let curve = (shown.curve * size).clamp(1.0 / ENDLESS, ENDLESS) as f32;
    let told = [
        [length(shown.away), curve, shown.sine as f32],
        [length(shown.along[0]), length(shown.along[1]), length(shown.radii[0])],
    ];
    let mut floats = [0.0; FLOATS];
    for k in 0..3 {
        floats[4 * k..4 * k + 4].copy_from_slice(&[out[k], axis[k], told[0][k], told[1][k]]);
    }
    // (24 bits: a float holds them all)
    (floats[12], floats[13], floats[14]) = (length(shown.radii[1]), shown.color as f32, shown.flat as u8 as f32);
    floats[15] = shown.mark as f32;
    floats
}

impl Batch {
    pub fn new(rules: &Rules, order: Order) -> Batch {
        let began = Instant::now();
        let mut picked = pick(rules, &order.ask);
        let mut instances: [Vec<f32>; LEVELS] = Default::default();
        for shown in &picked.solids {
            let far = shown.distance();
            // (as near as it comes while the next batch is on its way: ErCopies::MARGIN)
            let inside = far - 0.5 * picked.slack < order.near;
            // (under 0 in it: its wall is so far off all the same)
            let [first, second] = shown.radii.map(|radius| radius / (far.abs() * picked.thin));
            let pixels = first.max(second);
            let seen = if inside {
                Seen::Inside
            } else if shown.away <= 0.0 || shown.away * shown.curve > ROUND {
                Seen::Round
            } else {
                Seen::Half
            };
            let level =
                if shown.flat { disk_level_of(pixels, 2.0 * second, inside) } else { level_of(pixels, second, seen) };
            instances[level].extend_from_slice(&instance(shown, order.size));
        }
        // (a GPU works out no pixel that's behind what's there already)
        let far = |cell: &Cell| cell.center.iter().map(|x| x * x).sum::<f64>();
        picked.cells.sort_unstable_by(|a, b| far(a).total_cmp(&far(b)));
        let cells = whole_kinds(rules).into_iter().map(|kind| {
            let own = picked.cells.iter().filter(|cell| cell.kind == kind);
            own.flat_map(|cell| cells::instance(cell, order.size)).collect()
        });
        Batch {
            cells: cells.collect(),
            slack: picked.slack,
            thin: picked.thin,
            instances,
            solids: picked.solids.len(),
            pieces: picked.pieces,
            took: began.elapsed().as_secs_f64(),
            order,
        }
    }
}

/// The thread that picks: one order at a time
pub(super) struct Picker {
    orders: Option<Sender<Order>>,
    batches: Receiver<Result<Batch, String>>,
    thread: Option<JoinHandle<()>>,
    /// Whether an order is under way
    pub busy: bool,
}

impl Picker {
    pub fn new(rules: Arc<Rules>) -> Picker {
        let (orders, asked) = channel::<Order>();
        let (done, batches) = channel();
        let thread = std::thread::spawn(move || {
            // (till the node lets go of the other end)
            for order in asked {
                let batch = slowed(|| catch_unwind(AssertUnwindSafe(|| Batch::new(&rules, order))))
                    .map_err(|panic| format!("picking what's drawn panicked: {}", panic_message(&*panic)));
                if done.send(batch).is_err() {
                    return;
                }
            }
        });
        Picker { orders: Some(orders), batches, thread: Some(thread), busy: false }
    }

    pub fn ask(&mut self, order: Order) {
        self.busy = self.orders.as_ref().is_some_and(|orders| orders.send(order).is_ok());
    }

    /// The batch asked for, once it's there
    pub fn finished(&mut self) -> Option<Result<Batch, String>> {
        let batch = self.batches.try_recv().ok()?;
        self.busy = false;
        Some(batch)
    }
}

impl Drop for Picker {
    fn drop(&mut self) {
        self.orders = None;
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}
