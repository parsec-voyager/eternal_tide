//! The gates drawn now, for a host that points one out (the first lesson's: lesson.gd): where the way under each beam,
//! between its two posts, is, which way is through it, and how high and wide it is.

use super::*;

/// A gate: the middle of its opening, the way through it, the way up in it, its radius (solids::opening()) and half its
/// beam's length (all in map units), and its level
pub struct Gate {
    pub level: i64,
    pub middle: V3,
    pub through: V3,
    pub up: V3,
    pub radius: f64,
    pub half: f64,
}

impl Frames {
    /// The gates of the instanced levels shown whose middle is within so far of a point and whose radius is between
    /// these (map units), the nearest first
    pub fn gates(&self, map: &FramesMap, near: V3, within: f64, radii: [f64; 2]) -> Vec<Gate> {
        let Some((height, opening)) = map.opening else { return Vec::new() };
        let mut out: Vec<(f64, Gate)> = Vec::new();
        for slot in self.slots.iter().filter(|s| s.node.is_visible()) {
            let (Some(level), Some(built)) = (slot.level, slot.built.as_ref()) else { continue };
            let Some((_, offset, scale)) = built.placed.as_ref() else { continue };
            let p = &built.pieces;
            for n in (0..p.kinds.len()).filter(|&n| p.kinds[n] == 1) {
                let length = scale * p.scale * p.sizes[n];
                let radius = length * opening;
                if !(radius >= radii[0] && radius <= radii[1]) {
                    continue;
                }
                let axis = |k: usize| [0, 1, 2].map(|r| p.frames[n][3 * r + k]);
                let (x, z) = (axis(0), axis(2));
                let lift = height + p.bends.get(n).copied().unwrap_or(0.0);
                let middle = [0, 1, 2].map(|r| {
                    let local = p.places[n][r] + p.sizes[n] * (0.5 * x[r] + lift * z[r]);
                    offset[r] + scale * (p.origin[r] + p.scale * local)
                });
                let off = [0, 1, 2].map(|r| (middle[r] - near[r]).powi(2)).iter().sum::<f64>().sqrt();
                if off <= within {
                    out.push((off, Gate { level, middle, through: axis(1), up: z, radius, half: 0.5 * length }));
                }
            }
        }
        out.sort_by(|a, b| a.0.total_cmp(&b.0));
        out.into_iter().map(|(_, gate)| gate).collect()
    }
}
