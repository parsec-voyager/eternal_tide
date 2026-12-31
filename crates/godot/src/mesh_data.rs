//! A mesh laid out as Godot's renderer keeps it (the surface data RenderingServer.mesh_get_surface() hands back: its
//! format, its vertex, attribute and index bytes, its bounds), made on any thread and handed to Godot as it is.
//! ArrayMesh.add_surface_from_arrays() makes the same bytes from Godot's arrays on the frame's thread, vertex by vertex:
//! for a smooth map's level (some 300,000 corners) that was 9 to 17 ms of a frame on this Mac (more on a headset's
//! slower cores), where uploading the bytes themselves is a sixth of it. Laid out here, on the builds' threads, the
//! frame's thread only copies and uploads them.
//!
//! A mesh is cut into surfaces of at most CHUNK corners (its polygons whole), so that its indices are 16-bit and so
//! that a big mesh can be uploaded a surface at a time over several frames (Upload).
//!
//! The layout is Godot 4's current one (ARRAY_FLAG_FORMAT_VERSION_2): the vertex buffer the corners' positions (three
//! floats each), then each corner's normal and tangent (two 16-bit octahedral pairs: Godot always stores a tangent
//! with a normal, a default one if it's given none); the attribute buffer each corner's color (four bytes); the
//! indices 16-bit up to 65,536 corners. check() holds it against Godot's own conversion.

use crate::edges::{self, Sides};
use godot::classes::mesh::{ArrayFormat, PrimitiveType};
use godot::classes::{ArrayMesh, Engine, Os, RenderingServer};
use godot::prelude::*;
use std::sync::atomic::Ordering::Relaxed;
use std::sync::atomic::{AtomicU64, AtomicUsize};

/// The most corners a surface has: as many as 16-bit indices reach (Godot's renderer takes them up to 65,536)
pub const CHUNK: usize = 65536;

/// What every surface here holds: positions, normals (and so tangents), colors and indices, in the current layout, and
/// with `sided` each corner's face's sides (edges.rs)
fn format(sided: bool) -> u64 {
    let sides = if sided { edges::format() } else { 0 };
    sides
        | (ArrayFormat::VERTEX | ArrayFormat::NORMAL | ArrayFormat::TANGENT | ArrayFormat::COLOR | ArrayFormat::INDEX)
            .ord()
        | godot::classes::rendering_server::ArrayFormat::FLAG_FORMAT_CURRENT_VERSION.ord()
}

/// A mesh's corners, normals, colors and triangles as they're added (indices from its surface's first corner), and
/// where each surface starts (its first corner and index), laid out by finish()
pub struct MeshBuilder {
    positions: Vec<[f32; 3]>,
    normals: Vec<[u16; 4]>,
    colors: Vec<[u8; 4]>,
    /// Each corner's face's sides' bytes (edges.rs), where the mesh's material draws the lines at them (sided())
    sides: Option<Vec<[u8; edges::BYTES]>>,
    indices: Vec<u16>,
    starts: Vec<(usize, usize)>,
    /// The most corners a surface is given
    chunk: usize,
    /// Each polygon's first corner and how many it has, kept by a builder whose mesh is laid in pieces (in_pieces())
    polygons: Option<Vec<(u32, u32)>>,
}

/// A small piece of a mesh whose pieces are blanked while they're outside the view (MeshBuilder::finish_pieces()): its
/// surface, the run of that surface's indices that is all of it, and the ball that holds it
#[derive(Clone, Copy, Debug)]
pub struct Piece {
    pub surface: u32,
    pub first: u32,
    pub count: u32,
    pub ball: [f32; 4],
}

/// The most triangles a piece has
pub const PIECE: usize = 512;

/// A corner further out than this along any axis isn't laid, nor the polygon it's of: past 3.4e38 a float is infinite,
/// and a surface twice as wide as this still has a size. A level some 120 levels coarser than the world it's built in is
/// that far across: a drone let down on the surface again and again at its own size, each time deeper, or the lens clip
/// pushed out past all of a deep dive. Its bounds were infinite, and joining them ended the tick with every build taken in
/// it lost (25 December 2026: late_pipelines.gd on GitHub's Mac).
const FARTHEST: f32 = 1e37;

/// One surface's bytes as Godot keeps them (copied into Godot's arrays on the frame's thread: gdext won't make them
/// on another without its experimental threads)
pub struct Surface {
    vertex: Vec<u8>,
    attribute: Vec<u8>,
    index: Vec<u8>,
    vertices: usize,
    indices: usize,
    sided: bool,
    aabb: Aabb,
}

/// A mesh's surfaces (none: an empty mesh): its own, and after them, where a test asked for it, the whole mesh over
/// again with its polygons in the order they were added (finish_pieces()'s `both`)
#[derive(Default)]
pub struct MeshData {
    pub surfaces: Vec<Surface>,
    /// How many of the surfaces are the mesh's own
    pub own: usize,
    /// The mesh's small pieces, a surface's in the order of their indices (finish_pieces(): none otherwise)
    pub pieces: Vec<Piece>,
}

