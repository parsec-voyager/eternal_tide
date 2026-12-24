//! Polygons laid out as a mesh is written: each with its own corners, the arrays Blender keeps,
//! worked out where they were built, so the host's own thread only copies them in.

use eternal_return_engine::tiling::face_topology;

/// A mesh's arrays: its vertices (three numbers each, from its middle), each face corner's vertex, each face's first
/// corner, the edges (two vertices each), each face corner's edge, and what each vertex's color is looked up by (a
/// bar's code, a face of the map: its polygon's)
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Laid {
    pub vertices: Vec<f32>,
    pub corner_verts: Vec<i32>,
    pub face_starts: Vec<i32>,
    pub edges: Vec<i32>,
    pub corner_edges: Vec<i32>,
    pub looks: Vec<u32>,
}

impl Laid {
    /// Polygons laid out: their corners in a row, how many each has, what each one's color is looked up by; `convex`:
    /// those of five corners or more cut into quadrilaterals from their first corner (they're convex and flat: Blender
    /// takes ten times as long over a polygon of any outline)
    pub fn new(corners: Vec<f32>, sizes: &[i64], looks: &[u32], convex: bool) -> Result<Laid, String> {
        let count: i64 = sizes.iter().sum();
        if sizes.len() != looks.len() || corners.len() as i64 != 3 * count {
            return Err(format!("{} polygons of {count} corners, {} numbers", sizes.len(), corners.len()));
        }
        let fan = convex && sizes.iter().any(|&size| size > 4);
        let topology = face_topology(sizes, fan).map_err(|bad| bad.0)?;
        let looks = sizes.iter().zip(looks).flat_map(|(&size, &look)| std::iter::repeat_n(look, size as usize));
        Ok(Laid {
            vertices: corners,
            corner_verts: topology.corner_vert,
            face_starts: topology.face_starts,
            edges: topology.edges,
            corner_edges: topology.corner_edge,
            looks: looks.collect(),
        })
    }
}

/// Each vertex's color from a table of colors (RGBA each) by what it's looked up by. None for a table too short.
pub fn colors(looks: &[u32], table: &[f32]) -> Option<Vec<f32>> {
    let table = table.chunks_exact(4).map(|c| [c[0], c[1], c[2], c[3]]).collect::<Vec<[f32; 4]>>();
    let mut out = Vec::with_capacity(4 * looks.len());
    for &look in looks {
        out.extend_from_slice(table.get(look as usize)?);
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pentagon_is_fanned_and_every_vertex_has_its_polygons_color() {
        let corners: Vec<f32> = (0..24).map(|x| x as f32).collect();
        let laid = Laid::new(corners.clone(), &[3, 5], &[1, 0], true).unwrap();
        assert_eq!(laid.vertices, corners);
        // (a triangle, then a pentagon as a quadrilateral and a triangle)
        assert_eq!(laid.face_starts, [0, 3, 7]);
        assert_eq!(laid.looks, [1, 1, 1, 0, 0, 0, 0, 0]);
        let table = [0.0, 0.1, 0.2, 1.0, 0.5, 0.6, 0.7, 1.0];
        let painted = colors(&laid.looks, &table).unwrap();
        assert_eq!(painted[..4], table[4..]);
        assert_eq!(painted[12..16], table[..4]);
        assert!(colors(&laid.looks, &table[..4]).is_none());
        assert!(Laid::new(corners, &[3, 4], &[1, 0], true).is_err());
    }
}
