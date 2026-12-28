//! A map of its own faces, some of them hundreds of times smaller than others: a ball standing over a wide ground, in one
//! mesh. What a level holds and what a build asks is told by the cells where the drone is, and over the ground each of the
//! ball's faces has as many cells as the ground's one (the review of 27 December 2026).

mod common;

use common::odd::{ball, ball_on_ground, patch_in_ground, unlike_shape};
use common::{Dice, Mesh, V3, cells, cube, each_seed, length, less, made};
use dashu::integer::IBig;
use dashu::rational::RBig;
use eternal_return_engine::below::{Below, Elsewhere, Others, World, below, nearest_point_exact, on_faces};
use eternal_return_engine::cells::{Ask, Cells, DOWN, MOST_CELLS, SQUARE, UP, cells as cells_of};
use eternal_return_engine::ground::grounds;
use eternal_return_engine::levels::Levels;
use eternal_return_engine::mesh::MOST_POINTS;
use eternal_return_engine::mesh_giants::GiantShape;
use eternal_return_engine::mesh_pieces::Pieces;
use eternal_return_engine::numbers::{float_rational, int_float};
use eternal_return_engine::own_reach::{Clear, Seen};
use eternal_return_surface::frames::Ground;
use eternal_return_surface::frames_ground::OnSurface;
use eternal_return_surface::{Surface, Today, shape, world_text};
use serde_json::json;
use std::cell::{Cell, OnceCell};
use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};

/// A map of faces up to `most` times as long as others, and a drone over it somewhere, near where they meet as likely as
/// not, however deep: the map, the drone, and what they are
fn unlike(dice: &mut Dice, most: f64) -> (Surface, V3, String) {
    let depth = [3, 5, 8, 12, 20, 33, 60][dice.below(7)];
    let ratio = most.powf(0.3 + 0.7 * dice.roll());
    let (kind, name, mesh) = unlike_shape(dice, ratio);
    let chart = if dice.roll() < if kind == 0 { 0.4 } else { 0.8 } { "bilinear" } else { "catmull_clark" };
    // (a place on one of its faces, half the time by a corner or a side of it)
    let made_at = |text: &str| made(cells(&mesh, chart, text, 2));
    let map = made_at("0 0 0 0 0");
    let f = dice.below(map.mesh.len());
    let near = if dice.roll() < 0.5 { 1.0 } else { (-(dice.roll() * f64::min(depth as f64, 16.0))).exp2() };
    let corner = [[0.0, 0.0], [1.0, 0.0], [0.0, 1.0]][dice.below(3)];
    let uv = corner.map(|x: f64| if x == 0.0 { 0.45 * near * dice.roll() } else { 1.0 - near * dice.roll() });
    // (a triangle's long side: from its corner along it as often as from off it)
    let past = if map.mesh.sides(f) == 3 { (uv[0] + uv[1] - 1.0).max(0.0) } else { 0.0 };
    let uv = uv.map(|x| (x - past).max(0.0));
    let n = IBig::from(1) << depth;
    let [u, v] = uv.map(|x| RBig::from(n.clone()) * float_rational(x).unwrap());
    let (i, j) = nearest_point_exact(map.mesh.sides(f), &u, &v, &n);
    let map = made_at(&world_text(depth as i64, &map.mesh.key(f, &i, &j, &n)));
    let high = (4.0 * dice.roll()).exp2();
    let way = [0; 3].map(|_| 2.0 * dice.roll() - 1.0);
    let drone = way.map(|x| high * map.mesh.sigma_hi(f) * x);
    (map, drone, format!("{name}, {chart}, {} faces {ratio:.0} to 1, {depth} down on face {f} at {uv:?}", mesh.1.len()))
}

/// How many of a test's levels have less than all, so that it's of those
#[derive(Default)]
struct Share([AtomicUsize; 2]);

impl Share {
    fn told(&self, less: bool) {
        self.0[usize::from(less)].fetch_add(1, Relaxed);
    }

    fn at_least(&self, share: f64) {
        let [all, less] = self.0.each_ref().map(|count| count.load(Relaxed));
        assert!(all + less < 50 || less as f64 > share * (all + less) as f64, "{less} levels have less, {all} all");
    }
}

/// A cell as its corners are: its face, kind and square's first corner
type Of = (i64, i8, IBig, IBig);

/// A level's cells, each once
fn told(found: &Cells) -> Result<HashSet<Of>, String> {
    let roots: HashMap<i64, _> = found.roots.iter().map(|root| (root.face as i64, root)).collect();
    let mut cells = HashSet::new();
    for ((&f, &kind), &[i, j]) in found.face.iter().zip(&found.kind).zip(&found.coef) {
        let cell = (f, kind, &roots[&f].i + IBig::from(i), &roots[&f].j + IBig::from(j));
        if !cells.insert(cell.clone()) {
            return Err(format!("TWICE {cell:?}"));
        }
    }
    Ok(cells)
}

