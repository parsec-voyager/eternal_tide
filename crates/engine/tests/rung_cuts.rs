//! The floor's two ways of cutting a level's rung from its parent agree (sub_patches.rs takes the quicker: cut_rung()
//! from scratch, or by the parent's children placed as the cuts need them, sub_ground::Children, kept from cut to cut
//! and rebased across loops): the same tiles, window, middle and faces, to the bit. And a level's tiles are the same tiles
//! (Kept::identity()) after it's re-rooted or rebased into another world, which is how a rung kept across a loop is
//! known for the same one. The code review's test gap (16 December 2026): each was checked only in place, in flight.

mod common;
#[path = "common/sub_map.rs"]
mod sub_map;

use eternal_return_engine::below::{World, below};
use eternal_return_engine::chart::Chart;
use eternal_return_engine::keep::FLOAT_N;
use eternal_return_engine::kept::In;
use eternal_return_engine::levels::{Here, Levels, Map};
use eternal_return_engine::sub_ground::{self, Children, ROOT_NEAR, Rung};
use std::sync::Arc;
use sub_map::{SubMap, float, level_hash, point, read, sub_map};

/// The host's slack on a rung's window (sub_patches.rs's RUNG_SLACK is in the host; any window will do here)
const WINDOW_SLACK: f64 = 1.5;

fn map_of<'a>(map: &'a SubMap, chart: &'a Chart<'a>) -> Map<'a> {
    Map { rule: map.rule, mesh: &map.mesh, chart, search: &map.search, faces: &map.faces, corner_edges: &map.corner_edges, overbuilt: 4.0 }
}

/// A rung's level and faces as numbers to hold another's to: its tiles in order, window and middle to the bit, and
/// each face's number, rows and place
fn summary(rung: &Rung) -> (u64, u64, [u64; 3], Vec<(i64, Vec<usize>, [u64; 3])>) {
    let level = &rung.level;
    let faces = rung.faces.iter().map(|face| (face.face, face.rows.clone(), face.place.map(f64::to_bits))).collect();
    (level_hash(level, true), level.window.to_bits(), level.center.map(f64::to_bits), faces)
}

