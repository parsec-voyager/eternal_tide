//! The rooms' drawing: the bare beams of every room in view, each room an instance of one room's share of them (the
//! engine's rooms::beams, rooms::sight). All of it that's Godot's is here, and small on purpose: the tree maps' drawing
//! is to take its place (TODO.md, section 5).
//!
//! A room's points go to where the eye has them by a 4 x 4 matrix (x, y, z and w along the drone's own ways), of which
//! an instance's transform holds the first three rows and its custom data the fourth. A point is drawn at (x, y, z) / w
//! times the space's bend radius: the straight line it's seen along is kept, so the picture is the curved space's own,
//! while Godot has ordinary points in a ball round the drone, with an ordinary depth, for both of a headset's eyes. The
//! instances are written anew every frame, since every room's place from the eye is another, but only those in view.
//!
//! What the ball draws nearer than it is, the fog takes at its true distance. A room fades out whole as its middle nears
//! where rooms stop being drawn, so none comes or goes at once.

use crate::drone::godot_axes;
use crate::edges::{self, Sides};
use eternal_return_engine::rooms::beams::{Beams, Drawn};
use eternal_return_engine::rooms::sight::{Seen, Sight, side};
use eternal_return_engine::rooms::{Place, Point, Room, Space};
use godot::classes::geometry_instance_3d::ShadowCastingSetting;
use godot::classes::mesh::{ArrayFormat, ArrayType, PrimitiveType};
use godot::classes::multi_mesh::TransformFormat;
use godot::classes::{ArrayMesh, MultiMesh, MultiMeshInstance3D, Shader, ShaderMaterial};
use godot::prelude::*;

/// Floats an instance: its transform (3 x 4), its color, its custom data
const FLOATS: usize = 20;
/// A room's share of the beams is drawn in so many parts along each beam, by how far its nearest corner is at least (bend
/// radii): straight parts of a side that bends, off it by a tenth of a millimeter, 1.4 and 22 on a beam 1.2 m thick and
/// 13 m long, so never by more than a thousandth of how far they are
const PARTS: [(usize, f64); 3] = [(32, 0.0), (8, 0.15), (2, 1.8)];
/// How far past each side of the view a room is still drawn (rad): a headset asks for the head's pose again as it draws
const MARGIN: f64 = 4.0 * std::f64::consts::PI / 180.0;
/// Over how much of the way to where rooms stop being drawn they fade out
const FADE: f64 = 0.1;

const SHADER: &str = "shader_type spatial;
render_mode cull_disabled, unshaded, skip_vertex_transform;
#include \"res://fog.gdshaderinc\"
#include \"res://look.gdshaderinc\"
uniform bool curved;
// The ball in the world: its axes (the map's) and its middle, the drone's camera; one unit is a bend radius
uniform mat4 ball;
// How far rooms' middles are drawn, over how much of it they fade, and where the fog hides everything (bend radii)
uniform float reach;
uniform float fade;
uniform float haze;

varying vec3 er_place;
varying float er_faint;
// (the way out, not as NORMAL: a triangle seen from behind has that turned round, and in a mirrored room it's the front
// one)
varying vec3 er_out;

void vertex() {
    // The room's point and its way out, by the instance's 4 x 4 matrix (the node itself is never moved)
    vec4 own = vec4(VERTEX, curved ? sqrt(1.0 + dot(VERTEX, VERTEX)) : 1.0);
    vec4 out_own = vec4(NORMAL, curved ? dot(NORMAL, VERTEX) / own.w : 0.0);
    vec4 at = vec4((MODEL_MATRIX * own).xyz, dot(INSTANCE_CUSTOM, own));
    vec4 out_at = vec4((MODEL_MATRIX * out_own).xyz, dot(INSTANCE_CUSTOM, out_own));
    er_place = at.xyz / at.w;
    // The way out as the eye has it: carried along the line of sight to the eye
    vec3 seen = out_at.xyz - out_at.w / (1.0 + at.w) * at.xyz;
    float middle = curved ? acosh(max(INSTANCE_CUSTOM.w, 1.0)) : length(MODEL_MATRIX[3].xyz);
    er_faint = smoothstep(reach * (1.0 - fade), reach, middle);
    VERTEX = (VIEW_MATRIX * ball * vec4(er_place, 1.0)).xyz;
    er_out = mat3(VIEW_MATRIX) * mat3(ball) * seen;
}

