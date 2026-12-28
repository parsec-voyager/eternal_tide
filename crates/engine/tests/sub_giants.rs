//! sub_giants.json: a substitution map's giant frames levels built for a camera (sub_giants::build) against the
//! add-on's Python (parts_substitution's add_levels_job(), levels_pieces() and parts.exact_build()), on the arguments
//! of window builds recorded in flight on whole maps (a Penrose plane and sphere, a Darb-i Imam torus), deep worlds and
//! shallow, a window split at cubes round the camera or not, the drone at its recorded height and a thousandth,
//! billionth and tenth-billionth of it (for float64 to be enough for all the pieces, some, and none:
//! record_engine_sub_giants.py, see spec/vectors.md).
//!
//! The kept levels the windows are cut from are the engine's own (cut by [`Levels::kept_levels`] from the faces down).
//! Exactly: how many pieces reach each window and how many of those float64 is enough for, how many faces and corners
//! each level has, and the faces' sizes (hashed in order). Within the tolerances below: the corners (summed, and a
//! sample of faces one by one).
//!
//! Tolerances. The faces' corners are map units from the camera, a window across or less, and come out of the same
//! kernels the Python runs (the core's: held to the Python's own by pieces.json); the pieces they are given are the
//! Python's to the bit (sub_pieces.rs holds that). They agree to rounding: the worst of the 384 sampled corners is 2.4e-16
//! of its level's window (a last bit of a float64 as big as the window), from the exact way's rounding of the camera's
//! offset (rounded once from numbers of hundreds of digits) and numpy's order of summation. The tolerances leave room for
//! another platform's: the sums to a trillionth of the sum of absolute values, each sampled corner to a trillionth of its
//! level's window.
//!
//! sub_giants_smooth.json: the same on the smooth monkey (a Penrose map on a subdivision surface: its chart made from the
//! mesh by the supplier, each call made again whole at a `Stop::Need`): the 10 window builds recorded in flight (worlds
//! n 15 to 99) and three of them with the drone smaller over the surface, held by the same checks and tolerances: every
//! count and size exactly, the corners within 1.8e-15 of their level's window at worst (the pieces' places, which come
//! from the supplier's chart here and the add-on's there, are the same to the last bit or two: sub_pieces.rs).

mod common;
#[path = "common/sub_map.rs"]
mod sub_map;

use eternal_return_engine::below::{Below, World, below};
use eternal_return_engine::levels::{Here, Levels, Map};
use eternal_return_engine::mesh_giants::GiantShape;
use eternal_return_engine::solids::Piece;
use eternal_return_engine::sub_giants::{self, Ask};
use serde_json::Value;
use std::collections::BTreeMap;
use std::sync::atomic::{AtomicBool, Ordering};
use sub_map::{SubMap, big, float, floats, hash_words, lattice_of, point, read, sub_map};

/// Each sum to this share of the sum of absolute values
const SUM_SHARE: f64 = 1e-12;
/// Each sampled corner to this share of its level's window
const CORNER_SHARE: f64 = 1e-12;

/// The pieces as the map's settings give them (parts.py's "pieces")
fn pieces(v: &Value) -> Vec<Piece> {
    v.as_array()
        .unwrap()
        .iter()
        .map(|p| {
            let axes = p.get("axes").and_then(|a| a.as_str()).unwrap_or("xy");
            let axis = |c: char| "xyz".find(c).unwrap();
            Piece {
                kind: usize::from(p.get("on").and_then(|o| o.as_str()) == Some("edge")),
                a: axis(axes.chars().next().unwrap()),
                b: axis(axes.chars().nth(1).unwrap()),
                polygon: p["polygon"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|c| [c[0].as_f64().unwrap(), c[1].as_f64().unwrap()])
                    .collect(),
                low: p.get("low").and_then(|x| x.as_f64()).unwrap_or(0.0),
                high: p.get("high").and_then(|x| x.as_f64()).unwrap_or(1.0),
                open: p
                    .get("open")
                    .and_then(|o| o.as_array())
                    .map(|o| o.iter().map(|x| x.as_str().unwrap().to_string()).collect())
                    .unwrap_or_default(),
            }
        })
        .collect()
}