/// A floor's level on faces of very unlike sizes, told where it's seen from, has every cell it had but those too far off
/// for their size, from anywhere the eye goes before it's due again
#[test]
fn a_levels_cells_near_enough_to_see_are_all_there() {
    let shares = Share::default();
    each_seed("UNLIKE_CELLS", 80, |seed| {
        let mut dice = Dice::new(seed + 1);
        let (map, drone, what) = unlike(&mut dice, 100.0);
        let chart = map.chart();
        let (levels, world) = World::from_text(&map.text, map.rho, 2, &map.mesh).unwrap();
        let said = |why: String| format!("{what}, the drone at {drone:?}: {why}");
        let under = map.asked(|| below(&map.mesh, &chart, &map.search, &world, drone, None));
        let under = under.map_err(|e| said(format!("{e:?}")))?;
        let level = (levels - dice.below(6) as i64).max(0);
        let (m, scale) = (IBig::from(1) << level as usize, map.rho * ((levels - level) as f64).exp2());
        let least = (0..map.mesh.len()).map(|f| map.mesh.sigma_lo(f)).fold(f64::INFINITY, f64::min) * scale;
        let wide = (4.0 + 8.0 * dice.roll()) * map.mesh.sigma_hi(under.face) * scale;
        let window = wide.min(100.0 * least);
        let start = map.asked(|| Elsewhere { at: under.clone(), off: 0.0 }.on_level(&map.mesh, &world, &m));
        let start = start.map_err(|e| said(format!("{e:?}")))?;
        let center = under.foot.map(|x| world.rho * x);
        let cells = 2.0 * 20f64.powf(dice.roll());
        let round = if dice.roll() < 0.3 { f64::INFINITY } else { cells * (0.1 + 0.6 * dice.roll()) };
        let seen = Seen { eye: drone, foot: center, cells, round };
        let walked = |seen: Option<Seen>| {
            let others = Some(&map.search);
            let ask = Ask { m: &m, scale, center, window, cap: 1024, start: start.clone(), others, seen };
            map.asked(|| cells_of(&map.mesh, &chart, &world, &ask)).map_err(|e| said(format!("{e:?}")))
        };
        let (all, some) = (walked(None)?, walked(Some(seen))?);
        let (every, found) = (told(&all).map_err(said)?, told(&some).map_err(said)?);
        let said = |why: String| said(format!("level {level}, within {window:.3}, {seen:?}: {why}"));
        let corners_of = |(f, kind, i, j): &Of| -> Vec<V3> {
            let corners: &[(i32, i32)] = match *kind {
                SQUARE => &[(0, 0), (1, 0), (1, 1), (0, 1)],
                UP => &[(0, 0), (1, 0), (0, 1)],
                DOWN => &[(1, 0), (1, 1), (0, 1)],
                _ => unreachable!(),
            };
            let place = |&(a, b): &(i32, i32)| {
                let (i, j) = (i + IBig::from(a), j + IBig::from(b));
                map.asked(|| world.offset_at(&chart, *f as usize, &i, &j, &m)).unwrap().map(|x| world.rho * x)
            };
            corners.iter().map(place).collect()
        };
        // (one far longer than the window is wide that only comes near it is there or not by the way the walk came)
        for cell in found.difference(&every) {
            let corners = corners_of(cell);
            let across = |k: usize| {
                let (p, q, r) =
                    (corners[0], corners[1 + k / 65 % (corners.len() - 2)], corners[2 + k / 65 % (corners.len() - 2)]);
                let (a, b) = ((k % 65) as f64 / 64.0, (k / 130) as f64 / 16.0);
                let edge = [0, 1, 2].map(|x| q[x] + b * (r[x] - q[x]));
                length([0, 1, 2].map(|x| p[x] + a * (edge[x] - p[x]) - center[x]))
            };
            let off = (0..130 * 17).map(across).fold(f64::INFINITY, f64::min);
            if off < window {
                return Err(said(format!("NEW {cell:?}, {off:.3} off")));
            }
        }
        shares.told(some.clear.is_some());
        let Some(clear) = some.clear else {
            return if found.len() == every.len() { Ok(()) } else { Err(said("LEFT OUT with no word of it".into())) };
        };
        assert_eq!((clear.eye.0, clear.foot.0), (drone, center));
        if !clear.holds(1.0, drone, center) {
            return Err(said(format!("DUE at once, {clear:?}")));
        }
        // (of millions, thousands: each corner is worked out exactly)
        let mut left_out: Vec<&Of> = every.difference(&found).collect();
        left_out.sort_unstable();
        for cell in left_out.iter().step_by(1 + left_out.len() / 20_000) {
            let corners = corners_of(cell);
            let next = |k: usize| (k + 1) % corners.len();
            let side = (0..corners.len()).map(|k| length(less(corners[k], corners[next(k)]))).fold(0.0, f64::max);
            let off_from = |q: V3| corners.iter().map(|&p| length(less(p, q))).fold(f64::INFINITY, f64::min);
            // (one that only comes near the window's edge is there or not by the way the walk came)
            let (off, round) = (off_from(drone), off_from(center));
            let near = |off: f64, of: f64, clear: f64| off < (of * side + clear) * (1.0 - 1e-6);
            if round < window * (1.0 - 1e-6)
                && near(off, seen.cells, clear.eye.1)
                && near(round, seen.round, clear.foot.1)
            {
                return Err(said(format!("BARE {cell:?}, {side:.3} long, {off:.3} away, {round:.3} round, {clear:?}")));
            }
        }
        Ok(())
    });
    shares.at_least(0.1);
}

