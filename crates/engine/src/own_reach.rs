//! How far a level is taken on each face of a map whose own faces are its cells' faces: by the cells that face has of
//! it, not only by those where the drone is.
//!
//! A level cuts every face into as many cells, and which levels are drawn and how far out is told from the cells under
//! the drone. Over a ground's one wide face its finest cells are a hundredth of the drone's height; the same levels on a
//! monkey standing on it, in one mesh, its faces 200 times shorter, had 40,000 times as many a square meter, each far
//! too small to see. Blender took 10 GB for them, or ran out of memory and closed with the user's unsaved work (the
//! review of 27 December 2026). So where a face's cells are far smaller a level is taken no further than they could be
//! seen from, nor than twice as many of them round the drone as a level reaches elsewhere ([`Seen`]): what stands on a
//! wide ground is drawn as finely as it is by itself. The coarsest level has all of its cells, one a face. A face with none left out is walked over as ever; one that's only
//! near enough in part gets those round its own point nearest the eye.

use crate::below::{Elsewhere, Search, World, on_faces};
use crate::chart::{Chart, V3};
use crate::mesh::Mesh;
use crate::numbers::int_float;
use crate::settle::py_dist;
use crate::smooth::Stop;
use dashu::integer::IBig;

/// What a level is built to be seen from: the eye and the point below it (map units), how many of its cells off the eye
/// anything of it is last seen, and how many round the point below it's drawn out to. Both by the cells there, wherever
/// on the map those are
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Seen {
    pub eye: V3,
    pub foot: V3,
    pub cells: f64,
    pub round: f64,
}

/// Till when what was left out of a level needn't be there: the eye and the point below it that told so, each with how
/// far it may go (map units). `short`: and where there was no room for all of it ([`crate::cells::MOST_CELLS`]), the
/// point it's round and how far from that the drone may go
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Clear {
    pub eye: (V3, f64),
    pub foot: (V3, f64),
    pub short: Option<(V3, f64)>,
}

impl Clear {
    /// Whether it holds for an eye and the point below it, the build's map units each `scale` of theirs
    pub fn holds(&self, scale: f64, eye: V3, foot: V3) -> bool {
        let within = |(from, may): (V3, f64), to: V3| py_dist(from, to) <= scale * may;
        within(self.eye, eye) && within(self.foot, foot) && self.short.is_none_or(|short| within(short, foot))
    }

    /// The same for a level that ends short, for there was no room for more of it: the nearest left out so far off its
    /// middle, a cell so long there. It's built again round the drone once that has gone half the way, or a few cells
    /// where that's hardly any, not to be built anew every moment
    pub(crate) fn ends_short(clear: Option<Clear>, middle: V3, off: f64, cell: f64) -> Clear {
        let all = Clear { eye: (middle, f64::INFINITY), foot: (middle, f64::INFINITY), short: None };
        Clear { short: Some((middle, (0.5 * off).max(FEW_CELLS * cell))), ..clear.unwrap_or(all) }
    }

    /// The same with its points placed in another map
    pub fn placed(self, at: impl Fn(V3) -> V3) -> Clear {
        let placed = |(from, may): (V3, f64)| (at(from), may);
        Clear { eye: placed(self.eye), foot: placed(self.foot), short: self.short.map(placed) }
    }

    /// Something left out, so far off the eye and the point below at least (`off`): it's past where cells so long are
    /// seen from, or else past where they're drawn out to
    pub(crate) fn told(&mut self, seen: &Seen, cell: f64, [eye, foot]: [f64; 2]) {
        let (seen_from, drawn_to) = (seen.cells * cell, seen.round * cell);
        if eye / seen_from >= foot / drawn_to {
            self.eye.1 = self.eye.1.min(eye - seen_from);
        } else {
            self.foot.1 = self.foot.1.min(foot - drawn_to);
        }
    }
}

impl Seen {
    /// However far off, however small
    pub const ALL: Seen = Seen::from([0.0; 3], f64::INFINITY);

    /// As far off as so many of its cells are seen
    pub const fn from(eye: V3, cells: f64) -> Seen {
        Seen { eye, foot: eye, cells, round: f64::INFINITY }
    }

    /// Nothing left out yet
    pub(crate) fn clear(&self) -> Clear {
        Clear { eye: (self.eye, f64::INFINITY), foot: (self.foot, f64::INFINITY), short: None }
    }

    /// Whether a cell so long is left out, so far off the eye and the point below it
    pub(crate) fn past(&self, cell: f64, [eye, foot]: [f64; 2]) -> bool {
        eye > ROOM * self.cells * cell || foot > ROOM * self.round * cell
    }
}

/// Built so many times as far out as there's anything to see, so that the eye can go a way before it's built again
pub(crate) const ROOM: f64 = 1.5;
/// A level that ends short holds for a drone that goes this many of its cells at least ([`Clear::ends_short`])
const FEW_CELLS: f64 = 8.0;
/// Told by the mesh's coordinates as floats, how far off a face is may be out by this share of them
const FLOATS_TELL: f64 = 1e-12;

