//! The meshes a copies map's solids are drawn with, one for each level of detail (cut.rs): corners that say where on a
//! rounded cone they go, which copies.gdshaderinc's placed() then works out for each solid and each eye. A corner is,
//! across the side (-1 to 1, outline to outline) and along it (0 to 1), and 0; or of a ball at an end, which way from
//! the middle of what's seen of it, and 2 (the first end's) or 4 (the second's) more than how far out to its outline. A
//! small cone's (nearly all of a tree in view) are copies_twig.gdshader's, a thin one's copies_line.gdshader's. A
//! disk's corners are of its two faces and its round edge (disk_placed()), a box's of its sides (copies_block.gdshader), a
//! tiny one's of what it covers of the view (copies_chip.gdshader), a bend's of its skin (copies_bend.gdshader).

use super::batch::{FLOATS, Instances};
use super::cut::{CUTS, Cut};
use super::view::{BANDS, Ends};
use godot::classes::mesh::{ArrayType, PrimitiveType};
use godot::classes::multi_mesh::TransformFormat;
use godot::classes::{
    ArrayMesh, MultiMesh, MultiMeshInstance3D, ShaderMaterial, geometry_instance_3d::ShadowCastingSetting,
};
use godot::prelude::*;
use std::f64::consts::TAU;

/// What a level's drawn as, a material each, in the order they're drawn: what's likely nearest first, as a GPU works
/// out no pixel that's behind what's there already. What the eye may be inside of; the big cones; the small ones; the
/// thinnest; the tiny boxes and the others; the bends; the disks; those thinner than a pixel; and the biggest disks, which
/// are the ground, behind all that stands on it
#[derive(Clone, Copy, PartialEq)]
pub(super) enum Look {
    Inside,
    Cone,
    Twig,
    Line,
    Bow,
    Chip,
    Block,
    Bend,
    Disk,
    Leaf,
    Ground,
}
/// Their shaders
pub(super) const SHADERS: [&str; 11] = [
    "copies_inside",
    "copies",
    "copies_twig",
    "copies_line",
    "copies_bow",
    "copies_chip",
    "copies_block",
    "copies_bend",
    "copies_disk",
    "copies_leaf",
    "copies_disk",
];
/// A disk of a level for this many pixels or more is the ground
const GROUND: f64 = 400.0;

pub(super) fn look_of(level: usize) -> Look {
    match CUTS[level] {
        Cut::Line => Look::Line,
        Cut::Bow { .. } => Look::Bow,
        Cut::Chip => Look::Chip,
        Cut::Small { .. } => Look::Twig,
        Cut::Large { .. } => Look::Cone,
        Cut::Leaf { .. } => Look::Leaf,
        Cut::Disk { pixels, .. } if pixels < GROUND => Look::Disk,
        Cut::Disk { .. } => Look::Ground,
        Cut::Inside { .. } | Cut::InsideDisk { .. } => Look::Inside,
        Cut::Block { .. } | Cut::InsideBlock { .. } => Look::Block,
        Cut::Bend { .. } | Cut::RoundBend { .. } => Look::Bend,
    }
}

fn share(k: usize, of: usize) -> f32 {
    k as f32 / of as f32
}

fn mesh(level: usize) -> Gd<ArrayMesh> {
    match CUTS[level] {
        Cut::Line => small(1, 0),
        Cut::Small { ways, rows } => small(ways, rows),
        Cut::Large { strips, rows, ends, wedges, rings } => cone([strips, rows], ends, [wedges, rings]),
        Cut::Inside { strips, rows, wedges, rings, .. } => cone([strips, rows], [true, true], [wedges, rings]),
        Cut::Leaf { sides, .. } => leaf(sides),
        Cut::Disk { ways, rows, bands, .. } => disk(ways, rows, bands, false),
        Cut::InsideDisk { ways, rows, bands } => disk(ways, rows, bands, true),
        Cut::Chip => block(0..1, 1),
        Cut::Block { sides, rows } => block(0..sides, rows),
        Cut::InsideBlock { rows } => block(3..9, rows),
        Cut::Bow { pieces } => bend(pieces, 1, 0.0),
        Cut::Bend { pieces, ways } => bend(pieces, ways, 0.0),
        Cut::RoundBend { pieces, ways } => bend(pieces, ways, 1.0),
    }
}

