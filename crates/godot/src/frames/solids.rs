//! The frames' pieces' solids as Godot draws them (out of frames.rs: the code review's split of 16 December 2026, moved
//! as they were): a solid's levels of detail (Godot's importer's), a beam cut into lengths for the shader's bend, the
//! pieces' shaders, the parts under the ground and their cut, and the Solid itself.

use super::*;
use crate::edges::{self, Sides};

/// Vertices whose normals are within this angle count as one surface when a solid's levels of detail are made (the
/// importer's own, as the scenes' meshes: scene.rs)
pub(super) const DETAIL_MERGE_ANGLE: f32 = 60.0;

/// A beam's mesh is cut into this many lengths so the shader can bend it to follow the floor: two, its middle on the
/// floor, each half a chord of the bend's parabola, off it by an eighth of the bend at most (a smooth knot's coarsest
/// beams bend some 8% of their length: 1% off). Four cut every beam into some three times its triangles and took a
/// dive on the knot from 50 frames a second to 38 on the Mac. Where its bend doesn't show the uncut one is drawn
/// (Detail::straight: 12 triangles for 20)
pub(super) const BEAM_LENGTHS: usize = 2;

/// A corner of a face of a solid: its place, its normal and its color, and its face's sides, where they're known
/// (edges.rs)
type Corner = (Vector3, Vector3, Color, Sides);

/// A solid made of faces cut out of another's, each corner kept once: the faces that meet at a place with the same
/// normal and color share it, as a side's own triangles do. A GPU works a corner out once for all the triangles it's
/// in, and with each cut triangle's corners its own (until 23 December 2026) a cut beam had some twice as many to
/// work out: 378 for the 191 there are.
#[derive(Default)]
struct Shared {
    solid: Solid,
    seen: HashMap<([u32; 10], [u8; edges::BYTES]), i32>,
}

impl Shared {
    fn corner(&mut self, (place, normal, color, sides): Corner) -> i32 {
        let parts = [place.x, place.y, place.z, normal.x, normal.y, normal.z, color.r, color.g, color.b, color.a];
        // (+ 0.0: -0 and 0 the same)
        *self.seen.entry((parts.map(|x| (x + 0.0).to_bits()), sides.bytes(normal))).or_insert_with(|| {
            self.solid.corners.push(place);
            self.solid.normals.push(normal);
            self.solid.colors.push(color);
            self.solid.sides.push(sides);
            self.solid.corners.len() as i32 - 1
        })
    }

    /// A convex face as triangles from its first corner, those of no size left out (a face cut through one of its own
    /// corners has that corner twice)
    fn face(&mut self, polygon: &[Corner]) {
        let at: Vec<i32> = polygon.iter().map(|&p| self.corner(p)).collect();
        for i in 1..at.len().saturating_sub(1) {
            let (a, b, c) = (at[0], at[i], at[i + 1]);
            if a != b && b != c && c != a {
                self.solid.indices.extend([a, b, c]);
            }
        }
    }
}

/// Where the edge from a to b crosses x = at, its normal, its color and its face's sides carried along. The same point
/// whichever end comes first (the two triangles beside an edge go along it opposite ways), so the two share it.
fn crossing(a: &Corner, b: &Corner, at: f32) -> Corner {
    let (a, b) = if a.0.x <= b.0.x { (a, b) } else { (b, a) };
    let t = (at - a.0.x) / (b.0.x - a.0.x);
    let mut place = a.0 + (b.0 - a.0) * t;
    place.x = at;
    // (by hand: Godot's own lerp needs the engine running, which a test hasn't)
    let mixed = |a: f32, b: f32| a + (b - a) * t;
    let color = Color::from_rgba(mixed(a.2.r, b.2.r), mixed(a.2.g, b.2.g), mixed(a.2.b, b.2.b), mixed(a.2.a, b.2.a));
    (place, (a.1 + (b.1 - a.1) * t).normalized(), color, between(&a.3, &b.3, t))
}

/// A face's sides as a point of it has them, the share t of the way from one of its corners to another
fn between(a: &Sides, b: &Sides, t: f32) -> Sides {
    Sides { deep: std::array::from_fn(|i| a.deep[i] + (b.deep[i] - a.deep[i]) * t), ..*a }
}