void fragment() {
    // (for the panel's Cavity and Outlines: lines.gd)
    NORMAL = normalize(er_out);
    // The fog where the point truly is, thin near the eye and closing in with the square of the distance
    float drawn = length(er_place);
    float away = curved ? atanh(min(drawn, 0.999999)) : drawn;
    vec3 at = normalize(VERTEX) * away * away / haze * length(ball[0].xyz);
    ErMaterialFog fog = er_material_fog(at, INV_VIEW_MATRIX);
    ALBEDO = er_look(COLOR.rgb, normalize(er_out), INV_VIEW_MATRIX) * fog.tint;
    // (and the sky behind in place of what's faded)
    float left = (1.0 - fog.fog.a) * (1.0 - er_faint);
    vec3 sky = er_sky_light((INV_VIEW_MATRIX * vec4(at, 0.0)).xyz, 1.0);
    vec3 air = fog.fog.rgb * fog.fog.a + sky * (1.0 - fog.fog.a) * er_faint;
    FOG = vec4(air / max(1.0 - left, 1e-6), 1.0 - left);
}
";

/// The beams' shader with the lines at their sides' edges drawn by itself (edges.rs): the way out of the side next to
/// one as the shader has the side's own
fn edged() -> String {
    let ways = "// A way out of the beam at a corner of the room as the eye has it
vec3 er_way(vec3 out_own, vec4 own, vec4 at, mat4 pose, vec4 last, mat3 turn) {
    vec4 way = vec4(out_own, curved ? dot(out_own, own.xyz) / own.w : 0.0);
    float along = dot(last, way);
    return turn * ((pose * way).xyz - along / (1.0 + at.w) * at.xyz);
}

void vertex() {";
    let turned = "normalize(er_way($, own, at, MODEL_MATRIX, INSTANCE_CUSTOM, mat3(VIEW_MATRIX) * mat3(ball)))";
    edges::edged(
        &SHADER.replacen("void vertex() {", ways, 1),
        "VERTEX - EYE_OFFSET",
        "normalize(er_out)",
        turned,
        "length(ball[0].xyz) / at.w",
        "length(ball[0].xyz) / at.w",
    )
}

/// The colors (linear) of the beams, and of the first room's side of them
pub struct Colors {
    pub beam: [f32; 4],
    pub first: [f32; 4],
}

/// An eye the picture is drawn from: where it is, its axes (right, up, back: 1 long), and how far each way it sees (the
/// tangents: left, right, down, up)
#[derive(Clone, Copy)]
pub struct Eye {
    at: Vector3,
    axes: [Vector3; 3],
    sees: [f64; 4],
}

impl Eye {
    /// From a camera's transform and its projection (None for one that isn't a perspective)
    pub fn new(camera: Transform3D, lens: Projection) -> Option<Eye> {
        let [x, y, z, w] = lens.cols;
        let perspective = (z.w + 1.0).abs() < 1e-4 && w.w.abs() < 1e-4 && x.x > 0.0 && y.y > 0.0;
        let axes = camera.basis.orthonormalized();
        perspective.then(|| Eye {
            at: camera.origin,
            axes: [axes.col_a(), axes.col_b(), axes.col_c()],
            sees: [(1.0 - z.x) / x.x, (1.0 + z.x) / x.x, (1.0 - z.y) / y.y, (1.0 + z.y) / y.y].map(|t| t as f64),
        })
    }

    /// The sides of what it sees, slack (the world's units) and MARGIN wider, by the numbers the rooms' points have from
    /// the drone, drawn in ball
    fn sides(&self, space: Space, ball: &Transform3D, slack: f64) -> Vec<Point> {
        let [right, up, back] = self.axes;
        let ways = [(right, self.sees[0]), (-right, self.sees[1]), (up, self.sees[2]), (-up, self.sees[3])];
        let planes = ways.into_iter().filter_map(|(inward, sees)| {
            let half = (sees.atan() + MARGIN).min(std::f64::consts::FRAC_PI_2);
            let normal = inward * half.cos() as f32 - back * half.sin() as f32;
            let [x, y, z] = [ball.basis.col_a(), ball.basis.col_b(), ball.basis.col_c()].map(|a| a.dot(normal) as f64);
            side(space, [x, y, z, normal.dot(ball.origin - self.at) as f64 + slack])
        });
        planes.collect()
    }
}

pub struct Look {
    space: Space,
    /// A bend radius in map units (flat: a map unit), and where the fog hides everything (bend radii)
    unit: f64,
    haze: f64,
    colors: [[f32; 4]; 2],
    material: Gd<ShaderMaterial>,
    /// For each of PARTS: its instances, the triangles of its mesh, how far a room's middle is at least to be drawn by it
    parts: Vec<(Gd<MultiMeshInstance3D>, usize, f64)>,
    seen: Vec<Seen>,
    /// The rooms last drawn, and their triangles
    pub drawn: (usize, usize),
}

impl Look {
    /// The nodes that draw a map's beams, children of parent. reach: how far a room's middle is at the most (bend radii);
    /// haze: where the fog hides everything (bend radii)
    pub fn new(
        parent: &mut Gd<godot::classes::Node3D>,
        room: &Room,
        beams: &Beams,
        colors: Colors,
        unit: f64,
        reach: f64,
        haze: f64,
    ) -> Look {
        let mut shader = Shader::new_gd();
        // (a beam's number is the same in each of the four rooms round it: they're each other's mirror images)
        let code = if edges::own() { edged() } else { SHADER.to_string() };
        shader.set_code(&crate::numbered(&crate::material_code(&code), "UV.x"));
        let mut material = ShaderMaterial::new_gd();
        material.set_shader(&shader);
        material.set_shader_parameter("curved", &(room.space == Space::Curved).to_variant());
        for (name, value) in [("reach", reach), ("fade", FADE), ("haze", haze)] {
            material.set_shader_parameter(name, &(value as f32).to_variant());
        }
        let corner = room.corner();
        let mut parts = vec![];
        for (count, from) in PARTS {
            let drawn = beams.drawn(room, if room.space == Space::Curved { count } else { 1 });
            let mut instances = MultiMesh::new_gd();
            instances.set_transform_format(TransformFormat::TRANSFORM_3D);
            instances.set_use_colors(true);
            instances.set_use_custom_data(true);
            instances.set_mesh(&mesh(&drawn, room.beams.len(), room.space));
            let mut node = MultiMeshInstance3D::new_alloc();
            node.set_name(&format!("beams{count}"));
            node.set_multimesh(&instances);
            node.set_material_override(&material);
            node.set_cast_shadows_setting(ShadowCastingSetting::OFF);
            // (never culled, nor moved with the map: the shader puts every room where it is)
            node.set_custom_aabb(Aabb::new(Vector3::splat(-1.0e15), Vector3::splat(2.0e15)));
            node.set_as_top_level(true);
            parent.add_child(&node);
            node.set_global_transform(Transform3D::IDENTITY);
            let from = if from > 0.0 { corner + from } else { 0.0 };
            parts.push((node, drawn.triangles.len() / 3, from));
        }
        let colors = [colors.beam, colors.first];
        Look { space: room.space, unit, haze, colors, material, parts, seen: vec![], drawn: (0, 0) }
    }

    /// How far off things are drawn, for what goes by the depth (the project's lines.gd): how long a bend radius is drawn
    /// (map units), where the fog hides everything (bend radii), and whether the space is curved (1)
    pub fn bent(&self) -> Vector3 {
        Vector3::new(self.unit as f32, self.haze as f32, (self.space == Space::Curved) as u8 as f32)
    }

    /// The rooms in view of the eyes (none: all of them) from place, drawn about the map's node as it's placed in the
    /// world; slack, how far an eye may be from where it's said to be
    pub fn draw(&mut self, room: &Room, sight: &Sight, place: &Place, map: Transform3D, eyes: &[Eye], slack: f64) {
        // (the map's axes are Blender's, z up: turned to Godot's)
        let axes = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]].map(|a| godot_axes(a) * self.unit as f32);
        let ball = map * Transform3D::new(Basis::from_cols(axes[0], axes[1], axes[2]), Vector3::ZERO);
        self.material.set_shader_parameter("ball", &ball.to_variant());
        let views: Vec<_> = eyes.iter().map(|eye| eye.sides(self.space, &ball, slack)).collect();
        self.seen.clear();
        sight.from(room, place, &views, &mut self.seen);
        let mut floats = vec![vec![]; self.parts.len()];
        for seen in &self.seen {
            let part = self.parts.iter().rposition(|&(_, _, from)| seen.distance >= from).unwrap_or(0);
            let to = &mut floats[part];
            for row in 0..3 {
                to.extend(seen.pose.map(|column| column[row] as f32));
            }
            to.extend(self.colors[seen.first as usize]);
            to.extend(seen.pose.map(|column| column[3] as f32));
        }
        self.drawn = (self.seen.len(), 0);
        for ((node, triangles, _), mut floats) in self.parts.iter_mut().zip(floats) {
            let count = floats.len() / FLOATS;
            self.drawn.1 += count * *triangles;
            let Some(mut instances) = node.get_multimesh() else { continue };
            // (room for more than there are, so the renderer's own memory isn't made anew each time there's one more)
            let room_for = instances.get_instance_count().max(0) as usize;
            let needed = count.next_power_of_two().max(64);
            if room_for < needed || room_for > 4 * needed {
                instances.set_instance_count(needed as i32);
            }
            floats.resize(instances.get_instance_count() as usize * FLOATS, 0.0);
            instances.set_buffer(&PackedFloat32Array::from(floats.as_slice()));
            instances.set_visible_instance_count(count as i32);
        }
    }
}