/// A floor's level over the ground beside the ball has the ground's cells, and none of the 8 million of the ball's 2,000
/// faces, each a 200th as long: Blender built them, 10 GB for a floor or as many as there was memory for
#[test]
fn a_level_over_the_ground_leaves_out_the_balls_cells() {
    let map = made(cells(&ball_on_ground(10.0, 64, 0.0), "bilinear", "0 0 0 0 0", 2));
    let (chart, m) = (map.chart(), IBig::from(64));
    let (_, world) = World::from_text(&map.text, map.rho, map.k, &map.mesh).unwrap();
    // (from the ground's first corner: 2 beside the ball)
    let camera = [7.0, 5.0, 0.2];
    let under = map.asked(|| below(&map.mesh, &chart, &map.search, &world, camera, None)).unwrap();
    let center = under.foot.map(|x| world.rho * x);
    let start = map.asked(|| Elsewhere { at: under, off: 0.0 }.on_level(&map.mesh, &world, &m)).unwrap();
    let (window, seen, others) =
        (18.0 * 10.0 / 64.0, Some(Seen { eye: camera, foot: center, cells: 73.0, round: 24.0 }), Some(&map.search));
    let ask = Ask { m: &m, scale: 1.0 / 64.0, center, window, cap: 1024, start, others, seen };
    let found = map.asked(|| cells_of(&map.mesh, &chart, &world, &ask)).unwrap();
    let ground = std::f64::consts::PI * 18f64.powi(2);
    assert!((found.face.len() as f64) < 1.1 * ground && found.face.len() as f64 > 0.9 * ground, "{}", found.face.len());
    assert!(found.clear.is_some_and(|clear| clear.holds(1.0, [6.8, 5.0, 0.2], [6.8, 5.0, 0.0])));
}

/// Asked for all of a level by the ball, its cells however small, 8 million of them, or for the points of as many, no
/// more than so many come, those nearest among them
#[test]
fn a_level_has_no_more_cells_or_points_than_so_many() {
    let map = made(cells(&ball_on_ground(10.0, 64, 0.0), "bilinear", "0 0 0 0 0", 2));
    let (chart, m) = (map.chart(), IBig::from(64));
    let (_, world) = World::from_text(&map.text, map.rho, map.k, &map.mesh).unwrap();
    let camera = [7.0, 5.0, 0.2];
    let under = map.asked(|| below(&map.mesh, &chart, &map.search, &world, camera, None)).unwrap();
    let center = under.foot.map(|x| world.rho * x);
    let start = map.asked(|| Elsewhere { at: under, off: 0.0 }.on_level(&map.mesh, &world, &m)).unwrap();
    let key = map.mesh.key(start.0, &start.1, &start.2, &m);
    let others = Some(&map.search);
    let ask = Ask { m: &m, scale: 1.0 / 64.0, center, window: 6.0, cap: 1024, start, others, seen: None };
    let found = map.asked(|| cells_of(&map.mesh, &chart, &world, &ask)).unwrap();
    assert_eq!(found.face.len(), MOST_CELLS);
    assert!(found.short.is_some_and(|short| short < 6.0));
    assert!(found.face.iter().filter(|&&f| f == 0).count() > 3000, "the ground's own cells aren't all there");
    let mut patch = Dice::new(1);
    let map = made(cells(&patch_in_ground(2.0, 40, 0.0, &mut patch), "bilinear", "0 0 0 0 0", 2));
    let near = map.asked(|| map.mesh.near(&map.chart(), &m, &key, 1e4)).unwrap();
    assert!((MOST_POINTS - 1000..=MOST_POINTS).contains(&near.inner.len()), "{} points", near.inner.len());
    assert!(near.short && near.inner[near.center_row]);
}

/// So many square faces side by side both ways, each 2 wide
fn squares(wide: usize) -> Mesh {
    let at = |x: usize, y: usize| y * (wide + 1) + x;
    let each = |count: usize| (0..count).flat_map(move |y| (0..count).map(move |x| (x, y)));
    let points = each(wide + 1).map(|(x, y)| [2.0 * x as f64, 2.0 * y as f64, 0.0]).collect();
    (points, each(wide).map(|(x, y)| vec![at(x, y), at(x + 1, y), at(x + 1, y + 1), at(x, y + 1)]).collect())
}