#[test]
fn the_two_rung_cuts_are_the_same_rung() {
    let runs = read("levels.json");
    let (mut cuts, mut tiles, mut empty, mut short) = (0, 0, 0, 0);
    let (mut placed_first, mut placed_moved, mut all) = (0, 0, 0);
    let (mut next_cuts, mut rings_carried) = (0, 0);
    for name in ["sphere_penrose", "darb_torus"] {
        let map = sub_map(name);
        let chart = Chart::Flat(&map.chart);
        let of = map_of(&map, &chart);
        for run in runs["runs"].as_array().unwrap().iter().filter(|run| run["map"] == name) {
            let texts_of: Vec<&str> = run["worlds"].as_array().unwrap().iter().map(|t| t.as_str().unwrap()).collect();
            let worlds_of: Vec<(i64, World)> = texts_of.iter().map(|text| World::from_text(text, map.rho, 2, &map.mesh).unwrap()).collect();
            for text in texts_of.iter().copied() {
                let (levels, world) = World::from_text(text, map.rho, 2, &map.mesh).unwrap();
                // (the host cuts from placed children only in a world shallow enough to place them as floats)
                if levels >= FLOAT_N {
                    continue;
                }
                let here = Here { text, world: &world, levels };
                for ask in run["ops"].as_array().unwrap().iter().filter(|op| op["op"] == "tiles" && op["d"].as_i64().unwrap() >= 1) {
                    let (d, foot, window) = (ask["d"].as_i64().unwrap(), point(&ask["center"]), float(&ask["window"]));
                    let what = format!("{name}, world {text:.12}…, level {d}");
                    let below = below(&map.mesh, &chart, &map.search, &world, foot, None).unwrap();
                    // Its parent as the floor gets it: the kept levels' (Levels::kept_levels(), then kept())
                    let store = Levels::default();
                    let need = WINDOW_SLACK * window + 2.0 * map.rule.radii.iter().fold(0.0f64, |a, &b| a.max(b)) * map.rho;
                    store.kept_levels(&of, &here, &below, d - 1, foot, &|_| need, Some(d - 1)).unwrap();
                    // (a parent capped at MAX_TILES short of the need isn't kept for it: the floor cuts no further there)
                    let Some(parent) = store.kept(&of, &here, d - 1, foot, need).unwrap() else {
                        short += 1;
                        continue;
                    };
                    let w = WINDOW_SLACK * window;
                    let plain = sub_ground::cut_rung(&of, &here, &below, Some(Arc::clone(&parent)), d, w, foot).unwrap();
                    let mut children = Children::of(&of, &here, &parent, None).unwrap();
                    let first = children.cut(&of, &here, &parent, w, foot).unwrap();
                    assert_eq!(summary(&first), summary(&plain), "{what}: Children::cut() against cut_rung()");
                    assert_eq!(first.level.identity(map.rule), plain.level.identity(map.rule), "{what}: the tiles' identity");
                    let (count, placed) = children.counts();
                    (placed_first, all) = (placed_first + placed, all + count);
                    // The next level cut from this rung, its parents' rings carried down from these children's: the
                    // same rung as from rings placed, and as cut_rung()'s; each carried ring round its placed one
                    let next = Arc::new(first.level.clone());
                    let nw = 0.5 * w;
                    if !next.tiles.face.is_empty() && let Ok(scratch) = sub_ground::cut_rung(&of, &here, &below, Some(Arc::clone(&next)), d + 1, nw, foot) {
                        let mut carried = Children::of(&of, &here, &next, Some((&children, [0.0; 3], 1.0))).unwrap();
                        let mut placed = Children::of(&of, &here, &next, None).unwrap();
                        for (a, b) in carried.rings().iter().zip(placed.rings()) {
                            let apart = (0..3).map(|k| (a.at[k] - b.at[k]).powi(2)).sum::<f64>().sqrt();
                            assert!(apart + b.reach <= a.reach * (1.0 + 1e-9), "{what}: a carried ring {a:?} not round its placed one {b:?}");
                            rings_carried += usize::from(a != b);
                        }
                        let from_carried = carried.cut(&of, &here, &next, nw, foot).unwrap();
                        assert_eq!(summary(&from_carried), summary(&placed.cut(&of, &here, &next, nw, foot).unwrap()), "{what}: the next level from rings carried and placed");
                        assert_eq!(summary(&from_carried), summary(&scratch), "{what}: the next level from rings carried, against cut_rung()");
                        next_cuts += 1;
                    }
                    // Again from the same children, the foot moved (more of them placed): the same as from scratch
                    let moved = [foot[0] + 0.5 * w, foot[1], foot[2]];
                    if let Ok(scratch) = sub_ground::cut_rung(&of, &here, &below, Some(Arc::clone(&parent)), d, w, moved) {
                        let again = children.cut(&of, &here, &parent, w, moved).unwrap();
                        assert_eq!(summary(&again), summary(&scratch), "{what}: Children::cut() with the foot moved, against cut_rung()");
                    }
                    placed_moved += children.counts().1;
                    // ... and back where it was, rebased into the run's other world and back (the host's across loops)
                    let (other_levels, other) = worlds_of.last().unwrap();
                    let there = In { text: texts_of.last().unwrap(), levels: *other_levels, rho: map.rho };
                    if let (Some((offset, scale)), Some((back_offset, back_scale))) = (
                        other.place_of(&chart, here.world, 2, *other_levels, here.levels).ok(),
                        here.world.place_of(&chart, other, 2, here.levels, *other_levels).ok(),
                    ) {
                        // (the parent moved there is still the children's parent tiles: known without what they are)
                        assert!(children.same_parent(&parent.rebased(map.rule, &there, offset, scale)), "{what}: the parent moved into another world");
                        let mut round = children.clone().rebased(map.rule, &there, offset, scale).rebased(map.rule, &In { text, levels, rho: map.rho }, back_offset, back_scale);
                        assert_eq!(round.parent_identity(map.rule), parent.identity(map.rule), "{what}: the parent tiles after a rebase there and back");
                        let again = round.cut(&of, &here, &parent, w, foot).unwrap();
                        assert_eq!(again.level.identity(map.rule), plain.level.identity(map.rule), "{what}: cut after a rebase there and back");
                    }
                    // With the foot moved off the parent's tiles: an empty level, the same as from children fresh
                    let far = [foot[0] + 1e3 * need, foot[1], foot[2]];
                    if let (Ok(a), Ok(b)) = (children.cut(&of, &here, &parent, w, far), Children::of(&of, &here, &parent, None).and_then(|mut c| c.cut(&of, &here, &parent, w, far))) {
                        assert_eq!(summary(&a), summary(&b), "{what}: an empty cut, from children placed and fresh");
                        if let Ok(scratch) = sub_ground::cut_rung(&of, &here, &below, Some(Arc::clone(&parent)), d, w, far) {
                            assert_eq!(summary(&a), summary(&scratch), "{what}: an empty cut against cut_rung()");
                        }
                        empty += usize::from(a.level.tiles.face.is_empty());
                    }
                    cuts += 1;
                    tiles += plain.level.tiles.face.len();
                }
            }
        }
    }
    println!(
        "{cuts} levels cut both ways ({tiles} tiles), children placed {placed_first} of {all} at the first cut, {placed_moved} after the second; {empty} empty cuts the same, {short} parents short of the need (not cut); {next_cuts} next levels from rings carried ({rings_carried} carried rings not the placed ones to the bit)"
    );
    assert!(next_cuts >= 10, "only {next_cuts} next levels cut from rings carried");
    assert!(cuts >= 20 && tiles >= 50 * cuts, "only {cuts} levels cut, {tiles} tiles");
    assert!(placed_first * 2 <= all, "{placed_first} of {all} children placed: the parents far from the foot not left out");
}