/// Godot's Vector3::octahedron_encode(): a direction folded onto the octahedron and flattened, each coordinate 0 to 1
fn octahedron(n: [f32; 3]) -> [f32; 2] {
    let l = n[0].abs() + n[1].abs() + n[2].abs();
    let n = [n[0] / l, n[1] / l, n[2] / l];
    let sign = |x: f32| if x >= 0.0 { 1.0 } else { -1.0 };
    let o = if n[2] >= 0.0 { [n[0], n[1]] } else { [(1.0 - n[1].abs()) * sign(n[0]), (1.0 - n[0].abs()) * sign(n[1])] };
    [o[0] * 0.5 + 0.5, o[1] * 0.5 + 0.5]
}

/// A 0-to-1 coordinate as Godot stores it in 16 bits (truncated, as its conversion casts it)
fn unorm16(x: f32) -> u16 {
    (x * 65535.0).clamp(0.0, 65535.0) as u16
}

/// Godot's Vector3::normalized()
fn normalized(v: [f32; 3]) -> [f32; 3] {
    let l = v[0] * v[0] + v[1] * v[1] + v[2] * v[2];
    if l == 0.0 {
        return [0.0; 3];
    }
    let l = l.sqrt();
    [v[0] / l, v[1] / l, v[2] / l]
}

/// A normal and the tangent Godot gives a corner without one (the normal crossed with itself turned, sign +1), as
/// its conversion encodes them (octahedral, the tangent's sign in its second coordinate)
fn normal_tangent(n: Vector3) -> [u16; 4] {
    let normal = octahedron([n.x, n.y, n.z]);
    let u = normalized([n.x, n.y, n.z]);
    let a = [n.z, -n.x, n.y];
    let t = normalized([a[1] * u[2] - a[2] * u[1], a[2] * u[0] - a[0] * u[2], a[0] * u[1] - a[1] * u[0]]);
    let mut tangent = octahedron(t);
    tangent[1] = tangent[1].max(1.0 / 32767.0) * 0.5 + 0.5;
    [unorm16(normal[0]), unorm16(normal[1]), unorm16(tangent[0]), unorm16(tangent[1])]
}

/// A color as Godot stores it: four bytes, each truncated
fn rgba8(c: Color) -> [u8; 4] {
    [c.r, c.g, c.b, c.a].map(|x| (x as f64 * 255.0).clamp(0.0, 255.0) as u8)
}

impl Default for MeshBuilder {
    fn default() -> MeshBuilder {
        MeshBuilder::with_capacity(0)
    }
}

impl MeshBuilder {
    pub fn with_capacity(corners: usize) -> MeshBuilder {
        MeshBuilder {
            positions: Vec::with_capacity(corners),
            normals: Vec::with_capacity(corners),
            colors: Vec::with_capacity(corners),
            sides: None,
            indices: Vec::with_capacity(3 * corners),
            starts: vec![(0, 0)],
            chunk: CHUNK,
            polygons: None,
        }
    }

    /// A builder whose mesh is laid in small pieces when it's finished (finish_pieces()): it keeps each polygon's corners
    pub fn in_pieces(corners: usize) -> MeshBuilder {
        MeshBuilder { polygons: Some(Vec::new()), ..MeshBuilder::with_capacity(corners) }
    }

    /// A builder whose surfaces have at most so many corners (CHUNK at most): a mesh uploaded a surface a tick (Upload)
    /// takes a tick's time by its surfaces' size
    pub fn chunked(corners: usize) -> MeshBuilder {
        MeshBuilder { chunk: corners.min(CHUNK), ..MeshBuilder::default() }
    }

    /// A builder of a mesh whose corners know their faces' sides (polygon_sided())
    pub fn sided() -> MeshBuilder {
        MeshBuilder { sides: Some(Vec::new()), ..MeshBuilder::default() }
    }

    /// A polygon with its corners' sides (sided())
    pub fn polygon_sided(
        &mut self,
        corners: impl IntoIterator<Item = [f32; 3]>,
        sides: &[Sides],
        normal: Vector3,
        color: Color,
    ) {
        self.polygon(corners, normal, color);
        if let Some(all) = &mut self.sides {
            all.extend(sides.iter().map(|corner| corner.bytes(normal)));
            all.resize(self.positions.len(), [0; edges::BYTES]);
        }
    }

    /// A polygon whose corners each have their own normal (a curved surface's, smooth across its facets)
    pub fn polygon_shaded(&mut self, corners: impl IntoIterator<Item = [f32; 3]>, normals: &[Vector3], color: Color) {
        let first = self.positions.len();
        self.polygon(corners, normals.first().copied().unwrap_or(Vector3::UP), color);
        for (at, normal) in self.normals[first..].iter_mut().zip(normals) {
            *at = normal_tangent(*normal);
        }
    }

    /// A flat polygon: its corners, one normal and color for them all, fanned into triangles from its first corner;
    /// in a surface of its own if it would take the last one past the builder's chunk of corners (CHUNK unless chunked()).
    /// One that reaches past FARTHEST is left out.
    pub fn polygon(&mut self, corners: impl IntoIterator<Item = [f32; 3]>, normal: Vector3, color: Color) {
        let first = self.positions.len();
        self.positions.extend(corners);
        // (one that isn't a number is no nearer)
        if !self.positions[first..].iter().flatten().all(|x| x.abs() <= FARTHEST) {
            self.positions.truncate(first);
            return;
        }
        let size = self.positions.len() - first;
        if let Some(polygons) = &mut self.polygons {
            polygons.push((first as u32, size as u32));
        }
        let mut start = self.starts.last().expect("a surface").0;
        if self.positions.len() - start > self.chunk && first > start {
            self.starts.push((first, self.indices.len()));
            start = first;
        }
        let (normal, color) = (normal_tangent(normal), rgba8(color));
        self.normals.resize(self.positions.len(), normal);
        self.colors.resize(self.positions.len(), color);
        let at = (first - start) as u16;
        for i in 1..size.saturating_sub(1) as u16 {
            self.indices.extend([at, at + i, at + i + 1]);
        }
    }

