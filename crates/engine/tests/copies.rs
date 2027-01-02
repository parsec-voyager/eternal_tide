//! The maps made of copies of themselves (copies.rs): their pieces' places against whole numbers and fractions, however
//! deep, and the search for the nearest surface against every piece looked at.

use dashu::base::{BitTest, DivRemEuclid, SquareRoot, UnsignedAbs};
use dashu::integer::IBig;
use dashu::rational::RBig;
use eternal_tide_engine::chart::V3;
use eternal_tide_engine::copies::bend::Bend;
use eternal_tide_engine::copies::cells::{Cell, PLAIN_WALL, Shape};
use eternal_tide_engine::copies::digits::copies_map;
use eternal_tide_engine::copies::{Address, Ask, Flown, Form, M3, Place, Rules, Shown, Solid, WHOLLY, pick};
use eternal_tide_engine::march::{self, Seen};
use eternal_tide_engine::numbers::{float_rational, quotient};
use eternal_tide_engine::place::{Place as Point, Wide};
use eternal_tide_engine::surface::Surface;
use serde_json::{Value, json};
use std::cmp::Ordering;
use std::collections::HashSet;
use std::sync::Arc;

/// As many solids as a host draws
const MOST: usize = 120_000;

struct Random(u64);

impl Random {
    fn float(&mut self) -> f64 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        (self.0.wrapping_mul(0x2545F4914F6CDD1D) >> 11) as f64 / (1u64 << 53) as f64
    }

    fn between(&mut self, a: f64, b: f64) -> f64 {
        a + (b - a) * self.float()
    }

    fn below(&mut self, n: usize) -> usize {
        (self.float() * n as f64) as usize
    }

    /// Some way, a unit vector
    fn way(&mut self) -> V3 {
        loop {
            let v = [0; 3].map(|_| self.between(-1.0, 1.0));
            let r = length(v);
            if (0.1..1.0).contains(&r) {
                return v.map(|x| x / r);
            }
        }
    }

    /// Some turn, a unit quaternion
    fn turn(&mut self) -> [f64; 4] {
        loop {
            let q = [0; 4].map(|_| self.between(-1.0, 1.0));
            let r = q.iter().map(|x| x * x).sum::<f64>().sqrt();
            if (0.1..1.0).contains(&r) {
                return q.map(|x| x / r);
            }
        }
    }
}

fn length(v: V3) -> f64 {
    v.iter().map(|x| x * x).sum::<f64>().sqrt()
}

fn along(a: V3, way: V3, t: f64) -> V3 {
    std::array::from_fn(|k| a[k] + way[k] * t)
}

fn less(a: V3, b: V3) -> V3 {
    along(a, b, -1.0)
}

fn turned(m: &M3, v: V3) -> V3 {
    m.map(|row| (0..3).map(|k| row[k] * v[k]).sum())
}

/// The seeds a random test runs with: one, or for a look for rare failures as many as COPIES_SEEDS says ("300", or "300
/// on from 1000")
fn seeds(first: u64) -> impl Iterator<Item = u64> {
    let asked = std::env::var("COPIES_SEEDS").unwrap_or_default();
    let mut numbers = asked.split(" on from ").filter_map(|n| n.parse::<u64>().ok());
    let (count, from) = (numbers.next().unwrap_or(1), numbers.next().unwrap_or(0));
    (from..from + count).map(move |k| first + 0x9e37_79b9 * k)
}

/// A branch with copies of the whole at its tip, spread over a cap, a free twist each, of these scales
fn tree(scales: &[f64], endless: bool, seed: u64) -> Value {
    let mut random = Random(88172645463325252 + seed);
    let copies = scales.iter().enumerate().map(|(k, scale)| {
        let lean = (1.0 - (k as f64 + 0.5) / scales.len() as f64 * 0.74f64).acos();
        let (round, twist) = (2.399963 * k as f64 + 0.4 * random.float(), random.between(0.0, std::f64::consts::TAU));
        // (the lean about an axis across the branch, after the twist about it)
        let (s, c) = (0.5 * lean).sin_cos();
        let (t, u) = (0.5 * twist).sin_cos();
        let axis = [-round.sin(), round.cos()];
        let turn = [c * u, s * (axis[0] * u + axis[1] * t), s * (axis[1] * u - axis[0] * t), c * t];
        json!({ "id": format!("b{k}"), "kind": "branch", "position": [0, 0, 1], "turn": turn, "scale": scale })
    });
    let copies: Vec<Value> = copies.collect();
    let thin = 0.05 * scales.iter().copied().fold(0.0, f64::max);
    let branch = json!({
        "solids": [{ "from": [0, 0, 0], "to": [0, 0, 1], "radii": [0.05, thin] }], "copies": copies,
    });
    json!({ "kinds": { "branch": branch }, "home": "branch", "endless": endless, "seed": seed })
}

const NINE: [f64; 9] = [0.4, 0.375, 0.35, 0.325, 0.3, 0.275, 0.25, 0.225, 0.2];

/// A horn round a part of a circle, or a ring
fn bend(random: &mut Random) -> Value {
    let (circle, out, other) = (random.between(0.1, 0.5), random.way(), random.way());
    let middle = random.way().map(|x| 0.4 * x);
    let inward = (0..3).map(|k| out[k] * other[k]).sum::<f64>();
    let radii = [0; 2].map(|_| circle * random.between(0.05, 0.6));
    // (not a half of a circle: away_exactly() halves the angle between the two ends' ways)
    let degrees = [random.between(40.0, 170.0), random.between(190.0, 340.0), 360.0][random.below(3)];
    json!({
        "bend": middle, "axis": along(other, out, -inward), "from": along(middle, out, circle), "degrees": degrees,
        "radii": if degrees == 360.0 { [radii[0]; 2] } else { radii },
    })
}

/// A map of a few kinds with whatever solids and copies, over and through one another
fn jumble(random: &mut Random, endless: bool) -> Rules {
    loop {
        let names = ["one", "two", "three"];
        let count = 1 + random.below(3);
        let mut kinds = serde_json::Map::new();
        for (k, name) in names.iter().enumerate().take(count) {
            let solids = (0..random.below(3) + (k == 0) as usize).map(|_| {
                let sort = random.float();
                if sort > 0.85 {
                    return bend(random);
                }
                if sort < 0.2 {
                    // (a cube, a tower or a slab)
                    let size = random.between(0.05, 0.3);
                    let half = [0; 3].map(|_| size * random.between(0.1, 1.0));
                    return json!({ "box": random.way().map(|x| 0.5 * x), "half": half });
                }
                if sort < 0.4 {
                    let radius = random.between(0.05, 0.5);
                    let thick = radius * random.between(0.02, 1.0);
                    return json!({
                        "disk": random.way().map(|x| 0.5 * x), "axis": random.way(), "radii": [radius, thick],
                    });
                }
                let from = random.way().map(|x| 0.6 * x);
                let to = if random.float() < 0.2 { from } else { random.way().map(|x| 0.8 * x) };
                json!({ "from": from, "to": to, "radii": [random.between(0.0, 0.2), random.between(0.01, 0.2)] })
            });
            let solids: Vec<Value> = solids.collect();
            let copies = (0..2 + random.below(3)).map(|k| {
                let held = match random.below(3) {
                    // (one of them holds the first kind, so nothing's bare for ever)
                    _ if k == 0 => json!("one"),
                    0 => json!([names[random.below(count)], names[random.below(count)], "one"]),
                    _ => json!(names[random.below(count)]),
                };
                let at = random.way().map(|x| x * random.between(0.3, 1.2));
                json!({
                    "id": format!("c{k}"), "kind": held, "position": at, "turn": random.turn(),
                    "mirror": random.float() < 0.4, "scale": random.between(0.2, 0.6),
                })
            });
            let copies: Vec<Value> = copies.collect();
            kinds.insert(name.to_string(), json!({ "solids": solids, "copies": copies }));
        }
        let seed = (1e9 * random.float()) as u64;
        let map = json!({ "kinds": kinds, "home": "one", "endless": endless, "seed": seed });
        match Rules::from_settings(&map) {
            Ok(rules) => return rules,
            Err(error) => assert!(error.contains("too dense") || error.contains("no solid"), "{error}"),
        }
    }
}

/// A place in fractions: x = at + turn x', the turn with its scale
#[derive(Clone)]
struct Exact {
    at: [RBig; 3],
    turn: [[RBig; 3]; 3],
}

impl Exact {
    fn same() -> Exact {
        let one = |j, k| if j == k { RBig::ONE } else { RBig::ZERO };
        let turn = std::array::from_fn(|j| std::array::from_fn(|k| one(j, k)));
        Exact { at: [0; 3].map(|_| RBig::ZERO), turn }
    }

    /// A copy's, from its map's file, its turn the one its quaternion stands for whatever its length, by the formula
    /// with the length divided out
    fn of(copy: &Value) -> Exact {
        let exact = |x: &Value| float_rational(x.as_f64().unwrap()).unwrap();
        let q: Vec<RBig> = (0..4).map(|k| exact(&copy["turn"][k])).collect();
        let norm: RBig = q.iter().map(|x| x * x).fold(RBig::ZERO, |a, b| a + b);
        let scale = exact(&copy["scale"]);
        let two = RBig::from(2);
        // v + 2 w (u x v) / n + 2 u x (u x v) / n of each axis
        let cross = |v: &[RBig; 3]| -> [RBig; 3] {
            [&q[2] * &v[2] - &q[3] * &v[1], &q[3] * &v[0] - &q[1] * &v[2], &q[1] * &v[1] - &q[2] * &v[0]]
        };
        let mut turn = Exact::same().turn;
        for (k, mirrored) in [(0, copy["mirror"] == json!(true)), (1, false), (2, false)] {
            let axis: [RBig; 3] = std::array::from_fn(|j| if j == k { RBig::ONE } else { RBig::ZERO });
            let once = cross(&axis);
            let twice = cross(&once);
            for j in 0..3 {
                let x = &axis[j] + (&q[0] * &once[j] + &twice[j]) * &two / &norm;
                turn[j][k] = if mirrored { -(x * &scale) } else { x * &scale };
            }
        }
        Exact { at: std::array::from_fn(|k| exact(&copy["position"][k])), turn }
    }

    fn point(&self, x: &[RBig; 3]) -> [RBig; 3] {
        std::array::from_fn(|j| (0..3).fold(self.at[j].clone(), |sum, k| sum + &self.turn[j][k] * &x[k]))
    }

    fn then(&self, copy: &Exact) -> Exact {
        let turn = std::array::from_fn(|j| {
            std::array::from_fn(|k| (0..3).fold(RBig::ZERO, |sum, i| sum + &self.turn[j][i] * &copy.turn[i][k]))
        });
        Exact { at: self.point(&copy.at), turn }
    }

    /// What's at x out here, in there: the turn's rows and columns are at right angles, all as long
    fn inward(&self, x: &[RBig; 3]) -> [RBig; 3] {
        let square = (0..3).fold(RBig::ZERO, |sum, k| sum + &self.turn[0][k] * &self.turn[0][k]);
        let off: [RBig; 3] = std::array::from_fn(|k| &x[k] - &self.at[k]);
        std::array::from_fn(|k| (0..3).fold(RBig::ZERO, |sum, j| sum + &self.turn[j][k] * &off[j]) / &square)
    }
}

fn floats(x: &[RBig; 3]) -> V3 {
    x.each_ref().map(|x| quotient(x.numerator(), &IBig::from(x.denominator().clone())))
}

/// The pieces at the end of some steps down from home, in fractions
fn exactly(map: &Value, steps: &[usize]) -> Exact {
    let copies = map["kinds"]["branch"]["copies"].as_array().unwrap();
    let copies: Vec<Exact> = copies.iter().map(Exact::of).collect();
    steps.iter().fold(Exact::same(), |piece, &step| piece.then(&copies[step]))
}

fn down(rules: &Rules, steps: &[usize]) -> Address {
    let mut address = Address::home(rules);
    steps.iter().for_each(|&step| address.go_down(rules, step));
    address
}

#[test]
fn a_fork_of_whole_numbers_is_right_to_the_last_bit_a_thousand_generations_down() {
    // Turned by right angles (by quaternions no float holds exactly) and thirds of a turn, at half the size: every
    // place in it is a whole number over a power of two
    let h = 0.5f64.sqrt();
    let map = json!({ "home": "branch", "endless": false, "seed": 1, "kinds": { "branch": {
        "solids": [{ "from": [0, 0, 0], "to": [0, 0, 1], "radii": [0.05, 0.025] }],
        "copies": [
            { "id": "a", "kind": "branch", "position": [0, 0, 1], "turn": [h, h, 0, 0], "scale": 0.5 },
            { "id": "b", "kind": "branch", "position": [0.25, 0, 1], "turn": [0.5, 0.5, -0.5, 0.5], "scale": 0.5 },
            { "id": "c", "kind": "branch", "position": [0, 0.75, 0.5], "turn": [h, 0, 0, -h], "mirror": true,
              "scale": 0.5 },
        ],
    } } });
    // The three in whole numbers: which axis of the copy each axis takes, and its sign, a quarter unit being 1
    let moves: [([i64; 3], [(usize, i64); 3]); 3] = [
        ([0, 0, 4], [(0, 1), (2, -1), (1, 1)]),
        ([1, 0, 4], [(1, -1), (2, -1), (0, 1)]),
        ([0, 3, 2], [(1, 1), (0, 1), (2, 1)]),
    ];
    let rules = Rules::from_settings(&map).unwrap();
    let mut random = Random(1);
    let steps: Vec<usize> = (0..1000).map(|_| random.below(3)).collect();
    // From the deepest piece up: its origin in each above it, in quarter units over 2^generation
    let deepest = down(&rules, &steps);
    let mut origin = [0; 3].map(|_| IBig::ZERO);
    let mut above = deepest.clone();
    for (up, &step) in steps.iter().rev().enumerate() {
        let (at, axes) = &moves[step];
        origin = std::array::from_fn(|k| (IBig::from(at[k]) << (up + 1)) + &origin[axes[k].0] * IBig::from(axes[k].1));
        assert!(above.go_up(&rules));
        // (origin is in quarters over 2^(up + 1) of the piece above's units)
        let (told, _, size) = above.between(&rules, &deepest);
        let bits = up + 1 + 2;
        assert!(told.bits as usize >= bits, "{} bits for {bits}", told.bits);
        for k in 0..3 {
            assert_eq!(told.center[k], &origin[k] << (told.bits as usize - bits), "{} up, axis {k}", up + 1);
        }
        assert_eq!(size, Wide::new(1.0, -(up as i64) - 1));
    }
}

#[test]
fn a_fork_at_any_angles_is_right_to_the_last_bit() {
    let mut random = Random(2);
    let mut map = tree(&NINE, false, 5);
    map["kinds"]["branch"]["copies"][3]["mirror"] = json!(true);
    let rules = Rules::from_settings(&map).unwrap();
    for deep in [1, 2, 5, 20, 60] {
        let shared: Vec<usize> = (0..deep).map(|_| random.below(9)).collect();
        let [a, b] = [0; 2].map(|_| {
            let more = random.below(6);
            shared.iter().copied().chain((0..more).map(|_| random.below(9))).collect::<Vec<usize>>()
        });
        // One from the other by the fractions of both all the way from home
        let (told, turn, size) = down(&rules, &a).between(&rules, &down(&rules, &b));
        let (here, there) = (exactly(&map, &a), exactly(&map, &b));
        let exact = here.inward(&there.at);
        assert_eq!(told.floats(), floats(&exact), "{deep} down, {a:?} and {b:?}");
        // (its turn is a product of floats)
        let ends: M3 = std::array::from_fn(|k| {
            let axis = std::array::from_fn(|j| if j == k { RBig::ONE } else { RBig::ZERO });
            let end = here.inward(&there.point(&axis));
            floats(&std::array::from_fn(|j| &end[j] - &exact[j]))
        });
        for (j, k) in (0..9).map(|n| (n / 3, n % 3)) {
            assert!((ends[k][j] / size.float() - turn[j][k]).abs() < 1e-13, "{deep} down: the turn");
        }
    }
}

#[test]
fn a_thousand_free_generations_come_back_to_their_start() {
    let rules = Rules::from_settings(&tree(&NINE, false, 7)).unwrap();
    let mut random = Random(3);
    let mut steps: Vec<usize> = (0..1000).map(|_| random.below(9)).collect();
    let (deep, home) = (down(&rules, &steps), Address::home(&rules));
    steps[999] = (steps[999] + 1) % 9;
    let beside = down(&rules, &steps);
    // The two at one tip: the same place
    let (at, _, _) = deep.between(&rules, &beside);
    assert!(length(at.floats()) < 1e-25, "{:?}", at.floats());
    // A place there out to home and back
    let unit = deep.piece().size.times(1.0 / 64.0);
    let eye = Point { center: [3, 5, 7].map(|x| IBig::from(x) << 90), bits: 96, unit: Wide::new(1.0, -6) };
    let out = deep.carried(&rules, &eye, &home, unit);
    assert!(out.center.iter().any(|x| x.bit_len() > 1400));
    let back = home.carried(&rules, &out, &deep, unit);
    for k in 0..3 {
        let off = (&back.center[k] - (&eye.center[k] << (back.bits - 96) as usize)).unsigned_abs();
        assert!(off.bit_len() < 14, "{} bits off of {}", off.bit_len(), back.bits);
    }
}

/// Some piece a trip goes to from another: up, down or to one side
fn trip(rules: &Rules, address: &mut Address, random: &mut Random) {
    let down = random.float() < 0.5;
    if down || !address.go_up(rules) {
        address.go_down(rules, random.below(address.piece().kind(rules).spots.len()));
    }
}

#[test]
fn ten_thousand_trips_leave_every_piece_as_it_was() {
    for seed in seeds(11) {
        let mut random = Random(seed);
        for endless in [false, true] {
            let rules = jumble(&mut random, endless);
            let mut address = Address::home(&rules);
            let mut seen: std::collections::HashMap<String, (Address, Vec<(Point, M3, Wide)>)> = Default::default();
            // (its neighbors: what holds it, the others in that, its own copies)
            let neighbors = |address: &Address| -> Vec<(Point, M3, Wide)> {
                let mut near = Vec::new();
                let mut above = address.clone();
                for address in if above.go_up(&rules) { vec![address, &above] } else { vec![address] } {
                    for which in 0..address.piece().kind(&rules).spots.len() {
                        let mut other = address.clone();
                        other.go_down(&rules, which);
                        near.push(address.between(&rules, &other));
                    }
                }
                near.push(address.between(&rules, &above));
                near
            };
            let (mut back, mut most) = (0, (0, 0));
            for _ in 0..10_000 {
                trip(&rules, &mut address, &mut random);
                let steps = address.steps();
                most = (most.0.max(steps.0), most.1.max(steps.1));
                let state = address.state(&rules);
                if let Some((before, near)) = seen.get(&state.to_string()) {
                    back += 1;
                    assert_eq!(*before, address);
                    if back % 40 == 0 {
                        let now = neighbors(&Address::from_state(&rules, &state).unwrap());
                        for (a, b) in near.iter().zip(&now) {
                            assert_eq!((&a.0.center, a.0.bits, a.1, a.2), (&b.0.center, b.0.bits, b.1, b.2));
                        }
                    }
                } else if seen.len() < 2000 {
                    // (and a cold start there is the same piece)
                    assert_eq!(Address::from_state(&rules, &state).unwrap(), address);
                    seen.insert(state.to_string(), (address.clone(), neighbors(&address)));
                }
            }
            assert!(back > 1000 && most.1 > 5, "{back} times back, {most:?} at the most");
        }
    }
}