/// One face alone may hold more of a level than there's room for: it has the nearest, none of them missing out to where
/// it ends, says how far off that is, and holds till the drone has gone half the way there, not as far as it was asked
/// for. (A face had all of its own, whatever there was room for: 197,000 cells here, 508,000 points. And of a reach of
/// thousands of cells its grid alone was gigabytes.) By the side of a face it ends at the next one, where there was no
/// room for any of that.
#[test]
fn a_level_on_one_face_ends_short_and_says_so() {
    let cell = 2.0;
    // A level on the middle one of those faces, m cells across each, from the point of it (i, j)
    let on = |wide: usize, deep: usize, [i, j]: [i64; 2]| {
        let f = wide / 2 * (wide + 1);
        let (m, i, j) = (IBig::from(1) << deep, IBig::from(i), IBig::from(j));
        let made_at = |text: &str| made(cells(&squares(wide), "bilinear", text, 2));
        let key = made_at("0 0 0 0 0").mesh.key(f, &i, &j, &m);
        (made_at(&world_text(deep as i64, &key)), m, (f, i, j), key)
    };
    let level = |map: &Surface, m: &IBig, start: &(usize, IBig, IBig), window: f64, cap: i64| {
        let (_, world) = World::from_text(&map.text, map.rho, map.k, &map.mesh).unwrap();
        let (start, others) = (start.clone(), Some(&map.search));
        let ask = Ask { m, scale: 1.0, center: [0.0; 3], window: window * cell, cap, start, others, seen: None };
        map.asked(|| cells_of(&map.mesh, &map.chart(), &world, &ask)).unwrap()
    };
    let holds = |found: &Cells, gone: f64| {
        let foot = [gone * cell, 0.0, 0.0];
        found.clear.unwrap().holds(1.0, [foot[0], 0.0, 9.0], foot)
    };
    let (map, m, start, key) = on(1, 16, [1 << 15; 2]);
    let all = level(&map, &m, &start, 100.0, 1024);
    assert!(all.face.len() > 31_000 && all.short.is_none() && all.clear.is_none());
    // (a circle of as many cells as there's room for)
    let out_to = (MOST_CELLS as f64 / std::f64::consts::PI).sqrt();
    for found in [level(&map, &m, &start, 250.0, 1024), level(&map, &m, &start, 4000.0, 1 << 20)] {
        assert_eq!(found.face.len(), MOST_CELLS);
        let short = found.short.unwrap() / cell;
        assert!((short - out_to).abs() < 1.5, "ends {short} cells off, not {out_to}");
        // (as many as there's room for, and none further than where it ends: the nearest, then)
        let off = |&[i, j]: &[i64; 2]| (i as f64 + 0.5).hypot(j as f64 + 0.5);
        assert!(found.coef.iter().all(|at| off(at) < short + 1.5));
        assert!(holds(&found, 0.0) && holds(&found, 0.49 * short) && !holds(&found, 0.51 * short));
    }
    for radius in [400.0, 1e5] {
        let near = map.asked(|| map.mesh.near(&map.chart(), &m, &key, radius)).unwrap();
        assert!(near.inner.len() == MOST_POINTS && near.short);
        // (each point that's one of the level's has all of its neighbors, or its post would lean)
        let whole = |row: usize| near.neighbors[row * near.width..][..4].iter().all(|&nb| nb >= 0);
        assert!((0..near.inner.len()).all(|row| !near.inner[row] || whole(row)));
        let inner = near.inner.iter().filter(|&&inner| inner).count();
        assert!(inner > MOST_POINTS - 2_100, "{inner} points");
    }
    assert!(!map.asked(|| map.mesh.near(&map.chart(), &m, &key, 100.0)).unwrap().short);
    // By a side: 20 cells off the next face, or 10 off one of 256 cells across, where the first few take all the room
    let mut nearest = f64::INFINITY;
    for (wide, deep, [i, j]) in [(3, 16, [20, 1 << 15]), (3, 8, [128, 10]), (3, 8, [10, 128]), (5, 8, [246, 128])] {
        let (map, m, start, _) = on(wide, deep, [i, j]);
        let found = level(&map, &m, &start, 250.0, 1024);
        assert_eq!(found.face.len(), MOST_CELLS);
        let short = found.short.unwrap() / cell;
        let across = 1i64 << deep;
        for (s, off) in [j, across - i, across - j, i].into_iter().enumerate() {
            if map.mesh.across(start.0, s).is_some_and(|f| !found.face.contains(&(f as i64))) {
                nearest = nearest.min(off as f64);
                assert!(short < off as f64 + 1.0, "{wide}, {i}, {j}: ends {short} cells off, not {off}");
            }
        }
        assert!(holds(&found, 7.9) && !holds(&found, (0.5 * short).max(8.0) + 0.1), "{wide}, {i}, {j}: {short}");
    }
    assert!(nearest < 11.0, "none had a bare face beside it: {nearest}");
    // Right on the side of two faces, one of them narrowing to a hundredth of its width: the other has none, no way off,
    // and it's still not due again at once
    let points = vec![
        [-1.0, 0.0, 0.0],
        [1.0, 0.0, 0.0],
        [0.01, 2.0, 0.0],
        [-0.01, 2.0, 0.0],
        [-1.0, -2.0, 0.0],
        [1.0, -2.0, 0.0],
    ];
    let made_at =
        |text: &str| made(cells(&(points.clone(), vec![vec![0, 1, 2, 3], vec![4, 5, 1, 0]]), "bilinear", text, 2));
    let (m, half, side) = (IBig::from(1) << 12, IBig::from(1 << 11), IBig::ZERO);
    let map = made_at(&world_text(12, &made_at("0 0 0 0 0").mesh.key(0, &half, &side, &m)));
    let found = level(&map, &m, &(0, half, side), 700.0, 1024);
    assert_eq!(found.face.len(), MOST_CELLS);
    assert!(found.short.unwrap() < cell && holds(&found, 7.0), "{:?}", found.clear);
}