    /// The triangles added so far
    pub fn triangles(&self) -> usize {
        self.indices.len() / 3
    }

    /// The mesh's surfaces' bytes (those with triangles)
    pub fn finish(self) -> MeshData {
        let mut surfaces = Vec::with_capacity(self.starts.len());
        for (s, &(first, first_index)) in self.starts.iter().enumerate() {
            let (end, end_index) =
                self.starts.get(s + 1).copied().unwrap_or((self.positions.len(), self.indices.len()));
            if end_index == first_index {
                continue;
            }
            surfaces.push(surface(
                &self.positions[first..end],
                &self.normals[first..end],
                &self.colors[first..end],
                self.sides.as_ref().map(|sides| &sides[first..end]),
                &self.indices[first_index..end_index],
            ));
        }
        let own = surfaces.len();
        MeshData { surfaces, own, pieces: Vec::new() }
    }

    /// The mesh whole, its polygons in small pieces (a builder made by in_pieces()): halved by their middles till each piece
    /// is PIECE triangles or fewer, a piece's in the order they were added, the pieces one after another in as many
    /// surfaces as they take. A piece is one run of its surface's indices, to be written over while it's outside the
    /// view (floor_view.rs). `both`: finish()'s own surfaces after them.
    pub fn finish_pieces(self, both: bool) -> MeshData {
        let Some(polygons) = &self.polygons else { return self.finish() };
        let mut middles = middles(&self.positions, polygons);
        let mut runs = Vec::new();
        halve(&mut middles, 0, PIECE, &mut runs);
        let (mut surfaces, mut pieces) = (Vec::new(), Vec::new());
        let (mut positions, mut normals, mut colors, mut indices) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
        for run in runs {
            let list = &mut middles[run];
            list.sort_unstable_by_key(|m| m.polygon);
            let corners: usize = list.iter().map(|m| m.triangles as usize + 2).sum();
            if !positions.is_empty() && positions.len() + corners > CHUNK {
                surfaces.push(surface(&positions, &normals, &colors, None, &indices));
                positions.clear();
                normals.clear();
                colors.clear();
                indices.clear();
            }
            let (first_corner, first_index) = (positions.len(), indices.len());
            for m in list {
                let (first, size) = polygons[m.polygon as usize];
                let from = first as usize..(first + size) as usize;
                let at = positions.len() as u16;
                positions.extend_from_slice(&self.positions[from.clone()]);
                normals.extend_from_slice(&self.normals[from.clone()]);
                colors.extend_from_slice(&self.colors[from]);
                for i in 1..size as u16 - 1 {
                    indices.extend([at, at + i, at + i + 1]);
                }
            }
            pieces.push(Piece {
                surface: surfaces.len() as u32,
                first: first_index as u32,
                count: (indices.len() - first_index) as u32,
                ball: ball(&positions[first_corner..]),
            });
        }
        if !positions.is_empty() {
            surfaces.push(surface(&positions, &normals, &colors, None, &indices));
        }
        let own = surfaces.len();
        if both {
            surfaces.extend(self.finish().surfaces);
        }
        MeshData { surfaces, own, pieces }
    }
}

/// A polygon as finish_pieces() sorts it: its middle, which it is and its triangles, side by side (a level's 100,000
/// are gone through some ten times)
#[derive(Clone, Copy)]
struct Middle {
    at: [f32; 3],
    polygon: u32,
    triangles: u32,
}

/// Polygons halved by their middles, across the widest way of them, till each half is `most` triangles or fewer (a half
/// of one polygon stays): put in order in place, each half's run of them (from `first`) added to `out`
fn halve(list: &mut [Middle], first: usize, most: usize, out: &mut Vec<std::ops::Range<usize>>) {
    if list.len() < 2 || list.iter().map(|m| m.triangles as usize).sum::<usize>() <= most {
        if !list.is_empty() {
            out.push(first..first + list.len());
        }
        return;
    }
    let (mut low, mut high) = ([f32::INFINITY; 3], [f32::NEG_INFINITY; 3]);
    for m in &*list {
        for a in 0..3 {
            low[a] = low[a].min(m.at[a]);
            high[a] = high[a].max(m.at[a]);
        }
    }
    let axis = (0..3).fold(0, |best, a| if high[a] - low[a] > high[best] - low[best] { a } else { best });
    let half = list.len() / 2;
    list.select_nth_unstable_by(half, |a, b| a.at[axis].total_cmp(&b.at[axis]).then(a.polygon.cmp(&b.polygon)));
    let (near, far) = list.split_at_mut(half);
    halve(near, first, most, out);
    halve(far, first + half, most, out);
}

/// The middles of a mesh's polygons (each its first corner and how many it has) that have a triangle
fn middles(positions: &[[f32; 3]], polygons: &[(u32, u32)]) -> Vec<Middle> {
    let mut all = Vec::with_capacity(polygons.len());
    for (polygon, &(first, size)) in polygons.iter().enumerate().filter(|(_, (_, size))| *size >= 3) {
        let mut at = [0.0f32; 3];
        for p in &positions[first as usize..(first + size) as usize] {
            for a in 0..3 {
                at[a] += p[a] / size as f32;
            }
        }
        all.push(Middle { at, polygon: polygon as u32, triangles: size - 2 });
    }
    all
}