#[test]
fn the_climb_is_the_seeds_whatever_order_the_file_has_its_copies_in() {
    let map = tree(&NINE, true, 13);
    let mut turned_round = map.clone();
    turned_round["kinds"]["branch"]["copies"].as_array_mut().unwrap().reverse();
    let mut other_seed = map.clone();
    other_seed["seed"] = json!(14);
    let mut picks = [0; 9];
    let climb = |map: &Value| -> Vec<V3> {
        let rules = Rules::from_settings(map).unwrap();
        let (home, mut above) = (Address::home(&rules), Address::home(&rules));
        let up = (0..400).map(|_| {
            above.go_up(&rules);
            above.between(&rules, &home).0.floats()
        });
        up.collect()
    };
    let (one, other) = (climb(&map), climb(&turned_round));
    assert_eq!(one, other);
    assert_ne!(one, climb(&other_seed));
    // As often in each copy as that has of the map's endless branches: its scale to the power of the map's dimension
    let rules = Rules::from_settings(&map).unwrap();
    let mut above = Address::home(&rules);
    let mut last = above.piece().size;
    for _ in 0..4000 {
        above.go_up(&rules);
        let scale = last.over(above.piece().size).float();
        picks[(0..9).min_by(|&a, &b| (NINE[a] - scale).abs().total_cmp(&(NINE[b] - scale).abs())).unwrap()] += 1;
        last = above.piece().size;
    }
    let (mut low, mut high) = (0.0f64, 3.0);
    for _ in 0..60 {
        let middle = 0.5 * (low + high);
        if NINE.iter().map(|s| s.powf(middle)).sum::<f64>() > 1.0 { low = middle } else { high = middle }
    }
    for (scale, picked) in NINE.iter().zip(picks) {
        let share = scale.powf(low);
        let off = (picked as f64 - 4000.0 * share) / (4000.0 * share * (1.0 - share)).sqrt();
        assert!(off.abs() < 4.0, "{picked} of 4000 at {scale}, {:.0} due", 4000.0 * share);
    }
}

/// How far a point in a piece is from one of its solids, in whole numbers and by another way than the engine's: the
/// ball along the middle line it's nearest to, found by halving (a disk's line: from its middle out toward the point)
fn away_exactly(solid: &Solid, at: &Point) -> f64 {
    let bits = at.bits as usize;
    let fixed = |x: f64| {
        let x = float_rational(x).unwrap();
        (x.numerator() << bits) / IBig::from(x.denominator().clone())
    };
    let mut axis: [IBig; 3] = std::array::from_fn(|k| fixed(solid.to[k]) - fixed(solid.from[k]));
    let mut narrower = fixed(solid.radii[0]) - fixed(solid.radii[1]);
    let from: [IBig; 3] = std::array::from_fn(|k| &at.center[k] - fixed(solid.from[k]));
    if let Form::Block(half) = solid.form {
        // (out of it by so much each way; in it, as far as its nearest side)
        let past: [IBig; 3] = std::array::from_fn(|k| IBig::from(from[k].clone().unsigned_abs()) - fixed(half[k]));
        let square = past.iter().filter(|x| **x > IBig::ZERO).map(|x| x * x).sum::<IBig>();
        let deep = past.into_iter().max().unwrap();
        let far = if deep > IBig::ZERO { IBig::from(square.unsigned_abs().sqrt()) } else { deep };
        return at.unit.under(&far, at.bits);
    }
    if let Some(bend) = &solid.bend {
        return at.unit.under(&bend_exactly(bend, &at.center, bits, fixed), at.bits);
    }
    let mut first = fixed(solid.radii[0]);
    if solid.form == Form::Disk {
        let product = |a: &[IBig; 3], b: &[IBig; 3]| (0..3).map(|k| &a[k] * &b[k]).sum::<IBig>();
        let across = solid.axis.map(fixed);
        let (up, long) = (product(&from, &across), product(&across, &across));
        let aside: [IBig; 3] = std::array::from_fn(|k| &from[k] - &up * &across[k] / &long);
        let far = IBig::from(product(&aside, &aside).unsigned_abs().sqrt()).max(IBig::ONE);
        axis = aside.map(|x| x * &narrower / &far);
        (first, narrower) = (fixed(solid.radii[1]), IBig::ZERO);
    }
    // At a share of the way (in fixed point): how far off its middle, and whether the ball's nearer further on
    let ball = |share: &IBig| {
        let off: [IBig; 3] = std::array::from_fn(|k| &from[k] - ((&axis[k] * share) >> bits));
        let square = off.iter().map(|x| x * x).sum::<IBig>();
        let far = IBig::from(square.unsigned_abs().sqrt());
        let toward = (0..3).map(|k| &off[k] * &axis[k]).sum::<IBig>();
        // (its slope along the way: -off . axis / far + narrower)
        let nearer_on = toward > &narrower * &far;
        (far, nearer_on)
    };
    let (mut low, mut high) = (IBig::ZERO, IBig::ONE << bits);
    while &high - &low > IBig::ONE {
        let middle = (&low + &high) >> 1;
        if ball(&middle).1 { low = middle } else { high = middle }
    }
    let radius = first - ((&narrower * &low) >> bits);
    at.unit.under(&(ball(&low).0 - radius), at.bits)
}

/// The same for a bend: of the balls along its arc, each where the angle between two before it is halved
fn bend_exactly(bend: &Bend, x: &[IBig; 3], bits: usize, fixed: impl Fn(f64) -> IBig) -> IBig {
    type Way = [IBig; 2];
    let product = |a: &[IBig; 3], b: &[IBig; 3]| (0..3).map(|k| &a[k] * &b[k]).sum::<IBig>();
    let size = |square: IBig| IBig::from(square.unsigned_abs().sqrt());
    let unit = |v: [IBig; 3]| {
        let long = size(product(&v, &v));
        v.map(|x| (x << bits) / &long)
    };
    // The circle's axes, and the point by them
    let middle = bend.middle.map(&fixed);
    let from = bend.from.map(&fixed);
    let start: [IBig; 3] = std::array::from_fn(|k| &from[k] - &middle[k]);
    let circle = size(product(&start, &start));
    let start = unit(start);
    let axis = bend.across.map(&fixed);
    let on = product(&axis, &start) >> bits;
    let axis = unit(std::array::from_fn(|k| &axis[k] - ((&on * &start[k]) >> bits)));
    let ahead: [IBig; 3] = std::array::from_fn(|k| {
        let (i, j) = ((k + 1) % 3, (k + 2) % 3);
        (&axis[i] * &start[j] - &axis[j] * &start[i]) >> bits
    });
    let x: [IBig; 3] = std::array::from_fn(|k| &x[k] - &middle[k]);
    let [a, b, high] = [&start, &ahead, &axis].map(|way| product(&x, way) >> bits);
    let one = IBig::ONE << bits;
    let [first, last] = bend.radii.map(&fixed);
    let off = |(share, way): &(IBig, Way)| {
        let (out, up) = (&a - ((&circle * &way[0]) >> bits), &b - ((&circle * &way[1]) >> bits));
        size(&out * &out + &up * &up + &high * &high) - &first - (((&last - &first) * share) >> bits)
    };
    let long = |way: Way| {
        let long = size(&way[0] * &way[0] + &way[1] * &way[1]);
        way.map(|x| (x << bits) / &long)
    };
    let between = |a: &(IBig, Way), b: &(IBig, Way)| ((&a.0 + &b.0) >> 1, long([&a.1[0] + &b.1[0], &a.1[1] + &b.1[1]]));
    // Some places along it (the angle from its start to its end may be over half a circle)
    let end = if bend.ring { [one.clone(), IBig::ZERO] } else { long(bend.end.map(&fixed)) };
    let turned = |way: &Way| [-&way[1], way[0].clone()];
    let (begin, end) = ((IBig::ZERO, [one.clone(), IBig::ZERO]), (one.clone(), end));
    let half = if bend.ring { [-&one, IBig::ZERO] } else { between(&begin, &end).1 };
    let half = if !bend.ring && bend.turn > std::f64::consts::PI { half.map(|x| -x) } else { half };
    let mut places = vec![begin, (&one >> 1usize, half), end];
    if bend.ring {
        let quarter = turned(&places[0].1);
        places.insert(1, (&one >> 2usize, quarter.clone()));
        places.insert(3, ((&one * 3) >> 2usize, quarter.map(|x| -x)));
    }
    for _ in 0..6 {
        let more: Vec<_> = places.windows(2).map(|two| between(&two[0], &two[1])).collect();
        places = places
            .iter()
            .cloned()
            .zip(more.into_iter().map(Some).chain([None]))
            .flat_map(|(a, b)| [Some(a), b])
            .flatten()
            .collect();
    }
    // Round the nearest of them, closer and closer: how far off it is changes by the square of how near that is
    let nearest = (0..places.len()).min_by_key(|&k| off(&places[k])).unwrap();
    let last = places.len() - 1;
    let about = |k: usize| if bend.ring { k % last } else { k.min(last) };
    let mut three = [about((nearest + last - 1) * (bend.ring || nearest > 0) as usize), nearest, about(nearest + 1)];
    if !bend.ring {
        three[0] = nearest.saturating_sub(1);
    }
    let mut three = three.map(|k| places[k].clone());
    let mut best = off(&three[1]);
    for _ in 0..bits / 2 + 16 {
        let sides = [between(&three[0], &three[1]), between(&three[1], &three[2])];
        let [low, high] = sides.each_ref().map(&off);
        if low < best && low <= high {
            three = [three[0].clone(), sides[0].clone(), three[1].clone()];
            best = low;
        } else if high < best {
            three = [three[1].clone(), sides[1].clone(), three[2].clone()];
            best = high;
        } else {
            three = [sides[0].clone(), three[1].clone(), sides[1].clone()];
        }
    }
    best
}

/// A thing met when every piece is looked at: a solid of a piece at a place of the home piece's, or the ball of one
/// that's too small to be opened
enum Thing<'a> {
    Solid(&'a Solid, V3, M3, f64),
    Ball(V3, f64),
}

/// Every piece of a map with a top, opened down to those no bigger than finest, nothing left out
fn every<'a>(rules: &'a Rules, finest: f64) -> Vec<Thing<'a>> {
    fn open<'a>(rules: &'a Rules, address: &mut Address, at: V3, finest: f64, all: &mut Vec<Thing<'a>>) {
        let (kind, turn, size) = (address.piece().kind(rules), address.piece().turn, address.piece().size.float());
        if kind.radius * size <= finest {
            all.push(Thing::Ball(along(at, turned(&turn, kind.center), size), kind.radius * size));
            return;
        }
        all.extend(kind.solids.iter().map(|solid| Thing::Solid(solid, at, turn, size)));
        for (which, spot) in kind.spots.iter().enumerate() {
            address.go_down(rules, which);
            open(rules, address, along(at, turned(&turn, spot.at), size), finest, all);
            address.go_up(rules);
        }
    }
    let mut all = Vec::new();
    open(rules, &mut Address::home(rules), [0.0; 3], finest, &mut all);
    all
}

fn back(m: &M3, v: V3) -> V3 {
    std::array::from_fn(|k| (0..3).map(|j| m[j][k] * v[j]).sum())
}

/// How far the nearest of them all is, from out of it or in it
fn nearest(all: &[Thing], p: V3) -> f64 {
    let away = |thing: &Thing| match thing {
        Thing::Solid(solid, at, turn, size) => solid.away(back(turn, less(p, *at)).map(|x| x / size)).0.abs() * size,
        Thing::Ball(at, radius) => (length(less(p, *at)) - radius).max(0.0),
    };
    all.iter().map(away).fold(f64::INFINITY, f64::min)
}

/// How far along a line it first comes within so far of any of them, by steps no longer than it's clear
fn first(all: &[Thing], a: V3, way: V3, far: f64, within: impl Fn(f64) -> f64) -> Option<f64> {
    let mut t = 0.0;
    for _ in 0..100_000 {
        let clear = nearest(all, along(a, way, t)) - within(t);
        if clear <= 1e-8 * within(t) + 1e-13 {
            return Some(t);
        }
        // (the most it may be off grows with t at a pixel's rate, which a step allows for)
        t += 0.999 * clear;
        if t > far {
            return None;
        }
    }
    panic!("stalled at {t} of {far}");
}

/// The map's origin at a point of the home piece, a map unit so many of its own
fn flown(rules: &Arc<Rules>, center: V3, unit: f64) -> Flown {
    let center = center.map(|x| format!("{x:.40}"));
    let place = Place::new(rules, center.each_ref().map(|x| x.as_str()), unit).unwrap();
    Flown::new(rules.clone(), place)
}

#[test]
fn the_search_finds_what_looking_at_everything_does() {
    for seed in seeds(21) {
        let mut random = Random(seed);
        for map in 0..6 {
            let rules = Arc::new(jumble(&mut random, false));
            let whole = &rules.kinds[rules.home];
            let finest = whole.radius * 0.02;
            let all = every(&rules, finest);
            for _ in 0..60 {
                let p = along(whole.center, random.way(), whole.radius * 1.5 * random.float());
                // (any place and any size of map unit about it)
                let unit = 10f64.powf(random.between(-3.0, 1.0));
                let origin = along(p, random.way(), unit * random.float());
                let eye = less(p, origin).map(|x| x / unit);
                let map_of = flown(&rules, origin, unit);
                let exact = nearest(&all, p) / unit;
                let finest = finest / unit;
                let step = map_of.step(eye, finest);
                let slack = 1e-9 * (exact.abs() + finest);
                let where_ = format!("seed {seed}, map {map}, {p:?} by {unit}: {exact} away");
                assert!(step <= exact + slack, "{where_}, a step of {step}");
                assert!(step >= 0.98 * exact - slack, "{where_}, a step of only {step}");
                match map_of.measure(eye, finest) {
                    None => assert!(exact <= slack, "{where_}, told as on it"),
                    Some((far, way)) => {
                        assert!(far >= exact - slack && far <= 1.021 * exact + slack, "{where_}, measured {far}");
                        assert!((length(way) - 1.0).abs() < 1e-9);
                        let there = nearest(&all, along(p, way, far * unit)) / unit;
                        assert!(there.abs() <= 0.021 * exact + slack, "{where_}: {there} off at the end of the way");
                    }
                }
                assert_eq!(map_of.limited(), 0);
            }
        }
    }
}

#[test]
fn a_move_and_a_ray_meet_what_looking_at_everything_says() {
    let (mut met, mut missed) = (0, 0);
    for seed in seeds(31) {
        let mut random = Random(seed);
        for map in 0..4 {
            let rules = Arc::new(jumble(&mut random, false));
            let whole = &rules.kinds[rules.home];
            let finest = whole.radius * 0.03;
            let all = every(&rules, finest);
            for _ in 0..40 {
                let p = along(whole.center, random.way(), whole.radius * 1.5 * random.float());
                if nearest(&all, p) < 1e-3 * finest {
                    continue;
                }
                let way = less(along(whole.center, random.way(), whole.radius * random.float()), p);
                let (far, way) = (random.between(0.1, 2.0) * length(way), way.map(|x| x / length(way)));
                let map_of = flown(&rules, p, 1.0);
                let first_off = map_of.step([0.0; 3], finest);
                let exact = first(&all, p, way, far, |_| 1e-3 * first_off);
                let told = map_of.crossing([0.0; 3], way.map(|x| x * far), finest);
                let where_ = format!("seed {seed}, map {map}, {p:?} toward {way:?}, {far} long");
                match (told, exact) {
                    (Some((t, left)), Some(exact)) => {
                        assert!((t + left - far).abs() < 1e-9 * far);
                        // (where it grazes, how near is what counts)
                        let off = nearest(&all, along(p, way, t)) - 1e-3 * first_off;
                        assert!(t <= exact + 1e-6 * far && off < 1e-6 * far, "{where_}: {t}, not {exact}");
                        assert!(t > exact - 0.02 * far || off < 1e-9 * far, "{where_}: {t}, not {exact}");
                        met += 1;
                    }
                    (None, None) => missed += 1,
                    // (or only just by its end, or by a hair)
                    (told, exact) => {
                        let nearest = (0..=20_000).map(|k| nearest(&all, along(p, way, far * k as f64 / 2e4)));
                        let nearest = nearest.fold(f64::INFINITY, f64::min) - 1e-3 * first_off;
                        assert!(nearest.abs() < 1e-4 * far, "{where_}: {told:?}, not {exact:?} ({nearest:e})");
                    }
                }
                // A ray, told as fine as a pixel sees
                let pixel = 0.05;
                let Some(t) = map_of.meets([0.0; 3], way, pixel, far) else { continue };
                let there = nearest(&all, along(p, way, t));
                assert!(there <= 2.6 * pixel * t + 2.0 * finest, "{where_}: a ray at {t}, {there} off");
            }
        }
    }
    assert!(met > 5 && missed > 5, "{met} met, {missed} missed");
}

/// A flight at a piece so many steps up and down by any of its copies, some ten map units big, the eye (the map's
/// origin) about its ball
fn perch(rules: &Arc<Rules>, up: usize, down: usize, random: &mut Random) -> Flown {
    let mut address = Address::home(rules);
    for _ in 0..up {
        address.go_up(rules);
    }
    for _ in 0..down {
        address.go_down(rules, random.below(address.piece().kind(rules).spots.len()));
    }
    let kind = address.piece().kind(rules);
    let eye = along(kind.center, random.way(), kind.radius * random.between(0.2, 1.3));
    let bits = 90 + ((-address.piece().size.log2()).max(0.0) as i64);
    let state = json!({
        "piece": address.state(rules), "bits": bits, "unit": "0.5",
        "exponent": (address.piece().size.log2() + kind.radius.log2()) as i64 - 3,
        "center": eye.map(|x| format!("{:x}", IBig::from((x * 2f64.powi(60)) as i64) << (bits - 60) as usize)),
    });
    Flown::new(rules.clone(), Place::from_state(rules, &state).unwrap())
}

/// The nearest solid by every piece whose ball comes nearer than what's been found, from as far up as the map's looked
/// at (so many over the lowest the home piece is in whose ball p is in), places and distances all in whole numbers
fn nearest_exactly(rules: &Rules, place: &Place, p: V3) -> f64 {
    let mut top = Address::home(rules);
    let out = |top: &Address| {
        let kind = top.piece().kind(rules);
        length(less(place.held_by(rules, top.clone()).point(p).floats(), kind.center)) > kind.radius
    };
    while out(&top) && top.go_up(rules) {}
    for _ in 0..rules.look_up.unwrap_or(0) {
        top.go_up(rules);
    }
    let mut best = f64::INFINITY;
    let mut due = vec![(place.held_by(rules, top.clone()).point(p), top)];
    while let Some((at, address)) = due.pop() {
        let kind = address.piece().kind(rules);
        let units = |x: f64| Wide::new(x, 0).over(at.unit).float();
        // (either less what floats are off by, about the piece's own size; one past a float's range is never the nearest)
        let off = 1e-14 * kind.radius;
        let away = length(less(at.floats(), kind.center)) - kind.radius;
        if units(away - off) >= best {
            continue;
        }
        let away = units(away);
        if best.is_finite() && units(kind.radius) < 1e-3 * best {
            best = best.min(away.max(0.0));
            continue;
        }
        for solid in &kind.solids {
            if units(solid.away(at.floats()).0.abs() - off) < best {
                best = best.min(away_exactly(solid, &at).abs());
            }
        }
        // (the nearest copies last, to be the first out)
        let mut copies: Vec<(f64, usize)> = kind
            .spots
            .iter()
            .enumerate()
            .map(|(which, spot)| {
                let ball =
                    spot.balls.iter().map(|b| length(less(at.floats(), b.0)) - b.1).fold(f64::INFINITY, f64::min);
                (ball, which)
            })
            .collect();
        copies.sort_by(|a, b| b.0.total_cmp(&a.0));
        for (_, which) in copies {
            let mut copy = address.clone();
            copy.go_down(rules, which);
            due.push((kind.spots[which].inward(&at, place.unit().over(copy.piece().size)), copy));
        }
    }
    best
}