/// A post and a beam
fn posts() -> serde_json::Value {
    let square = |low: f64, high: f64| json!([[low, -0.03], [high, -0.03], [high, 0.03], [low, 0.03]]);
    json!([
        {"on": "vertex", "axes": "xy", "polygon": square(-0.03, 0.03), "low": -0.025, "high": 0.38},
        {"on": "edge", "axes": "xy", "polygon": square(-0.02, 1.02), "low": 0.31, "high": 0.35},
    ])
}

/// A level's pieces by where they are
struct By {
    unit: f64,
    rows: HashMap<(u8, [i64; 3]), Vec<usize>>,
}

impl By {
    fn of(pieces: &Pieces) -> By {
        let unit = pieces.scale * pieces.sizes.iter().fold(f64::INFINITY, |a, &b| a.min(b));
        let mut by = By { unit, rows: HashMap::new() };
        for r in 0..pieces.kinds.len() {
            by.rows.entry((pieces.kinds[r], by.spot(place(pieces, r)))).or_default().push(r);
        }
        by
    }

    fn spot(&self, at: V3) -> [i64; 3] {
        at.map(|x| (x / self.unit * 8.0).floor() as i64)
    }

    /// Piece r of another build of the level among these pieces, to a millionth of its size
    fn same(&self, pieces: &Pieces, other: &Pieces, r: usize) -> Option<usize> {
        let (at, size) = (place(other, r), other.scale * other.sizes[r]);
        let there = self.spot(at);
        let around = (0..27).map(|x| [x % 3 - 1, x / 3 % 3 - 1, x / 9 - 1]);
        let rows = around.filter_map(|step| self.rows.get(&(other.kinds[r], [0, 1, 2].map(|k| there[k] + step[k]))));
        rows.flatten().copied().find(|&s| length(less(place(pieces, s), at)) < 1e-6 * size)
    }
}

fn place(pieces: &Pieces, r: usize) -> V3 {
    [0, 1, 2].map(|k| pieces.origin[k] + pieces.scale * pieces.distance_points[r][k])
}

/// Whether two builds' pieces at one place are as big and turned alike. (A post is turned to its first neighbor: one
/// that has none there is turned to anything.)
fn alike(builds: [&Pieces; 2], rows: [usize; 2]) -> bool {
    let [a, b] = [0, 1].map(|k| (builds[k], rows[k]));
    let turned = (0..9).map(|k| (a.0.frames[a.1][k] - b.0.frames[b.1][k]).abs()).fold(0.0, f64::max);
    let grown = (a.0.scale * a.0.sizes[a.1] / (b.0.scale * b.0.sizes[b.1]) - 1.0).abs();
    let to_neighbor = |(pieces, r): (&Pieces, usize)| {
        let x = [0, 3, 6].map(|k| pieces.frames[r][k]);
        (0..pieces.kinds.len()).filter(|&q| pieces.kinds[q] == 1).any(|q| {
            let way = less(place(pieces, q), place(pieces, r)).map(|w| w / (0.5 * pieces.scale * pieces.sizes[q]));
            (0..3).all(|k| (way[k] - x[k]).abs() < 1e-6)
        })
    };
    grown < 1e-6 && (turned < 1e-6 || a.0.kinds[a.1] == 0 && !(to_neighbor(a) && to_neighbor(b)))
}

/// How long a level's cells are at most on the face nearest a place (map units), off its corners; or on one by a corner of
/// a great many faces on the whole, there or where it's nearest the eye if they're shorter
fn longest_there(map: &Surface, world: &World, level: i64, eye: V3, at: V3) -> Result<f64, String> {
    let (chart, m) = (map.chart(), IBig::from(1) << level as usize);
    let scale = map.rho * int_float(&world.n) / int_float(&m);
    let found = map.asked(|| {
        let there = below(&map.mesh, &chart, &map.search, world, at, None)?;
        let f = there.face;
        if !map.mesh.by_many_faces(f) {
            return Ok(map.mesh.sigma_hi(f));
        }
        let nearest = on_faces(&map.mesh, &chart, &map.search, world, eye, &[(f, f64::INFINITY)])?.remove(0).1;
        let mut least = f64::INFINITY;
        for on in [Elsewhere { at: there, off: 0.0 }].iter().chain(nearest.first()) {
            let (f, i, j) = on.on_level(&map.mesh, world, &m)?;
            least = least.min(map.mesh.cell_at(&chart, &m, &map.mesh.key(f, &i, &j, &m))?);
        }
        Ok(least)
    });
    Ok(found.map_err(|e| format!("{e:?}"))? * scale)
}

/// The level's lattice point nearest a place
fn nearest_point(map: &Surface, world: &World, level: i64, at: V3) -> Result<V3, String> {
    let (chart, m) = (map.chart(), IBig::from(1) << level as usize);
    let found = map.asked(|| {
        let at = below(&map.mesh, &chart, &map.search, world, at, None)?;
        let (f, i, j) = Elsewhere { at, off: 0.0 }.on_level(&map.mesh, world, &m)?;
        world.offset_at(&chart, f, &i, &j, &m)
    });
    Ok(found.map_err(|e| format!("{e:?}"))?.map(|x| world.rho * x))
}

