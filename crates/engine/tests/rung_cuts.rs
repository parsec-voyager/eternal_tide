//! The floor's two ways of cutting a level's rung from its parent agree (sub_patches.rs takes the quicker: cut_rung()
//! from scratch, or by the parent's children placed as the cuts need them, sub_ground::Children, kept from cut to cut
//! and rebased across loops): where a face's greatest stretch bounds a tile well (the flat maps here), the same tiles,
//! window, middle and faces, to the bit; where it doesn't (the smooth Darb torus), the children's cut keeps fewer, by
//! their parents' rings, never one the other doesn't nor one that reaches the window by its own ring. And a level's
//! tiles are the same tiles (Kept::identity()) after it's re-rooted or rebased into another world, which is how a rung
//! kept across a loop is known for the same one. The code review's test gap (16 December 2026): each was checked only in
//! place, in flight.

mod common;
#[path = "common/sub_map.rs"]
mod sub_map;

use dashu::integer::IBig;
use eternal_tide_engine::below::{World, below};
use eternal_tide_engine::chart::{Bilinear, Chart};
use eternal_tide_engine::ground::Square;
use eternal_tide_engine::keep::{self, FLOAT_N};
use eternal_tide_engine::kept::{In, Kept};
use eternal_tide_engine::levels::{Here, Levels, Map, cut_levels};
use eternal_tide_engine::motif::LevelBars;
use eternal_tide_engine::numbers::{int_float, quotient};
use eternal_tide_engine::sub_ground::{self, Children, ROOT_NEAR, Rung, ZeroPlaces};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;
use sub_map::{SubMap, float, floats, level_hash, point, read, sub_map};

/// The host's slack on a rung's window (sub_patches.rs's RUNG_SLACK is in the host; any window will do here)
const WINDOW_SLACK: f64 = 1.5;