/// What each corner knows of the edges of its beam's side (edges.rs): the beams are sides of an even width in rows of
/// two corners (Beams::drawn()), three to a beam: half of one, a whole one, half of one, each half cut off by a wall,
/// where there's no edge.
fn sides(drawn: &Drawn, beams: usize, space: Space) -> Vec<Sides> {
    let strip = drawn.corners.len() / beams / 3;
    // A corner's place, and the way out there, with its fourth number (the shader's own and out_own)
    let last = |x: f64| if space == Space::Curved { x } else { 0.0 };
    let place = |k: usize| -> Point {
        let [x, y, z] = drawn.corners[k];
        [x, y, z, last((1.0 + x * x + y * y + z * z).sqrt())]
    };
    let out = |k: usize| -> Point {
        let ([x, y, z], at) = (drawn.out[k], place(k));
        [x, y, z, last((x * at[0] + y * at[1] + z * at[2]) / at[3])]
    };
    // How deep corner k is under the plane that goes through corner on and is square to the way out at corner past, on the
    // side over the edge; and the way out of that side as the space carries it to corner k
    let over = |k: usize, on: usize, past: usize| {
        let (from, to, way) = (place(on), place(k), out(past));
        let deep = -space.product(&way, &std::array::from_fn(|i| to[i] - from[i]));
        let carried: Point = std::array::from_fn(|i| way[i] - last(deep) * to[i]);
        // (of a length that a corner's bytes can hold, whatever it is to the space: the shader makes it 1 there)
        let size = carried[..3].iter().map(|x| x * x).sum::<f64>().sqrt();
        (deep.abs() as f32, Some(Vector3::from_array([0, 1, 2].map(|i| (carried[i] / size) as f32))))
    };
    (0..drawn.corners.len())
        .map(|k| {
            let (which, second) = (k / strip % 3, k % 2);
            let mut sides = Sides::default();
            // The edge at the side's first corners, with the side before it, and the one at its second, with the side
            // after it (the way out at the edge's other side: the same row's, across the edge)
            let row = k - second;
            // (as wide as the whole side is there)
            let whole = row + strip - which * strip;
            let across: [f64; 3] = std::array::from_fn(|i| drawn.corners[whole + 1][i] - drawn.corners[whole][i]);
            sides.wide = across.iter().map(|x| x * x).sum::<f64>().sqrt() as f32;
            sides.narrowest = sides.wide;
            if which > 0 {
                (sides.deep[0], sides.past[0]) = over(k, row, row - strip + 1);
            }
            if which < 2 {
                (sides.deep[1], sides.past[1]) = over(k, row + 1, row + strip);
            }
            sides
        })
        .collect()
}