/// A solid's faces as polygons: two triangles in a row that are a flat, convex quad's halves as the quad (a side of a
/// beam), any other by itself
fn quads(solid: &Solid) -> Vec<Vec<Corner>> {
    let turned = |t: [i32; 3]| [t, [t[1], t[2], t[0]], [t[2], t[0], t[1]]];
    let quad = |one: [i32; 3], other: [i32; 3]| -> Option<Vec<Corner>> {
        // (the edge they share is gone along one way by one and the other way by the other)
        let shared = turned(one).into_iter().flat_map(|a| turned(other).map(|b| (a, b)));
        let ([a, b, c], [_, _, d]) = shared.into_iter().find(|(a, b)| (a[0], a[2]) == (b[0], b[1]))?;
        let quad = [a, b, c, d].map(|i| solid.corner(i));
        let turns: [Vector3; 4] = std::array::from_fn(|i| {
            let [p, q, r] = [quad[i].0, quad[(i + 1) % 4].0, quad[(i + 2) % 4].0];
            (q - p).cross(r - q)
        });
        let flat = turns.iter().all(|turn| {
            turn.dot(turns[0]) > 0.0 && turn.cross(turns[0]).length() <= 1e-4 * turn.length() * turns[0].length()
        });
        (flat && quad.iter().all(|p| (p.1, p.2) == (quad[0].1, quad[0].2))).then(|| quad.to_vec())
    };
    let mut triangles = solid.indices.as_chunks::<3>().0.iter().peekable();
    let mut made = Vec::new();
    while let Some(&one) = triangles.next() {
        let both = triangles.peek().and_then(|&&other| quad(one, other));
        if both.is_some() {
            triangles.next();
        }
        made.push(both.unwrap_or_else(|| one.map(|i| solid.corner(i)).to_vec()));
    }
    made
}

/// solid (a beam's, its x from post to post 0 to 1) cut at x = 1 / lengths, 2 / lengths, ...: each face (quads())
/// across a cut split at it, its corners' normals and colors carried along, so the shader's bend (a parabola along x)
/// bends the whole beam and not only its ends. A side cut whole is a quad a length, 20 triangles for a beam cut in two;
/// its two triangles cut one by one were 28, the same planes (until 25 December 2026). With one length nothing is cut.
/// Either way the corners are those its triangles use, each once.
fn cut_lengths(solid: &Solid, lengths: usize) -> Solid {
    let cuts: Vec<f32> = (1..lengths).map(|i| i as f32 / lengths as f32).collect();
    // A polygon's part on one side of x = at (keep: the side x >= at if above, else x <= at)
    let clip = |poly: &[Corner], at: f32, above: bool| -> Vec<Corner> {
        let inside = |p: &Corner| if above { p.0.x >= at } else { p.0.x <= at };
        let mut out = Vec::new();
        for i in 0..poly.len() {
            let (a, b) = (&poly[i], &poly[(i + 1) % poly.len()]);
            if inside(a) {
                out.push(*a);
            }
            if inside(a) != inside(b) {
                out.push(crossing(a, b, at));
            }
        }
        out
    };
    let mut cut = Shared::default();
    for face in quads(solid) {
        let (lo, hi) =
            face.iter().fold((f32::INFINITY, f32::NEG_INFINITY), |(lo, hi), p| (lo.min(p.0.x), hi.max(p.0.x)));
        // (each slab between two cuts, the first and the last open-ended; a face within one kept whole)
        let mut edges: Vec<f32> = vec![f32::NEG_INFINITY];
        edges.extend(cuts.iter().copied());
        edges.push(f32::INFINITY);
        for slab in edges.windows(2) {
            if hi <= slab[0] || lo >= slab[1] {
                continue;
            }
            let mut poly = face.clone();
            if lo < slab[0] {
                poly = clip(&poly, slab[0], true);
            }
            if hi > slab[1] {
                poly = clip(&poly, slab[1], false);
            }
            cut.face(&poly);
        }
    }
    cut.solid
}

