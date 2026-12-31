//! A smooth rule map opened deep, no level above kept from a dive there, has its ground wherever that is: on the ends of
//! a long box too, which a smooth surface draws in so far that they're out of the ball round their own corners. Level 0
//! took its faces by those balls, and there it lacked the face the drone was over: every level cut from it was bare
//! (26 December 2026, found by random dives over Penrose maps: 3 of 3,000).

mod common;

use common::levels::tiled;
use common::plain::{FINE, Plain, whole};
use common::{Dice, Mesh, cells, cube, length, less, made};
use dashu::integer::IBig;
use eternal_return_engine::below::{World, below};
use eternal_return_engine::levels::{Here, Levels};
use eternal_return_engine::sub_ground::{self, ZeroPlaces};
use eternal_return_surface::floor::Look;
use eternal_return_surface::flown::{Ask, Flown};
use eternal_return_surface::laid::Laid;
use eternal_return_surface::{Surface, world_text};
use serde_json::json;
use std::collections::BTreeMap;
use std::sync::Arc;

/// A box ten times as long as it's wide, its ends each a face
fn stick() -> Mesh {
    let (points, faces) = cube();
    (points.into_iter().map(|[x, y, z]| [x, 0.1 * y, 0.1 * z]).collect(), faces)
}

/// Penrose's rhombs on it, smooth, its world so many halvings deep at a place of a face
fn opened(face: usize, halvings: usize, uv: [f64; 2]) -> Surface {
    let on = |text: &str| {
        let mut data = cells(&stick(), "catmull_clark", text, 2);
        data["rule"] = json!({"name": "penrose"});
        data["motif"] = json!({"style": "hankin54", "half_width": 0.03, "outline": 0.2});
        data["faces"] = json!({"rhomb_kind": [1, 1, 1, 1, 1, 1]});
        made(data)
    };
    let n = IBig::ONE << halvings;
    let [i, j] = uv.map(|x| IBig::from((x * (halvings as f64).exp2()) as i64));
    on(&world_text(halvings as i64, &on("0 0 0 0 0").mesh.key(face, &i, &j, &n)))
}

/// How far the nearest bar's corner of a level drawn is from a point (the level's middle and scale given)
fn nearest(laid: &Laid, middle: [f64; 3], scale: f64, p: [f64; 3]) -> f64 {
    let at = |v: &[f32]| [0, 1, 2].map(|k| middle[k] + scale * f64::from(v[k]));
    laid.vertices.chunks_exact(3).map(|v| length(less(at(v), p))).fold(f64::INFINITY, f64::min)
}

#[test]
fn a_smooth_rule_map_opened_deep_has_its_ground() {
    let look = Look { focal: 20.0, half_width: 0.03, outline: 0.2, radius: 8.0, min_bar_px: 2.0, fade: vec![1.5, 3.0] };
    let mut levels = 0;
    for (face, halvings) in (0..6).flat_map(|face| [3, 6, 9, 13, 18, 23, 24, 30].map(|halvings| (face, halvings))) {
        let map = Arc::new(opened(face, halvings, [0.4, 0.3]));
        let what = format!("face {face}, {halvings} halvings");
        let up = map.asked(|| map.chart().normal(face, 0.4, 0.3)).unwrap();
        // The floor a flight draws first (Blender's; the game's builds are the same)
        let mut flown = Flown::new(map.clone());
        let ask = Ask {
            text: &map.text,
            camera: up.map(|x| 0.8 * x),
            view: 8.0,
            window: 1.25,
            cells: 4.0,
            look: Some(&look),
            now: 0.1,
            first: true,
            workers: false,
            budget: 60.0,
        };
        let drawn = flown.tick(&ask).unwrap().levels.unwrap();
        let laid: BTreeMap<i64, Laid> = drawn.written.into_iter().filter_map(|(d, _, laid)| Some((d, laid?))).collect();
        assert!(!drawn.places.is_empty(), "{what}: no levels");
        for (d, middle, scale) in drawn.places {
            // (a tile is as long as the face's longest side at most, so many times shorter a level)
            let tile = 2.0 * (halvings as f64).exp2() * ((1.0 + 5f64.sqrt()) / 2.0).powi(-(d as i32));
            let off = laid.get(&d).map_or(f64::INFINITY, |laid| nearest(laid, middle, scale, [0.0; 3]));
            assert!(off < 2.0 * tile, "{what}, level {d}: no bar nearer than {off}, tiles {tile} long");
            levels += 1;
        }
        // The game's level 0, cut for a window far smaller than the face
        let chart = map.chart();
        let (depth, world) = World::from_text(&map.text, map.rho, 2, &map.mesh).unwrap();
        let below = map.asked(|| below(&map.mesh, &chart, &map.search, &world, ask.camera, None)).unwrap();
        let (of, here) = (map.levels_map(&chart).unwrap(), Here { text: &map.text, world: &world, levels: depth });
        if halvings < 24 {
            let cut = || sub_ground::cut_zero(&of, &here, &mut ZeroPlaces::default(), 1.5, below.foot);
            let rung = map.asked(cut).unwrap();
            let own = rung.faces.iter().any(|on| on.face == below.face as i64);
            assert!(own, "{what}: level 0 lacks the drone's own face");
        }
    }
    assert!(levels > 100, "{levels} levels looked at");
}

