//! The meshes a copies map's solids are drawn with, one for each level of detail: corners that say where on a rounded
//! cone they go, which copies.gdshaderinc's placed() then works out for each solid and each eye. A corner is, across
//! the side (-1 to 1, outline to outline) and along it (0 to 1), and 0; or of a ball at an end, which way from the
//! middle of what's seen of it, and 2 (the first end's) or 4 (the second's) more than how far out to its outline.

use godot::classes::mesh::{ArrayType, PrimitiveType};
use godot::classes::multi_mesh::TransformFormat;
use godot::classes::{
    ArrayMesh, MultiMesh, MultiMeshInstance3D, ShaderMaterial, geometry_instance_3d::ShadowCastingSetting,
};
use godot::prelude::*;
use std::f64::consts::TAU;

/// How a level of detail cuts a solid up, one whose radius is up to so many pixels: its side in how many strips, each
/// in how many rows; a ball at an end in how many wedges, each in how many rings (none: no balls, the solid's a line).
///
/// A flat strip is off the round side by its turn squared over 8 of the radius, and each level is cut so that this
/// stays about half a pixel: so a level's change is never seen, nor when it came. (Rows add nothing to the shape: they
/// keep a wall's corners by the eye near it, for float32's sake.) Nearly all of a tree in view is twigs a few pixels
/// thick, so what it costs is the first levels'.
struct Cut {
    pixels: f64,
    strips: usize,
    rows: usize,
    wedges: usize,
    rings: usize,
}

const CUTS: [Cut; LEVELS] = [
    Cut { pixels: 1.5, strips: 2, rows: 1, wedges: 0, rings: 0 },
    Cut { pixels: 3.0, strips: 2, rows: 1, wedges: 6, rings: 1 },
    Cut { pixels: 6.0, strips: 4, rows: 1, wedges: 8, rings: 2 },
    Cut { pixels: 15.0, strips: 6, rows: 1, wedges: 12, rings: 3 },
    Cut { pixels: 40.0, strips: 8, rows: 1, wedges: 20, rings: 4 },
    Cut { pixels: 250.0, strips: 20, rows: 1, wedges: 48, rings: 8 },
    Cut { pixels: f64::INFINITY, strips: 40, rows: 8, wedges: 96, rings: 16 },
    // What the eye may be inside of, all the way round (copies_inside.gdshader)
    Cut { pixels: 40.0, strips: 16, rows: 1, wedges: 20, rings: 8 },
    Cut { pixels: 250.0, strips: 40, rows: 1, wedges: 48, rings: 16 },
    Cut { pixels: f64::INFINITY, strips: 80, rows: 8, wedges: 112, rings: 52 },
];
pub(super) const LEVELS: usize = 10;
/// The levels from here on are for what the eye may be inside of
pub(super) const INSIDE: usize = 7;

/// How a solid's seen: the half of it that faces the eye, all round it from past its point, or maybe from inside
pub(super) enum Seen {
    Half,
    Round,
    Inside,
}

/// The level of detail for a radius of so many pixels
pub(super) fn level_of(pixels: f64, seen: Seen) -> usize {
    let first = |levels: std::ops::Range<usize>| {
        let last = levels.end - 1;
        levels.into_iter().find(|&level| pixels <= CUTS[level].pixels).unwrap_or(last)
    };
    match seen {
        Seen::Half => first(0..INSIDE),
        Seen::Round => (first(0..INSIDE) + 1).min(INSIDE - 1),
        Seen::Inside => first(INSIDE..LEVELS),
    }
}

/// How many triangles a level's solid has
pub(super) fn triangles(level: usize) -> usize {
    let Cut { strips, rows, wedges, rings, .. } = CUTS[level];
    2 * strips * rows + if rings > 0 { 2 * wedges * (2 * rings - 1) } else { 0 }
}