/// A piece's mesh as it's drawn: cut into lengths (cut_lengths(): a beam that bends), only the corners it uses kept (a
/// coarser level of detail comes with all of the full solid's); lines: for a material that draws the lines at its edges
/// (edges.rs)
pub(super) fn packed(mesh: &Gd<ArrayMesh>, lengths: usize, lines: bool) -> Gd<ArrayMesh> {
    if mesh.get_surface_count() == 0 {
        return mesh.clone();
    }
    let arrays = mesh.surface_get_arrays(0);
    let corners: PackedVector3Array = arrays.at(ArrayType::VERTEX.ord() as usize).to();
    let normals: PackedVector3Array = arrays.at(ArrayType::NORMAL.ord() as usize).to();
    let colors: PackedColorArray = arrays.at(ArrayType::COLOR.ord() as usize).to();
    let indices: PackedInt32Array = arrays.at(ArrayType::INDEX.ord() as usize).to();
    let whole = Solid {
        corners: corners.to_vec(),
        normals: normals.to_vec(),
        colors: colors.to_vec(),
        sides: Vec::new(),
        indices: indices.to_vec(),
    };
    let whole = if lines { whole.sided() } else { whole };
    cut_lengths(&whole, lengths).mesh(lines)
}

/// One of a solid's levels of detail: its mesh (the full solid's vertices, fewer triangles over them) and how far its
/// surface is from the full one's at most (the solid's own units; 0 for the full one); straight, one that isn't cut on
/// a map whose beams bend, for a beam whose bend doesn't show
#[derive(Clone)]
pub(super) struct Detail {
    pub(super) error: f64,
    pub(super) straight: bool,
    pub(super) mesh: Gd<ArrayMesh>,
}

/// A solid's levels of detail, the full one first, each coarser after: Godot's importer's (meshoptimizer's, as the
/// scenes' meshes get), kept apart as meshes of their own, since a MultiMesh's pieces are the frames' to choose for:
/// Godot would pick one for a whole chunk by its box, not by its pieces' size.
pub(super) fn details(solid: &Solid) -> Vec<Detail> {
    let full =
        crate::array_mesh(solid.corners.clone(), solid.normals.clone(), solid.colors.clone(), solid.indices.clone());
    let mut made = vec![Detail { error: 0.0, straight: false, mesh: full.clone() }];
    if solid.indices.len() < 3 {
        return made;
    }
    let mut importer = ImporterMesh::new_gd();
    importer.add_surface(PrimitiveType::TRIANGLES, &full.surface_get_arrays(0));
    importer.generate_lods(DETAIL_MERGE_ANGLE, 0.0, &VarArray::new());
    let arrays = importer.get_surface_arrays(0);
    let mut fewest = solid.indices.len();
    for k in 0..importer.get_surface_lod_count(0) {
        let indices = importer.get_surface_lod_indices(0, k);
        let error = importer.get_surface_lod_size(0, k) as f64;
        // (each must save something over the one before to be worth a change of mesh)
        if indices.len() < 3 || indices.len() * 4 > fewest * 3 || !(error > 0.0) {
            continue;
        }
        fewest = indices.len();
        let mut with = arrays.clone();
        with.set(ArrayType::INDEX.ord() as usize, &indices.to_variant());
        let mut mesh = ArrayMesh::new_gd();
        mesh.add_surface_from_arrays(PrimitiveType::TRIANGLES, &with);
        made.push(Detail { error, straight: false, mesh });
    }
    made
}

/// Every solid's meshes: its levels of detail, and its part under the ground
type Meshes = (Vec<Vec<Detail>>, Vec<Option<Gd<ArrayMesh>>>);

thread_local! {
    /// The meshes made last, and of what: the solids, whether their beams bend and whether they're for the lines
    /// (solid_meshes())
    static MADE: std::cell::RefCell<Option<(Vec<Solid>, [bool; 2], Meshes)>> = const { std::cell::RefCell::new(None) };
}

