//! A floor level's build made to hold as the drone dives on ([`BuildAsk::held`]): cut for a drone 1024 times lower
//! (the Godot host's) on its way straight down, its bar under that drone is within what a bar may stray from the surface (the map's
//! bar_flatness, 0.2% of the height). Cut as it is today, for the drone where it is, the same bar is 4% or
//! more of that drone's height off in a coarse build, and 3% to more than the height in eight plain builds of
//! fourteen: past the 2% the map's own surface is drawn behind, so hidden by it, or clear of it. On a smooth surface
//! of triangles, eight round a corner, the drone over the widest bar of a cell: each coarse level's cell by that
//! corner, from where the sight holds the body (world 14) to where it's a thousandth of a face (world 23), and a
//! cell in a face's middle of the three levels under the coarsest, built plain in worlds 4 to 12; the levels the
//! triangles monkey's slow dive leaves to their builds (TODO.md, "Pops where builds land late").
//!
//! What it costs in bars: a coarse build some thousand more at most (2,104); a plain one up to 2.2 times today's
//! where the drone is high over small cells (world 4, 26,077 for 11,760), and fewer than today's from world 8 down.
//!
//! And each of these levels built as today, for a drone split_ahead of its height: the same as for one that low with
//! nothing ahead, to the last bit.
//!
//! A build's own limits are what the held one needed more of (bars.rs's HELD_MORE and its rounds): with the add-on's,
//! the coarsest levels' bar under the foot was left whole, up to 135 of the lower drone's heights off the surface.
//! A held plain build also measures the pieces that sag away from the camera, which a plain build doesn't
//! (bars.rs, level_bars()): that isn't tried here, where the builds come out the same without it. It was needed on
//! the triangles monkey (TODO.md has the readings).

mod common;
use dashu::integer::IBig;
use eternal_return_engine::bars::{Bars, Tables};
use eternal_return_engine::below::{Search, World};
use eternal_return_engine::cell_floor::{BuildAsk, BuildConstants, BuildMap, build};
use eternal_return_engine::cells::Floor;
use eternal_return_engine::chart::{Chart, V3};
use eternal_return_engine::mesh::Mesh;
use eternal_return_engine::smooth::Stop;
use eternal_return_engine::supply::Supplier;
use serde_json::Value;

struct Owned {
    kind: i64,
    polygons: Vec<f64>,
    counts: Vec<i64>,
    codes: Vec<i8>,
    width: usize,
    span: f64,
    probe: Vec<usize>,
}

fn floats(v: &Value) -> Vec<f64> {
    v.as_array().unwrap().iter().map(|x| x.as_f64().unwrap_or(f64::NAN)).collect()
}

fn ints(v: &Value) -> Vec<i64> {
    v.as_array().unwrap().iter().map(|x| x.as_i64().unwrap()).collect()
}

fn owned(v: &Value) -> Vec<Owned> {
    v.as_array()
        .unwrap()
        .iter()
        .map(|b| Owned {
            kind: b["kind"].as_i64().unwrap(),
            polygons: floats(&b["polygons"]),
            counts: ints(&b["counts"]),
            codes: ints(&b["codes"]).iter().map(|&c| c as i8).collect(),
            width: b["width"].as_u64().unwrap() as usize,
            span: b["span"].as_f64().unwrap(),
            probe: ints(&b["outermost"]).iter().map(|&c| c as usize).collect(),
        })
        .collect()
}

fn borrowed(bars: &[Owned]) -> Vec<Bars<'_>> {
    bars.iter()
        .map(|b| Bars {
            kind: b.kind,
            mirror: false,
            polygons: &b.polygons,
            counts: &b.counts,
            codes: &b.codes,
            width: b.width,
            span: b.span,
            probe: &b.probe,
        })
        .collect()
}

fn sub(a: V3, b: V3) -> V3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn dot(a: V3, b: V3) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn cross(a: V3, b: V3) -> V3 {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}