/// The ball that holds some corners: its middle and radius
fn ball(corners: &[[f32; 3]]) -> [f32; 4] {
    let (mut low, mut high) = ([f32::INFINITY; 3], [f32::NEG_INFINITY; 3]);
    for p in corners {
        for a in 0..3 {
            low[a] = low[a].min(p[a]);
            high[a] = high[a].max(p[a]);
        }
    }
    let middle = [0, 1, 2].map(|a| 0.5 * (low[a] + high[a]));
    let mut far = 0.0f32;
    for p in corners {
        let off = [p[0] - middle[0], p[1] - middle[1], p[2] - middle[2]];
        far = far.max(off[0] * off[0] + off[1] * off[1] + off[2] * off[2]);
    }
    // (a little over: the square root's and the sums' rounding)
    [middle[0], middle[1], middle[2], far.sqrt() * 1.0001 + f32::MIN_POSITIVE]
}

/// A surface's bytes of its corners (their places, normals and tangents, colors, their faces' sides if they're given)
/// and its triangles' indices
fn surface(
    positions: &[[f32; 3]],
    normals: &[[u16; 4]],
    colors: &[[u8; 4]],
    sides: Option<&[[u8; edges::BYTES]]>,
    indices: &[u16],
) -> Surface {
    // (each buffer made at its size, then written: sooner than its numbers added to its end one by one)
    let mut vertex = vec![0; 20 * positions.len()];
    let (places, turns) = vertex.split_at_mut(12 * positions.len());
    for (to, x) in places.as_chunks_mut::<4>().0.iter_mut().zip(positions.as_flattened()) {
        *to = x.to_le_bytes();
    }
    for (to, x) in turns.as_chunks_mut::<2>().0.iter_mut().zip(normals.as_flattened()) {
        *to = x.to_le_bytes();
    }
    let attribute: Vec<u8> = match sides {
        None => colors.as_flattened().to_vec(),
        Some(sides) => colors.iter().zip(sides).flat_map(|(c, s)| c.iter().chain(s)).copied().collect(),
    };
    let mut index = vec![0; 2 * indices.len()];
    for (to, i) in index.as_chunks_mut::<2>().0.iter_mut().zip(indices) {
        *to = i.to_le_bytes();
    }
    // The bounds as Godot's conversion grows them, corner by corner
    let mut aabb = Aabb::new(Vector3::new(positions[0][0], positions[0][1], positions[0][2]), Vector3::ZERO);
    for p in &positions[1..] {
        let (begin, end) = (aabb.position, aabb.position + aabb.size);
        let begin = Vector3::new(begin.x.min(p[0]), begin.y.min(p[1]), begin.z.min(p[2]));
        let end = Vector3::new(end.x.max(p[0]), end.y.max(p[1]), end.z.max(p[2]));
        aabb = Aabb::new(begin, end - begin);
    }
    Surface {
        vertex,
        attribute,
        index,
        vertices: positions.len(),
        indices: indices.len(),
        sided: sides.is_some(),
        aabb,
    }
}

impl Surface {
    fn bytes(&self) -> usize {
        self.vertex.len() + self.attribute.len() + self.index.len()
    }

    /// The surface as Godot's renderer takes it (RenderingServer.mesh_add_surface()'s dictionary), its bytes copied
    /// into Godot's arrays
    pub fn dictionary(&self) -> VarDictionary {
        self.dictionary_of(PackedByteArray::from(self.index.as_slice()))
    }

    /// The same with every triangle on one corner: nothing's drawn of it till its own indices are written
    /// (floor_view.rs)
    fn blank_dictionary(&self) -> VarDictionary {
        self.dictionary_of(PackedByteArray::from(vec![0; self.index.len()]))
    }

    fn dictionary_of(&self, index: PackedByteArray) -> VarDictionary {
        let mut surface = VarDictionary::new();
        surface.set("format", format(self.sided) as i64);
        surface.set("primitive", PrimitiveType::TRIANGLES.ord() as i64);
        surface.set("vertex_data", &PackedByteArray::from(self.vertex.as_slice()).to_variant());
        surface.set("vertex_count", self.vertices as i64);
        surface.set("attribute_data", &PackedByteArray::from(self.attribute.as_slice()).to_variant());
        surface.set("index_data", &index.to_variant());
        surface.set("index_count", self.indices as i64);
        surface.set("aabb", self.aabb);
        surface.set("uv_scale", Vector4::ZERO);
        surface
    }
}

impl MeshData {
    pub fn is_empty(&self) -> bool {
        self.surfaces.is_empty()
    }

    /// The triangles in it
    pub fn triangles(&self) -> usize {
        self.surfaces[..self.own].iter().map(|s| s.indices / 3).sum()
    }

    /// Its bytes, as the renderer holds them
    pub fn bytes(&self) -> usize {
        self.surfaces.iter().map(Surface::bytes).sum()
    }