/// The solids' meshes, a color's posts then beams: those made last if they're of the same ones, as a map loaded again in
/// place mostly has them (made anew, 8 ms of the frame its node was made in). Let go as Godot shuts down
/// (let_go_solids()). lines: packed()'s.
pub(super) fn solid_meshes(solids: &[Solid], bends: bool, lines: bool) -> Meshes {
    MADE.with_borrow_mut(|made| {
        if let Some((_, _, meshes)) = made.as_ref().filter(|(of, how, _)| *how == [bends, lines] && of == solids) {
            return meshes.clone();
        }
        // (a beam's levels of detail are cut across its length so the shader can bend it, where the map's bend at all,
        // and each uncut too, after them, for the beams whose bend doesn't show)
        let lengths = |r: usize| if r % 2 == 1 && bends { BEAM_LENGTHS } else { 1 };
        let detailed = |(r, solid): (usize, &Solid)| {
            let made = details(solid);
            let all = |straight: bool, lengths: usize| {
                let mesh = move |d: &Detail| packed(&d.mesh, lengths, lines);
                made.iter().map(move |d| Detail { error: d.error, straight, mesh: mesh(d) })
            };
            let cut = all(false, lengths(r));
            if lengths(r) > 1 { cut.chain(all(true, 1)).collect() } else { cut.collect() }
        };
        let under = |(r, solid): (usize, &Solid)| {
            let part = if lines { under_ground(&solid.sided()) } else { under_ground(solid) };
            part.map(|part| cut_lengths(&part, lengths(r)).mesh(lines))
        };
        let meshes: Meshes =
            (solids.iter().enumerate().map(detailed).collect(), solids.iter().enumerate().map(under).collect());
        *made = Some((solids.to_vec(), [bends, lines], meshes.clone()));
        meshes
    })
}

pub(crate) fn let_go_solids() {
    MADE.with_borrow_mut(|made| *made = None);
}

/// The pieces' material: their colors (linear, as the add-on's), lit, both sides (a solid's open caps); the fog in
/// it (the Godot project's fog.gdshaderinc)
pub(super) const SHADER: &str = "shader_type spatial;
render_mode cull_disabled;
#include \"res://fog.gdshaderinc\"
void vertex() {
    // An instanced piece (alpha 1) bent to follow the floor between its posts: its middle lifted by its bend (the
    // instance's custom x, its own z units), the parabola 4 x (1 - x) along its x from post to post
    float bend = INSTANCE_CUSTOM.x;
    if (COLOR.a > 0.75 && bend != 0.0) {
        float x = VERTEX.x;
        VERTEX.z += bend * 4.0 * x * (1.0 - x);
        float slope = bend * 4.0 * (1.0 - 2.0 * x);
        NORMAL = normalize(vec3(NORMAL.x - slope * NORMAL.z, NORMAL.y, NORMAL.z));
    }
    // UNDER
}
void fragment() {
    ErMaterialFog fog = er_material_fog(VERTEX, INV_VIEW_MATRIX);
    ALBEDO = COLOR.rgb * fog.tint;
    if (!FRONT_FACING) { NORMAL = -NORMAL; }
    FOG = fog.fog;
}
";

/// A piece's number for the outlines and the cavity (numbered()): its level's and kind's by their color, and its own
/// among its level's pieces, sent with it (instances()). Not INSTANCE_ID: only the pieces in the view are sent, so it
/// changed as the view turned, and with it which touching pieces had one number by chance (frames_view.gd, 23 December
/// 2026: up to 0.4% of the picture came and went). A giant level's faces are one mesh: its posts and its beams are
/// outlined, not each of them.
pub(super) const PIECE_NUMBER: &str = "dot(COLOR.rgb, vec3(12.9898, 78.233, 37.719)) + INSTANCE_CUSTOM.y";

/// The pieces' shader with the lines at their edges drawn by itself (edges.rs): a bent beam's faces turned as the
/// shader turns its normals
pub(super) fn edged(code: &str) -> String {
    let turned = "MODELVIEW_NORMAL_MATRIX * vec3($.x - er_slope * $.z, $.y, $.z)";
    let code = code.replacen(
        "float bend = INSTANCE_CUSTOM.x;",
        "float bend = INSTANCE_CUSTOM.x;\n    float er_slope = 0.0;",
        1,
    );
    let code = code.replacen("NORMAL = normalize(", "er_slope = slope;\n        NORMAL = normalize(", 1);
    edges::edged(
        &code,
        "(MODELVIEW_MATRIX * vec4(VERTEX, 1.0)).xyz - EYE_OFFSET",
        "MODELVIEW_NORMAL_MATRIX * NORMAL",
        turned,
        "length(MODELVIEW_MATRIX[1].xyz)",
        "length(MODELVIEW_MATRIX[1].xyz)",
    )
}

