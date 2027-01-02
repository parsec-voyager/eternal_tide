//! The solid fractals' distances (march.rs) against every point worked out alone in big whole numbers, a dive at a time to
//! some 250 decades down, in float64 (the flight's) and float32 (a GPU's, the shaders').

use dashu::base::{SquareRoot, UnsignedAbs};
use dashu::integer::IBig;
use eternal_tide_engine::chart::V3;
use eternal_tide_engine::mandelbrot::to_float;
use eternal_tide_engine::march::arcs::Tried;
use eternal_tide_engine::march::cubes::{self, CELLS, LANES, PARTS, Rules, SMALLER};
use eternal_tide_engine::march::koch::{self, Face};
use eternal_tide_engine::march::shader::Sort;
use eternal_tide_engine::march::steps::{self, Formula, Next, Step};
use eternal_tide_engine::march::waves::Waves;
use eternal_tide_engine::march::{Kind, Place, SHELLS, View, Wide, buds, bulb, file, folds, shader, shell_of};
use eternal_tide_engine::surface::{Surface, TOUCH};
use std::sync::Arc;

/// A view's reach (its units), and the most a distance may be off (a share of how far the point is): a pixel's angle
const REACH: f64 = 2000.0;
const PIXEL: f64 = 1.0e-3;

struct Random(u64);

impl Random {
    fn float(&mut self) -> f64 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        (self.0.wrapping_mul(0x2545F4914F6CDD1D) >> 11) as f64 / (1u64 << 53) as f64
    }

    /// Some way, a unit vector
    fn way(&mut self) -> V3 {
        loop {
            let v = [0; 3].map(|_| 2.0 * self.float() - 1.0);
            let r = length(v);
            if (0.1..1.0).contains(&r) {
                return v.map(|x| x / r);
            }
        }
    }

    /// A point some way off, as likely 1 to 10 as 100 to 1000
    fn point(&mut self) -> V3 {
        let r = REACH * 1e-4f64.powf(self.float());
        self.way().map(|x| x * r)
    }
}

fn length(v: V3) -> f64 {
    v.iter().map(|x| x * x).sum::<f64>().sqrt()
}

fn mandelbox(scale: f64) -> Kind {
    Kind::Steps(Arc::new(Formula::mandelbox(scale, 0.5)))
}

/// The maps that hold their own steps (vectors/maps/, tools/march_shapes.py)
const LISTED: [&str; 5] =
    ["truncated_octahedron", "dodecahedron_flake", "apollonian_gasket", "kleinian_halls", "jerusalem_cube"];

fn listed(name: &str) -> Formula {
    let path = format!("{}/../../vectors/maps/{name}.march.json", env!("CARGO_MANIFEST_DIR"));
    let data = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    file::formula_of(name, &data).unwrap()
}

fn listed_kinds() -> Vec<Kind> {
    LISTED.iter().map(|name| Kind::Steps(Arc::new(listed(name)))).collect()
}

/// The decades a place's unit is under the fractal's own
fn decades(place: &Place) -> f64 {
    -place.unit.log2() * std::f64::consts::LOG10_2
}

/// Dives from outside, the surface 10 away at every stop (the views' unit the map's): along some ray that meets it, most
/// of the way there, then the world made bigger. each: told the place at each of the depths
fn dive(kind: &Kind, depths: &[f64], random: &mut Random, mut each: impl FnMut(&Place, &View, &mut Random)) {
    let start = match kind {
        Kind::Bulb => ["1.1", "0.7", "0.4"],
        Kind::Folds => ["1.5", "0.4", "0.2"],
        Kind::Buds => ["1.1", "0.7", "0.4"],
        // (in a hall: they've no outside)
        Kind::Steps(formula) if formula.within > 1e6 => ["1.15", "1.1", "1.05"],
        Kind::Steps(formula) if formula.within > 5.0 => ["7.3", "2.2", "4.1"],
        Kind::Steps(_) => ["2.3", "1.2", "1.7"],
        Kind::Waves(_) => ["17.1", "12.2", "9.3"],
        Kind::Cubes => ["1.5", "0.4", "0.2"],
        Kind::Koch => ["0.3", "0.2", "0.6"],
        Kind::Land(_) => unreachable!("tests/land.rs has its own"),
    };
    let mut place = Place::new(start, 0.01).unwrap();
    let mut left = depths.iter();
    let mut next = *left.next().unwrap();
    let mut still = 0;
    for _ in 0..4000 {
        // (Some places see next to nothing of it: begun again)
        if still == 200 {
            place = Place::new(start, 0.01).unwrap();
            still = 0;
        }
        still += 1;
        let view = View::new(kind, &place, [0.0; 3], 1.0, REACH);
        if decades(&place) >= next {
            each(&place, &view, random);
            match left.next() {
                Some(depth) => next = *depth,
                None => return,
            }
        }
        let way = random.way();
        let Some(far) = view.meets([0.0; 3], way, PIXEL, REACH) else {
            // (What was told of the bulb here from further back can be 40 times too near, which leaves the surface out of
            // the rays' reach)
            let clear = view.step([0.0; 3], 1e-6);
            if clear > 20.0 {
                place.scale(10.0 / clear, [0.0; 3]);
            }
            continue;
        };
        let to = way.map(|x| x * far * 0.9);
        let clear = view.step(to, 1e-6);
        if clear > 0.0 {
            still = 0;
            place.scale((10.0 / clear).clamp(0.1, 1e6), to);
        }
    }
    panic!("the dive stopped {:.0} decades down", decades(&place));
}

/// The sponge's distance from a point folded in whole numbers so many levels (view units), and the first level whose cube
/// it's outside of
fn sponge_exactly(place: &Place, p: V3, levels: i64) -> (f64, Option<i64>) {
    let one = IBig::ONE << place.bits as usize;
    let third = &one / IBig::from(3);
    let mut y = place.at(p);
    let mut scale = place.unit;
    let mut cut = None;
    let size = |x: &IBig| if *x < IBig::ZERO { -x } else { x.clone() };
    for level in 0..=levels {
        if cut.is_none() && y.iter().any(|x| size(x) > one) {
            cut = Some(level);
        }
        if level == levels {
            break;
        }
        y = y.each_ref().map(size);
        y.sort_by(|a, b| b.cmp(a));
        if y[2] > third {
            y[2] = &third * IBig::from(2) - &y[2];
        }
        y = [0, 1, 2].map(|k| &y[k] * IBig::from(3) - &one * IBig::from(folds::SHIFT[k]));
        scale = scale.times(3.0);
    }
    let off = y.each_ref().map(|x| scale.under(&(size(x) - &one), place.bits));
    (length(off.map(|x| x.max(0.0))) + off[0].max(off[1]).max(off[2]).min(0.0), cut)
}

/// Some points about a view's camera against the sponge folded in whole numbers: their distances, the levels that cut the
/// space they're in, and the way to the nearest point
fn check_sponge(place: &Place, view: &View, points: usize, random: &mut Random) {
    let View::Folds(view) = view else { unreachable!() };
    let deep = decades(place);
    let drawn = view.drawn();
    for _ in 0..points {
        let p = random.point();
        let r = length(p);
        let finest = 0.3 * PIXEL * r;
        // (folded as many levels as its ball folds it)
        let shell = &view.shells[shell_of(REACH, r)];
        let (mut levels, mut half) = (shell.level, 1.0 / shell.scale);
        while half >= finest {
            half /= 3.0;
            levels += 1;
        }
        let (exact, cut) = sponge_exactly(place, p, levels);
        let size = r.max(exact);
        let off = (view.distance(p, finest) - exact).abs() / size;
        assert!(off < 1e-9, "1e-{deep:.0}: float64 {off:.1e} off at {p:?}");
        // (the points nearest the camera are up to 30 times nearer than its smallest ball reaches, which has its digits)
        let told = drawn.distance(p.map(|x| x as f32), finest) as f64;
        let off = (told - exact).abs() / size;
        assert!(told.is_finite(), "1e-{deep:.0}: float32 {told} at {p:?}");
        assert!(off < 0.1 * PIXEL || told.min(exact) > 10.0 * REACH, "1e-{deep:.0}: float32 {off:.1e} off at {p:?}");
        // (the wall's color: which level cut the space, where the point's clear of its cubes' faces)
        if exact > 1e-3 * r {
            assert_eq!(view.cut(p, finest), cut, "1e-{deep:.0}: the level at {p:?}");
        }
        if let Some((far, way)) = view.measure(p, finest) {
            assert!((far - exact).abs() < 1e-9 * size && (length(way) - 1.0).abs() < 1e-9);
            let there = [0, 1, 2].map(|k| p[k] + way[k] * far);
            let left = view.distance(there, finest);
            assert!(left < 1e-3 * size, "1e-{deep:.0}: {left:e} from the point it measures {far:e} off to");
        }
    }
}

#[test]
fn the_sponge_keeps_its_digits_however_deep() {
    let mut random = Random(88172645463325252);
    dive(&Kind::Folds, &[1.0, 7.0, 15.0, 40.0, 100.0, 250.0], &mut random, |place, view, random| {
        check_sponge(place, view, 150, random);
    });
}

#[test]
fn the_sponge_keeps_its_digits_at_corners_and_edges() {
    // Beside points where every level's mirrors meet again and again: a cube's corners and edges, a hole's, middles
    const SPOTS: [(i64, i64); 12] =
        [(1, 1), (1, 3), (1, 9), (5, 9), (7, 9), (1, 2), (0, 1), (1, 4), (3, 4), (2, 3), (7, 27), (19, 27)];
    let mut random = Random(271828);
    for spot in 0..240 {
        let deep = [4, 12, 30][spot % 3];
        let center = [0; 3].map(|_| {
            let (over, under) = SPOTS[(random.float() * SPOTS.len() as f64) as usize];
            // (every fourth on the spot itself, the others some units off)
            let off = if spot % 4 == 0 { 0 } else { (2e4 * random.float()) as i64 - 10000 };
            let digits = IBig::from(10).pow(deep + 3) * IBig::from(over) / IBig::from(under) + IBig::from(off);
            let sign = if digits < IBig::ZERO { "-" } else { "" };
            let digits = format!("{:0>width$}", digits.unsigned_abs().to_string(), width = deep + 4);
            let point = digits.len() - deep - 3;
            format!("{sign}{}.{}", &digits[..point], &digits[point..])
        });
        let place = Place::new([&center[0], &center[1], &center[2]], 0.1f64.powi(deep as i32)).unwrap();
        let view = View::new(&Kind::Folds, &place, [0.0; 3], 1.0, REACH);
        check_sponge(&place, &view, 12, &mut random);
    }
}

/// What a ray meets half a pixel on is a wall's, in the color of the space it bounds, however close the camera is to it for
/// how far it sees: float32 numbers told a wall three drones off from the solid behind it by where it lies in a cube a
/// hundred thousand wide, and in every eighth frame of a dive all of it near the camera was gray (25 December 2026)
#[test]
fn the_sponges_walls_keep_their_color_up_close() {
    const FAR: f64 = 50000.0;
    let mut random = Random(161803);
    for round in 0..600 {
        // Before the wall of the whole sponge's own hole, at x = 1/3, and before its outer one, at x = -1
        let deep = 6 + round % 14;
        let digits = |from: f64, to: f64, random: &mut Random| {
            let first = format!("{:.6}", from + (to - from) * random.float());
            (0..deep + 6).fold(first, |all, _| all + &((10.0 * random.float()) as i64).to_string())
        };
        let hole = round % 2 == 0;
        let wall = if hole { format!("0.{}", "3".repeat(deep + 40)) } else { "-1".to_string() };
        let center = [wall, digits(-0.3, 0.3, &mut random), digits(-0.9, 0.9, &mut random)];
        let size = 0.1f64.powi(deep as i32) * 3f64.powf(random.float());
        let place = Place::new([&center[0], &center[1], &center[2]], size).unwrap();
        let far = 10f64.powf(3.0 * random.float() - 1.0);
        let view = View::new(&Kind::Folds, &place, [-far, 0.0, 0.0], 1.0, FAR);
        let View::Folds(view) = view else { unreachable!() };
        let drawn = view.drawn();
        for _ in 0..40 {
            let way = random.way();
            let met = far / way[0].abs().max(1e-3);
            let way = [way[0].abs().max(1e-3), way[1], way[2]];
            if met * length(way) > 0.5 * FAR {
                continue;
            }
            let p = way.map(|x| (1.0 - 0.5 * PIXEL) * met * x);
            let told = drawn.cut(p.map(|x| x as f32), PIXEL * length(p));
            assert_eq!(told, Some(if hole { 1 } else { 0 }), "1e-{deep}, {far:.2} off, at {p:?}");
        }
    }
}

#[test]
fn the_sponges_holes_keep_their_colors_from_far_away() {
    let mut random = Random(57721);
    for round in 0..200 {
        // Up to a thousand times its size away, or in it, the drone from much smaller than it to much bigger
        let off = 10f64.powf(5.0 * random.float() - 2.0);
        let center = random.way().map(|x| format!("{:.12}", off * x));
        let place = Place::new([&center[0], &center[1], &center[2]], 1.0).unwrap();
        let size = 10f64.powf(4.0 * random.float() - 2.0);
        let view = View::new(&Kind::Folds, &place, [0.0; 3], size, 50000.0);
        let View::Folds(view) = view else { unreachable!() };
        for _ in 0..40 {
            let there = [0; 3].map(|_| 2.4 * random.float() - 1.2);
            let p: V3 = std::array::from_fn(|k| (there[k] - center[k].parse::<f64>().unwrap()) / size);
            let (far, cut) = sponge_exactly(&place, p.map(|x| x * size), 8);
            if far > 1e-4 {
                let finest = 1e-4 / size;
                assert_eq!(view.cut(p, finest), cut, "{round}: {off:.3} off, a unit {size:.3}, the level at {there:?}");
            }
        }
    }
}

