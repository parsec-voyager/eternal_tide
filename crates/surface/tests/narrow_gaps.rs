//! A narrow gap's far wall, joined to the wall the drone is over only by a way round thousands of cells long and more: a
//! floor's levels are on both, however deep. A level is made by a walk from face to face across the sides within its
//! window, and its tiles are kept by how far they are over the faces: the far wall had none, at any depth a flat map's
//! cells, from a dozen halvings down a rule's tiles too (found 25 December 2026). The cells maps are flown in
//! random_dives.rs besides. So is the plain surface Blender draws under them: its own walk had only what the drone is
//! over, and a wall standing in a ground had its bars alone from some 21 halvings down (the review of 27 December 2026).

mod common;

use common::levels::tiled;
use common::{Gap, Joined, V3, cells, made};
use dashu::integer::IBig;
use dashu::rational::RBig;
use eternal_return_engine::below::{Others, World, below};
use eternal_return_engine::levels::{Here, cut_levels};
use eternal_return_engine::numbers::float_rational;
use eternal_return_engine::tick::{Shrink, Under, surface_tile};
use eternal_return_surface::{Today, plain, world_text};
use std::collections::BTreeMap;
use std::sync::Arc;

/// The tiles of a rule's map: every level cut from the one above for a window that takes in the far wall has the tile
/// under the point nearest there
#[test]
fn a_rules_tiles_are_on_the_far_wall_too() {
    let mut asked = 0;
    // (a rule's smooth map has no open edges)
    for (joined, smooth) in
        [(Joined::Wedge, false), (Joined::Bottle, false), (Joined::Case, false), (Joined::Case, true)]
    {
        for depth in [9, 14, 20, 26, 40, 90, 120] {
            for (right, wide) in [(false, 3.0), (true, 12.0)] {
                let gap = Gap { joined, smooth, triangles: false, rule: Some("penrose"), depth, wide };
                asked += far_wall(&gap, right);
            }
        }
    }
    assert!(asked > 300, "{asked} levels looked at");
}

/// How many of a map's levels have the far wall in their window: each held to have its tile there
fn far_wall(gap: &Gap, right: bool) -> usize {
    let what = format!("{:?}, smooth {}, {} down, {} wide", gap.joined, gap.smooth, gap.depth, gap.wide);
    let (map, face, _) = gap.made(right, [0.35, 0.4]);
    let (chart, levels, k) = (map.chart(), gap.depth as i64, 2);
    let (_, world) = World::from_text(&map.text, map.rho, k, &map.mesh).unwrap();
    let of = map.levels_map(&chart).unwrap();
    let under = map.asked(|| below(&map.mesh, &chart, &map.search, &world, [0.0; 3], None)).unwrap();
    assert_eq!(under.face, face, "{what}");
    let there = map.asked(|| {
        let mut others = Others::new(&map.mesh, &chart, &map.search, &world, under.foot, 1.5 * gap.wide)?;
        others.next(&|f| f == face)
    });
    let there = there.unwrap().unwrap_or_else(|| panic!("{what}: no far wall"));
    assert!((there.off / gap.wide - 1.0).abs() < 0.1, "{what}: {} off", there.off);
    let [u, v] = [(&there.at.base.0, there.at.d[0]), (&there.at.base.1, there.at.d[1])]
        .map(|(base, d)| (RBig::from(base.clone()) + float_rational(d).unwrap()) / RBig::from(world.n.clone()));
    // Each level's window as the game has them: six tiles or so, the giant levels' no wider than their children need
    let tile = |d: i64| {
        let base = (&under.base.0, &under.base.1);
        let under = Under { face, base, d: under.d, height: under.height, foot: under.foot };
        let shrink = Shrink::Rule(of.rule);
        surface_tile(&map.mesh, of.corner_edges, &world.n, levels, map.rho, &under, &shrink, d)
    };
    let finest = (0..).find(|&d| tile(d) < 1.0).unwrap();
    let mut cuts: Vec<(i64, f64)> = Vec::new();
    for d in (0..=finest).rev() {
        let below = cuts.last().map_or(0.0, |&(_, window)| window);
        cuts.push((d, (below + 1.5 * of.rule.pad * tile(d)).max((6.0 * tile(d)).min(60.0)).min(1e6)));
    }
    cuts.reverse();
    let here = Here { text: &map.text, world: &world, levels };
    let (mut kept, mut asked) = (BTreeMap::new(), 0);
    for cut in &cuts {
        let level = map.asked(|| cut_levels(&of, &here, &under, &kept, &[*cut], under.foot, cuts[0].1)).unwrap();
        kept.extend(level);
        let level = &kept[&cut.0];
        assert!(!level.tiles.is_empty(), "{what}, level {}: no tile", cut.0);
        if there.off < level.window * (1.0 - 1e-6) {
            let on = tiled(&of, level, there.at.face, &[u.clone(), v.clone()]);
            assert!(on, "{what}, level {}: the far wall bare {} off, the window {}", cut.0, there.off, level.window);
            asked += 1;
        }
    }
    asked
}

/// The plain surface under the bars of two parts of a mesh, a wall standing in a ground and a sheet facing one: it's on
/// both, as far as the window reaches
#[test]
fn the_plain_surface_is_on_other_parts_too() {
    let ground = [[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [1.0, 1.0, 0.0], [0.0, 1.0, 0.0]];
    for depth in [4usize, 10, 16, 21, 24, 30, 60, 100] {
        // (the drone two units over the ground: a wall 4 beside it, or a sheet 5 over the ground)
        let n = IBig::ONE << depth;
        let far = 5.0 * (-(depth as f64)).exp2();
        let wall = [[0.5, 0.0, -0.5], [0.5, 1.0, -0.5], [0.5, 1.0, 0.5], [0.5, 0.0, 0.5]];
        let sheet = [[0.0, 0.0, far], [0.0, 1.0, far], [1.0, 1.0, far], [1.0, 0.0, far]];
        for (other, on, at) in [(wall, 0, 0.0), (sheet, 2, 5.0)] {
            let mesh = (ground.into_iter().chain(other).collect(), vec![vec![0, 1, 2, 3], vec![4, 5, 6, 7]]);
            let map = made(cells(&mesh, "bilinear", "0 0 0 0 0", 2));
            let middle: IBig = &n / IBig::from(2);
            let text = world_text(depth as i64, &map.mesh.key(0, &middle, &middle, &n));
            let (levels, world) = World::from_text(&text, map.rho, 2, &map.mesh).unwrap();
            let camera = [-4.0, 0.3, 2.0];
            let below = map.asked(|| below(&map.mesh, &map.chart(), &map.search, &world, camera, None)).unwrap();
            assert_eq!(below.face, 0, "{depth} halvings: the drone is over the ground");
            let today = Today { text, world: Arc::new(world), levels, below };
            for window in [30.0, 1e5] {
                let ask = plain::Ask { today: today.clone(), camera, window, cells: 4.0 };
                let (laid, _) = plain::build(&map, &ask).unwrap();
                let corners: Vec<V3> =
                    laid.vertices.chunks_exact(3).map(|p| [0, 1, 2].map(|k| p[k] as f64 + camera[k])).collect();
                let own = corners.iter().filter(|p| p[2].abs() < 1e-3).count();
                let other = corners.iter().filter(|p| (p[on] - at).abs() < 1e-3 && p[2].abs() > 0.5).count();
                let what = format!("{depth} halvings, window {window}: on {on}: {own} corners on the ground, {other}");
                assert!(own >= 40 && other >= 4, "{what} on the other part");
            }
        }
    }
}
