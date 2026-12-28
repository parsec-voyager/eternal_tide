//! A smooth chart as a host makes it (from the mesh alone, its trees empty: the search's polynomials come with the
//! map, so nothing samples the faces first), each call made again at a `Stop::Need` with what was asked for given
//! ahead (`Supplier::give_ahead`): the smooth Darb-i Imam torus, whose builds never came back in the Godot host.
//!
//! Given a need at a time, the recorded build of level 0 at the start world asked for some 7,000 nodes of the float
//! trees and went over its tiles again for each (stopped after four minutes, 10,000 asks in); given ahead, the first
//! need gives every face's float tree and the 19 recorded builds ask 6 times in all, each the Python's answer as
//! built.rs holds the warm chart's. And a coarse build of level 0 thirty-three levels down, the level kept from the
//! start world with every face (the host's own ask, which no recording has): it walked each face's exact tree some
//! fifty levels deep toward an extraordinary corner (a level 0 tile's middle is a face's corner, a float's rounding
//! off) and failed minutes later on a face across the torus; it is trimmed to the faces round the drone first.

mod common;
#[path = "common/sub_map.rs"]
mod sub_map;

use dashu::integer::IBig;
use dashu::rational::RBig;
use eternal_return_engine::below::{Below, World, below};
use eternal_return_engine::cell_floor::{BuildAsk, BuildConstants};
use eternal_return_engine::chart::Chart;
use eternal_return_engine::levels::{Here, Levels, Map};
use eternal_return_engine::motif::rule_motifs;
use eternal_return_engine::numbers::quotient;
use eternal_return_engine::smooth::{Smooth, Stop};
use eternal_return_engine::sub_floor::{BuildMap, Drawing, build};
use eternal_return_engine::supply::Supplier;
use eternal_return_engine::turns::Turns;
use serde_json::Value;
use std::cell::Cell;
use sub_map::{SubMap, big, float, floats, hash_words, point, read, sub_map};

const NAME: &str = "darb_torus_smooth";

/// The map's chart made from its mesh alone, and its supplier
fn cold(data: &Value) -> (Smooth, Turns<Supplier>) {
    let positions: Vec<[f64; 3]> = floats(&data["positions"]).chunks_exact(3).map(|p| [p[0], p[1], p[2]]).collect();
    let corners: Vec<Vec<usize>> = data["faces"]
        .as_array()
        .unwrap()
        .iter()
        .map(|f| f.as_array().unwrap().iter().map(|v| v.as_u64().unwrap() as usize).collect())
        .collect();
    let supplier = Supplier::new(positions, corners).unwrap();
    let chart = supplier.chart().unwrap();
    (chart, Turns::new(supplier))
}

/// A call made until it's answered, what it needs given ahead, the asks counted
fn asked<T>(
    chart: &Smooth,
    supplier: &Turns<Supplier>,
    asks: &Cell<usize>,
    ask: impl FnMut() -> Result<T, Stop>,
) -> Result<T, Stop> {
    asked_by(Giving::Whole, chart, supplier, asks, ask)
}

/// How a call's needs are given: ahead, held whole; ahead, a split at a time with the supplier let go between them
/// (the host's builders, its map.rs asked()); a need at a time, the next turn always its own (the host's frame)
#[derive(Clone, Copy)]
enum Giving {
    Whole,
    Steps,
    Apart,
}

fn asked_by<T>(
    giving: Giving,
    chart: &Smooth,
    supplier: &Turns<Supplier>,
    asks: &Cell<usize>,
    mut ask: impl FnMut() -> Result<T, Stop>,
) -> Result<T, Stop> {
    loop {
        match ask() {
            Err(Stop::Need(need)) => {
                match giving {
                    Giving::Whole => supplier.after().give_ahead(chart, &need)?,
                    Giving::Steps => {
                        let ahead = supplier.after().give_ahead_from(chart, &need)?;
                        if let Some(mut ahead) = ahead {
                            while supplier.after().give_ahead_step(chart, &mut ahead) {}
                        }
                    }
                    Giving::Apart => supplier.first().give(chart, &need)?,
                }
                asks.set(asks.get() + 1);
            }
            other => return other,
        }
    }
}

