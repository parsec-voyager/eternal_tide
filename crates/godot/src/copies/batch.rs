//! What of a copies map is drawn, picked on a thread of its own (the engine's copies::pick()) and laid out as the
//! levels of detail's MultiMeshes take it: a solid an instance, its transform and custom data the numbers
//! copies.gdshaderinc works its corners out from, or, for one that's small beside how far off it is, the fewer that
//! copies_small.gdshaderinc does. A batch is good for any eye near the one it was picked for, so the
//! thread is asked for the next one while the last is still whole, and the frame never waits for it.

use super::cells::{self, whole_kinds};
use super::mesh::{LARGE, LEVELS, Look, Seen, disk_level_of, level_of, look_of};
use super::view::{Aim, BANDS, Ends};
use crate::panic_message;
use crate::workers::slowed;
use eternal_return_engine::chart::V3;
use eternal_return_engine::copies::cells::Cell;
use eternal_return_engine::copies::{Ask, Rules, Shown, pick};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, LazyLock};
use std::thread::JoinHandle;
use std::time::Instant;

/// An instance's floats in a MultiMesh's buffer: a 3 x 4 transform, row by row, and its custom data
pub(super) const FLOATS: usize = 16;
/// Lengths past this many units are as good as endless (a GPU's float32 still holds their squares)
const ENDLESS: f64 = 1.0e15;
/// How far off a solid's side is over how far off its axis, both as if they went on for ever: under 1 for what's seen
/// of a straight one from beside it (half of it), up to 2 for a pointed one from past its point (all of it)
const ROUND: f64 = 1.1;

/// A solid that goes on past the eye by more than so many times how far off it is isn't told by where its ends are: a
/// GPU's float32 would lose how far off its side is
const LONG: f64 = 1000.0;

/// What a batch is asked for by: what the engine picks by, how many map units its own unit is, how far the view's near
/// plane reaches (map units: a solid nearer than that is drawn from inside too), and the view, if there's one
pub(super) struct Order {
    pub ask: Ask,
    pub size: f64,
    pub near: f64,
    pub aim: Option<Aim>,
}

/// Instances one after the other, those in view first and the rest by when they come into it (view.rs)
#[derive(Default)]
pub(super) struct Instances {
    pub floats: Vec<f32>,
    pub ends: Ends,
}

impl Instances {
    /// One more, of the last one's band or a later one
    fn add(&mut self, band: usize, told: &[f32; FLOATS]) {
        self.floats.extend_from_slice(told);
        for end in &mut self.ends[band..] {
            *end += 1;
        }
    }
}

/// Things by their bands, those in view the nearest first: a GPU works out no pixel that's behind what's there already.
/// Each is told with how far it is.
fn ordered<T>(things: impl Iterator<Item = (usize, f64, T)>) -> impl Iterator<Item = (usize, f64, T)> {
    let mut bands: [Vec<(f64, T)>; BANDS] = Default::default();
    for (band, far, thing) in things {
        bands[band].push((far, thing));
    }
    bands[0].sort_unstable_by(|a, b| a.0.total_cmp(&b.0));
    let bands = bands.into_iter().enumerate();
    bands.flat_map(|(band, things)| things.into_iter().map(move |(far, thing)| (band, far, thing)))
}

/// A batch picked: the order it's for, how far from its eye it's good (map units), how fine it is (Picked::thin), its
/// instances by level of detail, how many of how many pieces, those of the pieces with a whole shape by their kind
/// (cells::whole_kinds()), and the time it took (s)
pub(super) struct Batch {
    pub order: Order,
    pub slack: f64,
    pub thin: f64,
    pub instances: [Instances; LEVELS],
    pub solids: usize,
    pub pieces: usize,
    pub cells: Vec<Instances>,
    pub took: f64,
}

/// (y up, as drone::godot_axes())
pub(super) fn axes(v: V3) -> [f32; 3] {
    [v[0] as f32, v[2] as f32, -v[1] as f32]
}

/// A sum of two vectors, each so many times
fn sum(a: V3, times: f64, b: V3, more: f64) -> V3 {
    [0, 1, 2].map(|k| a[k] * times + b[k] * more)
}

