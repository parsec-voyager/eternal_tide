//! Blender's cavity and outlines drawn by the solid things' own materials (the project's edges.gdshaderinc), for a
//! renderer that has no picture of the normals for the screen's way (the project's lines.gd): the headset's, where
//! reading the depth or a second picture in the middle of a frame costs what a whole look does. Each corner of a mesh
//! knows how deep it lies under the planes of the faces past its flat face's sides and which way those look; from that it
//! works out how far off each side is in the picture, and the GPU carries that over the face, so a pixel knows how many
//! pixels off a side is and how the surface turns there, all the two looks are made of.
//!
//! A face's corners know four sides at most, so a face of more (a post's lid) is cut into parts of up to four, each
//! with corners of its own; a box's faces, and a prism's sides, have the corners they had.

use eternal_return_engine::hash::{Map, map_with};
use godot::classes::ArrayMesh;
use godot::classes::mesh::{ArrayFormat, ArrayType};
use godot::prelude::*;
use std::sync::atomic::{AtomicBool, Ordering};

/// How many sides of its face a corner knows
pub(crate) const SIDES: usize = 4;

/// How deep a corner lies under the planes of the faces past its face's sides (over them, in a hollow: either way over 0
/// here, and 0 on the side itself), and the way each of those faces looks (none: no side there), whether it's a hollow
/// the two make; and how wide the narrowest of the faces past them is, and the face itself. All in the mesh's own units.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Sides {
    pub deep: [f32; SIDES],
    pub past: [Option<Vector3>; SIDES],
    pub hollow: [bool; SIDES],
    pub narrowest: f32,
    pub wide: f32,
}

/// Two faces whose normals are this near are one (the cosine of what's between them)
const FLAT: f32 = 0.99999;
/// How many bytes a corner's sides are
pub(crate) const BYTES: usize = 28;

impl Sides {
    /// The two widths as a corner has them: the narrowest's, 1 where there's no side, and the face's own
    fn widths(&self) -> [f32; 2] {
        [if self.narrowest > 0.0 { self.narrowest } else { 1.0 }, self.wide]
    }

    /// The bytes of a corner's sides as Godot has them: UV2 (two floats: widths()), CUSTOM0 (how deep it is under each,
    /// in the first of those, four half floats, under 0 for a hollow) and CUSTOM1 to 3 (the ways, a signed byte each
    /// number: the first three sides' in turn, the last one's in the three's fourths). own: the way its face looks
    pub fn bytes(&self, own: Vector3) -> [u8; BYTES] {
        let mut bytes = [0; BYTES];
        let widths = self.widths();
        bytes[..4].copy_from_slice(&widths[0].to_le_bytes());
        bytes[4..8].copy_from_slice(&widths[1].to_le_bytes());
        for i in 0..SIDES {
            // (no side: a face that looks as this one does, so no line, and as far over it as can be)
            let deep = if self.past[i].is_some() { self.deep[i] / widths[0] } else { f32::MAX };
            // (0 has no sign to lose, and the shader would divide it by 0 where the eye is in both faces' planes: the
            // smallest that a half float holds in full)
            let deep = deep.max(6.2e-5);
            let deep = if self.hollow[i] { -deep } else { deep };
            bytes[8 + 2 * i..10 + 2 * i].copy_from_slice(&half(deep).to_le_bytes());
            let way = self.past[i].unwrap_or(own);
            for (k, x) in [way.x, way.y, way.z].into_iter().enumerate() {
                let at = if i < 3 { 4 * i + k } else { 4 * k + 3 };
                bytes[16 + at] = (x * 127.0).round().clamp(-127.0, 127.0) as i8 as u8;
            }
        }
        bytes
    }
}

/// A number as a half float, one past its range the largest it has
pub(crate) fn half(x: f32) -> u16 {
    let bits = x.to_bits();
    let sign = (bits >> 16 & 0x8000) as u16;
    let size = x.abs();
    if size >= 65504.0 {
        return sign | 0x7bff;
    }
    if size < 6.103_515_6e-5 {
        // (under its smallest whole one: in steps of 2^-24)
        return sign | (size * 16_777_216.0).round() as u16;
    }
    let bits = size.to_bits() + 0x1000;
    sign | ((bits >> 13) - (112 << 10)) as u16
}

fn key(p: Vector3) -> [u32; 3] {
    // (+ 0.0: -0 and 0 the same)
    [p.x, p.y, p.z].map(|x| (x + 0.0).to_bits())
}

/// A side of a face: a point on it, the way into the face from it (in the face's plane, a unit long), how the face
/// past it looks and how wide that one is from there
#[derive(Clone, Copy)]
struct Side {
    at: Vector3,
    inward: Vector3,
    past: Vector3,
    wide: f32,
}

