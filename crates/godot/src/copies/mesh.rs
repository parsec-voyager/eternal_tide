//! The meshes a copies map's solids are drawn with, one for each level of detail: corners that say where on a rounded
//! cone they go, which copies.gdshaderinc's placed() then works out for each solid and each eye. A corner is, across
//! the side (-1 to 1, outline to outline) and along it (0 to 1), and 0; or of a ball at an end, which way from the
//! middle of what's seen of it, and 2 (the first end's) or 4 (the second's) more than how far out to its outline. A
//! small cone's (nearly all of a tree in view) are copies_twig.gdshader's. A disk's corners are of its two faces and its
//! round edge (disk_placed()).

use super::batch::{FLOATS, Instances};
use super::view::{BANDS, Ends};
use godot::classes::mesh::{ArrayType, PrimitiveType};
use godot::classes::multi_mesh::TransformFormat;
use godot::classes::{
    ArrayMesh, MultiMesh, MultiMeshInstance3D, ShaderMaterial, geometry_instance_3d::ShadowCastingSetting,
};
use godot::prelude::*;
use std::f64::consts::TAU;

/// How a level of detail cuts a solid up, one whose radius is up to so many pixels: its side in how many strips, each
/// in how many rows; a ball at an end in how many wedges, each in how many rings (none: no balls, the solid's a line);
/// and, for a solid that comes to a point, the level its second end's ball is cut as.
///
/// A flat strip is off the round side by its turn squared over 8 of the radius, and each level is cut so that this
/// stays about half a pixel: so a level's change is never seen, nor when it came. (Rows add nothing to the shape: they
/// keep a wall's corners by the eye near it, for float32's sake.) What the eye's inside of is seen from as near as its
/// radius, however big it is: its last level is cut for a view some 2,800 pixels across. Nearly all of a tree in view is
/// twigs a few pixels thick, so what it costs is the first levels'.
struct Cut {
    pixels: f64,
    strips: usize,
    rows: usize,
    wedges: usize,
    rings: usize,
    point: Option<usize>,
}

const CUTS: [Cut; LEVELS_OF_CONES] = [
    // (copies_line.gdshader knows of a line along its middle too)
    Cut { pixels: 1.5, strips: 1, rows: 1, wedges: 0, rings: 0, point: None },
    Cut { pixels: 3.0, strips: 2, rows: 1, wedges: 6, rings: 1, point: None },
    Cut { pixels: 6.0, strips: 4, rows: 1, wedges: 8, rings: 2, point: None },
    Cut { pixels: 15.0, strips: 6, rows: 1, wedges: 12, rings: 3, point: None },
    Cut { pixels: 40.0, strips: 8, rows: 1, wedges: 20, rings: 4, point: None },
    Cut { pixels: 250.0, strips: 20, rows: 1, wedges: 48, rings: 8, point: None },
    Cut { pixels: f64::INFINITY, strips: 40, rows: 8, wedges: 96, rings: 16, point: None },
    // What comes to a point (a leaf, a ray): the levels from the fourth to the sixth again, with less at that end
    // (its ball no coarser than the third level's: thousands of tips cut in six had shown the sky by their corners)
    Cut { pixels: 15.0, strips: 6, rows: 1, wedges: 12, rings: 3, point: Some(2) },
    Cut { pixels: 40.0, strips: 8, rows: 1, wedges: 20, rings: 4, point: Some(3) },
    Cut { pixels: 250.0, strips: 20, rows: 1, wedges: 48, rings: 8, point: Some(4) },
    // What the eye may be inside of, all the way round (copies_inside.gdshader)
    Cut { pixels: 40.0, strips: 16, rows: 1, wedges: 20, rings: 8, point: None },
    Cut { pixels: 250.0, strips: 40, rows: 1, wedges: 48, rings: 16, point: None },
    Cut { pixels: f64::INFINITY, strips: 160, rows: 8, wedges: 112, rings: 52, point: None },
];
const LEVELS_OF_CONES: usize = 13;
/// The levels from here on are for what comes to a point, the first of them the fourth level's
const POINTED: usize = 7;
/// The last level before those: for what's big beside how far off it is
pub(super) const LARGE: usize = POINTED - 1;
const FOURTH: usize = 3;
/// The levels from here on are for what the eye may be inside of
const INSIDE: usize = 10;

