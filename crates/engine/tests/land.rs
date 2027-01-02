//! A land (march/land.rs) against every point worked out alone, whichever way it's flown to, and the flight's distances
//! against every triangle there is.

use eternal_tide_engine::chart::V3;
use eternal_tide_engine::march::land::point::{Knobs, ONE, Spot, level_seed, point};
use eternal_tide_engine::march::land::window::Window;
use eternal_tide_engine::march::land::{Land, View};
use eternal_tide_engine::march::{Kind, Place, Seen};
use eternal_tide_engine::surface::Surface;
use std::collections::HashMap;
use std::sync::Arc;

const SIZE: usize = 64;

struct Random(u64);

impl Random {
    /// 0 to 1
    fn float(&mut self) -> f64 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        (self.0.wrapping_mul(0x2545F4914F6CDD1D) >> 11) as f64 / (1u64 << 53) as f64
    }

    fn way(&mut self) -> V3 {
        loop {
            let v = [0; 3].map(|_| 2.0 * self.float() - 1.0);
            let r = length(v);
            if (0.1..1.0).contains(&r) {
                return v.map(|x| x / r);
            }
        }
    }
}

fn length(v: V3) -> f64 {
    v.iter().map(|x| x * x).sum::<f64>().sqrt()
}

/// A cone in the sea with some ridges on it
fn land(seed: u32) -> Land {
    let (mut high, mut lines) = (Vec::new(), Vec::new());
    for at in 0..SIZE * SIZE {
        let [x, y] = [at % SIZE, at / SIZE].map(|i| i as f64 / SIZE as f64 * 2.0 - 1.0);
        let (r, turn) = ((x * x + y * y).sqrt(), y.atan2(x));
        let ridge = (7.0 * turn + 3.0 * r).cos();
        high.push(((0.7 - r) * 14.0 * ONE as f64 + ridge * r * 2.0 * ONE as f64) as i32);
        lines.push((ridge * 120.0) as i8);
    }
    Land::new(&high, &lines, Knobs { cut: 358, hold: 3891, seed }).unwrap()
}

/// A place over the land and its view, the ground some 10 away
struct Dive {
    land: Land,
    place: Place,
    view: View,
}

impl Dive {
    fn new(land: Land, center: [&str; 3]) -> Dive {
        let place = Place::new(center, 1.0e-3).unwrap();
        let view = land.about(&place, [0.0; 3], 1.0);
        Dive { land, place, view }
    }

    /// On along a way, a share of how far it's clear, and the map scaled so that the ground is 10 away
    fn on(&mut self, way: V3, share: f64) {
        let (far, _) = self.view.measure([0.0; 3]).expect("under the ground");
        let to = way.map(|x| x * far * share);
        self.place.scale(1.0, to);
        self.view = self.land.about(&self.place, [0.0; 3], 1.0);
        let (far, _) = self.view.measure([0.0; 3]).expect("through the ground");
        self.place.scale(10.0 / far, [0.0; 3]);
        self.view = self.land.about(&self.place, [0.0; 3], 1.0);
    }

    /// Down to the ground by so many halvings, leaning some way off it
    fn down(&mut self, halvings: usize, random: &mut Random) {
        let lean = random.way();
        for _ in 0..halvings {
            let (_, way) = self.view.measure([0.0; 3]).unwrap();
            let way: V3 = std::array::from_fn(|k| way[k] + 0.5 * lean[k]);
            let size = length(way);
            self.on(way.map(|x| x / size), 0.5);
        }
    }
}

/// Points worked out one by one from the island's own, each place and height told in full
struct Alone<'a> {
    land: &'a Land,
    known: HashMap<(usize, i128, i128), (i128, i32)>,
}

impl Alone<'_> {
    /// A point's height (1 / ONE steps) and the rest of it
    fn spot(&mut self, level: usize, x: i128, y: i128) -> (i128, i32) {
        if level == 0 {
            let [high, more] = self.land.island.grid[y as usize * SIZE + x as usize];
            return (high as i128, more);
        }
        if let Some(known) = self.known.get(&(level, x, y)) {
            return *known;
        }
        let (px, py) = (x.div_euclid(2), y.div_euclid(2));
        // (told from another height than a window's would)
        let base = self.spot(level - 1, px, py).0.div_euclid(ONE as i128) - 5;
        let mut about = [[[0; 2]; 4]; 4] as [[Spot; 4]; 4];
        for (j, row) in about.iter_mut().enumerate() {
            for (i, spot) in row.iter_mut().enumerate() {
                let (high, more) = self.spot(level - 1, px + i as i128 - 1, py + j as i128 - 1);
                *spot = [(high - base * ONE as i128) as i32, more];
            }
        }
        let own = base * 2 + 3;
        let seed = level_seed(&self.land.knobs, level as u32);
        let [high, more] = point(&about, [x as u32, y as u32], -3, own as u32, seed, &self.land.knobs);
        let spot = (high as i128 + own * ONE as i128, more);
        self.known.insert((level, x, y), spot);
        spot
    }
}

