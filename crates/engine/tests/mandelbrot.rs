//! mandelbrot.json: a Mandelbrot floor's exact numbers (mandelbrot.rs) against values worked out apart from it
//! (record_engine_mandelbrot.py, see spec/vectors.md: Python's fractions, orbits at 600 bits, the add-on's
//! bla_tables()), and what they're for: a floor that keeps every point's c through its loops, jumps that land where
//! plain steps do.

mod common;

use dashu::integer::IBig;
use eternal_return_engine::mandelbrot::{
    CENTER_MARGIN, Drawing, Fixed, Handover, MAX_ITERATIONS, Made, Mapping, ORBIT_STEPS, Orbit, REFERENCE_LIMIT,
    References, SEARCH_RADIUS, SKIP_WIDTH, Search, decimal, float_parts, frexp, needed_bits, shifted, skip_tables,
    to_float,
};
use serde_json::Value;
use std::sync::Arc;
use std::time::{Duration, Instant};

fn vectors() -> Value {
    let text = std::fs::read_to_string(common::vectors("mandelbrot.json")).expect("vectors/engine/mandelbrot.json");
    serde_json::from_str(&text).unwrap()
}

fn float(value: &Value) -> f64 {
    f64::from_bits(value.as_u64().unwrap())
}

fn text(value: &Value) -> &str {
    value.as_str().unwrap()
}

/// A whole number as Python's hex() writes it
fn hex(value: &Value) -> IBig {
    let (negative, digits) = match text(value).strip_prefix('-') {
        Some(rest) => (true, rest),
        None => (false, text(value)),
    };
    let whole = IBig::from_str_radix(digits.trim_start_matches("0x"), 16).expect("hex");
    if negative { -whole } else { whole }
}

fn times(a: [f64; 2], b: [f64; 2]) -> [f64; 2] {
    [a[0] * b[0] - a[1] * b[1], a[0] * b[1] + a[1] * b[0]]
}

#[test]
fn decimals_round_to_nearest() {
    let cases = vectors()["decimals"].as_array().unwrap().clone();
    assert!(cases.len() >= 10);
    for case in cases {
        let bits = case[1].as_i64().unwrap();
        assert_eq!(decimal(text(&case[0]), bits).expect("a decimal"), hex(&case[2]), "{} at {bits} bits", case[0]);
    }
    for bad in ["1.2.3", "", "0x10", "-", "1e", "1e99999"] {
        assert!(decimal(bad, 64).is_err(), "{bad:?}");
    }
}

#[test]
fn frexp_is_c_frexp() {
    for case in vectors()["frexps"].as_array().unwrap() {
        let x = float(&case[0]);
        assert_eq!(frexp(x), (float(&case[1]), case[2].as_i64().unwrap()), "frexp({x:e})");
    }
    assert_eq!(frexp(0.0), (0.0, 0));
}

#[test]
fn floats_come_apart_exactly() {
    for x in [1.0, -0.001, 123.456, 5e-324, 2.2250738585072014e-308, -1.7976931348623157e308] {
        let (mantissa, power) = float_parts(x);
        assert_eq!(to_float(&mantissa, -power), x);
    }
    // Past 60 bits a float keeps the top ones
    assert_eq!(to_float(&(IBig::ONE << 200), 190), 1024.0);
    assert_eq!(to_float(&-(IBig::ONE << 200), 210), -1.0 / 1024.0);
    // Cut bits round to nearest, halves up
    assert_eq!(shifted(&IBig::from(5), -1), IBig::from(3));
    assert_eq!(shifted(&IBig::from(-5), -1), IBig::from(-2));
    assert_eq!(shifted(&IBig::from(-7), -2), IBig::from(-2));
    assert_eq!(shifted(&IBig::from(3), 4), IBig::from(48));
    assert_eq!((needed_bits(0.0), needed_bits(-99.5), needed_bits(3.0)), (10, 110, 10));
}