/// The frames seen from under the surface they stand on (the camera inside the body, Frames::set_under()): each
/// piece drawn up to its own ground, the height 0 of its own units, and no further. What stands over the ground is on
/// the floor's far side from there and what's sunk under it reaches through: where a frame is cut is the frame's own,
/// the same from any distance (the floor's depth, the map's surface as it's drawn, is off the true one by a share of
/// the distance: it cut the frames at a line that moved as the drone came near). Done in what's drawn, not in the
/// pixels: an instanced piece's mesh is its solid's part under the ground alone (under_ground(), in place of its levels
/// of detail: a ring, a sill, a few triangles), and a giant level's faces, cut at the ground as the map loads
/// (cut_at_ground()) and told apart by their colors' alpha, have those over it drawn to a point by this shader. (A
/// discard on each pixel's height did the same and cost the headset 2.3 ms of GPU a frame from inside the knot, 67
/// frames a second down to 63: with a discard its GPU tests no depth before the shader, and every pixel of every
/// frame behind the floor ran it. 7 December 2026.)
pub(super) fn under_shader() -> String {
    SHADER.replacen("    // UNDER", "    if (COLOR.a > 0.25 && COLOR.a < 0.75) { VERTEX = vec3(0.0); }", 1)
}

/// A solid's part under its ground (z <= 0 of its own units), none if it has none: its triangles cut at the ground,
/// each part with its face's normal and color (a face lying in the ground itself left out: a lid on the floor)
pub(super) fn under_ground(solid: &Solid) -> Option<Solid> {
    let mut part = Shared::default();
    for t in solid.indices.as_chunks::<3>().0 {
        let corners = t.map(|i| solid.corner(i));
        let mut polygon: Vec<(Vector3, Sides)> = Vec::new();
        for i in 0..3 {
            let ((a, .., a_sides), (b, .., b_sides)) = (corners[i], corners[(i + 1) % 3]);
            if a.z <= 0.0 {
                polygon.push((a, a_sides));
            }
            if (a.z < 0.0 && b.z > 0.0) || (a.z > 0.0 && b.z < 0.0) {
                let share = a.z / (a.z - b.z);
                let place = Vector3::new(a.x + share * (b.x - a.x), a.y + share * (b.y - a.y), 0.0);
                polygon.push((place, between(&a_sides, &b_sides, share)));
            }
        }
        if polygon.len() < 3 || polygon.iter().all(|(p, _)| p.z == 0.0) {
            continue;
        }
        let (_, normal, color, _) = corners[0];
        part.face(&polygon.iter().map(|&(p, sides)| (p, normal, color, sides)).collect::<Vec<Corner>>());
    }
    (!part.solid.indices.is_empty()).then_some(part.solid)
}

/// A giant level's face's colors' alpha: under its piece's ground, over it (under_shader())
pub(super) const UNDER_ALPHA: f32 = 0.0;
pub(super) const OVER_ALPHA: f32 = 0.5;

/// The giant levels' faces cut at their pieces' ground (z = 0 of a piece's own units): a face that crosses it is two,
/// the part under it and the part over, the second's piece told by its index past the pieces' count (giant_mesh()
/// reads it back), so that a giant level, one mesh of faces in the map's units, can be drawn up to the ground from
/// under the surface as its instanced pieces are (under_shader()). The faces are convex (a side's quad, a cap's
/// triangle) and so are their parts; two faces that share an edge are cut at the same point of it.
pub(super) fn cut_at_ground(shape: &mut eternal_return_engine::pieces::Shape, pieces: usize) {
    for kind in &mut shape.kinds {
        let (faces, index) = (std::mem::take(&mut kind.faces), std::mem::take(&mut kind.index));
        for (face, piece) in faces.into_iter().zip(index) {
            let low = face.iter().map(|c| c[2]).fold(f64::INFINITY, f64::min);
            let high = face.iter().map(|c| c[2]).fold(f64::NEG_INFINITY, f64::max);
            let over = if piece < 0 { piece } else { piece + pieces as i64 };
            if high <= 0.0 || low >= 0.0 {
                kind.index.push(if high <= 0.0 { piece } else { over });
                kind.faces.push(face);
                continue;
            }
            for (side, piece) in [(-1.0, piece), (1.0, over)] {
                // (the corners on this side of the ground, and where each edge that crosses it does)
                let mut part = Vec::new();
                for i in 0..face.len() {
                    let (a, b) = (face[i], face[(i + 1) % face.len()]);
                    if side * a[2] >= 0.0 {
                        part.push(a);
                    }
                    if (a[2] < 0.0 && b[2] > 0.0) || (a[2] > 0.0 && b[2] < 0.0) {
                        let t = a[2] / (a[2] - b[2]);
                        part.push([a[0] + t * (b[0] - a[0]), a[1] + t * (b[1] - a[1]), 0.0]);
                    }
                }
                if part.len() >= 3 {
                    kind.faces.push(part);
                    kind.index.push(piece);
                }
            }
        }
    }
}