/// A view's points are those worked out alone, from their whole places: the last 32 bits are all a window has
fn hold_against_alone(land: &Land, view: &View, random: &mut Random) {
    let mut alone = Alone { land, known: HashMap::new() };
    // A level's corner in full: from the last one's, twice as far, and the 32 bits
    let (mut corner, mut base) = ([0i128; 2], 0i128);
    for (k, level) in view.levels.iter().enumerate() {
        let (low, wide) = (level.window.held.low, level.window.held.wide);
        if k > 0 {
            let full = |from: i128, last: u32| from + last.wrapping_sub(from as u32) as i32 as i128;
            corner = [0, 1].map(|i| full(corner[i] * 2, low[i]));
            base = full(base * 2, level.window.base);
        }
        for _ in 0..if k + 3 > view.levels.len() { 200 } else { 10 } {
            let at = [0, 1].map(|i| (random.float() * wide[i] as f64) as i128 + corner[i]);
            let mask = level.window.size as usize - 1;
            let [high, more] = level.grid[(at[1] as usize & mask) * (mask + 1) + (at[0] as usize & mask)];
            let (full, rest) = alone.spot(k, at[0], at[1]);
            assert_eq!((high as i128 + base * ONE as i128, more), (full, rest), "level {k}, {at:?}");
        }
    }
}

#[test]
fn points_are_the_same_whichever_way_flown_to() {
    for seed in 1..5 {
        let mut random = Random(seed * 7717);
        let mut dive = Dive::new(land(seed as u32), ["0.21", "-0.33", "0.9"]);
        dive.down(25, &mut random);
        // Along over the ground, up and down again: windows that were moved, left and come back to
        for _ in 0..40 {
            let (_, way) = dive.view.measure([0.0; 3]).unwrap();
            let some = random.way();
            let off = if random.float() < 0.3 { 1.0 } else { 0.0 };
            let way: V3 = std::array::from_fn(|k| some[k] - off * way[k]);
            let size = length(way).max(1e-3);
            dive.on(way.map(|x| x / size), 0.9);
        }
        dive.down(if seed == 1 { 30 } else { 8 }, &mut random);
        assert!(dive.view.levels.len() > if seed == 1 { 40 } else { 25 }, "{} levels", dive.view.levels.len());
        hold_against_alone(&dive.land, &dive.view, &mut random);
    }
}

#[test]
fn levels_reach_as_far_and_fine_as_the_flight_needs() {
    let mut random = Random(99);
    let mut dive = Dive::new(land(3), ["0.1", "0.2", "1.2"]);
    for _ in 0..30 {
        dive.down(1, &mut random);
        let view = &dive.view;
        let (finest, eye) = (view.levels.last().unwrap(), view.eyes.last().unwrap());
        let (far, _) = view.measure([0.0; 3]).unwrap();
        assert!(far * eye.unit >= 47.0, "{} steps to the ground", far * eye.unit);
        assert!(finest.window.reach([eye.whole[0], eye.whole[1]]) >= 20);
        // ... and they fill up if it stays
        for _ in 0..30 {
            dive.view = dive.land.about(&dive.place, [0.0; 3], 1.0);
        }
        let reach = |k: usize| dive.view.levels[k].window.reach([0, 1].map(|i| dive.view.eyes[k].whole[i]));
        assert!((2..dive.view.levels.len()).all(|k| reach(k) >= 50), "{:?}", (reach(2), reach(3)));
    }
    // Straight up out of it again: no more levels than it takes
    for _ in 0..30 {
        let (_, way) = dive.view.measure([0.0; 3]).unwrap();
        dive.on(way.map(|x| -x), 1.0);
    }
    assert!(dive.view.levels.len() < 8, "{} levels", dive.view.levels.len());
}