fn norm(a: V3) -> f64 {
    dot(a, a).sqrt()
}

/// As the Godot host holds its builds (workers.rs's HELD)
const HELD: f64 = 1024.0;

/// What the builds came to, a drone HELD times lower: how many had a bar under it, how far off the surface (% of its
/// height) the worst held build's was, how many of today's were past the 2% the map's own surface is drawn behind,
/// and the most bars a held build had more than today's
struct Tally {
    cases: usize,
    worst_held: f64,
    past: usize,
    more: f64,
}

/// Each level's build in each world (its levels deep), coarse or plain, the drone over the widest bar of the cell by
/// the corner of eight triangles: as today, and held
fn builds(coarse: bool, apex: bool, worlds: &[(i64, std::ops::RangeInclusive<i64>)]) -> Tally {
    let text = std::fs::read_to_string(common::vectors("../maps/plane_2x2_strapwork.json")).unwrap();
    let data: Value = serde_json::from_str(&text).unwrap();
    let c = &data["constants"];
    // (Godot's measures: its levels aren't pushed apart in depth)
    let mut measures = floats(&c["measures"]);
    measures[1] = 0.0;
    let number = |k: &str| c[k].as_f64().unwrap();
    let constants = BuildConstants {
        cell_reach: c["cell_reach"].as_i64().unwrap(),
        coarse_coef: c["coarse_coef"].as_i64().unwrap(),
        box_corner: number("box_corner"),
        cover_share: number("cover_share"),
        measures: measures.try_into().unwrap(),
        split_ahead: number("split_ahead"),
        split_tile: number("split_tile"),
        split_ratio: number("split_ratio"),
        stale_height: number("stale_height"),
    };
    // Two pyramids on an octagon: eight triangles round each apex, where Loop's surface has no bounded bend
    let mut positions: Vec<V3> = (0..8)
        .map(|i| {
            let (sin, cos) = (i as f64 * std::f64::consts::FRAC_PI_4).sin_cos();
            [cos, sin, 0.0]
        })
        .collect();
    positions.extend([[0.0, 0.0, 0.7], [0.0, 0.0, -0.7]]);
    let corners: Vec<Vec<usize>> = (0..8).flat_map(|i| [vec![i, (i + 1) % 8, 8], vec![(i + 1) % 8, i, 9]]).collect();
    let mut supplier = Supplier::new(positions, corners.clone()).unwrap();
    let mut smooth = supplier.chart().unwrap();
    smooth.vertex_fix = true;
    supplier.give_floats(&smooth).unwrap();
    let bounds = loop {
        match supplier.bounds(&smooth) {
            Err(Stop::Need(need)) => supplier.give(&smooth, &need).unwrap(),
            other => break other.unwrap(),
        }
    };
    let mesh = Mesh::new(corners, bounds.sigma_lo.clone(), bounds.sigma_hi.clone(), bounds.bend.clone()).unwrap();
    let search = Search {
        middle: bounds.middle.clone(),
        radius: bounds.radius.clone(),
        order: bounds.order,
        patches: Some(bounds.search.clone()),
        far: Default::default(),
        bent: Default::default(),
    };
    let rule = &data["rule"];
    let (kinds, orient, middles, radii) =
        (ints(&rule["kinds"]), floats(&rule["orient"]), floats(&rule["middles"]), floats(&rule["radii"]));
    let tables = Tables { kinds: &kinds, rots: 1, orient: &orient, middles: &middles, radii: &radii };
    let (outlined, cores) = (owned(&data["bars"]["outlined"]), owned(&data["bars"]["cores"]));
    let (outlined, cores) = (borrowed(&outlined), borrowed(&cores));
    let chart = Chart::Smooth(&smooth);
    // (the same with nothing ahead: a build for the height it's asked at; the largest cells a coarse build splits go
    // by the drone's height now either way)
    let split_tile = constants.split_tile / constants.split_ahead;
    let at_height = BuildConstants { split_ahead: 1.0, split_tile, ..constants.clone() };
    let map_of = |constants| BuildMap {
        mesh: &mesh,
        chart: &chart,
        search: &search,
        sigma: &bounds.sigma_lo,
        sigma_hi: &bounds.sigma_hi,
        twist: &bounds.bend,
        tables: &tables,
        outlined: &outlined,
        cores: Some(&cores),
        constants,
    };
    let (map, map_at_height) = (map_of(&constants), map_of(&at_height));
    // The motif's widest bar of an up triangle: the drone over its middle
    let bars = outlined.iter().find(|bars| bars.kind == 1).unwrap();
    let corner =
        |p: usize, k: usize| [bars.polygons[2 * (p * bars.width + k)], bars.polygons[2 * (p * bars.width + k) + 1]];
    let area = |p: usize| {
        let n = bars.counts[p] as usize;
        (0..n)
            .map(|k| corner(p, k)[0] * corner(p, (k + 1) % n)[1] - corner(p, (k + 1) % n)[0] * corner(p, k)[1])
            .sum::<f64>()
            .abs()
    };
    let widest = (0..bars.counts.len()).max_by(|&a, &b| area(a).total_cmp(&area(b))).unwrap();
    let n = bars.counts[widest] as usize;
    let middle = [0, 1].map(|c| (0..n).map(|k| corner(widest, k)[c]).sum::<f64>() / n as f64);
    let height = 8.0;
    let sight = 27500.0 * height;
    let (mut cases, mut worst_held, mut past, mut more) = (0, 0.0f64, 0, 0.0f64);
    for (levels, levels_built) in worlds {
        let levels = *levels;
        let big = 2f64.powi(levels as i32);
        for d in levels_built.clone() {
            // (the cell by the apex, the face's third corner; or one in the face's middle, a quarter of the way in
            // from two sides)
            let cell = big / 2f64.powi(d as i32);
            let in_by = if apex { 0.0 } else { (2f64.powi(d as i32) / 4.0).floor() * cell };
            let (i, j) = (in_by + middle[0] * cell, if apex { big - cell } else { in_by } + middle[1] * cell);
            let world = World::new(IBig::from(1u64 << levels), 1.0, 0, IBig::from(i as u64), IBig::from(j as u64));
            let normal = loop {
                match chart.normal(0, i.floor() / big, j.floor() / big) {
                    Err(Stop::Need(need)) => supplier.give(&smooth, &need).unwrap(),
                    other => break other.unwrap(),
                }
            };
            let mut built = |map: &BuildMap, ask: &BuildAsk| -> (Floor, f64) {
                loop {
                    match build(map, &world, levels, 2, ask) {
                        Err(Stop::Need(need)) => supplier.give(&smooth, &need).unwrap(),
                        other => {
                            other.unwrap();
                            break;
                        }
                    }
                }
                let began = std::time::Instant::now();
                let (floor, _) = build(map, &world, levels, 2, ask).unwrap();
                (floor, began.elapsed().as_secs_f64())
            };
            let now = BuildAsk {
                d,
                coarse,
                center: [0.0; 3],
                // (a coarse level's window is the sight; a plain one's some tiles round the drone, within it)
                reach: if coarse { 1.4 * sight } else { 3.0 * cell },
                height,
                foot: [0.0; 3],
                camera: normal.map(|x| height * x),
                outline_within: 0.1 * cell,
                seen: None,
                held: None,
            };
            // How far off the surface a build's bar under the foot is (along the normal, the furthest of the parts a
            // line down it meets), in the heights of a drone `times` lower
            let off = |floor: &Floor, times: f64| -> f64 {
                let (mut at, mut most) = (0, f64::NAN);
                for &size in &floor.sizes {
                    let size = size as usize;
                    let q: Vec<V3> =
                        (at..at + size).map(|i| [0, 1, 2].map(|k| floor.corners[3 * i + k] as f64)).collect();
                    at += size;
                    let flat = (0..size).fold([0.0; 3], |sum, i| {
                        let x = cross(q[i], q[(i + 1) % size]);
                        [sum[0] + x[0], sum[1] + x[1], sum[2] + x[2]]
                    });
                    if dot(flat, normal).abs() < 0.1 * norm(flat) {
                        continue;
                    }
                    let t = dot(q[0], flat) / dot(normal, flat);
                    let hit = normal.map(|x| t * x);
                    let side = |i: usize| dot(cross(sub(q[(i + 1) % size], q[i]), sub(hit, q[i])), flat);
                    if (0..size).all(|i| side(i) >= 0.0) || (0..size).all(|i| side(i) <= 0.0) {
                        most = if most.is_nan() { t.abs() } else { most.max(t.abs()) };
                    }
                }
                most * times / height
            };
            let (floor_now, took_now) = built(&map, &now);
            // (every length that goes by the height goes by the one it's cut for: 22 December 2026, the bars were bent
            // for the height now and cut for the lower one. Outlined as the build is, near or not)
            let low = BuildAsk {
                height: constants.split_ahead * height,
                outline_within: if height < now.outline_within { now.outline_within } else { 0.0 },
                ..now.clone()
            };
            let (floor_low, _) = built(&map_at_height, &low);
            assert!(
                floor_now.sizes == floor_low.sizes && floor_now.corners == floor_low.corners,
                "world {levels} level {d}: {} bars, {} for a drone at the height it's cut for",
                floor_now.sizes.len(),
                floor_low.sizes.len()
            );
            if floor_now.sizes.is_empty() || off(&floor_now, 1.0).is_nan() {
                continue;
            }
            // (HELD times lower, as the Godot host holds its builds; 8 for how soon a build of today's is off)
            let mut line = format!(
                "{} world {levels} level {d} (a cell {:.3} sights): as now {} bars {:.0} ms;",
                if coarse { "coarse" } else { "plain" },
                cell / sight,
                floor_now.sizes.len(),
                1e3 * took_now
            );
            for times in [8.0, HELD] {
                // (the drone diving straight down: its course comes down to the point below)
                let (floor, took) = built(&map, &now.held([0.0; 3], [0.0; 3], times));
                let (off_now, off_held) = (100.0 * off(&floor_now, times), 100.0 * off(&floor, times));
                line += &format!(
                    " a drone {times} times lower: {off_now:.2}% of its height off; held {} bars {:.0} ms, {off_held:.2}%;",
                    floor.sizes.len(),
                    1e3 * took
                );
                if times == HELD {
                    cases += 1;
                    worst_held = worst_held.max(off_held);
                    past += usize::from(off_now > 2.0);
                    more = more.max(floor.sizes.len() as f64 - floor_now.sizes.len() as f64);
                }
            }
            println!("{line}");
        }
    }
    println!(
        "{cases} builds, a drone {HELD} times lower: held {worst_held:.2}% of its height off the surface at most, {past} as now over 2%; held {more} bars more at most"
    );
    Tally { cases, worst_held, past, more }
}