#[test]
fn mapping_is_exact() {
    let cases = vectors()["mappings"].as_array().unwrap().clone();
    assert_eq!(cases.len(), 3);
    for case in cases {
        let bits = case["bits"].as_i64().unwrap();
        let pair = |name: &str| [float(&case[name][0]), float(&case[name][1])];
        let mapping = Mapping {
            center: Fixed { re: hex(&case["center"][0]), im: hex(&case["center"][1]), bits },
            anchor: pair("anchor"),
            mantissa: float(&case["mantissa"]),
            exponent: case["exponent"].as_i64().unwrap(),
        };
        let c = mapping.c_at(pair("p"));
        assert_eq!((c.re, c.im, c.bits), (hex(&case["c"][0]), hex(&case["c"][1]), bits));
    }
}

/// A dive of 60 loops (to a zoom of 1e180) and the climb back: every point of the floor keeps its c
#[test]
fn scaling_keeps_every_point() {
    let bits = CENTER_MARGIN + 10;
    let mut mapping = Mapping {
        center: Fixed { re: decimal("-0.5", bits).unwrap(), im: IBig::ZERO, bits },
        anchor: [0.0, 0.0],
        mantissa: 0.512,
        exponent: -9,
    };
    // The drone's place and a second point a meter from it, followed through every scaling
    let (mut drone, mut beside) = ([137.25, -842.5], [138.0, -841.75]);
    let (c_drone, c_beside) = (mapping.c_at(drone), mapping.c_at(beside));
    let land = |p: [f64; 2], k: f64, pivot: [f64; 2]| [k * (p[0] - pivot[0]), k * (p[1] - pivot[1])];
    let mut factors = vec![1024.0; 60];
    factors.extend(vec![1.0 / 1024.0; 60]);
    let mut deepest = 0;
    for (i, k) in factors.into_iter().enumerate() {
        let pivot = drone;
        (drone, beside) = (land(drone, k, pivot), land(beside, k, pivot));
        mapping.scale(k, pivot, [0.0, 0.0]);
        deepest = deepest.max(mapping.center.bits);
        // Both where they were, within a millionth of their distance from each other (in the mapping's meters)
        let apart = beside[0] - drone[0];
        for (now, before) in [(mapping.c_at(drone), &c_drone), (mapping.c_at(beside), &c_beside)] {
            let off = now.minus_scaled(before, mapping.exponent);
            assert!(off.iter().all(|x| x.abs() / mapping.mantissa < 1e-6 * apart), "loop {i}: off by {off:?}");
        }
        let between = mapping.c_at(beside).minus_scaled(&mapping.c_at(drone), mapping.exponent);
        assert!((between[0] / mapping.mantissa - apart).abs() < 1e-9 * apart, "loop {i}");
    }
    assert_eq!((mapping.mantissa, mapping.exponent), (0.512, -9));
    assert_eq!(deepest, CENTER_MARGIN + 610);
    assert_eq!(mapping.center.bits, bits);
}

/// c = i's orbit is exact in fixed point: 0, i, -1 + i, -i, -1 + i, ...
#[test]
fn orbit_of_i() {
    let mut orbit = Orbit::new(&Fixed { re: IBig::ZERO, im: IBig::ONE, bits: 0 }, 300, 1000);
    assert!(!orbit.step(500));
    assert!(orbit.step(5000));
    assert!(!orbit.escaped);
    assert_eq!(orbit.values.len(), 1001);
    assert_eq!(&orbit.values[..4], &[[0.0, 0.0], [0.0, 1.0], [-1.0, 1.0], [0.0, -1.0]]);
    assert_eq!(orbit.values[999], [0.0, -1.0]);
    assert_eq!(orbit.values[1000], [-1.0, 1.0]);
}