/// A flat polygon's unit normal by Newell's sums (right at any corner of a polygon that isn't convex, where the first
/// three corners' cross product can point the other way)
pub(super) fn newell(p: &[V3]) -> Vector3 {
    let mut n = [0.0f64; 3];
    for i in 0..p.len() {
        let (a, b) = (p[i], p[(i + 1) % p.len()]);
        n[0] += (a[1] - b[1]) * (a[2] + b[2]);
        n[1] += (a[2] - b[2]) * (a[0] + b[0]);
        n[2] += (a[0] - b[0]) * (a[1] + b[1]);
    }
    let length = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
    if length > 0.0 {
        Vector3::new((n[0] / length) as f32, (n[1] / length) as f32, (n[2] / length) as f32)
    } else {
        Vector3::UP
    }
}

/// A level color's pieces of a kind as a mesh: each face's corners once (its normal: flat; its piece's color), and
/// its triangles as indices into them (a vertex a corner of a face, not of a triangle: half the vertices). sides: each
/// corner's face's (edges.rs), for a mesh whose material draws the lines at them itself; none otherwise
#[derive(Default, Clone, PartialEq)]
pub struct Solid {
    pub corners: Vec<Vector3>,
    pub normals: Vec<Vector3>,
    pub colors: Vec<Color>,
    pub(crate) sides: Vec<Sides>,
    pub indices: Vec<i32>,
}

impl Solid {
    fn corner(&self, i: i32) -> Corner {
        let i = i as usize;
        (self.corners[i], self.normals[i], self.colors[i], self.sides.get(i).copied().unwrap_or_default())
    }

    /// With each corner's face's sides (edges.rs)
    fn sided(&self) -> Solid {
        let (corners, indices) = edges::sides(&self.corners, &self.normals, &self.indices, None);
        let of = |at: usize| (self.corners[at], self.normals[at], self.colors[at]);
        let mut made = Solid { indices, ..Solid::default() };
        for (at, sides) in corners {
            let (place, normal, color) = of(at);
            made.corners.push(place);
            made.normals.push(normal);
            made.colors.push(color);
            made.sides.push(sides);
        }
        made
    }