/// A square with so many small boxes a side standing over it, none of them joined to it
fn town(side: usize) -> Mesh {
    let (mut points, mut faces) =
        (vec![[-1.0, -1.0, 0.0], [1.0, -1.0, 0.0], [1.0, 1.0, 0.0], [-1.0, 1.0, 0.0]], vec![]);
    faces.push(vec![0, 1, 2, 3]);
    let (corners, sides) = cube();
    let step = 1.8 / side as f64;
    for (i, j) in (0..side).flat_map(|i| (0..side).map(move |j| (i as f64, j as f64))) {
        let first = points.len();
        let place = [step * (i + 0.5) - 0.9, step * (j + 0.5) - 0.9, 0.3 * step];
        points.extend(corners.iter().map(|p| [0, 1, 2].map(|k| place[k] + 0.25 * step * p[k])));
        faces.extend(sides.iter().map(|side| side.iter().map(|c| c + first).collect::<Vec<_>>()));
    }
    (points, faces)
}

/// A level holds the tiles of every face as far as it says it covers. One opened deep some way from a corner is cut round
/// the drone for several times the window asked, and on a flat map the faces round that corner that were past three of
/// them weren't in it: a drone that came there, or climbed, flew over a hole (27 December 2026, found by random dives:
/// 1 of 1,300, on a folded box: four of the six faces round its corner bare). Nor was a narrow face beside a wide one,
/// nor, after a climb of a thousand halvings, more than the few tiles round the drone
#[test]
fn a_level_holds_every_face_as_far_as_it_says() {
    let (folded, faces) = cube();
    // (thin, as the sides of a folded box are: each face as far away as the next)
    let folded: Mesh = (folded.into_iter().map(|[x, y, z]| [x, y, 0.4 * z]).collect(), faces);
    let across = [-1.0, 0.0, 0.01, 1.01];
    let narrow: Mesh = (
        [0.0, 1.0].into_iter().flat_map(|y| across.map(|x| [x, y, 0.0])).collect(),
        (0..3).map(|k| vec![k, k + 1, k + 5, k + 4]).collect(),
    );
    // (more parts than a cut looks for past the window asked; and more faces of one part, all as near)
    let round: Vec<[f64; 2]> = common::regular(256).into_iter().map(|[x, y]| [0.2 * x, 0.2 * y]).collect();
    let (town, mut pipe) = (town(7), common::prism(&round, true));
    pipe.1.truncate(round.len());
    let few = |[i, j]: [i64; 2]| [i, j].map(IBig::from);
    let share = |x: [f64; 2]| x.map(|x| IBig::from((x * 30f64.exp2()) as i64));
    let near = |bits: usize| [9, 14].map(|x| IBig::from(x) << (bits - 4));
    // The mesh and the chart, how deep and the place there, the window asked, and by how many halvings deeper it's opened
    // and climbed from
    let cases = [
        (&folded, "bilinear", 30, few([9, 14]), 2.0, 0),
        (&folded, "bilinear", 30, few([3, 11]), 1.0, 0),
        (&folded, "bilinear", 30, few([900, 1400]), 2.0, 0),
        (&folded, "bilinear", 30, few([30_000_000, 5]), 5.0, 0),
        (&folded, "catmull_clark", 30, few([9, 14]), 2.0, 0),
        (&folded, "catmull_clark", 30, few([900, 1400]), 2.0, 0),
        (&folded, "catmull_clark", 30, few([30_000_000, 5]), 5.0, 0),
        (&narrow, "bilinear", 30, share([0.98, 0.37]), 2.0, 0),
        (&town, "bilinear", 30, share([0.501, 0.37]), 2.0, 0),
        (&pipe, "bilinear", 30, share([0.4, 0.5]), 2.0, 0),
        (&folded, "bilinear", 60, near(50), 2.0, 950),
        (&folded, "bilinear", 440, near(10), 2.0, 600),
        (&folded, "bilinear", 60, near(40), 2.0, 1040),
        (&folded, "bilinear", 60, near(40), 2.0, 1100),
    ];
    let dice = &mut Dice::new(1);
    for (case, (mesh, chart, depth, [i, j], window, climbed)) in cases.into_iter().enumerate() {
        let on = |text: &str| made(common::odd::ruled(mesh, chart, text, "penrose"));
        let at = |up: usize| {
            let [i, j, n] = [&i, &j, &(IBig::ONE << depth)].map(|x| x << up);
            on(&world_text((depth + up) as i64, &on("0 0 0 0 0").mesh.key(0, &i, &j, &n)))
        };
        let (deep, map) = (at(climbed), at(0));
        let kept = Levels::default();
        for (map, opened) in [(&deep, true), (&map, false)] {
            let (levels, world) = World::from_text(&map.text, map.rho, 2, &map.mesh).unwrap();
            let chart_of = map.chart();
            let (of, here) = (map.levels_map(&chart_of).unwrap(), Here { text: &map.text, world: &world, levels });
            if opened {
                // (down to tiles some four cells long)
                let finest = (levels as f64 / ((1.0 + 5f64.sqrt()) / 2.0).log2()) as i64 - 3;
                map.asked(|| kept.tiles(&of, &here, finest, [0.0; 3], window, 0.0)).unwrap();
                continue;
            }
            let (mut looked, plain) = (0, Plain::of(map, &world));
            let bases = plain.round(&(0, &world.u << FINE, &world.v << FINE));
            for d in 0..=(1.4 * levels as f64) as i64 - 2 {
                let level = map.asked(|| kept.level(&of, &here, d)).unwrap().expect("a level kept");
                // (a world is some 10^18 cells wide at most)
                let covers = level.window.min(1e20);
                for base in bases.iter().filter(|base| length(plain.place(base)) < 0.8 * covers) {
                    let steps = plain.steps(base);
                    for _ in 0..4 {
                        let to = |step: f64, by: f64| whole(by * 0.5 * covers / step * (FINE as f64).exp2());
                        let (a, b) = (dice.roll() - 0.5, dice.roll() - 0.5);
                        let spot = plain.clipped((base.0, &base.1 + to(steps[0], a), &base.2 + to(steps[1], b)));
                        let away = length(plain.place(&spot));
                        if away < 0.9 * covers {
                            let there = tiled(&of, &level, spot.0, &plain.share(&spot));
                            let what = format!("case {case}, level {d}");
                            assert!(
                                there,
                                "{what}: no tile {away:.1} off on face {}, of {covers:.1} it covers",
                                spot.0
                            );
                            looked += 1;
                        }
                    }
                }
            }
            // (or the levels are all cut again every few halvings of a climb: a many-sided pipe's stood 30 ms, 1,000 down)
            let wide =
                map.asked(|| kept.level(&of, &here, 0)).unwrap().expect("level 0").window / (depth as f64).exp2();
            assert!(wide > 1e-3 || !chart_of.flat() || climbed > 0, "case {case}: level 0 covers {wide:e} of a face");
            // (climbed from past a float's range, a level says it covers next to nothing, and is cut again when asked)
            assert!(looked > 100 || climbed > 1023, "case {case}: {looked} places looked at");
        }
    }
}