#[test]
fn a_coarse_build_held_is_flat_under_a_drone_many_times_lower() {
    let worlds: Vec<_> = [14i64, 16, 18, 20, 23].iter().map(|&levels| (levels, 0..=(levels - 18).max(1))).collect();
    let Tally { cases, worst_held, past, more } = builds(true, true, &worlds);
    // (a bar may stray the map's bar_flatness of its distance, 0.2%)
    assert!(cases >= 12, "{cases} builds with a bar under the drone");
    assert!(worst_held <= 0.2, "a build held is {worst_held:.2}% of the lower drone's height off the surface");
    assert!(past >= 12, "only {past} builds of today's are over 2% off: nothing tried");
    assert!(more <= 2500.0, "a build held has {more} bars more");
}

#[test]
fn a_plain_build_held_is_flat_under_a_drone_many_times_lower() {
    let worlds: Vec<_> = [4i64, 6, 8, 10, 12].iter().map(|&levels| (levels, 1..=3)).collect();
    let Tally { cases, worst_held, past, more } = builds(false, false, &worlds);
    assert!(cases >= 12, "{cases} builds with a bar under the drone");
    assert!(worst_held <= 0.2, "a build held is {worst_held:.2}% of the lower drone's height off the surface");
    assert!(past >= 6, "only {past} builds of today's are over 2% off: nothing tried");
    assert!(more <= 20000.0, "a build held has {more} bars more");
}

