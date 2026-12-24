//! The solid fractals' distances (march.rs) against every point worked out alone in big whole numbers, a dive at a time to
//! some 250 decades down, in float64 (the flight's) and float32 (a GPU's, the shaders').

use dashu::base::{SquareRoot, UnsignedAbs};
use dashu::integer::IBig;
use eternal_return_engine::chart::V3;
use eternal_return_engine::mandelbrot::to_float;
use eternal_return_engine::march::{Kind, Place, SHELLS, View, Wide, bulb, folds, shell_of};
use eternal_return_engine::surface::{Surface, TOUCH};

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

/// The decades a place's unit is under the fractal's own
fn decades(place: &Place) -> f64 {
    -place.unit.log2() * std::f64::consts::LOG10_2
}

/// Dives from outside, the surface 10 away at every stop (the views' unit the map's): along some ray that meets it, most
/// of the way there, then the world made bigger. each: told the place at each of the depths
fn dive(kind: Kind, depths: &[f64], random: &mut Random, mut each: impl FnMut(&Place, &View, &mut Random)) {
    let start = if kind == Kind::Bulb { ["1.1", "0.7", "0.4"] } else { ["1.5", "0.4", "0.2"] };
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
    dive(Kind::Folds, &[1.0, 7.0, 15.0, 40.0, 100.0, 250.0], &mut random, |place, view, random| {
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
        let view = View::new(Kind::Folds, &place, [0.0; 3], 1.0, REACH);
        check_sponge(&place, &view, 12, &mut random);
    }
}

#[test]
fn a_cube_of_the_sponge_is_the_sponge_again() {
    let whole = View::new(Kind::Folds, &Place::new(["0", "0", "0"], 1.0).unwrap(), [0.0; 3], 1.0, 4.0);
    // The cube at a corner of the third level down: 1/27 as big, 2/3 + 2/9 + 2/27 out each way
    let address = format!("{:.60}", 0.0).replace("0.0", "0.").replace(&"0".repeat(59), "") + &"962".repeat(20);
    let corner = Place::new([&address, &address, &address], 1.0 / 27.0).unwrap();
    let corner = View::new(Kind::Folds, &corner, [0.0; 3], 1.0, 4.0);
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

/// The bulb's distance from its point's own orbit, each step's stretch from the ball's start on as View::distance() has it
fn bulb_exactly(place: &Place, view: &bulb::View, p: V3) -> f64 {
    let shell = &view.shells[shell_of(REACH, length(p))];
    let mut orbit = Orbit::new(place, p);
    let mut stretched = Wide::new(shell.stretch, 0);
    for step in 0..view.skipped + shell.start + bulb::MOST_KEPT + bulb::MOST_AFTER {
        let z = orbit.floats();
        let r = length(z);
        if r > bulb::BAILOUT {
            return if step == 0 {
                (r - bulb::WITHIN) / place.unit.float()
            } else {
                Wide::new(bulb::LENGTHEN * 0.5 * r * r.ln() / stretched.value, -stretched.exponent).float()
            };
        }
        if step >= view.skipped + shell.start {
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
    dive(Kind::Bulb, &[1.0, 3.0, 6.0, 10.0, 16.0, 24.0], &mut random, |place, view, random| {
        let View::Bulb(view) = view else { unreachable!() };
        let deep = decades(place);
        for _ in 0..100 {
            let p = random.point();
            let r = length(p);
            let exact = bulb_exactly(place, view, p);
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
    let whole = View::new(Kind::Bulb, &place, [0.0; 3], 1.0, REACH);
    let View::Bulb(view) = &whole else { unreachable!() };
    assert_eq!((view.shells.len(), view.orbit.len()), (SHELLS, bulb::MOST_KEPT));
    let mut random = Random(47);
    for _ in 0..300 {
        let p = random.point();
        let r = length(p);
        // (0, as inside, where the kept steps end before the point's orbit has left)
        let far = view.distance(p, 1e-9 * r);
        let off = (far - bulb_exactly(&place, view, p)).abs() / r;
        assert!(far == 0.0 || off < PIXEL, "{off:.1e} off at {p:?}");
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
            let view = View::new(Kind::Bulb, &place, [0.0; 3], 1.0, 1.0e4);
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
        let view = View::new(Kind::Bulb, &place, [0.0; 3], 1.0, REACH);
        assert_eq!(view.step([0.0; 3], 1e-4), 0.0);
        assert!(view.measure([1.0, 2.0, 3.0], 1e-4).is_none());
    }
}

#[test]
fn nothing_is_nearer_than_a_step() {
    let mut random = Random(77);
    for (kind, depths) in [(Kind::Folds, [0.5, 5.0, 30.0]), (Kind::Bulb, [0.5, 4.0, 9.0])] {
        dive(kind, &depths, &mut random, |place, view, random| {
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
fn a_ray_stops_at_the_surface() {
    let mut random = Random(9);
    for kind in [Kind::Folds, Kind::Bulb] {
        dive(kind, &[2.0, 8.0], &mut random, |place, view, random| {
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
            assert!(met > 50 && past * 33 <= met, "1e-{:.0}: {past} of {met} went past", decades(place));
        });
    }
}

/// What's drawn is one shape: nothing swells out of a wall as the drone nears it, so where a ray stops may not be far, in
/// pixels, from what the fractal itself has there, the detail too small to be drawn yet and all.
#[test]
fn a_ray_stops_near_the_fractal_itself() {
    const MOST: f64 = 6.0;
    for (kind, within) in [(Kind::Folds, 0.5), (Kind::Bulb, 2.25)] {
        let (mut random, mut off) = (Random(21), Vec::new());
        // (one dive's in the middle may be twice another's)
        for _ in 0..12 {
            dive(kind, &[1.0, 3.0, 5.0, 7.0], &mut random, |_, view, random| {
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