/// The mesh's corners as they have to be for each to know its face's sides: each new corner's old one with its sides,
/// and the triangles over them. A side is where a triangle meets one whose normal there is another; an open border
/// isn't one. Meant for flat faces: over a rounded one its triangles are each a face of their own, their sides those
/// where the normal breaks.
pub(crate) fn sides(places: &[Vector3], normals: &[Vector3], indices: &[i32]) -> (Vec<(usize, Sides)>, Vec<i32>) {
    let triangles: Vec<[usize; 3]> = (indices.as_chunks::<3>().0.iter())
        .map(|t| t.map(|i| i as usize))
        .filter(|t| (places[t[1]] - places[t[0]]).cross(places[t[2]] - places[t[0]]).length_squared() > 0.0)
        .collect();
    let plane = |t: &[usize; 3]| {
        let n = (places[t[1]] - places[t[0]]).cross(places[t[2]] - places[t[0]]);
        n / n.length()
    };
    let flat: Vec<Vector3> = triangles.iter().map(plane).collect();
    // The triangle past each side of each, and which side of its own that is: where two meet, and no more than two
    let mut past: Vec<[Option<(usize, usize)>; 3]> = vec![[None; 3]; triangles.len()];
    // (the first along each stretch between two places, whichever way it goes along it, and how many are)
    let mut along: Map<[[u32; 3]; 2], ((usize, usize), usize)> = map_with(2 * triangles.len());
    for (t, corners) in triangles.iter().enumerate() {
        for k in 0..3 {
            let (a, b) = (key(places[corners[k]]), key(places[corners[(k + 1) % 3]]));
            let (first, count) = along.entry(if a <= b { [a, b] } else { [b, a] }).or_insert(((t, k), 0));
            *count += 1;
            if *count == 2 && first.0 != t {
                past[t][k] = Some(*first);
                past[first.0][first.1] = Some((t, k));
            } else if let Some((other, side)) = past[first.0][first.1].take_if(|_| *count > 2) {
                past[other][side] = None;
            }
        }
    }
    let normal_at = |t: usize, k: usize| normals[triangles[t][k]] + normals[triangles[t][(k + 1) % 3]];
    let same = |a: Vector3, b: Vector3| a.dot(b) >= FLAT * a.length() * b.length();
    // Each triangle's flat face: those that meet in one plane with one normal
    let mut face: Vec<usize> = vec![usize::MAX; triangles.len()];
    let mut faces: Vec<Vec<usize>> = Vec::new();
    for start in 0..triangles.len() {
        if face[start] != usize::MAX {
            continue;
        }
        let number = faces.len();
        face[start] = number;
        let mut all = vec![start];
        let mut next = 0;
        while next < all.len() {
            let t = all[next];
            next += 1;
            for k in 0..3 {
                if let Some((o, side)) = past[t][k]
                    && face[o] == usize::MAX
                    && flat[t].dot(flat[o]) >= FLAT
                    && same(normal_at(t, k), normal_at(o, side))
                {
                    face[o] = number;
                    all.push(o);
                }
            }
        }
        faces.push(all);
    }
    // How far a face reaches from a line in its plane
    let width = |f: usize, at: Vector3, inward: Vector3| {
        let corners = faces[f].iter().flat_map(|&t| triangles[t]);
        corners.map(|c| (places[c] - at).dot(inward)).fold(0.0f32, f32::max)
    };
    let inward = |t: usize, k: usize| {
        let (a, b, c) = (places[triangles[t][k]], places[triangles[t][(k + 1) % 3]], places[triangles[t][(k + 2) % 3]]);
        let way = (b - a) / (b - a).length();
        let to = (c - a) - way * (c - a).dot(way);
        to / to.length()
    };
    let side = |t: usize, k: usize| -> Option<Side> {
        let (o, own) = past[t][k]?;
        if same(normal_at(t, k), normal_at(o, own)) {
            return None;
        }
        let at = places[triangles[t][k]];
        let wide = width(face[o], at, inward(o, own));
        let past = normal_at(o, own);
        Some(Side { at, inward: inward(t, k), past: past / past.length(), wide })
    };
    let (mut corners, mut out) = (Vec::new(), Vec::new());
    // (the corners of faces with no sides, shared by all of them as they were: a rounded surface's)
    let mut plain: Map<usize, i32> = Map::default();
    for all in &faces {
        // The sides of its triangles, one that goes on in a line once
        let mut lines: Vec<Side> = Vec::new();
        let mut of: Vec<Vec<usize>> = Vec::new();
        for &t in all {
            let mut own = Vec::new();
            for line in (0..3).filter_map(|k| side(t, k)) {
                let size = line.wide.max(1e-30);
                let one = lines.iter().position(|l| {
                    l.inward.dot(line.inward) >= FLAT
                        && l.past.dot(line.past) >= FLAT
                        && (l.at - line.at).dot(line.inward).abs() <= 1e-4 * size
                });
                own.push(one.unwrap_or_else(|| {
                    lines.push(line);
                    lines.len() - 1
                }));
            }
            of.push(own);
        }
        // (past a hollow's side the face goes on, and the side's line runs on through it)
        let hollow = lines.iter().any(|l| {
            let least = all.iter().flat_map(|&t| triangles[t]).map(|c| (places[c] - l.at).dot(l.inward));
            least.fold(0.0f32, f32::min) < -1e-3 * width(face[all[0]], l.at, l.inward)
        });
        // Its parts: triangles together as long as they've four sides between them at most
        let mut parts: Vec<(Vec<usize>, Vec<usize>)> = Vec::new();
        for (&t, own) in all.iter().zip(&of) {
            let fits = |known: &Vec<usize>| {
                known.len() + own.iter().filter(|l| !known.contains(l)).count() <= SIDES && !hollow
            };
            match parts.iter_mut().find(|(_, known)| fits(known)) {
                Some((triangles, known)) => {
                    triangles.push(t);
                    for l in own {
                        if !known.contains(l) {
                            known.push(*l);
                        }
                    }
                }
                None => parts.push((vec![t], own.clone())),
            }
        }
        for (part, known) in parts {
            // (how wide the whole face is, across the way it's narrowest)
            let wide =
                known.iter().map(|&l| width(face[all[0]], lines[l].at, lines[l].inward)).fold(f32::MAX, f32::min);
            let mut own: Map<usize, i32> = Map::default();
            let seen = if known.is_empty() { &mut plain } else { &mut own };
            for corner in part.iter().flat_map(|&t| triangles[t]) {
                let at = *seen.entry(corner).or_insert_with(|| {
                    let mut sides = Sides::default();
                    for (i, &l) in known.iter().enumerate() {
                        let line = &lines[l];
                        let off = (places[corner] - line.at).dot(line.inward);
                        // (a corner on it is on it, whatever the rounding)
                        let off = if off.abs() <= 1e-5 * line.wide { 0.0 } else { off };
                        sides.deep[i] = (off * line.past.dot(line.inward)).abs();
                        sides.past[i] = Some(line.past);
                        sides.hollow[i] = line.past.dot(line.inward) > 0.0;
                        sides.narrowest = if i == 0 { line.wide } else { sides.narrowest.min(line.wide) };
                        sides.wide = wide;
                    }
                    corners.push((corner, sides));
                    corners.len() as i32 - 1
                });
                out.push(at);
            }
        }
    }
    (corners, out)
}