/// By the needle's tip, c = -2, where an orbit grows 4 times further from 2 each iteration: as many iterations long as
/// it takes from the drone's own way off the tip, at any depth. (Let go a bit past 2 it was 2 long)
#[test]
fn an_orbit_by_the_needles_tip_lasts() {
    for halvings in [40, 100, 300, 900] {
        let bits = halvings + 90;
        for (re, im) in [(0, 1), (0, -1), (-1, 0), (-1, 1)] {
            let off = |by: i64| IBig::from(by) << 90;
            let c = Fixed { re: (IBig::from(-2) << bits as usize) + off(re), im: off(im), bits };
            let mut orbit = Orbit::new(&c, bits, 50_000);
            assert!(orbit.step(50_000));
            let length = orbit.values.len() as i64;
            println!("{halvings} halvings, {re} {im}: {length}, escaped {}", orbit.escaped);
            assert!(orbit.escaped && (length - halvings / 2).abs() < 6, "{halvings} halvings, {re} {im}: {length}");
        }
    }
}

/// Orbits against ones iterated with far more bits: the values to float64's last digits, however the fixed point
/// rounds, and where they escape
#[test]
fn orbits_match_many_more_bits() {
    let cases = vectors()["orbits"].as_array().unwrap().clone();
    let mut compared = 0;
    for case in cases {
        let (re, im) = (text(&case["c"][0]), text(&case["c"][1]));
        let bits = 4 * re.len().max(im.len()) as i64 + 64;
        let c = Fixed { re: decimal(re, bits).unwrap(), im: decimal(im, bits).unwrap(), bits };
        let mut orbit = Orbit::new(&c, case["precision"].as_i64().unwrap(), case["limit"].as_u64().unwrap() as usize);
        // In chunks, as a host iterates it
        while !orbit.step(7) {}
        assert_eq!(orbit.escaped, case["escaped"].as_bool().unwrap(), "{re} {im}");
        assert_eq!(orbit.values.len(), case["length"].as_u64().unwrap() as usize, "{re} {im}");
        for value in case["values"].as_array().unwrap() {
            let (index, want) = (value[0].as_u64().unwrap() as usize, [float(&value[1]), float(&value[2])]);
            let got = orbit.values[index];
            assert!(
                (got[0] - want[0]).abs() < 1e-13 && (got[1] - want[1]).abs() < 1e-13,
                "{re} {im} at {index}: {got:?} for {want:?}"
            );
            compared += 1;
        }
    }
    assert!(compared > 400, "{compared} values compared");
}

/// The orbit a table's case is made from
fn case_orbit(case: &Value) -> Orbit {
    let c = Fixed {
        re: decimal(text(&case["c"][0]), 200).unwrap(),
        im: decimal(text(&case["c"][1]), 200).unwrap(),
        bits: 200,
    };
    let mut orbit = Orbit::new(&c, 200, case["limit"].as_u64().unwrap() as usize);
    orbit.step(1000000);
    orbit
}

/// The tables against the add-on's bla_tables() on the same orbits
#[test]
fn skip_tables_match_the_add_on() {
    let cases = vectors()["tables"].as_array().unwrap().clone();
    let mut compared = 0;
    for case in cases {
        let orbit = case_orbit(&case);
        let tables = skip_tables(&orbit.values, float(&case["c_max"])).expect("tables");
        let count = |name: &str| case[name].as_u64().unwrap() as usize;
        assert_eq!(
            (tables.count, tables.span, tables.levels, tables.rows),
            (count("count"), count("span"), count("levels"), count("rows"))
        );
        assert_eq!((tables.ab.len(), tables.log_r.len()), (4 * tables.rows * SKIP_WIDTH, tables.rows * SKIP_WIDTH));
        assert!((tables.max_log_r - float(&case["max_log_r"])).abs() < 1e-9);
        // As many entries hold a jump (or a single step) as the add-on's
        let filled = (0..tables.log_r.len())
            .filter(|i| tables.log_r[*i] > -1.0e29 || tables.ab[4 * i..4 * i + 4].iter().any(|x| *x != 0.0))
            .count();
        assert_eq!(filled, count("filled"));
        let close = |a: f32, b: f64, size: f64| (a as f64 - b).abs() <= 2e-6 * size.max(1e-30);
        for entry in case["entries"].as_array().unwrap() {
            let index = entry[0].as_u64().unwrap() as usize;
            let (got, want): (&[f32], Vec<f64>) =
                (&tables.ab[4 * index..4 * index + 4], (1..5).map(|i| float(&entry[i])).collect());
            // A factor's parts next to its size (one part may be what's left of a cancellation)
            let sizes = [want[0].hypot(want[1]), want[2].hypot(want[3])];
            assert!((0..4).all(|i| close(got[i], want[i], sizes[i / 2])), "entry {index}: {got:?} for {want:?}");
            let log_r = float(&entry[5]);
            assert!(
                close(tables.log_r[index], log_r, log_r.abs()),
                "entry {index}: {} for {log_r}",
                tables.log_r[index]
            );
            compared += 1;
        }
        assert!(skip_tables(&orbit.values[..3], 1.0).is_none());
    }
    assert!(compared > 1000, "{compared} entries compared");
}

