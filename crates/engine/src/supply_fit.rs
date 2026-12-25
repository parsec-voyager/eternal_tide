//! A mesh's points moved so that its smooth surface passes through the places wanted at its vertices (the add-on's
//! layout.fit(), for "Tile Selected Object"): a subdivision surface shrinks inside its mesh, so a shape laid out as a
//! mesh and flown smooth would come out thinner than it is.
//!
//! A vertex's point on the smooth surface (its limit point) is a blend of the mesh's points round it, by weights that
//! are its corner's row of its shape's limit masks (subdivide's Shape). Rounds move each point by how far its limit
//! point misses.

use crate::chart::V3;
use crate::smooth::Stop;
use crate::subdivide::{Shape, ShapeKey};
use crate::supply::Supplier;
use crate::weights::Weights;
use std::collections::HashMap;
use std::collections::hash_map::Entry;

/// The rounds stop once every limit point is this close to where it's wanted (times the mesh's size), or after so many
/// (each closes the gap by a ninth at least: the masks' weights are positive and sum to 1, and a regular vertex's damp
/// the finest wiggle, a point up and its neighbors down, to a ninth)
const TOLERANCE: f64 = 1e-9;
const ROUNDS: usize = 1000;

/// A mesh fitted: its vertices' new points, the worst miss of a limit point as a share of the mesh's size, and how many
/// rounds that took
#[derive(Debug, Clone, PartialEq)]
pub struct Fit {
    pub points: Vec<V3>,
    pub miss: f64,
    pub rounds: usize,
}

/// A vertex's limit point's blend: the vertices it's of, each with its weight (none: a vertex on no face)
type Blend = Vec<(usize, f64)>;

impl Supplier {
    /// Each vertex's limit point as a blend of the mesh's points: its corner's row of the limit masks of the shape of
    /// the first face it's on. A vertex on no face has none.
    pub fn limit_blends(&self) -> Result<Vec<Blend>, Stop> {
        let mut blends = vec![Vec::new(); self.positions.len()];
        // (a face's shape and vertices, and a shape's masks, worked out once: most faces share a few shapes)
        let mut faces: HashMap<usize, (ShapeKey, Vec<usize>)> = HashMap::new();
        let mut masks: HashMap<ShapeKey, Weights> = HashMap::new();
        for (x, blend) in blends.iter_mut().enumerate() {
            let Some(&f) = self.faces_of[x].iter().min() else { continue };
            if let Entry::Vacant(face) = faces.entry(f) {
                let (key, vertices, _) = self.shape_round(f)?;
                masks.entry(key.clone()).or_insert_with_key(|key| Shape::new(key.clone()).limits());
                face.insert((key, vertices));
            }
            let (key, vertices) = &faces[&f];
            let row = self.loops[f].iter().position(|&y| y == x).and_then(|corner| masks[key].blend(corner));
            let row = row.ok_or_else(|| Stop::Bad(format!("vertex {x}: no limit mask")))?;
            *blend = row.weights().filter(|(_, weight)| *weight != 0.0).map(|(y, w)| (vertices[y], w)).collect();
        }
        Ok(blends)
    }

    /// The mesh's points moved until its limit points are the points it was given (see the module's notes). An error
    /// where the rounds don't close in on them.
    pub fn fitted(&self) -> Result<Fit, Stop> {
        self.fitted_by(&self.positions, <[V3]>::to_vec)
    }

    /// fitted(), of the mesh another one's points make this one's (`made`: this one's vertices, the other's own first):
    /// the other's points, moved until the limit points of its vertices are the ones wanted
    pub fn fitted_by(&self, wanted: &[V3], made: impl Fn(&[V3]) -> Vec<V3>) -> Result<Fit, Stop> {
        let blends = self.limit_blends()?;
        let spread = |a: usize| {
            let (least, most) = wanted
                .iter()
                .fold((f64::INFINITY, f64::NEG_INFINITY), |(least, most), p| (least.min(p[a]), most.max(p[a])));
            most - least
        };
        let size = spread(0).max(spread(1)).max(spread(2));
        let size = if size > 0.0 { size } else { 1.0 };
        let mut points = wanted.to_vec();
        let mut worst = f64::INFINITY;
        for rounds in 0..=ROUNDS {
            let mesh = made(&points);
            let misses: Vec<V3> = (0..points.len())
                .map(|x| {
                    let mut limit = if blends[x].is_empty() { mesh[x] } else { [0.0; 3] };
                    for &(y, weight) in &blends[x] {
                        limit = [0, 1, 2].map(|a| limit[a] + weight * mesh[y][a]);
                    }
                    [0, 1, 2].map(|a| wanted[x][a] - limit[a])
                })
                .collect();
            let last = worst;
            worst = misses.iter().flatten().fold(0.0f64, |most, miss| most.max(miss.abs())) / size;
            if worst <= TOLERANCE || rounds == ROUNDS {
                return Ok(Fit { points, miss: worst, rounds });
            }
            if worst.is_nan() || worst > 2.0 * last {
                return Err(Stop::Bad(format!(
                    "the fit's rounds grew the miss ({last:.3e} to {worst:.3e} of the mesh's size)"
                )));
            }
            for (point, miss) in points.iter_mut().zip(&misses) {
                *point = [0, 1, 2].map(|a| point[a] + miss[a]);
            }
        }
        unreachable!("the last round returns")
    }
}