/// sides() for a mesh of flat polygons, each with corners of its own (a giant frames level's faces: polygon `face`'s
/// corners by `points`): each polygon's corners' sides. Two polygons meet where they've two corners in common, to the
/// last bit; where a piece was cut (its other half in another polygon of the same plane, or cut away) there's no side.
pub(crate) fn polygon_sides(count: usize, points: &dyn Fn(usize) -> Vec<[f64; 3]>) -> Vec<Vec<Sides>> {
    let all: Vec<Vec<[f64; 3]>> = (0..count).map(points).collect();
    let normals: Vec<[f64; 3]> = all.iter().map(|p| newell(p)).collect();
    let key = |p: &[f64; 3]| p.map(|x| (x + 0.0).to_bits());
    let ends = |face: usize, k: usize| {
        let (a, b) = (key(&all[face][k]), key(&all[face][(k + 1) % all[face].len()]));
        if a <= b { [a, b] } else { [b, a] }
    };
    let mut along: Map<[[u64; 3]; 2], [u32; 2]> = Map::default();
    for (face, corners) in all.iter().enumerate() {
        for k in 0..corners.len() {
            let two = along.entry(ends(face, k)).or_insert([face as u32, u32::MAX]);
            if two[0] != face as u32 {
                two[1] = face as u32;
            }
        }
    }
    let dot = |a: [f64; 3], b: [f64; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
    let less = |a: [f64; 3], b: [f64; 3]| [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
    // How far each of a polygon's corners is from the line of two places in its plane
    let far = |face: usize, a: [f64; 3], b: [f64; 3]| -> Vec<f64> {
        let (along, n) = (less(b, a), normals[face]);
        let across =
            [n[1] * along[2] - n[2] * along[1], n[2] * along[0] - n[0] * along[2], n[0] * along[1] - n[1] * along[0]];
        let size = dot(across, across).sqrt().max(1e-300);
        all[face].iter().map(|&p| (dot(less(p, a), across) / size).abs()).collect()
    };
    (0..count)
        .map(|face| {
            let corners = &all[face];
            let mut sides = vec![Sides::default(); corners.len()];
            let mut known: Vec<([f64; 3], u32)> = Vec::new();
            for k in 0..corners.len() {
                let two = along[&ends(face, k)];
                let other = if two[0] == face as u32 { two[1] } else { two[0] };
                if other == u32::MAX || dot(normals[face], normals[other as usize]) >= FLAT as f64 {
                    continue;
                }
                let way = normals[other as usize];
                if known.len() == SIDES || known.iter().any(|(n, o)| *o == other || dot(*n, way) >= FLAT as f64) {
                    continue;
                }
                let (a, b) = (corners[k], corners[(k + 1) % corners.len()]);
                let wide = far(other as usize, a, b).into_iter().fold(0.0, f64::max).max(1e-300);
                let i = known.len();
                // (a hollow's: the face past it looks over this one)
                let hollow = corners
                    .iter()
                    .map(|&p| dot(less(p, a), way))
                    .fold(0.0, |most: f64, x| if x.abs() > most.abs() { x } else { most })
                    > 0.0;
                let offs = far(face, a, b);
                let own = offs.iter().fold(0.0, |most: f64, &x| most.max(x)) as f32;
                // (of the turn from the one face to the other)
                let sine = (1.0 - dot(normals[face], way).powi(2)).max(0.0).sqrt();
                for (side, off) in sides.iter_mut().zip(offs) {
                    // (its own two corners are on it, whatever the rounding)
                    side.deep[i] = if off <= 1e-6 * wide { 0.0 } else { (off * sine) as f32 };
                    side.past[i] = Some(Vector3::new(way[0] as f32, way[1] as f32, way[2] as f32));
                    side.hollow[i] = hollow;
                    side.narrowest = if i == 0 { wide as f32 } else { side.narrowest.min(wide as f32) };
                    side.wide = if i == 0 { own } else { side.wide.min(own) };
                }
                known.push((way, other));
            }
            sides
        })
        .collect()
}

/// A flat polygon's normal, a unit long, by Newell's sums
fn newell(p: &[[f64; 3]]) -> [f64; 3] {
    let mut n = [0.0f64; 3];
    for i in 0..p.len() {
        let (a, b) = (p[i], p[(i + 1) % p.len()]);
        for k in 0..3 {
            let (u, v) = ((k + 1) % 3, (k + 2) % 3);
            n[k] += (a[u] - b[u]) * (a[v] + b[v]);
        }
    }
    let size = n.iter().map(|x| x * x).sum::<f64>().sqrt();
    if size > 0.0 { n.map(|x| x / size) } else { n }
}

/// The format flags of the surface arrays that hold the sides (bytes())
pub(crate) fn format() -> u64 {
    use godot::classes::mesh::ArrayCustomFormat;
    let ways = [ArrayFormat::CUSTOM1_SHIFT, ArrayFormat::CUSTOM2_SHIFT, ArrayFormat::CUSTOM3_SHIFT]
        .map(|shift| (ArrayCustomFormat::RGBA8_SNORM.ord() as u64) << shift.ord());
    ArrayFormat::TEX_UV2.ord()
        | ArrayFormat::CUSTOM0.ord()
        | ArrayFormat::CUSTOM1.ord()
        | ArrayFormat::CUSTOM2.ord()
        | ArrayFormat::CUSTOM3.ord()
        | (ArrayCustomFormat::RGBA_HALF.ord() as u64) << ArrayFormat::CUSTOM0_SHIFT.ord()
        | ways.into_iter().fold(0, |all, way| all | way)
}

/// The corners' sides put into a surface's arrays (add_surface_from_arrays()'s, with format()'s flags), whose normals are
/// in them already
pub(crate) fn put(arrays: &mut VarArray, sides: &[Sides]) {
    let normals: PackedVector3Array = arrays.at(ArrayType::NORMAL.ord() as usize).to();
    let widths: Vec<Vector2> = sides.iter().map(|corner| Vector2::from_array(corner.widths())).collect();
    arrays.set(ArrayType::TEX_UV2.ord() as usize, &PackedVector2Array::from(widths.as_slice()).to_variant());
    let bytes: Vec<[u8; BYTES]> =
        sides.iter().zip(normals.as_slice()).map(|(corner, &own)| corner.bytes(own)).collect();
    for (slot, part) in [
        (ArrayType::CUSTOM0, 8..16),
        (ArrayType::CUSTOM1, 16..20),
        (ArrayType::CUSTOM2, 20..24),
        (ArrayType::CUSTOM3, 24..28),
    ] {
        let all: Vec<u8> = bytes.iter().flat_map(|corner| corner[part.clone()].iter().copied()).collect();
        arrays.set(slot.ord() as usize, &PackedByteArray::from(all.as_slice()).to_variant());
    }
}

/// A mesh of an object's as its material draws the lines on it, each of its levels of detail with corners of its own in
/// the one list of them (a level's triangles run over others of the full mesh's sides). `flat`: its faces have each one
/// way they look, whatever its corners' normals say; but those between black corners, of a level that's shaded from
/// corner to corner (scene/shapes.rs).
pub(crate) fn object(mesh: &Gd<ArrayMesh>, flat: bool) -> Gd<ArrayMesh> {
    use godot::classes::{RenderingServer, mesh::PrimitiveType};
    let mut made = ArrayMesh::new_gd();
    for surface in 0..mesh.get_surface_count() {
        let arrays = mesh.surface_get_arrays(surface);
        let places: PackedVector3Array = arrays.at(ArrayType::VERTEX.ord() as usize).to();
        let normals: PackedVector3Array = arrays.at(ArrayType::NORMAL.ord() as usize).to();
        let colors = arrays.at(ArrayType::COLOR.ord() as usize).try_to::<PackedColorArray>().unwrap_or_default();
        let full = arrays.at(ArrayType::INDEX.ord() as usize).try_to::<PackedInt32Array>().unwrap_or_default();
        let full = if full.is_empty() { (0..places.len() as i32).collect() } else { full.to_vec() };
        // (the coarser levels, as the renderer keeps them: how far off the full one each is, and its indices' bytes,
        // two each for a mesh of up to 65,536 corners)
        let kept = RenderingServer::singleton().mesh_get_surface(mesh.get_rid(), surface);
        let mut levels = vec![(0.0f32, full)];
        for level in kept.get("lods").and_then(|l| l.try_to::<VarArray>().ok()).unwrap_or_default().iter_shared() {
            let Ok(level) = level.try_to::<VarDictionary>() else { continue };
            let off = level.get("edge_length").and_then(|e| e.try_to::<f32>().ok());
            let bytes = level.get("index_data").and_then(|b| b.try_to::<PackedByteArray>().ok());
            let (Some(off), Some(bytes)) = (off, bytes) else { continue };
            let indices = if places.len() <= 65536 {
                bytes.as_slice().as_chunks::<2>().0.iter().map(|b| u16::from_le_bytes(*b) as i32).collect()
            } else {
                bytes.as_slice().as_chunks::<4>().0.iter().map(|b| i32::from_le_bytes(*b)).collect()
            };
            levels.push((off, indices));
        }
        let (mut at, mut ways, mut known) = (Vec::new(), Vec::new(), Vec::new());
        let mut shades = Vec::new();
        let (mut triangles, mut coarser) = (Vec::new(), VarDictionary::new());
        for (off, indices) in levels {
            let first = at.len() as i32;
            let shaded = indices.first().and_then(|&i| colors.get(i as usize)).is_some_and(|color| color.r < 0.5);
            // (a flat face's corners' normals its own)
            let (own_places, own_normals, indices) = if flat && !shaded {
                flattened(places.as_slice(), &indices)
            } else {
                (places.to_vec(), normals.to_vec(), indices)
            };
            let (corners, over) = sides(&own_places, &own_normals, &indices);
            for (corner, sides) in corners {
                at.push(own_places[corner]);
                ways.push(own_normals[corner]);
                known.push(sides);
            }
            shades.resize(at.len(), if shaded { Color::BLACK } else { Color::WHITE });
            let over: Vec<i32> = over.iter().map(|i| first + i).collect();
            if triangles.is_empty() {
                triangles = over;
            } else {
                coarser.set(off, &PackedInt32Array::from(over.as_slice()));
            }
        }
        let mut arrays = VarArray::new();
        arrays.resize(ArrayType::MAX.ord() as usize, &Variant::nil());
        arrays.set(ArrayType::VERTEX.ord() as usize, &PackedVector3Array::from(at.as_slice()).to_variant());
        arrays.set(ArrayType::NORMAL.ord() as usize, &PackedVector3Array::from(ways.as_slice()).to_variant());
        arrays.set(ArrayType::INDEX.ord() as usize, &PackedInt32Array::from(triangles.as_slice()).to_variant());
        if !colors.is_empty() {
            arrays.set(ArrayType::COLOR.ord() as usize, &PackedColorArray::from(shades.as_slice()).to_variant());
        }
        put(&mut arrays, &known);
        made.add_surface_from_arrays_ex(PrimitiveType::TRIANGLES, &arrays)
            .lods(&coarser)
            .flags(ArrayFormat::from_ord(format()))
            .done();
    }
    made
}

/// Triangles as flat faces: those of one plane at a place share its corner, and its normal's their own
fn flattened(places: &[Vector3], indices: &[i32]) -> (Vec<Vector3>, Vec<Vector3>, Vec<i32>) {
    let (mut at, mut ways, mut over) = (Vec::new(), Vec::new(), Vec::new());
    let mut seen: Map<([u32; 3], [i32; 3]), i32> = Map::default();
    for t in indices.as_chunks::<3>().0 {
        let corners = t.map(|i| places[i as usize]);
        // (Godot's triangles are wound clockwise as they're seen)
        let way = (corners[2] - corners[0]).cross(corners[1] - corners[0]);
        if way.length_squared() == 0.0 {
            continue;
        }
        let way = way / way.length();
        let plane = [way.x, way.y, way.z].map(|x| (x * 4096.0).round() as i32);
        for corner in corners {
            over.push(*seen.entry((key(corner), plane)).or_insert_with(|| {
                at.push(corner);
                ways.push(way);
                at.len() as i32 - 1
            }));
        }
    }
    (at, ways, over)
}

static OWN: AtomicBool = AtomicBool::new(false);
static OUTLINES: AtomicBool = AtomicBool::new(false);

/// Whether the solid things of a map loaded now draw the lines themselves: they're switched on, and the renderer has no
/// picture of the normals to draw them from (main.gd's own_lines()). A map keeps what it was loaded with.
pub(crate) fn own() -> bool {
    OWN.load(Ordering::Relaxed)
}

/// outlines: whether they draw the outlines too (edged())
pub(crate) fn set_own(on: bool, outlines: bool) {
    OWN.store(on, Ordering::Relaxed);
    OUTLINES.store(outlines, Ordering::Relaxed);
}

/// A solid thing's material's code with the lines drawn by itself, over the light its ALBEDO has at the end of its
/// fragment(). At the end of its vertex(), as the eye has them: `at`, the corner's place; `own`, the way its face looks
/// (any length); `turned`, any such way of the mesh's own, $ in it, as long as `own` for one of the same length; `long`,
/// how long a length of 1 across a side of the mesh's own is there; `apart`, how far apart two planes of the mesh's own
/// that look the way $ are there, for each 1 that they are in it.
pub(crate) fn edged(code: &str, at: &str, own: &str, turned: &str, long: &str, apart: &str) -> String {
    let code = if code.contains("void vertex() {") {
        code.to_string()
    } else {
        code.replacen("void fragment() {", "void vertex() {\n}\n\nvoid fragment() {", 1)
    };
    let outlines = if OUTLINES.load(Ordering::Relaxed) { "#define ER_EDGE_OUTLINES\n" } else { "" };
    let lines = "#include \"res://edges.gdshaderinc\"\nvarying vec4 er_off;\nvarying vec4 er_lit;\nvoid vertex() {";
    let code = code.replacen("void vertex() {", &format!("{outlines}{lines}"), 1);
    let sides: String = (["CUSTOM1.xyz", "CUSTOM2.xyz", "CUSTOM3.xyz", "vec3(CUSTOM1.w, CUSTOM2.w, CUSTOM3.w)"].iter())
        .zip(["x", "y", "z", "w"])
        .map(|(way, i)| {
            let (way, apart) = (turned.replace('$', way), apart.replace('$', way));
            format!(
                "    er_edge_way = er_edge_one * ({way});
    er_lit.{i} = er_edge_lit(er_edge_way, er_edge_own, er_edge_at, er_edge_wide.x, er_edge_shown, \
                 (CUSTOM0.{i} < 0.0) != er_edge_inside);
    er_off.{i} = er_edge_off(er_edge_way, er_edge_own, er_edge_at, CUSTOM0.{i} * UV2.x * ({apart}));\n"
            )
        })
        .collect();
    let at_corner = format!(
        "    // (whole first: Godot takes a varying's parts only then)
    er_off = vec4(0.0);
    er_lit = vec4(0.0);
    vec3 er_edge_at = {at};
    vec3 er_edge_way;
    vec3 er_edge_own = {own};
    float er_edge_one = inversesqrt(dot(er_edge_own, er_edge_own));
    er_edge_own *= er_edge_one;
    float er_edge_seen = dot(er_edge_own, er_edge_at);
    // (seen from inside, a solid's edges are hollows)
    bool er_edge_inside = er_edge_seen > 0.0;
    // (how wide the faces are, in the lines' reaches, for each of how squarely they face the eye)
    vec2 er_edge_wide = UV2 * ({long} * 0.5 * PROJECTION_MATRIX[0][0] * VIEWPORT_SIZE.x
        / (er_edge_lines.w * dot(er_edge_at, er_edge_at) * (er_edge_inside ? 1.0 : -1.0)));
    float er_edge_shown = er_edge_narrow(er_edge_seen * er_edge_wide.y);
{sides}}}"
    );
    let code = end_with(&code, "void vertex() {", &at_corner);
    let at_pixel =
        "    ALBEDO *= er_edge_light(er_off * FRAGCOORD.w, (VERTEX.x - EYE_OFFSET.x) * FRAGCOORD.w, er_lit, 0.0);\n}";
    end_with(&code, "void fragment() {", at_pixel)
}

