//! A rule map's levels as the game draws them from its faces' models (a rule's tiles: the fine ones as supertiles, a coarse
//! one cut near the foot), held to the surface: every tile's place there worked out exactly.

#![allow(dead_code)]

use super::plain::{Plain, dot};
use super::{Dice, V3, length, less};
use dashu::integer::IBig;
use dashu::rational::RBig;
use eternal_tide_engine::below::{World, below};
use eternal_tide_engine::ground::Square;
use eternal_tide_engine::keep::{Center, place_from_root};
use eternal_tide_engine::kept::Kept;
use eternal_tide_engine::levels::{Here, Map};
use eternal_tide_engine::numbers::{float_rational, quotient};
use eternal_tide_engine::sub_ground::{self, RungFace};
use eternal_tide_engine::tick::GIANT;
use eternal_tide_surface::Surface;
use std::collections::HashMap;
use std::f64::consts::TAU;

/// How far the drone sees and how high it is (map units); what a bar may stray of its distance, as the game has it
/// (sub_patches.rs)
pub const SIGHT: f64 = 12.0;
pub const HEIGHT: f64 = 1.5;
pub const FLAT: f64 = 0.25 * 0.002;
/// A level is drawn as supertiles where the sight is so many of its tiles' radii or more, and so many tiles out at most
const SUPER_LEAST: f64 = 2.5;
const SUPER_MOST: f64 = 12.0;
/// How many ticks a level is looked at after: most have settled in two
const TICKS: usize = 6;
/// How far off the surface a tile may be, a share of its distance, whatever it may be off along it
const OFF: f64 = 0.02;

/// A level as it was found: how many map units a tile is, whether it may be drawn as supertiles and cut near the foot,
/// and how many of its tiles' places in sight are on the face the drone is over and on others
pub struct Seen {
    pub unit: f64,
    pub whole: bool,
    pub near: bool,
    pub own: usize,
    pub others: usize,
}