#[test]
fn the_giant_levels_are_pythons_in_floats_and_exact_split_or_not() {
    let c = replay("sub_giants.json");
    assert!(
        c.with_faces >= 20 && c.split >= 5 && c.mixed >= 1 && c.all_exact >= 5 && c.all_float >= 10,
        "{} levels with faces, {} split, {} mixed, {} all exact, {} all float",
        c.with_faces,
        c.split,
        c.mixed,
        c.all_exact,
        c.all_float
    );
}

#[test]
fn the_giant_levels_on_a_smooth_chart_are_pythons_in_floats_and_exact_split_or_not() {
    let c = replay("sub_giants_smooth.json");
    assert!(
        c.with_faces >= 12 && c.split >= 3 && c.mixed >= 1 && c.all_exact >= 3 && c.all_float >= 8,
        "{} levels with faces, {} split, {} mixed, {} all exact, {} all float",
        c.with_faces,
        c.split,
        c.mixed,
        c.all_exact,
        c.all_float
    );
}

/// sub_giants_smooth_darb.json: the same on the smooth Darb torus (Loop's chart on triangles, tiles cut to the faces: window
/// builds of a flight with the build processes on, n 15 to 240)
#[test]
fn the_giant_levels_on_the_smooth_darb_torus_are_pythons_in_floats_and_exact_split_or_not() {
    let c = replay("sub_giants_smooth_darb.json");
    // (a few hundred faces reach each window of a level that has any: none is split between float64 and exact, as the monkey's are)
    assert!(
        c.with_faces >= 5,
        "{} levels with faces, {} split, {} mixed, {} all exact, {} all float",
        c.with_faces,
        c.split,
        c.mixed,
        c.all_exact,
        c.all_float
    );
}

/// The smooth monkey's giant levels deep down: a window build of its fastest dive (the Mac battery's, 32 drone heights a
/// second) at its 340th loop, levels 456 and 462 in a world 340 levels down. Their pieces' corners are exact points of a
/// smooth patch, whose coefficients are several times as long as a flat chart's: with sqrt 5 taken to a flat chart's bits
/// the camera's offset from a piece came out 10^245 map units off and the build failed on a number that isn't one
/// (21 December 2026). Built: pieces worked out exactly reach each window, and their faces are numbers.
#[test]
fn a_smooth_charts_giant_levels_deep_down_are_built_round_the_camera() {
    let data = read("sub_giants_smooth.json");
    let map = sub_map("monkey_penrose");
    let giant = GiantShape::of(&pieces(&data["maps"]["monkey_penrose"]["pieces"]));
    let chart = map.chart();
    let text = "340 2 336 423dad5a2aa2852f82c9bc24f66ab985eb6fcc2ea79d4fd1d2f693929cd41e1295cde971e34a7b1d85aa \
                7f6948265b57af350ba303f9ed339a53537e496e346aef773ea41d13e2bb18fe264a201565e05075c39f0";
    let (levels_n, world) = World::from_text(text, map.rho, 2, &map.mesh).unwrap();
    assert_eq!(levels_n, 340);
    let here = Here { text, world: &world, levels: levels_n };
    let of = Map {
        rule: map.rule,
        mesh: &map.mesh,
        chart: &chart,
        search: &map.search,
        faces: &map.faces,
        corner_edges: &map.corner_edges,
        overbuilt: float(&data["overbuilt"]),
    };
    let lattice = lattice_of(&map);
    let camera = [-0.34674907287429857, -1.4675841250712698, -1.6341529762248035];
    let windows = [(456, 104682.55366277928, 8800269.437566081), (462, 104682.55366277928, 490422.2072483349)];
    let ask = Ask { windows: &windows, camera, h: 2.1566070040804592, view: 26170.63841569482 };
    let under = map.asked(|| below(&map.mesh, &chart, &map.search, &world, camera, None)).unwrap();
    let made = map.asked(|| sub_giants::build(&of, &lattice, &Levels::default(), &here, &under, &giant, &ask)).unwrap();
    let counts: Vec<_> = made
        .iter()
        .map(|g| (g.level.level, g.reaching, g.floats, g.level.faces.as_ref().map_or(0, |f| f.1.len())))
        .collect();
    println!("level, pieces reaching, of them in floats, faces: {counts:?}");
    assert!(
        made.iter().any(|g| g.reaching > g.floats && g.level.faces.is_some()),
        "no level with faces worked out exactly: {counts:?}"
    );
    for got in &made {
        let Some((corners, _, _)) = &got.level.faces else { continue };
        assert!(corners.iter().all(|x| x.is_finite()), "level {}: a corner that isn't a number", got.level.level);
    }
}