impl Cut {
    fn mesh(&self) -> Gd<ArrayMesh> {
        let (mut corners, mut indices) = (Vec::<Vector3>::new(), Vec::<i32>::new());
        let share = |k: usize, of: usize| k as f32 / of as f32;
        for row in 0..=self.rows {
            for strip in 0..=self.strips {
                corners.push(Vector3::new(2.0 * share(strip, self.strips) - 1.0, share(row, self.rows), 0.0));
            }
        }
        let each = self.strips + 1;
        for (row, strip) in (0..self.rows).flat_map(|row| (0..self.strips).map(move |strip| (row, strip))) {
            let [a, b] = [row * each + strip, (row + 1) * each + strip].map(|x| x as i32);
            indices.extend([a, a + 1, b, a + 1, b + 1, b]);
        }
        for end in [2.0, 4.0] {
            if self.rings == 0 {
                break;
            }
            let middle = corners.len();
            corners.push(Vector3::new(1.0, 0.0, end));
            for ring in 1..=self.rings {
                for wedge in 0..self.wedges {
                    let (sin, cos) = (TAU * wedge as f64 / self.wedges as f64).sin_cos();
                    corners.push(Vector3::new(cos as f32, sin as f32, end + share(ring, self.rings)));
                }
            }
            for wedge in 0..self.wedges {
                let next = (wedge + 1) % self.wedges;
                let at = |ring: usize, wedge: usize| (middle + 1 + (ring - 1) * self.wedges + wedge) as i32;
                indices.extend([middle as i32, at(1, wedge), at(1, next)]);
                for ring in 1..self.rings {
                    let [a, b, c, d] = [at(ring, wedge), at(ring, next), at(ring + 1, wedge), at(ring + 1, next)];
                    indices.extend([a, c, b, b, c, d]);
                }
            }
        }
        let mut arrays = VarArray::new();
        arrays.resize(ArrayType::MAX.ord() as usize, &Variant::nil());
        arrays.set(ArrayType::VERTEX.ord() as usize, &PackedVector3Array::from(corners).to_variant());
        arrays.set(ArrayType::INDEX.ord() as usize, &PackedInt32Array::from(indices).to_variant());
        let mut mesh = ArrayMesh::new_gd();
        mesh.add_surface_from_arrays(PrimitiveType::TRIANGLES, &arrays);
        mesh
    }
}

/// A level's solids: its node, their MultiMesh, how many instances that has and how many it has room for
pub(super) struct Level {
    pub node: Gd<MultiMeshInstance3D>,
    solids: Gd<MultiMesh>,
    pub count: usize,
    room: usize,
}

impl Level {
    pub fn new(level: usize, material: &Gd<ShaderMaterial>) -> Level {
        // (the shader places every corner by the camera: never culled, wherever the node is)
        let everywhere = Aabb::new(Vector3::splat(-1.0e15), Vector3::splat(2.0e15));
        let mut solids = MultiMesh::new_gd();
        solids.set_transform_format(TransformFormat::TRANSFORM_3D);
        solids.set_use_custom_data(true);
        solids.set_custom_aabb(everywhere);
        solids.set_mesh(&CUTS[level].mesh());
        let mut node = MultiMeshInstance3D::new_alloc();
        node.set_name(&format!("solids{level}"));
        node.set_multimesh(&solids);
        node.set_material_override(material);
        node.set_cast_shadows_setting(ShadowCastingSetting::OFF);
        node.set_custom_aabb(everywhere);
        // (its instances' transforms are the shader's numbers: the world's own axes, whatever the map's node is scaled
        // by)
        node.set_as_top_level(true);
        node.set_visible(false);
        Level { node, solids, count: 0, room: 0 }
    }

    pub fn set(&mut self, mut instances: Vec<f32>) {
        let count = instances.len() / super::batch::FLOATS;
        self.count = count;
        self.node.set_visible(count > 0);
        if count == 0 {
            return;
        }
        // (room to spare, and given back once it's mostly spare: another size is another buffer on the GPU)
        if count > self.room || count < self.room / 8 {
            self.room = (count + count / 2).next_multiple_of(64);
            self.solids.set_instance_count(self.room as i32);
        }
        instances.resize(self.room * super::batch::FLOATS, 0.0);
        self.solids.set_buffer(&PackedFloat32Array::from(instances));
        self.solids.set_visible_instance_count(count as i32);
    }
}