/// What the tables are for: a jump taken within its radius lands where the plain steps do
#[test]
fn jumps_land_where_steps_do() {
    let cases = vectors()["tables"].as_array().unwrap().clone();
    let orbit = case_orbit(&cases[0]);
    let c_max = 1e-12;
    let tables = skip_tables(&orbit.values, c_max).expect("tables");
    let dc = [0.6e-12, -0.5e-12];
    let (mut taken, mut longest) = (0, 0);
    for level in 1..tables.levels {
        for entry in 0..(tables.count >> level) {
            let index = tables.span - (tables.span >> level) + entry;
            let radius = 2f64.powf(tables.log_r[index] as f64);
            if !(radius > 1e-11) {
                continue;
            }
            // An offset of half the radius, stepped plainly and jumped
            let start = 1 + (entry << level);
            let d0 = [0.3 * radius, 0.4 * radius];
            let mut d = d0;
            for m in start..start + (1 << level) {
                let (twice, square) = (times([2.0 * orbit.values[m][0], 2.0 * orbit.values[m][1]], d), times(d, d));
                d = [twice[0] + square[0] + dc[0], twice[1] + square[1] + dc[1]];
            }
            let ab: Vec<f64> = tables.ab[4 * index..4 * index + 4].iter().map(|x| *x as f64).collect();
            let (a, b) = (times([ab[0], ab[1]], d0), times([ab[2], ab[3]], dc));
            let off = (a[0] + b[0] - d[0]).hypot(a[1] + b[1] - d[1]);
            assert!(off <= 1e-5 * d[0].hypot(d[1]), "level {level} entry {entry}: off by {off} of {d:?}");
            (taken, longest) = (taken + 1, longest.max(1 << level));
        }
    }
    assert!(taken > 50 && longest >= 8, "{taken} jumps tried, the longest {longest} steps");
}

/// Five seconds at full throttle (1.2 decades a second) onto a point of the plane from a height (complex units), down
/// and so much across, at an iteration limit for the first height that grows by 250 a decade: how many references were
/// replaced at once after the first, and how many spares taken. A spare is offered so many frames after it's wanted
/// (None: never). No frame's reference is further off than it may be.
fn dive(onto: [&str; 2], from: f64, across: f64, iterations: usize, spare_after: Option<usize>) -> (usize, usize) {
    let bits = 480;
    let center = Fixed { re: decimal(onto[0], bits).unwrap(), im: decimal(onto[1], bits).unwrap(), bits };
    let mut references = References::default();
    let mut spare: Option<(usize, Orbit)> = None;
    let (mut replaced, mut spares) = (0, 0);
    for frame in 0..300 {
        let decades = 1.2 * frame as f64 / 60.0;
        let height = from * 10f64.powf(-decades);
        let below = center.plus([across * (from - height), 0.0]);
        let iterations = iterations + (250.0 * decades) as usize;
        match references.update(&below, height, iterations) {
            Some(Handover::Replaced) => replaced += usize::from(frame > 0),
            Some(Handover::Spare) => spares += 1,
            _ => {}
        }
        let away = below.minus_scaled(&references.reference.as_ref().expect("a reference").c, 0);
        assert!(away[0].hypot(away[1]) <= REFERENCE_LIMIT * height, "frame {frame}");
        if let Some(after) = spare_after {
            if spare.is_none() && references.spare_wanted {
                spare = Some((frame + after, References::next_spare(&below, height, iterations)));
            }
            if let Some((_, mut orbit)) = spare.take_if(|(ready, _)| frame >= *ready) {
                orbit.step(MAX_ITERATIONS + 1);
                references.offer(orbit);
            }
        }
    }
    (replaced, spares)
}