/// A kept level much wider than a window asked of it is cut down to the window for the build (sub_giants' trimmed()): the
/// levels come out as from one kept for that window alone. Here a window half a cell across, a far-off level's by the
/// drone: cut to its reach with no tiles round it, a beam ending on a corner outside had only some of that corner's
/// tiles, and came out up to a third too wide or narrow (22 December 2026).
#[test]
fn a_kept_level_cut_down_to_a_window_builds_what_one_kept_for_it_does() {
    let data = read("sub_giants.json");
    let mut seen = std::collections::BTreeSet::new();
    let mut with_faces = 0;
    for case in data["cases"].as_array().unwrap() {
        let name = case["map"].as_str().unwrap();
        let (level, size) = (case["windows"][0][0].as_i64().unwrap(), float(&case["windows"][0][2]));
        // (a level of a map once: a build's a second or more unoptimized)
        if !seen.insert((name, level)) {
            continue;
        }
        let map = sub_map(name);
        let giant = GiantShape::of(&pieces(&data["maps"][name]["pieces"]));
        let chart = map.chart();
        let text = data["worlds"][case["world"].as_u64().unwrap() as usize].as_str().unwrap();
        let (levels, world) = World::from_text(text, map.rho, 2, &map.mesh).unwrap();
        let here = Here { text, world: &world, levels };
        let of = Map {
            rule: map.rule,
            mesh: &map.mesh,
            chart: &chart,
            search: &map.search,
            faces: &map.faces,
            corner_edges: &map.corner_edges,
            overbuilt: float(&data["overbuilt"]),
        };
        let lattice = lattice_of(&map);
        let (camera, h) = (point(&case["camera"]), float(&case["h"]));
        let under = map.asked(|| below(&map.mesh, &chart, &map.search, &world, camera, None)).unwrap();
        let foot = under.foot.map(|x| x * world.rho);
        let window = 0.5 * size;
        // The level's faces in the window, from levels kept for one so many times as wide
        let built = |wider: f64| {
            let store = Levels::default();
            let need = |_: i64| wider * window;
            map.asked(|| store.kept_levels(&of, &here, &under, level, foot, &need, None)).unwrap();
            let tiles = store.level(&of, &here, level).unwrap().map_or(0, |kept| kept.tiles.len());
            let ask = Ask { windows: &[(level, window, size)], camera, h, view: window };
            let made = map.asked(|| sub_giants::build(&of, &lattice, &store, &here, &under, &giant, &ask)).unwrap();
            let faces = made[0].level.faces.as_ref();
            (tiles, faces.map_or((0, 0.0), |(c, s, _)| (s.len(), c.iter().map(|x| x.abs()).sum::<f64>())))
        };
        let (few, alone) = built(1.0);
        let (many, after) = built(72.0);
        println!("{name}, level {level} of {levels}: {few} tiles kept {alone:?}, {many} {after:?}");
        assert_eq!(alone.0, after.0, "{name}, level {level}: how many faces");
        assert!((alone.1 - after.1).abs() <= 1e-9 * alone.1, "{name}, level {level}: {} for {}", after.1, alone.1);
        with_faces += (many > 5000 && alone.0 > 0) as usize;
    }
    assert!(with_faces >= 3, "{with_faces} levels cut down that have faces");
}