#[test]
fn a_cube_of_the_sponge_is_the_sponge_again() {
    let whole = View::new(&Kind::Folds, &Place::new(["0", "0", "0"], 1.0).unwrap(), [0.0; 3], 1.0, 4.0);
    // The cube at a corner of the third level down: 1/27 as big, 2/3 + 2/9 + 2/27 out each way
    let address = format!("{:.60}", 0.0).replace("0.0", "0.").replace(&"0".repeat(59), "") + &"962".repeat(20);
    let corner = Place::new([&address, &address, &address], 1.0 / 27.0).unwrap();
    let corner = View::new(&Kind::Folds, &corner, [0.0; 3], 1.0, 4.0);
    let (View::Folds(whole), View::Folds(corner)) = (whole, corner) else { unreachable!() };
    let mut random = Random(5);
    for _ in 0..500 {
        let p = random.way().map(|x| 0.9 * x);
        let (a, b) = (whole.distance(p, 1e-3), corner.distance(p, 1e-3));
        assert!((a - b).abs() < 1e-12, "{a} of the whole, {b} of its cube at {p:?}");
        if a > 1e-6 {
            assert_eq!(whole.cut(p, 1e-3).map(|level| level + 3), corner.cut(p, 1e-3));
        }
    }
}

/// The bulb's orbit of a map point in whole numbers, a step at a time
struct Orbit {
    z: [IBig; 3],
    c: [IBig; 3],
    bits: i64,
}

impl Orbit {
    fn new(place: &Place, p: V3) -> Orbit {
        let c = place.at(p);
        Orbit { z: c.clone(), c, bits: place.bits }
    }

    fn step(&mut self) {
        let b = self.bits as usize;
        let square = |a: [IBig; 2]| -> [IBig; 2] { [(&a[0] * &a[0] - &a[1] * &a[1]) >> b, (&a[0] * &a[1]) >> (b - 1)] };
        let eighth = |a: [IBig; 2]| square(square(square(a)));
        let z = &self.z;
        let rho = IBig::from((&z[0] * &z[0] + &z[1] * &z[1]).unsigned_abs().sqrt());
        let round = eighth([(&z[0] << b) / &rho, (&z[1] << b) / &rho]);
        let out = eighth([z[2].clone(), rho]);
        let made = [(&round[0] * &out[1]) >> b, (&round[1] * &out[1]) >> b, out[0].clone()];
        self.z = [0, 1, 2].map(|k| &made[k] + &self.c[k]);
    }

    fn floats(&self) -> V3 {
        self.z.each_ref().map(|x| to_float(x, self.bits))
    }
}

/// The bulb's distance from its point's own orbit: the first steps have stretched a view unit so far, each later one as
/// much as it can; what an orbit that has left tells is taken longer times
fn bulb_exactly(place: &Place, p: V3, first: usize, stretch: f64, longer: f64) -> f64 {
    let mut orbit = Orbit::new(place, p);
    let mut stretched = Wide::new(stretch, 0);
    for step in 0..first + bulb::MOST_KEPT + steps::MOST_AFTER {
        let z = orbit.floats();
        let r = length(z);
        if r > bulb::BAILOUT {
            return if step == 0 {
                (r - bulb::WITHIN) / place.unit.float()
            } else {
                Wide::new(longer * 0.5 * r * r.ln() / stretched.value, -stretched.exponent).float()
            };
        }
        if step >= first {
            // (r^2's 8th power's second part, by the angle from the pole)
            let rho = z[0].hypot(z[1]);
            let out = r.powi(8) * (8.0 * rho.atan2(z[2])).sin();
            let by = 8.0 * r.powi(7).max(out.abs() / rho);
            stretched = Wide::new(stretched.float() * by + place.unit.float(), 0);
        }
        orbit.step();
    }
    0.0
}

#[test]
fn the_bulb_keeps_its_digits_however_deep() {
    let mut random = Random(4242424242);
    let (mut told, mut rough) = (0, [0; 2]);
    let (mut bends, mut balls) = (0, 0);
    dive(&Kind::Bulb, &[1.0, 3.0, 6.0, 10.0, 16.0, 24.0], &mut random, |place, view, random| {
        let View::Bulb(view) = view else { unreachable!() };
        let deep = decades(place);
        for _ in 0..100 {
            let p = random.point();
            let r = length(p);
            let shell = &view.shells[shell_of(REACH, r)];
            let exact = bulb_exactly(place, p, view.skipped + shell.start, shell.stretch, bulb::LENGTHEN);
            let floats = [view.distance(p, 1e-9 * r), view.distance(p.map(|x| x as f32), 1e-9 * r) as f64];
            told += 1;
            for (far, rough) in floats.iter().zip(&mut rough) {
                let off = (far - exact).abs() / r;
                *rough += (off >= PIXEL) as usize;
            }
        }
        // Each ball's start: the steps before it, taken in one go, are the point's own orbit's there
        for shell in &view.shells {
            let p = random.way().map(|x| x * shell.radius);
            let (mut camera, mut point) = (Orbit::new(place, [0.0; 3]), Orbit::new(place, p));
            for _ in 0..view.skipped + shell.start {
                camera.step();
                point.step();
            }
            for k in 0..3 {
                let moved = to_float(&(&point.z[k] - &camera.z[k]), place.bits);
                let told: f64 = (0..3).map(|j| shell.turn[k][j] * p[j]).sum();
                let off = (moved - told).abs() / (shell.stretch * shell.radius);
                assert!(off < PIXEL, "1e-{deep:.0}: a ball {} across starts {off:.1e} off", shell.radius);
            }
            // (and where a curve starts it, some steps on)
            let bent = &shell.bent;
            for _ in shell.start..bent.start {
                camera.step();
                point.step();
            }
            for k in 0..3 {
                let moved = to_float(&(&point.z[k] - &camera.z[k]), place.bits);
                let off = (moved - bent.offset[k].told(p)).abs() / (bent.stretch * shell.radius);
                assert!(off < PIXEL, "1e-{deep:.0}: a ball {} across is bent {off:.1e} off", shell.radius);
            }
            bends += bent.start - shell.start;
            balls += 1;
        }
    });
    // (Deep down the power stretches one way far more than another, and what's left out of the one is seen in the other. In
    // 400 dives 1 point in 24,000 was over a pixel off, by 3 at most. With a float32's digits it's about as few overall, but
    // up to 1 in 10 of a single view)
    assert!(rough[0] * 100 < told && rough[1] * 30 < told, "{rough:?} of {told} points over a pixel off");
    assert!(bends > balls, "{balls} balls' points start only {bends} steps further along by their curves");
}

#[test]
fn between_two_lobes_of_the_bulb_every_ball_has_a_start() {
    // (where the camera's orbit hardly stretches for tens of steps: more than are kept, before the least ball's start)
    let place = Place::new(["0.5097085184416785", "0.3288739198509913", "0.4086927076322923"], 1.8e-7).unwrap();
    let whole = View::new(&Kind::Bulb, &place, [0.0; 3], 1.0, REACH);
    let View::Bulb(view) = &whole else { unreachable!() };
    assert_eq!((view.shells.len(), view.orbit.len()), (SHELLS, bulb::MOST_KEPT));
    let mut random = Random(47);
    for _ in 0..300 {
        let p = random.point();
        let r = length(p);
        // (0, as inside, where the kept steps end before the point's orbit has left)
        let far = view.distance(p, 1e-9 * r);
        let shell = &view.shells[shell_of(REACH, r)];
        let exact = bulb_exactly(&place, p, view.skipped + shell.start, shell.stretch, bulb::LENGTHEN);
        let off = (far - exact).abs() / r;
        assert!(far == 0.0 || off < PIXEL, "{off:.1e} off at {p:?}");
    }
}

/// A point in the numbers of a whole's k-th bud, in whole numbers, and how big that is
fn bud_exactly(z: &[IBig; 3], k: usize, bits: i64) -> ([IBig; 3], f64) {
    let part = |x: &IBig, f: f64| (x * whole(f, 200)) >> 200usize;
    let step = buds::turns()[0][1];
    let back =
        |steps: usize| (0..steps).fold([1.0, 0.0], |[a, b], _| [a * step[0] - b * step[1], a * step[1] + b * step[0]]);
    let grown = |steps: usize| (0..steps).fold(1.0, |by, _| by * buds::GROWTH);
    let (mut at, mut size) = (z.clone(), 1.0);
    for _ in 0..k / buds::ZOOM {
        let ([c, s], by) = (back(buds::ZOOM), grown(buds::ZOOM));
        let [x, y, z] = at;
        at = [part(&x, c) - part(&y, s), part(&x, s) + part(&y, c), part(&z, by)];
        size /= by;
    }
    let (by, to, bud) = buds::first_bud();
    // (the numbers of one step in, as they stand)
    let ([c, s], more) = (back(k % buds::ZOOM), grown(k % buds::ZOOM));
    let by = by.map(|[x, y, z]| [x * c + y * s, y * c - x * s, z * more]);
    size /= more;
    let q = [0, 1, 2].map(|row| (0..3).map(|j| part(&at[j], by[row][j])).sum::<IBig>() + whole(to[row], bits));
    (q, size * bud)
}

/// A float in whole numbers, so many bits of them
fn whole(f: f64, bits: i64) -> IBig {
    let (own, power) = (f.abs().to_bits(), (f.abs().to_bits() >> 52) as i64);
    let digits = IBig::from(own & ((1 << 52) - 1) | ((power > 0) as u64) << 52) * f.signum() as i64;
    let by = power.max(1) - 1075 + bits;
    if by < 0 { digits >> by.unsigned_abs() as usize } else { digits << by as usize }
}

/// A whole that a point is told from: the point in its numbers, how big it is, how far at least a line goes to where it's
/// the nearest, and how far it is from the cones it lies in and its own
#[derive(Clone)]
struct Told {
    z: [IBig; 3],
    size: f64,
    soonest: f64,
    own: f64,
}

/// The Romanesco told at a point by itself, bud by bud from the whole in, each the nearest of all that may be: how far a
/// line may go from it, how far it is from the last one, and its color (view units)
fn romanesco_exactly(place: &Place, p: V3, fine: f64) -> [f64; 3] {
    let bits = place.bits + 64;
    let hull = |z: &[IBig; 3]| {
        // (by more digits than a float has: what's left of the two)
        let root = IBig::from((&z[0] * &z[0] + &z[1] * &z[1]).unsigned_abs().sqrt());
        let side = (&root * whole(buds::HULL[0], 200) + &z[2] * whole(buds::HULL[1], 200)) >> 200usize;
        let foot = whole(buds::LOW, bits) - &z[2];
        let rim = &root - whole(buds::RIM, bits);
        (side.max(foot).max(rim), to_float(&root, bits), to_float(&z[2], bits))
    };
    // (down from one: how far it is from the last, what its levels add to the color, and the next nearest on the way)
    let down = |from: Told| -> (f64, f64, Vec<Told>) {
        let Told { mut z, mut size, soonest, mut own } = from;
        let (mut tone, mut beside) = (0.0, Vec::new());
        while own <= buds::START * size && size >= buds::SMALL * fine {
            let (_, out, up) = hull(&z);
            let along = out * buds::CONE[1] - up * buds::CONE[0];
            let off = out * buds::CONE[0] + up * buds::CONE[1];
            let steps = -(along + buds::HIGHER * off.abs()).max(0.02 * out.hypot(up)).ln() / buds::GROWTH.ln();
            let steps = steps.floor().max(0.0) as usize;
            // (the cones' distances compared as whole numbers: the nearest two may be as far to a hair)
            let mut told: Vec<(IBig, usize, [IBig; 3], f64)> = (steps.saturating_sub(16)..=steps + 16)
                .map(|k| (k, bud_exactly(&z, k, bits)))
                .map(|(k, (q, by))| ((hull(&q).0 * whole(by, 200)) >> 200usize, k, q, by))
                .collect();
            told.sort_by(|a, b| a.0.cmp(&b.0));
            let (first, next) = (to_float(&told[0].0, bits) * size, to_float(&told[1].0, bits) * size);
            let apart = to_float(&(&told[1].0 - &told[0].0), bits) * size;
            let (_, _, q, by) = told.swap_remove(1);
            let its = own.max(next);
            beside.push(Told { z: q, size: size * by, soonest: soonest.max(its).max(0.5 * apart), own: its });
            own = own.max(first);
            let (_, _, q, by) = told.swap_remove(0);
            (z, size) = (q, size * by);
            let seen = ((fine / size - 0.1) / 0.9).clamp(0.0, 1.0);
            let high = (to_float(&z[2], bits) + buds::CONE[0]) / buds::CONE[0];
            tone += (1.0 - seen * seen * (3.0 - 2.0 * seen)) * buds::ROUND * (high.max(buds::LEAST) - buds::MIDDLE);
        }
        (own, tone, beside)
    };
    let (z, size) = (place.at(p).map(|x| x << 64usize), 1.0 / place.unit.float());
    let own = to_float(&hull(&z).0, bits) * size;
    let (own, tone, mut beside) = down(Told { z, size, soonest: f64::NEG_INFINITY, own });
    let mut clear = own;
    beside.sort_by(|a, b| a.soonest.total_cmp(&b.soonest));
    if beside.first().is_some_and(|first| first.soonest + fine < clear) {
        let first = beside.swap_remove(0);
        let soonest = first.soonest;
        let (its, _, more) = down(first);
        clear = clear.min(its.max(soonest + fine));
        beside.extend(more);
    }
    [beside.iter().fold(clear, |clear, b| clear.min(b.soonest + fine)), own, buds::FIRST_TONE + tone]
}