/// The same for a disk. One thinner than a pixel is its outline alone (sides), of so many corners. Else into how many
/// ways round from under the eye its face is cut, each in how many rows, and its round edge, each in how many bands
/// ([`EDGE`]: a thick one takes a level with more)
enum DiskCut {
    Thin { pixels: f64, sides: usize },
    Round { pixels: f64, ways: usize, rows: usize, bands: usize },
}

const DISK_CUTS: [DiskCut; 10] = [
    DiskCut::Thin { pixels: 2.0, sides: 6 },
    DiskCut::Thin { pixels: 4.0, sides: 8 },
    DiskCut::Thin { pixels: 10.0, sides: 12 },
    DiskCut::Thin { pixels: 40.0, sides: 24 },
    DiskCut::Round { pixels: 10.0, ways: 12, rows: 1, bands: 2 },
    DiskCut::Round { pixels: 30.0, ways: 20, rows: 1, bands: 2 },
    DiskCut::Round { pixels: 100.0, ways: 36, rows: 1, bands: 4 },
    DiskCut::Round { pixels: 400.0, ways: 64, rows: 1, bands: 8 },
    DiskCut::Round { pixels: f64::INFINITY, ways: 96, rows: 8, bands: 20 },
    // For what the eye may be inside of: with its other face
    DiskCut::Round { pixels: f64::INFINITY, ways: 128, rows: 8, bands: 48 },
];
const DISK_INSIDE: usize = DISK_CUTS.len() - 1;
/// How thick (pixels) the round edge of a disk may be for each of its bands squared: half a pixel off, as above, where
/// half of the way round it is seen
const EDGE: f64 = 0.8;

/// The cones' levels, then the disks'
pub(super) const LEVELS: usize = LEVELS_OF_CONES + DISK_CUTS.len();

/// What a level's drawn as, a material each, in the order they're drawn: what's likely nearest first, as a GPU works
/// out no pixel that's behind what's there already. What the eye may be inside of; the big cones; the small ones; the
/// thinnest; the disks; those thinner than a pixel; and the biggest disks, which are the ground, behind all that stands
/// on it
#[derive(Clone, Copy, PartialEq)]
pub(super) enum Look {
    Inside,
    Cone,
    Twig,
    Line,
    Disk,
    Leaf,
    Ground,
}
/// Their shaders
pub(super) const SHADERS: [&str; 7] =
    ["copies_inside", "copies", "copies_twig", "copies_line", "copies_disk", "copies_leaf", "copies_disk"];
/// A disk's level is the ground's from this one on
const GROUND: usize = 7;

pub(super) fn look_of(level: usize) -> Look {
    match level.checked_sub(LEVELS_OF_CONES) {
        None if level == 0 => Look::Line,
        None if level == LARGE => Look::Cone,
        None if level < INSIDE => Look::Twig,
        Some(disk) if matches!(DISK_CUTS[disk], DiskCut::Thin { .. }) => Look::Leaf,
        Some(disk) if disk < GROUND => Look::Disk,
        Some(disk) if disk < DISK_INSIDE => Look::Ground,
        _ => Look::Inside,
    }
}

/// How a solid's seen: the half of it that faces the eye, all round it from past its point, or maybe from inside
pub(super) enum Seen {
    Half,
    Round,
    Inside,
}

/// The level of detail for a solid whose wider end has a radius of so many pixels, and its second end
pub(super) fn level_of(pixels: f64, second: f64, seen: Seen) -> usize {
    let first = |levels: std::ops::Range<usize>| {
        let last = levels.end - 1;
        levels.into_iter().find(|&level| pixels <= CUTS[level].pixels).unwrap_or(last)
    };
    let whole = match seen {
        Seen::Half => first(0..POINTED),
        Seen::Round => (first(0..POINTED) + 1).min(POINTED - 1),
        Seen::Inside => return first(INSIDE..LEVELS_OF_CONES),
    };
    if !(FOURTH..FOURTH + INSIDE - POINTED).contains(&whole) {
        return whole;
    }
    let pointed = whole - FOURTH + POINTED;
    let fits = CUTS[pointed].point.is_some_and(|point| second <= CUTS[point].pixels);
    if fits { pointed } else { whole }
}