/// A window is a cube, and a kept level is round: one kept for the window alone, as levels come to be when the drone has
/// moved on in them, had no tiles at the cube's corners nor round the corners the last beams end on. Up to 1 in 40 of a
/// level's beams and posts were missing there, and others too wide (24 December 2026). Built from levels kept for a part
/// of the windows, all of them, and four cells more, a level is the same.
#[test]
fn a_level_kept_for_little_more_than_its_window_builds_what_a_wide_one_does() {
    let mut builds = 0;
    for file in ["sub_giants.json", "sub_giants_smooth.json"] {
        let data = read(file);
        let mut seen = std::collections::BTreeSet::new();
        for case in data["cases"].as_array().unwrap() {
            let name = case["map"].as_str().unwrap();
            if !seen.insert((name, case["levels"].as_i64().unwrap())) {
                continue;
            }
            let map = sub_map(name);
            let giant = GiantShape::of(&pieces(&data["maps"][name]["pieces"]));
            let chart = map.chart();
            let text = data["worlds"][case["world"].as_u64().unwrap() as usize].as_str().unwrap();
            let (levels, world) = World::from_text(text, map.rho, 2, &map.mesh).unwrap();
            let here = Here { text, world: &world, levels };
            let of = Map {
                rule: map.rule,
                mesh: &map.mesh,
                chart: &chart,
                search: &map.search,
                faces: &map.faces,
                corner_edges: &map.corner_edges,
                overbuilt: float(&data["overbuilt"]),
            };
            let lattice = lattice_of(&map);
            let (camera, h, view) = (point(&case["camera"]), float(&case["h"]), float(&case["view"]));
            // (a map's first levels lie over many faces, some with far bigger tiles than where the drone is)
            let windows: Vec<_> = windows_of(case).into_iter().filter(|w| w.0 > 2).collect();
            let Some(finest) = windows.iter().map(|w| w.0).max() else { continue };
            let under = map.asked(|| below(&map.mesh, &chart, &map.search, &world, camera, None)).unwrap();
            let foot = under.foot.map(|x| x * world.rho);
            let built = |part: f64, cells: f64| -> Vec<(usize, usize, f64)> {
                let store = Levels::default();
                let fine = |d: i64| windows.iter().filter(move |w| w.0 >= d);
                let need = |d: i64| fine(d).map(|w| part * w.1 + cells * w.2).fold(part * view, f64::max);
                map.asked(|| store.kept_levels(&of, &here, &under, finest, foot, &need, None)).unwrap();
                let ask = Ask { windows: &windows, camera, h, view };
                let made = map.asked(|| sub_giants::build(&of, &lattice, &store, &here, &under, &giant, &ask)).unwrap();
                let sum = |corners: &[f64]| corners.iter().map(|x| x.abs()).sum::<f64>();
                made.iter()
                    .map(|g| {
                        // (the pieces with a face in it: one leaning over is worked out from further off, and may be off
                        // the narrower level's edge)
                        g.level.faces.as_ref().map_or((0, 0, 0.0), |(corners, sizes, of)| {
                            let pieces: std::collections::BTreeSet<_> = of.iter().collect();
                            (pieces.len(), sizes.len(), sum(corners))
                        })
                    })
                    .collect()
            };
            let wide = built(1.0, 4.0);
            for part in [0.15, 0.35, 0.55, 0.7, 0.9] {
                for ((got, wide), window) in built(part, 0.0).iter().zip(&wide).zip(&windows) {
                    builds += 1;
                    let what =
                        format!("{name}, {levels} levels down, level {}, kept for {part} of its window", window.0);
                    assert_eq!(
                        (got.0, got.1),
                        (wide.0, wide.1),
                        "{what}: how many pieces have a face in it, its faces"
                    );
                    assert!((got.2 - wide.2).abs() <= 1e-9 * wide.2, "{what}: {} for {}", got.2, wide.2);
                }
            }
        }
    }
    assert!(builds >= 100, "{builds} builds");
}