/// How much light each of an sRGB color's 256 steps is, of 65535
static LIGHT: LazyLock<[u32; 256]> = LazyLock::new(|| {
    std::array::from_fn(|step| {
        let c = step as f64 / 255.0;
        let light = if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) };
        (65535.0 * light).round() as u32
    })
});

/// An sRGB color as light, in two numbers of 24 bits that a float holds (copies_small.gdshaderinc's light_of())
fn light(color: u32) -> [f32; 2] {
    let [red, green, blue] = [16, 8, 0].map(|shift| LIGHT[(color >> shift & 255) as usize]);
    [(red << 8 | blue >> 8) as f32, (green << 8 | blue & 255) as f32]
}

/// The two balls a solid is what's between of: each one's middle from the eye, and its radius. A disk's is one, all
/// round it
fn balls(shown: &Shown) -> [(V3, f64); 2] {
    let (out, axis, along, [first, second]) = (shown.out, shown.axis, shown.along, shown.radii);
    if shown.flat {
        return [(sum(out, along[0] - (first - second), axis, -shown.away - second), first); 2];
    }
    let sine = shown.sine;
    let cosine = (1.0 - sine * sine).max(0.0).sqrt();
    let (normal, down) = (sum(out, cosine, axis, sine), sum(axis, cosine, out, -sine));
    [(first, -along[0]), (second, along[1])]
        .map(|(radius, along)| (sum(normal, -shown.away - radius, down, along), radius))
}

/// The numbers of a solid that's small beside how far off it is (copies_small.gdshaderinc)
fn small(shown: &Shown, size: f64) -> [f32; FLOATS] {
    let place = |v: V3| axes(v.map(|x| x / size));
    let [(from, _), (to, _)] = balls(shown);
    let (axis, [first, second]) = (axes(shown.axis), shown.radii);
    let columns = if shown.flat {
        [place(from), axis, [((first - second) / size) as f32, (second / size) as f32, 0.0], [0.0; 3]]
    } else {
        [place(from), place(to), axis, [(first / size) as f32, (second / size) as f32, shown.sine as f32]]
    };
    let mut floats = [0.0; FLOATS];
    for (column, numbers) in columns.iter().enumerate() {
        for (row, number) in numbers.iter().enumerate() {
            floats[4 * row + column] = *number;
        }
    }
    floats[12..14].copy_from_slice(&light(shown.color));
    floats[15] = shown.mark as f32;
    floats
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
    pub fn new(rules: &Rules, mut order: Order) -> Batch {
        let began = Instant::now();
        let picked = pick(rules, &order.ask);
        if let Some(aim) = &mut order.aim {
            aim.off += picked.slack;
        }
        let band = |balls| order.aim.as_ref().map_or(0, |aim| aim.band(balls));
        let mut instances: [Instances; LEVELS] = Default::default();
        let solids = picked.solids.iter().map(|shown| (band(balls(shown)), shown.distance(), shown));
        for (band, far, shown) in ordered(solids) {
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
            let level = if shown.flat {
                disk_level_of(pixels, 2.0 * second, inside)
            } else if shown.along.iter().any(|along| along.abs() > LONG * far.abs()) && !inside {
                LARGE
            } else {
                level_of(pixels, second, seen)
            };
            let told = match look_of(level) {
                Look::Twig | Look::Line | Look::Leaf => small(shown, order.size),
                _ => instance(shown, order.size),
            };
            instances[level].add(band, &told);
        }
        let far = |cell: &Cell| cell.center.iter().map(|x| x * x).sum::<f64>();
        let cells = whole_kinds(rules).into_iter().map(|kind| {
            let own = picked.cells.iter().filter(|cell| cell.kind == kind);
            let own = own.map(|cell| (band([(cell.center, cells::ROUND * cell.size); 2]), far(cell), cell));
            let mut instances = Instances::default();
            for (band, _, cell) in ordered(own) {
                instances.add(band, &cells::instance(cell, order.size));
            }
            instances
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
