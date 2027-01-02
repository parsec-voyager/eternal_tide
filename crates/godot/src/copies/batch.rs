//! What of a copies map is drawn, picked on a thread of its own (the engine's copies::pick()) and laid out as the
//! levels of detail's MultiMeshes take it: a solid an instance, its transform and custom data the numbers
//! copies.gdshaderinc works its corners out from, or, for one that's small beside how far off it is, the fewer that
//! copies_small.gdshaderinc does, or a box's (copies_block.gdshader) or a bend's (copies_bend.gdshader,
//! copies_bow.gdshader). A batch is good for any eye near the one it was picked for, so the thread is asked for the next
//! one while the last is still whole, and the frame never waits for it.

use super::cells::{self, whole_kinds};
use super::cut::{LEVELS, RIM, Seen, THIN, bend_level, block_level, cone_level, disk_level, sunk};
use super::mesh::{Look, look_of};
use super::view::{Aim, BANDS, Ends};
use crate::panic_message;
use crate::workers::slowed;
use eternal_tide_engine::chart::V3;
use eternal_tide_engine::copies::bend::Arc as Bow;
use eternal_tide_engine::copies::cells::Cell;
use eternal_tide_engine::copies::{Ask, Form, Rules, Shown, pick};
use std::f64::consts::PI;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, LazyLock};
use std::thread::JoinHandle;
use std::time::Instant;

/// An instance's floats in a MultiMesh's buffer: a 3 x 4 transform, row by row, and its custom data
pub(super) const FLOATS: usize = 16;
/// Lengths past this many units are as good as endless (a GPU's float32 still holds their squares)
const ENDLESS: f64 = 1.0e15;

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