/// The levels a build made sure of are the ones it lays its pieces out on, whatever becomes of the kept ones meanwhile:
/// here another thread lets each go and has a far narrower one cut in its place, over and over, as the tick and a floor's
/// build may once a build. Looked up again after it was made sure of, a level was that narrower one, and the far-off
/// beams it carries were missing till the drone had moved a view's length (after 8 of 35 jumps deep down the Penrose
/// sphere, 23 December 2026).
#[test]
fn a_build_keeps_its_levels_when_another_thread_cuts_them_narrower() {
    let data = read("sub_giants.json");
    let mut seen = std::collections::BTreeSet::new();
    let mut with_faces = 0;
    for case in data["cases"].as_array().unwrap() {
        let name = case["map"].as_str().unwrap();
        // (a depth of a map once, builds of several levels)
        if case["windows"].as_array().unwrap().len() < 2 || !seen.insert((name, case["levels"].as_i64().unwrap())) {
            continue;
        }
        let map = sub_map(name);
        let giant = GiantShape::of(&pieces(&data["maps"][name]["pieces"]));
        let chart = map.chart();
        let text = data["worlds"][case["world"].as_u64().unwrap() as usize].as_str().unwrap();
        let (levels, world) = World::from_text(text, map.rho, 2, &map.mesh).unwrap();
        let here = Here { text, world: &world, levels };
        let of = Map {
            rule: map.rule,
            mesh: &map.mesh,
            chart: &chart,
            search: &map.search,
            faces: &map.faces,
            corner_edges: &map.corner_edges,
            overbuilt: float(&data["overbuilt"]),
        };
        let lattice = lattice_of(&map);
        let (camera, h, view) = (point(&case["camera"]), float(&case["h"]), float(&case["view"]));
        let windows = windows_of(case);
        let under = map.asked(|| below(&map.mesh, &chart, &map.search, &world, camera, None)).unwrap();
        let foot = under.foot.map(|x| x * world.rho);
        let built = |store: &Levels| -> Vec<(i64, usize, usize, f64)> {
            let ask = Ask { windows: &windows, camera, h, view };
            let made = map.asked(|| sub_giants::build(&of, &lattice, store, &here, &under, &giant, &ask)).unwrap();
            let sum = |corners: &[f64]| corners.iter().map(|x| x.abs()).sum::<f64>();
            made.iter()
                .map(|g| {
                    let (faces, sum) = g.level.faces.as_ref().map_or((0, 0.0), |(c, s, _)| (s.len(), sum(c)));
                    (g.level.level, g.reaching, faces, sum)
                })
                .collect()
        };
        let alone = built(&Levels::default());
        let (store, done) = (Levels::default(), AtomicBool::new(false));
        let (beside, cuts) = std::thread::scope(|scope| {
            let narrower = scope.spawn(|| {
                let mut cuts = 0;
                while !done.load(Ordering::Relaxed) {
                    for &(d, window, _) in windows.iter().rev() {
                        store.let_go(d - 1);
                        map.asked(|| store.tiles(&of, &here, d, foot, 1e-3 * window, 0.0)).unwrap();
                        cuts += 1;
                    }
                }
                cuts
            });
            let beside = built(&store);
            done.store(true, Ordering::Relaxed);
            (beside, narrower.join().unwrap())
        });
        println!(
            "{name}, {levels} levels down: (level, pieces reaching, faces, sum) {alone:?}, {cuts} narrower cuts beside it"
        );
        with_faces += alone.iter().filter(|level| level.2 > 0).count();
        for (alone, beside) in alone.iter().zip(&beside) {
            let what = format!("{name}, {levels} levels down, level {}", alone.0);
            assert_eq!((alone.1, alone.2), (beside.1, beside.2), "{what}: how many pieces reach its window, its faces");
            assert!((alone.3 - beside.3).abs() <= 1e-9 * alone.3, "{what}: {} for {}", beside.3, alone.3);
        }
    }
    assert!(with_faces >= 10, "{with_faces} levels with faces");
}