#[test]
fn the_romanesco_keeps_its_digits_however_deep() {
    let dives = |seed: u64| {
        let mut random = Random(seed);
        // (points anywhere, and points a ray stops at)
        let (mut all, mut off) = ([0; 2], [0; 2]);
        dive(&Kind::Buds, &[0.0, 3.0, 20.0, 250.0], &mut random, |place, view, random| {
            let View::Buds(buds) = view else { unreachable!() };
            assert!(buds.nodes.len() <= buds::MOST_NODES);
            for k in 0..90 {
                let met = k % 3 > 0;
                let way = random.way();
                let p = if met {
                    let Some(far) = view.meets([0.0; 3], way, PIXEL, REACH) else { continue };
                    way.map(|x| x * far)
                } else {
                    random.point()
                };
                let (r, fine) = (length(p), PIXEL * length(p));
                let [clear, own, tone] = romanesco_exactly(place, p, fine);
                let clear = clear.min(buds.shells[shell_of(REACH, r)].sure - r);
                let close = |a: f64, b: f64, by: f64| (a - b).abs() <= by;
                let turned = |a: f64| ((a - tone + 1.0).rem_euclid(2.0) - 1.0).abs();
                let told = buds.told(p, fine);
                let single = buds.told(p.map(|x| x as f32), fine);
                // (one it stops at may be told by the next of two as near, a hundredth of a pixel further; the
                // others have no color to see)
                let least = if met { 0.05 * fine } else { 1e-3 * fine };
                let right = close(told.clear, clear, least)
                    && close(told.own, own, least + 1e-9 * own.abs())
                    && (!met || turned(told.tone) < 0.015)
                    && close(single.clear as f64, clear, 0.1 * fine + 1e-4 * clear.abs())
                    && close(single.own as f64, own, 0.1 * fine + 1e-4 * own.abs())
                    && (!met || turned(single.tone as f64) < 0.05);
                all[met as usize] += 1;
                off[met as usize] += !right as usize;
            }
        });
        (off, all)
    };
    let (mut off, mut all) = ([0; 2], [0; 2]);
    std::thread::scope(|threads| {
        let dives = [61, 62, 63].map(|seed| threads.spawn(move || dives(seed)));
        for (its_off, its_all) in dives.map(|dive| dive.join().unwrap()) {
            (0..2).for_each(|k| (off[k], all[k]) = (off[k] + its_off[k], all[k] + its_all[k]));
        }
    });
    // (the nearest two buds aren't always of the lattice's four: seldom for a point on one)
    println!("told wrong: {} of {} anywhere, {} of {} met", off[0], all[0], off[1], all[1]);
    assert!(off[0] * 10 < all[0] && all[1] > 300 && off[1] * 50 < all[1], "{off:?} of {all:?} told wrong");
}

/// The shader's own numbers are the engine's
#[test]
fn the_romanescos_shader_has_its_numbers() {
    let path = format!("{}/../../godot/march_buds.gdshaderinc", env!("CARGO_MANIFEST_DIR"));
    let text = std::fs::read_to_string(path).unwrap();
    let numbers = |name: &str| -> Vec<f64> {
        let (_, rest) = text.split_once(&format!(" {name} = ")).unwrap_or_else(|| panic!("no {name}"));
        let value = rest.split_once(';').unwrap().0.replace("vec2", "").replace("vec3", "").replace("mat3", "");
        value.split(|c: char| !"0123456789.e-".contains(c)).filter_map(|x| x.parse().ok()).collect()
    };
    let (by, to, bud) = buds::first_bud();
    let columns: Vec<f64> = (0..3).flat_map(|c| by.map(|row| row[c])).collect();
    for (name, is) in [
        ("HULL", buds::HULL.to_vec()),
        ("LOW", vec![buds::LOW]),
        ("WIDE", vec![buds::RIM]),
        ("CONE", buds::CONE.to_vec()),
        ("MOST_LEVELS", vec![buds::MOST_LEVELS as f64]),
        ("START", vec![buds::START]),
        ("SMALL", vec![buds::SMALL]),
        ("RELAX", vec![buds::RELAX]),
        ("BUD", columns),
        ("TO", to.to_vec()),
        ("BIG", vec![bud]),
        ("STEPS_UP", vec![1.0 / buds::GROWTH.ln()]),
        ("ROUND", vec![buds::ROUND]),
        ("MIDDLE", vec![buds::MIDDLE]),
        ("LEAST", vec![buds::LEAST]),
    ] {
        let its = numbers(name);
        assert!(
            its.len() == is.len() && its.iter().zip(&is).all(|(a, b)| (a - b).abs() < 1e-9),
            "{name}: {its:?}, {is:?}"
        );
    }
    assert!(text.contains(&format!("uniform vec4 nodes[{}];", 5 * buds::MOST_NODES)));
    assert!(text.contains(&format!("{} * abs(", buds::HIGHER)));
}

/// A round of the Mandelbox of an inner radius 1/2 in whole numbers: the point, how much the ball fold grew it, and which
/// folds it met
fn box_round(z: &[IBig; 3], c: &[IBig; 3], bits: i64, scale: f64) -> ([IBig; 3], f64, u32) {
    let b = bits as usize;
    let one = IBig::ONE << b;
    let mut met = 0;
    let folded: [IBig; 3] = std::array::from_fn(|k| {
        let x = &z[k];
        if *x > one {
            met |= 1 << (2 * k);
            &one * IBig::from(2) - x
        } else if *x < -&one {
            met |= 2 << (2 * k);
            &one * IBig::from(-2) - x
        } else {
            x.clone()
        }
    });
    let square: IBig = folded.iter().map(|x| x * x).sum::<IBig>() >> b;
    let held = if square < &one >> 2 {
        met |= 64;
        &one >> 2
    } else if square < one {
        met |= 128;
        square
    } else {
        one
    };
    let twice = IBig::from((2.0 * scale) as i64);
    let made = [0, 1, 2].map(|k| ((&folded[k] * &twice) << b) / (&held * IBig::from(2)) + &c[k]);
    (made, 1.0 / to_float(&held, bits), met)
}

/// So many of a test's points, some thousands, may not be over a pixel off ([`check_box`])
const ROUGH: usize = 5;

/// Some points about a view's camera against the Mandelbox's orbit of each in whole numbers, each round's stretch from the
/// point's start on as View::distance() has it. Told: how many were over a pixel off. (What a ball's rounds taken in one go
/// leave out moves a point by under a pixel. The distance may change by many times that, each later ball fold's stretch
/// going by where the point is in it: 2 points of 300,000 were over a pixel off, by 3 and 7)
fn check_box(place: &Place, view: &steps::View, scale: f64, points: usize, random: &mut Random) -> usize {
    let mut rough = 0;
    let (deep, formula, unit) = (decades(place), &view.formula, place.unit.float());
    for _ in 0..points {
        let p = random.point();
        let start = view.at_start(p).0;
        let first = view.skipped + start.round;
        let (c, mut z) = (place.at(p), place.at(p));
        let mut stretched = Wide::new(start.stretch, 0);
        let (mut exact, finest) = (0.0, 1e-9 * length(p));
        for round in 0..first + steps::MOST_KEPT + steps::MOST_AFTER {
            if round >= first {
                // How far out of the cube its number furthest out is
                let share = 1.0 / (1.0 + scale);
                let off = |k: usize| (to_float(&z[k], place.bits) - share * to_float(&c[k], place.bits)).abs();
                let past = off(0).max(off(1)).max(off(2)) - 2.0 * scale.abs() / (scale.abs() - 1.0);
                // (its rounds by offsets don't ask whether it's gone)
                let alone = round + 1 >= view.skipped + view.orbit.len() || stretched.float() * finest > formula.plain;
                if alone && past > steps::CLEAR {
                    let moved = Wide::new(stretched.float() + (-share).max(0.0) * unit, 0);
                    exact = steps::CAREFUL * Wide::new(past / moved.value, -moved.exponent).float();
                    break;
                }
            }
            let (made, grown, _) = box_round(&z, &c, place.bits, scale);
            if round >= first {
                stretched = Wide::new(stretched.float() * grown * scale.abs() + unit, 0);
            }
            z = made;
        }
        // (a point the box is out of sight of is as far as a float32 can say)
        let size = length(p).max(exact);
        if exact < 1.0e9 * REACH {
            for far in [view.distance(p, finest), view.distance(p.map(|x| x as f32), finest) as f64] {
                let off = (far - exact).abs() / size;
                assert!(off < 20.0 * PIXEL, "1e-{deep:.0}: {off:.1e} off at {p:?}");
                rough += (off >= PIXEL) as usize;
            }
        }
    }
    rough
}

#[test]
fn the_mandelbox_keeps_its_digits_however_deep() {
    for (scale, seed) in [(2.0, 1), (-1.5, 2)] {
        let mut random = Random(88172645463325252 + seed);
        let mut rough = 0;
        dive(&mandelbox(scale), &[1.0, 5.0, 14.0, 40.0, 120.0], &mut random, |place, view, random| {
            let View::Steps(view) = view else { unreachable!() };
            rough += check_box(place, view, scale, 60, random);
        });
        assert!(rough < ROUGH, "scale {scale}: {rough} points over a pixel off");
    }
}

#[test]
fn the_mandelbox_keeps_its_digits_on_a_crease() {
    // A dive that stays on one fold's crease: at each stop, of the walls that some rays meet the one nearest to where the
    // points begin to fold otherwise at that round, and right on it, by halving
    let mut random = Random(314159265);
    for scale in [2.0, -1.5, 2.0, -1.5] {
        let formula = Arc::new(Formula::mandelbox(scale, 0.5));
        let start = if scale > 0.0 { ["7.3", "2.2", "4.1"] } else { ["2.3", "1.2", "1.7"] };
        let mut place = Place::new(start, 0.01).unwrap();
        let mut crease = None;
        let differ = |a: &[IBig; 3], b: &[IBig; 3], bits: i64, most: usize| -> Option<usize> {
            let (mut x, mut y) = (a.clone(), b.clone());
            (0..most).find(|_| {
                let (one, other) = (box_round(&x, a, bits, scale), box_round(&y, b, bits, scale));
                (x, y) = (one.0, other.0);
                one.2 != other.2
            })
        };
        let (mut cuts, mut still, mut rough) = (0, 0, 0);
        for _ in 0..3000 {
            if decades(&place) > 24.0 {
                break;
            }
            // (Now and then nothing but the crease's own ends is left in view: begun again)
            if still == 100 {
                (place, crease, still) = (Place::new(start, 0.01).unwrap(), None, 0);
            }
            still += 1;
            let view = View::new(&Kind::Steps(formula.clone()), &place, [0.0; 3], 1.0, REACH);
            let mut best: Option<(f64, [IBig; 3], usize)> = None;
            for _ in 0..8 {
                let way = random.way();
                let Some(far) = view.meets([0.0; 3], way, PIXEL, 300.0) else { continue };
                let near = way.map(|x| 0.97 * x * far);
                let off = random.way();
                let from = place.at(near);
                let to = place.at([0, 1, 2].map(|k| near[k] + off[k] * far));
                let most = crease.map_or(200, |round| round + 1);
                let Some(round) = differ(&from, &to, place.bits, most) else { continue };
                if crease.is_some_and(|its| its != round) {
                    continue;
                }
                let (mut on, mut past) = (from.clone(), to);
                for _ in 0..80 {
                    let middle = [0, 1, 2].map(|k| (&on[k] + &past[k]) >> 1);
                    match differ(&from, &middle, place.bits, round + 1) {
                        Some(_) => past = middle,
                        None => on = middle,
                    }
                }
                let moved = length([0, 1, 2].map(|k| to_float(&(&on[k] - &from[k]), place.bits))) / far;
                if best.as_ref().is_none_or(|b| moved < b.0) {
                    best = Some((moved, on, round));
                }
            }
            let Some((_, on, round)) = best else { continue };
            let before = std::mem::replace(&mut place.center, on);
            let clear = View::new(&Kind::Steps(formula.clone()), &place, [0.0; 3], 1.0, REACH).step([0.0; 3], 1e-6);
            if clear <= 0.0 {
                place.center = before;
                continue;
            }
            crease = Some(round);
            still = 0;
            place.scale((10.0 / clear).clamp(0.01, 1e6), [0.0; 3]);
            let view = steps::View::new(&formula, &place, [0.0; 3], 1.0, REACH);
            cuts = cuts.max(view.splits.len());
            rough += check_box(&place, &view, scale, 12, &mut random);
        }
        assert!(decades(&place) > 24.0 && cuts > 0, "scale {scale}: to 1e-{:.0}, {cuts} cuts", decades(&place));
        assert!(rough < ROUGH, "scale {scale}: {rough} points over a pixel off");
    }
}

#[test]
fn the_mandelbox_keeps_its_digits_on_the_planes_every_round_folds_at() {
    // A point at x = 1 or -1 comes back to one of them round after round
    let mut random = Random(1618);
    let mut rough = 0;
    for spot in 0..60 {
        let scale = if spot % 2 == 0 { 2.0 } else { -1.5 };
        let formula = Arc::new(Formula::mandelbox(scale, 0.5));
        let center: [String; 3] = std::array::from_fn(|k| {
            let side = if random.float() < 0.5 { "1" } else { "-1" };
            if k <= spot % 3 { side.into() } else { format!("{:.17}", 2.0 * random.float() - 1.0) }
        });
        for unit in [1.0e-3, 1.0e-9, 1.0e-15] {
            let mut place = Place::new([&center[0], &center[1], &center[2]], unit).unwrap();
            if spot % 4 > 1 {
                place.scale(1.0, random.way().map(|x| 4.0 * x));
            }
            let view = steps::View::new(&formula, &place, [0.0; 3], 1.0, REACH);
            rough += check_box(&place, &view, scale, 6, &mut random);
        }
    }
    assert!(rough < ROUGH, "{rough} points over a pixel off");
}