/// What shows of a small cone, as copies_twig.gdshader has it (one way and no rows: a twig, copies_line.gdshader's)
fn small(ways: usize, rows: usize) -> Gd<ArrayMesh> {
    let (mut corners, mut indices) = (Vec::<Vector3>::new(), Vec::<i32>::new());
    // (a corner between the outlines says how much farther out it goes, by how far round they are, squared: 0.5 at
    // most)
    let corner = |way: usize, y: f32, z: f32| {
        let more = if way.is_multiple_of(ways) { 0.0 } else { 1.0 / (3.0 * (ways * ways) as f32) };
        Vector3::new(2.0 * share(way, ways) - 1.0, y, z + more)
    };
    for end in [0.0, 1.0] {
        corners.extend((0..=ways).map(|way| corner(way, end, 0.0)));
    }
    for way in 0..ways as i32 {
        let [a, b] = [way, way + ways as i32 + 1];
        indices.extend([a, a + 1, b, a + 1, b + 1, b]);
    }
    // (a row's two edges meet at the outline: a corner there, and a triangle)
    for row in 0..rows {
        let base = corners.len() as i32;
        let of_row = |way: usize, edge: f32| corner(way, row as f32 + edge, rows as f32);
        corners.extend((0..=ways).map(|way| of_row(way, 0.25)));
        corners.extend((1..ways).map(|way| of_row(way, 0.75)));
        let ends = |way: usize| base + if way.is_multiple_of(ways) { way } else { ways + way } as i32;
        for way in 0..ways {
            let [a, b] = [way, way + 1].map(|way| base + way as i32);
            if way + 1 < ways {
                indices.extend([a, b, ends(way + 1)]);
            }
            if way > 0 {
                indices.extend([a, ends(way + 1), ends(way)]);
            }
        }
    }
    made(corners, indices)
}

/// A cone's side, in so many strips and rows, and the balls at its ends, in so many wedges and rings
fn cone([strips, rows]: [usize; 2], ends: [bool; 2], [wedges, rings]: [usize; 2]) -> Gd<ArrayMesh> {
    let (mut corners, mut indices) = (Vec::<Vector3>::new(), Vec::<i32>::new());
    for row in 0..=rows {
        for strip in 0..=strips {
            corners.push(Vector3::new(2.0 * share(strip, strips) - 1.0, share(row, rows), 0.0));
        }
    }
    let each = strips + 1;
    for (row, strip) in (0..rows).flat_map(|row| (0..strips).map(move |strip| (row, strip))) {
        let [a, b] = [row * each + strip, (row + 1) * each + strip].map(|x| x as i32);
        indices.extend([a, a + 1, b, a + 1, b + 1, b]);
    }
    for (end, _) in [2.0, 4.0].into_iter().zip(ends).filter(|(_, drawn)| *drawn) {
        let middle = corners.len();
        corners.push(Vector3::new(1.0, 0.0, end));
        for ring in 1..=rings {
            for wedge in 0..wedges {
                let (sin, cos) = (TAU * wedge as f64 / wedges as f64).sin_cos();
                corners.push(Vector3::new(cos as f32, sin as f32, end + share(ring, rings)));
            }
        }
        for wedge in 0..wedges {
            let next = (wedge + 1) % wedges;
            let at = |ring: usize, wedge: usize| (middle + 1 + (ring - 1) * wedges + wedge) as i32;
            indices.extend([middle as i32, at(1, wedge), at(1, next)]);
            for ring in 1..rings {
                let [a, b, c, d] = [at(ring, wedge), at(ring, next), at(ring + 1, wedge), at(ring + 1, next)];
                indices.extend([a, c, b, b, c, d]);
            }
        }
    }
    made(corners, indices)
}

/// A disk's outline alone, with corners as far out as makes it as big as the disk
fn leaf(sides: usize) -> Gd<ArrayMesh> {
    let out = (TAU / (sides as f64 * (TAU / sides as f64).sin())).sqrt() as f32;
    let corners = (0..sides).map(|k| Vector3::new(2.0 * share(k, sides), out, 3.0)).collect();
    made(corners, (2..sides as i32).flat_map(|k| [0, k, k - 1]).collect())
}

/// A disk's faces (its other one too, if it may be seen from inside) and its round edge, as copies.gdshaderinc's
/// disk_placed() has them, each triangle's front (Godot's: clockwise) out
fn disk(ways: usize, rows: usize, bands: usize, inside: bool) -> Gd<ArrayMesh> {
    let (mut corners, mut indices) = (Vec::<Vector3>::new(), Vec::<i32>::new());
    for (part, rows) in [(0, rows), (1, rows), (2, bands)] {
        if part == 1 && !inside {
            continue;
        }
        let base = corners.len();
        for row in 0..=rows {
            for way in 0..=ways {
                corners.push(Vector3::new(2.0 * share(way, ways) - 1.0, share(row, rows), part as f32));
            }
        }
        for (row, way) in (0..rows).flat_map(|row| (0..ways).map(move |way| (row, way))) {
            let [a, b] = [row, row + 1].map(|row| (base + row * (ways + 1) + way) as i32);
            // (round the eye the ways of a face go clockwise from above; the edge goes up and to the right)
            let quad = if part == 1 { [a, b + 1, b, a, a + 1, b + 1] } else { [a, b, b + 1, a, b + 1, a + 1] };
            indices.extend(quad);
        }
    }
    made(corners, indices)
}