#[test]
fn deep_down_and_far_up_the_nearest_is_what_whole_numbers_say() {
    for seed in seeds(41) {
        let mut random = Random(seed);
        let mut told = 0;
        for (up, down) in [(0, 3), (0, 12), (0, 50), (2, 4), (9, 3), (12, 20), (30, 0), (0, 900), (900, 3)] {
            // (a tree's branches don't grow through each other: past the smallest float, and up past the biggest)
            let sparse = up.max(down) > 100;
            let map = tree(&[0.5, 0.4, 0.3], up > 0, seed);
            let rules = if sparse { Rules::from_settings(&map).unwrap() } else { jumble(&mut random, up > 0) };
            let rules = Arc::new(rules);
            let mut flown = perch(&rules, up, down, &mut random);
            // (from there by a few moves, so that what's asked isn't always about the eye it was found for)
            let mut p = [0.0; 3];
            for _ in 0..if sparse { 2 } else { 4 } {
                let exact = nearest_exactly(&rules, flown.place(), p);
                let step = flown.step(p, 1e-9);
                let where_ = format!("seed {seed}, {up} up and {down} down");
                assert!(step <= exact * (1.0 + 1e-9), "{where_}: {step}, not {exact}");
                assert!(step >= 0.98 * exact, "{where_}: only {step}, not {exact}");
                let Some((far, way)) = flown.measure(p, 1e-9) else { break };
                assert!(far >= exact * (1.0 - 1e-9) && far <= 1.021 * exact, "{where_}: measured {far}, not {exact}");
                told += 1;
                p = along(p, way, far * random.between(-0.5, 0.99));
                if random.float() < 0.4 {
                    flown.rescale(2f64.powi(random.below(12) as i32 - 3), p);
                    p = [0.0; 3];
                }
                flown.hold(p);
            }
        }
        assert!(told > 20, "seed {seed}: {told} places");
    }
}

/// Dived at one solid from beside each part of it, loop by loop, till its size is past any float and on: how far its
/// wall is and which way, by whole numbers; a move and a ray meet it there, and what's drawn is as far from any eye
/// close by
#[test]
fn a_wall_is_where_it_is_however_deep() {
    let cone = |from: V3, to: V3, radii: [f64; 2]| json!({ "from": from, "to": to, "radii": radii });
    let solids = [
        ("branch", cone([0.0; 3], [0.1, 0.2, 1.0], [0.1, 0.06])),
        ("ball", cone([0.1; 3], [0.1; 3], [0.3, 0.3])),
        ("thorn", cone([0.0; 3], [0.0, 0.1, 0.8], [0.1, 0.0])),
        ("leaf", json!({ "disk": [0.1, 0.0, 0.0], "axis": [0.3, 0.1, 1.0], "radii": [0.5, 0.02] })),
        ("ground", json!({ "disk": [0.0, 0.0, -20.0], "axis": [0.0, 0.0, 1.0], "radii": [4000.0, 20.0] })),
        ("tower", json!({ "box": [0.1, 0.0, 0.3], "half": [0.2, 0.15, 0.6] })),
        (
            "horn",
            json!({ "bend": [0.1, 0.0, 0.2], "axis": [0.0, 0.3, 1.0], "from": [0.9, 0.0, 0.2], "degrees": 130, "radii": [0.2, 0.05] }),
        ),
        (
            "hook",
            json!({ "bend": [0.0, 0.0, 0.0], "axis": [0.0, 1.0, 0.0], "from": [0.5, 0.0, 0.1], "degrees": 250, "radii": [0.01, 0.15] }),
        ),
        (
            "ring",
            json!({ "bend": [0.1, 0.2, 0.0], "axis": [1.0, 0.0, 0.0], "from": [0.1, 0.7, 0.0], "degrees": 360, "radii": [0.1, 0.1] }),
        ),
    ];
    for (name, solid) in solids {
        let map = json!({ "kinds": { "one": { "solids": [solid] } }, "home": "one", "endless": false, "seed": 1 });
        let rules = Arc::new(Rules::from_settings(&map).unwrap());
        let mut random = Random(271);
        for dive in 0..8 {
            // (some ways off its ends, its sides, its faces and its edge alike)
            let kind = &rules.kinds[rules.home];
            let one = &kind.solids[0];
            let wide = if matches!(one.form, Form::Cone | Form::Bend(_)) { 0.3 } else { one.radii[0] };
            let out = [random.way(), [random.way(), one.axis][dive % 2]].map(|v| v.map(|x| x * wide * random.float()));
            let from = [one.from, one.to][dive / 4];
            let mut flown = flown(&rules, along(along(from, out[0], 1.0), out[1], 1.0), 1.0);
            if flown.inside([0.0; 3]).is_some() && dive % 3 > 0 {
                continue;
            }
            for step in 0..170 {
                let where_ = format!("{name}, dive {dive}, {} halvings down", 8 * step);
                // (whole numbers of so many digits take their time)
                if step > 13 && step % 13 > 0 && !(126..136).contains(&step) {
                    let (told, way) = flown.measure([0.0; 3], 0.0).expect(&where_);
                    flown.rescale(256.0, way.map(|x| x * told * (1.0 - 1.0 / 256.0)));
                    flown.hold([0.0; 3]);
                    continue;
                }
                let far = away_exactly(one, &flown.place().point([0.0; 3])).abs();
                let Some((told, way)) = flown.measure([0.0; 3], 0.0) else { panic!("{where_}: not told, {far} off") };
                assert!((told / far - 1.0).abs() < 1e-9, "{where_}: {told} off, not {far}");
                assert!((length(way) - 1.0).abs() < 1e-9, "{where_}: {way:?}");
                let (met, left) = flown.crossing([0.0; 3], way.map(|x| 2.0 * far * x), 0.0).expect(&where_);
                assert!((met / left - 1.0).abs() < 0.01, "{where_}: met after {met} of {}", 2.0 * far);
                if step > 3 {
                    let ask = Ask {
                        place: flown.place().clone(),
                        eye: [0.0; 3],
                        reach: 1e3 * far,
                        thin: 1e-3,
                        least: 0.0,
                        most: MOST,
                    };
                    let picked = pick(&rules, &ask).solids;
                    // (and a bend's two ends)
                    assert!(picked.len() == 1 || one.bend.is_some() && picked.len() <= 3, "{where_}: drawn");
                    // (as a GPU is told it, in float32)
                    let short = |x: f64| x as f32 as f64;
                    let shown = Shown {
                        out: picked[0].out.map(short),
                        axis: picked[0].axis.map(short),
                        away: short(picked[0].away),
                        curve: short(picked[0].curve),
                        sine: short(picked[0].sine),
                        along: picked[0].along.map(short),
                        radii: picked[0].radii.map(short),
                        form: match picked[0].form {
                            Form::Block(half) => Form::Block(half.map(short)),
                            Form::Bend(round) => Form::Bend(round.map(short)),
                            form => form,
                        },
                        ..picked[0]
                    };
                    for _ in 0..2 {
                        let by = random.way().map(|x| x * 0.9 * far);
                        let shown = shown.moved(by).distance().abs();
                        let exact = away_exactly(one, &flown.place().point(by)).abs();
                        assert!((shown - exact).abs() < 1e-3 * far, "{where_}: drawn {shown} off, not {exact}");
                    }
                }
                flown.rescale(256.0, way.map(|x| x * told * (1.0 - 1.0 / 256.0)));
                flown.hold([0.0; 3]);
            }
            assert_eq!(flown.limited(), 0);
        }
    }
}

/// Low over a horn a million times as thick and more a level ray came to nothing in all its steps, and was told to have
/// met it: a click on the sky selected the map (2 January 2027)
#[test]
fn a_ray_low_over_a_big_horn_meets_it_only_where_it_is() {
    let horn = |degrees: f64, radii: [f64; 2]| json!({ "bend": [0, 0, 0], "axis": [0, 0, 1], "from": [1, 0, 0], "degrees": degrees, "radii": radii });
    let (mut met, mut passed) = (0, 0);
    for solid in [horn(188.0, [0.3, 0.2]), horn(360.0, [0.25; 2]), horn(330.0, [0.05, 0.1]), horn(98.0, [0.4, 0.01])] {
        let map = json!({ "kinds": { "one": { "solids": [solid] } }, "home": "one", "endless": false, "seed": 1 });
        let rules = Arc::new(Rules::from_settings(&map).unwrap());
        let mut random = Random(61);
        for start in 0..24 {
            // (from right over the horn too, where it's flat along the circle)
            let from = if start == 0 { [0.8, 0.6, 1.0] } else { random.way() };
            let mut flown = flown(&rules, from, 1.0);
            if flown.inside([0.0; 3]).is_some() {
                continue;
            }
            for halved in (0..39).step_by(3) {
                let (off, down) = flown.measure([0.0; 3], 0.0).unwrap();
                let up = down.map(|x| -x);
                if halved > 8 {
                    for slope in [0.0, 0.0, 1e-5, -1e-5, 1e-2, -1e-2, 0.3] {
                        let side = if start == 0 { [-0.6, 0.8, 0.0] } else { random.way() };
                        let level = along(side, up, -(0..3).map(|k| side[k] * up[k]).sum::<f64>());
                        let way = along(level.map(|x| x / length(level)), up, slope);
                        let way = way.map(|x| x / length(way));
                        // (as far as twice the circle)
                        let far = 2.0 / flown.place().unit().float();
                        let at = |t: f64| flown.measure(way.map(|x| x * t), 0.0).unwrap().0;
                        let ray = flown.meets([0.0; 3], way, 0.0, far);
                        let step = flown.crossing([0.0; 3], way.map(|x| x * far), 0.0).map(|(t, _)| t);
                        let where_ = format!("{halved} times halved, slope {slope}: {ray:?}, {step:?} of {far}");
                        let end = ray.unwrap_or(far);
                        // (nowhere in it before that, by as near as floats tell it, and at it there)
                        for k in 0..60 {
                            let t = end * (1.0 - 1e-9) * 0.7f64.powi(k);
                            assert!(at(t) > -1e-12 * far, "{where_}: {} in it at {t}", -at(t));
                        }
                        match ray {
                            Some(t) => {
                                assert!(at(t).abs() < 1e-9 * (t + off), "{where_}: {} off where it meets it", at(t));
                                assert!(step.is_some_and(|step| step <= t * (1.0 + 1e-9)), "{where_}: a move goes on");
                                met += 1;
                            }
                            None => passed += 1,
                        }
                    }
                }
                flown.rescale(8.0, down.map(|x| 0.875 * off * x));
                flown.hold([0.0; 3]);
            }
        }
    }
    assert!(met > 500 && passed > 1000, "{met} met it, {passed} passed");
}

/// Each ball at a lone horn's ends is told to an eye in it with what of it is in the horn: that half is no wall
#[test]
fn from_in_a_horn_its_ends_are_told_by_where_it_goes_on() {
    let mut ends = 0;
    for seed in seeds(67) {
        let mut random = Random(seed);
        for _ in 0..60 {
            let solid = bend(&mut random);
            let map = json!({ "kinds": { "one": { "solids": [solid] } }, "home": "one", "endless": false, "seed": 1 });
            let rules = Arc::new(Rules::from_settings(&map).unwrap());
            let horn = rules.kinds[rules.home].solids[0].bend.clone().unwrap();
            let turn = horn.turn * random.float();
            let thick = horn.radii[0] + horn.thicker * turn;
            let eye = along(horn.at(turn), random.way(), 0.95 * thick * random.float());
            let flown = flown(&rules, eye, 1.0);
            let place = flown.place().clone();
            let picked = pick(&rules, &Ask { place, eye: [0.0; 3], reach: 50.0, thin: 1e-3, least: 1e-3, most: MOST });
            let told: Vec<&Shown> = picked.solids.iter().filter(|shown| shown.is_end()).collect();
            assert_eq!(told.len(), if horn.ring { 0 } else { 2 }, "seed {seed}, {solid}");
            for (shown, (center, radius)) in told.into_iter().zip(horn.ends()) {
                ends += 1;
                let far = length(less(eye, center)) - radius;
                assert!((shown.distance() - far).abs() < 1e-9, "{} off, not {far}", shown.distance());
                assert!(length(less(middle(shown, 0), less(center, eye))) < 1e-9, "seed {seed}, {solid}");
                // (the shader's: what faces more along the axis than the side does is in the horn)
                for _ in 0..20 {
                    let way = random.way();
                    let covered = (0..3).map(|k| way[k] * shown.axis[k]).sum::<f64>() - shown.sine;
                    let skin = along(center, way, radius);
                    let beside = (0..=400).map(|k| horn.turn * k as f64 / 400.0);
                    let within =
                        beside.map(|turn| length(less(skin, horn.at(turn))) - horn.radii[0] - horn.thicker * turn);
                    let within = within.fold(f64::INFINITY, f64::min);
                    if covered > 0.1 {
                        assert!(within < 0.0, "seed {seed}, {solid}: {covered} covered, {within} off");
                    } else if covered < -0.05 && horn.turn < 3.0 {
                        assert!(within > -1e-9, "seed {seed}, {solid}: {covered} covered, {within} off");
                    }
                }
            }
        }
    }
    assert!(ends > 50, "{ends}");
}

#[test]
fn a_ray_and_a_move_from_beside_a_whole_tree_meet_its_far_side() {
    // Of a map with a top, all of it found about an eye beside it, but not reaching past it from where the drone's
    // flown since
    let (mut met, mut missed, mut last) = (0, 0, 0);
    for seed in seeds(83) {
        let mut random = Random(seed);
        for map in 0..12 {
            let rules = Arc::new(jumble(&mut random, false));
            let whole = &rules.kinds[rules.home];
            let finest = whole.radius * 0.03;
            let all = every(&rules, finest);
            for _ in 0..40 {
                let p = along(whole.center, random.way(), whole.radius * random.between(0.5, 1.5));
                let off = nearest(&all, p);
                if off < 0.1 * whole.radius {
                    continue;
                }
                // (at a place on the other side)
                let to = along(whole.center, less(whole.center, p), random.between(0.3, 0.9));
                let way = less(along(to, random.way(), 0.4 * whole.radius * random.float()), p);
                let (far, way) = (3.0 * whole.radius, way.map(|x| x / length(way)));
                let map_of = flown(&rules, p, 1.0);
                map_of.step(less(along(whole.center, random.way(), whole.radius * random.float()), p), finest);
                let first_off = map_of.step([0.0; 3], finest);
                let exact = first(&all, p, way, far, |_| 1e-3 * first_off);
                let told = map_of.crossing([0.0; 3], way.map(|x| x * far), finest).map(|(t, _)| t);
                let ray = map_of.meets([0.0; 3], way, 0.05, far);
                let where_ = format!("seed {seed}, map {map}, {p:?} toward {way:?}");
                let Some(exact) = exact else {
                    missed += 1;
                    continue;
                };
                met += 1;
                last += (exact > whole.radius) as i32;
                // (where it grazes, how near is what counts)
                let near = |t: Option<f64>, by: f64| t.is_some_and(|t| t <= exact + 1e-6 * far && t > exact - by * far);
                let grazes = |t: Option<f64>| t.is_none_or(|t| nearest(&all, along(p, way, t)) < 1e-4 * far);
                assert!(near(told, 0.02) || told.is_some() && grazes(told), "{where_}: {told:?}, not {exact}");
                // (what's thinner than a pixel from here isn't there for a ray)
                let thick = |thing: &Thing| match thing {
                    Thing::Solid(solid, _, _, size) => {
                        2.0 * solid.wide() * size >= 0.05 * nearest(std::slice::from_ref(thing), p)
                    }
                    Thing::Ball(..) => false,
                };
                let seen: Vec<Thing> = every(&rules, finest).into_iter().filter(thick).collect();
                if let Some(exact) = first(&seen, p, way, far, |_| 1e-3 * first_off) {
                    assert!(ray.is_some_and(|t| t <= exact + 1e-6 * far), "{where_}: a ray at {ray:?}, not {exact}");
                }
            }
        }
    }
    assert!(met > 50 && missed > 20 && last > 20, "{met} met, {last} of them far off, {missed} missed");
}

#[test]
fn looking_farther_up_changes_nothing() {
    // A place in a tree without a top is deep inside a limb some generations up, sooner or later: it has no wall near,
    // so it mustn't count from whichever height it's found at
    let mut deep = 0;
    for seed in seeds(89) {
        let mut random = Random(seed);
        for map in 0..60 {
            let rules = jumble(&mut random, true);
            let mut farther = rules.clone();
            farther.look_up = rules.look_up.map(|up| up + 40);
            let (rules, farther) = (Arc::new(rules), Arc::new(farther));
            let flown = perch(&rules, [1, 12][map % 2], 3, &mut random);
            let other = Flown::new(farther, flown.place().clone());
            let ways: [V3; 3] = std::array::from_fn(|_| random.way());
            let asked = |flown: &Flown| {
                let p = ways[0].map(|x| x * 3.0);
                let (step, measured) = (flown.step(p, 1e-6), flown.measure(p, 1e-6));
                let crossing = flown.crossing(p, along(p, ways[1], 100.0), 1e-6);
                (step, measured, crossing, flown.meets(p, ways[2], 1e-3, 1e4))
            };
            assert_eq!(asked(&flown), asked(&other), "seed {seed}, map {map}");
            // (whether it's in a limb of one of those forty)
            let mut above = Address::home(&rules);
            (0..15 + rules.look_up.unwrap()).for_each(|_| assert!(above.go_up(&rules)));
            for _ in 0..25 {
                let at = flown.place().held_by(&rules, above.clone()).point([0.0; 3]).floats();
                deep += above.piece().kind(&rules).solids.iter().any(|solid| solid.away(at).0 < 0.0) as i32;
                above.go_up(&rules);
            }
        }
    }
    assert!(deep > 0, "none of the places is in a big limb");
}