/// Every level of the map as the game would draw it from its faces' models with the drone at p: those that stray from
/// the surface no more than a bar may have each tile's place within `share` of how far it is (and within [`OFF`] of that
/// off the surface: along it a bar only slides), or what's wrong with one.
/// With dice, points picked by them in what each level holds have a tile over them too
pub fn look(map: &Surface, depth: usize, p: V3, share: f64, mut dice: Option<&mut Dice>) -> Result<Vec<Seen>, String> {
    let chart = map.chart();
    let told = |e| format!("{e:?}");
    let (_, world) = World::from_text(&map.text, map.rho, 2, &map.mesh).unwrap();
    let of = map.levels_map(&chart).unwrap();
    let rule = of.rule;
    let under = map.asked(|| below(&map.mesh, &chart, &map.search, &world, p, None)).map_err(told)?;
    let here = Here { text: &map.text, world: &world, levels: depth as i64 };
    let point_below = map.asked(|| sub_ground::below_seen(&of, &here, &under)).unwrap().unwrap();
    let unit = |d: i64| map.rho * rule.shrink_float(d, depth as i64);
    let (mut found, mut parent) = (Vec::new(), None);
    for d in (0..).take_while(|&d| unit(d) > 0.4) {
        let unit = unit(d);
        // (too big to be drawn any more)
        let giant = unit > GIANT;
        let small = rule.shrink_float(d, 0) < sub_ground::FIT_LEAST;
        // (wide enough for the finer ones' too)
        let window = (SIGHT + 11.0 * unit).min(1e7);
        let mut rung = map
            .asked(|| sub_ground::cut_rung(&of, &here, &under, parent.clone(), d, window, under.foot))
            .map_err(|e| format!("level {d}: {e:?}"))?;
        if rung.level.tiles.is_empty() {
            return Err(format!("BARE level {d} ({unit:.1} a tile) has no tiles"));
        }
        let whole_rung = rung.clone();
        let level = rung.level.clone();
        // The level drawn as supertiles from this rung's faces, some levels down (levels_down()): how long its tiles are,
        // how far out it's drawn (a level unit of the rung's), more where a face is squeezed, and how far its tiles may
        // stray there; none where the sight is too few of them. And one cut near the foot is this rung's own
        let grown = rule.loop_factor.powi(if rule.loop_factor > 4.0 { 1 } else { 3 });
        let tile = rule.radii.iter().copied().fold(0.0, f64::max);
        let across = SIGHT * grown / unit;
        let as_supers = across >= SUPER_LEAST * tile;
        let stretch = rung.faces.iter().map(|face| narrow(face, unit)).fold(1.0, f64::max);
        let radius = (across * stretch + tile).min(SUPER_MOST);
        let (supers_reach, supers_flat) =
            ((radius + tile) / grown, FLAT * ((radius + tile) * unit / grown).max(HEIGHT));
        let (mut stray, mut near_stray, mut worst) = (0.0f64, 0.0f64, [0.0f64; 2]);
        let (mut own, mut others) = (0, 0);
        for face in rung.faces.iter_mut() {
            let root = &level.roots[&face.face];
            let over = face.face as usize == under.face;
            let exact = over.then(|| sub_ground::below_at(rule, &point_below, root, d));
            let place = |face: &RungFace| exact.unwrap_or_else(|| sub_ground::from_root(face, under.foot));
            for ticks in [1, TICKS - 1] {
                let was = face.about;
                // (in its first tick, and tick by tick till it has settled, a face beside the drone's own finding the foot
                // by the model it had the tick before: how far it strays, and how far out it's drawn so; not at all where
                // the drone is further than that off the face)
                let (mut off, mut out_to) = (0.0, 0.0);
                for _ in 0..ticks {
                    let at = place(face);
                    let on = face.on_face(at);
                    (off, out_to) = (0.0, 0.0);
                    if as_supers && (at[0] - on[0]).hypot(at[1] - on[1]) <= supers_reach {
                        let fit = || {
                            sub_ground::fitted_by(
                                &of,
                                &level,
                                &mut *face,
                                at,
                                over,
                                under.foot,
                                supers_reach,
                                FLAT * HEIGHT,
                                over,
                            )
                        };
                        (off, out_to) = (map.asked(fit).unwrap(), radius / grown);
                    }
                }
                stray = stray.max(off);
                let at = match exact {
                    Some(at) => at,
                    None => map.asked(|| sub_ground::foot_on(&of, &level, face, under.foot, FLAT * HEIGHT)).unwrap(),
                };
                let point = over.then_some(under.foot);
                let local = map.asked(|| sub_ground::local(&of, &level, face, at, point)).unwrap();
                // (its box, out to its corners: as wide as the sight and a quarter in the map)
                let boxed = |tangents: [V3; 2]| Square::on_map(&tangents, 1.25 * SIGHT, 5.0 * SIGHT / unit);
                let corners = boxed(local.frame).wider(2f64.sqrt());
                let in_box = |q: [f64; 2]| {
                    let off = corners.at([q[0] - at[0], q[1] - at[1]]);
                    off[0].hypot(off[1]) <= corners.half
                };
                let near_tiles =
                    [Square::plain(5.0 * SIGHT / unit), boxed(face.tangents_at(face.on_face(at))).wider(2.0)]
                        .iter()
                        .any(|square| sub_ground::tiles_near(rule, &whole_rung, face, at, square));
                if near_tiles {
                    let off = map.asked(|| sub_ground::local_stray(&of, &level, &local, at, &corners)).unwrap();
                    near_stray = near_stray.max(off);
                }
                if ticks > 1 && face.about == was {
                    continue;
                }
                // The cut's box is where the foot is: no point of the face out of it, as far from its middle as the foot is,
                // lies by the foot. (Where a tile is a millionth of the face: of bigger ones it's looked for by one model of
                // much of the face, and at 1 of 1,000 places, among folds, that has it half a box off)
                let on = local.on_face(at);
                let to_foot = |q: [f64; 2]| {
                    let (truth, ..) = place_of(map, &world, &of, &level, depth, face.face, q)?;
                    Some(length(less(truth, under.foot)))
                };
                let far = if near_tiles && !over { to_foot(on).unwrap_or(0.0) } else { 0.0 };
                for k in (0..16).filter(|_| far > 1.5 * SIGHT && !giant && small) {
                    let way = [(k as f64 * TAU / 16.0).cos(), (k as f64 * TAU / 16.0).sin()];
                    let [a, b] = local.tangents_at(on);
                    let step = far / length([0, 1, 2].map(|i| way[0] * a[i] + way[1] * b[i]));
                    let q = [on[0] + step * way[0], on[1] + step * way[1]];
                    if !in_box(q) && to_foot(q).is_some_and(|there| there < (0.5 * far).min(SIGHT)) {
                        return Err(format!(
                            "CUT level {d} ({unit:.1} a tile): cut {far:.1} from the foot, which is on it"
                        ));
                    }
                }
                // The tiles' places on the face
                // (and those of the supertiles', far smaller: so many points round the drone's own place as far as they
                // go)
                let round = (0..if out_to > 0.0 { 48 } else { 0 }).map(|k| {
                    let (way, far) = (k as f64 * 2.4, out_to * ((k as f64 + 0.5) / 48.0).sqrt());
                    [at[0] + far * way.cos(), at[1] + far * way.sin()]
                });
                let tiles = face.rows.iter().step_by(1 + face.rows.len() / 500).map(|&t| level.rel[t]);
                for q in tiles.chain(round).chain(exact) {
                    let Some((truth, ..)) = place_of(map, &world, &of, &level, depth, face.face, q) else { continue };
                    let far = length(less(truth, under.foot));
                    let apart = |p: [f64; 2]| (q[0] - p[0]).hypot(q[1] - p[1]);
                    let ways = [(&*face, apart(at) <= out_to), (&local, near_tiles && in_box(q))];
                    if far > SIGHT || !ways.iter().any(|(_, drawn)| *drawn) {
                        continue;
                    }
                    *(if over { &mut own } else { &mut others }) += 1;
                    for (most, (model, _)) in worst.iter_mut().zip(ways).filter(|(_, (_, drawn))| *drawn) {
                        let on = model.surface_at(q);
                        let off = less([0, 1, 2].map(|k| on[k] + model.place[k]), truth);
                        let [a, b] = model.tangents_at(q);
                        let up = [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
                        let rise = dot(off, up).abs() / length(up);
                        let off = length(off).max(rise * share / share.min(OFF));
                        *most = most.max(off / far.max(HEIGHT));
                    }
                }
            }
        }
        let mut drawn = [false; 2];
        let ways = [
            ("as supertiles", as_supers && stray <= supers_flat, worst[0]),
            ("cut near", near_stray <= FLAT * SIGHT, worst[1]),
        ];
        for (drawn, (way, flat, worst)) in drawn.iter_mut().zip(ways) {
            *drawn = flat;
            if *drawn && !giant && !(worst < share) {
                return Err(format!("TILE level {d} ({unit:.1} a tile), {way}: {worst:.3} of its distance off"));
            }
        }
        let [whole, near] = drawn;
        if let Some(dice) = dice.as_mut() {
            let plain = Plain::of(map, &world);
            for _ in 0..4 {
                let far = if dice.roll() < 0.5 { SIGHT } else { window };
                let spot = plain.anywhere(&(under.face, under.base.0.clone(), under.base.1.clone()), far, dice);
                let away = length(less(plain.place(&spot), under.foot));
                if away < 0.99 * window.min(level.window) && !tiled(&of, &level, spot.0, &plain.share(&spot)) {
                    return Err(format!(
                        "BARE level {d} ({unit:.1} a tile): no tile {away:.3} from the foot on face {}, {window:.3} asked for",
                        spot.0
                    ));
                }
            }
        }
        found.push(Seen { unit, whole, near, own, others });
        parent = Some(level);
    }
    Ok(found)
}

/// Where the corners of a level's tiles are (map units from the world's anchor), each with its face and its (u, v)
/// there, and how long its tiles' sides from it are in the mean, for each unit of the tiling's plane. A half rhomb's
/// third side is the rhomb's middle, where no frame goes: it doesn't count (on a bent face it's often stretched more,
/// and a corner seemed to be of 12% bigger tiles than its frames are: place 770003120, 31 December 2026)
pub fn corners(map: &Surface, world: &World, of: &Map, level: &Kept, depth: usize) -> Vec<(Corner, f64)> {
    let (rule, tiles) = (of.rule, &level.tiles);
    let halves = rule.prototile.iter().all(|corners| corners.len() == 3);
    let mut known = HashMap::new();
    let mut found: Vec<(Corner, f64, f64)> = Vec::new();
    for r in 0..tiles.len() {
        let turn = rule.orient[tiles.rot[r] as usize][tiles.mirror[r] as usize];
        let around: Vec<[f64; 2]> = (rule.prototile[tiles.kind[r] as usize].iter())
            .map(|corner| {
                let (x, y) = rule.ring.xy_float(corner);
                [0, 1].map(|a| level.rel[r][a] + turn[a][0] * x + turn[a][1] * y)
            })
            .collect();
        let rows: Vec<Option<usize>> = (around.iter())
            .map(|&q| {
                let near = q.map(|x| (x * 1e3).round() as i64);
                *known.entry((tiles.face[r], near)).or_insert_with(|| {
                    found.push((place_of(map, world, of, level, depth, tiles.face[r], q)?, 0.0, 0.0));
                    Some(found.len() - 1)
                })
            })
            .collect();
        for (k, l) in (0..rows.len()).map(|k| (k, (k + 1) % rows.len())).filter(|&side| !(halves && side == (1, 2))) {
            let Some((a, b)) = rows[k].zip(rows[l]) else { continue };
            let long = length(less(found[a].0.0, found[b].0.0));
            let ideal = (around[k][0] - around[l][0]).hypot(around[k][1] - around[l][1]);
            for row in [a, b] {
                (found[row].1, found[row].2) = (found[row].1 + long, found[row].2 + ideal);
            }
        }
    }
    found.into_iter().filter(|f| f.2 > 0.0).map(|(corner, sum, count)| (corner, sum / count)).collect()
}

/// A corner of a level: where it is (map units from the world's anchor), its face and its (u, v) there
pub type Corner = (V3, usize, [f64; 2]);

/// Where a point of a face's level is, q in the level's units from the face's root:
/// none if it's off the face (by more than a hair of a tile: one on its side is told by floats)
fn place_of(map: &Surface, world: &World, of: &Map, level: &Kept, depth: usize, f: i64, q: [f64; 2]) -> Option<Corner> {
    let small = of.rule.shrink_float(level.d, 0);
    let placed = level.roots[&f].placed.unwrap();
    let (face, frames) = (f as usize, &of.faces.frames);
    let (ex, ey) = (frames.ev_x[face], frames.ev_y[face]);
    let step = [small * (q[0] - q[1] * ex / ey), small * q[1] / ey];
    let uv = [0, 1].map(|a| {
        let [uv, rest, step] = [placed.uv[a], placed.rest[a], step[a]].map(|x| float_rational(x).unwrap());
        uv + rest + step
    });
    let hair = float_rational(1e-6 * small).unwrap();
    let over = &uv[0] + &uv[1] - RBig::ONE;
    let past = map.mesh.sides(face) == 3 && over > hair;
    if past || uv.iter().any(|x| *x < -&hair || *x > RBig::ONE + &hair) {
        return None;
    }
    let m = IBig::ONE << (depth + 40);
    let [i, j] = uv.map(|x| (x * RBig::from(m.clone())).round().max(IBig::ZERO).min(m.clone()));
    let j = if map.mesh.sides(face) == 3 { j.min(&m - &i) } else { j };
    let place = map.asked(|| world.offset_at(&map.chart(), face, &i, &j, &m)).unwrap();
    Some((place.map(|x| x * map.rho), face, [&i, &j].map(|x| quotient(x, &m))))
}

/// Whether a point of a face, at (u, v) of it, is on a tile of a level
pub fn tiled(of: &Map, level: &Kept, face: usize, [u, v]: &[RBig; 2]) -> bool {
    let (rule, tiles) = (of.rule, &level.tiles);
    let Some(root) = level.roots.get(&(face as i64)) else { return false };
    let (x, y) = of.faces.ideal_exact(face, u, v).unwrap();
    let p = place_from_root(rule, &Center { x, y, extra: 0.0 }, &root.tau, &rule.q_grow(level.d));
    (0..tiles.len()).filter(|&r| tiles.face[r] == face as i64).any(|r| {
        let turn = rule.orient[tiles.rot[r] as usize][tiles.mirror[r] as usize];
        let at = |[x, y]: [f64; 2]| [0, 1].map(|a| level.rel[r][a] + turn[a][0] * x + turn[a][1] * y - p[a]);
        let corners: Vec<[f64; 2]> = rule.prototile[tiles.kind[r] as usize]
            .iter()
            .map(|corner| rule.ring.xy_float(corner))
            .map(|(x, y)| at([x, y]))
            .collect();
        // (its sides crossed on the way out along x, or one that it's as good as on: a tile isn't always convex)
        let sides = || (0..corners.len()).map(|k| (corners[k], corners[(k + 1) % corners.len()]));
        let crossed = sides().filter(|(a, b)| (a[1] > 0.0) != (b[1] > 0.0));
        let crossed = crossed.filter(|(a, b)| a[0] - a[1] * (b[0] - a[0]) / (b[1] - a[1]) > 0.0).count();
        crossed % 2 == 1
            || sides().any(|(a, b)| {
                let way = [b[0] - a[0], b[1] - a[1]];
                let t = (-(a[0] * way[0] + a[1] * way[1]) / (way[0].powi(2) + way[1].powi(2))).clamp(0.0, 1.0);
                (a[0] + t * way[0]).hypot(a[1] + t * way[1]) < 1e-3
            })
    })
}

/// How many more of a face's level units the sight is across where the face is squeezed (sub_patches.rs)
pub fn narrow(face: &RungFace, unit: f64) -> f64 {
    let [a, b] = face.frame;
    let c = [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
    (unit * length(a).max(length(b)) / length(c)).clamp(1.0, 4.0)
}