/// A level's 3D frames there have every post and beam they had but those too far off for their size, from anywhere the
/// eye goes before they're due again, each as big and turned as it was
#[test]
fn a_levels_frames_near_enough_to_see_are_all_there() {
    let shares = Share::default();
    each_seed("UNLIKE_FRAMES", 300, |seed| {
        let mut dice = Dice::new(seed + 1);
        let (map, drone, what) = unlike(&mut dice, 30.0);
        let said = |why: String| format!("{what}, the drone at {drone:?}: {why}");
        let (map, shape) = (Arc::new(map), Arc::new(GiantShape::of(&shape::pieces(&posts()).unwrap())));
        let (levels, world) = World::from_text(&map.text, map.rho, 2, &map.mesh).unwrap();
        let under = map.asked(|| below(&map.mesh, &map.chart(), &map.search, &world, drone, None));
        let under = under.map_err(|e| said(format!("{e:?}")))?;
        let today = Today { text: map.text.clone(), world: Arc::new(world), levels, below: under };
        let kept = Arc::new(Levels::default());
        let ground = OnSurface::new(&map, &kept, &Arc::default(), &today, drone, 0.0).map_err(said)?;
        let level = (levels - dice.below(4) as i64).max(0);
        let (radius, seen) = (3.0 + 5.0 * dice.roll(), 2.0 * 10f64.powf(dice.roll()));
        let built = |seen: f64| ground.level(&shape, level, [0.0; 3], radius, Seen::from(drone, seen))().map_err(said);
        let (all, some) = (built(f64::INFINITY)?, built(seen)?);
        shares.told(some.clear.is_some());
        let said = |why: String| said(format!("level {level}, {radius:.2} cells round, seen {seen:.2} off: {why}"));
        let others = By::of(&some);
        let clear = some.clear.map_or(f64::INFINITY, |clear| clear.eye.1);
        if clear <= 0.0 {
            return Err(said(format!("DUE at once, {:?}", some.clear)));
        }
        let mut found = HashSet::new();
        let mut changed = Vec::new();
        // (a walk over cells as thin as some of these takes no more steps than so many, and may stop short within its
        // reach. What's there with none left out only by the way round to it, over faces passed over now, is told by the
        // posts': beside others that are missing they're not as big as in a level built further out)
        let wide = OnceCell::new();
        let further = || -> Result<&(Pieces, By), String> {
            if wide.get().is_none() {
                let built = ground.level(&shape, level, [0.0; 3], 4.0 * radius, Seen::ALL)()?;
                let by = By::of(&built);
                _ = wide.set((built, by));
            }
            Ok(wide.get().unwrap())
        };
        for r in 0..all.kinds.len() {
            let (at, size) = (place(&all, r), all.scale * all.sizes[r]);
            if let Some(s) = others.same(&some, &all, r) {
                found.insert(s);
                if !alike([&all, &some], [r, s]) {
                    changed.push(s);
                }
                continue;
            }
            let off = length(less(at, drone));
            let near = |size: f64| off < (clear + (seen - 1.0) * size) * (1.0 - 1e-6);
            // (by a corner of many faces cells get longer without end, and one by the corner is taken to be as long as
            // they are off it, or, by a corner of a great many, as they are there on the whole, or nearest the eye)
            if near(size) && near(size.min(longest_there(&map, &today.world, level, drone, at)?)) {
                let (built, by) = further().map_err(said)?;
                if by.same(built, &all, r).is_some_and(|wide| !alike([built, &all], [wide, r])) {
                    continue;
                }
                let kind = all.kinds[r];
                return Err(said(format!("BARE kind {kind}, {size:.3} long, {off:.3} away, clear for {clear:.3}")));
            }
        }
        if let Some(s) = (0..some.kinds.len()).find(|&s| others.same(&some, &some, s) != Some(s)) {
            return Err(said(format!("TWICE kind {} at {:?}", some.kinds[s], place(&some, s))));
        }
        // (what's there with some left out and wasn't is of a level built further out, or it's on a fold of the surface
        // that the walk goes too long a way round to, and a post there stands on one of the level's points)
        let new = (0..some.kinds.len()).filter(|s| !found.contains(s));
        let unlike: Vec<usize> = changed.into_iter().chain(new).collect();
        if !unlike.is_empty() {
            let (built, by) = further().map_err(said)?;
            for s in unlike {
                let (at, kind, size) = (place(&some, s), some.kinds[s], some.scale * some.sizes[s]);
                match by.same(built, &some, s) {
                    Some(r) if !alike([built, &some], [r, s]) => {
                        let grown = size / (built.scale * built.sizes[r]) - 1.0;
                        return Err(said(format!("CHANGED kind {kind} at {at:?}, {grown:.1e} bigger")));
                    }
                    None if kind == 0
                        && length(less(nearest_point(&map, &today.world, level, at)?, at)) > 1e-6 * size =>
                    {
                        return Err(said(format!("NEW kind {kind} at {at:?}")));
                    }
                    _ => {}
                }
            }
        }
        Ok(())
    });
    shares.at_least(0.05);
}