#[test]
fn a_build_is_held_as_far_down_the_drones_course_as_still_serves_the_drone_where_it_is() {
    // The drone 1 over the origin when the build lands; its course comes down to the surface at `landing`
    let ask = BuildAsk {
        d: 0,
        coarse: false,
        center: [0.0; 3],
        reach: 10.0,
        height: 1.0,
        foot: [0.0; 3],
        camera: [0.0, 0.0, 1.0],
        outline_within: 0.1,
        seen: None,
        held: None,
    };
    let near = |a: f64, b: f64| (a - b).abs() <= 1e-12;
    let held = |landing: V3, times: f64| ask.held([0.0; 3], landing, times);
    let away = |p: V3| (p[0] * p[0] + p[1] * p[1] + p[2] * p[2]).sqrt();
    // A quarter of its height forward for each height down (the autopilot's slow dive), and 45 degrees: all the way,
    // to `times` nearer the surface, on the straight way from the camera to where it comes down
    for reach in [0.25, 1.0] {
        let low = held([reach, 0.0, 0.0], 1024.0);
        let share = 1.0 - 1.0 / 1024.0;
        assert!(near(low.height, 1.0 / 1024.0), "{reach}: its height {}", low.height);
        assert!(near(low.camera[0], reach * share) && near(low.camera[2], 1.0 / 1024.0), "{reach}: {:?}", low.camera);
        let hold = low.held.expect("held");
        assert!(near(hold.times, 1024.0) && hold.from == ask.camera, "{reach}: {hold:?}");
    }
    // A shallower course: only as far down it as leaves the camera no further from the point below than the drone
    // is (2 sin^2 of the slope: two heights forward for one down, 0.4 of the way)
    let low = held([2.0, 0.0, 0.0], 1024.0);
    assert!(near(low.camera[0], 0.8) && near(low.camera[2], 0.6), "{:?}", low.camera);
    assert!(near(away(low.camera), 1.0) && near(low.height, 0.6), "{:?} {}", low.camera, low.height);
    assert!(near(low.held.expect("held").times, 1.0 / 0.6));
    // All but level, and less the lower `times` allows: next to nothing, and no further than asked
    let low = held([1e6, 0.0, 0.0], 1024.0);
    assert!(low.height > 1.0 - 1e-11 && away(low.camera) <= 1.0 + 1e-12, "{:?}", low.camera);
    let low = held([0.25, 0.0, 0.0], 4.0);
    assert!(near(low.height, 0.25) && near(low.held.expect("held").times, 4.0), "{low:?}");
    // Climbing off the surface (the course comes down nowhere ahead), or not asked to hold: as it is
    assert_eq!(held([1.0, 0.0, 2.5], 1024.0).camera, ask.camera);
    assert!(held([1.0, 0.0, 2.5], 1024.0).held.is_none() && held([0.25, 0.0, 0.0], 1.0).held.is_none());
    // ... and a build held already isn't held again
    let once = held([0.25, 0.0, 0.0], 8.0);
    assert_eq!(once.held([0.0; 3], [0.25, 0.0, 0.0], 8.0).height, once.height);
}
