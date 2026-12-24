//! The arches drawn now, for a host that points one out (the first lesson's: lesson.gd): where the hole under each beam
//! is, which way is through it, and how wide it is.

use super::*;

/// An arch's hole: its middle, the way through it, the way up in it, its radius (all in map units) and its level
pub struct Arch {
    pub level: i64,
    pub middle: V3,
    pub through: V3,
    pub up: V3,
    pub radius: f64,
}

impl Frames {
    /// The arches of the instanced levels shown whose hole's middle is within so far of a point and whose radius is
    /// between these (map units), the nearest first
    pub fn arches(&self, map: &FramesMap, near: V3, within: f64, radii: [f64; 2]) -> Vec<Arch> {
        let Some((height, hole)) = map.opening else { return Vec::new() };
        let mut out: Vec<(f64, Arch)> = Vec::new();
        for slot in self.slots.iter().filter(|s| s.node.is_visible()) {
            let (Some(level), Some(built)) = (slot.level, slot.built.as_ref()) else { continue };
            let Some((_, offset, scale)) = built.placed.as_ref() else { continue };
            let p = &built.pieces;
            for n in (0..p.kinds.len()).filter(|&n| p.kinds[n] == 1) {
                let radius = scale * p.scale * p.sizes[n] * hole;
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
                    out.push((off, Arch { level, middle, through: axis(1), up: z, radius }));
                }
            }
        }
        out.sort_by(|a, b| a.0.total_cmp(&b.0));
        out.into_iter().map(|(_, arch)| arch).collect()
    }
}