/// The game's search for what else of a map is near the drone goes through the ball's faces a few times for each place it
/// finds, not once for each it lets go: over the ground they're all within its levels' reach, and on a map of 2,000 such
/// faces a frame took 0.58 s
#[test]
fn small_faces_within_a_wide_reach_are_gone_through_a_few_times() {
    let map = made(cells(&ball_on_ground(10.0, 64, 0.3), "bilinear", "0 0 0 0 0", 2));
    let (chart, faces) = (map.chart(), map.mesh.len());
    let (levels, world) = World::from_text(&map.text, map.rho, map.k, &map.mesh).unwrap();
    // (from the ground's first corner: 2 beside the ball)
    let camera = [7.0, 5.0, 0.2];
    let found = map.asked(|| below(&map.mesh, &chart, &map.search, &world, camera, None)).unwrap();
    assert_eq!(found.face, 0);
    for (reach, least) in [(1.0, 1), (2.0, 2), (3.0, 5)] {
        // (as patches.rs asks: the faces round each place are come to with it)
        let round = |at: &Below| -> Vec<usize> {
            let found = map.asked(|| grounds(&map.mesh, &chart, &world, levels, map.k, at, reach)).unwrap();
            found.iter().map(|ground| ground.face).collect()
        };
        let (mut feet, asked) = (vec![round(&found)], Cell::new(0));
        let mut others = map.asked(|| Others::new(&map.mesh, &chart, &map.search, &world, found.foot, reach)).unwrap();
        while let Some(there) = map
            .asked(|| {
                others.next(&|face| {
                    asked.set(asked.get() + 1);
                    feet.iter().any(|foot| foot.contains(&face))
                })
            })
            .unwrap()
        {
            feet.push(round(&there.at));
        }
        let (feet, asked) = (feet.len(), asked.get());
        assert!(feet >= least, "within {reach}: {feet} places");
        assert!(asked < 10 * feet * faces, "within {reach}: {feet} places, {faces} faces, {asked} asked");
    }
}

/// 3D frames over a cube a hundredth of its ground's size, smooth: each of its faces bends so far that it's looked at for
/// other folds, and one taken in part was walked again from where the level's middle found one, without end
#[test]
fn frames_by_a_small_bent_thing_come_to_an_end() {
    let mesh = on_ground(107.59, cube(), 0.2668632178539544);
    let pieces = pieces_there(&mesh, [0.6892454669817054, 0.5794539483083456, 0.198501482799774], 6);
    assert!(pieces[1] <= 2 * pieces[0], "{pieces:?}");
}

/// 3D frames by the pole of a smooth ball a tenth of its ground's size: by a corner of 32 faces cells get longer with
/// every level, and as far as the longest of them is seen from there were 4 million pieces of the shorter ones round it
#[test]
fn frames_by_a_small_balls_pole_are_no_more_the_finer_they_are() {
    let mesh = on_ground(10.0, ball(32), 0.52);
    for (aside, level) in [0.3, 0.05, 0.001].into_iter().flat_map(|aside| [5, 8, 11].map(|level| (aside, level))) {
        let pieces = pieces_there(&mesh, [aside, 0.0, 0.01], level);
        assert!(pieces[1] < 160_000, "{aside} aside, level {level}: {pieces:?}");
    }
}

/// 3D frames flown under the pole of a small smooth ball, a corner of 32 quads: the pole's post and its beams are there as
/// long as they're seen, 32 of their cells off, and the level isn't built again at every step of the way
#[test]
fn frames_under_a_small_balls_pole_last_a_while() {
    let (mut points, coarse) = ball(32);
    let (mut faces, mut middle_of) = (Vec::new(), HashMap::new());
    for face in &coarse {
        // (cut in four round its middle, a triangle in three)
        let mut middle = |of: &[usize]| {
            let mut key = of.to_vec();
            key.sort_unstable();
            *middle_of.entry(key).or_insert_with(|| {
                points.push([0, 1, 2].map(|k| of.iter().map(|&v| points[v][k]).sum::<f64>() / of.len() as f64));
                points.len() - 1
            })
        };
        let (n, center) = (face.len(), middle(face));
        let sides: Vec<usize> = (0..n).map(|k| middle(&[face[k], face[(k + 1) % n]])).collect();
        faces.extend((0..n).map(|k| vec![face[k], sides[k], center, sides[(k + n - 1) % n]]));
    }
    let mesh = on_ground(10.0, (points, faces), 0.56);
    let (map, level) = (Arc::new(made(cells(&mesh, "catmull_clark", "0 0 0 0 0", 2))), 8);
    let place_of = |f: i64, u: f64, v: f64| map.asked(|| map.chart().points(&[f], &[u], &[v])).unwrap()[0];
    let ground = place_of(0, 0.0, 0.0);
    // (the ball's second point, the lower pole, after the ground's four)
    let f = (0..map.mesh.len()).find(|&f| map.mesh.face_corners(f)[0] == 5).unwrap();
    let pole = less(place_of(f as i64, 0.0, 0.0), ground);
    let m = IBig::from(1) << level as usize;
    let cell =
        map.asked(|| map.mesh.cell_at(&map.chart(), &m, &map.mesh.key(f, &IBig::ZERO, &IBig::ZERO, &m))).unwrap();
    let cell = cell / int_float(&m);
    let pole_there = |built: &Pieces| {
        (0..built.kinds.len()).any(|r| built.kinds[r] == 0 && length(less(place(built, r), pole)) < 1e-6 * cell)
    };
    for cells_off in [20.0, 26.0, 31.0] {
        let built = level_there(&map, [pole[0], pole[1], pole[2] - cells_off * cell], level, 14.0, 32.0);
        assert!(pole_there(&built), "{cells_off} cells off the pole, its post isn't there");
    }
    let (mut builds, mut last) = (0, None);
    for tick in 0..96 {
        // (its height a second, 24 ticks a second)
        let drone = less([0.02 * (tick as f64 / 24.0 - 2.0), 0.003, 0.02], ground);
        if !last.is_some_and(|clear: Clear| clear.holds(1.0, drone, drone)) {
            last = level_there(&map, drone, level, 14.0, 32.0).clear;
            builds += 1;
        }
    }
    assert!(builds <= 30, "built {builds} times in 96 ticks");
}