/// A bend's skin, as copies_bend.gdshader has it, its parts round marked so that it's told which it is (1: all of it)
fn bend(pieces: usize, ways: usize, round: f32) -> Gd<ArrayMesh> {
    let (mut corners, mut indices) = (Vec::<Vector3>::new(), Vec::<i32>::new());
    for (piece, way) in (0..=pieces).flat_map(|piece| (0..=ways).map(move |way| (piece, way))) {
        corners.push(Vector3::new(2.0 * share(way, ways) - 1.0, share(piece, pieces), round));
    }
    for (piece, way) in (0..pieces).flat_map(|piece| (0..ways).map(move |way| (piece, way))) {
        let [a, b] = [piece, piece + 1].map(|piece| (piece * (ways + 1) + way) as i32);
        indices.extend([a, a + 1, b, a + 1, b + 1, b]);
    }
    made(corners, indices)
}

/// Some sides of a box, as copies_block.gdshader numbers them, each in so many rows both ways
fn block(sides: std::ops::Range<usize>, rows: usize) -> Gd<ArrayMesh> {
    let (mut corners, mut indices) = (Vec::<Vector3>::new(), Vec::<i32>::new());
    for side in sides {
        let base = corners.len();
        for (row, k) in (0..=rows).flat_map(|row| (0..=rows).map(move |k| (row, k))) {
            corners.push(Vector3::new(share(k, rows), share(row, rows), side as f32));
        }
        for (row, k) in (0..rows).flat_map(|row| (0..rows).map(move |k| (row, k))) {
            let [a, b] = [row, row + 1].map(|row| (base + row * (rows + 1) + k) as i32);
            indices.extend([a, a + 1, b + 1, a, b + 1, b]);
        }
    }
    made(corners, indices)
}

pub(super) fn made(corners: Vec<Vector3>, indices: Vec<i32>) -> Gd<ArrayMesh> {
    let mut arrays = VarArray::new();
    arrays.resize(ArrayType::MAX.ord() as usize, &Variant::nil());
    arrays.set(ArrayType::VERTEX.ord() as usize, &PackedVector3Array::from(corners).to_variant());
    arrays.set(ArrayType::INDEX.ord() as usize, &PackedInt32Array::from(indices).to_variant());
    let mut mesh = ArrayMesh::new_gd();
    mesh.add_surface_from_arrays(PrimitiveType::TRIANGLES, &arrays);
    mesh
}

/// A level's solids: its node, their MultiMesh, how many instances that has by their bands (view.rs), how many of them
/// are drawn, and how many it has room for
pub(super) struct Level {
    pub node: Gd<MultiMeshInstance3D>,
    solids: Gd<MultiMesh>,
    ends: Ends,
    pub drawn: usize,
    room: usize,
}

impl Level {
    pub fn new(level: usize, material: &Gd<ShaderMaterial>) -> Level {
        Level::made(&format!("solids{level}"), &mesh(level), material)
    }

    pub fn made(name: &str, mesh: &Gd<ArrayMesh>, material: &Gd<ShaderMaterial>) -> Level {
        // (the shader places every corner by the camera: never culled, wherever the node is)
        let everywhere = Aabb::new(Vector3::splat(-1.0e15), Vector3::splat(2.0e15));
        let mut solids = MultiMesh::new_gd();
        solids.set_transform_format(TransformFormat::TRANSFORM_3D);
        solids.set_use_custom_data(true);
        solids.set_custom_aabb(everywhere);
        solids.set_mesh(mesh);
        let mut node = MultiMeshInstance3D::new_alloc();
        node.set_name(name);
        node.set_multimesh(&solids);
        node.set_material_override(material);
        node.set_cast_shadows_setting(ShadowCastingSetting::OFF);
        node.set_custom_aabb(everywhere);
        // (its instances' transforms are the shader's numbers: the world's own axes, whatever the map's node is scaled
        // by)
        node.set_as_top_level(true);
        node.set_visible(false);
        Level { node, solids, ends: [0; BANDS], drawn: 0, room: 0 }
    }

    /// How many it has, drawn or not
    pub fn count(&self) -> usize {
        self.ends[BANDS - 1]
    }

    /// Other instances, all of them drawn till show() says otherwise
    pub fn set(&mut self, instances: Instances) {
        let Instances { mut floats, ends } = instances;
        self.ends = ends;
        let count = self.count();
        self.drawn = count;
        self.node.set_visible(count > 0);
        if count == 0 {
            return;
        }
        // (room to spare, and given back once it's mostly spare: another size is another buffer on the GPU)
        if count > self.room || count < self.room / 8 {
            self.room = (count + count / 2).next_multiple_of(64);
            self.solids.set_instance_count(self.room as i32);
        }
        floats.resize(self.room * FLOATS, 0.0);
        self.solids.set_buffer(&PackedFloat32Array::from(floats));
        self.solids.set_visible_instance_count(count as i32);
    }

    /// The bands up to this one drawn, and none after it
    pub fn show(&mut self, band: usize) {
        let drawn = self.ends[band];
        if drawn != self.drawn {
            self.drawn = drawn;
            self.solids.set_visible_instance_count(drawn as i32);
        }
    }
}