    /// An ArrayMesh of it, all at once (on the frame's thread): its bytes copied into Godot's arrays and given to the
    /// mesh as a saved mesh's surfaces are (its _surfaces), so the mesh knows its surfaces and bounds as if it had
    /// made them
    pub fn mesh(&self) -> Gd<ArrayMesh> {
        let mut mesh = ArrayMesh::new_gd();
        if !self.is_empty() {
            let surfaces: VarArray = self.surfaces.iter().map(|s| s.dictionary().to_variant()).collect();
            mesh.set("_surfaces", &surfaces.to_variant());
        }
        mesh
    }
}

/// A mesh uploaded a surface at a time (on the frame's thread, a few surfaces a frame: a smooth map's level is several
/// surfaces, and uploaded whole it took 2 to 13 ms of a frame on this Mac, the GPU busy): each straight into the
/// renderer's mesh behind an ArrayMesh, which draws it all once it's given to a node (the renderer's mesh knows its
/// surfaces and bounds, which is what's drawn and culled; the ArrayMesh's own list stays empty)
pub struct Upload {
    data: MeshData,
    mesh: Gd<ArrayMesh>,
    /// The mesh that takes the surfaces past the mesh's own (MeshData)
    whole: Option<Gd<ArrayMesh>>,
    next: usize,
    /// Whether its own surfaces go up blank (blank_dictionary())
    blank: bool,
}

/// A mesh in pieces uploaded (Upload::pieces()), and the whole mesh in its first order if it was made
pub struct Pieces {
    pub pieces: Vec<Piece>,
    pub indices: Vec<Vec<u8>>,
    pub whole: Option<Gd<ArrayMesh>>,
    /// Whether none of its pieces is drawn yet (Upload::blank())
    pub blank: bool,
}

impl Upload {
    /// The ArrayMesh carries its triangles as metadata ("triangles"): its own list of surfaces stays empty, so a
    /// test counting what's drawn (tests/draw_counts.gd) reads them there, not back from the GPU
    pub fn new(data: MeshData) -> Upload {
        let mut mesh = ArrayMesh::new_gd();
        mesh.set_meta("triangles", &(data.triangles() as i64).to_variant());
        // (and its bounds, "aabb": the ArrayMesh's own get_aabb() is empty with no surfaces of its own)
        if let Some(aabb) = data.surfaces.iter().map(|s| s.aabb).reduce(|a, b| a.merge(b)) {
            mesh.set_meta("aabb", &aabb.to_variant());
        }
        let whole = (data.own < data.surfaces.len()).then(ArrayMesh::new_gd);
        Upload { data, mesh, whole, next: 0, blank: false }
    }

    /// The same for a mesh in pieces with none of them drawn yet, for floor_view.rs to bring in
    pub fn blank(data: MeshData) -> Upload {
        let blank = !data.pieces.is_empty();
        Upload { blank, ..Upload::new(data) }
    }

    /// A mesh in pieces once it's all uploaded (taken, once): its pieces, and its own
    /// surfaces' indices as they are with every piece drawn
    pub fn pieces(&mut self) -> Option<Pieces> {
        if self.data.pieces.is_empty() || self.next < self.data.surfaces.len() {
            return None;
        }
        let indices = self.data.surfaces[..self.data.own].iter_mut().map(|s| std::mem::take(&mut s.index)).collect();
        Some(Pieces {
            pieces: std::mem::take(&mut self.data.pieces),
            indices,
            whole: self.whole.take(),
            blank: self.blank,
        })
    }

    /// Its next surface uploaded: its corners (none if it's all there, or if this frame's uploads are as many bytes
    /// as the renderer takes without a wait: STAGING), and the time (s) its bytes took to copy into Godot's arrays
    /// and the renderer took to take them
    pub fn step(&mut self) -> (usize, f64, f64) {
        let Some(surface) = self.data.surfaces.get(self.next) else { return (0, 0.0, 0.0) };
        // (no more a frame than the renderer's staging holds, STAGING, less a little for its buffers' alignment: a
        // surface alone in its frame goes whatever its size)
        let (bytes, sent) = (surface.bytes(), sent());
        if sent > 0 && sent + bytes > STAGING - (1 << 16) {
            return (0, 0.0, 0.0);
        }
        SENT.1.store(sent + bytes, Relaxed);
        let began = std::time::Instant::now();
        let blank = self.blank && self.next < self.data.own;
        let dictionary = if blank { surface.blank_dictionary() } else { surface.dictionary() };
        let copied = began.elapsed().as_secs_f64();
        let into = self.whole.as_ref().filter(|_| self.next >= self.data.own).unwrap_or(&self.mesh);
        RenderingServer::singleton().mesh_add_surface(into.get_rid(), &dictionary);
        self.next += 1;
        let taken = began.elapsed().as_secs_f64() - copied;
        if taken > WAIT {
            WAITS.fetch_add(1, Relaxed);
        }
        (surface.vertices, copied, taken)
    }

    /// The corners still to upload
    pub fn waiting(&self) -> usize {
        self.data.surfaces[self.next.min(self.data.surfaces.len())..].iter().map(|s| s.vertices).sum()
    }

    /// The mesh, once it's all uploaded (None if it's empty)
    pub fn finished(&self) -> Option<Option<Gd<ArrayMesh>>> {
        (self.next >= self.data.surfaces.len()).then(|| (!self.data.is_empty()).then(|| self.mesh.clone()))
    }

    pub fn triangles(&self) -> usize {
        self.data.triangles()
    }

    pub fn bytes(&self) -> usize {
        self.data.bytes()
    }
}