/// Every level of a build has all the pieces that reach its window, as when it's asked for alone: a level is cut from the
/// one above it, and those between the levels drawn were kept only as wide as the narrowest window of the build, so one
/// with a wider window came out short of far-off beams at its rim (at worst 38 of 85, on the smooth monkey; the add-on's
/// Python too, so its recorded answers are short there: [`SHORT`]).
#[test]
fn a_level_of_a_build_has_the_pieces_it_has_when_asked_for_alone() {
    let (mut held, mut short) = (0, 0);
    for file in ["sub_giants.json", "sub_giants_smooth.json", "sub_giants_smooth_darb.json"] {
        let data = read(file);
        let mut maps: BTreeMap<String, SubMap> = BTreeMap::new();
        for (number, case) in data["cases"].as_array().unwrap().iter().enumerate() {
            let windows = windows_of(case);
            if windows.len() < 2 {
                continue;
            }
            let name = case["map"].as_str().unwrap();
            let map = maps.entry(name.to_owned()).or_insert_with(|| sub_map(name));
            let giant = GiantShape::of(&pieces(&data["maps"][name]["pieces"]));
            let chart = map.chart();
            let text = data["worlds"][case["world"].as_u64().unwrap() as usize].as_str().unwrap();
            let (levels, world) = World::from_text(text, map.rho, 2, &map.mesh).unwrap();
            let here = Here { text, world: &world, levels };
            let of = Map {
                rule: map.rule,
                mesh: &map.mesh,
                chart: &chart,
                search: &map.search,
                faces: &map.faces,
                corner_edges: &map.corner_edges,
                overbuilt: float(&data["overbuilt"]),
            };
            let lattice = lattice_of(map);
            let (camera, h, view) = (point(&case["camera"]), float(&case["h"]), float(&case["view"]));
            let under = map.asked(|| below(&map.mesh, &chart, &map.search, &world, camera, None)).unwrap();
            let built = |windows: &[(i64, f64, f64)]| -> Vec<(usize, usize)> {
                let (store, ask) = (Levels::default(), Ask { windows, camera, h, view });
                let made = map.asked(|| sub_giants::build(&of, &lattice, &store, &here, &under, &giant, &ask)).unwrap();
                made.iter()
                    .map(|g| (g.reaching, g.level.faces.as_ref().map_or(0, |(_, sizes, _)| sizes.len())))
                    .collect()
            };
            for (window, together) in windows.iter().zip(built(&windows)) {
                let alone = built(&[*window])[0];
                assert_eq!(together, alone, "{file}, case {number} ({name}), level {}: pieces, faces", window.0);
                held += 1;
                if let Some(&(.., recorded)) = SHORT.iter().find(|s| (s.0, s.1, s.2) == (file, number, window.0)) {
                    assert!(alone.0 >= recorded, "{file}, case {number}, level {}: {} pieces", window.0, alone.0);
                    short += 1;
                }
            }
        }
    }
    println!("{held} levels");
    assert!(held >= 39 && short == SHORT.len(), "{held} levels, {short} of them short in the Python's");
}

/// The levels the add-on's Python cut short (file, case, level, how many pieces reached the window there): held by
/// a_level_of_a_build_has_the_pieces_it_has_when_asked_for_alone(), and to its answers only as far as they go (the last
/// had them all, but a beam's end at a corner of missing tiles, with fewer faces)
const SHORT: [(&str, usize, i64, usize); 7] = [
    ("sub_giants.json", 2, 1038, 53),
    ("sub_giants.json", 19, 1038, 53),
    ("sub_giants_smooth.json", 7, 96, 54),
    ("sub_giants_smooth.json", 8, 42, 38),
    ("sub_giants_smooth.json", 12, 42, 38),
    ("sub_giants_smooth.json", 9, 0, 98),
    ("sub_giants_smooth.json", 9, 2, 759),
];

/// The windows a recorded build was asked: (level, window, its cells' size)
fn windows_of(case: &Value) -> Vec<(i64, f64, f64)> {
    let windows = case["windows"].as_array().unwrap();
    windows.iter().map(|w| (w[0].as_i64().unwrap(), float(&w[1]), float(&w[2]))).collect()
}