/// A room's share of its beams as Godot's mesh, each corner's UV telling which beam it's of
fn mesh(drawn: &Drawn, beams: usize, space: Space) -> Gd<ArrayMesh> {
    // (the room's own points, turned to Godot's axes only once they're where the eye has them)
    let vectors = |list: &[[f64; 3]]| -> PackedVector3Array {
        list.iter().map(|v| Vector3::new(v[0] as f32, v[1] as f32, v[2] as f32)).collect()
    };
    let indices: PackedInt32Array = drawn.triangles.iter().map(|&i| i as i32).collect();
    let each = drawn.corners.len() / beams;
    let numbers: PackedVector2Array =
        (0..drawn.corners.len()).map(|k| Vector2::new((k / each) as f32 / beams as f32, 0.0)).collect();
    let mut arrays = VarArray::new();
    arrays.resize(ArrayType::MAX.ord() as usize, &Variant::nil());
    arrays.set(ArrayType::VERTEX.ord() as usize, &vectors(&drawn.corners).to_variant());
    arrays.set(ArrayType::NORMAL.ord() as usize, &vectors(&drawn.out).to_variant());
    arrays.set(ArrayType::TEX_UV.ord() as usize, &numbers.to_variant());
    arrays.set(ArrayType::INDEX.ord() as usize, &indices.to_variant());
    let mut mesh = ArrayMesh::new_gd();
    let flags = if edges::own() {
        edges::put(&mut arrays, &sides(drawn, beams, space));
        edges::format()
    } else {
        0
    };
    mesh.add_surface_from_arrays_ex(PrimitiveType::TRIANGLES, &arrays).flags(ArrayFormat::from_ord(flags)).done();
    mesh
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The dodecahedron whose walls meet at right angles, and a flat box
    fn rooms() -> [Room; 2] {
        let phi = (1.0 + 5f64.sqrt()) / 2.0;
        let mut walls = vec![];
        for (a, b) in [(1.0, phi), (1.0, -phi), (-1.0, phi), (-1.0, -phi)] {
            walls.extend([[0.0, a, b], [b, 0.0, a], [a, b, 0.0]].map(|way| (way, (phi / 2.0).sqrt().asinh())));
        }
        let ways =
            [[1.0, 0.0, 0.0], [-1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, -1.0, 0.0], [0.0, 0.0, 1.0], [0.0, 0.0, -1.0]];
        [Room::new(Space::Curved, &walls).unwrap(), Room::new(Space::Flat, &ways.map(|way| (way, 1.0))).unwrap()]
    }

    #[test]
    fn a_beams_corners_know_the_sides_over_its_edges() {
        for room in rooms() {
            let drawn = Beams::new(room.space, 0.05).drawn(&room, 4);
            let all = sides(&drawn, room.beams.len(), room.space);
            let strip = drawn.corners.len() / room.beams.len() / 3;
            // A side is 2 tan 22.5 degrees of the beam's half wide, and turns 45 degrees at its edges
            let whole = 0.1 * (std::f32::consts::SQRT_2 - 1.0) * std::f32::consts::FRAC_1_SQRT_2;
            for (k, corner) in all.iter().enumerate() {
                let (which, second) = (k / strip % 3, k % 2);
                let wide = if which == 1 { whole } else { whole / 2.0 };
                for (i, known, far) in [(0, which > 0, second == 1), (1, which < 2, second == 0)] {
                    assert_eq!(corner.past[i].is_some(), known);
                    let deep = if known && far { wide } else { 0.0 };
                    assert!((corner.deep[i] - deep).abs() < 1e-2 * whole, "{i} of {k}: {} for {deep}", corner.deep[i]);
                    // (on the edge the other side's own way out, 1 long for a corner's bytes)
                    let Some(past) = corner.past[i] else { continue };
                    assert!((past.length() - 1.0).abs() < 1e-5);
                    let other = if i == 0 { k - second + 1 - strip } else { k - second + strip };
                    let way = Vector3::from_array(drawn.out[other].map(|x| x as f32));
                    assert!(far || past.dot(way) > 0.99999 * way.length());
                }
            }
        }
    }
}