#[test]
fn a_levels_tiles_are_the_same_tiles_re_rooted_and_rebased() {
    let map = sub_map("darb_torus");
    let chart = Chart::Flat(&map.chart);
    let of = map_of(&map, &chart);
    let run = read("levels.json")["runs"].as_array().unwrap().iter().find(|run| run["map"] == "darb_torus").unwrap().clone();
    let texts: Vec<&str> = run["worlds"].as_array().unwrap().iter().map(|t| t.as_str().unwrap()).collect();
    let worlds: Vec<(i64, World)> = texts.iter().map(|text| World::from_text(text, map.rho, 2, &map.mesh).unwrap()).collect();
    let here = Here { text: texts[0], world: &worlds[0].1, levels: worlds[0].0 };
    let ask = run["ops"].as_array().unwrap().iter().find(|op| op["op"] == "tiles").unwrap();
    let (d, foot, window) = (ask["d"].as_i64().unwrap(), point(&ask["center"]), float(&ask["window"]));
    let below = below(&map.mesh, &chart, &map.search, here.world, foot, None).unwrap();
    let rung = sub_ground::cut_rung(&of, &here, &below, None, 0, window.max(10.0), foot).unwrap();
    let level = if d == 0 { rung.level } else { sub_ground::cut_rung(&of, &here, &below, Some(Arc::new(rung.level)), 1, window, foot).unwrap().level };
    assert!(!level.tiles.face.is_empty(), "no tiles cut");
    let tiles = level.identity(map.rule);
    // Re-rooted: its roots moved among its tiles, each tile's place from them with it
    let mut rerooted = level.clone();
    rerooted.reroot(map.rule, 1);
    rerooted.reroot(map.rule, ROOT_NEAR);
    assert_eq!(rerooted.identity(map.rule), tiles, "re-rooted");
    // Rebased into the run's other world (deeper: its map places from there), and back
    let (other_levels, other) = &worlds[1];
    let (offset, scale) = other.place_of(&chart, here.world, 2, *other_levels, here.levels).unwrap();
    let there = level.rebased(map.rule, &In { text: texts[1], levels: *other_levels, rho: map.rho }, offset, scale);
    assert_eq!(there.identity(map.rule), tiles, "rebased into another world");
    let (offset, scale) = here.world.place_of(&chart, other, 2, here.levels, *other_levels).unwrap();
    let back = there.rebased(map.rule, &In { text: texts[0], levels: here.levels, rho: map.rho }, offset, scale);
    assert_eq!(back.identity(map.rule), tiles, "rebased back");
    assert!(back.same_tiles(&level), "rebased levels share their tiles");
    // And a level that isn't these tiles isn't: one tile fewer
    let mut fewer = level.clone();
    fewer.take(&(1..level.tiles.face.len()).collect::<Vec<_>>()).unwrap();
    assert_ne!(fewer.identity(map.rule), tiles, "a tile fewer");
}