struct Counted {
    with_faces: usize,
    split: usize,
    mixed: usize,
    all_exact: usize,
    all_float: usize,
}

/// A file of window builds, each against the Python's levels
fn replay(file: &str) -> Counted {
    let data = read(file);
    let texts: Vec<&str> = data["worlds"].as_array().unwrap().iter().map(|t| t.as_str().unwrap()).collect();
    let overbuilt = float(&data["overbuilt"]);
    assert_eq!(
        sub_giants::EXACT_SHARE,
        float(&data["exact_share"]),
        "the share of the drone's height float64 may be off by"
    );
    let mut maps: BTreeMap<String, SubMap> = BTreeMap::new();
    let (mut with_faces, mut faces_made, mut split, mut mixed, mut all_exact, mut all_float, mut sampled) =
        (0, 0, 0, 0, 0, 0, 0);
    let mut worst = 0.0f64;
    for (number, case) in data["cases"].as_array().unwrap().iter().enumerate() {
        let name = case["map"].as_str().unwrap();
        let what = format!("case {number} ({name}, {})", case["from"].as_str().unwrap());
        let map = maps.entry(name.to_owned()).or_insert_with(|| sub_map(name));
        let spec = &data["maps"][name];
        let mut giant = GiantShape::of(&pieces(&spec["pieces"]));
        giant.shape.as_recorded = true;
        let chart = map.chart();
        let text = texts[case["world"].as_u64().unwrap() as usize];
        let (levels_n, world) = World::from_text(text, map.rho, 2, &map.mesh).unwrap();
        assert_eq!(levels_n, case["levels"].as_i64().unwrap(), "{what}: the world's levels");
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
        let lattice = lattice_of(map);
        let camera = point(&case["camera"]);
        let (h, view) = (float(&case["h"]), float(&case["view"]));
        let windows = windows_of(case);
        // The point below the camera: the engine finds the Python's
        let found = map.asked(|| below(&map.mesh, &chart, &map.search, &world, camera, None)).unwrap();
        let b = &case["below"];
        let under = Below {
            face: b["face"].as_u64().unwrap() as usize,
            base: (big(&b["base"][0]), big(&b["base"][1])),
            d: floats(&b["d"]).try_into().unwrap(),
            base_offset: point(&b["base_offset"]),
            foot: point(&b["foot"]),
            normal: None,
            height: float(&b["height"]),
        };
        assert_eq!((found.face, &found.base), (under.face, &under.base), "{what}: the point below");
        let store = Levels::default();
        let ask = Ask { windows: &windows, camera, h, view };
        let made = map.asked(|| sub_giants::build(&of, &lattice, &store, &here, &under, &giant, &ask)).unwrap();
        let answers = case["answers"].as_array().unwrap();
        assert_eq!(made.len(), answers.len(), "{what}: how many levels");
        for (got, wanted) in made.iter().zip(answers) {
            let level = wanted["level"].as_i64().unwrap();
            let what = format!("{what}, level {level}");
            assert_eq!(got.level.level, level, "{what}");
            assert_eq!(got.level.reach, float(&wanted["window"]), "{what}: its window");
            assert_eq!(got.level.size, float(&wanted["size"]), "{what}: its cells' size");
            // (where the Python was short, the engine has more, and the same where the Python had every tile)
            let short = SHORT.iter().any(|s| (s.0, s.1, s.2) == (file, number, level));
            if short {
                assert!(
                    got.reaching as u64 >= wanted["reaching"].as_u64().unwrap(),
                    "{what}: fewer pieces than it had"
                );
            }
            let counted = [got.reaching as u64, got.floats as u64];
            let theirs = [&wanted["reaching"], &wanted["floats"]].map(|n| n.as_u64().unwrap());
            assert!(short || counted == theirs, "{what}: pieces reaching the window, float64 enough: {counted:?}");
            match (&got.level.faces, wanted.get("faces")) {
                (None, None) => {}
                (Some((corners, sizes, _)), Some(w)) if short => {
                    assert!(sizes.len() as u64 > w["count"].as_u64().unwrap(), "{what}: no more faces than it had");
                    let mut mine = Vec::with_capacity(sizes.len());
                    let mut at = 0;
                    for &size in sizes {
                        mine.push(&corners[3 * at..3 * (at + size as usize)]);
                        at += size as usize;
                    }
                    // (a beam's end at a corner some of whose tiles were missing came out up to 7% of a cell off there)
                    let same = |face: &&Value| {
                        let face = floats(face);
                        let near = |(x, y): (&f64, &f64)| (x - y).abs() <= CORNER_SHARE * got.level.reach;
                        mine.iter().any(|m| m.len() == face.len() && m.iter().zip(&face).all(near))
                    };
                    let sample = w["sample"].as_array().unwrap();
                    let found = sample.iter().filter(same).count();
                    assert!(3 * found >= sample.len(), "{what}: {found} of the {} faces sampled", sample.len());
                    sampled += found;
                    faces_made += sizes.len();
                    with_faces += 1;
                    split += (view < got.level.reach) as usize;
                }
                (Some((corners, sizes, index)), Some(w)) => {
                    assert_eq!(sizes.len() as u64, w["count"].as_u64().unwrap(), "{what}: how many faces");
                    assert_eq!(corners.len() as u64, 3 * w["corners"].as_u64().unwrap(), "{what}: how many corners");
                    assert_eq!(index.len(), sizes.len(), "{what}: the piece each face is of");
                    assert_eq!(
                        hash_words(&sizes.iter().map(|&s| s as u64).collect::<Vec<_>>()),
                        w["sizes_hash"].as_u64().unwrap(),
                        "{what}: the faces' sizes"
                    );
                    let (sum, abs) = (floats(&w["sum"]), floats(&w["sum_abs"]));
                    let mut got_sum = [0.0f64; 3];
                    corners.chunks_exact(3).for_each(|c| (0..3).for_each(|k| got_sum[k] += c[k]));
                    for k in 0..3 {
                        assert!(
                            (got_sum[k] - sum[k]).abs() <= SUM_SHARE * abs[k],
                            "{what}: the corners' sum, axis {k}: {} for {}",
                            got_sum[k],
                            sum[k]
                        );
                    }
                    let starts: Vec<usize> = sizes
                        .iter()
                        .scan(0usize, |at, &s| {
                            let from = *at;
                            *at += s as usize;
                            Some(from)
                        })
                        .collect();
                    for (r, row) in w["rows"].as_array().unwrap().iter().enumerate() {
                        let at = row.as_u64().unwrap() as usize;
                        let wanted_corners = floats(&w["sample"][r]);
                        let mine = &corners[3 * starts[at]..3 * (starts[at] + sizes[at] as usize)];
                        assert_eq!(mine.len(), wanted_corners.len(), "{what}: face {at}'s corners");
                        for (x, y) in mine.iter().zip(&wanted_corners) {
                            let off = (x - y).abs() / got.level.reach;
                            worst = worst.max(off);
                            assert!(
                                off <= CORNER_SHARE,
                                "{what}: face {at}'s corner: {x} for {y} (window {})",
                                got.level.reach
                            );
                        }
                        sampled += 1;
                    }
                    faces_made += sizes.len();
                    with_faces += 1;
                    split += (view < got.level.reach) as usize;
                }
                (got, wanted) => panic!("{what}: faces {} for {}", got.is_some(), wanted.is_some()),
            }
            if got.reaching > 0 {
                mixed += (got.floats > 0 && got.floats < got.reaching) as usize;
                all_exact += (got.floats == 0) as usize;
                all_float += (got.floats == got.reaching) as usize;
            }
        }
    }
    println!("{with_faces} levels with faces, {faces_made} faces, {sampled} sampled, worst {worst:e}");
    Counted { with_faces, split, mixed, all_exact, all_float }
}