/// A dive quicker than its searches (over the inside of the set at 1e-100, where one takes its longest) has a spare
/// reference to go on with, though it's a quarter of a second in the making, where it was held up by one made at once
/// every other second
#[test]
fn a_spare_reference_is_ready_in_a_dive() {
    let (replaced, spares) = dive(["-0.1", "0.05"], 1e-100, 1.5, 25200, None);
    assert!(replaced >= 2 && spares == 0, "{replaced} at once, {spares} spares");
    let (replaced, spares) = dive(["-0.1", "0.05"], 1e-100, 1.5, 25200, Some(15));
    assert!(replaced == 0 && spares >= 2, "{replaced} at once, {spares} spares");
}

/// Straight down beside the set, whose inside is within a search's disk: what it finds there after three seconds outlives
/// the reference by far, but it is thousands of heights off by then, and would only be replaced at once itself
#[test]
fn a_find_left_behind_isnt_taken() {
    assert_eq!(dive(["0.26", "0"], 0.01, 0.0, 40000, None), (0, 0));
}

/// A drone that stays, or a reference still near, wants none
#[test]
fn no_spare_reference_while_the_one_there_lasts() {
    let c = Fixed { re: decimal("-0.1", 200).unwrap(), im: decimal("0.05", 200).unwrap(), bits: 200 };
    let mut references = References::default();
    for frame in 0..200 {
        references.update(&c.plus([0.1e-20 * frame as f64, 0.0]), 1e-20, 5200);
        assert!(!references.spare_wanted, "frame {frame}");
    }
}

/// Whether made is what's to be drawn by: tables of its own orbit, holding for the reach they were asked for
fn check_made(made: &Made, reach: f64) {
    let skips = made.skips.as_ref().expect("tables");
    assert_eq!(skips.c_max, reach * skips.units_per_height);
    let tables = skip_tables(&made.orbit.values, skips.c_max).expect("tables");
    let of = |bytes: &[u8]| bytes.as_chunks().0.iter().map(|&x| f32::from_ne_bytes(x)).collect::<Vec<f32>>();
    assert!(of(&skips.ab) == tables.ab && of(&skips.log_r) == tables.log_r, "another orbit's tables");
    assert_eq!(
        (skips.levels, skips.count, skips.span, skips.rows, skips.max_log_r),
        (tables.levels, tables.count, tables.span, tables.rows, tables.max_log_r)
    );
}