/// The code with a function's last line, a closing brace of its own, given as more
fn end_with(code: &str, function: &str, end: &str) -> String {
    let Some(from) = code.find(function) else { return code.to_string() };
    let Some(to) = code[from..].find("\n}") else { return code.to_string() };
    format!("{}{end}{}", &code[..from + to + 1], &code[from + to + 2..])
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Flat polygons as a mesh: each with corners of its own, fanned into triangles
    fn mesh(faces: &[Vec<Vector3>]) -> (Vec<Vector3>, Vec<Vector3>, Vec<i32>) {
        let (mut places, mut normals, mut indices) = (Vec::new(), Vec::new(), Vec::new());
        for face in faces {
            let first = places.len() as i32;
            let normal = (face[1] - face[0]).cross(face[2] - face[0]);
            places.extend(face);
            normals.extend(face.iter().map(|_| normal / normal.length()));
            indices.extend((1..face.len() as i32 - 1).flat_map(|k| [first, first + k, first + k + 1]));
        }
        (places, normals, indices)
    }

    /// An upright prism of n sides and the size given, its lid and its floor each a polygon of n corners
    fn prism(n: usize, [wide, deep, high]: [f32; 3]) -> Vec<Vec<Vector3>> {
        let round = |k: usize, z: f32| {
            // (the last wall ends where the first begins, to the last bit)
            let turn = std::f32::consts::TAU * ((k % n) as f32 + 0.5) / n as f32;
            Vector3::new(wide * turn.cos(), deep * turn.sin(), z)
        };
        let mut faces: Vec<Vec<Vector3>> =
            (0..n).map(|k| vec![round(k, 0.0), round(k + 1, 0.0), round(k + 1, high), round(k, high)]).collect();
        faces.push((0..n).map(|k| round(k, high)).collect());
        faces.push((0..n).rev().map(|k| round(k, 0.0)).collect());
        faces
    }

    /// Each triangle's corners' sides as a pixel in it has them, at its corners and its middle, held against the
    /// solid's own planes: it's as deep as it is under the plane of the face past a side it knows
    fn held(
        faces: &[Vec<Vector3>],
        corners: &[(usize, Sides)],
        indices: &[i32],
        (places, normals): (&[Vector3], &[Vector3]),
    ) {
        for triangle in indices.as_chunks::<3>().0 {
            let [a, b, c] = triangle.map(|i| corners[i as usize]);
            let own = normals[a.0];
            for i in 0..SIDES {
                assert_eq!(a.1.past[i], b.1.past[i]);
                assert_eq!(a.1.past[i], c.1.past[i]);
                let Some(past) = a.1.past[i] else { continue };
                // The face past it: the one of the solid that looks that way
                let face = faces.iter().find(|f| {
                    let normal = (f[1] - f[0]).cross(f[2] - f[0]);
                    normal.dot(past) > 0.9999 * normal.length()
                });
                let face = face.expect("a face past the side");
                let on = *face.iter().find(|p| (**p - places[a.0]).dot(own).abs() < 1e-4).expect("a corner on both");
                for (corner, sides) in [a, b, c] {
                    let deep = past.dot(on - places[corner]).abs();
                    assert!((sides.deep[i] - deep).abs() < 1e-3 * (1.0 + deep), "{} for {deep}", sides.deep[i]);
                }
            }
        }
    }

    /// How many sides a triangle's face knows
    fn known(sides: &Sides) -> usize {
        sides.past.iter().flatten().count()
    }

    #[test]
    fn a_box_keeps_its_corners_and_each_face_knows_its_four_sides() {
        let faces = prism(4, [2.0, 3.0, 5.0]);
        let (places, normals, indices) = mesh(&faces);
        let (corners, over) = sides(&places, &normals, &indices);
        assert_eq!((corners.len(), over.len()), (24, indices.len()));
        assert!(corners.iter().all(|(_, s)| known(s) == 4));
        held(&faces, &corners, &over, (&places, &normals));
        // No hollows, till it's turned inside out
        assert!(corners.iter().all(|(_, s)| s.hollow == [false; SIDES]));
        let inside: Vec<Vec<Vector3>> = faces.iter().map(|f| f.iter().rev().copied().collect()).collect();
        let (places, normals, indices) = mesh(&inside);
        assert!(sides(&places, &normals, &indices).0.iter().all(|(_, s)| s.hollow == [true; SIDES]));
        let points = |f: usize| inside[f].iter().map(|p| [p.x as f64, p.y as f64, p.z as f64]).collect();
        assert!(polygon_sides(6, &points).iter().flatten().all(|s| s.hollow == [true; SIDES]));
    }

    #[test]
    fn a_face_of_more_sides_is_cut_into_parts_and_every_side_is_kept() {
        let faces = prism(8, [1.0, 1.0, 4.0]);
        let (places, normals, indices) = mesh(&faces);
        let (corners, over) = sides(&places, &normals, &indices);
        // (its triangles are the same ones, whatever their corners' numbers)
        let old = |i: &i32| corners[*i as usize].0 as i32;
        let mut triangles: Vec<[i32; 3]> = over.as_chunks::<3>().0.iter().map(|t| t.each_ref().map(old)).collect();
        let mut given = indices.as_chunks::<3>().0.to_vec();
        triangles.sort();
        given.sort();
        assert_eq!(triangles, given);
        held(&faces, &corners, &over, (&places, &normals));
        // The lid's eight sides, each known to the triangle it's a side of
        let mut lid: Vec<[i32; 2]> = Vec::new();
        for (_, s) in over.iter().map(|&i| corners[i as usize]).filter(|(c, _)| normals[*c].z > 0.5) {
            lid.extend(s.past.iter().flatten().map(|n| [(n.x * 100.0).round() as i32, (n.y * 100.0).round() as i32]));
        }
        lid.sort();
        lid.dedup();
        assert_eq!(lid.len(), 8);
    }

    #[test]
    fn an_open_border_and_a_fold_with_one_normal_are_no_sides() {
        // (two squares side by side in one plane, and one that stands on the second's far side)
        let at = |x: f32, y: f32, z: f32| Vector3::new(x, y, z);
        let faces = [
            vec![at(0.0, 0.0, 0.0), at(1.0, 0.0, 0.0), at(1.0, 1.0, 0.0), at(0.0, 1.0, 0.0)],
            vec![at(1.0, 0.0, 0.0), at(2.0, 0.0, 0.0), at(2.0, 1.0, 0.0), at(1.0, 1.0, 0.0)],
            vec![at(2.0, 0.0, 0.0), at(2.0, 0.0, 3.0), at(2.0, 1.0, 3.0), at(2.0, 1.0, 0.0)],
        ];
        let (places, normals, indices) = mesh(&faces);
        let (corners, over) = sides(&places, &normals, &indices);
        assert!(corners.iter().all(|(_, s)| known(s) == 1));
        // The first square's far corners are two off the fold, as far as the floor goes, and the wall is three high
        let first = over.iter().map(|&i| corners[i as usize]).find(|(c, _)| places[*c] == at(0.0, 0.0, 0.0));
        let first = first.unwrap().1;
        assert!((first.deep[0] - 2.0).abs() < 1e-6);
        assert_eq!((first.narrowest, first.wide), (3.0, 2.0));
        // (the wall looks back over the floor: a hollow, its bytes' number under 0)
        assert_eq!(
            (first.hollow[0], first.bytes(Vector3::UP)[8..10].to_vec()),
            (true, half(-2.0 / 3.0).to_le_bytes().to_vec())
        );
    }

    #[test]
    fn where_three_faces_meet_none_is_past_another() {
        let at = |x: f32, y: f32, z: f32| Vector3::new(x, y, z);
        // (three fins on one line)
        let fin = |x: f32, y: f32| vec![at(0.0, 0.0, 0.0), at(0.0, 0.0, 1.0), at(x, y, 1.0), at(x, y, 0.0)];
        let faces = [fin(1.0, 0.0), fin(-1.0, 1.0), fin(-1.0, -1.0)];
        let (places, normals, indices) = mesh(&faces);
        let (corners, _) = sides(&places, &normals, &indices);
        assert!(corners.iter().all(|(_, s)| known(s) == 0));
        let two = [faces[0].clone(), faces[1].iter().rev().copied().collect()];
        let (places, normals, indices) = mesh(&two);
        assert!(sides(&places, &normals, &indices).0.iter().all(|(_, s)| known(s) == 1));
    }

    #[test]
    fn polygons_know_the_sides_the_mesh_of_them_has() {
        let faces = prism(6, [2.0, 1.0, 3.0]);
        let points = |f: usize| faces[f].iter().map(|p| [p.x as f64, p.y as f64, p.z as f64]).collect();
        let all = polygon_sides(faces.len(), &points);
        for (face, sides) in all.iter().enumerate() {
            assert_eq!(sides.len(), faces[face].len());
            let normal = (faces[face][1] - faces[face][0]).cross(faces[face][2] - faces[face][0]);
            // (a wall's four: its neighbors, the lid and the floor; the lid's six are more than fit)
            assert!(sides.iter().all(|s| known(s) == 4));
            for (corner, s) in sides.iter().enumerate() {
                for i in 0..SIDES {
                    let on = faces[face][corner];
                    // On a side's own line it's 0, off it more
                    let past = s.past[i].unwrap();
                    let across = faces.iter().enumerate().any(|(f, face_past)| {
                        let n = (face_past[1] - face_past[0]).cross(face_past[2] - face_past[0]);
                        f != face && n.dot(past) > 0.9999 * n.length() && face_past.contains(&on)
                    });
                    assert_eq!(across, s.deep[i] == 0.0, "{normal:?} {corner} {i}");
                }
            }
        }
    }

    #[test]
    fn where_theres_no_side_a_corner_knows_its_own_face_far_over_it() {
        let own = Vector3::new(0.0, -1.0, 0.0);
        let bytes = Sides::default().bytes(own);
        assert_eq!(bytes[..4], 1.0f32.to_le_bytes());
        assert_eq!(bytes[8..16], [0x7bffu16.to_le_bytes(); SIDES].concat());
        assert_eq!(bytes[16..], [0, 129, 0, 0, 0, 129, 0, 129, 0, 129, 0, 0]);
    }

    #[test]
    fn halves_come_back() {
        for x in [0.0f32, 1.0, 0.5, 0.333, 12.25, 700.0, 65504.0, 1e-3, 3e-6] {
            let bits = half(x);
            let (power, share) = ((bits >> 10 & 31) as i32, (bits & 1023) as f32 / 1024.0);
            let back = if power == 0 { share * 2f32.powi(-14) } else { (1.0 + share) * 2f32.powi(power - 15) };
            assert!((back - x).abs() <= 6e-8 + x * 5e-4, "{back} for {x}");
        }
        assert_eq!(half(1e9), 0x7bff);
    }
}