#[test]
fn a_jump_up_from_deep_down_is_right_at_once() {
    let mut random = Random(5);
    let mut dive = Dive::new(land(2), ["0.1", "0.2", "1.2"]);
    let (start, far) = (dive.place.clone(), dive.view.measure([0.0; 3]).unwrap().0);
    for halvings in [20, 60, 120] {
        dive.down(halvings, &mut random);
        assert!(4 * dive.view.levels.len() > 3 * halvings, "{} levels", dive.view.levels.len());
        // (back where it began, high over the land, and beside it)
        for (center, far) in [(["0.1", "0.2", "1.2"], far), (["0.1", "0.2", "1e6"], 1e9), (["3.0", "0.2", "1e3"], 1e6)]
        {
            let place = if center[2] == "1.2" { start.clone() } else { Place::new(center, 1.0e-3).unwrap() };
            let mut view = dive.land.about(&place, [0.0; 3], 1.0);
            for frame in 0..4 {
                let (now, _) = view.measure([0.0; 3]).expect("under the ground");
                assert!((now / far - 1.0).abs() < 0.02, "{now} for {far} in frame {frame}");
                view = dive.land.about(&place, [0.0; 3], 1.0);
            }
            // (and down again)
            dive.view = dive.land.about(&dive.place, [0.0; 3], 1.0);
            assert!(dive.view.measure([0.0; 3]).is_some());
        }
        dive.place = start.clone();
        dive.view = dive.land.about(&dive.place, [0.0; 3], 1.0);
    }
}

#[test]
fn far_off_there_is_the_sea() {
    let land = land(2);
    // (a place in the island's steps is told by its last 32 bits: 2^32 of them off, it was there again)
    for (high, size) in [(1e6, 1e-3), (3e7, 1e-3), (2f64.powi(27), 1.0), (2f64.powi(27) + 0.5, 1.0), (1e12, 1e6)] {
        for center in [["0.1", "0.2", &format!("{high}")], [&format!("-{high}"), "0.2", "0.5"]] {
            let view = land.about(&Place::new(center, size).unwrap(), [0.0; 3], 1.0);
            let (far, way) = view.measure([0.0; 3]).expect("under the ground");
            let over: f64 = center[2].parse::<f64>().unwrap() / size;
            assert!((far / over - 1.0).abs() < 0.01, "{far} for {over} at {center:?}");
            assert!(way[2] < 0.0);
        }
    }
}

/// The nearest of all of a view's triangles to a place, and of the sea, each patch of ground told by its finest level
fn nearest_of_all(view: &View, p: V3) -> f64 {
    let mut best = p[2] + view.eyes[0].sea / view.eyes[0].unit;
    for (k, (level, eye)) in view.levels.iter().zip(&view.eyes).enumerate() {
        let (held, mask) = (level.window.held, level.window.size - 1);
        let from = [held.low[0], held.low[1], level.window.base];
        let corner = [0, 1, 2].map(|i| eye.part[i] + eye.whole[i].wrapping_sub(from[i]) as i32 as f64);
        let at = |x: i32, y: i32| -> V3 {
            let [i, j] =
                [held.low[0].wrapping_add_signed(x), held.low[1].wrapping_add_signed(y)].map(|x| x as i32 & mask);
            let high = level.grid[(j * level.window.size + i) as usize][0] as f64 / ONE as f64;
            let at = [x as f64 - corner[0], y as f64 - corner[1], high - corner[2]];
            [0, 1, 2].map(|i| at[i] / eye.unit - p[i])
        };
        let finer = view.levels.get(k + 1).map(|finer| finer.window.held);
        for y in 0..held.wide[1] - 1 {
            for x in 0..held.wide[0] - 1 {
                let told = finer.is_some_and(|its| {
                    let past = |i: usize, x: i32| {
                        held.low[i].wrapping_add_signed(x).wrapping_mul(2).wrapping_sub(its.low[i]) as i32
                    };
                    [(0, x), (1, y)].iter().all(|&(i, x)| past(i, x) >= 0 && past(i, x + 1) < its.wide[i])
                });
                if told {
                    continue;
                }
                let [a, b, c, d] = [at(x, y), at(x + 1, y), at(x, y + 1), at(x + 1, y + 1)];
                let least = [a, b, c, d].into_iter().map(length).fold(f64::INFINITY, f64::min);
                let wide = length([0, 1, 2].map(|i| b[i] - c[i])).max(length([0, 1, 2].map(|i| a[i] - d[i])));
                if least - wide < best {
                    best = best.min(to_triangle(a, b, c)).min(to_triangle(d, b, c));
                }
            }
        }
    }
    best
}