/// The same dive as a host draws it: its first frame has a reference and tables for it, no other makes any (only the
/// threads do), an orbit is drawn by with its own tables alone, and once the drone stays the reference and the scale it
/// has come to are what's drawn by
#[test]
fn a_dive_is_drawn_with_no_long_work() {
    const REACH: f64 = 80.0;
    let bits = 480;
    let center = Fixed { re: decimal("-0.1", bits).unwrap(), im: decimal("0.05", bits).unwrap(), bits };
    let mut drawing = Drawing::default();
    let mut shown: Option<(Arc<Orbit>, f64)> = None;
    let (mut orbits, mut scales) = (0, 0);
    let mut fly = |frame: usize, drawing: &mut Drawing| {
        let decades = 1.2 * frame as f64 / 60.0;
        let height = 1e-100 * 10f64.powf(-decades);
        let below = center.plus([1.5 * (1e-100 - height), 0.0]);
        let (change, made) =
            drawing.update(&below, height, 25200 + (250.0 * decades) as usize, ORBIT_STEPS, Some(REACH));
        assert_eq!(change == Some(Handover::Replaced), frame == 0 && shown.is_none(), "frame {frame}: {change:?}");
        if let Some(made) = made {
            check_made(&made, REACH);
            let another = !shown.as_ref().is_some_and(|(orbit, _)| Arc::ptr_eq(orbit, &made.orbit));
            (orbits, scales) = (orbits + usize::from(another), scales + usize::from(!another));
            shown = Some((made.orbit, made.skips.expect("tables").units_per_height));
        }
        let (orbit, scale) = shown.clone().expect("the first frame draws nothing");
        assert!(drawing.shown().is_some_and(|there| Arc::ptr_eq(there, &orbit)));
        let latest = drawing.references.reference.as_ref().is_some_and(|there| Arc::ptr_eq(there, &orbit));
        (latest && (0.5..2.0).contains(&(height / scale)), orbits, scales)
    };
    // (time for the threads: a frame a tenth of what an orbit takes on this machine, now)
    let began = Instant::now();
    References::next_spare(&center, 1e-100, 25200).step(MAX_ITERATIONS + 1);
    let frame_takes = (began.elapsed() / 10).max(Duration::from_millis(4));
    for frame in 0..300 {
        fly(frame, &mut drawing);
        std::thread::sleep(frame_takes);
    }
    let began = Instant::now();
    loop {
        let (there, orbits, scales) = fly(299, &mut drawing);
        if there && !drawing.making() {
            assert!(orbits >= 3 && scales >= 5, "{orbits} orbits, {scales} scales");
            break;
        }
        assert!(began.elapsed() < Duration::from_secs(60), "never drawn by the reference it has come to");
        std::thread::sleep(Duration::from_millis(1));
    }
}

/// Without skip-ahead no tables are made; asked for later, the orbit there gets some
#[test]
fn tables_only_where_theyre_wanted() {
    let c = Fixed { re: decimal("-0.1", 200).unwrap(), im: decimal("0.05", 200).unwrap(), bits: 200 };
    let mut drawing = Drawing::default();
    let (_, made) = drawing.update(&c, 1e-20, 5200, ORBIT_STEPS, None);
    let first = made.expect("the first frame draws nothing");
    assert!(first.skips.is_none());
    let began = Instant::now();
    let mut reach = None;
    loop {
        let (_, made) = drawing.update(&c, 1e-20, 5200, ORBIT_STEPS, reach);
        match (made, reach) {
            (Some(made), None) => assert!(made.skips.is_none()),
            (Some(made), Some(reach)) => return check_made(&made, reach),
            (None, None) => reach = Some(80.0),
            (None, Some(_)) => assert!(began.elapsed() < Duration::from_secs(60), "no tables"),
        }
        std::thread::sleep(Duration::from_millis(1));
    }
}

/// Between zooms of 1e152 and 1e165 the offsets' squares are subnormal numbers, which a PC's processor took 30 times as
/// long over: a frame's share of the search 7 ms. Held to the same search shallower, where none are.
#[test]
fn a_search_is_as_quick_where_squares_are_tiny() {
    let took = |zoom: i32| {
        let (height, bits) = (10f64.powi(-zoom), 700);
        let c = Fixed { re: decimal("-0.5", bits).unwrap(), im: IBig::ZERO, bits }.plus([3.0 * height, -height]);
        let mut orbit = Orbit::new(&c, bits, 4000);
        orbit.step(MAX_ITERATIONS + 1);
        let runs = (0..5).map(|_| {
            let mut search = Search::new([0.0; 2], SEARCH_RADIUS * height, 4000);
            let began = Instant::now();
            while search.step(&orbit.values, 1000).is_none() {}
            began.elapsed().as_secs_f64()
        });
        runs.fold(f64::INFINITY, f64::min)
    };
    let (shallow, tiny) = (took(100), took(158));
    assert!(tiny < 5.0 * shallow, "{:.1} ms, for {:.1}", 1000.0 * tiny, 1000.0 * shallow);
}
