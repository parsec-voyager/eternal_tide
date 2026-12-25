//! A narrow gap's far wall, joined to the wall the drone is over only by a way round thousands of cells long and more: a
//! floor's levels are on both, however deep. A level is made by a walk from face to face across the sides within its
//! window, and its tiles are kept by how far they are over the faces: the far wall had none, at any depth a flat map's
//! cells, from a dozen halvings down a rule's tiles too (found 25 December 2026). The cells maps are flown in
//! random_dives.rs besides.

mod common;

use common::{Gap, Joined};
use dashu::rational::RBig;
use eternal_return_engine::below::{Others, World, below};
use eternal_return_engine::keep::{Center, place_from_root};
use eternal_return_engine::kept::Kept;
use eternal_return_engine::levels::{Here, Map, cut_levels};
use eternal_return_engine::numbers::float_rational;
use eternal_return_engine::tick::{Shrink, Under, surface_tile};
use std::collections::BTreeMap;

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
    let (x, y) = of.faces.ideal_exact(there.at.face, &u, &v).unwrap();
    let at = Center { x, y, extra: 0.0 };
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
            let on = is_tiled(&of, level, there.at.face, &at);
            assert!(on, "{what}, level {}: the far wall bare {} off, the window {}", cut.0, there.off, level.window);
            asked += 1;
        }
    }
    asked
}

/// Whether a point of a face, by its ideal point there, is on a tile of a level
fn is_tiled(of: &Map, level: &Kept, face: usize, at: &Center) -> bool {
    let (rule, tiles) = (of.rule, &level.tiles);
    let Some(root) = level.roots.get(&(face as i64)) else { return false };
    let p = place_from_root(rule, at, &root.tau, &rule.q_grow(level.d));
    (0..tiles.len()).filter(|&r| tiles.face[r] == face as i64).any(|r| {
        let kind = tiles.kind[r] as usize;
        let turn = rule.orient[tiles.rot[r] as usize][tiles.mirror[r] as usize];
        let [x, y] = rule.middles[kind];
        let middle = [0, 1].map(|a| level.rel[r][a] + turn[a][0] * x + turn[a][1] * y);
        (p[0] - middle[0]).hypot(p[1] - middle[1]) <= rule.radii[kind] * (1.0 + 1e-3)
    })
}