#[test]
fn a_mandelbox_is_told_no_further_than_it_is_from_outside() {
    let mut random = Random(41);
    for scale in [2.0, 3.0, -1.5, -2.0] {
        let Kind::Steps(formula) = mandelbox(scale) else { unreachable!() };
        for _ in 0..500 {
            let out = 10.0_f64.powf(0.5 + random.float());
            let at = random.way().map(|x| format!("{:.9}", out * x));
            let place = Place::new([&at[0], &at[1], &at[2]], 1.0).unwrap();
            let view = steps::View::new(&formula, &place, [0.0; 3], 1.0, REACH);
            // (its middle, the origin, is in it)
            let told = view.distance([0.0_f64; 3], 1e-9);
            assert!(told <= out, "scale {scale}: {told} of {out} at {at:?}");
        }
    }
}

/// The Menger sponge as a list: mirrored into one corner of the cube (its sides, then their order, then the hole's), and
/// that corner's cube made as big as the whole
fn sponge_steps() -> Formula {
    let mirror = |normal: V3, offset: f64| Step::Mirror(normal, offset);
    let steps = [
        mirror([1.0, 0.0, 0.0], 0.0),
        mirror([0.0, 1.0, 0.0], 0.0),
        mirror([0.0, 0.0, 1.0], 0.0),
        mirror([1.0, -1.0, 0.0], 0.0),
        mirror([1.0, 0.0, -1.0], 0.0),
        mirror([0.0, 1.0, -1.0], 0.0),
        Step::Scale(3.0),
        mirror([0.0, 0.0, -1.0], 1.0),
        Step::Shift([-2.0, -2.0, 0.0]),
    ];
    Formula::new(&steps, 6.0, 3f64.sqrt())
}

#[test]
fn a_list_is_the_fractal_it_is_a_list_of() {
    let mut random = Random(2718);
    // The bulb's distance by its list and by each point's own orbit, over a pixel off as seldom as by its own code
    let formula = Arc::new(Formula::mandelbulb(8));
    let (mut told, mut rough) = (0, 0);
    dive(&Kind::Bulb, &[1.0, 4.0, 9.0, 16.0], &mut random, |place, _, random| {
        let list = steps::View::new(&formula, place, [0.0; 3], 1.0, REACH);
        for _ in 0..100 {
            let p = random.point();
            let start = list.at_start(p).0;
            let exact = bulb_exactly(place, p, list.skipped + start.round, start.stretch, 1.0);
            told += 1;
            rough += ((list.distance(p, 1e-9 * length(p)) - exact).abs() >= PIXEL * length(p)) as usize;
        }
    });
    assert!(rough * 100 < told, "{rough} of {told} points over a pixel off");
    // The sponge's: a list's distance is told by a ball about each cube, its own code's by the cube
    let formula = Arc::new(sponge_steps());
    dive(&Kind::Folds, &[1.0, 8.0, 30.0], &mut random, |place, view, random| {
        let list = steps::View::new(&formula, place, [0.0; 3], 1.0, REACH);
        for _ in 0..100 {
            let p = random.point();
            let (cube, ball) = (view.step(p, 1e-4), list.distance(p, 1e-4));
            assert!(ball <= cube + PIXEL * length(p), "1e-{:.0}: {ball} for {cube} at {p:?}", decades(place));
            assert!(ball >= 0.05 * cube - PIXEL * length(p), "1e-{:.0}: {ball} for {cube} at {p:?}", decades(place));
        }
    });
}

/// A map file's list that stretches by a hair a round has its camera's orbit followed for ever, near enough, each round
/// kept (from the middle, which never leaves), and the memory there isn't ends the game: it's refused, as are more steps
/// or powers than can be worked out. The slowest there may be is followed from 100 decades down in no time
#[test]
fn a_list_too_slow_to_follow_is_refused() {
    let of = |steps: &[Step]| Formula::from_file(steps, 6.0, 3f64.sqrt());
    for by in [1.000001, -1.000001, 1.001, 1.04] {
        assert!(of(&[Step::Box(1.0), Step::Scale(by)]).is_err_and(|e| e.contains("scale")), "{by}");
    }
    assert!(of(&[Step::Scale(1.2), Step::Add, Step::Scale(1.0 / 1.199)]).is_err());
    assert!(of(&[Step::Power(8), Step::Power(4), Step::Add]).is_err_and(|e| e.contains("power 32")));
    assert!(
        of(&vec![Step::Mirror([1.0, 0.0, 0.0], 0.0); steps::MOST_STEPS + 1]).is_err_and(|e| e.contains("65 steps"))
    );
    // Scales that undo each other are none, whatever their last digit; one that shrinks may
    for scales in [[1.1, 1.0 / 1.1], [49.0, 1.0 / 49.0], [0.5, 1.0]] {
        assert_eq!(of(&[Step::Scale(scales[0]), Step::Power(2), Step::Scale(scales[1])]).unwrap().patience, 2.0);
    }
    assert_eq!(of(&sponge_steps().steps).unwrap(), sponge_steps());
    let slowest = Arc::new(of(&[Step::Box(1.0), Step::Scale(steps::SLOWEST)]).unwrap());
    let place = Place::new(["0", "0", "0"], 1e-100).unwrap();
    let rounds = steps::View::new(&slowest, &place, [0.0; 3], 1.0, REACH).orbit.len();
    assert!(rounds < 10_000, "{rounds} rounds");
}

#[test]
fn a_list_writes_its_own_shader() {
    // Only the operations it has, the shared parts by their files; each name told before it's used
    let lists = [Formula::mandelbox(2.0, 0.5), Formula::mandelbulb(8), sponge_steps()];
    for formula in lists.into_iter().chain(LISTED.map(listed)) {
        let text = shader::write(&formula, shader::Pass::Main, Sort::Either);
        let last = formula.settling.as_ref().map_or(0, |settling| settling.math.ops.len());
        for (node, _) in formula.math.ops.iter().enumerate() {
            let times = 2 + (node < last) as usize;
            assert_eq!(text.matches(&format!("float n{node} = ")).count(), times, "n{node}");
        }
        assert!(!text.contains("NaN") && !text.contains("inf") && text.contains("march_steps.gdshaderinc"));
        // (and the same into a smaller picture first, but for how it's drawn)
        let low = shader::write(&formula, shader::Pass::Low, Sort::Either);
        assert!(low.starts_with("shader_type canvas_item;") && low.contains("march_low.gdshaderinc"));
        let first = shader::write(&formula, shader::Pass::First, Sort::Arcs);
        assert!(first.starts_with("shader_type canvas_item;") && first.contains("march_first.gdshaderinc"));
        assert_eq!(low.lines().skip(2).filter(|&line| !text.contains(line)).count(), 1);
        // (by one sort of steps alone: nothing of the other's, which would take room in the GPU from its rays)
        let [balls, arcs] = [Sort::Balls, Sort::Arcs].map(|sort| shader::write(&formula, shader::Pass::Low, sort));
        assert!(["Folds", "march_near", "march_arcs", "most_short"].iter().all(|of| !balls.contains(of)));
        assert!(arcs.contains("#define ONLY_ARCS") == formula.cube.is_some() && !arcs.contains("most_short"));
        let layout = shader::Layout::new(&formula);
        let place = Place::new(["0.3", "1.1", "0.7"], 1e-3).unwrap();
        let view = steps::View::new(&Arc::new(formula), &place, [0.0; 3], 1.0, REACH);
        let numbers = shader::numbers(&view, &layout);
        assert_eq!(numbers.orbit.len(), layout.stride() * view.orbit.len());
        assert_eq!(numbers.starts.len(), 4 * view.starts.len());
        assert!(view.shells.iter().all(|s| matches!(s, Next::Start(at) if *at < view.starts.len())));
    }
}

/// Some points about a view's camera against the list's steps done to each in whole numbers: how many were over a pixel off
fn check_listed(place: &Place, view: &steps::View, points: usize, random: &mut Random) -> usize {
    let (formula, bits, mut rough) = (&view.formula, place.bits, 0);
    let fixed = formula.math.fixed(bits, formula.stretch);
    for _ in 0..points {
        let p = random.point();
        let start = view.at_start(p).0;
        let first = view.skipped + start.round;
        let (c, finest) = (place.at(p), 1e-6 * length(p));
        let [x, y, z] = c.clone();
        let mut z = [x, y, z, IBig::ZERO];
        let floats = |z: &[IBig]| [0, 1, 2].map(|k| to_float(&z[k], bits));
        let mut stretched = Wide::new(start.stretch, 0);
        let mut exact = 0.0;
        for round in 0..first + steps::MOST_KEPT + steps::MOST_AFTER {
            let at = floats(&z);
            if formula.settling.is_none() && length(at) > formula.bailout && round >= first {
                let alone = round + 1 >= view.skipped + view.orbit.len() || stretched.float() * finest > formula.plain;
                if alone {
                    let over = if round == 0 { place.unit } else { stretched };
                    exact = Wide::new((length(at) - formula.within) / over.value, -over.exponent).float();
                    break;
                }
            }
            let made = formula.math.exactly(&z, &c, &fixed);
            let by = to_float(&made[formula.stretch], bits);
            z = formula.out.map(|node| made[node].clone());
            if round >= first {
                stretched = stretched.times(by);
                if formula.settling.is_some() && by == 1.0 {
                    let past = length(floats(&c)) - 1.001 * formula.within;
                    exact = past / place.unit.float();
                    if past <= steps::OUTSIDE * formula.within {
                        exact = exact.max(settled_exactly(formula, floats(&z)) / stretched.float());
                    }
                    break;
                }
            }
        }
        let size = length(p).max(exact);
        if exact < 1.0e9 * REACH {
            for far in [view.distance(p, finest), view.distance(p.map(|x| x as f32), finest) as f64] {
                let off = (far - exact).abs() / size;
                assert!(off < 20.0 * PIXEL, "1e-{:.0}: {far} for {exact} at {p:?}", decades(place));
                rough += (off >= PIXEL) as usize;
            }
        }
    }
    rough
}

/// How far a settled point is from the nearest mark, its numbers in order (their signs off where the steps' ball is about
/// the origin alone), as far out as it is
fn settled_exactly(formula: &Formula, z: V3) -> f64 {
    let settling = formula.settling.as_ref().unwrap();
    let signed = formula.within < 1e6;
    let mut sorted = if signed { z } else { z.map(f64::abs) };
    sorted.sort_by(|a, b| b.total_cmp(a));
    let far = |mark: &V3| length([0, 1, 2].map(|k| sorted[k] - mark[k]));
    let near = settling.marks.iter().map(far).fold(f64::INFINITY, f64::min);
    steps::MARKED * near * (0.5 * length(z) / formula.within).max(1.0)
}

#[test]
fn a_maps_own_steps_keep_their_digits_however_deep() {
    for (seed, name) in LISTED.iter().enumerate() {
        let (mut random, mut rough) = (Random(88172645463325252 + seed as u64), 0);
        dive(
            &Kind::Steps(Arc::new(listed(name))),
            &[1.0, 5.0, 14.0, 40.0, 120.0],
            &mut random,
            |place, view, random| {
                let View::Steps(view) = view else { unreachable!() };
                rough += check_listed(place, view, 200, random);
            },
        );
        println!("{name}: {rough} points over a pixel off");
        assert!(rough < ROUGH, "{name}: {rough} points over a pixel off");
    }
}

/// By the middle of an edge of the Jerusalem cube's, where the most creases meet, and where a point sleeps or not by which
/// side of some it's on; down to where what's far off is past any float
#[test]
fn a_point_asleep_keeps_its_digits() {
    let (mut random, mut rough) = (Random(577), 0);
    let formula = Arc::new(listed("jerusalem_cube"));
    for decades in [2, 6, 30, 120] {
        for _ in 0..60 {
            let mut place = Place::new(["1", "0", "1"], 10f64.powi(-decades)).unwrap();
            place.scale(1.0, random.way().map(|x| 100.0 * x));
            let view = steps::View::new(&formula, &place, [0.0; 3], 1.0, REACH);
            rough += check_listed(&place, &view, 40, &mut random);
        }
    }
    // (a part of a ball here has as many cuts as it may, and the plane past which points sleep is one more)
    let place = Place::new(["0.8578641932056383", "-0.1715733668643034", "0.9705622156638258"], 7.48e-7).unwrap();
    let view = steps::View::new(&formula, &place, [0.0; 3], 1.0, REACH);
    rough += check_listed(&place, &view, 200, &mut random);
    assert!(rough < ROUGH, "{rough} points over a pixel off");
    for unit in [1e-300, 1e-312] {
        let place = Place::new(["1", "1", "1"], unit).unwrap();
        let far = steps::View::new(&formula, &place, [0.0; 3], 1.0, REACH).distance([10.0; 3], 1e-6);
        assert!((far - 300f64.sqrt()).abs() < 1e-6, "{unit:e}: {far}");
    }
}