/// What of a level isn't taken as far as its window goes, face by face
#[derive(Debug, Clone)]
pub struct OwnReach {
    /// The faces the level's own walk leaves out, by the mesh's faces: those only taken in part, or not at all
    pub out: Vec<bool>,
    /// Those of them that are taken in part: how far from the eye (map units), and the face's own point nearest it, on
    /// each of its folds that near
    pub parts: Vec<(f64, Elsewhere)>,
    pub clear: Clear,
}

impl OwnReach {
    /// What of a level of m cells across a face, its own unit scale map units, isn't taken as far as its window round a
    /// center goes (map units from the anchor's point; with a ring round it out to `ring`): None where all of it is, as
    /// on every map whose faces are much alike. A face is taken as far as its longest cell is wanted. By a corner of
    /// many faces of a smooth map that's many times its others, and more with every level: with `by_cell` what else is
    /// too far off for its size is for the caller to leave out ([`Seen::past`]); without, such a face is taken as far as
    /// a walk from its point nearest the eye goes, by the cells there ([`Mesh::past_corner`])
    #[allow(clippy::too_many_arguments)]
    pub fn of(
        mesh: &Mesh,
        chart: &Chart,
        search: &Search,
        world: &World,
        (m, scale): (&IBig, f64),
        (center, [window, ring]): (V3, [f64; 2]),
        (seen, by_cell): (&Seen, bool),
    ) -> Result<Option<OwnReach>, Stop> {
        let (apart, high) = (py_dist(seen.eye, center), py_dist(seen.eye, seen.foot));
        let foot_apart = py_dist(seen.foot, center);
        let cells = |f: usize| mesh.longest_cell(f, m).map(|cell| cell * scale);
        let shorter = |f: usize| {
            let cell = cells(f)[0];
            (ROOM * seen.cells * cell + apart).min(ROOM * seen.round * cell + foot_apart) < window
        };
        // (the coarsest level is one cell a face: with none of it a face too small for the others would be bare)
        if *m <= IBig::ONE || !(0..mesh.len()).any(shorter) {
            return Ok(None);
        }
        let anchor = world.anchor_float(chart)?;
        let to_mesh = 1.0 / (world.rho * int_float(&world.n));
        let eye = [0, 1, 2].map(|k| anchor[k] + seen.eye[k] * to_mesh);
        let slack = FLOATS_TELL * (1.0 + py_dist(eye, [0.0; 3]));
        // (a map unit is none of the mesh's past 1,024 halvings: compared in those)
        let off_map = |off: f64| if off > 0.0 { off / to_mesh } else { 0.0 };
        let mut own = OwnReach { out: vec![false; mesh.len()], parts: Vec::new(), clear: seen.clear() };
        let mut parts = Vec::new();
        for f in (0..mesh.len()).filter(|&f| shorter(f)) {
            let off = py_dist(search.middle[f], eye);
            let [nearest, furthest] = [-1.0, 1.0].map(|way| off_map(off + way * (search.radius[f] + slack)));
            // (out of the window, or all of it near enough: nothing to leave out)
            let [cell, longest] = cells(f);
            if nearest > apart + ring || !seen.past(cell, [furthest, furthest + high]) {
                continue;
            }
            own.out[f] = true;
            let reach = ROOM * (seen.cells * longest).min(seen.round * longest + high / ROOM);
            if nearest <= reach {
                parts.push((f, reach.min(apart + ring)));
            } else {
                own.clear.told(seen, longest, [nearest, nearest - high]);
            }
        }
        for (&(f, reach), (off, there)) in parts.iter().zip(on_faces(mesh, chart, search, world, seen.eye, &parts)?) {
            // (what's past the window isn't the level's however near the eye comes)
            let [cell, longest] = cells(f);
            let mut reach = reach;
            if let (false, true, Some(nearest)) = (by_cell, longest > cell, there.first()) {
                let (g, i, j) = nearest.on_level(mesh, world, m)?;
                let key = mesh.key(g, &i, &j, m);
                let step = mesh.cell_at(chart, m, &key)?;
                // (by so many faces cells are several times longer than wide, and a level is chosen by their mean)
                let cell = if mesh.by_many_faces(f) { step * scale } else { cell.max(step * scale) };
                let by_cells = |times: f64| (times * seen.cells * cell).min(times * seen.round * cell + high);
                let past = |times: f64| -> Result<f64, Stop> {
                    Ok(scale * mesh.past_corner(chart, m, &key, times * seen.cells, step)?)
                };
                let (off, round) = (nearest.off, past(ROOM)?);
                let to_round = off.hypot(round);
                reach = reach.min(by_cells(ROOM)).min(to_round);
                if reach < apart + ring {
                    // (half of the way there is: toward the corner the cells it's told by get longer)
                    let clear = 0.5 * (off.max(reach) - by_cells(1.0));
                    // (what's taken round the corner is told by the way there over the surface, however far off that is)
                    let clear = if to_round <= reach { clear.max(round - past(1.0)?.min(round)) } else { clear };
                    own.clear.eye.1 = own.clear.eye.1.min(clear);
                }
            } else if reach < apart + ring {
                let off = off.max(reach);
                own.clear.told(seen, longest, [off, off - high]);
            }
            own.parts.extend(there.into_iter().filter(|there| there.off <= reach).map(|there| (reach, there)));
        }
        Ok(own.out.contains(&true).then_some(own))
    }
}