fn constants(c: &Value) -> BuildConstants {
    BuildConstants {
        cell_reach: 0,
        coarse_coef: c["coarse_coef"].as_i64().unwrap(),
        box_corner: float(&c["box_corner"]),
        cover_share: float(&c["cover_share"]),
        measures: floats(&c["measures"]).try_into().unwrap(),
        split_ahead: float(&c["split_ahead"]),
        split_tile: float(&c["split_tile"]),
        split_ratio: float(&c["split_ratio"]),
        stale_height: float(&c["stale_height"]),
    }
}

/// The recorded builds on the smooth Darb torus (built_smooth_darb.json), on a cold chart given ahead: the bars'
/// count, sizes and codes the Python's, in a handful of asks
// (held to a Mac's recorded build bar for bar, as tests/built.rs's are: see that file's head)
#[test]
#[cfg_attr(not(target_os = "macos"), ignore = "held to a Mac's recorded numbers to the bar: see tests/built.rs")]
fn the_recorded_builds_on_a_cold_chart_given_ahead_are_pythons_in_a_few_asks() {
    let map = sub_map(NAME);
    let (made, supplier) = cold(&map.data);
    let chart = Chart::Smooth(&made);
    let data = read("built_smooth_darb.json");
    let constants = constants(&data["constants"]);
    let overbuilt = float(&data["constants"]["overbuilt"]);
    let texts: Vec<&str> = data["worlds"].as_array().unwrap().iter().map(|t| t.as_str().unwrap()).collect();
    let asks = Cell::new(0);
    let mut builds = 0;
    for (number, b) in data["builds"].as_array().unwrap().iter().enumerate() {
        if b["map"].as_str().unwrap() != NAME {
            continue;
        }
        let what = format!("build {number} ({})", b["from"].as_str().unwrap());
        let text = texts[b["world"].as_u64().unwrap() as usize];
        let (levels_n, world) = World::from_text(text, map.rho, 2, &map.mesh).unwrap();
        let here = Here { text, world: &world, levels: levels_n };
        let of = Map {
            rule: map.rule,
            mesh: &map.mesh,
            chart: &chart,
            search: &map.search,
            faces: &map.faces,
            corner_edges: &map.corner_edges,
            overbuilt,
        };
        let (outlined, cores) =
            rule_motifs(map.rule, b["style"].as_str().unwrap(), float(&b["half_width"]), float(&b["outline"])).unwrap();
        let drawing = Drawing::of(map.rule, &outlined, cores.as_ref());
        let at = BuildMap { levels: &of, twist: &map.bend, drawing: &drawing, constants: &constants };
        let ask = BuildAsk {
            d: b["d"].as_i64().unwrap(),
            coarse: b["coarse"].as_bool().unwrap(),
            center: point(&b["center"]),
            reach: float(&b["reach"]),
            height: float(&b["height"]),
            foot: point(&b["foot"]),
            camera: point(&b["camera"]),
            outline_within: float(&b["outline_within"]),
            seen: None,
            held: None,
        };
        let reach_of_tiles = ask.reach * if ask.coarse { constants.box_corner } else { 1.0 };
        let store = Levels::default();
        if !b["wide"].is_null() {
            asked(&made, &supplier, &asks, || {
                store.tiles(&of, &here, ask.d, ask.center, float(&b["wide"]) * reach_of_tiles, 0.0)
            })
            .unwrap();
        }
        let bl = &b["below"];
        let under = Below {
            face: bl["face"].as_u64().unwrap() as usize,
            base: (big(&bl["base"][0]), big(&bl["base"][1])),
            d: floats(&bl["d"]).try_into().unwrap(),
            base_offset: point(&bl["base_offset"]),
            foot: point(&bl["foot"]),
            normal: None,
            height: float(&bl["height"]),
        };
        let found =
            asked(&made, &supplier, &asks, || below(&map.mesh, &chart, &map.search, &world, ask.foot, None)).unwrap();
        assert_eq!(found.face, under.face, "{what}: the point below the foot");
        let (floor, _) = asked(&made, &supplier, &asks, || build(&at, &store, &here, &under, &ask, 0.0)).unwrap();
        let a = &b["answer"];
        assert_eq!(floor.sizes.len(), a["faces"].as_u64().unwrap() as usize, "{what}: how many bars");
        assert_eq!(floor.corners.len(), 3 * a["corners"].as_u64().unwrap() as usize, "{what}: how many corners");
        assert_eq!(
            hash_words(&floor.sizes.iter().map(|&s| s as u64).collect::<Vec<_>>()),
            a["sizes_hash"].as_u64().unwrap(),
            "{what}: the bars' sizes"
        );
        assert_eq!(
            hash_words(&floor.codes.iter().map(|&c| c as i64 as u64).collect::<Vec<_>>()),
            a["codes_hash"].as_u64().unwrap(),
            "{what}: the bars' codes"
        );
        builds += 1;
    }
    assert!(builds >= 19, "the recorded builds");
    // (6 when this was written: the first need's float trees, a regular face's patch, and the exact trees' roots)
    assert!(
        asks.get() <= 30,
        "{} asks for the recorded builds: given a need at a time, the first alone took some 7,000",
        asks.get()
    );
}

