//! Endless rooms ([`eternal_return_engine::rooms`]): the right-angled dodecahedron against its own numbers worked out
//! exactly in Q(sqrt 5), and it, a room with two six-sided walls and a flat box against what must hold in any: the same
//! room by every way there, nothing changed by crossing a wall, the nearest beam of all, no jump in how far it is. Then
//! what's drawn (rooms::beams, rooms::sight): the beams' surface against its own drawing, and the picture against sight
//! lines followed step by step through the rooms. Last, points kept (rooms::marks): the way back to them from anywhere,
//! what a ray points at, and going round one.

use dashu::base::BitTest;
use dashu::integer::{IBig, UBig};
use dashu::rational::RBig;
use eternal_return_engine::numbers::Q5;
use eternal_return_engine::rooms::beams::{Beams, Drawn};
use eternal_return_engine::rooms::marks::Mark;
use eternal_return_engine::rooms::sight::{Seen, Sight, side};
use eternal_return_engine::rooms::{Address, Place, Point, Pose, Room, Space};
use std::collections::{HashMap, HashSet};

type V3 = [f64; 3];

/// A fixed pseudo-random walk
struct Random(u64);

impl Random {
    fn next(&mut self) -> f64 {
        self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        (self.0 >> 11) as f64 / (1u64 << 53) as f64
    }

    fn below(&mut self, n: usize) -> usize {
        (self.next() * n as f64) as usize
    }

    /// Any way, every one as likely, 1 long
    fn way(&mut self) -> V3 {
        loop {
            let v = [0; 3].map(|_| 2.0 * self.next() - 1.0);
            let long = length(v);
            if long > 0.1 && long < 1.0 {
                return v.map(|x| x / long);
            }
        }
    }
}