/// The points of a map's fractal found the other way, a copy's copy or a mirror's mirror image at random: none is nearer
/// to any place than the map tells, and the nearest isn't many times further
#[test]
fn a_maps_own_steps_tell_no_more_than_their_fractal_is_off() {
    let phi = (1.0 + 5f64.sqrt()) / 2.0;
    let signs = || (0..8).map(|k| [0, 1, 2].map(|i| if k >> i & 1 == 0 { 1.0 } else { -1.0 }));
    let turns = |[x, y, z]: V3| [[x, y, z], [y, z, x], [z, x, y]];
    let times = |a: V3, b: V3| [0, 1, 2].map(|k| a[k] * b[k]);
    // (every other sign of a corner with a 0 is the same corner twice: as well)
    let orders = turns([2.0, 1.0, 0.0]).into_iter().chain(turns([1.0, 2.0, 0.0]));
    let octahedron: Vec<V3> = orders.flat_map(|v| signs().map(move |s| times(v, s))).collect();
    let around = std::iter::once([1.0; 3]).chain(turns([0.0, 1.0 / phi, phi]));
    let dodecahedron: Vec<V3> = around.flat_map(|v| signs().map(move |s| times(v, s))).collect();
    // (a cube's corners, and smaller yet the middles of its edges)
    let side = 2f64.sqrt() - 1.0;
    let corners = signs().map(|v| (v, side));
    let edges = turns([0.0, 1.0, 1.0]).into_iter().flat_map(|v| signs().map(move |s| (times(v, s), side * side)));
    let jerusalem: Vec<(V3, f64)> = corners.chain(edges).collect();
    let by = |corners: Vec<V3>, scale: f64| -> Vec<(V3, f64)> { corners.iter().map(|&v| (v, 1.0 / scale)).collect() };
    let (octahedron, dodecahedron) = (by(octahedron, 3.0), by(dodecahedron, 2.0 + phi));
    for name in LISTED {
        let (mut random, formula) = (Random(1729), listed(name));
        let corners = match name {
            "truncated_octahedron" => Some(&octahedron),
            "dodecahedron_flake" => Some(&dodecahedron),
            "jerusalem_cube" => Some(&jerusalem),
            _ => None,
        };
        let halls = formula.within > 1e6;
        let middle =
            formula.steps.iter().find_map(|s| if let Step::Shift(by) = s { Some(by.map(|x| -x)) } else { None });
        let radii: Vec<f64> =
            formula.steps.iter().filter_map(|s| if let Step::Ball(_, r) = s { Some(*r) } else { None }).collect();
        let (mut z, mut points, mut size) = ([0.31, 0.22, 0.13], Vec::new(), 1.0f64);
        while points.len() < 60_000 {
            let pick = |random: &mut Random, n: usize| (random.float() * n as f64) as usize;
            if let Some(corners) = corners {
                let (to, share) = corners[pick(&mut random, corners.len())];
                z = [0, 1, 2].map(|k| z[k] * share + to[k] * (1.0 - share));
                size *= 0.5;
            } else {
                // (a mirror between two sides of the tetrahedron or a wall of the hall, or a ball)
                let which = pick(&mut random, 3 + 3 * halls as usize + radii.len());
                let k = which % 3;
                if which < 3 && !halls {
                    let (a, b) = (k, (k + 1) % 3);
                    (z[a], z[b]) = (-z[b], -z[a]);
                } else if which < 6 && halls {
                    z[k] = if which < 3 { 2.0 - z[k] } else { -2.0 - z[k] };
                } else {
                    let ball = which - if halls { 6 } else { 3 };
                    let about = if ball + 1 == radii.len() { [0.0; 3] } else { middle.unwrap() };
                    let off = [0, 1, 2].map(|k| z[k] - about[k]);
                    let by = (radii[ball] / length(off)).powi(2);
                    z = [0, 1, 2].map(|k| about[k] + by * off[k]);
                    size *= by;
                }
            }
            if size < 1e-6 && length(z) < 2.5 {
                points.push(z);
            }
            if size < 1e-12 {
                (z, size) = ([0.31, 0.22, 0.13].map(|x| x * (0.5 + random.float())), 1.0);
            }
        }
        let wide = if halls { 1.5 } else { 1.1 * formula.within };
        let formula = Arc::new(formula);
        let (mut shares, mut most) = (Vec::new(), 0.0f64);
        let seen = |p: V3| {
            let place = Place::new(p.map(|x| format!("{x:.15}")).each_ref().map(|x| x.as_str()), 1e-3).unwrap();
            steps::View::new(&formula, &place, [0.0; 3], 1.0, REACH)
        };
        for k in 0..600 {
            // (and some from far outside)
            let far = if k % 3 == 0 && !halls { 10.0f64.powf(random.float()) } else { random.float().cbrt() };
            let p = random.way().map(|x| x * wide * far);
            let view = seen(p);
            let told = 1e-3 * view.distance([0.0; 3], 1e-9);
            let near = points.iter().map(|q| length([0, 1, 2].map(|k| q[k] - p[k]))).fold(f64::INFINITY, f64::min);
            // (so many points leave gaps between them)
            if near > 0.1 * formula.within.min(1.0) {
                most = most.max(told / near);
                shares.push(told / near);
                // Where orbits settle, the nearest point of it is told, and it's there
                if let Some((far, way)) = view.measure([0.0; 3]).filter(|_| formula.settling.is_some()) {
                    let share = 1e-3 * far / near;
                    let at = seen([0, 1, 2].map(|k| p[k] + 1e-3 * far * way[k]));
                    let off = at.distance([0.0; 3], 1e-9) / far;
                    assert!(share < 1.02 && off < 1e-4, "{name}: {share:.3}, {off:.1e}");
                }
            }
        }
        shares.sort_by(f64::total_cmp);
        let middle = shares[shares.len() / 2];
        println!("{name}: {} places, told {middle:.2} of what it is in the middle, {most:.2} at most", shares.len());
        // (the Jerusalem cube's goes by one of its pieces alone where two are about as near: seldom more, by a third at most)
        let (over, some) = if name == "jerusalem_cube" { (1.4, 50) } else { (1.0 + 1e-6, usize::MAX) };
        let more = shares.iter().filter(|share| **share > 1.0 + 1e-6).count();
        assert!(more <= shares.len() / some, "{name}: {more} of {} told more than it is", shares.len());
        assert!(shares.len() > 50 && most < over && middle > 0.4, "{name}: {middle:.2}, {most:.2}");
    }
}

/// Where orbits settle, a point off the camera is told the same surface as a camera there is, whether it settles sooner
/// or later than the camera's own; and a room far along endless rooms is as fine as the first
#[test]
fn a_surface_orbits_settle_by_is_told_the_same_from_anywhere() {
    for name in ["apollonian_gasket", "kleinian_halls"] {
        let (mut random, formula) = (Random(2718), Arc::new(listed(name)));
        let kind = Kind::Steps(formula.clone());
        let new = |place: &Place, eye: V3| steps::View::new(&formula, place, eye, 1.0, REACH);
        dive(&kind, &[1.0, 3.0, 9.0, 30.0], &mut random, |place, view, random| {
            let View::Steps(view) = view else { unreachable!() };
            let (far, _) = view.measure([0.0; 3]).expect("a surface");
            for _ in 0..50 {
                let p = random.way().map(|x| x * far * random.float());
                let (told, there) = (view.measure(p).unwrap(), new(place, p).measure([0.0; 3]).unwrap());
                // (two that are as near may take turns)
                let off = (told.0 - there.0).abs() / far;
                assert!(off < 1e-6, "{name}, 1e-{:.0}: {} for {} at {p:?}", decades(place), told.0, there.0);
            }
        });
    }
    let formula = Arc::new(listed("kleinian_halls"));
    let mut random = Random(161803);
    let [one, other] = [1.15, 40001.15].map(|x| Place::new([&format!("{x}"), "1.1", "1.05"], 1e-3).unwrap());
    let [one, other] = [one, other].map(|place| steps::View::new(&formula, &place, [0.0; 3], 1.0, REACH));
    for _ in 0..1000 {
        let p = random.point().map(|x| x as f32);
        assert_eq!(one.distance(p, 1e-3), other.distance(p, 1e-3), "{p:?}");
    }
}

/// A wave that a number far past its ends is in is told by how far over them it started, whichever way it goes there
#[test]
fn a_wave_keeps_its_digits() {
    let folded = |x: f64| 1.0 - ((x + 1.0).rem_euclid(4.0) - 2.0).abs();
    let mut random = Random(4711);
    for _ in 0..100_000 {
        // (so many rooms on, so far over the room's lower wall, and a step of any size)
        let (room, over) = (2.0 * (random.float() * 9.0).floor() - 8.0, 1e-9f64.powf(random.float()) * 2.0);
        let over = if random.float() < 0.5 { over } else { 2.0 - over };
        let d = (random.float() - 0.5) * 20.0 * 1e-12f64.powf(random.float());
        let x = room - 1.0 + over;
        let back = (x + 1.0).rem_euclid(4.0) > 2.0;
        let ends = if back { [-(2.0 - over), -over] } else { [over, 2.0 - over] };
        let told = steps::waved(ends, 2.0, d);
        assert!((told - (folded(x + d) - folded(x))).abs() < 1e-14 * 50.0, "{d} on from {x}: {told}");
        let drawn = steps::waved(ends.map(|x| x as f32), 2.0, d as f32) as f64;
        assert!((drawn - told).abs() < 1e-6 * d.abs().max(1e-30) * 10.0, "{d} on from {x}: {drawn} for {told}");
    }
}