/// The host's coarse build of level 0 at world n 33 (its arguments as it asked them), level 0 kept from the start
/// world with all 1,980 faces: it comes back, in a few asks
#[test]
fn a_coarse_level_0_kept_from_the_start_world_builds_deep_down() {
    let map: SubMap = sub_map(NAME);
    let (made, supplier) = cold(&map.data);
    let (sizes, asks) = deep_build(&map, &made, &supplier, Giving::Whole);
    assert!(sizes.len() < 100, "a coarse level 0 that deep: the few bars round the drone, not {}", sizes.len());
    // (13 when this was written: the faces round the drone's exact trees, fifty levels deep by a corner)
    assert!(asks <= 40, "{asks} asks for the deep build");
}

/// A point far past a face's sides is, exactly, where the floats' walk over the sides has it, clamped as theirs is when
/// it's past eight of them: a coarse level's tile is many times a small face's size, and the ends of its frame six of
/// that face's sides off it. (It was an error, so no coarse build of level 0 came back past 24 levels down over one of
/// 288 of this torus's 1,980 faces, and the flight stopped there.)
#[test]
fn a_point_far_past_a_faces_sides_is_exactly_where_the_floats_have_it() {
    let map: SubMap = sub_map(NAME);
    let chart = &map.smooth.as_ref().unwrap().chart;
    let (mut far, mut most) = (0, 0.0f64);
    for f in 0..map.mesh.len() {
        for k in 0..24 {
            let (sin, cos) = (std::f64::consts::TAU * (k as f64 + 0.3) / 24.0).sin_cos();
            let out = [0.3, 0.8, 1.7, 3.1, 6.3][k % 5];
            let (u, v) = (0.33 + out * cos, 0.34 + out * sin);
            let (g, s, t, _) = chart.relocated(f, u, v);
            let exact = |x: f64| RBig::try_from(x).unwrap();
            let (on, a, b) = chart.relocated_exactly(f, &exact(u), &exact(v)).unwrap();
            assert_eq!(on, g, "face {f}'s point ({u}, {v})");
            let float = |x: &RBig| quotient(x.numerator(), &IBig::from(x.denominator().clone()));
            most = most.max((float(&a) - s).abs()).max((float(&b) - t).abs());
            far += (out > 6.0) as usize;
        }
    }
    assert!(most < 1e-12, "{most} off the floats'");
    println!("{far} points more than six sides off, {most} off the floats' at most");
}