/// The renderer's staging memory for uploads, as frame_end() grows it, and the most bytes a frame's uploads hand it
/// (Upload::step()).
///
/// Godot's renderer copies each new buffer to the GPU through a staging buffer kept by an upload worker (the
/// RenderingDevice's TransferWorker: a pool of them, one in use a frame on this thread), which is as big as the
/// largest single buffer that worker has been handed, rounded up to a power of two. A frame's buffers that outgrow
/// it are sent off at once and waited for, behind whatever the GPU is drawing: about a frame, 8 to 10 ms on this Mac
/// and 17 in the headset (Godot 4.7's _acquire_transfer_worker()). A surface is three buffers of up to 1.3 MB, so a
/// tick's second or third surface stalled: 28 and 55 times in a 25 s dive and climb of the triangles' monkey on the
/// Mac, 0.37 and 0.67 s of its frames' thread (18 December 2026); grown ahead, none. (Till then one mesh of 40,000
/// quads was made at load, found by measuring to help: it grew one worker's staging to 4 MB.)
pub const STAGING: usize = 16 << 20;

/// A surface the renderer took this long to take (s) was waited for (it takes one in under a millisecond), and how
/// many have been since the app started (waits(): the tick's cost tells it, and tests/xr_yoyo.gd)
const WAIT: f64 = 0.004;
static WAITS: AtomicUsize = AtomicUsize::new(0);

pub fn waits() -> usize {
    WAITS.load(Relaxed)
}

/// The frame's uploads so far: the frame, and its bytes
static SENT: (AtomicU64, AtomicUsize) = (AtomicU64::new(u64::MAX), AtomicUsize::new(0));

/// The bytes uploaded in this frame so far
fn sent() -> usize {
    let frame = Engine::singleton().get_process_frames();
    if SENT.0.swap(frame, Relaxed) != frame {
        SENT.1.store(0, Relaxed);
    }
    SENT.1.load(Relaxed)
}

/// A frame's end, for the renderer's uploads (called by every map as its frame's work ends).
///
/// A frame that uploaded has its uploads sent to the GPU with it: the renderer sends a worker's copies along with a
/// frame only if the frame draws something of them, and a mesh uploaded ahead of its drawing (a build's, hidden
/// under a patch; a mesh of several surfaces, a surface a tick) stayed in the worker's staging, frame after frame,
/// till it was full and waited for (STAGING): one tick of 17 to 19 ms at the same second of the user's Inferno torus
/// flight, replayed in the headset with the staging at 16 MB. A buffer of a few bytes made through the same worker
/// and written to again is something of them the frame needs (Godot 4.7's _buffer_update()).
///
/// A frame with no upload grows a worker's staging to STAGING, till each has had its turn: a buffer that size made
/// and sent likewise (in a frame with uploads it would be the buffer that doesn't fit). No worker has room for it
/// beside what it last held, so the renderer takes the first in its line, and a worker used goes to the line's end.
/// As many frames as there can be workers, a processor each.
pub fn frame_end() {
    static LEFT: AtomicUsize = AtomicUsize::new(usize::MAX);
    let left = match LEFT.load(Relaxed) {
        usize::MAX => Os::singleton().get_processor_count().max(1) as usize,
        left => left,
    };
    let uploaded = sent() > 0;
    if !uploaded && left == 0 {
        return;
    }
    // (a renderer with no RenderingDevice, the Compatibility one, has no such staging)
    let Some(mut device) = RenderingServer::singleton().get_rendering_device() else {
        LEFT.store(0, Relaxed);
        return;
    };
    let mut bytes = PackedByteArray::new();
    bytes.resize(if uploaded { 16 } else { STAGING });
    let buffer = device.vertex_buffer_create_ex(bytes.len() as u32).data(&bytes).done();
    device.buffer_update(buffer, 0, 16, &bytes);
    device.free_rid(buffer);
    if !uploaded {
        SENT.1.store(STAGING, Relaxed);
        LEFT.store(left - 1, Relaxed);
    }
}