/// The level of detail for a disk whose radius is so many pixels, and its thickness
pub(super) fn disk_level_of(pixels: f64, thick: f64, inside: bool) -> usize {
    let fits = |cut: &DiskCut| match *cut {
        DiskCut::Thin { pixels: most, .. } => thick <= 1.0 && pixels <= most,
        DiskCut::Round { pixels: most, bands, .. } => pixels <= most && thick <= EDGE * (bands * bands) as f64,
    };
    let first = DISK_CUTS.iter().position(fits).unwrap_or(DISK_INSIDE - 1);
    LEVELS_OF_CONES + if inside { DISK_INSIDE } else { first }
}

/// How many triangles a level's solid has
pub(super) fn triangles(level: usize) -> usize {
    if let Some(disk) = level.checked_sub(LEVELS_OF_CONES) {
        return match DISK_CUTS[disk] {
            DiskCut::Thin { sides, .. } => sides - 2,
            DiskCut::Round { ways, rows, bands, .. } => {
                2 * ways * ((1 + (disk == DISK_INSIDE) as usize) * rows + bands)
            }
        };
    }
    let ball = |cut: &Cut| if cut.rings > 0 { cut.wedges * (2 * cut.rings - 1) } else { 0 };
    let cut = &CUTS[level];
    if matches!(look_of(level), Look::Twig | Look::Line) {
        let (ways, rows) = cut.shown();
        return 2 * ways + 2 * (ways - 1) * rows;
    }
    2 * cut.strips * cut.rows + ball(cut) + ball(cut.second())
}

impl Cut {
    /// What its second end's ball is cut as
    fn second(&self) -> &Cut {
        self.point.map_or(self, |level| &CUTS[level])
    }

    /// A small one's: in how many ways across what shows of it is cut, its side and its balls alike, and in how many
    /// rows what shows of both balls (half of one, between them)
    fn shown(&self) -> (usize, usize) {
        (self.strips.max(self.wedges / 2), self.rings + self.second().rings)
    }

    /// A small one's corners as copies_twig.gdshader has them
    fn shown_mesh(&self) -> Gd<ArrayMesh> {
        let (ways, rows) = self.shown();
        let (mut corners, mut indices) = (Vec::<Vector3>::new(), Vec::<i32>::new());
        let across = |way: usize| 2.0 * way as f32 / ways as f32 - 1.0;
        for end in [0.0, 1.0] {
            corners.extend((0..=ways).map(|way| Vector3::new(across(way), end, 0.0)));
        }
        for way in 0..ways as i32 {
            let [a, b] = [way, way + ways as i32 + 1];
            indices.extend([a, a + 1, b, a + 1, b + 1, b]);
        }
        // (a row's two edges meet at the outline: a corner there, and a triangle)
        for row in 0..rows {
            let base = corners.len() as i32;
            let corner = |way: usize, edge: f32| Vector3::new(across(way), row as f32 + edge, rows as f32);
            corners.extend((0..=ways).map(|way| corner(way, 0.25)));
            corners.extend((1..ways).map(|way| corner(way, 0.75)));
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
        for (end, &Cut { wedges, rings, .. }) in [(2.0, self), (4.0, self.second())] {
            if rings == 0 {
                break;
            }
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
}

impl DiskCut {
    /// Its corners as copies.gdshaderinc's disk_placed() has them, each triangle's front (Godot's: clockwise) out
    fn mesh(&self, inside: bool) -> Gd<ArrayMesh> {
        let (mut corners, mut indices) = (Vec::<Vector3>::new(), Vec::<i32>::new());
        let share = |k: usize, of: usize| k as f32 / of as f32;
        let (ways, rows, bands) = match *self {
            DiskCut::Thin { sides, .. } => {
                // (as big as the disk)
                let out = (TAU / (sides as f64 * (TAU / sides as f64).sin())).sqrt() as f32;
                corners.extend((0..sides).map(|k| Vector3::new(2.0 * share(k, sides), out, 3.0)));
                indices.extend((2..sides as i32).flat_map(|k| [0, k, k - 1]));
                return made(corners, indices);
            }
            DiskCut::Round { ways, rows, bands, .. } => (ways, rows, bands),
        };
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

fn mesh(level: usize) -> Gd<ArrayMesh> {
    match level.checked_sub(LEVELS_OF_CONES) {
        Some(disk) => DISK_CUTS[disk].mesh(disk == DISK_INSIDE),
        None if matches!(look_of(level), Look::Twig | Look::Line) => CUTS[level].shown_mesh(),
        None => CUTS[level].mesh(),
    }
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