/// How far a triangle is from 0, by halving it towards its nearest corner's side
fn to_triangle(mut a: V3, mut b: V3, mut c: V3) -> f64 {
    let half = |p: V3, q: V3| [0, 1, 2].map(|i| (p[i] + q[i]) / 2.0);
    for _ in 0..30 {
        let (ab, bc, ca) = (half(a, b), half(b, c), half(c, a));
        let parts = [[a, ab, ca], [ab, b, bc], [ca, bc, c], [bc, ca, ab]];
        let middle = |t: &[V3; 3]| length([0, 1, 2].map(|i| t[0][i] + t[1][i] + t[2][i])) / 3.0;
        [a, b, c] = parts.into_iter().min_by(|s, t| middle(s).total_cmp(&middle(t))).unwrap();
    }
    length(a)
}

#[test]
fn distances_are_the_nearest_triangles() {
    let mut random = Random(4242);
    for seed in 0..4 {
        let mut dive = Dive::new(land(20 + seed), ["-0.3", "0.25", "0.8"]);
        for stop in 0..6 {
            dive.down(if stop == 0 { 1 } else { 4 }, &mut random);
            let view = &dive.view;
            for _ in 0..12 {
                let p = random.way().map(|x| x * 20.0 * random.float());
                let truth = nearest_of_all(view, p);
                let Some((far, way)) = view.measure(p) else {
                    assert!(view.over(p) <= 0.0);
                    continue;
                };
                assert!((length(way) - 1.0).abs() < 1e-9);
                // (the halving finds a way's end a little late, never early)
                assert!(far >= truth * 0.98 - 1e-9, "{far} for {truth}");
                assert!(view.step(p) <= truth + 1e-9, "a step of {} for {truth}", view.step(p));
            }
        }
    }
}

#[test]
fn rays_stop_at_the_ground() {
    let mut random = Random(5);
    let mut dive = Dive::new(land(8), ["0.3", "0.1", "0.7"]);
    for _ in 0..8 {
        dive.down(4, &mut random);
        let seen = Seen { view: eternal_tide_engine::march::View::Land(dive.view.clone()), eye: [0.0; 3], size: 1.0 };
        let mut met = 0;
        for _ in 0..40 {
            let way = random.way();
            let Some(far) = seen.meets([0.0; 3], way, 1e-3, 1000.0) else { continue };
            met += 1;
            let over = |far: f64| dive.view.over(way.map(|x| x * far));
            // (none of the way there is under it, and it's there within a pixel or so)
            assert!((1..100).all(|k| over(far * k as f64 / 100.0) > 0.0));
            let (off, _) = dive.view.measure(way.map(|x| x * far)).unwrap_or((0.0, [0.0; 3]));
            assert!(off < 2e-3 * far, "{off} off at {far}");
        }
        assert!(met > 10, "{met} rays met it");
    }
}

#[test]
fn a_window_keeps_what_it_has() {
    let mut random = Random(77);
    let mut window = Window::new(64);
    let mut has = HashMap::new();
    let mut eye = [u32::MAX - 40, 7u32, 90];
    for turn in 0..2000 {
        let far = if turn % 97 == 0 { 300.0 } else { 9.0 };
        let way = random.way();
        eye = [0, 1, 2].map(|k| eye[k].wrapping_add_signed((way[k] * far) as i32));
        let mut most = (random.float() * 900.0) as i64;
        let (had, base) = (most, window.base);
        let patches = window.follow(eye, None, &mut most);
        assert!(most > -(64 * 64) && had - most == patches.iter().map(|patch| patch.points()).sum::<i64>());
        if window.base != base {
            has.clear();
        }
        for patch in &patches {
            for y in 0..patch.wide[1] {
                for x in 0..patch.wide[0] {
                    let at = [patch.low[0].wrapping_add_signed(x), patch.low[1].wrapping_add_signed(y)];
                    has.insert(at.map(|x| x % 64), at);
                }
            }
        }
        let held = window.held;
        assert!(held.wide.iter().all(|w| (0..=64).contains(w)));
        for y in 0..held.wide[1] {
            for x in 0..held.wide[0] {
                let at = [held.low[0].wrapping_add_signed(x), held.low[1].wrapping_add_signed(y)];
                assert_eq!(has.get(&at.map(|x| x % 64)), Some(&at), "turn {turn}");
            }
        }
    }
}

#[test]
fn a_land_is_a_kind_of_its_own() {
    let (one, other) = (Kind::Land(Arc::new(land(1))), Kind::Land(Arc::new(land(2))));
    assert!(one == Kind::Land(Arc::new(land(1))) && one != other);
    assert!(Land::new(&[0; 100], &[0; 100], Knobs { cut: 1, hold: 1, seed: 1 }).is_err());
}