/// Maps without a top whose bigger limbs all line up with the small ones, as no tree grown at random has them
fn lined_up() -> [(&'static str, Value); 4] {
    let rod = |a: V3, b: V3| json!({"from": a, "to": b, "radii": [0.05, 0.03]});
    let copy =
        |at: V3, turn: [f64; 4], x: f64| json!({"id": "in", "kind": "rod", "position": at, "turn": turn, "scale": x});
    let map = |solids: Vec<Value>, copy: Value| {
        let rod = json!({ "solids": solids, "copies": [copy] });
        json!({ "kinds": { "rod": rod }, "home": "rod", "endless": true, "seed": 5 })
    };
    let (x, y, z) = ([1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]);
    let (same, corner) = ([1.0, 0.0, 0.0, 0.0], [0.5; 4]);
    let through = |v: V3| rod(v.map(|x| -x), v);
    [
        ("rods in rods", map(vec![through(z)], copy([0.0; 3], same, 0.9))),
        ("a rod on a rod", map(vec![rod([0.0; 3], z)], copy(z, same, 0.5))),
        ("a rod out of a rod's side", map(vec![rod([0.0; 3], z)], copy([0.0, 0.0, 0.25], same, 0.7))),
        ("stars in stars", map(vec![through(x), through(y), through(z)], copy([0.0; 3], corner, 0.8))),
    ]
}

#[test]
fn bigger_limbs_that_all_line_up_are_looked_for_far_enough_up() {
    // (how far up to look is worked out from how rare a limb near the place is, which here it never is)
    let mut random = Random(90);
    for (name, map) in lined_up() {
        let rules = Rules::from_settings(&map).unwrap();
        let mut farther = rules.clone();
        farther.look_up = rules.look_up.map(|up| up + 100);
        let (rules, farther) = (Arc::new(rules), Arc::new(farther));
        for at in 0..300 {
            let mut flown = flown(&rules, random.way().map(|x| x * 10.0f64.powf(random.between(-4.0, 1.0))), 1.0);
            flown.hold([0.0; 3]);
            // (both with nothing known yet)
            let place = flown.place().clone();
            let (flown, other) = (Flown::new(rules.clone(), place.clone()), Flown::new(farther.clone(), place));
            let ways: [V3; 2] = std::array::from_fn(|_| random.way());
            let far = 10.0f64.powf(random.between(-3.0, 3.0));
            let asked = |flown: &Flown| {
                let crossing = flown.crossing([0.0; 3], ways[0].map(|x| x * far), 1e-6 * far);
                (flown.measure([0.0; 3], 0.0), crossing, flown.meets([0.0; 3], ways[1], 1e-3, 1e3 * far))
            };
            assert_eq!(asked(&flown), asked(&other), "{name}, place {at}");
        }
    }
}

#[test]
fn a_place_inside_a_branch_is_told_from_one_outside() {
    let (mut begun, mut giants) = ([0; 2], 0);
    for seed in seeds(91) {
        let mut random = Random(seed);
        for _ in 0..6 {
            let rules = Arc::new(jumble(&mut random, false));
            let all = every(&rules, 0.02 * rules.kinds[rules.home].radius);
            let solids: Vec<_> = all
                .iter()
                .filter_map(|t| if let Thing::Solid(s, at, m, k) = t { Some((s, at, m, k)) } else { None })
                .collect();
            for _ in 0..40 {
                // (in some solid, or beside it)
                let (solid, at, turn, size) = solids[random.below(solids.len())];
                let along_it = along(solid.from, less(solid.to, solid.from), random.float());
                let there =
                    along(along_it, random.way(), solid.radii[0].max(solid.radii[1]) * random.between(0.0, 2.0));
                let p = along(*at, turned(turn, there), *size);
                // (not by one too small to be opened there: what's in its ball isn't known)
                let near = nearest(&all, p);
                let ball = |thing: &Thing| matches!(thing, Thing::Ball(at, r) if length(less(p, *at)) - r <= near);
                if near < 1e-6 || all.iter().any(ball) {
                    continue;
                }
                let deep = solids.iter().map(|(solid, at, turn, size)| {
                    -solid.away(back(turn, less(p, **at)).map(|x| x / **size)).0 * **size
                });
                let wall = deep.filter(|&deep| deep > 0.0 && deep <= 8.0 * near).fold(f64::INFINITY, f64::min);
                let told = flown(&rules, p, 1.0).inside([0.0; 3]);
                begun[told.is_some() as usize] += 1;
                match told {
                    None => assert!(wall.is_infinite(), "seed {seed}: in a solid by {wall} at {p:?}"),
                    Some(told) => {
                        assert!((told - wall).abs() < 1e-9 * wall, "seed {seed}: {told}, not {wall}, at {p:?}")
                    }
                }
            }
        }
        // (one deep in a giant's limb isn't in a branch)
        for _ in 0..150 {
            let rules = Arc::new(jumble(&mut random, true));
            let flown = perch(&rules, 1, 3, &mut random);
            let (mut above, mut deep) = (Address::home(&rules), false);
            for _ in 0..rules.look_up.unwrap() {
                let at = flown.place().held_by(&rules, above.clone()).point([0.0; 3]);
                let wall = |solid: &Solid| -solid.away(at.floats()).0 / at.unit.float();
                deep |= above.piece().kind(&rules).solids.iter().any(|s| wall(s) > 100.0 * flown.step([0.0; 3], 0.0));
                above.go_up(&rules);
            }
            giants += (deep && flown.inside([0.0; 3]).is_none()) as i32;
        }
    }
    assert!(begun[0] > 40 && begun[1] > 40, "{begun:?} outside and inside");
    assert!(giants > 0, "none of the places is deep in a giant's limb");
}

#[test]
fn a_solid_is_as_far_as_the_nearest_ball_along_it() {
    let mut random = Random(5);
    for _ in 0..40 {
        let rules = jumble(&mut random, false);
        for solid in rules.kinds.iter().flat_map(|kind| &kind.solids) {
            let p = random.way();
            let at = Point::new(p.map(|x| format!("{x:.30}")).each_ref().map(|x| x.as_str()), 1.0).unwrap();
            let (far, out) = solid.away(p);
            assert!((far - away_exactly(solid, &at)).abs() < 1e-14, "{solid:?} from {p:?}");
            // (and the way out is how it grows)
            let on = solid.away(along(p, out, 1e-3)).0 - far;
            assert!((length(out) - 1.0).abs() < 1e-14 && (on - 1e-3).abs() < 1e-12, "{on} {solid:?} from {p:?}");
        }
    }
}

#[test]
fn from_the_middle_of_a_branch_and_from_its_joints_too() {
    // The eye first on a solid's own middle line, at an end's middle or on its axis outside: where a way out is any way
    for seed in seeds(47) {
        let mut random = Random(seed);
        for down in [1, 6, 30] {
            let rules = Arc::new(jumble(&mut random, false));
            let flown = perch(&rules, 0, down, &mut random);
            let kind = flown.place().piece().piece().kind(&rules);
            let Some(solid) = kind.solids.first() else { continue };
            let axis = match solid.form {
                Form::Cone => less(solid.to, solid.from),
                Form::Disk => solid.axis.map(|x| x * solid.radii[1]),
                Form::Bend(_) => less(solid.to, solid.from),
                Form::Block(half) => half.map(|x| if random.float() < 0.5 { x } else { 0.0 }),
            };
            for share in [0.0, 1.0, 0.5, 0.25, -0.5, 1.5, 2.0] {
                let eye = along(solid.from, axis, share);
                let mut state = flown.place().state(&rules);
                let bits = state["bits"].as_i64().unwrap() as usize;
                let exact = |x: f64| {
                    let x = float_rational(x).unwrap();
                    (x.numerator() << bits) / IBig::from(x.denominator().clone())
                };
                state["center"] = json!(eye.map(|x| format!("{:x}", exact(x))));
                let place = Place::from_state(&rules, &state).unwrap();
                let there = Flown::new(rules.clone(), place);
                for k in 0..6 {
                    // (the first about the eye itself, then others by what was found for it, off along the axes and any
                    // way)
                    let way = if k < 3 { [0, 1, 2].map(|j| (j == k) as u8 as f64) } else { random.way() };
                    let p = way.map(|x| x * [0.0, 1.0, 30.0, 0.1, 5.0, 100.0][k]);
                    let exact = nearest_exactly(&rules, there.place(), p);
                    let step = there.step(p, 1e-9);
                    let where_ = format!("seed {seed}, {down} down, {share} along, {p:?}");
                    assert!(step <= exact * (1.0 + 1e-9) + 1e-12, "{where_}: {step}, not {exact}");
                    assert!(step >= 0.98 * exact - 1e-9, "{where_}: only {step}, not {exact}");
                }
            }
        }
    }
}

#[test]
fn numbers_that_are_none_are_answered_without_a_panic() {
    let rules = Arc::new(Rules::from_settings(&tree(&NINE, true, 1)).unwrap());
    let mut flown = flown(&rules, [0.8, 0.3, 1.2], 0.05);
    let (inf, nan) = (f64::INFINITY, f64::NAN);
    for bad in [[nan, 0.0, 0.0], [0.0, inf, 0.0], [0.0, 0.0, -inf]] {
        assert_eq!(flown.step(bad, 1e-3), 0.0);
        assert!(flown.measure(bad, 1e-3).is_none());
        assert!(flown.crossing([0.0; 3], bad, 1e-3).is_none() && flown.crossing(bad, [0.0; 3], 1e-3).is_none());
        assert!(flown.meets(bad, [1.0, 0.0, 0.0], 1e-3, 10.0).is_none());
        assert!(flown.meets([0.0; 3], bad, 1e-3, 10.0).is_none());
        assert!(!flown.hold(bad));
    }
    let p = [1.0, 2.0, 3.0];
    for finest in [0.0, -1.0, nan, inf] {
        flown.step(p, finest);
        flown.measure(p, finest);
        flown.crossing([0.0; 3], p, finest);
    }
    assert!(flown.crossing(p, p, 1e-3).is_none());
    for (pixel, far) in [(0.0, 10.0), (nan, 10.0), (2.0, 10.0), (1e-3, inf), (1e-3, nan), (1e-3, 0.0)] {
        flown.meets([0.0; 3], [0.0, 0.6, 0.8], pixel, far);
    }
    // Far enough off for a unit no float holds, and back
    for scale in [1e300, 1e-300] {
        flown.rescale(scale, [0.0; 3]);
        flown.step([1e3, 0.0, 0.0], 1e-3);
        flown.hold([1e3, 0.0, 0.0]);
    }
    flown.step([1e200, 1e200, 0.0], 1e-3);
    assert!(flown.step([0.0; 3], 1e-6) > 0.0);
}

/// The pieces that may hold a flight's place at p, from some ten above the one that does: any whose ball the drone's in
/// or about
fn may_hold(rules: &Rules, flown: &Flown, p: V3) -> Vec<Address> {
    let mut top = flown.place().piece().clone();
    for _ in 0..10 {
        top.go_up(rules);
    }
    let (mut all, mut due) = (Vec::new(), vec![top]);
    while let Some(address) = due.pop() {
        let at = flown.place().held_by(rules, address.clone()).point(p);
        let kind = address.piece().kind(rules);
        if length(less(at.floats(), kind.center)) < 1.25 * kind.radius && kind.radius > at.unit.float() {
            for which in 0..kind.spots.len() {
                let mut copy = address.clone();
                copy.go_down(rules, which);
                due.push(copy);
            }
            all.push(address);
        }
    }
    all
}

#[test]
fn whichever_piece_holds_the_place_nothing_is_measured_otherwise() {
    for seed in seeds(51) {
        let mut random = Random(seed);
        let mut held = 0;
        for (up, down) in [(0, 2), (0, 30), (1, 3), (15, 2), (6, 30)] {
            let rules = Arc::new(jumble(&mut random, up > 0));
            let flown = perch(&rules, up, down, &mut random);
            let ways: Vec<V3> = (0..6).map(|_| random.way()).collect();
            let asked = |flown: &Flown| -> Vec<f64> {
                let mut told = Vec::new();
                for (k, &way) in ways.iter().enumerate() {
                    let p = way.map(|x| x * k as f64);
                    told.push(flown.step(p, 1e-6));
                    match flown.measure(p, 1e-6) {
                        Some((far, way)) => told.extend([far, way[0], way[1], way[2]]),
                        None => told.push(-1.0),
                    }
                    let to = along(p, ways[(k + 1) % 6], 30.0);
                    told.push(flown.crossing(p, to, 1e-6).map_or(-1.0, |(t, _)| t));
                    told.push(flown.meets(p, ways[(k + 2) % 6], 1e-3, 1e4).unwrap_or(-1.0));
                }
                // (and what's drawn there)
                let ask =
                    Ask { place: flown.place().clone(), eye: ways[0], reach: 1e3, thin: 2e-2, least: 1e-3, most: MOST };
                let mut drawn: Vec<[f64; 4]> = pick(&rules, &ask)
                    .solids
                    .iter()
                    .map(|s| [s.distance(), s.radii[0], s.radii[1], s.color as f64])
                    .collect();
                drawn.sort_by(|a, b| a.iter().zip(b).fold(Ordering::Equal, |o, (a, b)| o.then(a.total_cmp(b))));
                told.extend(drawn.into_iter().map(|drawn| drawn[0]));
                told
            };
            let first = asked(&flown);
            for piece in may_hold(&rules, &flown, [0.0; 3]).into_iter().take(40) {
                let steps = piece.steps();
                let other = Flown::new(rules.clone(), flown.place().held_by(&rules, piece));
                let told = asked(&other);
                assert_eq!(told.len(), first.len(), "seed {seed}, {up} up and {down} down, held {steps:?}");
                for (a, b) in first.iter().zip(&told) {
                    let off = (a - b).abs() / a.abs().max(1.0);
                    assert!(off < 1e-9, "seed {seed}, {up} up and {down} down, held {steps:?}: {b}, not {a}");
                }
                held += 1;
            }
        }
        assert!(held > 10, "seed {seed}: {held}");
    }
}

#[test]
fn a_place_beside_a_small_branch_isnt_left_to_a_giant() {
    // The drone come from far off to beside a small piece, the place held all the while: by one about its own size in
    // the end, though a giant's ball that has it too was gone into on the way
    let (mut maps, mut gone_into, mut left) = (0, 0, 0);
    for seed in seeds(92) {
        let mut random = Random(seed);
        for map in 0..20 {
            let endless = map % 2 == 0;
            let rules = Arc::new(if map < 10 {
                jumble(&mut random, endless)
            } else {
                Rules::from_settings(&tree(&[0.5, 0.5, 0.25], endless, seed + map)).unwrap()
            });
            let home = perch(&rules, 0, [2, 40][map as usize / 2 % 2], &mut random);
            let near = home.step([0.0; 3], 0.0);
            let most = 1e5 * near.max(home.place().holder(&rules).float());
            // (told from a piece high above, in some copy of a copy there)
            let mut above = home.place().piece().clone();
            for _ in 0..30 {
                above.go_up(&rules);
            }
            for _ in 0..3 {
                let kind = above.piece().kind(&rules);
                above.go_down(&rules, random.below(kind.spots.len()));
            }
            let mut flown = Flown::new(rules.clone(), home.place().held_by(&rules, above));
            flown.hold([0.0; 3]);
            let size = flown.place().holder(&rules).float();
            gone_into += (size > most) as i32;
            for _ in 0..8 {
                flown.hold([0.0; 3]);
            }
            let size = flown.place().holder(&rules).float();
            maps += 1;
            left += (size > most) as i32;
            let (before, after) = (home.step([0.0; 3], 0.0), flown.step([0.0; 3], 0.0));
            assert!((before - after).abs() < 1e-11 * before, "seed {seed}, map {map}: {before} is {after}");
        }
    }
    // (one whose wall is the nearest thing there is may keep it: 1 in 1,500 of these)
    assert!(gone_into > 0 && 100 * left <= maps, "{gone_into} of {maps} in a giant's hands, {left} left there");
}

#[test]
fn along_a_slow_path_the_distance_never_jumps() {
    for seed in seeds(61) {
        let mut random = Random(seed);
        for (up, down) in [(0, 2), (0, 25), (3, 3), (8, 1)] {
            let rules = Arc::new(jumble(&mut random, up > 0));
            let mut flown = perch(&rules, up, down, &mut random);
            let (mut p, mut way) = ([0.0; 3], random.way());
            let Some((mut last, _)) = flown.measure(p, 1e-7) else { continue };
            for step in 0..1500 {
                // (mostly nearer, the way slowly turning; big and small steps, the map scaled now and then)
                let by = last * 10f64.powf(random.between(-5.0, -0.7));
                way = along(way, random.way(), 0.2);
                way = way.map(|x| x / length(way));
                let to = along(p, way, by);
                let here = flown.measure(to, 1e-7).map_or(0.0, |(far, _)| far);
                assert!(
                    (here - last).abs() <= 1.05 * by + 1e-9 * last,
                    "seed {seed}, {up} up and {down} down, step {step}: {last} to {here} in {by}"
                );
                if here < 1e-3 {
                    way = way.map(|x| -x);
                    continue;
                }
                (p, last) = (to, here);
                if let (true, Some((_, there))) = (step % 7 == 0, flown.measure(p, 1e-7)) {
                    way = along(way, there, if here < 0.1 { -1.0 } else { 0.5 });
                }
                if step % 40 == 0 {
                    // (the same place in other units)
                    let k = 2f64.powi((3.0 / last).log2().round().clamp(-8.0, 8.0) as i32);
                    flown.rescale(k, p);
                    (p, last) = ([0.0; 3], last * k);
                }
                if step % 5 == 0 {
                    let before = flown.measure(p, 1e-7).map_or(0.0, |(far, _)| far);
                    flown.hold(p);
                    let after = flown.measure(p, 1e-7).map_or(0.0, |(far, _)| far);
                    assert!((before - after).abs() < 1e-12 * before);
                }
            }
        }
    }
}

#[test]
fn a_fast_move_misses_no_twig_a_thousandth_as_long() {
    // One long thin branch after another, each a tenth as big, at the tip of the last
    let rules = Rules::from_settings(&json!({ "home": "twig", "endless": false, "seed": 0, "kinds": { "twig": {
        "solids": [{ "from": [0, 0, 0], "to": [0, 0, 1], "radii": [0.01, 0.001] }],
        "copies": [{ "id": "tip", "kind": "twig", "position": [0, 0, 1], "turn": [0.5, 0.5, 0.5, 0.5], "scale": 0.1 }],
    } } }));
    let rules = Arc::new(rules.unwrap());
    let mut random = Random(71);
    for generation in [2, 3, 5] {
        for _ in 0..300 {
            // Straight through the middle of one so many down, from hundreds or thousands of its lengths away
            let (at, turn, size) = Address::home(&rules).between(&rules, &down(&rules, &vec![0; generation]));
            let size = size.float();
            let middle = along(at.floats(), turned(&turn, [0.0, 0.0, random.between(0.05, 0.95)]), size);
            let way = random.way();
            let start = along(middle, way, -size * random.between(300.0, 3000.0));
            let long = 2.0 * length(less(middle, start));
            let far = nearest(&every(&rules, 1e-7), start);
            if far <= 0.0 {
                continue;
            }
            let flown = flown(&rules, start, 1.0);
            let Some((met, _)) = flown.crossing([0.0; 3], way.map(|x| x * long), 1e-9) else {
                panic!("{generation} down, from {start:?} by {way:?}: missed");
            };
            assert!(met <= 0.5 * long * (1.0 + 1e-9), "{met} of {long}");
            assert!(nearest(&every(&rules, 1e-7), along(start, way, met)) < 2e-3 * far);
        }
    }
}

/// What every fractal answers alike: a step passes nothing a ray meets, what's measured is there, a move stops where a
/// step says it's touched, and one no longer than a step meets nothing. exact: what's measured is no estimate, as the
/// bulb's is
fn asked_alike(name: &str, fractal: &dyn Surface, exact: bool, random: &mut Random) {
    let origin = [0.0; 3];
    let finest = 1e-6;
    let step = fractal.step(origin, finest);
    let (far, way) = fractal.measure(origin, finest).unwrap_or_else(|| panic!("{name}: inside"));
    assert!(step > 0.0 && (step <= far * (1.0 + 1e-9) || !exact), "{name}: a step of {step}, {far} away");
    assert!((length(way) - 1.0).abs() < 1e-9, "{name}: the way there is {} long", length(way));
    let mut met = 0;
    for _ in 0..200 {
        let way = random.way();
        assert!(fractal.crossing(origin, way.map(|x| 0.99 * x * step), finest).is_none(), "{name}: met within a step");
        let ray = fractal.meets(origin, way, 1e-3, 50.0 * far);
        if let Some(t) = ray {
            assert!(t >= 0.99 * step, "{name}: a ray met {t} off, a step is {step}");
        }
        let long = 20.0 * far;
        let Some((t, left)) = fractal.crossing(origin, way.map(|x| x * long), finest) else { continue };
        met += 1;
        assert!(t >= step * 0.99 && (t + left - long).abs() < 1e-9 * long, "{name}: met at {t} and {left} of {long}");
        // (a march may end in the open once its steps are spent: MOVE_STEPS)
        let there = fractal.step(along(origin, way, t), finest);
        assert!(there < 0.1 * far, "{name}: {there} off where a move met it, {far} from its start");
        // Half way there no more's clear than is left to go
        let half = fractal.step(along(origin, way, 0.5 * t), finest);
        assert!(half <= 0.5 * t * 1.01 + there, "{name}: {half} clear, met {} on", 0.5 * t);
    }
    assert!(met > 0, "{name}: no move met it");
}

#[test]
fn trees_the_sponge_and_the_bulb_answer_the_same_questions() {
    let mut random = Random(81);
    let tree = Rules::from_settings(&tree(&NINE, false, 3)).unwrap();
    let endless = Rules::from_settings(&self::tree(&NINE, true, 3)).unwrap();
    let at = |rules: Rules, center: V3, unit: f64| flown(&Arc::new(rules), center, unit);
    let sponge = Point::new(["1.5", "0.4", "0.2"], 0.05).unwrap();
    let bulb = Point::new(["1.1", "0.7", "0.4"], 0.02).unwrap();
    let solid = |kind: march::Kind, place: &Point| Seen::new(&kind, place, [0.0; 3], 1.0, 2000.0);
    let all: [(&str, Box<dyn Surface>); 4] = [
        ("tree", Box::new(at(tree, [0.8, 0.3, 1.2], 0.05))),
        ("endless tree", Box::new(at(endless, [0.8, 0.3, 1.2], 0.05))),
        ("sponge", Box::new(solid(march::Kind::Folds, &sponge))),
        ("bulb", Box::new(solid(march::Kind::Bulb, &bulb))),
    ];
    for (name, fractal) in &all {
        asked_alike(name, &**fractal, *name != "bulb", &mut random);
    }
}

#[test]
fn a_map_that_cannot_be_flown_is_refused_by_name() {
    let good = tree(&[0.4, 0.3], true, 1);
    assert!(Rules::from_settings(&good).is_ok());
    let copy = "/kinds/branch/copies/1";
    let refused = |path: &str, value: Value, says: &[&str]| {
        let mut map = good.clone();
        *map.pointer_mut(path).unwrap_or_else(|| panic!("{path}")) = value;
        let error = Rules::from_settings(&map).expect_err(path);
        for word in says {
            assert!(error.contains(word), "{path}: {error:?} doesn't say {word:?}");
        }
    };
    let at = |key: &str| format!("{copy}/{key}");
    refused(&at("scale"), json!([0.3, 0.3, 0.2]), &["branch", "b1", "stretched"]);
    let bend = |degrees: f64, radii: [f64; 2], axis: V3| json!([{ "bend": [0, 0, 0], "axis": axis, "from": [1, 0, 0], "degrees": degrees, "radii": radii }]);
    let (solids, up) = ("/kinds/branch/solids", [0.0, 0.0, 1.0]);
    refused(solids, bend(90.0, [1.2, 0.1], up), &["branch", "thinner"]);
    refused(solids, bend(400.0, [0.1; 2], up), &["branch", "400 degrees"]);
    refused(solids, bend(360.0, [0.1, 0.2], up), &["branch", "ring"]);
    refused(solids, bend(3.0, [0.1, 0.2], up), &["branch", "too short"]);
    refused(solids, bend(90.0, [0.1, 0.0], up), &["branch", "at least"]);
    refused(solids, bend(90.0, [0.1; 2], [0.1, 0.0, 1.0]), &["branch", "axis"]);
    refused(&at("scale"), json!(0), &["branch", "b1", "scale"]);
    refused(&at("scale"), json!(-0.3), &["branch", "b1", "scale"]);
    refused(&at("scale"), json!("half"), &["branch", "b1", "scale"]);
    refused(&at("scale"), json!(1.0), &["branch", "b1", "of its size"]);
    refused(&at("turn"), json!([1, 0, 0]), &["branch", "b1", "turn"]);
    refused(&at("turn"), json!([1, 0.5, 0, 0]), &["branch", "b1", "turn"]);
    refused(&at("turn"), json!([0, 0, 0, 0]), &["branch", "b1", "turn"]);
    refused(&at("position"), json!([0, 1]), &["branch", "b1", "position"]);
    refused(&at("position"), json!([0, 1, 1e9]), &["branch", "b1", "position"]);
    refused(&at("kind"), json!("leaf"), &["branch", "b1", "leaf"]);
    refused(&at("kind"), json!([]), &["branch", "b1", "no kind"]);
    refused(&at("kind"), Value::Null, &["branch", "b1"]);
    refused(&at("id"), json!("b0"), &["branch", "b0", "two copies"]);
    refused(&at("id"), json!(""), &["branch", "id"]);
    refused("/kinds/branch/solids/0/radii", json!([0, 0]), &["branch", "solid 0", "thickness"]);
    refused("/kinds/branch/solids/0/radii", json!([-0.1, 0.1]), &["branch", "solid 0", "thickness"]);
    refused("/kinds/branch/solids/0/to", json!([0, null, 1]), &["branch", "solid 0", "to"]);
    refused("/kinds/branch/solids", json!([]), &["branch", "no solid"]);
    let red = |red: f64| {
        let mut solid = good["kinds"]["branch"]["solids"][0].clone();
        solid["color"] = json!([red, 0, 0]);
        json!([solid])
    };
    refused("/kinds/branch/solids", red(1.5), &["branch", "solid 0", "color"]);
    refused("/kinds", json!([]), &["kinds"]);
    refused("/home", json!("root"), &["home", "root"]);
    refused("/seed", json!(-1), &["seed"]);
    refused("/endless", json!("yes"), &["endless"]);
    // Nine at 0.6 fill all there is on the way up; with a top they're a map like another
    let mut dense = tree(&[0.6; 9], true, 1);
    assert!(Rules::from_settings(&dense).expect_err("too dense").contains("dense"));
    dense["endless"] = json!(false);
    assert!(Rules::from_settings(&dense).is_ok());
    // Two kinds that hold each other, one of them bigger than what holds it, but not both ways round
    let pair = |a: f64, b: f64| {
        let hold = |kind: &str, scale: f64| {
            json!({
                "solids": [{ "from": [0, 0, 0], "to": [0, 0, 1], "radii": [0.1, 0.1] }],
                "copies": [{ "id": "it", "kind": kind, "position": [0, 0, 1], "turn": [1, 0, 0, 0], "scale": scale }],
            })
        };
        let kinds = json!({ "a": hold("b", a), "b": hold("a", b) });
        Rules::from_settings(&json!({ "kinds": kinds, "home": "a", "endless": true, "seed": 1 }))
    };
    assert!(pair(1.5, 0.4).is_ok());
    let error = pair(1.5, 0.7).expect_err("it grows");
    assert!(error.contains("\"it\"") && error.contains("of its size"), "{error}");
    // A kind nothing on the way up holds can't be the endless map's home
    let mut lone = tree(&[0.4, 0.3], true, 1);
    lone["kinds"]["root"] = json!({
        "copies": [{ "id": "up", "kind": "branch", "position": [0, 0, 0], "turn": [1, 0, 0, 0], "scale": 1 }],
    });
    lone["home"] = json!("root");
    assert!(Rules::from_settings(&lone).expect_err("nothing holds it").contains("root"));
    lone["endless"] = json!(false);
    assert!(Rules::from_settings(&lone).is_ok());
    // And saved places that aren't in the map
    let rules = Rules::from_settings(&good).unwrap();
    let state = flown(&Arc::new(rules.clone()), [0.1, 0.2, 0.3], 0.5).place().state(&rules);
    assert!(Place::from_state(&rules, &state).is_ok());
    for (path, value) in [
        ("/piece/down", json!(["b7"])),
        ("/piece/up", json!(-1)),
        ("/unit", json!("2")),
        ("/piece", json!(1)),
        // (or that no flight comes to: worked out, they hung the game or filled its memory)
        ("/exponent", json!(-40_000_000_000_i64)),
        ("/exponent", json!(40_000_000_000_i64)),
        ("/exponent", json!(4_000)),
        ("/center/0", json!("1".repeat(1_000))),
    ] {
        let mut state = state.clone();
        *state.pointer_mut(path).unwrap() = value;
        assert!(Place::from_state(&rules, &state).is_err(), "{path}");
    }
}

/// A place a stranger on the network says its pilot is at, in pieces of the cantor cubes' or the Sierpinski's kind, each
/// within the last without end: refused, or answered in no time, on the small stack a builder's thread has. (A piece said
/// to be 2^4000 times the drone's size, or 4,000 steps up from the one it's in, ended a spectator's game; one a million
/// steps up hung it)
#[test]
fn a_strangers_place_neither_crashes_nor_hangs() {
    let text = std::fs::read_to_string("../../vectors/maps/sierpinski.fractal.json").unwrap();
    let rules =
        Arc::new(Rules::from_settings(&copies_map(&serde_json::from_str(&text).unwrap()).unwrap()["rules"]).unwrap());
    let held = perch(&rules, 3, 2_000, &mut Random(5)).place().state(&rules);
    let near = |place: Place| Flown::new(rules.clone(), place).measure([0.0; 3], 0.0).map(|(far, _)| far);
    let mut refused = 0;
    for corner in 0..4 {
        // (at a corner of the piece the same corner's copies are each within the last)
        let spot = &rules.kinds[rules.home].spots[corner];
        let corner = [0, 1, 2].map(|k| spot.at[k] / (1.0 - spot.scale));
        for (up, exponent) in [
            (0, -1),
            (0, -1_000),
            (0, -2_000),
            (0, -8_000),
            (0, -100_000),
            (4_000, -1),
            (40_000, -1),
            (1_000_000, -1),
            (32_768, 32_768),
            (30_000, 8_000),
        ] {
            let center = corner.map(|x| format!("{:x}", IBig::from((x * 2f64.powi(60)) as i64) << 40usize));
            let state = json!({ "piece": {"up": up, "down": []}, "bits": 100, "unit": "0.5", "exponent": exponent, "center": center });
            let began = std::time::Instant::now();
            let (rules, state, near) = (&rules, &state, &near);
            let answer = std::thread::scope(|scope| {
                // (and found from where a spectator is)
                let home = Place::new(rules, ["0.1", "0.2", "0.3"], 0.5).unwrap();
                let found = move |place: Place| (home.finds(rules, &place), near(place));
                let ask = move || Place::from_state(rules, state).map(found);
                std::thread::Builder::new().stack_size(2 << 20).spawn_scoped(scope, ask).unwrap().join().unwrap()
            });
            refused += answer.is_err() as usize;
            let took = began.elapsed().as_secs_f64();
            println!("{up} up, 2^{exponent}: {answer:?} in {took:.3} s");
            assert!(took < 1.0, "{up} up, 2^{exponent}: {took} s");
        }
    }
    assert!(refused >= 4 * 5, "{refused}");
    // And a flight's own, thousands of pieces down
    assert_eq!(Place::from_state(&rules, &held).unwrap().state(&rules), held);
}

#[test]
fn every_kinds_ball_holds_all_that_grows_from_it() {
    for seed in seeds(91) {
        let mut random = Random(seed);
        for _ in 0..10 {
            let rules = jumble(&mut random, false);
            let home = &rules.kinds[rules.home];
            let mut furthest = 0.0f64;
            for thing in every(&rules, 0.03 * home.radius) {
                if let Thing::Solid(solid, at, turn, size) = thing {
                    let corner = |n: usize, half: V3| {
                        let at = |k: usize| solid.from[k] + if n >> k & 1 > 0 { half[k] } else { -half[k] };
                        (std::array::from_fn(at), 0.0)
                    };
                    let ends = match solid.form {
                        Form::Block(half) => (0..8).map(|n| corner(n, half)).collect(),
                        _ => vec![(solid.from, solid.radii[0]), (solid.to, solid.radii[1])],
                    };
                    for (end, radius) in ends {
                        let end = along(at, turned(&turn, end), size);
                        furthest = furthest.max(length(less(end, home.center)) + radius * size);
                    }
                }
            }
            assert!(furthest <= home.radius, "{furthest} out of a ball of {}", home.radius);
            assert!(furthest > 0.5 * home.radius, "a ball of {} for {furthest}", home.radius);
        }
    }
}

#[test]
fn a_place_is_saved_and_scaled_without_a_digit_lost() {
    let mut random = Random(101);
    for (up, down) in [(0, 0), (3, 2), (0, 40), (25, 1)] {
        let rules = Arc::new(jumble(&mut random, up > 0));
        let mut flown = perch(&rules, up, down, &mut random);
        let state = flown.place().state(&rules);
        assert_eq!(Place::from_state(&rules, &state).unwrap().state(&rules), state);
        let mut pivots = Vec::new();
        for _ in 0..40 {
            // (a pivot a float32 holds: exact in the place's bits)
            let pivot = random.way().map(|x| (100.0 * x) as f32 as f64);
            flown.rescale(256.0, pivot);
            pivots.push(pivot);
        }
        let unit = flown.place().unit();
        for pivot in pivots.iter().rev() {
            // (the map's origin before is at -256 pivot now)
            flown.rescale(1.0 / 256.0, pivot.map(|x| -256.0 * x));
        }
        assert_eq!(unit.over(flown.place().unit()), Wide::new(1.0, -320));
        let now = flown.place().point([0.0; 3]);
        let before = Place::from_state(&rules, &state).unwrap().point([0.0; 3]);
        assert!(
            length(less(now.floats(), before.floats())) <= 1e-15 * before.unit.float().max(length(before.floats()))
        );
        assert_eq!(flown.place().unit(), Place::from_state(&rules, &state).unwrap().unit());
    }
}

/// A place told as a map's file has it (its center in decimals, its unit) is the same place, up to a float's range
#[test]
fn a_place_told_in_decimals_is_the_same_place() {
    for seed in seeds(107) {
        let mut random = Random(seed);
        for (up, down) in [(0, 0), (3, 2), (0, 60), (25, 1)] {
            let rules = Arc::new(if seed % 2 == 0 { dust(&mut random, up > 0) } else { jumble(&mut random, up > 0) });
            let mut flown = perch(&rules, up, down, &mut random);
            flown.rescale(4.0, random.way());
            let says = format!("seed {seed}, {up} up and {down} down");
            let (center, unit) = flown.place().told(&rules).unwrap();
            let again = Place::new(&rules, center.each_ref().map(|x| x.as_str()), unit).unwrap();
            let (off, by) = again.finds(&rules, flown.place());
            assert!(length(off) < 1e-12 && by == 1.0, "{says}: {} map units off, {by} times as big", length(off));
            // (so deep that the unit is no float: 2^-1200 of what it was)
            for _ in 0..150 {
                flown.rescale(256.0, [0.0; 3]);
            }
            assert!(flown.place().told(&rules).is_none(), "{says}");
        }
    }
}

/// The map's file changed under a flight: the drone's where it was in its branch, the branch as big about it
#[test]
fn a_place_is_kept_in_a_map_made_anew() {
    for seed in seeds(103) {
        let mut random = Random(seed);
        for (up, down) in [(0, 0), (0, 1), (0, 70), (4, 0), (12, 9)] {
            let made = tree(&NINE, up > 0, 7);
            let rules = Arc::new(Rules::from_settings(&made).unwrap());
            let flown = perch(&rules, up, down, &mut random);
            let (place, p) = (flown.place(), random.way().map(|x| 3.0 * x));
            let says = format!("seed {seed}, {up} up and {down} down");
            // The same file again: the same place to the last bit
            assert_eq!(place.made_anew(&rules, &rules, p).unwrap().state(&rules), place.state(&rules), "{says}");
            // Every copy moved, turned and scaled, one more before them
            let mut changed = made.clone();
            let copies = changed["kinds"]["branch"]["copies"].as_array_mut().unwrap();
            for copy in copies.iter_mut() {
                copy["position"] = json!(random.way().map(|x| 0.1 * x + 0.5));
                copy["turn"] = json!(random.turn());
                copy["scale"] = json!(random.between(0.15, 0.4));
            }
            let mut more = copies[0].clone();
            more["id"] = json!("more");
            copies.insert(0, more);
            let anew = Rules::from_settings(&changed).unwrap();
            let kept = place.made_anew(&rules, &anew, p).unwrap();
            assert_eq!(kept.piece().state(&anew), place.piece().state(&rules), "{says}");
            let (was, is) = (place.point(p), kept.point(p));
            assert_eq!(is.unit, was.unit, "{says}");
            let off = length(less(is.floats(), was.floats())) / was.unit.float();
            assert!(off < 1e-14, "{says}: {off} map units off");
            let size = kept.piece().piece().size;
            assert!((kept.unit().over(size).over(was.unit).float() - 1.0).abs() < 1e-15, "{says}");
            // The copy it's in gone: no such place
            if down > 0 {
                let id = place.piece().state(&rules)["down"][down - 1].clone();
                let copies = changed["kinds"]["branch"]["copies"].as_array_mut().unwrap();
                copies.retain(|copy| copy["id"] != id);
                let less = Rules::from_settings(&changed).unwrap();
                let error = place.made_anew(&rules, &less, p).unwrap_err();
                assert!(error.contains(id.as_str().unwrap()), "{says}: {error}");
            }
        }
    }
}

#[test]
fn a_search_past_its_limit_tells_what_is_surely_clear() {
    // Forty copies nearly as big as the whole, all but on one another
    let mut random = Random(111);
    let copies: Vec<Value> = (0..40)
        .map(|k| {
            let at = random.way().map(|x| 0.05 * x);
            json!({ "id": format!("c{k}"), "kind": "a", "position": at, "turn": random.turn(), "scale": 0.93 })
        })
        .collect();
    let solid = json!({ "from": [0, 0, 0], "to": [0.9, 0, 0], "radii": [0.001, 0.001] });
    let map =
        json!({ "kinds": { "a": { "solids": [solid], "copies": copies } }, "home": "a", "endless": false, "seed": 3 });
    let rules = Arc::new(Rules::from_settings(&map).unwrap());
    let mut limited = 0;
    for _ in 0..8 {
        let p = random.way().map(|x| 1.05 * x);
        let flown = flown(&rules, p, 0.01);
        let step = flown.step([0.0; 3], 1e-6);
        // (no further than any solid is: the biggest ones')
        let mut near = every(&rules, 0.93 * 0.93 * rules.kinds[0].radius * 0.999);
        near.retain(|thing| matches!(thing, Thing::Solid(..)));
        let near = 100.0 * nearest(&near, p);
        assert!(step >= 0.0 && step <= near.max(0.0) + 1e-9, "{step}, {near}");
        flown.measure([0.0; 3], 1e-6);
        let to = less([0.0; 3], p).map(|x| 100.0 * x);
        if let Some((t, _)) = flown.crossing([0.0; 3], to, 1e-6) {
            assert!(t >= step * 0.99);
        }
        limited += flown.limited();
    }
    assert!(limited > 0);
}

/// A crown whose copies lie in each other, more of them at every smaller size, flown through a move a frame with all a
/// frame asks of it: it goes on, what's too many to look at answered by what's surely clear. (There was no limit to the
/// pieces a neighborhood took in: the game stood still in such a crown, its memory filling.) Three copies at 0.75 and
/// two at 0.8, which have 1.27 and 1.02 times the room of what they're copies of, and in a tree without a top four all
/// in one place
#[test]
fn a_crown_of_copies_in_each_other_is_flown_through() {
    let mut twins = tree(&[0.5; 4], true, 5);
    let copies = twins["kinds"]["branch"]["copies"].as_array_mut().unwrap();
    for k in 1..4 {
        copies[k] = copies[0].clone();
        copies[k]["id"] = json!(format!("b{k}"));
    }
    for map in [tree(&[0.75; 3], false, 5), tree(&[0.8; 2], false, 5), twins] {
        let rules = Arc::new(Rules::from_settings(&map).unwrap());
        let (center, radius) = (rules.kinds[0].center, 1000.0 * rules.kinds[0].radius);
        let mut random = Random(112);
        let mut limited = 0;
        for _ in 0..3 {
            let mut flown = flown(&rules, center, 1e-3);
            let from = random.way().map(|x| radius * x);
            let by = less(random.way().map(|x| 0.3 * radius * x), from);
            for frame in 0..30 {
                let (p, next) = (along(from, by, frame as f64 / 20.0), along(from, by, (frame + 1) as f64 / 20.0));
                flown.hold(p);
                let step = flown.step(p, 0.1);
                flown.measure(p, 0.1);
                flown.crossing(p, next, 0.1);
                // (no further than any branch that's drawn there is)
                let ask =
                    Ask { place: flown.place().clone(), eye: p, reach: 1000.0, thin: 0.01, least: 0.1, most: MOST };
                let drawn = pick(&rules, &ask).solids.iter().map(|s| s.distance().abs()).fold(f64::INFINITY, f64::min);
                assert!(step >= 0.0 && step <= drawn * (1.0 + 1e-6), "{step}, {drawn}");
            }
            limited += flown.limited();
        }
        println!("{limited} limited");
        assert!(limited > 0);
    }
}

/// Two lists of lengths in order, the same but for a hair
fn alike(mut told: Vec<f64>, mut exact: Vec<f64>, says: &str) {
    told.sort_by(f64::total_cmp);
    exact.sort_by(f64::total_cmp);
    assert_eq!(told.len(), exact.len(), "{says}");
    for (a, b) in told.iter().zip(&exact) {
        assert!((a - b).abs() < 1e-8 * (1.0 + b.abs()), "{says}: {a}, not {b}");
    }
}

/// The ways out of three of a box's sides, and how far the eye is above each
fn three_ways(shown: &Shown) -> (M3, V3) {
    let (a, b) = (shown.out, shown.axis);
    let across = std::array::from_fn(|k| a[(k + 1) % 3] * b[(k + 2) % 3] - a[(k + 2) % 3] * b[(k + 1) % 3]);
    ([a, b, across], [shown.away, shown.along[0], shown.along[1]])
}

/// Some point of a solid's side, or of a disk's face or round edge, from the eye, as the shader has it
fn point_of(shown: &Shown, random: &mut Random) -> Option<V3> {
    let turn = random.between(-3.2, 3.2);
    if let Form::Block(half) = shown.form {
        // (one of its sides, and how far along it)
        let (which, mut at) = (random.below(6), half.map(|x| x * random.between(-2.0, 0.0)));
        at[which % 3] = if which < 3 { 0.0 } else { -2.0 * half[which % 3] };
        let (ways, above) = three_ways(shown);
        return Some((0..3).fold([0.0; 3], |sum, k| along(sum, ways[k], at[k] - above[k])));
    }
    if let Form::Bend(round) = shown.form {
        return Some(shown.arc(round).skin(random.between(round[1], round[2]), turn));
    }
    if shown.form == Form::Cone {
        let side = shown.along[0] + shown.along[1];
        return (side > 0.0).then(|| shown.side(turn, random.float() * side - shown.along[0]));
    }
    if random.float() < 0.5 {
        let [from, to] = shown.face(turn)?;
        return Some(shown.on_face(turn, random.between(from, to)));
    }
    // (from where the face ends to where the other does: the eye's own place round it is past the first over a face)
    let own = (shown.away + shown.radii[1]).atan2(-shown.along[0]);
    Some(shown.edge(turn, random.between(-1.57, 1.57) - own))
}

#[test]
fn what_is_drawn_is_every_solid_a_pixel_thick() {
    let mut points = [0; 4];
    for seed in seeds(121) {
        let mut random = Random(seed);
        for map in 0..90 {
            let rules = Arc::new(jumble(&mut random, false));
            let whole = &rules.kinds[rules.home];
            let thin = random.between(0.05, 0.2);
            let p = along(whole.center, random.way(), whole.radius * random.between(0.3, 1.6));
            let far = nearest(&every(&rules, whole.radius * 0.02), p);
            if far < 0.1 * whole.radius {
                continue;
            }
            // (a solid no bigger than this is too thin wherever it is, from within the slack too)
            let all = every(&rules, 0.2 * thin * far);
            let unit = 10f64.powf(random.between(-3.0, 1.0));
            let map_of = flown(&rules, p, unit);
            let reach = random.between(0.5, 3.0) * whole.radius / unit;
            let ask = Ask { place: map_of.place().clone(), eye: [0.0; 3], reach, thin, least: 0.0, most: MOST };
            let picked = pick(&rules, &ask);
            assert_eq!(picked.thin, thin);
            assert!(picked.slack > 0.2 * reach.min(far / unit), "{} of {}", picked.slack, far / unit);
            // From the eye it was picked for, and from others as far off as it's good for
            for k in 0..4 {
                let by = random.way().map(|x| x * picked.slack * k as f64 / 3.001);
                let seen_from = along(p, by, unit);
                let seen = |distance: f64, wide: f64| distance <= reach && 2.0 * wide >= thin * distance;
                let moved: Vec<Shown> = picked.solids.iter().map(|s| s.moved(by)).collect();
                let drawn: Vec<&Shown> = moved.iter().filter(|s| seen(s.distance(), s.wide())).collect();
                let exact = all.iter().filter_map(|thing| match thing {
                    Thing::Solid(solid, at, turn, size) => {
                        let away = solid.away(back(turn, less(seen_from, *at)).map(|x| x / size)).0 * size / unit;
                        seen(away, solid.wide() * size / unit).then_some(away)
                    }
                    Thing::Ball(..) => None,
                });
                let says = format!("seed {seed}, map {map}, moved {k}");
                // (a bend's ends that show are solids of their own)
                let bends: Vec<&Shown> = moved.iter().filter(|s| matches!(s.form, Form::Bend(_))).collect();
                let drawn: Vec<&Shown> = drawn.into_iter().filter(|s| !an_end_of(s, &bends)).collect();
                alike(drawn.iter().map(|s| s.distance()).collect(), exact.collect(), &says);
                // Any point of a side is on it: on the solid it's of, so none is nearer another than inside it
                for shown in drawn.iter().take(100) {
                    let side = if shown.form == Form::Cone { shown.along[0] + shown.along[1] } else { 0.0 };
                    let Some(point) = point_of(shown, &mut random) else { continue };
                    let on = shown.moved(point).distance();
                    let size = shown.radii[0].max(shown.radii[1]) + side + shown.distance().abs();
                    // (a bend that gets thicker may go on round in itself)
                    if matches!(shown.form, Form::Bend(_)) && on < -1e-8 * size {
                        continue;
                    }
                    assert!(on.abs() < 1e-8 * size, "{says}: {on} off a side {size} big");
                    let there = nearest(&all, along(seen_from, point, unit)) / unit;
                    assert!(there < 1e-8 * size, "{says}: a side's point {there} from everything");
                    points[match shown.form {
                        Form::Cone => 0,
                        Form::Disk => 1,
                        Form::Block(_) => 2,
                        Form::Bend(_) => 3,
                    }] += 1;
                }
            }
        }
    }
    assert!(points[0] > 100 && points[1..].iter().all(|&n| n > 10), "{points:?} on branches, disks, boxes and bends");
}

/// Whether a solid that's drawn is the ball at an end of one of some bends
fn an_end_of(shown: &Shown, bends: &[&Shown]) -> bool {
    let ball = shown.form == Form::Cone && shown.along[0] + shown.along[1] == 0.0;
    ball && bends.iter().any(|bend| {
        let hair = 1e-7 * (bend.along[1] + length(middle(bend, 0)));
        (0..2).any(|k| {
            length(less(middle(bend, k), middle(shown, 0))) < hair && (radius(bend, k) - shown.radii[0]).abs() < hair
        })
    })
}

/// How big the ball at an end of a solid is (a disk's and a box's: how big it is)
fn radius(shown: &Shown, end: usize) -> f64 {
    let Form::Bend(round) = shown.form else { return shown.radii[end] };
    let arc = shown.arc(round);
    arc.ball(arc.ends[end]).1
}

/// Where the middle of the ball at an end of a solid is from the eye (of a disk: a point of its axis either side of it,
/// as far as it goes out; of a box: its middle, and its corner that's nearest the eye)
fn middle(shown: &Shown, end: usize) -> V3 {
    if let Form::Bend(round) = shown.form {
        let arc = shown.arc(round);
        return arc.ball(arc.ends[end]).0;
    }
    if let Form::Block(half) = shown.form {
        let (ways, above) = three_ways(shown);
        let back = |k: usize| above[k] + if end == 0 { half[k] } else { 0.0 };
        return (0..3).fold([0.0; 3], |sum, k| along(sum, ways[k], -back(k)));
    }
    if shown.form == Form::Disk {
        let far = shown.radii[0] - shown.radii[1] - shown.along[0];
        let up = shown.away + shown.radii[1];
        // (which way its axis points: the same whichever side the eye's on)
        let way = shown.axis.iter().find(|x| x.abs() > 1e-6).map_or(1.0, |x| x.signum());
        let up = up + if end == 0 { way } else { -way } * shown.radii[0];
        return std::array::from_fn(|k| -far * shown.out[k] - up * shown.axis[k]);
    }
    let cosine = (1.0 - shown.sine * shown.sine).sqrt();
    let out = shown.away + shown.radii[end];
    let along = if end == 0 { shown.along[0] } else { -shown.along[1] };
    std::array::from_fn(|k| {
        let normal = cosine * shown.out[k] + shown.sine * shown.axis[k];
        let down = cosine * shown.axis[k] - shown.sine * shown.out[k];
        -out * normal - along * down
    })
}

/// Where a ball at an end of what's drawn is out of all the rest, a solid with that ball there is told to stand out: so
/// a host that draws no end that's told to be in others leaves out nothing that an eye outside sees
#[test]
fn an_end_that_shows_is_told_to_stand_out() {
    let [mut shows, mut hidden] = [0; 2];
    for seed in seeds(197) {
        let mut random = Random(seed);
        for map in 0..60 {
            // (one in ten a tree, whose branches all begin in others)
            let grown = || Rules::from_settings(&tree(&NINE, false, map)).unwrap();
            let rules = Arc::new(if map % 10 == 0 { grown() } else { jumble(&mut random, false) });
            let whole = &rules.kinds[rules.home];
            let p = along(whole.center, random.way(), 1.5 * whole.radius);
            let map_of = flown(&rules, p, 1.0);
            let ask =
                Ask { place: map_of.place().clone(), eye: [0.0; 3], reach: 1e3, thin: 0.01, least: 0.0, most: MOST };
            let solids = pick(&rules, &ask).solids;
            let ends = |shown: &Shown| if matches!(shown.form, Form::Cone | Form::Bend(_)) { 0..2 } else { 0..0 };
            for shown in &solids {
                for end in ends(shown) {
                    // (a bend's ends that show are solids of their own, told to stand out)
                    let arc = if let Form::Bend(round) = shown.form { Some(shown.arc(round)) } else { None };
                    hidden += (shown.bare[end] == 0.0 && arc.is_none()) as i32;
                    let (axis, sine) = arc.map_or((shown.axis, shown.sine), |arc| {
                        let (sine, cosine) = arc.ends[end].sin_cos();
                        (along(arc.ahead().map(|x| x * cosine), arc.out, -sine), -arc.lean)
                    });
                    // (some way out that isn't the side's)
                    let way = random.way();
                    let up: f64 = (0..3).map(|k| way[k] * axis[k]).sum();
                    let at = along(middle(shown, end), way, radius(shown, end));
                    let past = if end == 0 { up <= sine } else { up >= sine } && arc.is_none_or(|arc| !arc.ring);
                    let slack = 1e-9 * (1.0 + length(at));
                    // (what hides one no pixel wide may be too thin to be there)
                    let seen = 2.0 * radius(shown, end) >= ask.thin * length(at);
                    if !past || !seen || solids.iter().any(|other| other.moved(at).distance() < -slack) {
                        continue;
                    }
                    shows += 1;
                    let told = solids.iter().any(|other| {
                        let same = |end| (length(less(at, middle(other, end))) - radius(other, end)).abs() <= slack;
                        ends(other).any(|end| other.bare[end] > 0.0 && same(end))
                    });
                    assert!(told, "seed {seed}, map {map}: {at:?} shows, at an end of {shown:?}");
                }
            }
        }
    }
    assert!(shows > 1000 && hidden > 100, "{shows} points that show, {hidden} ends in others");
}

#[test]
fn a_boxs_sides_tell_how_much_of_them_shows() {
    // Cubes half as big stacked on each other, and a plate halfway up one side of each
    let plate = json!({ "box": [0.6, 0, 0.5], "half": [0.1, 0.5, 0.25] });
    let rules = Rules::from_settings(&json!({ "home": "cube", "endless": false, "seed": 0, "kinds": { "cube": {
        "solids": [{ "box": [0, 0, 0.5], "half": [0.5, 0.5, 0.5], "color": [1, 1, 1] }, plate],
        "copies": [{ "id": "up", "kind": "cube", "position": [0, 0, 1], "scale": 0.5, "turn": [1, 0, 0, 0] }],
    } } }));
    let rules = Arc::new(rules.unwrap());
    let mut looked = 0;
    for eye in [[3.0, 2.0, 2.5], [-3.0, -2.0, -2.5]] {
        let flown = flown(&rules, eye, 1.0);
        let ask = Ask { place: flown.place().clone(), eye: [0.0; 3], reach: 1e3, thin: 0.02, least: 0.0, most: MOST };
        let picked = pick(&rules, &ask).solids;
        for shown in picked.iter().filter(|shown| shown.color == 0xffffff) {
            let (ways, _) = three_ways(shown);
            let size = 2.0 * shown.radii[0] / 3f64.sqrt();
            for (way, both) in ways.iter().zip(shown.shows) {
                for (sign, shows) in [1.0, -1.0].into_iter().zip(both) {
                    let way = way.map(|x| sign * x);
                    let wanted = if way[2] > 0.5 {
                        // (a quarter's under the next)
                        12
                    } else if way[2] < -0.5 {
                        if size > 0.9 { WHOLLY } else { 0 }
                    } else if way[0] > 0.5 {
                        // (half of it's under the plate)
                        8
                    } else {
                        WHOLLY
                    };
                    assert_eq!(shows, wanted, "the side {way:?} of a cube of {size}");
                    looked += 1;
                }
            }
        }
    }
    assert!(looked > 40, "{looked}");
}

/// A ring that stands on a box's top, whose corners and middle are in it, leaves what's in its hole and beside it bare
#[test]
fn a_side_under_a_ring_shows_where_the_ring_is_not() {
    let ring = json!({ "bend": [0, 0, 0], "axis": [0, 0, 1], "from": [1, 0, 0], "degrees": 360, "radii": [0.5, 0.5] });
    let rules = Rules::from_settings(&json!({ "home": "box", "endless": false, "seed": 0, "kinds": {
        "box": {
            "solids": [{ "box": [0.755, 0, -0.5], "half": [0.655, 0.49, 0.5] }],
            "copies": [{ "id": "on", "kind": "ring", "position": [0, 0, 0], "scale": 1, "turn": [1, 0, 0, 0] }],
        },
        "ring": { "solids": [ring], "copies": [] },
    } }));
    let rules = Arc::new(rules.unwrap());
    let place = flown(&rules, [0.0, 0.0, 9.0], 1.0).place().clone();
    let ask = Ask { place, eye: [0.0; 3], reach: 1e3, thin: 0.001, least: 0.0, most: MOST };
    let picked = pick(&rules, &ask).solids;
    let shown = picked.iter().find(|shown| matches!(shown.form, Form::Block(_))).unwrap();
    let (ways, _) = three_ways(shown);
    let up = (0..3).find(|&k| ways[k][2].abs() > 0.5).unwrap();
    assert_eq!(shown.shows[up][(ways[up][2] < 0.0) as usize], 4);
}

#[test]
fn a_twigs_foot_is_in_its_branch_and_its_tip_is_bare() {
    // A bent branch of two, and a twig out of its first half, bent likewise
    let rules = Rules::from_settings(&json!({ "home": "branch", "endless": false, "seed": 0, "kinds": {
        "branch": { "solids": [
            { "from": [0, 0, 0], "to": [0, 0, 1], "radii": [0.1, 0.08] },
            { "from": [0, 0, 1], "to": [0.2, 0, 2], "radii": [0.08, 0.04] },
        ], "copies": [{ "id": "twig", "kind": "twig", "position": [0, 0, 0.5], "turn": [0.5, 0.5, 0.5, 0.5], "scale": 0.5 }] },
        "twig": { "solids": [{ "from": [0, 0, 0], "to": [0, 0, 1], "radii": [0.1, 0.02] }] },
    } }));
    let rules = Arc::new(rules.unwrap());
    let place = flown(&rules, [3.0, 3.0, 3.0], 1.0).place().clone();
    let solids = pick(&rules, &Ask { place, eye: [0.0; 3], reach: 100.0, thin: 1e-3, least: 0.0, most: MOST }).solids;
    let find = |radius: f64| solids.iter().find(|s| (s.radii[0] - radius).abs() < 1e-12).unwrap();
    let [lower, upper, twig] = [0.1, 0.08, 0.05].map(find);
    // (all of the ball where the branch begins and where it ends; a sliver where its halves meet, of the first; and a
    // twig's wide foot, 0.05 in radius, is wholly in the branch about it)
    assert_eq!(lower.bare[0], 2.0 * 0.1);
    assert!(lower.bare[1] > 0.0 && lower.bare[1] < 0.3 * 0.08, "{:?}", lower.bare);
    assert_eq!(upper.bare, [0.0, 2.0 * 0.04]);
    assert_eq!(twig.bare, [0.0, 2.0 * 0.01]);
}

#[test]
fn a_bend_goes_on_into_the_next_without_a_ball_between() {
    // An S of two bends, thinner by the same share of a length all along, which goes on into the same half as big
    let half = std::f64::consts::SQRT_2;
    let (first, second) = (std::f64::consts::PI, std::f64::consts::PI);
    let radius = |far: f64| 0.2 - 0.1 * far / (first + second);
    let radii = [radius(0.0), radius(first), radius(first + second)];
    let map = |scale: f64| {
        json!({ "home": "wave", "endless": false, "seed": 0, "kinds": { "wave": { "solids": [
            { "bend": [1, 0, 0], "axis": [0, 1, 0], "from": [0, 0, 0], "degrees": 180, "radii": [radii[0], radii[1]] },
            { "bend": [3, 0, 0], "axis": [0, -1, 0], "from": [2, 0, 0], "degrees": 180, "radii": [radii[1], radii[2]] },
        ], "copies": [{ "id": "next", "kind": "wave", "position": [4, 0, 0], "turn": [1, 0, 0, 0], "scale": scale }] } } })
    };
    let drawn = |scale: f64| {
        let rules = Arc::new(Rules::from_settings(&map(scale)).unwrap());
        let place = flown(&rules, [3.0, 9.0 * half, 2.0], 1.0).place().clone();
        pick(&rules, &Ask { place, eye: [0.0; 3], reach: 100.0, thin: 2e-3, least: 0.0, most: MOST }).solids
    };
    let balls = |solids: &[Shown]| solids.iter().filter(|s| s.form == Form::Cone).count();
    // (the ball where it all begins)
    let solids = drawn(0.5);
    assert!(solids.len() > 6 && balls(&solids) == 1, "{} solids, {} balls", solids.len(), balls(&solids));
    // (a copy whose start is thinner than the end it goes on from leaves a rim, and that end's ball shows)
    assert!(balls(&drawn(0.4)) > 2);
}

/// Flown at a surface step by step, each view picked anew: whatever was drawn still is, where it was and shaped as it
/// was, and what's new was too thin or too far off to see before. Nothing morphs: a view only gains detail
#[test]
fn on_the_way_in_nothing_drawn_moves_or_changes() {
    let (mut kept, mut came) = (0, 0);
    for seed in seeds(161) {
        let mut random = Random(seed);
        for (up, down) in [(0, 1), (0, 40), (4, 3), (15, 12)] {
            let rules = Arc::new(jumble(&mut random, up > 0));
            let mut flown = perch(&rules, up, down, &mut random);
            let (thin, reach) = (0.05, 1e3);
            let mut before: Option<Vec<Shown>> = None;
            for step in 0..12 {
                let ask = Ask { place: flown.place().clone(), eye: [0.0; 3], reach, thin, least: 0.0, most: MOST };
                let picked = pick(&rules, &ask);
                if picked.nearest <= 0.0 || picked.thin > thin {
                    break;
                }
                let seen = |s: &Shown| s.distance() <= reach && 2.0 * s.wide() >= thin * s.distance();
                let now: Vec<Shown> = picked.solids.iter().filter(|s| seen(s)).copied().collect();
                if now.is_empty() {
                    break;
                }
                let says = format!("seed {seed}, {up} up and {down} down, step {step}");
                // The way in, to a side's point of something drawn (its nearest, where it's a ball), and how far
                let aim = now[random.below(now.len())];
                let to = point_of(&aim, &mut random).unwrap_or_else(|| aim.side(0.0, 0.0));
                let by = to.map(|x| 0.4 * x).map(|x| x * (picked.nearest / length(to)).min(1.0));
                if let Some(before) = &before {
                    // (the balls at its ends, and how far it is: a giant's wall is told by that far finer)
                    let same = |a: &Shown, b: &Shown| {
                        let far = a.distance().abs();
                        let size = a.radii[0].max(a.radii[1]) + far + a.along[0].abs() + a.along[1].abs();
                        let near = |k: usize| {
                            (radius(a, k) - radius(b, k)).abs() < 1e-9 * a.radii[0].max(a.radii[1])
                                && length(less(middle(a, k), middle(b, k))) < 1e-7 * size
                        };
                        // (a giant near one of its ends alone is told as the ball there, or as a flat wall, till its side
                        // comes within reach: as far from everywhere all about)
                        let form = |s: &Shown| (s.form == Form::Cone, s.along[0] + s.along[1] == 0.0);
                        let all_about = || {
                            (0..6)
                                .map(|k| std::array::from_fn(|i| [0.5, -0.5][k % 2] * reach * f64::from(i == k / 2)))
                                .all(|p: V3| {
                                    (a.moved(p).distance() - b.moved(p).distance()).abs() < 1e-7 * (far + reach)
                                })
                        };
                        // (a box is told by its corner nearest the eye, which another may be by now)
                        let boxes = matches!((a.form, b.form), (Form::Block(_), Form::Block(_))) && near(0);
                        // (and a ring from its place nearest the eye)
                        let ring = |s: &Shown| matches!(s.form, Form::Bend([_, back, on]) if on - back > 0.999 * std::f64::consts::TAU);
                        let rings = ring(a) && ring(b);
                        let shaped = near(0) && near(1) || (boxes || rings || form(a) != form(b)) && all_about();
                        shaped && (far - b.distance().abs()).abs() < 1e-7 * far && a.color == b.color
                    };
                    for s in before.iter().filter(|s| seen(s)) {
                        assert!(now.iter().any(|b| same(s, b)), "{says}: gone or changed: {s:?}");
                        kept += 1;
                    }
                    came += now.iter().filter(|b| !before.iter().any(|s| same(s, b))).count();
                }
                before = Some(now.iter().map(|s| s.moved(by)).collect());
                // (a loop's scaling and another piece holding the place, as a flight has them)
                flown.rescale(1.0, by);
                if step % 3 == 2 {
                    flown.hold([0.0; 3]);
                }
            }
        }
    }
    assert!(kept > 500 && came > 50, "{kept} kept, {came} came");
}

#[test]
fn a_pixels_ray_meets_what_is_drawn() {
    let (mut met, mut missed) = (0, 0);
    for seed in seeds(131) {
        let mut random = Random(seed);
        for (up, down) in [(0, 1), (0, 20), (3, 2), (12, 15)] {
            let rules = Arc::new(jumble(&mut random, up > 0));
            let flown = perch(&rules, up, down, &mut random);
            let (thin, reach) = (0.04, 1e3);
            let ask = Ask { place: flown.place().clone(), eye: [0.0; 3], reach, thin, least: 1e-3, most: MOST };
            let picked = pick(&rules, &ask);
            if picked.nearest <= 0.0 || picked.thin > thin {
                continue;
            }
            let drawn: Vec<Shown> = picked
                .solids
                .into_iter()
                .filter(|s| s.distance() <= reach && 2.0 * s.wide() >= thin * s.distance())
                .collect();
            let nearest = |p: V3| drawn.iter().map(|s| s.moved(p).distance().abs()).fold(f64::INFINITY, f64::min);
            for _ in 0..40 {
                let way = random.way();
                // (as far as everything there is that's drawn is within reach)
                let far = random.between(0.2, 0.9) * reach;
                let mut exact = None;
                let (mut t, mut least) = (0.0, f64::INFINITY);
                while t < far {
                    let clear = nearest(way.map(|x| x * t));
                    least = least.min(clear / t.max(1e-9));
                    if clear < 1e-9 * (1.0 + t) {
                        exact = Some(t);
                        break;
                    }
                    t += clear;
                }
                let told = flown.seen([0.0; 3], way, thin, far);
                let says = format!("seed {seed}, {up} up and {down} down, {way:?}: {told:?}, not {exact:?}");
                match (told, exact) {
                    (Some(a), Some(b)) => {
                        assert!((a - b).abs() < 1e-3 * b || nearest(way.map(|x| x * a)) < 1e-6 * a, "{says}");
                        met += 1;
                    }
                    (None, None) => missed += 1,
                    // (or it grazes one)
                    _ => assert!(least < 1e-6, "{says}, {least:e} by"),
                }
            }
        }
    }
    assert!(met > 10 && missed > 5, "{met} met, {missed} missed");
}

#[test]
fn what_was_picked_is_found_again_from_another_place() {
    let mut marked = 0;
    for seed in seeds(141) {
        let mut random = Random(seed);
        for (up, down) in [(0, 2), (0, 60), (2, 3), (20, 5), (8, 200), (0, 4), (3, 1)] {
            let rules = Arc::new(jumble(&mut random, up > 0));
            let before = perch(&rules, up, down, &mut random);
            let mut after = before.place().clone();
            // Loops up and down about places by the origin, another piece holding it now and then
            let point = random.way().map(|x| 40.0 * x);
            let (mut scale, mut points) = (1.0, [[0.0; 3], point]);
            for _ in 0..random.below(4) {
                let (k, pivot) = ([256.0, 1.0 / 256.0, 1.0][random.below(3)], random.way().map(|x| 3.0 * x));
                after.scale(k, pivot);
                points = points.map(|p| less(p, pivot).map(|x| x * k));
                scale *= k;
                after.hold(&rules, random.way());
            }
            // The same pieces by their marks, those that are drawn from either (all but at the pixel's edge)
            let picked = |place: &Place, eye: V3, scale: f64| {
                let ask =
                    Ask { place: place.clone(), eye, reach: 30.0 * scale, thin: 0.02, least: 1e-3 * scale, most: MOST };
                let solids = pick(&rules, &ask).solids.into_iter();
                let far = move |s: &Shown| s.distance() / scale;
                let thick = move |s: &Shown| 2.0 * s.radii[0].max(s.radii[1]) / scale;
                let drawn = solids.filter(move |s| far(s) < 29.0 && thick(s) > 0.021 * far(s));
                let mut marks: Vec<(u32, u32)> = drawn.map(|s| (s.mark, (1e4 * far(&s)).round() as u32)).collect();
                marks.sort();
                marks
            };
            let (here, there) = (picked(before.place(), [0.0; 3], 1.0), picked(&after, points[0], scale));
            let marks = |of: &[(u32, u32)]| of.iter().map(|m| m.0).collect::<Vec<u32>>();
            assert_eq!(marks(&here), marks(&there), "seed {seed}, {up} up and {down} down");
            marked += here.len();
            let (origin, by) = after.finds(&rules, before.place());
            assert_eq!(by, scale, "seed {seed}");
            for (told, exact) in [origin, along(origin, point, by)].iter().zip(points) {
                let off = length(less(*told, exact));
                assert!(off < 1e-12 * (1.0 + length(exact)), "seed {seed}: {told:?}, not {exact:?}");
            }
        }
    }
    assert!(marked > 100, "{marked}");
}

/// A design made in Blender: its rules as the add-on exported them, and where Blender's preview drew each piece (a
/// matrix of its floats, row by row), by the add-on's tools/copies_check.py --record
#[test]
fn blender_s_preview_has_every_piece_where_the_engine_has_it() {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../vectors/engine/copies_blender.json");
    let told: Value = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    let rules = Rules::from_settings(&told["rules"]).unwrap();
    let home = Address::home(&rules);
    let (mut deepest, mut mirrored) = (0, 0);
    let pieces = told["pieces"].as_array().unwrap();
    for piece in pieces {
        let address = Address::from_state(&rules, &json!({ "up": 0, "down": piece["ids"] })).unwrap();
        assert_eq!(address.piece().kind(&rules).name, piece["kind"].as_str().unwrap());
        let (at, turn, size) = home.between(&rules, &address);
        let (at, size) = (at.floats(), size.float());
        let blender: Vec<f64> = piece["place"].as_array().unwrap().iter().map(|x| x.as_f64().unwrap()).collect();
        for (j, k) in (0..12).map(|n| (n / 4, n % 4)) {
            let ours = if k < 3 { size * turn[j][k] } else { at[j] };
            let theirs = blender[4 * j + k];
            assert!((ours - theirs).abs() < 1e-4 * size.max(0.05 * length(at)), "{piece}: {ours}, Blender {theirs}");
        }
        let across = [
            turn[1][1] * turn[2][2] - turn[1][2] * turn[2][1],
            turn[1][2] * turn[2][0] - turn[1][0] * turn[2][2],
            turn[1][0] * turn[2][1] - turn[1][1] * turn[2][0],
        ];
        mirrored += (length(less(across, turn[0])) > 1.0) as usize;
        deepest = deepest.max(address.steps().1);
    }
    assert!(pieces.len() > 40 && mirrored > 10 && deepest == 3 && rules.kinds.len() == 3, "{mirrored} mirrored");
}

#[test]
fn each_piece_has_the_color_of_its_copy_or_its_kind() {
    let solid = |x: f64| json!({ "from": [x, 0, 0], "to": [x, 0, 1], "radii": [0.1, 0.05] });
    let mut marked = solid(1.0);
    marked["color"] = json!([0, 0, 1]);
    let copy = |id: &str| json!({ "id": id, "kind": "a", "position": [0, 0, 2], "turn": [1, 0, 0, 0], "scale": 0.1 });
    let mut green = copy("green");
    green["color"] = json!([0, 1, 0]);
    green["position"] = json!([0, 2, 0]);
    let map = json!({
        "kinds": { "a": { "color": [1, 0, 0], "solids": [solid(0.0), marked], "copies": [copy("as it is"), green] } },
        "home": "a", "endless": false, "seed": 1,
    });
    let rules = Rules::from_settings(&map).unwrap();
    assert_eq!(rules.kinds[0].thickest, 0.1);
    let place = Place::new(&rules, ["0", "0", "5"], 1.0).unwrap();
    // (thick enough for the first and its copies alone, whole or by floats)
    for reach in [100.0, 6.0] {
        let ask = Ask { place: place.clone(), eye: [0.0; 3], reach, thin: 3e-3, least: 0.0, most: MOST };
        let solids = pick(&rules, &ask).solids;
        let mut colors: Vec<u32> = solids.iter().map(|s| s.color).collect();
        colors.sort();
        assert_eq!(colors, [0xff, 0xff, 0xff, 0xff00, 0xff0000, 0xff0000], "{reach}");
        // Two solids each, of a mark of its own
        let mut marks: Vec<u32> = solids.iter().map(|s| s.mark).collect();
        marks.sort();
        assert!(marks.chunks(2).all(|two| two[0] == two[1]) && marks[1] < marks[2] && marks[3] < marks[4], "{marks:?}");
    }
}

/// Of more solids than a host draws it has the widest, whichever were found first, and as the eye flies on how
/// wide the last of them is goes smoothly: none jumps in and out
#[test]
fn a_map_too_dense_to_draw_is_drawn_coarser() {
    let of = |scales: &[f64]| Rules::from_settings(&tree(scales, false, 5)).unwrap();
    let [sparse, dense] = [of(&[0.75, 0.75]), of(&[0.7; 9])];
    let ask = |rules: &Rules, up: f64, thin: f64, most: usize| {
        let place = Place::new(rules, ["0", "0", &format!("{up}")], 1.0).unwrap();
        Ask { place, eye: [0.0; 3], reach: 100.0, thin, least: 0.0, most }
    };
    let mut before: Option<f64> = None;
    for step in 0..12 {
        let up = 6.0 * 0.99f64.powi(step);
        let picked = pick(&sparse, &ask(&sparse, up, 1e-3, 3000));
        let (solids, thin) = (picked.solids.len(), picked.thin);
        assert!(thin > 1e-3 && (3000..3100).contains(&solids), "{up}: {solids} at {thin}");
        assert!(before.is_none_or(|before| (thin / before).ln().abs() < 0.03), "{up}: {thin} after {before:?}");
        before = Some(thin);
        let every = pick(&sparse, &ask(&sparse, up, thin, 1_000_000));
        assert_eq!((every.solids.len(), every.thin), (solids, thin));
    }
    // (so dense that there's no end to looking at it)
    let picked = pick(&dense, &ask(&dense, 6.0, 1e-4, MOST));
    assert!(picked.thin > 1e-4 && picked.solids.len() > 1000, "{} at {}", picked.solids.len(), picked.thin);
}

/// A dive into the thick of the Pythagoras tree at a big window's pixels: nothing that's drawn ahead goes away again. It
/// would without the file's finest, as there's more there than a host draws
/// The fractal city is as full as what's drawn at once allows: on dives at its walls all it has down to its `finest` is
/// drawn at every depth, so nothing ahead goes away again for what comes in
#[test]
fn the_city_is_all_drawn_however_deep() {
    let text = std::fs::read_to_string("../../vectors/maps/fractal_city.copies.json").unwrap();
    let map: Value = serde_json::from_str(&text).unwrap();
    let rules = Arc::new(Rules::from_settings(&map["rules"]).unwrap());
    let mut random = Random(97);
    let (mut most, mut views) = (0, 0);
    for _ in 0..6 {
        // (from over the whole of it, down on some roof, wall or street)
        let from = [random.between(-1.4, 1.4), random.between(-1.4, 1.4), random.between(0.2, 1.8)];
        let mut flown = flown(&rules, from, 1.0);
        if flown.inside([0.0; 3]).is_some() {
            continue;
        }
        for step in 0..14 {
            let (off, way) = flown.measure([0.0; 3], 0.0).unwrap();
            let ask = Ask {
                place: flown.place().clone(),
                eye: [0.0; 3],
                reach: 1e4 * off,
                thin: 1e-3,
                least: 0.0,
                most: 120_000,
            };
            let picked = pick(&rules, &ask);
            assert_eq!(picked.thin, rules.finest, "{from:?}, step {step}: {} solids", picked.solids.len());
            (most, views) = (most.max(picked.solids.len()), views + 1);
            // (aside by some of it too, or it would be a corner's own view again and again)
            let aside = random.way().map(|x| 0.3 * off * x);
            flown.rescale(4.0, along(aside, way, 0.75 * off));
            flown.hold([0.0; 3]);
        }
    }
    // (more in some than a map of other solids may have: boxes alone are drawn twice as many)
    assert!(views > 40 && most > 120_000, "{views} views, up to {most} solids");
}

#[test]
fn what_is_ahead_in_the_thick_of_the_tree_stays() {
    let text = std::fs::read_to_string("../../vectors/maps/pythagoras.copies.json").unwrap();
    let map: Value = serde_json::from_str(&text).unwrap();
    let mut without = map["rules"].clone();
    without.as_object_mut().unwrap().remove("finest");
    let state = json!({
        "piece": {"down": ["big", "big", "big", "big", "big"], "up": 0}, "bits": 106, "unit": "0.512", "exponent": -10,
        "center": ["-39c348ac04b4e5f9fc9a5a2bf00", "181499a5ae061fb1af170a54968", "-e7ddf64583723f36732fdea6130"],
    });
    let (way, far) = ([-0.8519851145169232, 0.5133182926917639, 0.10308101197406853], 27.2828);
    // (a box's middle, for an eye there)
    let middle = |shown: &Shown, eye: V3| {
        let Form::Block(half) = shown.form else { panic!("not a box") };
        let (out, axis) = (shown.out, shown.axis);
        let across = [0, 1, 2].map(|k| out[(k + 1) % 3] * axis[(k + 2) % 3] - out[(k + 2) % 3] * axis[(k + 1) % 3]);
        let above = [shown.away + half[0], shown.along[0] + half[1], shown.along[1] + half[2]];
        [0, 1, 2].map(|k| eye[k] - above[0] * out[k] - above[1] * axis[k] - above[2] * across[k])
    };
    let gone = |rules: &Value| {
        let rules = Rules::from_settings(rules).unwrap();
        let place = Place::from_state(&rules, &state).unwrap();
        let (mut before, mut gone): (Vec<(u32, V3)>, usize) = (Vec::new(), 0);
        for step in 0..8 {
            let eye = way.map(|x| x * far * (1.0 - 0.9f64.powi(step)));
            let ask = Ask { place: place.clone(), eye, reach: 5.0e4, thin: 0.0013, least: 0.0, most: 120_000 };
            let now: Vec<(u32, V3)> =
                pick(&rules, &ask).solids.iter().map(|box_| (box_.mark, middle(box_, eye))).collect();
            let there: HashSet<u32> = now.iter().map(|(mark, _)| *mark).collect();
            let ahead = |x: V3| (0..3).map(|k| (x[k] - eye[k]) * way[k]).sum::<f64>() > 0.8 * length(less(x, eye));
            gone += before.iter().filter(|(mark, x)| ahead(*x) && !there.contains(mark)).count();
            before = now;
        }
        gone
    };
    assert_eq!(gone(&map["rules"]), 0);
    assert!(gone(&without) > 100);
}

/// Some kind with a whole shape (cells.rs): a cube of 2 or 3 to a side or a tetrahedron, some of its places taken, each
/// with a shade of its own
fn dust(random: &mut Random, endless: bool) -> Rules {
    let (shape, factor, faces) = [("cube", 2, 6), ("cube", 3, 6), ("tetra", 2, 4)][random.below(3)];
    let places: Vec<V3> = match shape {
        "cube" => (0..factor * factor * factor)
            .map(|digit| [digit / factor / factor, digit / factor % factor, digit % factor])
            .map(|digit| digit.map(|d| (d as f64 + 0.5) / factor as f64 - 0.5))
            .collect(),
        _ => vec![[-0.25, -0.25, -0.25], [0.25, 0.25, -0.25], [0.25, -0.25, 0.25], [-0.25, 0.25, 0.25]],
    };
    let odds = random.between(0.3, 1.0);
    let mut kept: Vec<usize> = (0..places.len()).filter(|_| random.float() < odds).collect();
    while kept.len() < 2 {
        kept = vec![random.below(places.len()), random.below(places.len())];
        kept.dedup();
    }
    if shape == "cube" && kept.len() == places.len() {
        // (a solid cube can't be climbed without end: it'd be all there is)
        kept.pop();
    }
    let copy = |digit: &usize| {
        let shade = [0.99 - 0.03 * *digit as f64; 3];
        json!({"id": format!("c{digit}"), "kind": "cell", "position": places[*digit], "turn": [1.0, 0.0, 0.0, 0.0],
            "scale": 1.0 / factor as f64, "color": shade})
    };
    let colors = (0..faces).map(|face| [0.1 * face as f64, 0.5, 0.5]).collect::<Vec<_>>();
    let copies = kept.iter().map(copy).collect::<Vec<_>>();
    let pixels = random.between(4.0, 20.0);
    let cell = json!({"whole": {"shape": shape, "colors": colors, "pixels": pixels}, "copies": copies});
    let map = json!({"kinds": {"cell": cell}, "home": "cell", "endless": endless, "seed": 1 + random.below(1000)});
    Rules::from_settings(&map).unwrap()
}

/// What a shader is told of a lattice: the Cantor cubes', worked out by hand, each number a cube's side of 27 thirds of
/// thirds, a bit where a copy may be by the first none, one, two and three levels, and one past the end
#[test]
fn a_shader_is_told_which_places_have_a_copy() {
    let defines = |shape: &str, factor: usize, places: Vec<V3>| {
        let copy = |at: &V3| {
            json!({"id": format!("{at:?}"), "kind": "cell", "position": at, "turn": [1.0, 0.0, 0.0, 0.0],
                "scale": 1.0 / factor as f64})
        };
        let colors = vec![[0.5; 3]; if shape == "cube" { 6 } else { 4 }];
        let copies = places.iter().map(copy).collect::<Vec<_>>();
        let cell = json!({"whole": {"shape": shape, "colors": colors}, "copies": copies});
        let map = json!({"kinds": {"cell": cell}, "home": "cell", "endless": false, "seed": 1});
        Rules::from_settings(&map).unwrap().kinds[0].whole.as_ref().unwrap().defines()
    };
    let corners = |far: f64| (0..8).map(|k| [4, 2, 1].map(|bit| if k & bit == 0 { -far } else { far })).collect();
    let mut cantor: Vec<V3> = corners(1.0 / 3.0);
    let sides = ["0xfffffff", "0xffc01ff", "0xf1c01c7", "0xd140145"].map(|x| format!("uvec3({x}u, {x}u, {x}u)"));
    let sides = sides.join(", ");
    let told = format!(
        "#define KEPT 0x5140145\n#define FACTOR 3\n#define LEVELS 3\n#define CELLS 27\n#define UP {{ {sides} }}\n\
         #define DOWN {{ {sides} }}\n"
    );
    assert_eq!(defines("cube", 3, cantor.clone()), told);
    // One corner gone: its place is a gap no side tells of
    cantor.pop();
    assert_eq!(defines("cube", 3, cantor), told.replace("0x5140145", "0x1140145") + "#define HOLES\n");
    let tetra = vec![[-0.25, -0.25, -0.25], [0.25, 0.25, -0.25], [0.25, -0.25, 0.25], [-0.25, 0.25, 0.25]];
    assert_eq!(defines("tetra", 2, tetra), "#define KEPT 0xf\n");
}

/// Where a ray from the eye first meets a piece of a kind with a whole shape, everything in it looked at: its middle is
/// at from there, and size long its side
fn into_dust(rules: &Rules, kind: usize, at: V3, turn: &M3, size: f64, way: V3, thin: f64) -> Option<f64> {
    let whole = rules.kinds[kind].whole.as_ref().unwrap();
    let (x, along_) = (back(turn, at).map(|x| -x / size), back(turn, way));
    let (mut enters, mut leaves) = (f64::NEG_INFINITY, f64::INFINITY);
    for (out, far) in (0..whole.shape.faces()).map(|face| whole.shape.plane(face)) {
        let dot = |a: V3, b: V3| (0..3).map(|k| a[k] * b[k]).sum::<f64>();
        let (left, slope) = (far - dot(out, x), dot(out, along_));
        if slope < 0.0 { enters = enters.max(left / slope) } else { leaves = leaves.min(left / slope) }
    }
    if enters >= leaves || leaves < 0.0 {
        return None;
    }
    if size < whole.pixels * thin * length(at) {
        return Some(enters * size);
    }
    let copies = rules.kinds[kind].spots.iter().filter_map(|spot| {
        let at = along(at, turned(turn, spot.at), size);
        into_dust(rules, kind, at, turn, size * spot.scale, way, thin)
    });
    copies.min_by(f64::total_cmp)
}

#[test]
fn a_ray_into_the_dust_meets_the_first_speck_a_few_pixels_wide() {
    let (mut met, mut missed) = (0, 0);
    for seed in seeds(171) {
        let mut random = Random(seed);
        for map in 0..20 {
            let rules = Arc::new(dust(&mut random, false));
            let straight = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
            let p = random.way().map(|x| x * random.between(0.0, 2.5));
            let unit = 10f64.powf(random.between(-3.0, 1.0));
            let flown = flown(&rules, p, unit);
            let thin = 10f64.powf(random.between(-3.0, -1.5));
            let ask =
                Ask { place: flown.place().clone(), eye: [0.0; 3], reach: 10.0 / unit, thin, least: 0.0, most: MOST };
            let picked = pick(&rules, &ask);
            assert!(picked.solids.is_empty() && (picked.nearest == 0.0 || !picked.cells.is_empty()));
            if picked.nearest <= 1e-6 / unit {
                continue;
            }
            for ray in 0..50 {
                // (some way, or toward some piece)
                let cell = picked.cells[random.below(picked.cells.len())];
                let way = along(cell.center, random.way(), 0.6 * cell.size);
                let way = if ray % 5 == 0 { random.way() } else { way.map(|x| x / length(way)) };
                let exact = into_dust(&rules, rules.home, p.map(|x| -x / unit), &straight, 1.0 / unit, way, thin);
                let cells = picked.cells.iter();
                let drawn = cells.filter_map(|c| into_dust(&rules, c.kind, c.center, &c.turn, c.size, way, thin));
                let drawn = drawn.min_by(f64::total_cmp);
                let seen = flown.seen([0.0; 3], way, thin, 10.0 / unit);
                let says = format!("seed {seed}, map {map}, ray {ray}: {exact:?}, drawn {drawn:?}, seen {seen:?}");
                match exact {
                    Some(exact) => {
                        met += 1;
                        let same = |t: Option<f64>| t.is_some_and(|t| (t - exact).abs() < 1e-9 * exact);
                        assert!(same(drawn) && same(seen), "{says}");
                    }
                    None => {
                        missed += 1;
                        assert!(drawn.is_none() && seen.is_none(), "{says}");
                    }
                }
            }
        }
    }
    assert!(met > 300 && missed > 100, "{met} met, {missed} missed");
}

/// Which digit's shade each wall of a piece has, by the digits of all that hold it from the top on: the first piece's
/// whose face it's on, that being the wall of all smaller ones there
fn walls(rules: &Rules, digits: &[usize]) -> u32 {
    let whole = rules.kinds[rules.home].whole.as_ref().unwrap();
    (0..whole.shape.faces()).fold(0, |all, face| {
        let on = |digit: usize| match whole.shape {
            Shape::Cube => {
                let along = digit / whole.factor.pow(2 - face as u32 / 2) % whole.factor;
                along == (face % 2) * (whole.factor - 1)
            }
            Shape::Tetra => digit != face,
        };
        let own = digits.iter().rev().find(|digit| !on(**digit)).map_or(PLAIN_WALL, |digit| *digit as u32);
        all | own << (5 * face)
    })
}

#[test]
fn a_wall_has_the_shade_of_the_biggest_piece_whose_face_it_is() {
    for seed in seeds(181) {
        let mut random = Random(seed);
        for map in 0..10 {
            let rules = Arc::new(dust(&mut random, false));
            let whole = rules.kinds[rules.home].whole.clone().unwrap();
            // An eye beside some piece some way down
            let (mut at, mut size) = ([0.0; 3], 1.0);
            for _ in 0..random.below(7) {
                let spot = &rules.kinds[rules.home].spots[random.below(whole.digits.len())];
                (at, size) = (along(at, spot.at, size), size * spot.scale);
            }
            let eye = along(at, random.way(), size * random.between(0.5, 1.5));
            let flown = flown(&rules, eye, 1.0);
            let picked = pick(
                &rules,
                &Ask { place: flown.place().clone(), eye: [0.0; 3], reach: 5.0, thin: 1e-3, least: 0.0, most: MOST },
            );
            if picked.nearest < 1e-6 {
                continue;
            }
            assert!(!picked.cells.is_empty());
            for cell in &picked.cells {
                // The digits down to it by where it is
                let middle = along(eye, cell.center, 1.0);
                let (mut digits, mut at, mut size) = (Vec::new(), [0.0; 3], 1.0);
                while size > 1.5 * cell.size {
                    let spots = &rules.kinds[rules.home].spots;
                    let far = |spot: usize| length(less(middle, along(at, spots[spot].at, size)));
                    let spot = (0..spots.len()).min_by(|a, b| far(*a).total_cmp(&far(*b))).unwrap();
                    digits.push(whole.digits[spot]);
                    (at, size) = (along(at, spots[spot].at, size), size * spots[spot].scale);
                }
                assert!(length(less(at, middle)) < 1e-9 && (size / cell.size - 1.0).abs() < 1e-9);
                assert_eq!(cell.walls, walls(&rules, &digits), "seed {seed}, map {map}, {digits:?}");
            }
        }
    }
}

/// Flown at the dust, step by step, each view picked anew, up in it and deep down: a piece that's drawn stays where it
/// is and has the same walls, and once it's its copies that are drawn, they're where the lattice has them, with walls
/// by its own
#[test]
fn dust_drawn_stays_as_it_is_on_the_way_in() {
    let (mut kept, mut opened, mut picks, mut coarse) = (0, 0, 0, 0);
    for seed in seeds(191) {
        let mut random = Random(seed);
        for (up, down) in [(0, 1), (0, 60), (5, 4), (40, 40)] {
            let rules = Arc::new(dust(&mut random, up > 0));
            let whole = rules.kinds[rules.home].whole.clone().unwrap();
            let spots = &rules.kinds[rules.home].spots;
            let mut flown = perch(&rules, up, down, &mut random);
            let mut before: Vec<Cell> = Vec::new();
            for step in 0..14 {
                let ask = Ask {
                    place: flown.place().clone(),
                    eye: [0.0; 3],
                    reach: 40.0,
                    thin: 1e-3,
                    least: 0.0,
                    most: MOST,
                };
                let picked = pick(&rules, &ask);
                if picked.nearest <= 0.0 {
                    break;
                }
                let says = format!("seed {seed}, {up} up and {down} down, step {step}");
                picks += 1;
                if picked.thin > ask.thin {
                    // (more than a host's to draw, with most of a lattice's places kept, more of them in a ball round
                    // the eye than go with its radius' square by far: coarser, by design)
                    let dimension = (spots.len() as f64).ln() / (whole.factor as f64).ln();
                    assert!(dimension > 2.4, "{says}: {} of {} places", spots.len(), whole.shades.len());
                    coarse += 1;
                    break;
                }
                // (no deeper to see into any than a host's shader goes: Whole::levels())
                for cell in &picked.cells {
                    let deepest = cell.size / (whole.factor as f64).powi(whole.levels() as i32);
                    let opens = whole.pixels / (whole.factor as f64).sqrt() * ask.thin;
                    let nearest = length(cell.center) - 0.8661 * cell.size;
                    assert!(deepest <= opens * nearest || cell.size < opens * length(cell.center), "{says}: {cell:?}");
                }
                // The copy in a piece that a smaller one is, so far down as that is
                let down_to = |big: &Cell, small: &Cell| {
                    let mut copy = *big;
                    while copy.size > 1.5 * small.size {
                        let at = |which: usize| along(copy.center, turned(&copy.turn, spots[which].at), copy.size);
                        let far = |which: usize| length(less(at(which), small.center));
                        let which = (0..spots.len()).min_by(|a, b| far(*a).total_cmp(&far(*b))).unwrap();
                        let own = walls(&rules, &[whole.digits[which]]);
                        let shades = (0..whole.shape.faces()).map(|face| {
                            let all = PLAIN_WALL << (5 * face);
                            all & if own & all == all { copy.walls } else { own }
                        });
                        copy.walls = shades.sum();
                        copy = Cell { center: at(which), size: copy.size * spots[which].scale, ..copy };
                    }
                    copy
                };
                let same = |a: &Cell, b: &Cell| {
                    // (near.rs's TWIG_OFF of the reach a pick goes to, in each of the two)
                    let off = 1e-7 * a.size + 2.0 * 1e-14 * 1.5 * ask.reach;
                    length(less(a.center, b.center)) < off && (a.size / b.size - 1.0).abs() < 1e-9
                };
                for cell in before.iter().step_by(1 + before.len() / 200).filter(|cell| length(cell.center) < 35.0) {
                    let mut there = 0;
                    for now in &picked.cells {
                        if length(less(cell.center, now.center)) > cell.size.max(now.size) {
                            continue;
                        }
                        let (big, small) = if cell.size >= now.size { (cell, now) } else { (now, cell) };
                        let copy = down_to(big, small);
                        if same(&copy, small) {
                            assert_eq!(copy.walls, small.walls, "{says}: {big:?} to {small:?}");
                            there += 1;
                            if big.size > 1.5 * small.size { opened += 1 } else { kept += 1 }
                        }
                    }
                    assert!(there > 0, "{says}: gone: {cell:?}");
                }
                let to = picked.cells[random.below(picked.cells.len())].center;
                let by = to.map(|x| x * (0.6 * picked.nearest / length(to)).min(0.5));
                before = picked.cells;
                before.iter_mut().for_each(|cell| cell.center = less(cell.center, by));
                flown.rescale(1.0, by);
                if step % 3 == 2 {
                    flown.hold([0.0; 3]);
                }
            }
        }
    }
    assert!(kept > 500 && opened > 50, "{kept} kept, {opened} opened");
    assert!(coarse * 20 <= picks, "{coarse} of {picks} picked coarser");
}

/// The dust's distance: never over what every piece looked at says, and as a flight is told it, near it and without a
/// jump
#[test]
fn dust_is_as_far_as_its_nearest_speck() {
    for seed in seeds(201) {
        let mut random = Random(seed);
        for map in 0..6 {
            let rules = Arc::new(dust(&mut random, false));
            let p = random.way().map(|x| x * random.between(0.0, 2.0));
            let flown = flown(&rules, p, 1.0);
            // The nearest corner of any piece down to one far smaller than it's away: some speck is there or by it
            let corners = |at: V3, size: f64| {
                let all = (0..8).map(move |k| [4, 2, 1].map(|bit| if k & bit == 0 { -0.5 } else { 0.5 }));
                all.map(move |corner| along(at, corner, size))
            };
            let mut exact = f64::INFINITY;
            let mut left: Vec<(V3, f64)> = vec![([0.0; 3], 1.0)];
            while let Some((at, size)) = left.pop() {
                let away: V3 = std::array::from_fn(|k| ((p[k] - at[k]).abs() - 0.5 * size).max(0.0));
                if length(away) >= exact {
                    continue;
                }
                if size < 1e-4 {
                    exact = corners(at, size).map(|c| length(less(p, c))).fold(0.0, f64::max).min(exact);
                    continue;
                }
                let mut copies = rules.kinds[rules.home].spots.iter().collect::<Vec<_>>();
                copies.sort_by(|a, b| {
                    let far = |spot: &V3| length(less(p, along(at, *spot, size)));
                    far(&b.at).total_cmp(&far(&a.at))
                });
                left.extend(copies.iter().map(|spot| (along(at, spot.at, size), size * spot.scale)));
            }
            if exact < 0.01 {
                continue;
            }
            let step = flown.step([0.0; 3], 1e-9);
            let (told, _) = flown.measure([0.0; 3], 1e-9).unwrap();
            let says = format!("seed {seed}, map {map}, {p:?}: {exact}, a step of {step}, told {told}");
            assert!(step <= exact && step > 0.97 * exact - 2e-4, "{says}");
            assert!(told > 0.9 * exact - 2e-4 && told < 1.1 * exact, "{says}");
        }
        // (the slow path of the test for trees)
        for (up, down) in [(0, 2), (0, 25), (3, 3)] {
            let rules = Arc::new(dust(&mut random, up > 0));
            let flown = perch(&rules, up, down, &mut random);
            let mut p = [0.0; 3];
            let Some((mut last, mut way)) = flown.measure(p, 1e-9) else { continue };
            for step in 0..300 {
                let by = last * 10f64.powf(random.between(-5.0, -0.7));
                way = along(way, random.way(), 0.5);
                way = way.map(|x| x / length(way));
                let to = along(p, way, by);
                let here = flown.measure(to, 1e-9).map_or(0.0, |(far, _)| far);
                let says = format!("seed {seed}, {up} up and {down} down, step {step}: {last} to {here} in {by}");
                assert!((here - last).abs() <= 1.05 * by + 1e-9 * last, "{says}");
                if here < 1e-4 {
                    way = way.map(|x| -x);
                    continue;
                }
                (p, last) = (to, here);
                if let (true, Some((_, there))) = (step % 7 == 0, flown.measure(p, 1e-9)) {
                    way = along(way, there, if here < 0.1 { -1.0 } else { 0.5 });
                }
            }
        }
    }
}

/// A digit fractal by its own rule, to hold its copies map against: space in cells, each split in `factor` along each
/// axis over and over, and a cell is there if its place in its parent, and each bigger one's in its own, is a kept one
struct Digits {
    factor: i64,
    kept: Vec<[i64; 3]>,
    cell: f64,
    /// Where the map's origin is on the lattice
    origin: [RBig; 3],
}

impl Digits {
    fn of(map: &Value) -> Digits {
        let settings = &map["endless"];
        let whole = |x: f64| RBig::from(IBig::from(x as i64));
        let steps = map["anchor"].as_str().unwrap().split(' ').map(|x| i64::from_str_radix(&x[2..], 16).unwrap());
        let origin = steps.map(|x| RBig::from(IBig::from(x)) * whole(settings["step"].as_f64().unwrap()));
        Digits {
            factor: settings["factor"].as_i64().unwrap(),
            kept: serde_json::from_value(settings["fractal"]["kept"].clone()).unwrap(),
            cell: settings["fractal"]["cell"].as_f64().unwrap(),
            origin: origin.collect::<Vec<_>>().try_into().unwrap(),
        }
    }

    /// A cell's size so many levels under the biggest drawn alone (bigger ones: under 0), exactly
    fn size(&self, level: i64) -> RBig {
        let split = RBig::from(IBig::from(self.factor).pow(level.unsigned_abs() as usize));
        let cell = RBig::from(IBig::from(self.cell as i64));
        if level < 0 { cell * split } else { cell / split }
    }

    /// The cell of a level that holds the map's origin
    fn home(&self, level: i64) -> [IBig; 3] {
        let size = self.size(level);
        self.origin.each_ref().map(|at| (at.clone() / &size).floor())
    }

    /// A cell's middle from the map's origin
    fn middle(&self, level: i64, cell: &[IBig; 3]) -> [f64; 3] {
        let (size, half) = (self.size(level), RBig::from_parts(IBig::ONE, 2u8.into()));
        std::array::from_fn(|k| {
            let from = (RBig::from(cell[k].clone()) + &half) * &size - &self.origin[k];
            quotient(from.numerator(), &IBig::from(from.denominator().clone()))
        })
    }

    /// Whether a cell is there. (Far enough up its place is 0 or -1 along each axis, and its parent's the same)
    fn alive(&self, cell: &[IBig; 3]) -> bool {
        let factor = IBig::from(self.factor);
        let mut cell = cell.clone();
        loop {
            let split = cell.each_ref().map(|x| x.div_rem_euclid(&factor));
            if !self.kept.iter().any(|kept| (0..3).all(|k| split[k].1 == IBig::from(kept[k]).unsigned_abs())) {
                return false;
            }
            if cell.iter().all(|x| *x == IBig::ZERO || *x == IBig::NEG_ONE) {
                return true;
            }
            cell = split.map(|(above, _)| above);
        }
    }
}

/// A digit fractal's file as it is, and as a copies map: the same cells are there, as far down as one cares to look
#[test]
fn a_digit_fractals_map_is_the_same_fractal_as_copies() {
    let text = std::fs::read_to_string("../../vectors/maps/sierpinski.fractal.json").unwrap();
    let sierpinski: Value = serde_json::from_str(&text).unwrap();
    // The Cantor cubes: the same file but for the lattice and its shape, a cube
    let mut cubes = sierpinski.clone();
    let corners = (0..8).flat_map(|k| [4, 2, 1].map(|bit| if k & bit == 0 { -0.5 } else { 0.5 })).collect::<Vec<_>>();
    let digits = (0..8).map(|k| [4, 2, 1].map(|bit| if k & bit == 0 { 0 } else { 2 })).collect::<Vec<_>>();
    let settings = &mut cubes["endless"];
    settings["factor"] = 3.into();
    settings["step"] = 729.0.into();
    settings["fractal"]["kept"] = json!(digits);
    settings["fractal"]["palette"] = json!((0..8).map(|k| [1.0 - 0.05 * k as f64; 3]).collect::<Vec<_>>());
    settings["fractal"]["closed"] = json!([{"kind": "box", "size": 0.5}]);
    cubes["anchor"] = "0x57ad7e1ea 0x57ad70df4 0x57ad7c062".into();
    cubes["shapes"]["closed"] = json!({
        "positions": corners,
        "faces": [[0, 1, 3, 2], [4, 5, 7, 6], [0, 1, 5, 4], [2, 3, 7, 6], [0, 2, 6, 4], [1, 3, 7, 5]],
        "tints": (0..6).map(|k| [0.1 * k as f64; 3]).collect::<Vec<_>>(),
    });
    for (name, map, shape) in [("sierpinski", sierpinski, Shape::Tetra), ("cubes", cubes, Shape::Cube)] {
        let digits = Digits::of(&map);
        let copies = copies_map(&map).unwrap();
        let rules = Arc::new(Rules::from_settings(&copies["rules"]).unwrap());
        assert_eq!(rules.kinds[rules.home].whole.as_ref().unwrap().shape, shape);
        let center = [0, 1, 2].map(|k| copies["center"][k].as_str().unwrap().to_string());
        let unit = copies["unit"].as_f64().unwrap();
        let flown = Flown::new(rules.clone(), Place::new(&rules, center.each_ref().map(|x| x.as_str()), unit).unwrap());
        let mut random = Random(211);
        let (mut there, mut empty) = (0, 0);
        for look in 0..300 {
            // A cell of some level about the view, one that's there or beside one
            let mut level = -12;
            while !digits.alive(&digits.home(level)) {
                level -= 1;
            }
            let mut cell = digits.home(level);
            for _ in 0..random.below(18) {
                let kept = digits.kept[random.below(digits.kept.len())];
                (cell, level) = (std::array::from_fn(|k| &cell[k] * digits.factor + kept[k]), level + 1);
            }
            if look % 3 > 0 {
                cell = cell.map(|k| k + random.below(3) as i64 - 1);
            }
            let size = digits.cell * (digits.factor as f64).powi(-level as i32);
            let alive = digits.alive(&cell);
            // Whether anything of the copies' is by its middle
            let step = flown.step(digits.middle(level, &cell), 1e-3 * size);
            if alive {
                there += 1
            } else {
                empty += 1
            }
            // (from its middle a cell that's there has a corner of a third 0.29 away, or an edge of a half
            // tetrahedron 0.36; an empty one has nothing nearer than its sides, half of it away)
            let told = step < 0.45 * size;
            assert_eq!(alive, told, "{name}, look {look}, level {level}, {cell:?}: {step} in a cell of {size}");
        }
        assert!(there > 50 && empty > 50, "{name}: {there} there, {empty} not");
    }
}