/// This layout held against Godot's own conversion (tests/dive_cost.gd prints it): polygons of 3 to 8 corners with
/// normals every way and colors of every shade, as a mesh of one surface (a few thousand corners) and of several (over
/// CHUNK), each made both ways and their surfaces' bytes compared (the several's surfaces end to end against Godot's
/// one, their 16-bit indices from each surface's first corner against its 32-bit ones). "" if they're the same, else
/// what differs. A normal's or tangent's 16-bit coordinate a unit apart is counted, not failed: Godot's build may fuse
/// its float steps (a multiply and add in one) where Rust doesn't.
pub fn check() -> String {
    let mut seed = 0x2545f4914f6cdd1du64;
    let mut random = move || {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        (seed >> 11) as f64 / (1u64 << 53) as f64
    };
    let mut out = Vec::new();
    let mut near = 0usize;
    let mut server = RenderingServer::singleton();
    let bytes = |d: &VarDictionary, key: &str| {
        d.get(key).and_then(|v| v.try_to::<PackedByteArray>().ok()).unwrap_or_default().to_vec()
    };
    let number = |d: &VarDictionary, key: &str| d.get(key).and_then(|v| v.try_to::<i64>().ok()).unwrap_or(-1);
    for polygons in [1000, 30000] {
        let (mut builder, mut arrays) = (MeshBuilder::default(), (Vec::new(), Vec::new(), Vec::new(), Vec::new()));
        for _ in 0..polygons {
            let size = 3 + (random() * 6.0) as usize;
            let center = [0, 1, 2].map(|_| (random() * 200.0 - 100.0) as f32);
            let corners: Vec<[f32; 3]> =
                (0..size).map(|_| [0, 1, 2].map(|a| center[a] + (random() * 2.0 - 1.0) as f32)).collect();
            let n = normalized([0, 1, 2].map(|_| (random() * 2.0 - 1.0) as f32));
            let normal = Vector3::new(n[0], n[1], n[2]);
            let color = Color::from_rgba(random() as f32, random() as f32, random() as f32, 1.0);
            let (vertices, normals, colors, indices) = &mut arrays;
            let first = vertices.len() as i32;
            for c in &corners {
                vertices.push(Vector3::new(c[0], c[1], c[2]));
                normals.push(normal);
                colors.push(color);
            }
            for i in 1..size as i32 - 1 {
                indices.extend([first, first + i, first + i + 1]);
            }
            builder.polygon(corners, normal, color);
        }
        let theirs = crate::array_mesh(arrays.0, arrays.1, arrays.2, arrays.3);
        let theirs = server.mesh_get_surface(theirs.get_rid(), 0);
        let (vertices, wide) = (number(&theirs, "vertex_count") as usize, vertices_over(&theirs));
        let ours = builder.finish().mesh();
        let count = server.mesh_get_surface_count(ours.get_rid()) as usize;
        let mine: Vec<VarDictionary> = (0..count).map(|s| server.mesh_get_surface(ours.get_rid(), s as i32)).collect();
        if count != vertices.div_ceil(CHUNK).max(1) && wide {
            out.push(format!("{polygons} polygons: {count} surfaces for {vertices} corners"));
        }
        // Each surface's format, and the whole's corners and indices
        if mine.iter().any(|m| number(m, "format") != number(&theirs, "format")) {
            let (ours, godots) = (number(&mine[0], "format"), number(&theirs, "format"));
            out.push(format!("{polygons} polygons: format {ours} (Godot's {godots})"));
        }
        let total = |key: &str| mine.iter().map(|m| number(m, key)).sum::<i64>();
        for key in ["vertex_count", "index_count"] {
            if total(key) != number(&theirs, key) {
                out.push(format!("{polygons} polygons: {key} {} (Godot's {})", total(key), number(&theirs, key)));
            }
        }
        // The surfaces end to end: positions, normals and tangents, colors, indices (from the whole's first corner)
        let (mut positions, mut normals, mut colors, mut indices) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
        for m in &mine {
            let (vertex, n) = (bytes(m, "vertex_data"), number(m, "vertex_count") as usize);
            let offset = positions.len() / 12;
            positions.extend_from_slice(&vertex[..12 * n]);
            normals.extend_from_slice(&vertex[12 * n..]);
            colors.extend(bytes(m, "attribute_data"));
            let surface_indices = bytes(m, "index_data");
            indices.extend(surface_indices.chunks(2).map(|c| u16::from_le_bytes([c[0], c[1]]) as u32 + offset as u32));
        }
        let vertex = bytes(&theirs, "vertex_data");
        if vertex.len() != positions.len() + normals.len() || vertex[..positions.len()] != positions[..] {
            out.push(format!("{polygons} polygons: positions differ"));
        } else {
            let pairs = |x: &[u8]| x.chunks(2).map(|c| u16::from_le_bytes([c[0], c[1]]) as i32).collect::<Vec<_>>();
            let (a, b) = (pairs(&vertex[positions.len()..]), pairs(&normals));
            let far = a.iter().zip(&b).filter(|(x, y)| (*x - *y).abs() > 1).count();
            near += a.iter().zip(&b).filter(|(x, y)| (*x - *y).abs() == 1).count();
            if far > 0 {
                out.push(format!(
                    "{polygons} polygons: {far} normal or tangent coordinates differ by more than a unit"
                ));
            }
        }
        if bytes(&theirs, "attribute_data") != colors {
            out.push(format!("{polygons} polygons: colors differ"));
        }
        let theirs_indices: Vec<u32> = if wide {
            bytes(&theirs, "index_data").chunks(4).map(|c| u32::from_le_bytes([c[0], c[1], c[2], c[3]])).collect()
        } else {
            bytes(&theirs, "index_data").chunks(2).map(|c| u16::from_le_bytes([c[0], c[1]]) as u32).collect()
        };
        if theirs_indices != indices {
            out.push(format!("{polygons} polygons: indices differ"));
        }
        // One surface's bounds against Godot's (the several's together)
        let aabb = |d: &VarDictionary| d.get("aabb").and_then(|v| v.try_to::<Aabb>().ok());
        let joined = mine.iter().filter_map(aabb).reduce(|a, b| a.merge(b));
        if let (Some(x), Some(y)) = (aabb(&theirs), joined)
            && ((x.position - y.position).length() > 1e-3 || (x.size - y.size).length() > 1e-3)
        {
            out.push(format!("{polygons} polygons: bounds {y:?} (Godot's {x:?})"));
        }
    }
    if out.is_empty() && near > 0 {
        godot_print!("mesh_data::check(): {near} normal or tangent coordinates a unit from Godot's");
    }
    out.join("; ")
}

