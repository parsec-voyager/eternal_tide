//! The other folds of the faces a walk over a level's cells goes through ([`crate::cells`], [`crate::floor`]): a face's
//! grid goes out from where the walk came in and ends where the window does, and a face bent back on itself may come
//! into the window again further on. Without those, by a patch folded over its own corner half a tile lower, a level
//! had none of its bars on the upper sheet, right under the drone (31 December 2026; the 3D frames have gone on to
//! them since the 26th: [`crate::mesh_pieces::Beyond`]).

use std::collections::HashMap;

use dashu::integer::IBig;

use crate::below::Others;
use crate::mesh::{Grid, Mesh};
use crate::mesh_pieces::on_lattice;
use crate::smooth::Stop;

/// A range of a grid's lines along I and along J, from its own point: the first and the last
pub(crate) type Lines = [(i64, i64); 2];

/// What a walk has gone through of its faces, and the folds still to go to
#[derive(Default)]
pub(crate) struct Folds {
    /// Each face's grids: the point one's round and its lines
    grids: HashMap<usize, Vec<([IBig; 2], Lines)>>,
    left: Vec<(usize, IBig, IBig)>,
}

impl Folds {
    /// A face gone through by a grid round one of its points: where else it comes within reach is gone to later
    /// ([`Folds::next`]), unless that's told already (no `others`)
    pub(crate) fn walked(
        &mut self,
        mesh: &Mesh,
        others: Option<&Others>,
        (f, i, j): (usize, &IBig, &IBig),
        m: &IBig,
        grid: &Grid,
    ) -> Result<(), Stop> {
        let ends = |x: &IBig, (low, high): (i64, i64)| x + IBig::from(low) <= IBig::ZERO && x + IBig::from(high) >= *m;
        let whole = ends(i, grid.di) && ends(j, grid.dj);
        self.grids.entry(f).or_default().push(([i.clone(), j.clone()], [grid.di, grid.dj]));
        if let (false, Some(others)) = (whole, others) {
            for uv in others.dips(f, None)? {
                let (i, j) = on_lattice(mesh, f, uv, m)?;
                self.left.push((f, i, j));
            }
        }
        Ok(())
    }

    /// Whether a point of a face is in what was gone through of it
    pub(crate) fn holds(&self, f: usize, i: &IBig, j: &IBig) -> bool {
        self.before(f, i, j).iter().any(|lines| lines.iter().all(|&(low, high)| low <= 0 && high >= 0))
    }

    /// The next of the folds no grid came to
    pub(crate) fn next(&mut self) -> Option<(usize, IBig, IBig)> {
        while let Some((f, i, j)) = self.left.pop() {
            if !self.holds(f, &i, &j) {
                return Some((f, i, j));
            }
        }
        None
    }

    /// The lines of the grids a face was gone through by, from a point of it
    pub(crate) fn before(&self, f: usize, i: &IBig, j: &IBig) -> Vec<Lines> {
        let of_face = self.grids.get(&f).into_iter().flatten();
        of_face
            .filter_map(|(at, lines)| {
                let [a, b] = [&at[0] - i, &at[1] - j].map(|off| i64::try_from(off).ok());
                let from = |(low, high): (i64, i64), off: i64| (low.saturating_add(off), high.saturating_add(off));
                Some([from(lines[0], a?), from(lines[1], b?)])
            })
            .collect()
    }
}

/// Whether the square cell at a point is one of a grid's
pub(crate) fn is_in([i, j]: [i64; 2], lines: &Lines) -> bool {
    [i, j].iter().zip(lines).all(|(&x, &(low, high))| low <= x && x < high)
}