/// ... and a coarse build of level 0 thirty levels down over six of those faces comes back
#[test]
fn a_coarse_level_0_builds_deep_over_faces_far_smaller_than_its_tiles() {
    let mut map: SubMap = sub_map(NAME);
    map.smooth.as_mut().unwrap().chart.vertex_fix = true;
    let map = &map;
    let chart = map.chart();
    let data = read("built_smooth_darb.json");
    let constants = constants(&data["constants"]);
    let style = &data["builds"][0];
    let of = Map {
        rule: map.rule,
        mesh: &map.mesh,
        chart: &chart,
        search: &map.search,
        faces: &map.faces,
        corner_edges: &map.corner_edges,
        overbuilt: float(&data["constants"]["overbuilt"]),
    };
    let (outlined, cores) =
        rule_motifs(map.rule, style["style"].as_str().unwrap(), float(&style["half_width"]), float(&style["outline"]))
            .unwrap();
    let drawing = Drawing::of(map.rule, &outlined, cores.as_ref());
    let at = BuildMap { levels: &of, twist: &map.bend, drawing: &drawing, constants: &constants };
    for face in [6, 11, 14, 22, 30, 1373] {
        let n = IBig::ONE << 30;
        let third = &n / IBig::from(3);
        let world = World::new(n, map.rho, face, third.clone(), third);
        let here = Here { text: "deep", world: &world, levels: 30 };
        let near = [1.6, 3.5, 1.75];
        let under = map.asked(|| below(&map.mesh, &chart, &map.search, &world, near, None)).unwrap();
        let ask = BuildAsk {
            d: 0,
            coarse: true,
            center: under.foot,
            reach: 88901.0,
            height: under.height,
            foot: under.foot,
            camera: near,
            outline_within: 108895741715.0,
            seen: None,
            held: None,
        };
        let store = Levels::default();
        let built = map.asked_ahead(|| build(&at, &store, &here, &under, &ask, 0.0));
        assert!(built.is_ok(), "over face {face}: {:?}", built.err());
    }
}

/// A give ahead let go between its splits (the host's builders: map.rs asked()) while another thread asks the same
/// trees a need at a time (the host's frame): the deep coarse build and the point below the drone come out to the
/// bit as one thread alone has them, given whole
#[test]
fn a_give_ahead_let_go_between_its_splits_answers_as_one_given_whole() {
    let map: SubMap = sub_map(NAME);
    let (made, supplier) = cold(&map.data);
    let below_alone = deep_below(&map, &made, &supplier, Giving::Whole);
    let (sizes_alone, _) = deep_build(&map, &made, &supplier, Giving::Whole);
    let (made, supplier) = cold(&map.data);
    let done = std::sync::atomic::AtomicBool::new(false);
    let (sizes, belows) = std::thread::scope(|s| {
        // (the frame's question asked as the build gives, and again till the build is done: the first asks for what
        // the build's give ahead hasn't reached, between its splits; the rest read the trees as the build fills them)
        let frame = s.spawn(|| {
            let mut found = Vec::new();
            while !done.load(std::sync::atomic::Ordering::Relaxed) || found.is_empty() {
                found.push(deep_below(&map, &made, &supplier, Giving::Apart));
            }
            found
        });
        let built = deep_build(&map, &made, &supplier, Giving::Steps);
        done.store(true, std::sync::atomic::Ordering::Relaxed);
        (built.0, frame.join().unwrap())
    });
    assert_eq!(sizes, sizes_alone, "the deep build's bars, given a split at a time beside the frame's questions");
    for (k, b) in belows.iter().enumerate() {
        assert_eq!(b, &below_alone, "the frame's point below, its {k}th asking");
    }
}

/// The drone's point below at world n 33 (the deep build's), asked of a chart as given
fn deep_below(map: &SubMap, made: &Smooth, supplier: &Turns<Supplier>, giving: Giving) -> String {
    let chart = Chart::Smooth(made);
    let (_, world) = World::from_text("33 2 248 59392d41 f2a164db", map.rho, 2, &map.mesh).unwrap();
    let foot = [1.5946531984955072, 3.507614880800247, 1.751859188079834];
    let found =
        asked_by(giving, made, supplier, &Cell::new(0), || below(&map.mesh, &chart, &map.search, &world, foot, None));
    format!("{:?}", found.map(|b| (b.face, b.base, b.d, b.base_offset, b.foot, b.height)))
}