/// A small cube on the end of a slab: its outer face stands out of a smooth surface many times as big for its size as
/// those round it
fn knob() -> Mesh {
    let at = |xs: [f64; 2], ys: [f64; 2], zs: [f64; 2]| {
        [[0, 0, 0], [0, 0, 1], [0, 1, 1], [0, 1, 0], [1, 0, 0], [1, 0, 1], [1, 1, 1], [1, 1, 0]]
            .map(|[x, y, z]: [usize; 3]| [xs[x], ys[y], zs[z]])
    };
    let (slab, end) = (at([0.0, 0.4], [0.0, 0.1], [1.0, 1.1]), at([0.4, 0.5], [0.0, 0.1], [1.0, 1.1]));
    let top = at([0.0, 0.4], [0.0, 0.1], [1.1, 2.1]);
    let points = [&slab[..], &[1, 2, 6, 5].map(|k| top[k]), &end[4..]].concat();
    let faces = [
        [0, 1, 2, 3],
        [0, 4, 5, 1],
        [3, 2, 6, 7],
        [0, 3, 7, 4],
        [1, 8, 9, 2],
        [5, 6, 10, 11],
        [1, 5, 11, 8],
        [2, 9, 10, 6],
        [8, 11, 10, 9],
        [12, 15, 14, 13],
        [4, 12, 13, 5],
        [7, 6, 14, 15],
        [4, 7, 15, 12],
        [5, 13, 14, 6],
    ];
    (points, faces.map(|f| f.to_vec()).to_vec())
}