/// A level's points within 14 cells over a patch of 1,600 small faces in a big one, some 600: out to twice the big face's
/// cells it went through 6.6 million of the small ones' for them, 2.7 s a build of 3D frames that came late by as much
/// (the review of 27 December 2026). It's to find the same as a search of all the level's points.
#[test]
fn a_walk_over_small_faces_goes_through_few_points_more_than_it_wants() {
    let mut dice = Dice::new(1);
    for (bump, chart) in [(0.0, "bilinear"), (0.01, "bilinear"), (0.01, "stam_loop")] {
        let map = made(cells(&patch_in_ground(50.0, 40, bump, &mut dice), chart, "0 0 0 0 0", 2));
        let walked = |level: usize, face: usize, whole: bool| {
            let m = IBig::ONE << level;
            let half: IBig = &m / IBig::from(2);
            let center = map.mesh.key(face, &half, &half, &m);
            let near = map.asked(|| match whole {
                true => map.mesh.whole(&map.chart(), &m)?.near(&map.mesh, &map.chart(), &m, &center, 14.0),
                false => map.mesh.near(&map.chart(), &m, &center, 14.0),
            });
            let near = near.unwrap();
            let mut points: Vec<_> = (0..near.inner.len()).filter(|&r| near.inner[r]).map(|r| near.key(r)).collect();
            points.sort();
            (points, near.edges.len(), near.inner.len())
        };
        // (over the patch's middle, and at its rim beside the big face's strips)
        for (face, most) in [(20 * 40 + 20, 5), (20, 60)] {
            let (points, _, all) = walked(6, face, false);
            assert!(all <= most * points.len(), "{chart}, face {face}: {all} points gone through for {}", points.len());
        }
        let [walk, search] = [false, true].map(|whole| walked(2, 20 * 40 + 20, whole));
        assert_eq!((walk.0, walk.1), (search.0, search.1), "{chart}, the points and edges found");
    }
}

/// A ground `wide` across, and a unit in size a thing with its middle so high over the ground's
fn on_ground(wide: f64, (thing, on): Mesh, high: f64) -> Mesh {
    let w = wide / 2.0;
    let mut points = vec![[-w, -w, 0.0], [w, -w, 0.0], [w, w, 0.0], [-w, w, 0.0]];
    points.extend(thing.iter().map(|p| [0.5 * p[0], 0.5 * p[1], 0.5 * p[2] + high]));
    let faces = on.iter().map(|face| face.iter().map(|v| v + 4).collect());
    (points, std::iter::once(vec![0, 1, 2, 3]).chain(faces).collect())
}

/// How many pieces a level of 3D frames has over a smooth map's ground, its first face, from an eye so far from the
/// ground's middle: with none left out, and with those left out more than 32 cells off
fn pieces_there(mesh: &Mesh, eye: V3, level: i64) -> [usize; 2] {
    let map = Arc::new(made(cells(mesh, "catmull_clark", "0 0 0 0 0", 2)));
    let drone = less(eye, map.asked(|| map.chart().points(&[0], &[0.0], &[0.0])).unwrap()[0]);
    [f64::INFINITY, 32.0].map(|seen| level_there(&map, drone, level, 32.0, seen).kinds.len())
}

/// A level of 3D frames of a map in its first world, from a drone there, what's more than so many cells off left out
fn level_there(map: &Arc<Surface>, drone: V3, level: i64, radius: f64, seen: f64) -> Pieces {
    let shape = Arc::new(GiantShape::of(&shape::pieces(&posts()).unwrap()));
    let (levels, world) = World::from_text(&map.text, map.rho, 2, &map.mesh).unwrap();
    let under = map.asked(|| below(&map.mesh, &map.chart(), &map.search, &world, drone, None)).unwrap();
    let today = Today { text: map.text.clone(), world: Arc::new(world), levels, below: under };
    let ground = OnSurface::new(map, &Arc::default(), &Arc::default(), &today, drone, 0.0).unwrap();
    ground.level(&shape, level, [0.0; 3], radius, Seen::from(drone, seen))().unwrap()
}