/// Whether Godot gave a surface 32-bit indices (over 65,536 corners)
fn vertices_over(surface: &VarDictionary) -> bool {
    surface.get("vertex_count").and_then(|v| v.try_to::<i64>().ok()).is_some_and(|n| n as usize > CHUNK)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A mesh of small polygons all round a point, some crowded to one side of it
    fn scattered(polygons: usize) -> (MeshBuilder, usize) {
        let mut seed = 0x9e3779b97f4a7c15u64;
        let mut random = move || {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            (seed >> 11) as f32 / (1u64 << 53) as f32
        };
        let mut mesh = MeshBuilder::in_pieces(0);
        let mut triangles = 0;
        for p in 0..polygons {
            // (a third of them crowded in one place)
            let (reach, off) = if p % 3 == 0 { (2.0, 20.0) } else { (100.0, 0.0) };
            let middle = [off, 0.0, 0.0].map(|o| o + (random() * 2.0 - 1.0) * reach);
            let size = 3 + (random() * 4.0) as usize;
            let corners: Vec<[f32; 3]> = (0..size).map(|_| [0, 1, 2].map(|a| middle[a] + random() - 0.5)).collect();
            triangles += size - 2;
            mesh.polygon(corners, Vector3::UP, Color::from_rgba8((p % 251) as u8, (p / 251) as u8, 0, 255));
        }
        (mesh, triangles)
    }

    fn corners(surface: &Surface) -> Vec<[f32; 3]> {
        (0..surface.vertices)
            .map(|v| {
                [0, 1, 2].map(|a| {
                    let at = 12 * v + 4 * a;
                    f32::from_le_bytes(surface.vertex[at..at + 4].try_into().unwrap())
                })
            })
            .collect()
    }

    #[test]
    fn a_polygon_past_a_floats_range_is_left_out() {
        // Both ways a mesh is laid, some of its polygons with a corner that's infinite, not a number or nearly as far
        // out as a float goes: they're gone whole, the rest are as they'd be without them, and the bounds have a size
        let near = [[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]];
        let out = [f32::INFINITY, f32::NEG_INFINITY, f32::NAN, 3e38, -2e37];
        for pieces in [false, true] {
            let new = || if pieces { MeshBuilder::in_pieces(0) } else { MeshBuilder::default() };
            let (mut mesh, mut without, mut nothing) = (new(), new(), new());
            for (k, far) in out.into_iter().enumerate() {
                let mut corners = near;
                corners[k % 3][k % 2] = far;
                mesh.polygon(corners, Vector3::UP, Color::WHITE);
                mesh.polygon_shaded(corners, &[Vector3::UP; 3], Color::WHITE);
                nothing.polygon(corners, Vector3::UP, Color::WHITE);
                for mesh in [&mut mesh, &mut without] {
                    mesh.polygon_shaded(near.map(|p| p.map(|x| x * 9e36)), &[Vector3::RIGHT; 3], Color::BLACK);
                }
            }
            let laid = |mesh: MeshBuilder| if pieces { mesh.finish_pieces(true) } else { mesh.finish() };
            assert!(laid(nothing).is_empty());
            let (mesh, without) = (laid(mesh), laid(without));
            assert_eq!(mesh.triangles(), out.len());
            assert_eq!(mesh.surfaces.len(), without.surfaces.len());
            for (a, b) in mesh.surfaces.iter().zip(&without.surfaces) {
                assert_eq!((&a.vertex, &a.attribute, &a.index), (&b.vertex, &b.attribute, &b.index));
                assert!(a.aabb.is_finite() && a.aabb.merge(b.aabb) == b.aabb);
            }
        }
    }

    #[test]
    fn a_mesh_in_pieces_is_the_whole_mesh_in_runs() {
        let (mesh, triangles) = scattered(40_000);
        let data = mesh.finish_pieces(true);
        assert!(data.own > 1 && data.surfaces.len() > data.own);
        assert_eq!(data.triangles(), triangles);
        assert_eq!(data.pieces.iter().map(|p| p.count as usize / 3).sum::<usize>(), triangles);
        let mut next = (0, 0);
        for piece in &data.pieces {
            // (one after another, from the start of each surface to its end)
            if piece.surface != next.0 {
                assert_eq!(next.1 as usize, data.surfaces[next.0 as usize].indices);
                next = (next.0 + 1, 0);
            }
            assert_eq!((piece.surface, piece.first), next);
            next.1 += piece.count;
            assert!(piece.count as usize / 3 <= PIECE && piece.count > 0);
            let surface = &data.surfaces[piece.surface as usize];
            let corners = corners(surface);
            let (from, to) = (2 * piece.first as usize, 2 * (piece.first + piece.count) as usize);
            for i in surface.index[from..to].chunks(2) {
                let corner = corners[u16::from_le_bytes([i[0], i[1]]) as usize];
                let far = (0..3).map(|a| (corner[a] - piece.ball[a]) * (corner[a] - piece.ball[a])).sum::<f32>();
                assert!(far <= piece.ball[3] * piece.ball[3]);
            }
        }
        assert_eq!(next.0 as usize + 1, data.own);
        assert_eq!(next.1 as usize, data.surfaces[next.0 as usize].indices);
    }

    #[test]
    fn a_mesh_not_laid_in_pieces_is_whole() {
        let mut mesh = MeshBuilder::default();
        mesh.polygon([[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]], Vector3::UP, Color::from_rgba8(1, 2, 3, 255));
        let data = mesh.finish_pieces(false);
        assert!(data.pieces.is_empty() && data.surfaces.len() == 1 && data.own == 1);
    }
}