/// A tile cut to its face is under the drone wherever its own middle is. A Darb-i Imam decagon lies over many faces of a
/// small level, its middle far past the sides of some, where the polynomials of a smooth face go anywhere: by where that
/// came out on the map a tile right under the drone was too far off to be kept, and there the level had no floor, nor
/// any cut from it (31 December 2026, found by random dives: 1 of 21,000)
#[test]
fn a_big_tiles_far_off_middle_leaves_no_face_bare() {
    let (mut bare, mut looked) = (Vec::new(), 0);
    for (face, turned) in (0..14).flat_map(|face| (0..4).map(move |turned| (face, turned))) {
        let (points, mut faces) = knob();
        faces.iter_mut().for_each(|f| f.rotate_left(turned));
        let on =
            |text: &str| made(common::odd::ruled(&(points.clone(), faces.clone()), "catmull_clark", text, "darb_imam"));
        let half = IBig::from(1 << 5);
        let map = on(&world_text(6, &on("0 0 0 0 0").mesh.key(face, &half, &half, &IBig::from(1 << 6))));
        let (levels, world) = World::from_text(&map.text, map.rho, 2, &map.mesh).unwrap();
        let chart = map.chart();
        let (of, here) = (map.levels_map(&chart).unwrap(), Here { text: &map.text, world: &world, levels });
        let finest = (levels as f64 / of.rule.loop_factor.log2()) as i64;
        let kept = Levels::default();
        map.asked(|| kept.tiles(&of, &here, finest, [0.0; 3], 3.0, 0.0)).unwrap();
        let share = Plain::of(&map, &world).share(&(world.face, &world.u << FINE, &world.v << FINE));
        for d in 0..=finest {
            let Some(level) = kept.get(d) else { continue };
            looked += 1;
            if !tiled(&of, &level, face, &share) {
                bare.push(format!("face {face} turned {turned}, level {d}: no tile"));
            }
        }
    }
    assert!(looked > 100 && bare.is_empty(), "{} of {looked}: {bare:?}", bare.len());
}