/// The host's coarse build of level 0 at world n 33 (below), its needs given as asked: its bars' sizes, and the
/// asks the build itself made
fn deep_build(map: &SubMap, made: &Smooth, supplier: &Turns<Supplier>, giving: Giving) -> (Vec<u32>, usize) {
    let chart = Chart::Smooth(made);
    let data = read("built_smooth_darb.json");
    let constants = constants(&data["constants"]);
    let overbuilt = float(&data["constants"]["overbuilt"]);
    let style = &data["builds"][0];
    let of = Map {
        rule: map.rule,
        mesh: &map.mesh,
        chart: &chart,
        search: &map.search,
        faces: &map.faces,
        corner_edges: &map.corner_edges,
        overbuilt,
    };
    let (outlined, cores) =
        rule_motifs(map.rule, style["style"].as_str().unwrap(), float(&style["half_width"]), float(&style["outline"]))
            .unwrap();
    let drawing = Drawing::of(map.rule, &outlined, cores.as_ref());
    let at = BuildMap { levels: &of, twist: &map.bend, drawing: &drawing, constants: &constants };
    let store = Levels::default();
    let asks = Cell::new(0);
    // Level 0 at the start world: every face
    let start = "0 0 1e8 0 0";
    let (start_n, start_world) = World::from_text(start, map.rho, 2, &map.mesh).unwrap();
    let here = Here { text: start, world: &start_world, levels: start_n };
    let first = asked_by(giving, made, supplier, &asks, || store.tiles(&of, &here, 0, [0.0; 3], 150.0, 0.0)).unwrap();
    assert_eq!(first.level.tiles.len(), 1980, "level 0 at the start world");
    // Thirty-three levels down, the drone over face 584
    let text = "33 2 248 59392d41 f2a164db";
    let (levels_n, world) = World::from_text(text, map.rho, 2, &map.mesh).unwrap();
    let here = Here { text, world: &world, levels: levels_n };
    let bits = f64::from_bits;
    let ask = BuildAsk {
        d: 0,
        coarse: true,
        center: [1.5950079380760913, 3.559260900972972, 1.7781056012595526],
        reach: 88901.21371395898,
        height: 10.04157935886261,
        foot: [1.5946531984955072, 3.507614880800247, 1.751859188079834],
        camera: [1.7657552099015326, -1.0145443427584273, 10.715957670564118],
        outline_within: 108895741715.7565,
        seen: None,
        held: None,
    };
    let under = Below {
        face: 584,
        base: (IBig::from(1499145137u64), IBig::from(4062995968u64)),
        d: [bits(13925406266249284608), bits(4709990839041770496)],
        base_offset: [bits(13934656955065974235), bits(4722496500522678372), bits(4718154836360502656)],
        foot: [bits(4609860498723176448), bits(4615080865335083008), bits(4610568491559288832)],
        normal: Some([0.017022205076700728, -0.4529154241126744, 0.8913909709746689]),
        height: bits(4621842524687106514),
    };
    let kept = asked_by(giving, made, supplier, &asks, || {
        store.tiles(&of, &here, 0, ask.center, ask.reach * constants.box_corner, 0.0)
    })
    .unwrap();
    assert_eq!(kept.level.tiles.len(), 1980, "level 0 kept from the start world");
    drop(kept);
    let before = asks.get();
    let built = asked_by(giving, made, supplier, &asks, || build(&at, &store, &here, &under, &ask, 0.0));
    let (floor, record) = built.unwrap_or_else(|stop| panic!("the deep coarse build of level 0: {stop:?}"));
    assert!(record.coarse, "a coarse build's record");
    (floor.sizes.iter().map(|&s| s as u32).collect(), asks.get() - before)
}

