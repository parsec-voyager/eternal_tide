//! A rule's supertiles: what a tile of each kind and mirroring becomes j levels down ([`descendants`]), and its bars
//! made once in their own units ([`super_bars`]). Out of sub_ground.rs (the code review's split of 16 December 2026),
//! moved as it was.

use super::*;

/// A tile's descendants `j` levels down: the tiles of the level j finer that the rule makes of one tile of `kind`,
/// turned `rot` and mirrored or not, whose place is 0. Their places are that level's ring points from the tile's
/// place times LAMBDA^j (as whole numbers: [`Tiles::coef`], face 0); in [`children`]'s order, each once.
pub fn descendants(rule: &Rule, kind: usize, rot: u8, mirror: bool, j: u32) -> Result<Tiles, BadTiles> {
    let mut tiles =
        Tiles { face: vec![0], kind: vec![kind as i8], rot: vec![rot as i8], mirror: vec![mirror], coef: vec![0; 4] };
    tiles.validate(rule)?;
    for _ in 0..j {
        tiles = children(rule, &tiles)?;
    }
    Ok(tiles)
}

/// A supertile's bars: polygons in a row (each corner in the descendants' level units, from the parent's place times
/// LAMBDA^j), how many corners each has and each one's color code, and how far its corners reach from its middle (the
/// parent's own middle times LAMBDA^j: the descendants' places are about it)
#[derive(Debug, Clone, Default, PartialEq)]
pub struct SuperBars {
    pub corners: Vec<[f64; 2]>,
    pub sizes: Vec<usize>,
    pub codes: Vec<i8>,
    pub middle: [f64; 2],
    pub radius: f64,
}

/// The bars of tiles (whole-number places from 0, as [`descendants`] gives them) as a level's build lays them: each
/// tile's motif (`motif`: a kind and mirroring's bars, [`crate::motif::Motif::level`]) turned by its turn and
/// mirroring's matrix and moved to its place, in the tiles' level units. `middle` is where the radius is measured
/// from (the parent's middle times LAMBDA^j).
pub fn super_bars(rule: &Rule, motif: &[LevelBars], tiles: &Tiles, middle: [f64; 2]) -> SuperBars {
    let rel = places(rule, &tiles.coef);
    let mut out = SuperBars { middle, ..SuperBars::default() };
    for t in 0..tiles.len() {
        let (kind, mirror) = (tiles.kind[t] as i64, tiles.mirror[t]);
        let Some(bars) = motif.iter().find(|bars| bars.kind == kind && bars.mirror == mirror) else { continue };
        let turn = rule.orient[tiles.rot[t] as usize][mirror as usize];
        for (p, &count) in bars.counts.iter().enumerate() {
            let size = count.max(0) as usize;
            if size < 3 {
                continue;
            }
            for k in 0..size {
                let at = 2 * (p * bars.width + k);
                let c = [bars.polygons[at], bars.polygons[at + 1]];
                // (as a build turns a corner: bars.rs's polygon at a time)
                let corner = [
                    turn[0][0] * c[0] + turn[0][1] * c[1] + rel[t][0],
                    turn[1][0] * c[0] + turn[1][1] * c[1] + rel[t][1],
                ];
                out.radius = out.radius.max((corner[0] - middle[0]).hypot(corner[1] - middle[1]));
                out.corners.push(corner);
            }
            out.sizes.push(size);
            out.codes.push(bars.codes[p]);
        }
    }
    out
}

/// A tile's middle (its kind's, turned as the tile is) from its place, in its level's units
pub fn tile_middle(rule: &Rule, kind: usize, rot: u8, mirror: bool) -> [f64; 2] {
    let turn = rule.orient[rot as usize][mirror as usize];
    let m = rule.middles[kind];
    [turn[0][0] * m[0] + turn[0][1] * m[1], turn[1][0] * m[0] + turn[1][1] * m[1]]
}