fn cross(a: V3, b: V3) -> V3 {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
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
/// round it, and a box's and a bend's
fn balls(shown: &Shown) -> [(V3, f64); 2] {
    let (out, axis, along, [first, second]) = (shown.out, shown.axis, shown.along, shown.radii);
    match shown.form {
        Form::Cone => (),
        Form::Disk => return [(sum(out, along[0] - (first - second), axis, -shown.away - second), first); 2],
        Form::Block(half) => {
            let level = sum(out, -shown.away - half[0], axis, -along[0] - half[1]);
            return [(sum(level, 1.0, cross(out, axis), -along[1] - half[2]), first); 2];
        }
        Form::Bend(round) => {
            // (half as big as it's from end to end, or as its circle if it goes round more than half of that)
            let arc = shown.arc(round);
            let [(one, _), (other, _)] = arc.ends.map(|end| arc.ball(end));
            let part = (0.5 * (arc.ends[1] - arc.ends[0])).min(0.5 * PI);
            let middle = if part < 0.5 * PI { sum(one, 0.5, other, 0.5) } else { arc.middle() };
            return [(middle, arc.circle * part.sin() + second); 2];
        }
    }
    let sine = shown.sine;
    let cosine = (1.0 - sine * sine).max(0.0).sqrt();
    let (normal, down) = (sum(out, cosine, axis, sine), sum(axis, cosine, out, -sine));
    [(first, -along[0]), (second, along[1])]
        .map(|(radius, along)| (sum(normal, -shown.away - radius, down, along), radius))
}

/// The numbers of a solid that's small beside how far off it is (copies_small.gdshaderinc), rows being how many of its
/// mesh's rows are its first end's
fn small(shown: &Shown, balls: &[(V3, f64); 2], rows: usize, size: f64) -> [f32; FLOATS] {
    let place = |v: V3| axes(v.map(|x| x / size));
    let [(from, _), (to, _)] = *balls;
    let (axis, [first, second]) = (axes(shown.axis), shown.radii);
    let columns = if shown.form == Form::Disk {
        [place(from), axis, [((first - second) / size) as f32, (second / size) as f32, 0.0], [0.0; 3]]
    } else {
        [place(from), place(to), axis, [(first / size) as f32, (second / size) as f32, shown.sine as f32]]
    };
    let mut floats = [0.0; FLOATS];
    fill(&mut floats, columns);
    floats[12..14].copy_from_slice(&light(shown.color));
    (floats[14], floats[15]) = (rows as f32, shown.mark as f32);
    floats
}

fn fill(floats: &mut [f32; FLOATS], columns: [[f32; 3]; 4]) {
    for (column, numbers) in columns.iter().enumerate() {
        for (row, number) in numbers.iter().enumerate() {
            floats[4 * row + column] = *number;
        }
    }
}

/// A length in units of so many map units
fn units(x: f64, size: f64) -> f32 {
    (x / size).clamp(-ENDLESS, ENDLESS) as f32
}

/// The numbers of a box (copies_block.gdshader), its three ways begun from this one: the last has the fewest sides to
/// draw
fn block(shown: &Shown, half: V3, from: usize, size: f64) -> [f32; FLOATS] {
    let ways = [shown.out, shown.axis, cross(shown.out, shown.axis)];
    let above = [shown.away, shown.along[0], shown.along[1]];
    let turned = |numbers: V3| [0, 1, 2].map(|k| units(numbers[(from + k) % 3], size));
    let mut floats = [0.0; FLOATS];
    fill(&mut floats, [axes(ways[from]), axes(ways[(from + 1) % 3]), turned(above), turned(half)]);
    floats[12..14].copy_from_slice(&light(shown.color));
    // (how much of each side shows, four bits each)
    let shows = (0..6).map(|side| (shown.shows[(from + side / 2) % 3][side % 2] as u32) << (4 * side)).sum::<u32>();
    (floats[14], floats[15]) = (shows as f32, shown.mark as f32);
    floats
}

/// The numbers of a bend (copies_bend.gdshader): all but its circle's radius in those
fn bend(arc: &Bow, color: u32, mark: u32, size: f64) -> [f32; FLOATS] {
    let mut floats = [0.0; FLOATS];
    let told = [arc.circle / size, arc.thick, arc.lean].map(|x| x as f32);
    fill(&mut floats, [axes(arc.out), axes(arc.axis), told, [arc.above, arc.along, arc.way].map(|x| x as f32)]);
    floats[12..14].copy_from_slice(&arc.ends.map(|end| end as f32));
    (floats[14], floats[15]) = (color as f32, mark as f32);
    floats
}

fn instance(shown: &Shown, size: f64) -> [f32; FLOATS] {
    let length = |x: f64| units(x, size);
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
    (floats[12], floats[13], floats[14]) =
        (length(shown.radii[1]), shown.color as f32, (shown.form == Form::Disk) as u8 as f32);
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
        let mut instances: [Instances; LEVELS] = std::array::from_fn(|_| Instances::default());
        // (as near as they come while the next batch is on its way: ErCopies::MARGIN)
        let nearer = 0.5 * picked.slack;
        let mut inside_any = false;
        let mut solids = Vec::with_capacity(picked.solids.len());
        for shown in &picked.solids {
            let far = shown.distance();
            inside_any |= far - nearer < order.near;
            solids.push((band(balls(shown)), far, shown));
        }
        // (a pixel, for how finely a solid is made: the view's own, however fine the map gets, and more where there's so
        // much in it that it's drawn coarser)
        let pixel = order.ask.thin * (picked.thin / order.ask.thin.max(rules.finest)).max(1.0);
        for (band, far, shown) in ordered(solids.into_iter()) {
            // (what an eye in a bend sees of its end has to be told as from inside that)
            let inside = far - nearer < order.near || shown.is_end();
            // (under 0 in it: its wall is so far off all the same)
            let far = far.abs();
            let seen = Seen { far, pixels: 1.0 / (far * pixel), turn: (nearer / far).min(0.5), inside, inside_any };
            // (a ball with solids about it is a bend's end: any other shows all there is. From in a solid it may fill the view)
            let end = matches!(shown.form, Form::Cone) && shown.along == [0.0; 2] && shown.bare[0].is_finite();
            // (a band, as a line of a cone, goes without)
            if end && !inside_any && shown.radii[0] * seen.pixels <= THIN {
                continue;
            }
            // (nor is one sunk that stands out by more than a rim: its outline goes on from the horn's, and a line of sky
            // showed between the two)
            let end = end && shown.bare[0] < RIM * shown.radii[0];
            let sunk = if end && !inside_any { sunk(shown.radii[0], &seen) } else { 0.0 };
            let shown = &Shown { away: shown.away + sunk, radii: shown.radii.map(|radius| radius - sunk), ..*shown };
            let balls = balls(shown);
            let (level, told) = match shown.form {
                Form::Block(half) => {
                    let (level, from) = block_level(shown, half, nearer, &seen);
                    (level, block(shown, half, from, order.size))
                }
                Form::Bend(round) => {
                    let arc = shown.arc(round);
                    (bend_level(&arc, nearer, &seen), bend(&arc, shown.color, shown.mark, order.size))
                }
                form => {
                    let (level, rows) = match form {
                        Form::Disk => (disk_level(shown, &seen), 0),
                        _ => cone_level(shown, &balls, &seen),
                    };
                    let is_small = matches!(look_of(level), Look::Twig | Look::Line | Look::Leaf);
                    (level, if is_small { small(shown, &balls, rows, order.size) } else { instance(shown, order.size) })
                }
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

#[cfg(test)]
mod tests {
    use super::*;
    use eternal_tide_engine::copies::Place;
    use serde_json::Value;

    #[test]
    fn a_map_that_says_how_fine_it_gets_is_made_as_finely_as_any_other() {
        let text = std::fs::read_to_string("../../vectors/maps/pythagoras.copies.json").unwrap();
        let map: Value = serde_json::from_str(&text).unwrap();
        let rules = Rules::from_settings(&map["rules"]).unwrap();
        // How many solids there are in all, and how many of them are boxes drawn flat, as ones a few pixels wide are
        let drawn = |rules: &Rules, thin: f64| {
            let center = [0, 1, 2].map(|k| map["center"][k].as_str().unwrap());
            let place = Place::new(rules, center, map["unit"].as_f64().unwrap()).unwrap();
            let ask = Ask { place, eye: [0.0; 3], reach: 1.0e5, thin, least: 0.1, most: 120_000 };
            let batch = Batch::new(rules, Order { ask, size: 1.0, near: 0.1, aim: None });
            let flat = (0..LEVELS).filter(|&level| look_of(level) == Look::Chip);
            (batch.solids, flat.map(|level| batch.instances[level].floats.len() / FLOATS).sum::<usize>())
        };
        assert!(rules.finest > 0.002);
        let (solids, flat) = drawn(&rules, rules.finest / 3.0);
        // (a third of the finest: every cube there is is over three pixels wide)
        assert!(solids > 5000 && flat == 0, "{flat} of {solids}");
        assert!(drawn(&rules, rules.finest).1 > 2000);
    }
}