fn map_of<'a>(map: &'a SubMap, chart: &'a Chart<'a>) -> Map<'a> {
    Map {
        rule: map.rule,
        mesh: &map.mesh,
        chart,
        search: &map.search,
        faces: &map.faces,
        corner_edges: &map.corner_edges,
        overbuilt: 4.0,
    }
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
            let worlds_of: Vec<(i64, World)> =
                texts_of.iter().map(|text| World::from_text(text, map.rho, 2, &map.mesh).unwrap()).collect();
            for text in texts_of.iter().copied() {
                let (levels, world) = World::from_text(text, map.rho, 2, &map.mesh).unwrap();
                // (the host cuts from placed children only in a world shallow enough to place them as floats)
                if levels >= FLOAT_N {
                    continue;
                }
                let here = Here { text, world: &world, levels };
                for ask in run["ops"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .filter(|op| op["op"] == "tiles" && op["d"].as_i64().unwrap() >= 1)
                {
                    let (d, foot, window) = (ask["d"].as_i64().unwrap(), point(&ask["center"]), float(&ask["window"]));
                    let what = format!("{name}, world {text:.12}…, level {d}");
                    let below = below(&map.mesh, &chart, &map.search, &world, foot, None).unwrap();
                    // Its parent as the floor gets it: the kept levels' (Levels::kept_levels(), then kept())
                    let store = Levels::default();
                    let need =
                        WINDOW_SLACK * window + 2.0 * map.rule.radii.iter().fold(0.0f64, |a, &b| a.max(b)) * map.rho;
                    store.kept_levels(&of, &here, &below, d - 1, foot, &|_| need, Some(d - 1)).unwrap();
                    // (a parent capped at MAX_TILES short of the need isn't kept for it: the floor cuts no further there)
                    let Some(parent) = store.kept(&of, &here, d - 1, foot, need).unwrap() else {
                        short += 1;
                        continue;
                    };
                    let w = WINDOW_SLACK * window;
                    let plain =
                        sub_ground::cut_rung(&of, &here, &below, Some(Arc::clone(&parent)), d, w, foot).unwrap();
                    let mut children = Children::of(&of, &here, &parent, None, &[]).unwrap();
                    let first = children.cut(&of, &here, &parent, w, foot).unwrap();
                    assert_eq!(summary(&first), summary(&plain), "{what}: Children::cut() against cut_rung()");
                    assert_eq!(
                        first.level.identity(map.rule),
                        plain.level.identity(map.rule),
                        "{what}: the tiles' identity"
                    );
                    let (count, placed) = children.counts();
                    (placed_first, all) = (placed_first + placed, all + count);
                    // The next level cut from this rung, its parents' rings carried down from these children's: the
                    // same rung as from rings placed, and as cut_rung()'s; each carried ring round its placed one
                    let next = Arc::clone(&first.level);
                    let nw = 0.5 * w;
                    if !next.tiles.face.is_empty()
                        && let Ok(scratch) =
                            sub_ground::cut_rung(&of, &here, &below, Some(Arc::clone(&next)), d + 1, nw, foot)
                    {
                        let mut carried =
                            Children::of(&of, &here, &next, Some((&children, [0.0; 3], 1.0)), &[]).unwrap();
                        let mut placed = Children::of(&of, &here, &next, None, &[]).unwrap();
                        for (a, b) in carried.rings().iter().zip(placed.rings()) {
                            let apart = (0..3).map(|k| (a.at[k] - b.at[k]).powi(2)).sum::<f64>().sqrt();
                            assert!(
                                apart + b.reach <= a.reach * (1.0 + 1e-9),
                                "{what}: a carried ring {a:?} not round its placed one {b:?}"
                            );
                            rings_carried += usize::from(a != b);
                        }
                        let from_carried = carried.cut(&of, &here, &next, nw, foot).unwrap();
                        assert_eq!(
                            summary(&from_carried),
                            summary(&placed.cut(&of, &here, &next, nw, foot).unwrap()),
                            "{what}: the next level from rings carried and placed"
                        );
                        assert_eq!(
                            summary(&from_carried),
                            summary(&scratch),
                            "{what}: the next level from rings carried, against cut_rung()"
                        );
                        next_cuts += 1;
                    }
                    // Again from the same children, the foot moved (more of them placed): the same as from scratch
                    let moved = [foot[0] + 0.5 * w, foot[1], foot[2]];
                    if let Ok(scratch) =
                        sub_ground::cut_rung(&of, &here, &below, Some(Arc::clone(&parent)), d, w, moved)
                    {
                        let again = children.cut(&of, &here, &parent, w, moved).unwrap();
                        assert_eq!(
                            summary(&again),
                            summary(&scratch),
                            "{what}: Children::cut() with the foot moved, against cut_rung()"
                        );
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
                        assert!(
                            children.same_parent(&parent.rebased(map.rule, &there, offset, scale)),
                            "{what}: the parent moved into another world"
                        );
                        let mut round = children.clone().rebased(map.rule, &there, offset, scale).rebased(
                            map.rule,
                            &In { text, levels, rho: map.rho },
                            back_offset,
                            back_scale,
                        );
                        assert_eq!(
                            round.parent_identity(map.rule),
                            parent.identity(map.rule),
                            "{what}: the parent tiles after a rebase there and back"
                        );
                        let again = round.cut(&of, &here, &parent, w, foot).unwrap();
                        assert_eq!(
                            again.level.identity(map.rule),
                            plain.level.identity(map.rule),
                            "{what}: cut after a rebase there and back"
                        );
                    }
                    // With the foot moved off the parent's tiles: an empty level, the same as from children fresh
                    let far = [foot[0] + 1e3 * need, foot[1], foot[2]];
                    if let (Ok(a), Ok(b)) = (
                        children.cut(&of, &here, &parent, w, far),
                        Children::of(&of, &here, &parent, None, &[])
                            .and_then(|mut c| c.cut(&of, &here, &parent, w, far)),
                    ) {
                        assert_eq!(summary(&a), summary(&b), "{what}: an empty cut, from children placed and fresh");
                        if let Ok(scratch) =
                            sub_ground::cut_rung(&of, &here, &below, Some(Arc::clone(&parent)), d, w, far)
                        {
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
    assert!(
        placed_first * 2 <= all,
        "{placed_first} of {all} children placed: the parents far from the foot not left out"
    );
}

#[test]
fn a_levels_tiles_are_the_same_tiles_re_rooted_and_rebased() {
    let map = sub_map("darb_torus");
    let chart = Chart::Flat(&map.chart);
    let of = map_of(&map, &chart);
    let run =
        read("levels.json")["runs"].as_array().unwrap().iter().find(|run| run["map"] == "darb_torus").unwrap().clone();
    let texts: Vec<&str> = run["worlds"].as_array().unwrap().iter().map(|t| t.as_str().unwrap()).collect();
    let worlds: Vec<(i64, World)> =
        texts.iter().map(|text| World::from_text(text, map.rho, 2, &map.mesh).unwrap()).collect();
    let here = Here { text: texts[0], world: &worlds[0].1, levels: worlds[0].0 };
    let ask = run["ops"].as_array().unwrap().iter().find(|op| op["op"] == "tiles").unwrap();
    let (d, foot, window) = (ask["d"].as_i64().unwrap(), point(&ask["center"]), float(&ask["window"]));
    let below = below(&map.mesh, &chart, &map.search, here.world, foot, None).unwrap();
    let rung = sub_ground::cut_rung(&of, &here, &below, None, 0, window.max(10.0), foot).unwrap();
    let level = if d == 0 {
        rung.level
    } else {
        sub_ground::cut_rung(&of, &here, &below, Some(rung.level), 1, window, foot).unwrap().level
    };
    assert!(!level.tiles.face.is_empty(), "no tiles cut");
    let tiles = level.identity(map.rule);
    // Re-rooted: its roots moved among its tiles, each tile's place from them with it
    let mut rerooted = Kept::clone(&level);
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
    let mut fewer = Kept::clone(&level);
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
    let run =
        read("levels.json")["runs"].as_array().unwrap().iter().find(|run| run["map"] == "darb_torus").unwrap().clone();
    let texts: Vec<&str> = run["worlds"].as_array().unwrap().iter().map(|t| t.as_str().unwrap()).collect();
    let worlds: Vec<(i64, World)> =
        texts.iter().map(|text| World::from_text(text, map.rho, 2, &map.mesh).unwrap()).collect();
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
        assert_eq!(
            (face.about, fit.about, fit.reach),
            (before.about, before.fit.unwrap().about, before.fit.unwrap().reach),
            "face {}",
            face.face
        );
        let size = r * (0..3).map(|k| before.frame[0][k].abs() + before.frame[1][k].abs()).sum::<f64>();
        for p in place_round {
            let p = [at[0] + p[0], at[1] + p[1]];
            assert!(
                close(face.surface_at(p), before.surface_at(p).map(|x| r * x), size),
                "face {}: the model at {p:?}",
                face.face
            );
        }
        // ... the same model a fit makes there
        let mut own = unfitted.clone();
        sub_ground::fitted(&of, &next.level, &mut own, *at, reach, f64::INFINITY, None).unwrap();
        for p in place_round {
            let p = [at[0] + p[0], at[1] + p[1]];
            assert!(
                close(face.surface_at(p), own.surface_at(p), size),
                "face {}: carried and fitted at {p:?}",
                face.face
            );
        }
        // ... and taken as it is at the same place, its stray the same scaled
        let again = sub_ground::fitted(&of, &next.level, face, *at, reach, f64::INFINITY, None).unwrap();
        assert_eq!(face.fit.unwrap().about, fit.about, "face {}: fitted again", face.face);
        assert!(
            (again - r * stray).abs() <= 1e-9 * r * stray.max(1e-300) + 1e-300,
            "face {}: stray {again} against {}",
            face.face,
            r * stray
        );
        checked += 1;
    }
    println!(
        "{} faces fitted, {carried} carried into the other world's rung, {checked} checked (scale {scale:.3e})",
        fitted_at.len()
    );
    assert_eq!(checked, carried);
}

/// On the smooth Darb torus a face's greatest stretch is no bound worth having (a level unit stretches from 0.175 to 33
/// map units within a face near the top): cut_rung() keeps by it some 30 times the tiles that reach a rung's window by
/// their own rings, and the next level's parents were all of those (24,500 kept at level 5 where some 50 reach it, the
/// soak of 20 December 2026). The cut by the parents' children keeps a child only where its parent's ring, if that's
/// trusted, has it reach the window as well (Ring::child_reach()): of cut_rung()'s tiles, never one more, never one
/// less whose own ring (placed round it, as the parents' are) reaches the window, and in a window as narrow as the
/// floor's rungs have in flight (half again a child's greatest radius: some 50 tiles reach it) fewer by far from level
/// 3 down (level 0's tiles are too big for their rings to be trusted, and some of level 1's: levels 1 and 2 are cut
/// much as before). At the first cut its parents' rings are placed; the next level's carried down from its children
/// (the host's way down a dive).
#[test]
fn a_cut_by_the_parents_rings_keeps_what_reaches_and_no_more() {
    let map = sub_map("darb_torus_smooth");
    let chart = map.chart();
    let of = map_of(&map, &chart);
    let rule = map.rule;
    let biggest = rule.radii.iter().fold(0.0f64, |a, &b| a.max(b));
    // (the recorded asks' windows, the flight's, and the flight's from level 3 down: cuts, then tiles kept by the
    // parents' rings, by the faces' stretch and reaching by their own rings, each)
    let mut counts = [[0usize; 4]; 3];
    // (each cut by the children against cut_rung()'s from the same parents, in the same window)
    let mut hold =
        |what: &str, narrow: bool, level: i64, here: &Here, cut: &Rung, plain: &Rung, window: f64, foot: [f64; 3]| {
            let mine: BTreeSet<_> = cut.level.identity(rule).into_iter().collect();
            let theirs: BTreeSet<_> = plain.level.identity(rule).into_iter().collect();
            assert!(
                mine.is_subset(&theirs),
                "{what}: {} of its tiles cut_rung() didn't keep",
                mine.difference(&theirs).count()
            );
            let world = map.asked(|| keep::World::of(here.world, &chart, here.levels)).unwrap();
            let mut own = Kept::clone(&plain.level);
            let outs: Vec<f64> = own.tiles.kind.iter().map(|&k| rule.radii[k as usize]).collect();
            let rings = map.asked(|| own.tile_reaches(rule, &chart, &map.faces, &world, &outs)).unwrap();
            let off =
                |p: [f64; 3]| ((p[0] - foot[0]).powi(2) + (p[1] - foot[1]).powi(2) + (p[2] - foot[2]).powi(2)).sqrt();
            let rows: Vec<usize> = (0..rings.len()).filter(|&r| off(rings[r].at) - rings[r].reach <= window).collect();
            let mut near = Kept::clone(&plain.level);
            near.take(&rows).unwrap();
            let left_out = near.identity(rule).into_iter().filter(|tile| !mine.contains(tile)).count();
            assert_eq!(
                left_out,
                0,
                "{what}: {left_out} of the {} tiles whose own rings reach the window left out",
                rows.len()
            );
            for (which, count) in counts.iter_mut().enumerate() {
                if [!narrow, narrow, narrow && level >= 3][which] {
                    for (k, n) in [1, mine.len(), theirs.len(), rows.len()].into_iter().enumerate() {
                        count[k] += n;
                    }
                }
            }
        };
    for run in read("levels_smooth_darb.json")["runs"].as_array().unwrap() {
        for text in run["worlds"].as_array().unwrap().iter().map(|t| t.as_str().unwrap()) {
            let (levels, world) = World::from_text(text, map.rho, 2, &map.mesh).unwrap();
            if levels >= FLOAT_N {
                continue;
            }
            let here = Here { text, world: &world, levels };
            for ask in
                run["ops"].as_array().unwrap().iter().filter(|op| op["op"] == "tiles" && op["d"].as_i64().unwrap() >= 1)
            {
                let (d, foot, window) = (ask["d"].as_i64().unwrap(), point(&ask["center"]), float(&ask["window"]));
                let what = format!("world {text:.12}…, level {d}");
                let below = map.asked(|| below(&map.mesh, &chart, &map.search, &world, foot, None)).unwrap();
                let store = Levels::default();
                let need = WINDOW_SLACK * window + 2.0 * biggest * map.rho;
                map.asked(|| store.kept_levels(&of, &here, &below, d - 1, foot, &|_| need, Some(d - 1))).unwrap();
                let Some(parent) = map.asked(|| store.kept(&of, &here, d - 1, foot, need)).unwrap() else { continue };
                let child = |d: i64| 1.5 * biggest * map.rho * rule.shrink_float(d, levels);
                for narrow in [false, true] {
                    let w = if narrow { child(d) } else { WINDOW_SLACK * window };
                    let what = format!("{what}{}", if narrow { ", a narrow window" } else { "" });
                    let mut children = map.asked(|| Children::of(&of, &here, &parent, None, &[])).unwrap();
                    let first = map.asked(|| children.cut(&of, &here, &parent, w, foot)).unwrap();
                    let plain = map
                        .asked(|| sub_ground::cut_rung(&of, &here, &below, Some(Arc::clone(&parent)), d, w, foot))
                        .unwrap();
                    hold(&what, narrow, d, &here, &first, &plain, w, foot);
                    let next = Arc::clone(&first.level);
                    if next.tiles.face.is_empty() {
                        continue;
                    }
                    let nw = if narrow { child(d + 1) } else { 0.5 * w };
                    let scratch = map
                        .asked(|| sub_ground::cut_rung(&of, &here, &below, Some(Arc::clone(&next)), d + 1, nw, foot))
                        .unwrap();
                    let mut carried =
                        map.asked(|| Children::of(&of, &here, &next, Some((&children, [0.0; 3], 1.0)), &[])).unwrap();
                    let cut = map.asked(|| carried.cut(&of, &here, &next, nw, foot)).unwrap();
                    hold(
                        &format!("{what}, the next level by rings carried"),
                        narrow,
                        d + 1,
                        &here,
                        &cut,
                        &scratch,
                        nw,
                        foot,
                    );
                }
            }
        }
    }
    for (which, [cuts, by_rings, by_stretch, reaching]) in counts.into_iter().enumerate() {
        let windows = ["the recorded windows", "the flight's windows", "the flight's windows from level 3 down"][which];
        println!(
            "{cuts} cuts in {windows}: {by_rings} tiles kept by the parents' rings, {by_stretch} by the faces' stretch, {reaching} reaching by their own rings"
        );
        assert!(cuts >= 4 && reaching > 0, "{windows}: only {cuts} cuts, {reaching} tiles reaching");
    }
    let [_, by_rings, by_stretch, _] = counts[2];
    assert!(
        4 * by_rings <= by_stretch,
        "from level 3 down, {by_rings} tiles kept by the parents' rings against {by_stretch} by the faces' stretch"
    );
}

/// A new parent set takes the rings of the tiles an earlier set at its level had, and their children's places, from
/// that set (Children::of()'s `before`, the host's last sets of a level): in the same world, the same rings and the
/// same rung as from its own placing, to the bit, with no ring placed; from a set moved into another world, the same
/// tiles. Near the top of the smooth Darb torus, levels 1 and 2 placed every ring of each new set and level 1 every
/// child listed, though half their tiles and more were in one of the last four sets (the soak's flight, 20 December
/// 2026).
#[test]
fn a_new_parent_set_takes_the_same_tiles_from_the_sets_before() {
    let (mut sets, mut rings, mut taken) = (0, 0, 0);
    for (name, file) in [
        ("sphere_penrose", "levels.json"),
        ("darb_torus", "levels.json"),
        ("darb_torus_smooth", "levels_smooth_darb.json"),
    ] {
        let map = sub_map(name);
        let chart = map.chart();
        let of = map_of(&map, &chart);
        let rule = map.rule;
        let biggest = rule.radii.iter().fold(0.0f64, |a, &b| a.max(b));
        for run in
            read(file)["runs"].as_array().unwrap().iter().filter(|run| run["map"].as_str().is_none_or(|m| m == name))
        {
            let texts_of: Vec<&str> = run["worlds"].as_array().unwrap().iter().map(|t| t.as_str().unwrap()).collect();
            let (other_levels, other) = World::from_text(texts_of.last().unwrap(), map.rho, 2, &map.mesh).unwrap();
            for text in texts_of.iter().copied() {
                let (levels, world) = World::from_text(text, map.rho, 2, &map.mesh).unwrap();
                if levels >= FLOAT_N {
                    continue;
                }
                let here = Here { text, world: &world, levels };
                let there = In { text: texts_of.last().unwrap(), levels: other_levels, rho: map.rho };
                let moves = (
                    other.place_of(&chart, here.world, 2, other_levels, here.levels).ok(),
                    here.world.place_of(&chart, &other, 2, here.levels, other_levels).ok(),
                );
                for ask in run["ops"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .filter(|op| op["op"] == "tiles" && op["d"].as_i64().unwrap() >= 1)
                {
                    let (d, foot, window) = (ask["d"].as_i64().unwrap(), point(&ask["center"]), float(&ask["window"]));
                    let what = format!("{name}, world {text:.12}…, level {d}");
                    let below = map.asked(|| below(&map.mesh, &chart, &map.search, &world, foot, None)).unwrap();
                    let store = Levels::default();
                    let w = WINDOW_SLACK * window;
                    let need = w + 2.0 * biggest * map.rho;
                    map.asked(|| store.kept_levels(&of, &here, &below, d - 1, foot, &|_| need, Some(d - 1))).unwrap();
                    let Some(parent) = map.asked(|| store.kept(&of, &here, d - 1, foot, need)).unwrap() else {
                        continue;
                    };
                    if parent.tiles.len() < 2 {
                        continue;
                    }
                    let mut earlier = map.asked(|| Children::of(&of, &here, &parent, None, &[])).unwrap();
                    map.asked(|| earlier.cut(&of, &here, &parent, w, foot)).unwrap();
                    // (a new set, every other tile of that one's)
                    let mut fewer = (*parent).clone();
                    fewer.take(&(0..parent.tiles.len()).step_by(2).collect::<Vec<_>>()).unwrap();
                    let mut fresh = map.asked(|| Children::of(&of, &here, &fewer, None, &[])).unwrap();
                    let mut from =
                        map.asked(|| Children::of(&of, &here, &fewer, None, &[(&earlier, [0.0; 3], 1.0)])).unwrap();
                    assert_eq!(from.rings(), fresh.rings(), "{what}: the rings taken");
                    let n = fewer.tiles.len();
                    assert_eq!(
                        (fresh.ring_counts(), from.ring_counts()),
                        ([0, 0, n], [0, n, 0]),
                        "{what}: the rings placed and taken"
                    );
                    let cut = map.asked(|| from.cut(&of, &here, &fewer, w, foot)).unwrap();
                    let plain = map.asked(|| fresh.cut(&of, &here, &fewer, w, foot)).unwrap();
                    assert_eq!(
                        summary(&cut),
                        summary(&plain),
                        "{what}: the rung from the set before, against its own placing"
                    );
                    (sets, rings, taken) = (sets + 1, rings + n, taken + from.taken());
                    // ... and from it moved into another world
                    if let (Some((offset, scale)), Some((back, back_scale))) = moves {
                        let away = earlier.clone().rebased(rule, &there, offset, scale);
                        let mut from =
                            map.asked(|| Children::of(&of, &here, &fewer, None, &[(&away, back, back_scale)])).unwrap();
                        let cut = map.asked(|| from.cut(&of, &here, &fewer, w, foot)).unwrap();
                        assert_eq!(
                            cut.level.identity(rule),
                            plain.level.identity(rule),
                            "{what}: the rung from the set before in another world"
                        );
                    }
                }
            }
        }
    }
    println!("{sets} new sets from the sets before: {rings} rings and {taken} children's places taken, not placed");
    assert!(sets >= 20 && taken > 0, "only {sets} sets, {taken} children's places taken");
}

/// Rung 0 cut from level 0's places held (sub_ground::cut_zero(), the host's in shallow worlds) is rung 0 as cut_rung()
/// cuts it: placed fresh, from places held in the same world (to the bit, the foot moved too), and from places held in
/// another world and moved back (the same tiles). Near the top of the smooth Darb torus rung 0 was cut again at every
/// loop from the same tiles, every one placed each time (20 December 2026).
#[test]
fn rung_zero_from_held_places_is_rung_zero() {
    let (mut cuts, mut held_faces) = (0, 0);
    for (name, file) in [
        ("sphere_penrose", "levels.json"),
        ("darb_torus", "levels.json"),
        ("darb_torus_smooth", "levels_smooth_darb.json"),
    ] {
        let map = sub_map(name);
        let chart = map.chart();
        let of = map_of(&map, &chart);
        let rule = map.rule;
        for run in
            read(file)["runs"].as_array().unwrap().iter().filter(|run| run["map"].as_str().is_none_or(|m| m == name))
        {
            let texts_of: Vec<&str> = run["worlds"].as_array().unwrap().iter().map(|t| t.as_str().unwrap()).collect();
            let (other_levels, other) = World::from_text(texts_of.last().unwrap(), map.rho, 2, &map.mesh).unwrap();
            for text in texts_of.iter().copied() {
                let (levels, world) = World::from_text(text, map.rho, 2, &map.mesh).unwrap();
                if levels >= FLOAT_N {
                    continue;
                }
                let here = Here { text, world: &world, levels };
                let moves = (
                    other.place_of(&chart, here.world, 2, other_levels, here.levels).ok(),
                    here.world.place_of(&chart, &other, 2, here.levels, other_levels).ok(),
                );
                for ask in run["ops"].as_array().unwrap().iter().filter(|op| op["op"] == "tiles") {
                    let (foot, window) = (point(&ask["center"]), float(&ask["window"]));
                    let below = map.asked(|| below(&map.mesh, &chart, &map.search, &world, foot, None)).unwrap();
                    // (the ask's window, and one a thousand times wider: rung 0 drawn out to the sight)
                    for w in [WINDOW_SLACK * window, 1e3 * window] {
                        let what = format!("{name}, world {text:.12}…, rung 0 at a window of {w:.3e}");
                        let Ok(plain) = map.asked(|| sub_ground::cut_rung(&of, &here, &below, None, 0, w, foot)) else {
                            continue;
                        };
                        let mut held = ZeroPlaces::default();
                        let fresh = map.asked(|| sub_ground::cut_zero(&of, &here, &mut held, w, foot)).unwrap();
                        assert_eq!(summary(&fresh), summary(&plain), "{what}: placed fresh");
                        let again = map.asked(|| sub_ground::cut_zero(&of, &here, &mut held, w, foot)).unwrap();
                        assert_eq!(summary(&again), summary(&plain), "{what}: from places held");
                        let moved = [foot[0] + 0.5 * w, foot[1], foot[2]];
                        if let Ok(scratch) = map.asked(|| sub_ground::cut_rung(&of, &here, &below, None, 0, w, moved)) {
                            let there = map.asked(|| sub_ground::cut_zero(&of, &here, &mut held, w, moved)).unwrap();
                            assert_eq!(summary(&there), summary(&scratch), "{what}: from places held, the foot moved");
                        }
                        if let (Some((offset, scale)), Some((back, back_scale))) = moves {
                            let mut round = held.clone();
                            round.moved(offset, scale);
                            round.moved(back, back_scale);
                            let cut = map.asked(|| sub_ground::cut_zero(&of, &here, &mut round, w, foot)).unwrap();
                            assert_eq!(
                                cut.level.identity(rule),
                                plain.level.identity(rule),
                                "{what}: from places held in another world and moved back"
                            );
                        }
                        (cuts, held_faces) = (cuts + 1, held_faces + held.faces());
                    }
                }
            }
        }
    }
    println!("{cuts} rung 0 cuts from places held, {held_faces} faces' places held in all");
    assert!(cuts >= 20 && held_faces > 0, "only {cuts} cuts, {held_faces} faces held");
}

/// A rung cut ahead of the drone (the host's rungs_ahead.rs: round a place near the foot, wider, from its parent's rung
/// cut so too) has the tiles the frame's own cut has wherever what's asked reaches, and no others there: a rung cut
/// ahead is the one the frame would have cut
#[test]
fn a_rung_cut_wider_round_another_place_has_the_same_tiles_in_the_window() {
    let mut held = 0;
    for name in ["sphere_penrose", "darb_torus"] {
        let map = sub_map(name);
        let chart = Chart::Flat(&map.chart);
        let of = map_of(&map, &chart);
        let rule = map.rule;
        let runs = read("levels.json");
        let run = runs["runs"].as_array().unwrap().iter().find(|run| run["map"] == name).unwrap();
        for text in run["worlds"].as_array().unwrap().iter().map(|t| t.as_str().unwrap()) {
            let (levels, world) = World::from_text(text, map.rho, 2, &map.mesh).unwrap();
            let here = Here { text, world: &world, levels };
            for ask in run["ops"].as_array().unwrap().iter().filter(|op| op["op"] == "tiles") {
                let (d, foot) = (ask["d"].as_i64().unwrap(), point(&ask["center"]));
                if d < 1 {
                    continue;
                }
                let unit = |d: i64| map.rho * rule.shrink_float(d, levels);
                let window = 6.0 * unit(d);
                // The parent's tiles round the foot, as wide as both cuts need
                // (the recorded place itself may be off the surface)
                let under = below(&map.mesh, &chart, &map.search, &world, foot, None).unwrap();
                let foot = under.foot.map(|x| x * map.rho);
                let (store, need) = (Levels::default(), 12.0 * unit(d - 1) + 2.0 * window);
                store.kept_levels(&of, &here, &under, d - 1, foot, &|_| need, Some(d - 1)).unwrap();
                let Some(parent) = store.kept(&of, &here, d - 1, foot, need).unwrap() else { continue };
                let own = sub_ground::cut_rung(&of, &here, &under, Some(parent.clone()), d, window, foot).unwrap();
                // Ahead: round a place a third of the window off the foot, on the surface, wide enough to hold it
                let aside = [foot[0] + window / 3.0, foot[1], foot[2]];
                let over = below(&map.mesh, &chart, &map.search, &world, aside, None).unwrap();
                let round = over.foot.map(|x| x * map.rho);
                let apart = (0..3).map(|a| (round[a] - foot[a]).powi(2)).sum::<f64>().sqrt();
                let wide = 1.1 * (window + apart);
                let ahead = sub_ground::cut_rung(&of, &here, &over, Some(parent), d, wide, round).unwrap();
                assert!(ahead.level.covers([0.0; 3], 1.0, foot, window), "{name} level {d}: the window not covered");
                // Each cut's tiles whose circles come well within the window, by their places on their faces' models
                let inside = |rung: &Rung| -> BTreeSet<_> {
                    let (tiles, rel) = (&rung.level.tiles, &rung.level.rel);
                    let near = |t: usize| {
                        let face = rung.faces.iter().find(|face| face.rows.contains(&t)).unwrap();
                        let m =
                            sub_ground::tile_middle(rule, tiles.kind[t] as usize, tiles.rot[t] as u8, tiles.mirror[t]);
                        let at = face.surface_at([rel[t][0] + m[0], rel[t][1] + m[1]]);
                        let off = (0..3).map(|a| (face.place[a] + at[a] - foot[a]).powi(2)).sum::<f64>().sqrt();
                        off - rule.radii[tiles.kind[t] as usize] * unit(d) < 0.95 * window
                    };
                    let named = |t: usize| rung.level.identity_of(rule, t).expect("a tile's face without its root");
                    (0..tiles.face.len()).filter(|&t| near(t)).map(named).collect()
                };
                let (mine, theirs) = (inside(&own), inside(&ahead));
                assert_eq!(mine, theirs, "{name} level {d}, world {text:.12}…: not the same tiles in the window");
                held += mine.len();
            }
        }
    }
    println!("{held} tiles the same");
    assert!(held > 500, "only {held} tiles compared");
}

/// Level d cut for a window of so many of its tiles round the world's own anchor as the floor cuts it, held to the exact
/// cut: it covers the window, and has every tile that one has in it. The level, how many of its tiles in the window the
/// exact cut has too, and how many not.
fn held_to_exact(map: &SubMap, world: &World, levels: i64, (d, tiles): (i64, f64)) -> (Kept, usize, usize) {
    let chart = Chart::Flat(&map.chart);
    let of = map_of(map, &chart);
    let rule = map.rule;
    let here = Here { text: "deep", world, levels };
    let deep = keep::World::of(world, &chart, levels).unwrap();
    let under = below(&map.mesh, &chart, &map.search, world, [0.0; 3], None).unwrap();
    let foot = under.foot.map(|x| x * map.rho);
    let unit = |d: i64| map.rho * rule.shrink_float(d, levels) * map.faces.frames.sigma[under.face];
    let what = format!("{} faces, {levels} halvings, level {d} for {tiles} of its tiles", map.mesh.len());
    let window = tiles * unit(d);
    let parents: BTreeMap<i64, Arc<Kept>> = if d == 0 {
        BTreeMap::new()
    } else {
        let (store, need) = (Levels::default(), 12.0 * unit(d - 1));
        store.kept_levels(&of, &here, &under, d - 1, foot, &|_| need, Some(d - 1)).unwrap();
        BTreeMap::from([(d - 1, store.get(d - 1).unwrap())])
    };
    let cut = sub_ground::cut_level(&of, &here, &under, parents.get(&(d - 1)).cloned(), d, window, foot).unwrap();
    // (but for a last digit, which the floor asks more than)
    let covers = cut.covers([0.0; 3], 1.0, foot, window * (1.0 - 1e-9));
    assert!(covers, "{what}: {:e} covered of {window:e}", cut.window);
    let exact = cut_levels(&of, &here, &under, &parents, &[(d, window)], foot, window).unwrap();
    // Each cut's tiles whose circles come into the window, by their places on their faces' models
    let inside = |level: &Kept| -> BTreeSet<_> {
        let rung = sub_ground::rung_of(&of, &here, level.clone()).unwrap();
        let (tiles, rel) = (&rung.level.tiles, &rung.level.rel);
        let mut found = BTreeSet::new();
        for face in &rung.faces {
            let size = level.scale * map.faces.frames.sigma[face.face as usize];
            for &t in &face.rows {
                let kind = tiles.kind[t] as usize;
                let m = sub_ground::tile_middle(rule, kind, tiles.rot[t] as u8, tiles.mirror[t]);
                let at = face.surface_at([rel[t][0] + m[0], rel[t][1] + m[1]]);
                let way: [f64; 3] = std::array::from_fn(|a| face.place[a] + at[a] - foot[a]);
                if way[0].hypot(way[1]).hypot(way[2]) - 0.9 * rule.radii[kind] * size < window {
                    found.insert(rung.level.identity_of(rule, t).expect("a tile's face without its root"));
                }
            }
        }
        found
    };
    let (mine, theirs) = (inside(&cut), inside(&exact[&d]));
    assert!(!cut.tiles.face.is_empty(), "{what}: no tiles");
    // (a tile is drawn on its own face alone: one of a face out of the window, a decagon reaching in from it, isn't
    // taken, as a shallow level 0's isn't)
    let near = map.faces.near(&deep, foot, window);
    let lost: Vec<_> = theirs.difference(&mine).filter(|tile| near.contains(&tile.0)).collect();
    assert!(lost.is_empty(), "{what}: tiles in the window let go: {lost:?}");
    (cut, mine.intersection(&theirs).count(), mine.difference(&theirs).count())
}

/// A world of so many halvings, its anchor so many 1,009ths of a face's two ways along it
fn world_at(map: &SubMap, levels: i64, face: usize, (u, v): (i64, i64)) -> World {
    let n = IBig::ONE << levels as usize;
    let part = |of: i64| &n * IBig::from(of) / IBig::from(1009);
    World::new(n.clone(), map.rho, face, part(u), part(v))
}

/// A climb out of a deep world comes to its map's coarsest levels while its numbers are still exact ones: their cuts
/// place no face's root exactly (all 1,980 of the Darb torus's at 33 halvings, 55 ms of one tick), and have every tile
/// the exact cut has in the window
#[test]
fn a_coarse_rung_is_cut_deep_by_floats() {
    let (mut cuts, mut same, mut more) = (0, 0, 0);
    for name in ["sphere_penrose", "darb_torus"] {
        let map = sub_map(name);
        for (k, levels) in [FLOAT_N, 33, 36, 60, 300].into_iter().enumerate() {
            // (one well inside its face, the others by a side and a corner)
            let at = [(311, 402), (3, 420), (2, 5)][k % 3];
            let world = world_at(&map, levels, (977 * k + 5) % map.mesh.len(), at);
            for ask in [(0, 1e-9), (0, 0.5), (0, 6.0), (1, 1e-9), (1, 6.0), (2, 4.0)] {
                let (cut, held, others) = held_to_exact(&map, &world, levels, ask);
                let exact = cut.roots.values().filter(|root| root.placed.is_some()).count();
                assert_eq!(exact, 0, "{name}, {levels} halvings, level {}: roots placed exactly", ask.0);
                (cuts, same, more) = (cuts + 1, same + held, more + others);
            }
        }
    }
    println!("{cuts} coarse cuts deep, {same} tiles the same, {more} that the exact cut let go");
    assert!(cuts == 60 && same > 4000 && more < 10, "{cuts} cuts, {same} tiles the same, {more} more");
}

/// ... and by the mesh's own origin, where the drone's numbers are small ones and its face's aren't, the finest levels'
/// are exact still: by how far off the origin the drone was, floats had told them, and a level had no tiles
#[test]
fn a_fine_rung_by_the_meshs_origin_is_cut_exactly() {
    let (mut cuts, mut same) = (0, 0);
    for name in ["sphere_penrose", "darb_torus"] {
        let plain = sub_map(name);
        for (levels, face, at) in [(45, 7, (311, 402)), (60, 400, (0, 0)), (60, 31, (311, 402))] {
            // The mesh moved to have that place at its origin
            let (u, v) = (at.0 as f64 / 1009.0, at.1 as f64 / 1009.0);
            let by = Chart::Flat(&plain.chart).points(&[face as i64], &[u], &[v]).unwrap()[0];
            let mut map = sub_map(name);
            let moved = |p: &[f64; 3]| [0, 1, 2].map(|a| p[a] - by[a]);
            let positions: Vec<[f64; 3]> =
                floats(&map.data["positions"]).chunks_exact(3).map(|p| moved(&[p[0], p[1], p[2]])).collect();
            let corners: Vec<Vec<usize>> = map.data["faces"]
                .as_array()
                .unwrap()
                .iter()
                .map(|f| f.as_array().unwrap().iter().map(|v| v.as_u64().unwrap() as usize).collect())
                .collect();
            map.chart = Bilinear::new(&positions, &corners).unwrap();
            map.search.middle = map.search.middle.iter().map(moved).collect();
            map.faces.middle = map.faces.middle.iter().map(moved).collect();
            let world = world_at(&map, levels, face, at);
            // (the level of about a map unit a tile, and coarser ones)
            let finest = (0..).find(|&d| map.rho * map.rule.shrink_float(d, levels) < 2.0).unwrap();
            for d in [finest, 3 * finest / 4, finest / 2, 1] {
                let (_, held, _) = held_to_exact(&map, &world, levels, (d, 4.0));
                (cuts, same) = (cuts + 1, same + held);
            }
        }
    }
    println!("{cuts} cuts by the origin, {same} tiles the same");
    assert!(cuts == 24 && same > 500, "{cuts} cuts, {same} tiles the same");
}

/// A level's tiles of each face, each as its middle, how far its corners are from that and the corners (in the face's
/// frame, the level's units)
type Outlines = BTreeMap<i64, Vec<([f64; 2], f64, Vec<[f64; 2]>)>>;

fn outlines(map: &SubMap, level: &Kept) -> Outlines {
    let (rule, tiles) = (map.rule, &level.tiles);
    let roots: BTreeMap<i64, (f64, f64)> = level.roots.iter().map(|(&f, r)| (f, rule.ring.xy_float(&r.tau))).collect();
    let mut out = Outlines::new();
    for t in 0..tiles.len() {
        let (kind, root) = (tiles.kind[t] as usize, roots[&tiles.face[t]]);
        let turn = rule.orient[tiles.rot[t] as usize][tiles.mirror[t] as usize];
        let from = [root.0 + level.rel[t][0], root.1 + level.rel[t][1]];
        let place = |(x, y): (f64, f64)| [0, 1].map(|a| from[a] + turn[a][0] * x + turn[a][1] * y);
        let corners = rule.prototile[kind].iter().map(|at| place(rule.ring.xy_float(at))).collect();
        let middle = place((rule.middles[kind][0], rule.middles[kind][1]));
        out.entry(tiles.face[t]).or_default().push((middle, rule.radii[kind], corners));
    }
    out
}

/// Whether a point is on one of a face's tiles, or as good as on it
fn on_a_tile(tiles: &[([f64; 2], f64, Vec<[f64; 2]>)], p: [f64; 2]) -> bool {
    const NEAR: f64 = 1e-3;
    tiles.iter().filter(|(at, reach, _)| (at[0] - p[0]).hypot(at[1] - p[1]) <= reach + NEAR).any(|(_, _, corners)| {
        let corner = |k: usize| [0, 1].map(|a| corners[k % corners.len()][a] - p[a]);
        // (its sides crossed on the way out along x, or one of them by the point: a tile isn't always convex)
        let sides = || (0..corners.len()).map(|k| (corner(k), corner(k + 1)));
        let crossed = sides().filter(|(a, b)| (a[1] > 0.0) != (b[1] > 0.0));
        let crossed = crossed.filter(|(a, b)| a[0] - a[1] * (b[0] - a[0]) / (b[1] - a[1]) > 0.0).count();
        crossed % 2 == 1
            || sides().any(|(a, b)| {
                let way = [b[0] - a[0], b[1] - a[1]];
                let t = -(a[0] * way[0] + a[1] * way[1]) / (way[0].powi(2) + way[1].powi(2));
                (a[0] + t.clamp(0.0, 1.0) * way[0]).hypot(a[1] + t.clamp(0.0, 1.0) * way[1]) < NEAR
            })
    })
}

/// How many points of a smooth map's surface within a window round `foot` were looked at, each held to be on a tile of a
/// level: a grid on every face that near, and points about as close together as the level's tiles where the drone is
fn held_to_surface(map: &SubMap, world: &World, level: &Kept, (foot, window): ([f64; 3], f64), what: &str) -> usize {
    let (chart, frames) = (map.chart(), &map.faces.frames);
    let unit = map.rho * int_float(&world.n);
    let anchor = world.anchor_point(&chart).unwrap().float(&IBig::ONE);
    let middle = [0, 1, 2].map(|a| anchor[a] + foot[a] / unit);
    let small = map.rule.shrink_float(level.d, 0);
    let apart = |a: [f64; 3], b: [f64; 3]| (a[0] - b[0]).hypot(a[1] - b[1]).hypot(a[2] - b[2]);
    let tiles = outlines(map, level);
    let reached = |&f: &usize| apart(map.search.middle[f], middle) - map.search.radius[f] <= window / unit;
    let faces: Vec<usize> = (0..map.mesh.len()).filter(reached).collect();
    let across = if faces.len() > 100 { 5 } else { 20 };
    let mut looked = 0;
    for f in faces {
        let triangle = map.mesh.sides(f) == 3;
        let mut at: Vec<[f64; 2]> = Vec::new();
        for i in 0..=across {
            at.extend((0..=across).map(|j| [i, j].map(|k| k as f64 / across as f64)));
        }
        if f == world.face {
            let (u, v) = (quotient(&world.u, &world.n), quotient(&world.v, &world.n));
            for i in -20..=20 {
                at.extend((-20..=20).map(|j| [u + 0.35 * small * i as f64, v + 0.35 * small * j as f64]));
            }
        }
        at.retain(|&[u, v]| u >= 0.0 && v >= 0.0 && u <= 1.0 && v <= 1.0 && (!triangle || u + v <= 1.0));
        let (us, vs): (Vec<f64>, Vec<f64>) = at.iter().map(|at| (at[0], at[1])).unzip();
        let places = map.asked(|| chart.points(&vec![f as i64; at.len()], &us, &vs)).unwrap();
        for (&[u, v], place) in at.iter().zip(places) {
            if apart(place, middle) < window / unit * (1.0 - 1e-6) {
                let p = [(u + frames.ev_x[f] * v) / small, frames.ev_y[f] * v / small];
                assert!(
                    tiles.get(&(f as i64)).is_some_and(|tiles| on_a_tile(tiles, p)),
                    "{what}: no tile at {u}, {v} of face {f}"
                );
                looked += 1;
            }
        }
    }
    looked
}

/// A smooth map's level 0 too (on the smooth Darb torus 109 ms of one tick at 33 halvings), and shallow the levels split
/// from it, of which only the tiles of faces whose own can come into the window are split: no point of the surface in
/// the window is bare, by whatever corner of its face the drone is
#[test]
fn a_smooth_maps_coarse_rung_is_cut_by_floats() {
    let mut map = sub_map("darb_torus_smooth");
    map.smooth.as_mut().unwrap().chart.vertex_fix = true;
    let (chart, rule) = (map.chart(), map.rule);
    let of = map_of(&map, &chart);
    let (mut cuts, mut looked) = (0, 0);
    // (face 594's first corner has fourteen faces round it)
    let places =
        [(594, (1, 2)), (594, (311, 402)), (1000, (3, 420)), (41, (400, 300)), (1650, (900, 50)), (43, (2, 1))];
    for (k, (face, at)) in places.into_iter().enumerate() {
        for levels in [[8, 33, 300], [FLOAT_N - 1, FLOAT_N, 39]][k % 2] {
            let world = world_at(&map, levels, face, at);
            let here = Here { text: "deep", world: &world, levels };
            let under = map.asked(|| below(&map.mesh, &chart, &map.search, &world, [0.0; 3], None)).unwrap();
            let unit = |d: i64| map.rho * rule.shrink_float(d, levels);
            let mut parent: Option<Arc<Kept>> = None;
            for d in 0..if levels < FLOAT_N { 3 } else { 1 } {
                // (a level 0 and a level 1 as wide as the mesh, as a dive leaves them)
                for &tiles in if d < 2 { &[0.3, 2.4, 9.0, 1e3][..] } else { &[0.3, 2.4, 9.0] } {
                    let window = tiles * unit(d) * 30.0;
                    let what = format!("face {face}, {levels} halvings, level {d} for {tiles} of its tiles");
                    let cut =
                        map.asked(|| sub_ground::cut_level(&of, &here, &under, parent.clone(), d, window, under.foot));
                    let cut = cut.unwrap();
                    assert!(cut.roots.values().all(|root| levels < FLOAT_N || root.placed.is_none()), "{what}: exact");
                    let covers = cut.covers([0.0; 3], 1.0, under.foot, window * (1.0 - 1e-9));
                    assert!(covers || tiles > 9.0, "{what}: {:e} covered of {window:e}", cut.window);
                    (cuts, looked) = (
                        cuts + 1,
                        looked + held_to_surface(&map, &world, &cut, (under.foot, cut.window.min(window)), &what),
                    );
                    if tiles > 9.0 {
                        parent = Some(Arc::new(cut));
                    }
                }
            }
        }
    }
    println!("{cuts} coarse cuts of a smooth map, {looked} points of its surface in their windows");
    assert!(cuts == 114 && looked > 100_000, "{cuts} cuts, {looked} points");
}

/// The faces that come within a reach of a point (sub_ground::faces_within(): the host cuts a level near the foot on no
/// other): every face with a point of its own there is one, however deep, and those well past it aren't
#[test]
fn every_face_within_reach_is_told() {
    let (mut inside, mut out) = (0, 0);
    for name in ["sphere_penrose", "darb_torus", "darb_torus_smooth"] {
        let mut map = sub_map(name);
        if let Some(smooth) = map.smooth.as_mut() {
            smooth.chart.vertex_fix = true;
        }
        let (chart, count) = (map.chart(), map.mesh.len());
        let of = map_of(&map, &chart);
        for (k, levels) in [0, 5, 13, 23, 33, 300, 1023, 1024, 1100].into_iter().enumerate() {
            let world = world_at(&map, levels, (977 * k + 5) % count, [(311, 402), (3, 420), (2, 5)][k % 3]);
            let here = Here { text: "deep", world: &world, levels };
            let deep = map.asked(|| keep::World::of(&world, &chart, levels)).unwrap();
            let (unit, anchor) = (map.rho * int_float(&world.n), deep.anchor.float(&IBig::ONE));
            // (a few points of each face, and its corners)
            let at = [[0.0, 0.0], [1.0, 0.0], [0.0, 1.0], [0.3, 0.3], [0.5, 0.5], [0.1, 0.8]];
            let faces: Vec<i64> = (0..count as i64).flat_map(|f| [f; 6]).collect();
            let [us, vs] = [0, 1].map(|a| (0..count).flat_map(|_| at.map(|at| at[a])).collect::<Vec<f64>>());
            let places = map.asked_ahead(|| chart.points(&faces, &us, &vs)).unwrap();
            let size = map.faces.radius[0] * unit;
            // (from 1,024 halvings down the mesh is past a float's range, and only a sight's own reach is asked for)
            let asks = [(0.5 * size, [0.0; 3]), (3.0 * size, [0.2 * size, 0.0, -0.3 * size]), (10.0, [0.0; 3])];
            for (reach, foot) in asks.into_iter().filter(|(reach, _)| reach.is_finite()) {
                let within = map.asked(|| sub_ground::faces_within(&of, &here, foot, reach)).unwrap();
                assert!(within[world.face] || foot != [0.0; 3], "{name}, {levels} halvings: not the drone's own face");
                for (f, place) in faces.iter().zip(&places) {
                    let way: [f64; 3] = std::array::from_fn(|a| unit * (place[a] - anchor[a]) - foot[a]);
                    let off = way[0].hypot(way[1]).hypot(way[2]);
                    let f = *f as usize;
                    assert!(within[f] || off > reach, "{name}, {levels} halvings: face {f}, {off:e} off of {reach:e}");
                    inside += usize::from(off <= reach);
                }
                out += within.iter().filter(|within| !**within).count();
            }
        }
    }
    println!("{inside} points within reach on faces told, {out} faces told out of it");
    assert!(inside > 2000 && out > 50_000, "{inside} points within reach, {out} faces out of it");
}

/// A face of a rung with no tile near a box (sub_ground::tiles_near(): the host neither measures nor cuts those) has
/// none of the level's tiles in it nor in any smaller one: no point of a tile, and near() cuts nothing of tiles covered
/// whole
#[test]
fn a_face_with_no_tile_near_a_box_has_none_in_it() {
    let (mut bare, mut held, mut looked) = (0, 0, 0);
    for name in ["sphere_penrose", "darb_torus"] {
        let map = sub_map(name);
        let chart = Chart::Flat(&map.chart);
        let of = map_of(&map, &chart);
        let rule = map.rule;
        // (each kind's tile as one bar: a ring of its own reach round its middle, all of the tile inside)
        let ring = |kind: usize, share: f64| {
            (0..12).map(move |k| {
                let (sin, cos) = (std::f64::consts::TAU * k as f64 / 12.0).sin_cos();
                [
                    rule.middles[kind][0] + share * rule.radii[kind] * cos,
                    rule.middles[kind][1] + share * rule.radii[kind] * sin,
                ]
            })
        };
        let whole: Vec<LevelBars> = (0..rule.radii.len())
            .flat_map(|kind| [false, true].map(|mirror| (kind, mirror)))
            .map(|(kind, mirror)| LevelBars {
                kind: kind as i64,
                mirror,
                polygons: ring(kind, 0.999).flatten().collect(),
                counts: vec![12],
                codes: vec![0],
                width: 12,
                span: 2.0 * rule.radii[kind],
                probe: vec![0],
            })
            .collect();
        let runs = read("levels.json");
        for run in runs["runs"].as_array().unwrap().iter().filter(|run| run["map"] == name) {
            for text in run["worlds"].as_array().unwrap().iter().map(|t| t.as_str().unwrap()) {
                let (levels, world) = World::from_text(text, map.rho, 2, &map.mesh).unwrap();
                let here = Here { text, world: &world, levels };
                for ask in run["ops"].as_array().unwrap().iter().filter(|op| op["op"] == "tiles") {
                    let (d, foot) = (ask["d"].as_i64().unwrap(), point(&ask["center"]));
                    if d < 1 {
                        continue;
                    }
                    let unit = |d: i64| map.rho * rule.shrink_float(d, levels);
                    let window = 12.0 * unit(d);
                    let under = below(&map.mesh, &chart, &map.search, &world, foot, None).unwrap();
                    let foot = under.foot.map(|x| x * map.rho);
                    let (store, need) = (Levels::default(), 12.0 * unit(d - 1) + 2.0 * window);
                    store.kept_levels(&of, &here, &under, d - 1, foot, &|_| need, Some(d - 1)).unwrap();
                    let Some(parent) = store.kept(&of, &here, d - 1, foot, need).unwrap() else { continue };
                    let rung = sub_ground::cut_rung(&of, &here, &under, Some(parent), d, window, foot).unwrap();
                    let tiles = &rung.level.tiles;
                    for face in &rung.faces {
                        // (round the foot, and off the level's tiles by more and more)
                        let under = sub_ground::from_root(face, foot);
                        let places = [0.0, 9.0, 13.0, 17.0, 25.0]
                            .into_iter()
                            .flat_map(|off| [[off, 0.0], [0.0, off], [-off, 0.0], [0.0, -off]])
                            .map(|off| [under[0] + off[0], under[1] + off[1]]);
                        for (at, half) in places.flat_map(|at| [0.5, 1.0, 2.0, 4.0, 8.0].map(|half| (at, half))) {
                            looked += 1;
                            if sub_ground::tiles_near(rule, &rung, face, at, &Square::plain(half)) {
                                held += 1;
                                continue;
                            }
                            bare += 1;
                            for &t in &face.rows {
                                let turn = rule.orient[tiles.rot[t] as usize][tiles.mirror[t] as usize];
                                for p in ring(tiles.kind[t] as usize, 1.0) {
                                    let off = [0, 1]
                                        .map(|a| rung.level.rel[t][a] + turn[a][0] * p[0] + turn[a][1] * p[1] - at[a]);
                                    assert!(
                                        off[0].abs() > half || off[1].abs() > half,
                                        "{name} level {d}, face {}: a tile's point {off:?} in the box of {half}",
                                        face.face
                                    );
                                }
                            }
                            for half in [half, 0.3 * half] {
                                let (square, fine) = (Square::plain(half), 0.1 * half);
                                let near =
                                    sub_ground::near(rule, &rung, face, &whole, None, -1.0, 1.0, at, &square, fine);
                                assert!(
                                    near.is_none_or(|near| near.sizes.is_empty()),
                                    "{name} level {d}, face {}: tiles in the box of {half}",
                                    face.face
                                );
                            }
                        }
                    }
                }
            }
        }
    }
    println!("{looked} boxes: {held} with tiles near them, {bare} with none");
    assert!(held > 100 && bare > 100, "{held} boxes with tiles near them, {bare} with none");
}