    /// lines: with its corners' sides
    fn mesh(&self, lines: bool) -> Gd<ArrayMesh> {
        let sides = lines.then_some(&self.sides[..]);
        crate::sided_mesh(&self.corners, &self.normals, &self.colors, sides, &self.indices)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A box from post to post, each side a face of its own, with a row of corners on its top (an arch's) a triangle
    /// fan apart: one of them in the middle, where the beam is cut
    fn beam() -> Solid {
        let mut made = Shared::default();
        let color = Color::from_rgb(0.2, 0.5, 0.7);
        let mut side = |corners: &[[f32; 3]], normal: [f32; 3]| {
            let normal = Vector3::from_array(normal);
            let face: Vec<Corner> =
                corners.iter().map(|&c| (Vector3::from_array(c), normal, color, Sides::default())).collect();
            made.face(&face);
        };
        side(&[[0.0, -0.1, 0.0], [0.0, 0.1, 0.0], [1.0, 0.1, 0.0], [1.0, -0.1, 0.0]], [0.0, 0.0, -1.0]);
        side(&[[0.0, -0.1, 0.0], [1.0, -0.1, 0.0], [1.0, -0.1, 0.2], [0.0, -0.1, 0.2]], [0.0, -1.0, 0.0]);
        side(&[[1.0, 0.1, 0.0], [0.0, 0.1, 0.0], [0.0, 0.1, 0.2], [1.0, 0.1, 0.2]], [0.0, 1.0, 0.0]);
        side(
            &[[0.0, 0.1, 0.2], [0.0, -0.1, 0.2], [0.3, -0.1, 0.2], [0.5, -0.1, 0.2], [1.0, -0.1, 0.2], [1.0, 0.1, 0.2]],
            [0.0, 0.0, 1.0],
        );
        made.solid
    }

    /// The triangles' areas by the side they're on, as whole vectors (a triangle turned over would take its own away)
    fn areas(solid: &Solid) -> Vec<(Vector3, Vector3)> {
        let mut sides: Vec<(Vector3, Vector3)> = Vec::new();
        for t in solid.indices.as_chunks::<3>().0 {
            let [a, b, c] = t.map(|i| solid.corners[i as usize]);
            let (area, normal) = ((b - a).cross(c - a) * 0.5, solid.normals[t[0] as usize]);
            assert!(area.length() > 0.0, "a triangle of no size");
            assert!(t.iter().all(|&i| solid.normals[i as usize] == normal), "a triangle across two sides");
            match sides.iter_mut().find(|s| s.0 == normal) {
                Some(side) => side.1 += area,
                None => sides.push((normal, area)),
            }
        }
        sides
    }

    #[test]
    fn a_cut_beam_is_the_same_solid_in_two_lengths_with_each_corner_once() {
        let whole = beam();
        let cut = cut_lengths(&whole, 2);
        for t in cut.indices.as_chunks::<3>().0 {
            let x = t.map(|i| cut.corners[i as usize].x);
            assert!(x.iter().all(|&x| x <= 0.5) || x.iter().all(|&x| x >= 0.5), "a triangle over the cut: {x:?}");
        }
        for ((normal, area), (cut_normal, cut_area)) in areas(&whole).into_iter().zip(areas(&cut)) {
            assert_eq!(normal, cut_normal);
            assert!((area - cut_area).length() < 1e-6, "{normal}: {area} cut to {cut_area}");
        }
        let corners: Vec<_> = (0..cut.corners.len()).map(|i| (cut.corners[i], cut.normals[i], cut.colors[i])).collect();
        for (i, a) in corners.iter().enumerate() {
            assert!(corners[..i].iter().all(|b| a != b), "corner {i} twice: {a:?}");
            assert!(cut.indices.contains(&(i as i32)), "corner {i} is in no triangle");
        }
        // The three plain sides: their 4 corners and 2 at the middle of their edges, 4 triangles
        let bottom = corners.iter().filter(|c| c.1.z < 0.0).count();
        assert_eq!((bottom, areas(&cut).len()), (6, 4));
        let down = |t: &[i32; 3]| cut.normals[t[0] as usize].z < 0.0;
        assert_eq!(cut.indices.as_chunks::<3>().0.iter().filter(|t| down(t)).count(), 4);
    }

    #[test]
    fn a_beam_is_cut_the_same_with_its_edges_known() {
        let cut = cut_lengths(&beam().sided(), 2);
        let faces = cut.indices.as_chunks::<3>().0;
        for way in [Vector3::new(0.0, 0.0, -1.0), Vector3::new(0.0, -1.0, 0.0), Vector3::new(0.0, 1.0, 0.0)] {
            assert_eq!(faces.iter().filter(|t| cut.normals[t[0] as usize] == way).count(), 4, "{way}");
        }
        // The bottom's corners, the cut's two among them: on one long edge, the bottom's whole width (0.2) from the other
        for i in (0..cut.corners.len()).filter(|&i| cut.normals[i].z < 0.0) {
            for k in 0..2 {
                let (past, deep) = (cut.sides[i].past[k].expect("an edge"), cut.sides[i].deep[k]);
                let far = if past.y * cut.corners[i].y > 0.0 { 0.0 } else { 0.2 };
                assert!((deep - far).abs() < 1e-5, "{}: {deep} from the side that looks {past}", cut.corners[i]);
            }
            assert_eq!(cut.sides[i].past[2..], [None; 2]);
        }
    }

    #[test]
    fn a_corner_on_the_cut_makes_no_triangle_of_no_size() {
        // (areas() finds one: the top's fan has a corner in the middle, which each half's polygon had twice)
        let mut top = Shared::default();
        let up = Vector3::new(0.0, 0.0, 1.0);
        let white = Color::from_rgb(1.0, 1.0, 1.0);
        top.face(
            &[[0.0, 0.0], [0.5, 0.0], [1.0, 0.7]].map(|[x, y]| (Vector3::new(x, y, 0.0), up, white, Sides::default())),
        );
        let cut = cut_lengths(&top.solid, 2);
        assert_eq!((cut.corners.len(), cut.indices.len()), (4, 6));
        assert_eq!(areas(&cut).len(), 1);
    }
}