/// How far the origin is from a triangle
fn off_triangle(t: [[f64; 3]; 3]) -> f64 {
    let sub = |a: [f64; 3], b: [f64; 3]| [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
    let dot = |a: [f64; 3], b: [f64; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
    let (ab, ac) = (sub(t[1], t[0]), sub(t[2], t[0]));
    // (the nearest point's two shares along the sides, by least squares, held to the triangle a few times over)
    let (mut s, mut u) = (1.0 / 3.0, 1.0 / 3.0);
    let (aa, bb, cc) = (dot(ab, ab), dot(ab, ac), dot(ac, ac));
    for _ in 0..200 {
        let p = [0, 1, 2].map(|k| t[0][k] + s * ab[k] + u * ac[k]);
        s = ((s - dot(p, ab) / aa.max(1e-300)).max(0.0)).min(1.0 - u);
        let p = [0, 1, 2].map(|k| t[0][k] + s * ab[k] + u * ac[k]);
        u = ((u - dot(p, ac) / cc.max(1e-300)).max(0.0)).min(1.0 - s);
        let _ = bb;
    }
    let p = [0, 1, 2].map(|k| t[0][k] + s * ab[k] + u * ac[k]);
    dot(p, p).sqrt()
}

/// The map's own surface about a camera 10 units over it, however deep the world (World::face_about() on the smooth
/// chart): it is there, and as near the camera as the chart's own. Its cells were left out by their corners, and a
/// smooth face's corners deep down are far under the cube its middle swells into: at 2^24 cells a face and deeper no
/// cell was left, on any face (the user's smooth maps had no plain floor from some 23 levels down, 7 December 2026).
/// So it is however far it reaches (a lens clip pushed out a thousand times): its cells past 2^34 to a face, none split
/// for the surface's curve, were millions of units wide and up to 210 off it, and seen through the ground that view cuts
/// (25 December 2026). The camera is over no corner of a cell, which are on the surface anyhow.
#[test]
fn a_smooth_maps_own_surface_about_the_camera_however_deep() {
    let map: SubMap = sub_map(NAME);
    let (made, supplier) = cold(&map.data);
    let chart = Chart::Smooth(&made);
    let asks = Cell::new(0);
    // A face on top of the torus (the highest along its axis, the mesh's z): the tube falls away either side of it,
    // so its corners all lie under its middle, and along z alone, which is what the cube's sides are tested along
    // (a face whose normal is between two axes has its corners either side of the cube on both, and was never left
    // out: the torus's rim, its inner side). The anchor well inside it, the camera 10 units out along the normal
    let positions: Vec<[f64; 3]> = floats(&map.data["positions"]).chunks_exact(3).map(|p| [p[0], p[1], p[2]]).collect();
    let rim = |f: &Value| {
        let corners: Vec<usize> = f.as_array().unwrap().iter().map(|v| v.as_u64().unwrap() as usize).collect();
        corners.iter().map(|&c| positions[c][2]).sum::<f64>() / corners.len() as f64
    };
    let faces = map.data["faces"].as_array().unwrap();
    let face = (0..faces.len()).max_by(|&a, &b| rim(&faces[a]).total_cmp(&rim(&faces[b]))).unwrap();
    let normal = asked(&made, &supplier, &asks, || chart.normal(face, 5.0 / 13.0, 5.0 / 13.0)).unwrap();
    let camera = normal.map(|x| 10.0 * x);
    let near = [10u32, 20, 24, 28, 33, 36, 45].map(|levels| (levels, 1e5));
    let far = [28u32, 33, 34, 35, 37, 40, 45, 55].map(|levels| (levels, 1.6e8));
    for (levels, reach) in near.into_iter().chain(far) {
        let n = IBig::from(2).pow(levels as usize);
        let inside = &n * IBig::from(5) / IBig::from(13);
        let world = World::new(n, map.rho, face, inside.clone(), inside);
        let started = std::time::Instant::now();
        let mut nearest = f64::INFINITY;
        let mut count = 0;
        for f in 0..map.mesh.len() {
            let cells =
                asked(&made, &supplier, &asks, || world.face_about(&chart, f, map.mesh.sides(f), camera, reach, 2))
                    .unwrap();
            count += cells.len();
            for cell in &cells {
                for k in 1..cell.len() - 1 {
                    nearest = nearest.min(off_triangle([cell[0], cell[k], cell[k + 1]]));
                }
            }
        }
        let took = started.elapsed().as_secs_f64();
        println!(
            "{levels} levels down, out to {reach:e}: {count} cells, the nearest {nearest:.4} units from the camera, {took:.2} s"
        );
        assert!(count > 0, "{levels} levels down, out to {reach:e}: no surface");
        assert!(
            (nearest - 10.0).abs() < 0.2,
            "{levels} levels down, out to {reach:e}: the surface {nearest} units from a camera 10 over it"
        );
    }
}