#[test]
fn a_map_file_that_makes_no_sense_is_refused() {
    let of = |text: &str| file::formula_of("mine", &serde_json::from_str(text).unwrap());
    let good = r#"{"steps": [["rooms", 1], ["ball", 0.001, 1.2]], "settles": {"marks": [[1, 0, 0]]}, "coloring": ["grown", 3]}"#;
    assert!(of(good).is_ok());
    for (from, to) in [
        (r#""marks": [[1, 0, 0]]"#, r#""marks": []"#),
        (r#"[[1, 0, 0]]"#, r#"[[1, 0]]"#),
        (r#"["rooms", 1]"#, r#"["rooms", 0]"#),
        (r#"["rooms", 1]"#, r#"["scale", 2]"#),
        (r#"["grown", 3]"#, r#"["inside"]"#),
        (r#"["grown", 3]"#, r#"[]"#),
        (r#""settles""#, r#""settled""#),
        (r#""marks""#, r#""steps": [["scale", 2]], "marks""#),
        (r#""marks""#, r#""steps": "mirrors", "marks""#),
        (r#"["rooms", 1]"#, r#"["turn", 0, -1, 0, 1, 0, 0, 0, 0, 1]"#),
        (r#""coloring""#, r#""within": -1, "coloring""#),
    ] {
        assert!(good.contains(from) && of(&good.replace(from, to)).is_err(), "{to}");
    }
}

#[test]
fn a_ray_from_far_outside_meets_the_bulb() {
    let mut random = Random(5150);
    for away in [2.1, 2.7, 5.0, 40.0] {
        for _ in 0..30 {
            // From so far off its middle toward a point well inside it
            let (from, to) = (random.way().map(|x| x * away), random.way().map(|x| 0.5 * x));
            let place = Place::new(from.map(|x| format!("{x:.15}")).each_ref().map(|x| x.as_str()), 0.01).unwrap();
            let view = View::new(&Kind::Bulb, &place, [0.0; 3], 1.0, 1.0e4);
            assert!(0.01 * view.step([0.0; 3], 1e-6) <= away - bulb::WITHIN + 1e-9, "a step past it {away} off");
            let way: V3 = std::array::from_fn(|k| to[k] - from[k]);
            let far = length(way);
            let met = view.meets([0.0; 3], way.map(|x| x / far), PIXEL, 1.0e4);
            assert!(met.is_some_and(|met| 0.01 * met < far), "{away} off: {met:?} toward {to:?} from {from:?}");
        }
    }
}

#[test]
fn deep_inside_the_bulb_is_told_as_inside() {
    // (a drone that has let go of it may fly in at any size: the camera's orbit settles there, and stretches nothing)
    for unit in [1.0e-3, 1.0e-12, 1.0e-40, 1.0e-200] {
        let place = Place::new(["0.4", "0.3", "0.2"], unit).unwrap();
        for kind in [Kind::Bulb, Kind::Steps(Arc::new(Formula::mandelbulb(8)))] {
            let view = View::new(&kind, &place, [0.0; 3], 1.0, REACH);
            assert_eq!(view.step([0.0; 3], 1e-4), 0.0);
            assert!(view.measure([1.0, 2.0, 3.0], 1e-4).is_none());
        }
    }
}

#[test]
fn nothing_is_nearer_than_a_step() {
    let mut random = Random(77);
    for (kind, depths) in [
        (Kind::Folds, [0.5, 5.0, 30.0]),
        (Kind::Bulb, [0.5, 4.0, 9.0]),
        (Kind::Buds, [0.5, 5.0, 30.0]),
        (mandelbox(2.0), [0.0, 4.0, 20.0]),
        (mandelbox(-1.5), [0.0, 4.0, 20.0]),
        (Kind::Steps(Arc::new(Formula::mandelbulb(8))), [0.5, 4.0, 9.0]),
        (Kind::Steps(Arc::new(sponge_steps())), [0.5, 5.0, 30.0]),
    ]
    .into_iter()
    .chain(listed_kinds().into_iter().map(|kind| (kind, [0.5, 5.0, 30.0])))
    {
        dive(&kind, &depths, &mut random, |place, view, random| {
            let step = view.step([0.0; 3], 1e-6);
            let far = view.measure([0.0; 3], 1e-6).expect("outside it").0;
            for _ in 0..300 {
                // (each ray stepped a fifth as far as it may, so it can't pass anything the step missed)
                let way = random.way();
                let mut along = 0.0;
                let met = loop {
                    let clear = 0.2 * view.step(way.map(|x| x * along), PIXEL * along);
                    if clear < 0.1 * PIXEL * along {
                        break along;
                    }
                    along += clear;
                    if along > 5.0 * far {
                        break f64::INFINITY;
                    }
                };
                assert!(met > 0.99 * step, "1e-{:.0}: met {met:.3} off, a step {step:.3}", decades(place));
            }
        });
    }
}

#[test]
fn a_drone_between_two_walls_can_move() {
    // Auto scale keeps the drone's size a share of how far the wall is told, and stop at surface keeps it half its clip
    // start off: HELD of that distance, as the game's maps start. Halfway between two walls, where the way to the
    // nearest turns round, each move it's stopped in has to leave it more room than that, or it never moves again.
    const HELD: f64 = 0.01;
    let mut random = Random(41);
    for kind in
        [Kind::Bulb, Kind::Buds, Kind::Steps(Arc::new(Formula::mandelbulb(8)))].into_iter().chain(listed_kinds())
    {
        let mut halfway = 0;
        dive(&kind, &[1.0, 4.0, 9.0, 20.0, 40.0], &mut random, |place, view, random| {
            'places: for _ in 0..40 {
                let along = random.way();
                let at = |x: f64| along.map(|a| a * x);
                let told = |x: f64| view.measure(at(x), 0.0);
                let turned = |a: V3, b: V3| (0..3).map(|k| a[k] * b[k]).sum::<f64>() < 0.0;
                // (the first place along the way where it turns round, looked for in steps of half as far as it's clear)
                let Some(first) = told(0.0) else { continue };
                let on =
                    (1..50).map(|k| 5.0 * k as f64).find(|&x| told(x).is_some_and(|there| turned(first.1, there.1)));
                let Some(mut to) = on else { continue };
                let mut from = to - 5.0;
                for _ in 0..50 {
                    let middle = 0.5 * (from + to);
                    match told(middle) {
                        Some((_, way)) if !turned(first.1, way) => from = middle,
                        Some(_) => to = middle,
                        // (a wall between)
                        None => continue 'places,
                    }
                }
                let Some((far, way)) = told(from) else { continue };
                halfway += 1;
                for side in [-1.0, 1.0] {
                    let end = [0, 1, 2].map(|k| at(from)[k] + side * way[k] * far / 3.0);
                    if let Some((clear, _)) = view.crossing(at(from), end, 1e-4 * far) {
                        let depth = decades(place);
                        assert!(clear > HELD * far, "1e-{depth:.0}: told {far:.3e}, stopped {clear:.3e} on");
                    }
                }
            }
        });
        assert!(halfway > 20, "{kind:?}: only {halfway} such places");
    }
}

#[test]
fn a_ray_stops_at_the_surface() {
    let mut random = Random(9);
    for kind in [Kind::Folds, Kind::Bulb, Kind::Buds, mandelbox(2.0)].into_iter().chain(listed_kinds()) {
        dive(&kind, &[2.0, 8.0], &mut random, |place, view, random| {
            let (mut met, mut past) = (0, 0);
            // (400 that meet it: in 200 dives of each fractal 1.75% of them went past at most)
            for _ in 0..20000 {
                if met == 400 {
                    break;
                }
                let way = random.way();
                let Some(far) = view.meets([0.0; 3], way, PIXEL, REACH) else { continue };
                // Plainly, to an eighth as near: each step no further than what's surely clear
                let (mut along, pixel) = (0.0, PIXEL / 8.0);
                while along < far && view.step(way.map(|x| x * along), pixel * along) >= TOUCH * pixel * along {
                    along += view.step(way.map(|x| x * along), pixel * along);
                }
                met += 1;
                past += (far > 1.01 * along) as usize;
            }
            assert!(met > 50, "1e-{:.0}: {past} of {met} went past", decades(place));
        });
    }
}

/// The Mandelbox's rays go as far in one step as its orbits' arcs are clear of it (march::arcs): all of the way has to be
#[test]
fn a_long_step_passes_nothing() {
    /// The steps gone, the most of a stretch told clear by arcs that something was in (1: right on the ray), and how many
    /// places in a ball told clear had it nearer than a tenth of what's left of that
    #[derive(Debug, Default)]
    struct Gone {
        steps: usize,
        by_arc: f64,
        by_ball: usize,
    }
    fn follow(view: &steps::View, rays: usize, random: &mut Random, all: &mut Gone) {
        let cube = view.formula.cube.as_ref().unwrap();
        for _ in 0..rays {
            let way = random.way();
            let (mut far, mut kept) = (0.0, None);
            while far < REACH {
                // (as a GPU works it out)
                let ray = [[0.0; 3], way.map(|x| x as f32)];
                let asked = [far, TOUCH * PIXEL, PIXEL * far].map(|x| x as f32);
                let clear = view.clear_along(cube, ray, asked, &mut kept);
                let [off, ball, on] = [clear.off, clear.ball, clear.on].map(f64::from);
                if off < TOUCH * PIXEL * far {
                    break;
                }
                let step = ball.max(on);
                for _ in 0..20 {
                    let gone = step * random.float();
                    let there = far + gone;
                    let told = view.distance(way.map(|x| x * there), 1e-3 * PIXEL * there);
                    if gone < on {
                        all.by_arc = all.by_arc.max(1.0 - told / (TOUCH * PIXEL * there));
                    } else {
                        all.by_ball += (told < 0.1 * (step - gone)) as usize;
                    }
                }
                all.steps += 1;
                far += ball.max(on + 0.5 * off.min(PIXEL * far));
            }
        }
    }
    let mut random = Random(68);
    for scale in [2.0, 3.0, -2.0] {
        let kind = mandelbox(scale);
        let mut all = Gone::default();
        // From outside, all of it in view, and down to it
        for unit in [3.0, 0.7, 0.1, 0.01] {
            for center in [["7.9", "-13.1", "6.3"], ["-5.1", "0.4", "8.8"], ["1.0", "2.0", "30.0"]] {
                let View::Steps(view) = View::new(&kind, &Place::new(center, unit).unwrap(), [0.0; 3], 1.0, REACH)
                else {
                    unreachable!()
                };
                follow(&view, 2000, &mut random, &mut all);
            }
        }
        for _ in 0..4 {
            dive(&kind, &[0.0, 1.0, 2.0, 4.0, 9.0], &mut random, |_, view, random| {
                let View::Steps(view) = view else { unreachable!() };
                follow(view, 200, random, &mut all);
            });
        }
        println!("scale {scale}: {all:?}");
        // (how far off it is, is told as up to 4 times nearer than it is)
        assert!(all.steps > 10000 && all.by_arc < 0.95 && all.by_ball * 10000 < all.steps, "scale {scale}: {all:?}");
    }
}

/// A view's rays take the sort of steps that's the cheaper for a GPU there (march::arcs::Tried), and one that holds still
/// keeps to what it has come to. Both views are of 1 January 2027, when steps by arcs took the Mac's GPU twice as long in the
/// second as those by balls, and a third less in the first.
#[test]
fn a_view_takes_the_cheaper_steps() {
    // (the place and its unit, and the way the view looks)
    let close = (["-6.0000637111614", "0.1224944984653", "-1.2878204587716"], 1.345e-6, [0.40454, 0.887132, -0.222135]);
    let open = (
        ["5.9999999956185254238183", "-5.9999588028241250816850", "1.0000274473757357976694"],
        5.960464477539063e-11,
        [0.195885, 0.336574, -0.921058],
    );
    for ((center, unit, look), arcs) in [(close, true), (open, false)] {
        let view = View::new(&mandelbox(2.0), &Place::new(center, unit).unwrap(), [0.0; 3], 1.0, 10000.0);
        let across = [look[1], -look[0], 0.0].map(|x| x / f64::hypot(look[0], look[1]));
        let up = [0, 1, 2].map(|k| {
            let (a, b) = ((k + 1) % 3, (k + 2) % 3);
            across[a] * look[b] - across[b] * look[a]
        });
        let mut tried = Tried::default();
        let mut told = Vec::new();
        for _ in 0..256 {
            let [x, y] = tried.place().map(|at| 2.0 * at - 1.0);
            let way = [0, 1, 2].map(|k| look[k] + 1.78 * x * across[k] + y * up[k]);
            tried.frame(&view, way.map(|v| v / length(way)), 1.0 / 180.0, 10000.0);
            told.push(tried.arcs());
        }
        assert!(told[63..].iter().all(|&by| by == arcs), "{center:?}: {told:?}");
    }
}

/// What's drawn is one shape: nothing swells out of a wall as the drone nears it, so where a ray stops may not be far, in
/// pixels, from what the fractal itself has there, the detail too small to be drawn yet and all.
#[test]
fn a_ray_stops_near_the_fractal_itself() {
    const MOST: f64 = 6.0;
    for (kind, within) in [(Kind::Folds, 0.5), (Kind::Bulb, 2.25), (Kind::Buds, 1.25), (mandelbox(2.0), 1.25)] {
        let (mut random, mut off) = (Random(21), Vec::new());
        // (one dive's in the middle may be twice another's)
        for _ in 0..12 {
            dive(&kind, &[1.0, 3.0, 5.0, 7.0], &mut random, |_, view, random| {
                for _ in 0..60 {
                    let way = random.way();
                    let Some(far) = view.meets([0.0; 3], way, PIXEL, REACH) else { continue };
                    // The nearest of what 60 rays from there meet, told down to a 64th of a pixel
                    let (pixel, from) = (PIXEL * far, way.map(|x| x * far));
                    let mut nearest = MOST;
                    for _ in 0..60 {
                        let way = random.way();
                        let mut along = 0.0;
                        while along < nearest * pixel {
                            let clear = view.step([0, 1, 2].map(|k| from[k] + along * way[k]), pixel / 64.0);
                            if clear < pixel / 64.0 {
                                nearest = along / pixel;
                                break;
                            }
                            along += clear;
                        }
                    }
                    off.push(nearest);
                }
            });
        }
        off.sort_by(f64::total_cmp);
        let middle = off[off.len() / 2];
        println!("{kind:?}: {} stops, {middle:.2} pixels off in the middle", off.len());
        assert!(off.len() > 200 && middle < within, "{kind:?}: {middle:.2} pixels off in the middle of {}", off.len());
    }
}

/// A place's state read back is the place; one whose unit no flight comes to is refused (the next change of scale made
/// a number of 40,000,000,105 bits of the first here)
#[test]
fn a_place_too_far_down_is_refused() {
    let place = Place::new(["0.25", "-1.25", "0.7"], 1e-300).unwrap();
    assert_eq!(Place::from_state(&place.state()).unwrap().state(), place.state());
    for exponent in [-40_000_000_000_i64, 40_000_000_000, i64::MIN, i64::MAX, -(1 << 13) - 1, 1 << 13] {
        let mut state = place.state();
        state["exponent"] = exponent.into();
        assert!(Place::from_state(&state).is_err(), "{exponent}");
    }
}

#[test]
fn a_place_is_the_same_after_any_scaling() {
    let mut place = Place::new(["0.3333333333333333333333333333333333333333", "-1.25", "0.7"], 0.01).unwrap();
    let before = place.clone();
    let mut random = Random(3);
    let mut pivots = Vec::new();
    for _ in 0..60 {
        // (a pivot a float32 holds: exact in the place's bits)
        let pivot = random.way().map(|x| (100.0 * x) as f32 as f64);
        place.scale(1024.0, pivot);
        pivots.push(pivot);
    }
    assert!(decades(&place) > 180.0);
    for pivot in pivots.iter().rev() {
        // The map's origin was at the pivot, whose old origin is at -1024 of it now
        place.scale(1.0 / 1024.0, pivot.map(|x| -1024.0 * x));
    }
    assert!((place.unit.float() / before.unit.float() - 1.0).abs() < 1e-12);
    for k in 0..3 {
        let off =
            to_float(&(&place.center[k] - (&before.center[k] >> (before.bits - place.bits) as usize)), place.bits);
        assert!(off.abs() < 1e-25, "{off:e} off along {k}");
    }
}

/// Nested waves of a made-up kind, or the map's (6 times smaller each)
fn nested(random: &mut Random, own: bool) -> Kind {
    let waves = if own {
        Waves::new(6, 1.15, 0.5, 6.0)
    } else {
        let ratio = 4 + (12.0 * random.float()) as i64;
        Waves::new(ratio, 0.6 + 0.6 * random.float(), 0.1 + 0.8 * random.float(), 2.0 + 20.0 * random.float())
    };
    Kind::Waves(Arc::new(waves.unwrap()))
}

/// How far over the nested waves' walls a point is (its distance but for how sure that is, view units), each size of cave
/// worked out in whole numbers and joined to the bigger ones, so many sizes; and the shares of its color
fn waves_exactly(waves: &Waves, place: &Place, p: V3, sizes: i64) -> (f64, [f64; 4]) {
    let bits = place.bits as usize;
    let one = IBig::ONE << bits;
    let fixed = |x: f64| IBig::from((x * (1u64 << 60) as f64) as i128) << (bits - 60);
    let times = |a: &IBig, b: &IBig| (a * b) >> bits;
    // (a sine of a number of quarter periods: a cubic in each half period)
    let sine = |x: &IBig| {
        let at = x + &one;
        let at = &at - ((&at >> (bits + 2)) << (bits + 2));
        let along = &at - &one;
        let along = if along > one { &one * IBig::from(2) - along } else { along };
        (&along * IBig::from(3) - times(&times(&along, &along), &along)) / IBig::from(2)
    };
    let size = |x: &IBig| if *x < IBig::ZERO { -x } else { x.clone() };
    let [wall, steep, soft, _] = waves.numbers().map(fixed);
    let mut q = place.at(p);
    let square = q.iter().map(|x| x * x).fold(IBig::ZERO, |sum, x| sum + x);
    let mut over = IBig::from(square.unsigned_abs().sqrt()) - fixed(waves.within);
    let mut scale = place.unit;
    let mut color = [0.25; 4];
    for n in 0..sizes {
        if n > 0 {
            q = q.map(|x| x * IBig::from(waves.ratio));
            over *= IBig::from(waves.ratio);
            scale = scale.times(waves.ratio as f64);
        }
        let s = q.each_ref().map(sine);
        let c = q.each_ref().map(|x| sine(&(x + &one)));
        let value = times(&s[0], &c[1]) + times(&s[1], &c[2]) + times(&s[2], &c[0]);
        let own = times(&(size(&value) - &wall), &steep);
        let apart = to_float(&(&own - &over), place.bits) / waves.soft;
        let share = (0.5 + 0.5 * apart).clamp(0.0, 1.0);
        let less = (&soft - size(&(&own - &over))).max(IBig::ZERO);
        over = own.max(over) + &less * &less / (&soft * IBig::from(4));
        let which = (2 * n + (value < IBig::ZERO) as i64).rem_euclid(4) as usize;
        color = std::array::from_fn(|k| color[k] * (1.0 - share) + if k == which { share } else { 0.0 });
    }
    (scale.under(&over, place.bits), color)
}

fn check_waves(place: &Place, view: &View, points: usize, random: &mut Random) {
    let View::Waves(view) = view else { unreachable!() };
    let waves = &*view.waves;
    let sure = waves.numbers()[3];
    let deep = decades(place);
    let drawn = view.drawn();
    let mut open = 0;
    for _ in 0..points {
        let p = random.point();
        let r = length(p);
        let finest = 0.3 * PIXEL * r;
        // (as many sizes as are told apart)
        let mut sizes = view.size + view.phases.len() as i64;
        while sizes > 0 && finest * view.scale * (waves.ratio as f64).powi((sizes - 1 - view.size) as i32) > 1.0 {
            sizes -= 1;
        }
        let (over, color) = waves_exactly(waves, place, p, sizes);
        let exact = sure * over;
        let size = r.max(exact.abs());
        // (a wall far bigger than its ball is told to the second order)
        let off = (view.distance(p, finest) - exact).abs() / size;
        assert!(off < 0.05 * PIXEL, "1e-{deep:.0}: float64 {off:.1e} off at {p:?}");
        let told = drawn.distance(p.map(|x| x as f32), finest) as f64;
        let off = (told - exact).abs() / size;
        assert!(told.is_finite(), "1e-{deep:.0}: float32 {told} at {p:?}");
        // (more by a rim far bigger than the ball, where a float32 has few digits left: 1 in 1,000 over 0.1, and 0.4 at
        // most in dives by 42 seeds)
        assert!(off < 0.5 * PIXEL || told.min(exact) > 10.0 * REACH, "1e-{deep:.0}: float32 {off:.1e} off at {p:?}");
        if exact.abs() > 10.0 * REACH {
            continue;
        }
        open += (exact > 0.0) as usize;
        let (_, slope, _, its) = view.told(p, finest);
        let apart = (0..4).map(|k| (its[k] - color[k]).abs()).fold(0.0, f64::max);
        assert!(apart < 2e-2, "1e-{deep:.0}: colored {its:?}, exactly {color:?} at {p:?}");
        // Its slope is how it changes
        let h = 1e-5 * finest.max(1e-4 * r);
        for k in 0..3 {
            let beside = |by: f64| view.told(std::array::from_fn(|i| p[i] + if i == k { by } else { 0.0 }), finest).0;
            let by = (beside(h) - beside(-h)) / (2.0 * h);
            // (but at a ball's edge, or where a size stops counting)
            let jump = (beside(h) - 2.0 * beside(0.0) + beside(-h)).abs() / h;
            assert!((by - slope[k]).abs() < 2e-2 || jump > 1e-3, "1e-{deep:.0}: slope {slope:?}, {by} along {k}");
        }
    }
    assert!(open > points / 20, "1e-{deep:.0}: {open} of {points} points in the open");
}

#[test]
fn nested_waves_keep_their_digits_however_deep() {
    let mut random = Random(5772156649);
    for round in 0..4 {
        let kind = nested(&mut random, round == 0);
        dive(&kind, &[0.5, 1.0, 7.0, 40.0, 100.0, 250.0], &mut random, |place, view, random| {
            check_waves(place, view, 100, random);
        });
    }
}

#[test]
fn nested_waves_are_never_told_too_far() {
    // No point within its distance of another is in a wall, and what's measured is near a wall
    let mut random = Random(1414213562);
    let mut all = (0, 0.0);
    for round in 0..4 {
        let kind = nested(&mut random, round == 0);
        dive(&kind, &[0.5, 3.0, 20.0, 90.0], &mut random, |_, view, random| {
            let View::Waves(waves) = view else { unreachable!() };
            let (mut told, mut left) = (0, 0.0);
            for _ in 0..300 {
                let p = random.point();
                let finest = 0.3 * PIXEL * length(p);
                let sure = waves.distance(p, finest);
                if sure <= 0.0 || sure > REACH {
                    continue;
                }
                for _ in 0..40 {
                    let way = random.way();
                    let to: V3 = std::array::from_fn(|k| p[k] + way[k] * sure * 0.999);
                    assert!(waves.distance(to, finest) > -2.0 * finest, "in a wall {sure} from {p:?}");
                }
                // (one way after another on to the wall)
                let mut to = p;
                for _ in 0..6 {
                    let Some((far, way)) = view.measure(to, finest) else { break };
                    to = std::array::from_fn(|k| to[k] + way[k] * far);
                }
                (told, left) = (told + 1, left + waves.distance(to, finest).max(0.0) / sure);
            }
            assert!(told > 20, "{told} points in the open");
            all = (all.0 + told, all.1 + left);
        });
    }
    // (in some views most ways on end over a pass between two caves, where no way is down: so all of them together)
    assert!(all.1 < 0.05 * all.0 as f64, "{} left of {}", all.1, all.0);
}

/// The tube's pieces so many levels down, in order along it: where each starts and how big it is, in parts of parts
fn pieces(rules: &Rules, levels: u32) -> Vec<([i64; 3], [i64; 3])> {
    // (a piece told as a cube from start, its side all of it, of which a plate has only its second layer)
    let mut all = vec![([0i64; 3], [false; 3], 0u16)];
    let mut side = PARTS * (PARTS * SMALLER).pow(levels);
    for _ in 0..levels {
        let part = side / PARTS;
        all = all
            .into_iter()
            .flat_map(|(start, gap, state)| {
                let table = &rules.cells[state as usize];
                (0..CELLS.pow(3)).filter_map(move |k| {
                    let cell = [k % CELLS, k / CELLS % CELLS, k / CELLS / CELLS].map(|x| x as i64);
                    let state = table[cubes::place_of(cell)]?;
                    assert!((0..3).all(|a| !gap[a] || (1..=3).contains(&cell[a])), "a plate's piece out of it");
                    let gaps = cell.map(|x| x % 2 == 1);
                    assert!(gaps.iter().filter(|x| **x).count() < 2);
                    let own = std::array::from_fn(|a| {
                        let from = start[a] + part * (LANES * (cell[a] / 2) + (LANES - 1) * (cell[a] % 2));
                        from - if gaps[a] { (LANES - 1) * (side / SMALLER) / PARTS } else { 0 }
                    });
                    Some((own, gaps, state))
                })
            })
            .collect();
        side /= SMALLER;
    }
    let part = side / PARTS;
    all.into_iter()
        .map(|(start, gap, _)| {
            (
                std::array::from_fn(|a| start[a] + if gap[a] { (LANES - 1) * part } else { 0 }),
                gap.map(|gap| part * if gap { LANES + 1 } else { PARTS }),
            )
        })
        .collect()
}

#[test]
fn the_tube_is_one_that_touches_itself_nowhere() {
    let rules = Rules::hilbert();
    println!("{} states", rules.cells.len());
    for levels in 1..=2 {
        let all = pieces(rules, levels);
        // Each piece's far faces against the near faces there
        let mut near: std::collections::HashMap<(usize, i64), Vec<usize>> = Default::default();
        for (k, (from, _)) in all.iter().enumerate() {
            for a in 0..3 {
                near.entry((a, from[a])).or_default().push(k);
            }
        }
        let mut beside = vec![Vec::new(); all.len()];
        let mut edges = Vec::new();
        for (k, (from, size)) in all.iter().enumerate() {
            for a in 0..3 {
                for other in near.get(&(a, from[a] + size[a])).into_iter().flatten() {
                    let (its, its_size) = &all[*other];
                    let over = |b: usize| (from[b] + size[b]).min(its[b] + its_size[b]) - from[b].max(its[b]);
                    let (b, c) = ((a + 1) % 3, (a + 2) % 3);
                    if over(b) > 0 && over(c) > 0 {
                        // (and by all of their sides)
                        assert_eq!([over(b), over(c)], [size[b].min(size[c]); 2]);
                        beside[k].push(*other);
                        beside[*other].push(k);
                    } else if over(b) == 0 && over(c) > 0 || over(c) == 0 && over(b) > 0 {
                        edges.push((k, *other));
                    } else {
                        assert!(over(b) < 0 || over(c) < 0, "two meet at a corner");
                    }
                }
            }
        }
        let ends: Vec<usize> = (0..all.len()).filter(|k| beside[*k].len() == 1).collect();
        assert_eq!(ends.len(), 2, "{levels} levels: {} ends", ends.len());
        // (two meet at an edge where the tube bends: the plates on a cube's faces, side by side)
        assert!(edges.iter().all(|(a, b)| beside[*a].iter().any(|k| beside[*b].contains(k))), "two meet at an edge");
        let (mut at, mut before, mut count) = (ends[0], usize::MAX, 1);
        while let Some(next) = beside[at].iter().find(|k| **k != before) {
            assert!(beside[at].len() <= 2);
            (before, at, count) = (at, *next, count + 1);
        }
        assert_eq!((at, count), (ends[1], all.len()), "{levels} levels");
    }
}

/// Whether a point is in the tube told down so many levels, its place in each level's cube worked out in whole numbers;
/// else the level that it's cut out at (0: outside)
fn tube_exactly(place: &Place, p: V3, levels: i64) -> Option<i64> {
    let bits = place.bits as usize;
    let one = IBig::ONE << bits;
    let mut at = place.at(p).map(|x| ((x + &one) * IBig::from(PARTS)) >> 1);
    if at.iter().any(|x| *x < IBig::ZERO || *x >= IBig::from(PARTS) << bits) {
        return Some(0);
    }
    let mut state = 0;
    for level in 0..levels {
        let cell = at.each_ref().map(|x| {
            let part = i64::try_from(x >> bits).unwrap();
            2 * (part / LANES) + part % LANES / (LANES - 1)
        });
        match Rules::hilbert().cells[state as usize][cubes::place_of(cell)] {
            None => return Some(level + 1),
            Some(next) => state = next,
        }
        at = std::array::from_fn(|a| {
            let (lane, gap) = (cell[a] / 2, cell[a] % 2);
            &at[a] * IBig::from(SMALLER) - (IBig::from(SMALLER * LANES * lane + gap * LANES * (LANES - 1)) << bits)
        });
    }
    None
}

fn check_cubes(place: &Place, view: &View, points: usize, random: &mut Random) -> usize {
    let View::Cubes(view) = view else { unreachable!() };
    let deep = decades(place);
    let drawn = view.drawn();
    let (mut steps, mut same, mut rays) = (0, 0, 0);
    for _ in 0..points {
        let p = random.point();
        let r = length(p);
        let finest = 0.3 * PIXEL * r;
        // (as many levels as it's told down to)
        let ball = &view.balls[shell_of(REACH, r)];
        let (mut levels, mut side) = (ball.level, ball.side);
        while side / PARTS as f64 >= 2.0 * finest {
            (levels, side) = (levels + 1, side / SMALLER as f64);
        }
        let cut = tube_exactly(place, p, levels);
        let far = view.distance(p, finest);
        assert_eq!(far > 0.0, cut.is_some(), "1e-{deep:.0}: {far} off at {p:?}, cut at {cut:?}");
        let way = random.way();
        let on = view.along(p, way, 0.0, finest);
        assert_eq!(on.is_some(), cut.is_some(), "1e-{deep:.0}: {on:?} along at {p:?}, cut at {cut:?}");
        let Some(on) = on else { continue };
        // No way on is in it sooner, nor is anything nearer than the nearest
        for _ in 0..4 {
            let by = on.min(REACH) * random.float();
            let clear = tube_exactly(place, std::array::from_fn(|k| p[k] + way[k] * by), levels);
            assert!(clear.is_some(), "1e-{deep:.0}: something within {on} along {way:?} of {p:?}");
            let beside = random.way();
            let by = far.min(REACH) * 0.9999 * random.float().cbrt();
            let clear = tube_exactly(place, std::array::from_fn(|k| p[k] + beside[k] * by), levels);
            assert!(clear.is_some(), "1e-{deep:.0}: something within {far} of {p:?}");
        }
        if far < 0.3 * REACH {
            // (the nearest point's told down to gaps a thousandth as wide as it's far: in the tube told down so far)
            let (far, way) = view.measure(p, finest).unwrap();
            let there = std::array::from_fn(|k| p[k] + way[k] * far * (1.0 + 1e-6));
            let few = ((PARTS as f64 * finest.max(1e-3 * far) * 2.0 / ball.side).ln() / -(SMALLER as f64).ln()).floor();
            let cut = tube_exactly(place, there, levels.min(ball.level + few as i64));
            assert!(cut.is_none(), "1e-{deep:.0}: {far} from {p:?} along {way:?} is open, cut at {cut:?}");
        }
        // A ray from the camera, as a GPU has it
        let (met, took) = view.met([0.0; 3], way, PIXEL, REACH);
        let (told, _) = drawn.met([0.0f32; 3], way.map(|x| x as f32), PIXEL, REACH);
        same += match (met, told) {
            (Some(met), Some(told)) => ((met - told).abs() < 2.0 * PIXEL * met) as usize,
            (met, told) => (met.is_some() == told.is_some()) as usize,
        };
        (steps, rays) = (steps + took, rays + 1);
    }
    assert!(rays - same <= 1 + rays / 100, "1e-{deep:.0}: {same} of {rays} rays alike in float32");
    steps
}

#[test]
fn the_tube_keeps_its_digits_however_deep() {
    let mut random = Random(2718281828);
    dive(&Kind::Cubes, &[0.5, 1.0, 7.0, 15.0, 40.0, 100.0, 250.0], &mut random, |place, view, random| {
        let steps = check_cubes(place, view, 200, random);
        println!("1e-{:.0}: {} steps a ray", decades(place), steps as f64 / 200.0);
    });
}

const FACES: [Face; 4] = [Face::Ground, Face::Triangle, Face::Half, Face::Square];

fn sides(sides: &[(V3, f64)], p: V3) -> f64 {
    sides.iter().map(|(n, more)| n[0] * p[0] + n[1] * p[1] + n[2] * p[2] + more).fold(f64::INFINITY, f64::min)
}

/// The corners of what holds all that's on a face: where three of its sides meet, within the others
fn tips(face: Face) -> Vec<V3> {
    let over = face.over();
    let mut all = Vec::new();
    for (a, (l, d)) in over.iter().enumerate() {
        for (b, (m, e)) in over[..a].iter().enumerate() {
            for (n, f) in &over[..b] {
                let cross = |u: &V3, v: &V3| -> V3 {
                    std::array::from_fn(|k| u[(k + 1) % 3] * v[(k + 2) % 3] - u[(k + 2) % 3] * v[(k + 1) % 3])
                };
                let (mn, nl, lm) = (cross(m, n), cross(n, l), cross(l, m));
                let whole = (0..3).map(|k| l[k] * mn[k]).sum::<f64>();
                let p: V3 = std::array::from_fn(|k| -(d * mn[k] + e * nl[k] + f * lm[k]) / whole);
                if whole.abs() > 1e-9 && sides(over, p) > -1e-9 {
                    all.push(p);
                }
            }
        }
    }
    all
}

#[test]
fn what_stands_on_a_face_stays_under_what_holds_it() {
    // Every tip of its own's is under its own, and within the walls that keep them apart
    for face in &FACES[1..] {
        for (k, own) in face.own().iter().enumerate() {
            assert!(tips(own.face).len() >= 4);
            for tip in tips(own.face) {
                assert!(sides(own.face.walls(own.stands), tip) > -1e-9, "{face:?}'s {k}th over its walls at {tip:?}");
                let p: V3 = std::array::from_fn(|a| {
                    // (its own numbers' way back)
                    let b = own.axes.iter().position(|axis| *axis == a).unwrap();
                    (tip[b] - own.more[b] as f64) / (own.signs[b] * own.smaller) as f64
                });
                assert!(length(std::array::from_fn(|a| own.at(p)[a] - tip[a])) < 1e-12);
                assert!(sides(face.over(), p) > -1e-9, "{face:?}'s {k}th out at {p:?}");
            }
        }
    }
    // Which of its own a point has to do with is the one whose walls it's in, and no other one holds it
    let mut random = Random(1618033988);
    for face in FACES {
        let mut count = 0;
        while count < 20000 {
            let p: V3 = [0; 3].map(|_| 2.0 * random.float() - 1.0);
            if sides(face.over(), p) < 0.0 {
                continue;
            }
            count += 1;
            let own = face.own_at(p);
            let at = own.at(p);
            assert!(sides(own.face.walls(own.stands), at) > -1e-9, "{face:?}: {own:?} at {p:?} is out of its walls");
            let tiles = koch::tiles(p, 0.5);
            let all = if face == Face::Ground { &tiles } else { face.own() };
            let held = all.iter().filter(|own| sides(own.face.over(), own.at(p)) > 1e-9).count();
            assert_eq!(held, (sides(own.face.over(), at) > 1e-9) as usize, "{face:?}: {held} hold {p:?}");
            let float = face.own_at(p.map(|x| x as f32));
            let near = sides(own.face.walls(own.stands), at) < 1e-5;
            assert!(near || (float.axes, float.signs, float.more) == (own.axes, own.signs, own.more));
        }
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Land {
    Open,
    Inside,
    /// Under what holds a face whose numbers are that small
    Held,
}

/// What a point of the land is told down to faces smaller than finest (view units), by every face that may hold it, all
/// worked out in whole numbers
fn land_exactly(place: &Place, p: V3, finest: f64) -> Land {
    let bits = place.bits as usize;
    let floats = |at: &[IBig; 3]| at.each_ref().map(|x| to_float(x, place.bits));
    // (by floats where they're sure)
    let holds = |sides: &[(V3, f64)], at: &[IBig; 3], near: V3| {
        sides.iter().all(|(n, more)| {
            let over = n[0] * near[0] + n[1] * near[1] + n[2] * near[2] + more;
            if over.abs() > 1e-9 * (1.0 + length(near)) {
                return over > 0.0;
            }
            let whole = |x: f64| IBig::from((2.0 * x) as i64);
            let sum = &at[0] * whole(n[0]) + &at[1] * whole(n[1]) + &at[2] * whole(n[2]) + (whole(*more) << bits);
            sum >= IBig::ZERO
        })
    };
    let ground = koch::on_ground(place, p);
    let near = floats(&ground);
    if !holds(&Face::Ground.over()[..1], &ground, near) {
        return Land::Inside;
    }
    if !holds(Face::Ground.over(), &ground, near) {
        return Land::Open;
    }
    let size = Wide::new(0.5f64.sqrt(), 0).over(place.unit);
    let mut left = vec![(Face::Ground, ground, near, size)];
    let mut found = Land::Open;
    while let Some((face, at, near, size)) = left.pop() {
        if size.float() < finest {
            found = Land::Held;
            continue;
        }
        let tiles = koch::tiles(near, 1e-6);
        let own = if face == Face::Ground { &tiles } else { face.own() };
        let own: Vec<_> = (own.iter())
            .filter(|own| own.stands || sides(own.face.over(), own.at(near)) > -1e-6)
            .map(|own| (own, own.exactly(&at, bits)))
            .collect();
        let mut stand = own.iter().filter(|(own, _)| own.stands).peekable();
        if stand.peek().is_some() && stand.all(|(own, at)| !holds(&own.face.over()[..1], at, floats(at))) {
            return Land::Inside;
        }
        for (own, at) in own {
            let near = floats(&at);
            if holds(own.face.over(), &at, near) {
                left.push((own.face, at, near, size.times(1.0 / own.smaller as f64)));
            }
        }
    }
    found
}

fn check_koch(place: &Place, view: &View, points: usize, random: &mut Random) -> usize {
    let View::Koch(view) = view else { unreachable!() };
    let deep = decades(place);
    let (mut steps, mut same, mut rays, mut out, mut near) = (0, 0, 0, 0, 0);
    for k in 0..points {
        // (every other one beside the land)
        let (mut p, way) = (random.point(), random.way());
        if k % 2 == 0
            && let (Some(far), _) = view.met([0.0; 3], way, PIXEL, REACH)
        {
            p = way.map(|x| x * far * (1.0 - 0.1 * 1e-3f64.powf(random.float())));
        }
        let r = length(p);
        let finest = 0.3 * PIXEL * r;
        let told = land_exactly(place, p, koch::FINEST * finest);
        let far = view.distance(p, finest);
        assert!(far == 0.0 || told != Land::Inside, "1e-{deep:.0}: {far} off at {p:?}, {told:?}");
        if told == Land::Inside {
            // (a ray never gets there: it's told of what's right before)
            continue;
        }
        let way = random.way();
        let on = view.along(p, way, 0.0, finest);
        assert_eq!(on.is_some(), told == Land::Open, "1e-{deep:.0}: {on:?} along at {p:?}, {told:?}");
        let Some(on) = on else { continue };
        out += 1;
        // No way on is in it sooner, nor is anything nearer than the nearest
        for _ in 0..4 {
            let by = on.min(REACH) * random.float();
            let to = std::array::from_fn(|k| p[k] + way[k] * by);
            let there = land_exactly(place, to, koch::FINEST * finest);
            assert_eq!(there, Land::Open, "1e-{deep:.0}: within {on} along {way:?} of {p:?}");
            let beside = random.way();
            let by = far.min(REACH) * 0.9999 * random.float().cbrt();
            let there = land_exactly(place, std::array::from_fn(|k| p[k] + beside[k] * by), 1e-3 * far);
            assert_ne!(there, Land::Inside, "1e-{deep:.0}: within {far} of {p:?}");
        }
        if let Some((far, way)) = view.measure(p, finest)
            && far < 0.3 * REACH
        {
            near += 1;
            assert!(view.distance(p, finest) >= 0.998 * far - finest, "1e-{deep:.0}: {far} from {p:?}");
            // (the nearest point is on a face: what's told from there on is under it, or so near that it's on it)
            let there = std::array::from_fn(|k| p[k] + way[k] * far * (1.0 + 1e-6));
            let told = land_exactly(place, there, 2e-3 * far.max(finest));
            assert_ne!(told, Land::Open, "1e-{deep:.0}: {far} from {p:?} along {way:?}");
        }
        // A ray from the camera, as a GPU has it
        let (met, took) = view.met([0.0; 3], way, PIXEL, REACH);
        let (told, _) = view.met([0.0f32; 3], way.map(|x| x as f32), PIXEL, REACH);
        same += match (met, told) {
            (Some(met), Some(told)) => ((met - told).abs() < 2.0 * PIXEL * met) as usize,
            (met, told) => (met.is_some() == told.is_some()) as usize,
        };
        (steps, rays) = (steps + took, rays + 1);
    }
    println!("1e-{deep:.0}: {out} of {points} open, {near} near, {:.1} steps a ray", steps as f64 / rays as f64);
    assert!(rays - same <= 1 + rays / 100, "1e-{deep:.0}: {same} of {rays} rays alike in float32");
    steps
}

#[test]
fn the_land_keeps_its_digits_however_deep() {
    let mut random = Random(1414213562);
    dive(&Kind::Koch, &[0.5, 1.0, 2.0, 7.0, 15.0, 40.0, 100.0, 250.0], &mut random, |place, view, random| {
        check_koch(place, view, if decades(place) > 50.0 { 60 } else { 300 }, random);
    });
}

#[test]
fn the_land_is_there_from_high_up_and_far_off() {
    let koch = |place: &Place, reach: f64| {
        let View::Koch(view) = View::new(&Kind::Koch, place, [0.0; 3], 1.0, reach) else { unreachable!() };
        view
    };
    // From so high (1000 view units up) that what stands on it is under a pixel
    let mut random = Random(3141592653);
    for zeros in [4, 6, 8, 12, 17, 30, 60] {
        let place =
            Place::new(["0.3", "0.2", &format!("1{}", "0".repeat(zeros))], 10f64.powi(zeros as i32 - 3)).unwrap();
        let view = koch(&place, REACH);
        let (far, way) = view.measure([0.0; 3], PIXEL).unwrap();
        assert!((far - 1000.0).abs() < 1.0 && way[2] < -0.999, "{far} along {way:?} from 1e{zeros} up");
        for _ in 0..200 {
            let way = random.way();
            let on = -1000.0 / way[2];
            let want = (way[2] < 0.0 && on < REACH).then_some(on);
            if (on - REACH).abs() < 10.0 {
                continue;
            }
            let (told, _) = view.met([0.0; 3], way, PIXEL, REACH);
            let (drawn, _) = view.met([0.0f32; 3], way.map(|x| x as f32), PIXEL, REACH);
            for met in [told, drawn] {
                let near = want.zip(met).is_some_and(|(want, met)| (want - met).abs() < 3e-3 * want);
                assert!(near || want == met, "{met:?} for {want:?} along {way:?} from 1e{zeros} up");
            }
        }
        // Further off than the view reaches there's nothing to draw, and it's as far
        let view = koch(&place, 10.0);
        assert_eq!(view.met([0.0; 3], [0.0, 0.0, -1.0], PIXEL, 10.0).0, None);
        let (far, way) = view.measure([0.0; 3], PIXEL).unwrap();
        assert!((far - 1000.0).abs() < 1.0 && way[2] < -0.999 && view.distance([0.0; 3], PIXEL) > 998.0);
    }
    // It's the same a whole number of triangles along it
    let here = koch(&Place::new(["0.35", "0.2", "0.3"], 1e-3).unwrap(), REACH);
    for far in ["100000.35", "-7000000000000000000000.65"] {
        let there = koch(&Place::new([far, "0.2", "0.3"], 1e-3).unwrap(), REACH);
        assert_eq!(here.firsts.len(), there.firsts.len());
        for (a, b) in here.firsts.iter().zip(&there.firsts) {
            assert!(a.face == b.face && (0..3).all(|k| (a.at[k] - b.at[k]).abs() < 1e-9), "{a:?} here, {b:?} there");
        }
    }
}

#[test]
fn a_ray_from_an_edge_or_right_at_one_ends() {
    // The camera at a corner of the tube's cube, and on the ground under what stands there
    for (kind, center) in [(Kind::Cubes, ["-1"; 3]), (Kind::Koch, ["0", "0", "0"])] {
        let view = View::new(&kind, &Place::new(center, 0.1).unwrap(), [0.0; 3], 1.0, REACH);
        assert!(view.meets([0.0; 3], [0.6, 0.0, 0.8], PIXEL, REACH).is_some());
    }
    // Right at the nearest of the land, an edge or a corner as often as not
    let mut random = Random(1732050807);
    let (mut rays, mut past) = (0, 0);
    dive(&Kind::Koch, &[0.5, 1.0, 2.0, 4.0, 9.0], &mut random, |_, view, random| {
        let View::Koch(view) = view else { unreachable!() };
        for _ in 0..400 {
            let p = random.point().map(|x| 0.01 * x);
            let Some((far, way)) = view.measure(p, 1e-6 * length(p)) else { continue };
            // (from there, as a ray's pixel grows from its start)
            let place = length(p);
            if far < 1e-3 * place {
                continue;
            }
            let (met, _) = view.met(p, way, PIXEL, REACH);
            (rays, past) = (rays + 1, past + met.is_none_or(|met| met > 1.01 * far) as usize);
        }
    });
    println!("{past} of {rays} rays past the nearest point");
    assert!(rays > 500 && past == 0, "{past} of {rays} rays went past the nearest point");
}