#[test]
fn a_faces_fitted_model_is_carried_into_the_next_rung_from_the_same_root() {
    // Rung 0 cut in the run's first world and its faces fitted round the foot (as smooth faces: a flat chart's are
    // exact, its model its whole surface), kept (FaceModels::keep()), then rung 0 cut again in the run's other world
    // and given them (carry()): each face from the same root has the fitted model, its map units scaled into the new
    // world, the same model a fit there makes; and fitted() at the same place takes it as it is, its stray the same
    // scaled. (The floor cuts a level's rung again as the drone moves on, and fitted its faces from the start: 4 to
    // 16 ms of the Mac's tick every loop of the smooth Darb torus, 20 December 2026)
    let map = sub_map("darb_torus");
    let chart = Chart::Flat(&map.chart);
    let of = map_of(&map, &chart);
    let run = read("levels.json")["runs"].as_array().unwrap().iter().find(|run| run["map"] == "darb_torus").unwrap().clone();
    let texts: Vec<&str> = run["worlds"].as_array().unwrap().iter().map(|t| t.as_str().unwrap()).collect();
    let worlds: Vec<(i64, World)> = texts.iter().map(|text| World::from_text(text, map.rho, 2, &map.mesh).unwrap()).collect();
    let ask = run["ops"].as_array().unwrap().iter().find(|op| op["op"] == "tiles").unwrap();
    let (foot, window) = (point(&ask["center"]), float(&ask["window"]).max(10.0));
    let (reach, place_round) = (2.0, [[0.0, 0.0], [1.5, -0.5], [-2.0, 1.0]]);
    let here = Here { text: texts[0], world: &worlds[0].1, levels: worlds[0].0 };
    let below_here = below(&map.mesh, &chart, &map.search, here.world, foot, None).unwrap();
    let mut first = sub_ground::cut_rung(&of, &here, &below_here, None, 0, window, foot).unwrap();
    let mut fitted_at = std::collections::HashMap::new();
    for face in &mut first.faces {
        face.exact = false;
        let at = sub_ground::from_root(face, foot);
        let stray = sub_ground::fitted(&of, &first.level, face, at, reach, f64::INFINITY, None).unwrap();
        if face.fit.is_some() {
            fitted_at.insert(face.face, (at, stray, face.clone()));
        }
    }
    assert!(fitted_at.len() >= 3, "only {} faces fitted", fitted_at.len());
    let mut models = sub_ground::FaceModels::default();
    models.keep(&first);
    // The run's other world, the foot there
    let (other_levels, other) = &worlds[1];
    let there = Here { text: texts[1], world: other, levels: *other_levels };
    let (offset, scale) = other.place_of(&chart, here.world, 2, *other_levels, here.levels).unwrap();
    let moved: [f64; 3] = std::array::from_fn(|k| offset[k] + scale * foot[k]);
    let below_there = below(&map.mesh, &chart, &map.search, there.world, moved, None).unwrap();
    let mut next = sub_ground::cut_rung(&of, &there, &below_there, None, 0, scale * window, moved).unwrap();
    for face in &mut next.faces {
        face.exact = false;
    }
    let fresh = next.clone();
    let carried = models.carry(&mut next);
    assert!(carried >= 3, "only {carried} faces' models carried of {}", fitted_at.len());
    let r = next.level.scale / first.level.scale;
    assert!((r / scale - 1.0).abs() < 1e-9, "the levels' units {r} apart, the worlds' {scale}");
    let close = |a: [f64; 3], b: [f64; 3], size: f64| (0..3).all(|k| (a[k] - b[k]).abs() <= 1e-9 * size);
    let mut checked = 0;
    for (face, unfitted) in next.faces.iter_mut().zip(&fresh.faces) {
        let Some((at, stray, before)) = fitted_at.get(&face.face) else { continue };
        let Some(fit) = face.fit else { continue };
        // The model the fitted one, scaled
        assert_eq!((face.about, fit.about, fit.reach), (before.about, before.fit.unwrap().about, before.fit.unwrap().reach), "face {}", face.face);
        let size = r * (0..3).map(|k| before.frame[0][k].abs() + before.frame[1][k].abs()).sum::<f64>();
        for p in place_round {
            let p = [at[0] + p[0], at[1] + p[1]];
            assert!(close(face.surface_at(p), before.surface_at(p).map(|x| r * x), size), "face {}: the model at {p:?}", face.face);
        }
        // ... the same model a fit makes there
        let mut own = unfitted.clone();
        sub_ground::fitted(&of, &next.level, &mut own, *at, reach, f64::INFINITY, None).unwrap();
        for p in place_round {
            let p = [at[0] + p[0], at[1] + p[1]];
            assert!(close(face.surface_at(p), own.surface_at(p), size), "face {}: carried and fitted at {p:?}", face.face);
        }
        // ... and taken as it is at the same place, its stray the same scaled
        let again = sub_ground::fitted(&of, &next.level, face, *at, reach, f64::INFINITY, None).unwrap();
        assert_eq!(face.fit.unwrap().about, fit.about, "face {}: fitted again", face.face);
        assert!((again - r * stray).abs() <= 1e-9 * r * stray.max(1e-300) + 1e-300, "face {}: stray {again} against {}", face.face, r * stray);
        checked += 1;
    }
    println!("{} faces fitted, {carried} carried into the other world's rung, {checked} checked (scale {scale:.3e})", fitted_at.len());
    assert_eq!(checked, carried);
}