fn length(v: V3) -> f64 {
    (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt()
}

/// The dodecahedron's walls' ways, (0, +-1, +-phi) and its turns
fn ways() -> Vec<V3> {
    let phi = (1.0 + 5f64.sqrt()) / 2.0;
    let mut ways = vec![];
    for a in [1.0, -1.0] {
        for b in [phi, -phi] {
            ways.extend([[0.0, a, b], [b, 0.0, a], [a, b, 0.0]]);
        }
    }
    ways
}

/// The regular dodecahedron at the size its walls meet at right angles: sinh^2 of a wall's distance is phi / 2
fn dodecahedron() -> Room {
    let phi = (1.0 + 5f64.sqrt()) / 2.0;
    let walls: Vec<_> = ways().into_iter().map(|way| (way, (phi / 2.0).sqrt().asinh())).collect();
    Room::new(Space::Curved, &walls).unwrap()
}

/// Two n-sided walls, n five-sided ones round each: n = 5 is the dodecahedron, any more are right-angled rooms too
/// (Löbell's). How far the walls are and lean, from their right angles.
fn tower(n: usize) -> Result<Room, String> {
    let turn = std::f64::consts::TAU / n as f64;
    let lean = (((turn / 2.0).cos() - turn.cos()) / 2.0).sqrt().atan();
    let side = (lean.cos().powi(2) * (turn / 2.0).cos() - lean.sin().powi(2)).sqrt().atanh();
    let end = (lean.sin() / side.tanh()).atanh();
    let mut walls = vec![([0.0, 0.0, 1.0], end), ([0.0, 0.0, -1.0], end)];
    for k in 0..n {
        for (up, half) in [(1.0, 0.0), (-1.0, 0.5)] {
            let angle = (k as f64 + half) * turn;
            walls.push(([lean.cos() * angle.cos(), lean.cos() * angle.sin(), up * lean.sin()], side));
        }
    }
    Room::new(Space::Curved, &walls)
}

const BOX: V3 = [10.0, 15.0, 6.0];

/// A flat box, its walls these far from its middle, times as big: 0 and 1 along x, 2 and 3 along y, 4 and 5 along z
fn flat(times: f64) -> Room {
    let walls = [0, 1, 2, 3, 4, 5].map(|i| {
        let mut way = [0.0; 3];
        way[i / 2] = if i % 2 == 0 { 2.0 } else { -2.0 };
        (way, BOX[i / 2] * times)
    });
    Room::new(Space::Flat, &walls).unwrap()
}

/// Every kind, by name, and about how big: the distance from its middle to a wall
fn rooms() -> Vec<(&'static str, Room, f64)> {
    vec![("dodecahedron", dodecahedron(), 0.8), ("tower", tower(6).unwrap(), 1.0), ("box", flat(1.0), 10.0)]
}

// ----- the space's own math, written again for the tests -----

/// How far beyond a wall a point is (less than 0: inside), in the wall's own numbers
fn beyond(wall: &Point, p: &Point) -> f64 {
    (0..4).map(|k| wall[k] * p[k]).sum()
}

fn mirrored(room: &Room, wall: usize, p: &Point) -> Point {
    let (wall, past) = (&room.walls[wall], beyond(&room.walls[wall], p));
    let w = if room.space == Space::Curved { -wall[3] } else { 0.0 };
    [p[0] - 2.0 * past * wall[0], p[1] - 2.0 * past * wall[1], p[2] - 2.0 * past * wall[2], p[3] - 2.0 * past * w]
}

/// A room's point in the first room's numbers
fn from_home(room: &Room, address: &Address, p: &Point) -> Point {
    address.walls().iter().rev().fold(*p, |p, &wall| mirrored(room, wall as usize, &p))
}

/// A point of the first room's numbers in a room's
fn in_room(room: &Room, address: &Address, p: &Point) -> Point {
    address.walls().iter().fold(*p, |p, &wall| mirrored(room, wall as usize, &p))
}

fn middle() -> Point {
    [0.0, 0.0, 0.0, 1.0]
}

fn off(a: &Pose, b: &Pose) -> f64 {
    (0..16).map(|k| (a[k / 4][k % 4] - b[k / 4][k % 4]).abs()).fold(0.0, f64::max)
}

/// To the middle of the room beyond a wall, some steps on the way
fn through(place: &mut Place, room: &Room, wall: usize) {
    let mut address = place.address.clone();
    address.cross(room, wall);
    let way = place.way(room, &mirrored(room, wall, &middle()));
    for _ in 0..7 {
        place.step(room, way.map(|x| x / 7.0));
    }
    assert_eq!(place.address, address, "through wall {wall}: the room beyond it");
}

/// Somewhere in the first room, any place as likely as in a ball round it
fn somewhere(room: &Room, random: &mut Random, size: f64) -> Place {
    loop {
        let (way, far) = (random.way(), 1.6 * size * random.next().cbrt());
        let mut place = Place::default();
        place.step(room, way.map(|x| x * far));
        if place.address == Address::default() {
            return place;
        }
    }
}

// ----- the dodecahedron exactly -----

fn whole(a: i32, b: i32) -> Q5 {
    // a + b phi = a + b / 2 + b / 2 sqrt 5
    let half = RBig::from_parts(IBig::from(b), UBig::from(2u8));
    Q5::new(RBig::from(a) + &half, half)
}

/// The walls in whole numbers a + b phi: (0, +-1, +-phi; 1) and its turns, by the product x^2 + y^2 + z^2 - phi w^2
/// (every number times what its own space's is, w's by sqrt phi more), in ways()' order
fn exact_walls() -> Vec<[Q5; 4]> {
    ways()
        .iter()
        .map(|way| {
            let [x, y, z] = way.map(|v| match v.abs() {
                0.0 => whole(0, 0),
                1.0 => whole(v as i32, 0),
                _ => whole(0, v.signum() as i32),
            });
            [x, y, z, whole(1, 0)]
        })
        .collect()
}

fn exact_product(a: &[Q5; 4], b: &[Q5; 4]) -> Q5 {
    let flat = a[0].mul(&b[0]).add(&a[1].mul(&b[1])).add(&a[2].mul(&b[2]));
    flat.sub(&Q5::phi().mul(&a[3]).mul(&b[3]))
}

/// The middle of the room at an address, exactly: the first one's, mirrored across each wall (each has 2 for its
/// product with itself, so the mirror image is v less v's product with it times it)
fn exact_middle(walls: &[[Q5; 4]], crossed: &[u8]) -> [Q5; 4] {
    let mut v = [whole(0, 0), whole(0, 0), whole(0, 0), whole(1, 0)];
    for &wall in crossed.iter().rev() {
        let wall = &walls[wall as usize];
        let past = exact_product(&v, wall);
        v = std::array::from_fn(|k| v[k].sub(&past.mul(&wall[k])));
    }
    v
}

#[test]
fn the_dodecahedrons_walls_are_the_whole_numbers_ones() {
    let (room, walls) = (dodecahedron(), exact_walls());
    assert_eq!((room.walls.len(), room.beams.len()), (12, 30));
    for i in 0..12 {
        for j in 0..12 {
            let exact = exact_product(&walls[i], &walls[j]);
            let meets = room.beams.contains(&[i.min(j), i.max(j)]);
            assert_eq!(exact == whole(0, 0), meets, "walls {i} and {j}");
            if i == j {
                assert_eq!(exact, whole(2, 0));
            }
        }
        let float = [0, 1, 2, 3].map(|k| walls[i][k].float() / 2f64.sqrt());
        let scaled = [float[0], float[1], float[2], -float[3] * Q5::phi().float().sqrt()];
        assert!((0..4).all(|k| (scaled[k] - room.walls[i][k]).abs() < 1e-15), "wall {i}");
    }
    // Six-sided ends: 12 five-sided walls more. Five-sided ones: the dodecahedron again
    let (five, six) = (tower(5).unwrap(), tower(6).unwrap());
    assert_eq!((five.walls.len(), five.beams.len()), (12, 30));
    assert_eq!((six.walls.len(), six.beams.len()), (14, 36));
    assert!(five.walls.iter().all(|wall| (wall[3] - room.walls[0][3]).abs() < 1e-14), "every wall as far");
}

#[test]
fn a_thousand_windows_out_and_back() {
    let (room, walls) = (dodecahedron(), exact_walls());
    let mut random = Random(1);
    let mut place = Place::default();
    let mut crossed: Vec<u8> = vec![];
    // What the way there turned the drone's own x, y and z, exactly: from middle to middle a room's numbers are turned
    // into the next one's by the plain mirror image across a plane through the middle, x - 2 (x . e) e / (2 + phi).
    // Times 5 it's in whole numbers, 1 / (2 + phi) being (3 - phi) / 5
    let mut turned: [[Q5; 3]; 3] = std::array::from_fn(|i| std::array::from_fn(|k| whole((i == k) as i32, 0)));
    while crossed.len() < 1000 {
        let wall = random.below(12);
        if crossed.last() == Some(&(wall as u8)) {
            continue;
        }
        through(&mut place, &room, wall);
        crossed.push(wall as u8);
        let e = &walls[wall];
        turned = turned.map(|v| {
            let along = v[0].mul(&e[0]).add(&v[1].mul(&e[1])).add(&v[2].mul(&e[2])).mul(&whole(6, -2));
            std::array::from_fn(|k| v[k].scale(&RBig::from(5)).sub(&along.mul(&e[k])))
        });
    }
    let fives = RBig::from_parts(IBig::ONE, UBig::from(5u8).pow(1000));
    for i in 0..3 {
        for k in 0..3 {
            let exact = turned[i][k].scale(&fives).float();
            assert!((place.pose[i][k] - exact).abs() < 1e-11, "carried way {i}: {} for {exact}", place.pose[i][k]);
        }
    }
    assert!((0..4).all(|k| (place.pose[3][k] - middle()[k]).abs() < 1e-13), "{:?}: in the middle", place.pose[3]);
    // The address is the same room as the crossings one after another, by its middle in whole numbers
    let far = exact_middle(&walls, &crossed);
    assert_eq!(exact_middle(&walls, place.address.walls()), far);
    assert!(place.address.walls().len() > 500, "{} windows away", place.address.walls().len());
    assert!(far[3].a.numerator().bit_len() > 1000, "hundreds of digits away");
    for &wall in crossed.iter().rev() {
        through(&mut place, &room, wall as usize);
    }
    assert_eq!(place.address, Address::default(), "home");
    assert!(off(&place.pose, &Place::default().pose) < 1e-11, "{:?}: as it left", place.pose);
}

/// The rooms no more than so many windows away, by windows: every room's neighbors, those not met before
fn by_windows(room: &Room, windows: usize) -> Vec<Vec<Address>> {
    let mut seen = HashSet::from([Address::default()]);
    let mut layers = vec![vec![Address::default()]];
    for _ in 0..windows {
        let mut layer = vec![];
        for from in layers.last().unwrap() {
            for wall in 0..room.walls.len() {
                let mut to = from.clone();
                to.cross(room, wall);
                if seen.insert(to.clone()) {
                    layer.push(to);
                }
            }
        }
        layers.push(layer);
    }
    layers
}

#[test]
fn a_room_has_one_address_and_an_address_one_room() {
    // As many rooms a number of windows away as the walls' meetings say (a group made by mirrors at right angles: the
    // counts' series is 1 over the sum of (-t / (1 + t))^k over every k walls that all meet, none, one, two or three)
    for (name, room, _) in rooms() {
        let n = room.walls.len();
        let meets = |i: usize, j: usize| room.beams.contains(&[i.min(j), i.max(j)]);
        let corners = room.beams.iter().map(|&[i, j]| (j + 1..n).filter(|&k| meets(i, k) && meets(j, k)).count());
        let sums = [1, n as i64, room.beams.len() as i64, corners.sum::<usize>() as i64];
        // (1 + t)^3 over sums[0] (1 + t)^3 - sums[1] t (1 + t)^2 + sums[2] t^2 (1 + t) - sums[3] t^3
        let below = [1, 3 - sums[1], 3 - 2 * sums[1] + sums[2], 1 - sums[1] + sums[2] - sums[3]];
        let mut series = vec![];
        for k in 0..5usize {
            let above = [1, 3, 3, 1].get(k).copied().unwrap_or(0);
            series.push(above - (1..=k.min(3)).map(|i| below[i] * series[k - i]).sum::<i64>());
        }
        let layers = by_windows(&room, 4);
        let counts: Vec<i64> = layers.iter().map(|layer| layer.len() as i64).collect();
        assert_eq!(counts, series, "{name}");
        for (windows, layer) in layers.iter().enumerate() {
            assert!(layer.iter().all(|address| address.walls().len() == windows), "{name}: the fewest windows");
        }
        if name == "dodecahedron" {
            assert_eq!(counts, [1, 12, 102, 812, 6402]);
            let walls = exact_walls();
            let middles: HashSet<String> =
                layers.iter().flatten().map(|a| format!("{:?}", exact_middle(&walls, a.walls()))).collect();
            assert_eq!(middles.len(), 1 + 12 + 102 + 812 + 6402, "every address a room of its own");
        }
        if name == "box" {
            // A lattice: whole boxes along x, y and z, as many windows as they add up to
            let mut places = HashSet::new();
            for address in layers.iter().flatten() {
                let to = from_home(&room, address, &middle());
                let boxes = [0, 1, 2].map(|k| (to[k] / (2.0 * BOX[k])).round() as i64);
                assert!((0..3).all(|k| (to[k] - boxes[k] as f64 * 2.0 * BOX[k]).abs() < 1e-12));
                assert_eq!(boxes.iter().map(|b| b.unsigned_abs() as usize).sum::<usize>(), address.walls().len());
                assert!(places.insert(boxes), "{boxes:?} twice");
            }
        }
    }
}

#[test]
fn every_order_of_the_same_crossings_is_one_address() {
    let mut random = Random(2);
    for (name, room, _) in rooms() {
        let n = room.walls.len();
        let address = |crossed: &[usize]| {
            let mut address = Address::default();
            crossed.iter().for_each(|&wall| address.cross(&room, wall));
            address
        };
        let mut changed = 0;
        for _ in 0..200 {
            let mut crossed: Vec<usize> = (0..40).map(|_| random.below(n)).collect();
            let first = address(&crossed);
            for _ in 0..200 {
                let at = random.below(crossed.len() - 1);
                let (i, j) = (crossed[at], crossed[at + 1]);
                if room.beams.contains(&[i.min(j), i.max(j)]) {
                    // Round the beam the other way
                    crossed.swap(at, at + 1);
                    changed += 1;
                } else if random.next() < 0.1 {
                    // Through a window and back
                    let wall = random.below(n);
                    crossed.splice(at..at, [wall, wall]);
                }
            }
            assert_eq!(address(&crossed), first, "{name}: {crossed:?}");
        }
        assert!(changed > 1000, "{name}: {changed} swaps");
    }
}

#[test]
fn round_a_beam_is_the_same_room_turned() {
    for (name, room, _) in rooms() {
        for &[i, j] in &room.beams {
            let mut place = Place::default();
            for wall in [i, j, i, j] {
                through(&mut place, &room, wall);
            }
            assert_eq!(place.address, Address::default(), "{name}: the fourth window is home's");
            let turn = ((place.pose[0][0] + place.pose[1][1] + place.pose[2][2] - 1.0) / 2.0).acos().to_degrees();
            // The dodecahedron's: the four sides' corners come 106.26 degrees short of a whole turn, by cos = -7 / 25
            match name {
                "dodecahedron" => assert!((turn - (-0.28f64).acos().to_degrees()).abs() < 1e-9, "turned {turn}"),
                "box" => assert_eq!(turn, 0.0),
                _ => assert!(turn > 10.0, "{name}: turned {turn}"),
            }
        }
    }
}

#[test]
fn straight_through_opposite_windows_comes_round_every_two_rooms() {
    for (name, room, _) in rooms() {
        for (wall, plane) in room.walls.iter().enumerate() {
            let opposite = room.walls.iter().position(|w| (0..3).all(|k| (w[k] + plane[k]).abs() < 1e-9));
            let Some(opposite) = opposite else { continue }; // (a tower's sides have none)
            let mut place = Place::default();
            let two = place.way(&room, &mirrored(&room, wall, &mirrored(&room, opposite, &middle())));
            for turn in 1..=4 {
                for _ in 0..50 {
                    place.step(&room, two.map(|x| x / 50.0));
                }
                assert_eq!(place.address.walls(), [wall as u8, opposite as u8].repeat(turn), "{name}");
                assert!(off(&place.pose, &Place::default().pose) < 1e-9, "{name}: the same view, {turn} times round");
            }
        }
    }
}

#[test]
fn crossing_a_wall_moves_nothing() {
    // A flight handed from room to room against the same one in the first room's numbers all the way, some four rooms
    // long (past that, in curved space, the first room's numbers run out of digits: why there are rooms)
    let mut random = Random(3);
    for (name, room, size) in rooms() {
        let mut crossings = 0;
        for _ in 0..60 {
            let mut place = somewhere(&room, &mut random, size);
            let mut whole = place.pose;
            let mut way = random.way();
            for _ in 0..400 {
                let aim = random.way();
                way = [0, 1, 2].map(|k| 0.95 * way[k] + 0.1 * aim[k]);
                let long = length(way);
                let by = way.map(|x| x / long * 0.02 * size);
                let before = place.address.clone();
                place.step(&room, by);
                crossings += (place.address != before) as usize;
                whole = straight(&room, &whole, by);
                let same: Pose = place.pose.map(|column| from_home(&room, &place.address, &column));
                let most = whole.iter().flatten().fold(1.0f64, |most, x| most.max(x.abs()));
                assert!(off(&same, &whole) < 1e-9 * most, "{name}: {same:?} for {whole:?}");
            }
            assert!(room.walls.iter().all(|wall| beyond(wall, &place.pose[3]) < 1e-11), "{name}: inside its room");
        }
        assert!(crossings > 100, "{name}: {crossings} crossings");
    }
}

/// A pose moved straight along by in its own ways, in the numbers it's in: along a straight line p goes to
/// p cosh(d) + u sinh(d), the way u along it to u cosh(d) + p sinh(d), and the ways square to it stay
fn straight(room: &Room, pose: &Pose, by: V3) -> Pose {
    let far = length(by);
    if far == 0.0 {
        return *pose;
    }
    let u = by.map(|x| x / far);
    let along: Point = std::array::from_fn(|row| (0..3).map(|k| pose[k][row] * u[k]).sum());
    let p = pose[3];
    let (c, s, bend) = if room.space == Space::Curved { (far.cosh(), far.sinh(), 1.0) } else { (1.0, far, 0.0) };
    let mut moved = *pose;
    for row in 0..4 {
        moved[3][row] = p[row] * c + along[row] * s;
        for k in 0..3 {
            moved[k][row] += u[k] * (along[row] * (c - 1.0) + bend * p[row] * s);
        }
    }
    moved
}

#[test]
fn hovering_at_a_wall_a_beam_or_a_corner_settles_in_one_room() {
    let mut random = Random(8);
    let sizes = [("big box", flat(1e6), 1e7), ("small box", flat(1e-4), 1e-3)];
    for (name, room, size) in rooms().into_iter().chain(sizes) {
        let meet = |i: usize, j: usize| room.beams.contains(&[i.min(j), i.max(j)]);
        let mut spots: Vec<Vec<usize>> = (0..room.walls.len()).map(|wall| vec![wall]).collect();
        for &[i, j] in &room.beams {
            spots.push(vec![i, j]);
            spots.extend((j + 1..room.walls.len()).filter(|&k| meet(i, k) && meet(j, k)).map(|k| vec![i, j, k]));
        }
        for walls in spots {
            // Halfway to the room across them all: on each
            let mut place = Place::default();
            let across = walls.iter().fold(middle(), |p, &wall| mirrored(&room, wall, &p));
            place.step(&room, place.way(&room, &across).map(|x| x / 2.0));
            let on = walls.iter().all(|&wall| beyond(&room.walls[wall], &place.pose[3]).abs() < 1e-13 * size);
            assert!(on, "{name}: at {walls:?}");
            let mut changes = 0;
            for _ in 0..200 {
                let before = place.address.clone();
                place.step(&room, random.way().map(|x| x * 1e-14 * size));
                changes += (place.address != before) as usize;
            }
            assert!(changes <= walls.len(), "{name}: {changes} changes of room at {walls:?}");
        }
    }
}

#[test]
fn a_long_step_is_many_short_ones() {
    let mut random = Random(4);
    for (name, room, size) in rooms() {
        for _ in 0..300 {
            let start = somewhere(&room, &mut random, size);
            let far = 6.0 * size * random.next();
            let by = random.way().map(|x| x * far);
            let (mut one, mut many) = (start.clone(), start);
            one.step(&room, by);
            (0..200).for_each(|_| many.step(&room, by.map(|x| x / 200.0)));
            assert_eq!(one.address, many.address, "{name}: {far} along {by:?}");
            assert!(off(&one.pose, &many.pose) < 1e-9 * size, "{name}: {:?} for {:?}", one.pose, many.pose);
        }
    }
}

#[test]
fn a_long_flight_stays_square() {
    let mut random = Random(5);
    for (name, room, size) in rooms() {
        let mut place = Place::default();
        let mut way = random.way();
        for _ in 0..100_000 {
            let aim = random.way();
            way = [0, 1, 2].map(|k| 0.99 * way[k] + 0.05 * aim[k]);
            place.step(&room, way.map(|x| x * 0.05 * size));
        }
        let bend = if room.space == Space::Curved { 1.0 } else { 0.0 };
        for i in 0..3 {
            for j in 0..3 {
                let [a, b] = [place.pose[i], place.pose[j]];
                let product = a[0] * b[0] + a[1] * b[1] + a[2] * b[2] - bend * a[3] * b[3];
                assert!((product - (i == j) as i32 as f64).abs() < 1e-14, "{name}: ways {i} and {j}: {product}");
            }
        }
        let [x, y, z, w] = place.pose[3];
        assert!((w * w - bend * (x * x + y * y + z * z) - 1.0).abs() < 1e-14, "{name}: a point of the space");
        // Mirrored as its room is
        let [a, b, c, p] = place.pose;
        let minor = |i: usize, j: usize, k: usize| {
            a[i] * (b[j] * c[k] - b[k] * c[j]) - a[j] * (b[i] * c[k] - b[k] * c[i]) + a[k] * (b[i] * c[j] - b[j] * c[i])
        };
        let hand = p[3] * minor(0, 1, 2) - p[2] * minor(0, 1, 3) + p[1] * minor(0, 2, 3) - p[0] * minor(1, 2, 3);
        assert_eq!(hand < 0.0, place.address.mirrored(), "{name}: {hand}");
        assert!(place.address.walls().len() > 20, "{name}: {} windows away", place.address.walls().len());
    }
}

/// How far a point is from the line where two walls' planes meet
fn from_line(room: &Room, walls: [usize; 2], p: &Point) -> f64 {
    let [a, b] = walls.map(|wall| beyond(&room.walls[wall], p));
    if room.space == Space::Curved { (a * a + b * b).sqrt().asinh() } else { (a * a + b * b).sqrt() }
}

#[test]
fn no_beam_is_nearer_than_the_rooms_own() {
    let mut random = Random(6);
    for (name, room, size) in rooms() {
        let near: Vec<Address> = by_windows(&room, 2).concat();
        for _ in 0..4000 {
            let mut place = somewhere(&room, &mut random, size);
            let beam = place.beam(&room);
            // Every beam of every room within two windows: the point as each of those rooms has it, and its beams
            let every = near.iter().flat_map(|address| {
                let p = in_room(&room, address, &place.pose[3]);
                room.beams.iter().map(move |&walls| (walls, p)).collect::<Vec<_>>()
            });
            let nearest = every.map(|(walls, p)| from_line(&room, walls, &p)).fold(f64::INFINITY, f64::min);
            assert!((beam.distance - nearest).abs() < 1e-12 * size, "{name}: {} for {nearest}", beam.distance);
            assert!((length(beam.way) - beam.distance).abs() < 1e-14 * size);
            // Its way ends on the beam
            place.step(&room, beam.way);
            assert!(place.beam(&room).distance < 1e-12 * size, "{name}: {:?} left", place.beam(&room));
        }
    }
}

#[test]
fn the_nearest_beam_never_jumps() {
    // Slow, winding flights: how far the nearest beam is changes by no more than the drone moved, through windows too
    let mut random = Random(7);
    for (name, room, size) in rooms() {
        let mut place = Place::default();
        let (mut way, mut before, mut crossings, mut nearest) = (random.way(), place.beam(&room).distance, 0, size);
        for _ in 0..200_000 {
            let aim = random.way();
            way = [0, 1, 2].map(|k| 0.99 * way[k] + 0.05 * aim[k]);
            let by = way.map(|x| x * 0.004 * size);
            let address = place.address.walls().len();
            place.step(&room, by);
            crossings += (address != place.address.walls().len()) as usize;
            let now = place.beam(&room).distance;
            assert!((now - before).abs() <= length(by) + 1e-13 * size, "{name}: {before} to {now} in {}", length(by));
            nearest = nearest.min(now);
            before = now;
        }
        assert!(crossings > 100 && nearest < 0.05 * size, "{name}: {crossings} crossings, {nearest} at the nearest");
    }
}

#[test]
fn the_rooms_round_a_room() {
    for (name, room, size) in rooms() {
        let (reach, windows) = match name {
            "dodecahedron" => (3.2, 5),
            "tower" => (3.0, 5),
            _ => (50.0, 9),
        };
        // Against every room some windows away, enough that those a window more are all out of reach
        let layers = by_windows(&room, windows);
        let far = |address: &Address| {
            let to = from_home(&room, address, &middle());
            let long = length([to[0], to[1], to[2]]);
            if room.space == Space::Curved { long.asinh() } else { long }
        };
        assert!(layers.last().unwrap().iter().all(|address| far(address) > reach), "{name}: windows enough");
        let expected: HashSet<Address> = layers.concat().into_iter().filter(|a| far(a) <= reach).collect();
        let around = room.around(reach, 100_000).unwrap();
        let found: HashSet<Address> = around.iter().map(|r| r.address.clone()).collect();
        assert_eq!(found.len(), around.len(), "{name}: none twice");
        assert_eq!(found, expected, "{name}");
        assert_eq!(around[0].address, Address::default(), "{name}: itself first");
        assert!(around.windows(2).all(|r| far(&r[0].address) <= far(&r[1].address) + 1e-9), "{name}: nearest first");
        assert!(around.len() > 30, "{name}: {}", around.len());
        // Each is taken there by its matrix, corner for corner as wall by wall. And an endless wall goes by one name
        // in every room it passes (one color, all along it)
        let mut names: HashMap<[i64; 4], usize> = HashMap::new();
        for there in &around {
            let p = [0.3 * size, -0.2 * size, 0.1 * size, 1.0];
            let by_matrix: Point = std::array::from_fn(|row| (0..4).map(|k| there.pose[k][row] * p[k]).sum());
            let by_walls = from_home(&room, &there.address, &p);
            let most = by_walls.iter().fold(1.0f64, |most, x| most.max(x.abs()));
            assert!((0..4).all(|k| (by_matrix[k] - by_walls[k]).abs() < 1e-11 * most), "{name}: {:?}", there.address);
            for (wall, plane) in room.walls.iter().enumerate() {
                // Its plane in the first room's numbers: its four numbers at each of that room's own four ways
                let mut plane: Point = std::array::from_fn(|k| {
                    let mut way = [0.0; 4];
                    way[k] = 1.0;
                    beyond(plane, &in_room(&room, &there.address, &way))
                });
                // (either side of it: from the first room's middle, the far one)
                if plane[3] > 0.0 {
                    plane = plane.map(|x| -x);
                }
                let key = plane.map(|x| (x * 1e6 / size).round() as i64);
                assert_eq!(*names.entry(key).or_insert(wall), wall, "{name}: one wall, two names");
            }
        }
        assert!(room.around(reach, 30).is_err(), "{name}: more than there's room for");
    }
}

#[test]
fn what_isnt_an_endless_room_is_refused() {
    let refused = |space, walls: &[(V3, f64)]| Room::new(space, walls).expect_err("refused");
    let walls: Vec<_> = ways().into_iter().map(|way| (way, 1.0)).collect();
    assert!(refused(Space::Curved, &walls).contains("degrees"), "a dodecahedron of another size");
    assert!(refused(Space::Flat, &walls).contains("116.565051 degrees"), "a flat one's own angle");
    assert!(refused(Space::Curved, &[]).contains("open"), "no walls");
    let sides = [([1.0, 0.0, 0.0], 1.0), ([-1.0, 0.0, 0.0], 1.0), ([0.0, 1.0, 0.0], 1.0), ([0.0, -1.0, 0.0], 1.0)];
    assert!(refused(Space::Flat, &sides).contains("open"), "a shaft without ends");
    assert!(refused(Space::Flat, &[([0.0; 3], 1.0)]).contains("isn't a place"));
    assert!(refused(Space::Flat, &[([1.0, 0.0, 0.0], f64::NAN)]).contains("isn't a place"));
    assert!(refused(Space::Flat, &[([1.0, 0.0, 0.0], -1.0)]).contains("isn't a place"), "the middle outside");
    assert!(refused(Space::Flat, &vec![([1.0, 0.0, 0.0], 1.0); 257]).contains("more than 256"));
    assert!(tower(4).is_err(), "a tower with four sides: its ends' corners are out at infinity");
}

#[test]
fn a_move_or_wall_that_isnt_one_changes_nothing() {
    for (name, room, _) in rooms() {
        let mut place = Place::default();
        place.step(&room, [0.1, 0.2, 0.3]);
        let before = place.clone();
        for by in [[f64::NAN, 0.0, 0.0], [0.0, f64::INFINITY, 0.0], [0.0; 3]] {
            place.step(&room, by);
            assert!(place.address == before.address && off(&place.pose, &before.pose) < 1e-15, "{name}: {by:?}");
        }
        place.address.cross(&room, room.walls.len());
        assert_eq!(place.address, before.address, "{name}: a wall it hasn't");
        // And one across the world ends somewhere, in a room
        place.step(&room, [1e12, 0.0, 0.0]);
        assert!(room.walls.iter().all(|wall| beyond(wall, &place.pose[3]) < 1e-11), "{name}: {place:?}");
    }
}

/// Where a flight comes to is settled, in all it does; what a stranger may say is one isn't, and it's told so before a
/// step is taken from there, which never ended
#[test]
fn a_place_that_isnt_one_is_told() {
    let mut random = Random(17);
    for (name, room, size) in rooms() {
        let mut place = Place::default();
        for _ in 0..2_000 {
            assert!(place.is_settled(&room), "{name}: {place:?}");
            let far = random.next().powi(3) * 8.0 * size;
            place.step(&room, random.way().map(|x| x * far));
        }
        let off: [fn(&mut Pose); 9] = [
            |pose| pose[3][3] = -pose[3][3],
            |pose| pose[3] = [1e12, 0.0, 0.0, 1.0],
            |pose| pose[3] = [1e12, 0.0, 0.0, 1e12],
            |pose| pose[3] = [0.0; 4],
            |pose| pose[3] = pose[3].map(|x| 1e200 * x),
            |pose| pose[0] = pose[0].map(|x| 1e12 * x),
            |pose| pose[1] = pose[0],
            |pose| pose[2] = [0.0; 4],
            |pose| pose[2][3] += 1.0,
        ];
        for (k, off) in off.iter().enumerate() {
            let mut bad = place.clone();
            off(&mut bad.pose);
            assert!(!bad.is_settled(&room), "{name}, {k}: {bad:?}");
        }
    }
}

// ----- what's drawn -----

/// The product of the space's ways, as the module's own (its is private)
fn product(space: Space, a: &Point, b: &Point) -> f64 {
    let flat = a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
    if space == Space::Curved { flat - a[3] * b[3] } else { flat }
}

/// A room's own point from its x, y and z
fn own(space: Space, [x, y, z]: V3) -> Point {
    [x, y, z, if space == Space::Curved { (1.0 + x * x + y * y + z * z).sqrt() } else { 1.0 }]
}

fn at(pose: &Pose, p: &Point) -> Point {
    std::array::from_fn(|row| (0..4).map(|k| pose[k][row] * p[k]).sum())
}

/// How thick the tests' beams are, of how far a wall is
const THICK: f64 = 0.06;

/// A place somewhere in the first room, outside its beams
fn free(room: &Room, beams: &Beams, random: &mut Random, size: f64) -> Place {
    loop {
        let place = somewhere(room, random, size);
        if beams.surface(room, &place).distance > 0.0 {
            return place;
        }
    }
}

#[test]
fn the_beams_surface_is_where_its_drawn() {
    let mut random = Random(11);
    for (name, room, size) in rooms() {
        let beams = Beams::new(room.space, THICK * size);
        let drawn = beams.drawn(&room, 8);
        assert_eq!(drawn.triangles.len(), room.beams.len() * 3 * 8 * 2 * 3, "{name}");
        // Every corner of it is on the surface, or where another beam has it inside; the way out square to the surface
        let mut on = 0;
        for (corner, out) in drawn.corners.iter().zip(&drawn.out) {
            let p = own(room.space, *corner);
            let mut place = Place::default();
            let way = place.way(&room, &p);
            place.step(&room, way);
            let distance = beams.surface(&room, &place).distance;
            assert!(distance < 1e-9 * size, "{name}: a corner {distance} off the beams at {corner:?}");
            on += (distance > -1e-9 * size) as usize;
            let w = if room.space == Space::Curved { (0..3).map(|k| out[k] * p[k]).sum::<f64>() / p[3] } else { 0.0 };
            let out = [out[0], out[1], out[2], w];
            assert!((product(room.space, &out, &out) - 1.0).abs() < 1e-9, "{name}: a way out that isn't 1 long");
        }
        assert!(on > drawn.corners.len() / 2, "{name}: {on} of {} corners seen", drawn.corners.len());
        // From anywhere, no corner of the room's own beams or its neighbors' is nearer than the surface is said to be,
        // one is about that near, and going there ends on it
        let around = room.around(3.0 * size, 100_000).unwrap();
        for _ in 0..15 {
            let place = free(&room, &beams, &mut random, size);
            let surface = beams.surface(&room, &place);
            assert!((length(surface.way) - surface.distance).abs() < 1e-12 * size, "{name}");
            let mut there = place.clone();
            there.step(&room, surface.way);
            assert!(beams.surface(&room, &there).distance.abs() < 1e-9 * size, "{name}: not the surface");
            let far = |p: &Point| length(place.way(&room, p));
            let nearest = (around.iter())
                .flat_map(|near| drawn.corners.iter().map(|c| at(&near.pose, &own(room.space, *c))))
                .map(|p| far(&p))
                .fold(f64::INFINITY, f64::min);
            let between = 0.2 * size;
            assert!(nearest > surface.distance - 1e-9 * size, "{name}: a corner nearer than the surface");
            assert!(nearest < surface.distance.hypot(between) + 1e-9, "{name}: no corner near the surface's nearest");
        }
        // Inside a beam it's less than 0, and the way goes out of it
        for beam in &room.beams {
            let mut place = Place::default();
            let line = Place::default().beam(&room);
            let to = if line.walls == *beam { line.way } else { continue };
            place.step(&room, to.map(|x| x * (1.0 - 0.3 * THICK * size / length(to))));
            let inside = beams.surface(&room, &place);
            assert!(inside.distance < 0.0 && (length(inside.way) + inside.distance).abs() < 1e-12 * size, "{name}");
            place.step(&room, inside.way.map(|x| x * 1.001));
            assert!(beams.surface(&room, &place).distance > 0.0, "{name}: still inside");
        }
    }
}

/// How far along a straight line from a place the beams are, by the rooms' own rules alone: on by as much as the beams
/// are away, again and again; None past far
fn sight_line(room: &Room, beams: &Beams, from: &Place, way: V3, far: f64) -> Option<f64> {
    let (mut place, mut gone) = (from.clone(), 0.0);
    while gone < far {
        let clear = beams.surface(room, &place).distance;
        if clear < 1e-7 {
            return Some(gone);
        }
        place.step(room, way.map(|x| x * clear));
        gone += clear;
    }
    None
}

/// The triangles of the rooms in view as they're drawn: the rooms' points where the eye has them, over their w
fn drawn_triangles(space: Space, seen: &[Seen], drawn: &Drawn) -> Vec<[V3; 3]> {
    let mut triangles = vec![];
    for room in seen {
        let place = |c: &V3| {
            let [x, y, z, w] = at(&room.pose, &own(space, *c));
            [x / w, y / w, z / w]
        };
        let points: Vec<V3> = drawn.corners.iter().map(place).collect();
        triangles.extend(drawn.triangles.chunks_exact(3).map(|t| [0, 1, 2].map(|k| points[t[k] as usize])));
    }
    triangles
}

/// How far along a line from the eye the first of them is
fn drawn_line(space: Space, triangles: &[[V3; 3]], way: V3) -> Option<f64> {
    let dot = |a: V3, b: V3| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
    let cross = |a: V3, b: V3| [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
    let less = |a: V3, b: V3| [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
    let mut nearest = f64::INFINITY;
    for &[a, b, c] in triangles {
        let (ab, ac, from) = (less(b, a), less(c, a), a.map(|x| -x));
        let p = cross(way, ac);
        let (determinant, u) = (dot(ab, p), dot(from, p));
        if u * determinant < 0.0 || u.abs() > determinant.abs() {
            continue;
        }
        let q = cross(from, ab);
        let (v, along) = (dot(way, q) / determinant, dot(ac, q) / determinant);
        if v >= 0.0 && u / determinant + v <= 1.0 && along > 0.0 && along < nearest {
            nearest = along;
        }
    }
    let far = if space == Space::Curved { nearest.atanh() } else { nearest };
    nearest.is_finite().then_some(far)
}

#[test]
fn the_picture_is_what_straight_sight_meets() {
    let mut random = Random(12);
    for (name, room, size) in rooms() {
        let beams = Beams::new(room.space, 2.0 * THICK * size);
        let drawn = beams.drawn(&room, 12);
        let reach = if room.space == Space::Curved { 3.2 } else { 5.0 } * size;
        let sight = Sight::new(&room, reach, 100_000).unwrap();
        let far = reach - room.corner();
        let (mut met, mut unlike) = (0, 0);
        for _ in 0..3 {
            let place = free(&room, &beams, &mut random, size);
            let mut seen = vec![];
            sight.from(&room, &place, &[], &mut seen);
            let triangles = drawn_triangles(room.space, &seen, &drawn);
            for _ in 0..60 {
                let way = random.way();
                let truly = sight_line(&room, &beams, &place, way, far);
                let shown = drawn_line(room.space, &triangles, way).filter(|&d| d < far);
                match (truly, shown) {
                    (Some(a), Some(b)) if (a - b).abs() < 0.01 * size => met += 1,
                    (None, None) => {}
                    // (a line that grazes a beam's edge, or ends right about where the test stops looking)
                    _ => unlike += 1,
                }
            }
        }
        assert!(met > 20 && unlike <= 4, "{name}: {met} sight lines alike, {unlike} not");
    }
}

#[test]
fn crossing_a_window_changes_nothing_in_view() {
    let mut random = Random(13);
    for (name, room, size) in rooms() {
        let sight = Sight::new(&room, 3.0 * size, 100_000).unwrap();
        for _ in 0..20 {
            let mut here = somewhere(&room, &mut random, size);
            // To the wall ahead, by halving, then a hair each way
            let way = random.way();
            let (mut near, mut far) = (0.0, 4.0 * size);
            for _ in 0..60 {
                let middle = (near + far) / 2.0;
                let mut there = here.clone();
                there.step(&room, way.map(|x| x * middle));
                if there.address == here.address { near = middle } else { far = middle }
            }
            let mut there = here.clone();
            here.step(&room, way.map(|x| x * near));
            there.step(&room, way.map(|x| x * far));
            assert_eq!(there.address.walls().len(), 1, "{name}: through one window");
            let mut views = [vec![], vec![]];
            for (place, seen) in [&here, &there].into_iter().zip(&mut views) {
                sight.from(&room, place, &[], seen);
                // (in an order that doesn't go by the room it's seen from; a room right at the edge may be in one only)
                seen.retain(|s| s.distance < 3.0 * size * (1.0 - 1e-9));
                let key = |s: &Seen| s.pose[3].map(|x| (x / size * 1e5).round() as i64);
                seen.sort_by_key(key);
            }
            assert_eq!(views[0].len(), views[1].len(), "{name}: as many rooms");
            for (a, b) in views[0].iter().zip(&views[1]) {
                assert!(
                    off(&a.pose, &b.pose) < 1e-7 * size.max(1.0),
                    "{name}: a room moved by {}",
                    off(&a.pose, &b.pose)
                );
                assert_eq!(a.first, b.first, "{name}: the first room is another");
            }
            assert_eq!(views[0].iter().filter(|s| s.first).count(), 1, "{name}: the first room in view once");
        }
    }
}

#[test]
fn the_first_room_is_where_the_flight_left_it() {
    let mut random = Random(14);
    for (name, room, size) in rooms() {
        let sight = Sight::new(&room, 4.0 * size, 100_000).unwrap();
        for _ in 0..30 {
            let (way, far) = (random.way(), 5.0 * size * random.next());
            let mut place = Place::default();
            place.step(&room, way.map(|x| x * far));
            let mut seen = vec![];
            sight.from(&room, &place, &[], &mut seen);
            let first: Vec<_> = seen.iter().filter(|s| s.first).collect();
            assert_eq!(first.len(), (far <= 4.0 * size) as usize, "{name}: {far} away");
            for s in first {
                assert!((s.distance - far).abs() < 1e-9 * size, "{name}: {} away, not {far}", s.distance);
                let ahead = [0, 1, 2].map(|k| s.pose[3][k]);
                let along = -(0..3).map(|k| ahead[k] * way[k]).sum::<f64>() / length(ahead).max(1e-300);
                assert!(far < 1e-3 * size || along > 1.0 - 1e-9, "{name}: not straight behind");
            }
        }
    }
}

#[test]
fn no_room_in_view_is_left_out() {
    let mut random = Random(15);
    for (name, room, size) in rooms() {
        let sight = Sight::new(&room, 3.0 * size, 100_000).unwrap();
        let drawn = Beams::new(room.space, THICK * size).drawn(&room, 2);
        let (mut left_out, mut all_of_them) = (0, 0);
        for _ in 0..10 {
            let place = somewhere(&room, &mut random, size);
            // A view of four sides through a point beside the place (a headset's eye), as the host has them
            let ahead = random.way();
            let eye = random.way().map(|x| x * 0.05 * size);
            let turned = random.way();
            let across = [
                ahead[1] * turned[2] - ahead[2] * turned[1],
                ahead[2] * turned[0] - ahead[0] * turned[2],
                ahead[0] * turned[1] - ahead[1] * turned[0],
            ];
            let up = [
                ahead[1] * across[2] - ahead[2] * across[1],
                ahead[2] * across[0] - ahead[0] * across[2],
                ahead[0] * across[1] - ahead[1] * across[0],
            ];
            let sides: Vec<Point> = [(across, 1.0), (across, -1.0), (up, 1.0), (up, -1.0)]
                .iter()
                .map(|(a, sign)| {
                    let n: V3 = std::array::from_fn(|k| ahead[k] + sign * a[k] / length(*a));
                    side(room.space, [n[0], n[1], n[2], -(0..3).map(|k| n[k] * eye[k]).sum::<f64>()]).unwrap()
                })
                .collect();
            let (mut all, mut seen) = (vec![], vec![]);
            sight.from(&room, &place, &[], &mut all);
            sight.from(&room, &place, std::slice::from_ref(&sides), &mut seen);
            for s in &all {
                let shows = drawn.corners.iter().any(|c| {
                    let p = at(&s.pose, &own(room.space, *c));
                    sides.iter().all(|side| (0..4).map(|k| side[k] * p[k]).sum::<f64>() > 0.0)
                });
                assert!(!shows || seen.contains(s), "{name}: a room in view left out");
            }
            left_out += all.len() - seen.len();
            all_of_them += all.len();
        }
        assert!(left_out * 4 > all_of_them, "{name}: only {left_out} of {all_of_them} left out");
    }
    // A plane that's nowhere in the curved space cuts nothing off
    assert_eq!(side(Space::Curved, [0.1, 0.0, 0.0, 1.0]), None);
}

// ----- points kept -----

fn less(a: V3, b: V3) -> V3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

/// v turned about an axis, as far (radians) as it's long
fn turned(by: V3, v: V3) -> V3 {
    let angle = length(by);
    let axis = by.map(|x| x / angle.max(1e-300));
    let along: f64 = (0..3).map(|k| axis[k] * v[k]).sum();
    let across = [axis[1] * v[2] - axis[2] * v[1], axis[2] * v[0] - axis[0] * v[2], axis[0] * v[1] - axis[1] * v[0]];
    std::array::from_fn(|k| angle.cos() * v[k] + angle.sin() * across[k] + (1.0 - angle.cos()) * along * axis[k])
}

#[test]
fn the_way_back_to_a_kept_point() {
    let mut random = Random(16);
    for (name, room, size) in rooms() {
        for round in 0..60 {
            // Kept somewhere (a room or more from the first), and flown away from straight, up to a thousand rooms and
            // more: far past where a float holds the point's own numbers. The way back is the same line
            let mut place = somewhere(&room, &mut random, size);
            place.step(&room, random.way().map(|x| x * 6.0 * size * random.next()));
            let mark = Mark::of(&place);
            let far = size * [0.0, 0.3, 3.0, 40.0, 1500.0][round % 5] * random.next();
            let flown = random.way().map(|x| x * far);
            place.step(&room, flown);
            let back = mark.seen(&room, &place.address).way(&room, &place);
            let off = length([0, 1, 2].map(|k| back[k] + flown[k]));
            assert!(off < 1e-9 * (size + far), "{name}: {off} off the way back, {far} on");
            let drawn = mark.seen(&room, &place.address).drawn(&room, &place);
            let long = if room.space == Space::Curved { far.tanh() } else { far };
            let off = length([0, 1, 2].map(|k| drawn[k] * far + flown[k] * long));
            assert!(off < 1e-9 * (size + far) * long.max(1e-3), "{name}: {off} off where it's drawn, {far} on");
        }
        // The walls between two rooms lead from the one to the other, and none is crossed for nothing
        for _ in 0..60 {
            let mut walk = |from: &Address, steps: usize| {
                let mut address = from.clone();
                (0..steps).for_each(|_| address.cross(&room, random.below(room.walls.len())));
                address
            };
            let shared = walk(&Address::default(), 12);
            let (a, b) = (walk(&shared, 9), walk(&shared, 9));
            let between = a.from(&room, &b);
            let mut there = b.clone();
            between.walls().iter().for_each(|&wall| there.cross(&room, wall as usize));
            assert_eq!(there, a, "{name}: from {b:?} by {between:?}");
            assert_eq!(a.from(&room, &a), Address::default(), "{name}");
            assert_eq!(a.from(&room, &Address::default()), a, "{name}");
            assert_eq!(between.walls().len(), b.from(&room, &a).walls().len(), "{name}: another way back");
        }
    }
}

#[test]
fn a_ray_meets_the_beam_its_pointed_at() {
    let mut random = Random(17);
    for (name, room, size) in rooms() {
        let beams = Beams::new(room.space, THICK * size);
        let (far, mut met, mut unmet) = (3.0 * size, 0, 0);
        for _ in 0..300 {
            let (place, way) = (free(&room, &beams, &mut random, size), random.way());
            let truly = sight_line(&room, &beams, &place, way, far);
            let ray = beams.ray(&room, &place, way, far, 1e-7);
            match (truly, &ray) {
                (Some(a), Some((b, there))) => {
                    assert!((a - b).abs() < 1e-4 * size, "{name}: met {b} on, not {a}");
                    let mut straight = place.clone();
                    straight.step(&room, way.map(|x| x * b));
                    assert_eq!(straight.address, there.address, "{name}");
                    assert!(off(&straight.pose, &there.pose) < 1e-9, "{name}: not straight there");
                    met += 1;
                }
                (None, None) => unmet += 1,
                _ => panic!("{name}: met {truly:?} on, the ray {:?}", ray.map(|r| r.0)),
            }
        }
        assert!(met > 50 && unmet > 5, "{name}: {met} met, {unmet} not");
        // As fine as an angle it stops by the first beam that's that near, as seen from the start, or in it (a graze
        // between two of its steps may go by)
        let (fine, mut stopped) = (0.05, 0);
        let near = |far: f64| fine * if room.space == Space::Curved { far.sinh() } else { far };
        for _ in 0..60 {
            let (place, way) = (free(&room, &beams, &mut random, size), random.way());
            let ray = beams.ray(&room, &place, way, far, fine);
            let (mut on, end) = (place.clone(), ray.as_ref().map_or(far, |r| r.0));
            for k in 1..100 {
                on.step(&room, way.map(|x| x * end / 100.0));
                let (clear, on) = (beams.surface(&room, &on).distance, end * k as f64 / 100.0);
                let by = end - on < 2.0 * near(on);
                assert!(clear > 0.7 * near(on) || by, "{name}: past a beam {clear} off");
            }
            if let Some((far, there)) = ray {
                let clear = beams.surface(&room, &there).distance;
                assert!(clear <= near(far), "{name}: stopped {clear} off a beam, {far} on");
                stopped += 1;
            }
        }
        assert!(stopped > 20, "{name}: {stopped} stopped");
        // One that passes a beam by a little less than the angle it's to be as fine as meets it, by more doesn't: past
        // the nearest beam, along it neither
        for fine in [0.01, 0.05] {
            let mut passed = 0;
            for _ in 0..40 {
                let place = free(&room, &beams, &mut random, size);
                let beam = place.beam(&room);
                let (to, away) = (beam.way.map(|x| x / beam.distance), beam.distance);
                // (seen from the eye, a round thing as far and as thick has its edge at the angle whose sine is this)
                let half = THICK * size;
                let edge = if room.space == Space::Curved { half.sinh() / away.sinh() } else { half / away }.asin();
                // Across the beam: its line runs square to the way there, so turned about the line
                let mut ahead = place.clone();
                ahead.step(&room, beam.way);
                let [i, _] = beam.walls;
                let out = room.walls[i];
                let n: V3 = std::array::from_fn(|k| {
                    (0..3).map(|row| ahead.pose[k][row] * out[row]).sum::<f64>()
                        - if room.space == Space::Curved { ahead.pose[k][3] * -out[3] } else { 0.0 }
                });
                let line = [to[1] * n[2] - to[2] * n[1], to[2] * n[0] - to[0] * n[2], to[0] * n[1] - to[1] * n[0]];
                if edge > 0.3 || length(line) < 0.3 {
                    continue;
                }
                let line = line.map(|x| x / length(line));
                let reach = away + 0.2 * size;
                let at = |by: f64| beams.ray(&room, &place, turned(line.map(|x| x * by), to), reach, fine).is_some();
                // (the beam has eight sides: an edge between two of them is 8% farther out than a round one's)
                assert!(at(0.9 * edge) && at(0.92 * edge + 0.8 * fine), "{name}: missed by {fine}");
                assert!(!at(1.09 * edge + 1.3 * fine), "{name}: met {fine} past it");
                passed += 1;
            }
            assert!(passed > 5, "{name}: {passed} beams passed by");
        }
    }
}

#[test]
fn a_drone_goes_round_a_kept_point() {
    let mut random = Random(18);
    for (name, room, size) in rooms() {
        for round in 0..12 {
            let far = size * [0.2, 1.0, 3.0][round % 3] * (0.7 + 0.3 * random.next());
            let start = somewhere(&room, &mut random, size);
            let mut place = start.clone();
            place.step(&room, random.way().map(|x| x * far));
            let mark = Mark::of(&place);
            place = start.clone();
            let to = mark.seen(&room, &place.address).way(&room, &place);
            assert!((length(to) - far).abs() < 1e-9 * size, "{name}");
            // Round it once, square to the way there, in even steps, short ones and as long as a fast turn's. The drone
            // turns more than the way round does, by about the cosh of how far it is: a step's two ends and the middle
            // make a triangle, whose half angles' tangents are that far apart
            let out = to.map(|x| x / far);
            let side = random.way();
            let along: f64 = (0..3).map(|k| side[k] * out[k]).sum();
            let round_it: V3 = std::array::from_fn(|k| side[k] - along * out[k]);
            let round_it = round_it.map(|x| x / length(round_it));
            let longer = if room.space == Space::Curved { far.cosh() } else { 1.0 };
            let steps = (std::f64::consts::TAU * longer / [0.01, 0.1][round % 2]).ceil();
            let turn = 2.0 * (longer * (std::f64::consts::PI / steps).tan()).atan();
            // The drone's axes along the flat ones, the place's
            let mut axes = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
            let (mut farthest, mut nearest, mut rooms) = (far, far, HashSet::new());
            for _ in 0..steps as usize {
                let pivot = mark.seen(&room, &place.address).drawn(&room, &place);
                // (the turn's axis stays with the drone)
                let by = round_it.map(|x| x * turn);
                let by: V3 = std::array::from_fn(|k| (0..3).map(|a| axes[a][k] * by[a]).sum());
                // The flat drone turned about the flat pivot, and its straight way there flown here
                place.round(&room, less(pivot, turned(by, pivot)));
                axes = axes.map(|axis| turned(by, axis));
                let way = mark.seen(&room, &place.address).way(&room, &place);
                let long = length(way);
                (farthest, nearest) = (long.max(farthest), long.min(nearest));
                let looked: V3 = std::array::from_fn(|a| (0..3).map(|k| axes[a][k] * way[k]).sum::<f64>() / long);
                assert!(length(less(looked, out)) < 1e-9, "{name}: {far} off it looks {looked:?}, not {out:?}");
                rooms.insert(place.address.clone());
            }
            assert!(farthest - nearest < 1e-9 * size, "{name}: {nearest} to {farthest} off it");
            assert!(far < size || rooms.len() > 2, "{name}: {} rooms on the way", rooms.len());
            // All the way round: where it was, looking as it did (a flat one's axes are as they were, not these)
            let back =
                place.way(&room, &in_room(&room, &place.address, &from_home(&room, &start.address, &start.pose[3])));
            assert!(length(back) < 1e-9 * size, "{name}: {far} off it, {} from the start", length(back));
        }
    }
}
