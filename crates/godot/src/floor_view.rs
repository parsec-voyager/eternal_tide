//! The floor's built levels outside the view not drawn. Godot draws a level's whole mesh if any of it is in the view,
//! and every level surrounds the drone: at the user's smooth monkey flight's heavy moments 70% of the floor's 1.4
//! million triangles were wholly outside what both eyes see, and drawn (22 December 2026).
//!
//! A level's polygons are laid where it's built in pieces of 512 triangles or so near each other (workers.rs's
//! level_mesh(), mesh_data.rs's finish_pieces()), each piece one run of its surface's indices. Here the host's eyes
//! (the frames' too: frames/view.rs, with the same margins) are held against each piece's ball once a frame. A piece
//! that doesn't reach the view is blanked: its run of indices is written over with one corner's, so its triangles
//! have no size and the GPU drops them before it draws anything. One that comes back has its own indices written
//! again. The level stays the one object it was, with a draw for each of its surfaces.
//!
//! In the headset (23 December 2026, the smooth monkey held at 73 and 36 s of that flight, ms of GPU time a frame):
//! everything drawn 13.5 and 14.0, blanked 11.2 and 12.5; the same pieces left out by cutting each level into some 25
//! objects shown or not 13.1 and 13.6, a draw call costing 3 to 4 us. Skipping a blanked triangle cost nothing to be
//! seen at 73 s, 0.7 ms for 0.89 million at 36 s; writing 50 kB of indices a frame nothing, 150 kB up to 0.3 ms, 400 kB
//! 0.6 to 0.8.
//!
//! What the GPU reads meanwhile (Godot 4.7.2's rendering_device.cpp and rendering_device_graph.cpp): the bytes are
//! copied into the renderer's upload staging (blocks it uses again only when the frame that filled them is done), and
//! the copy into the index buffer is a command of this frame's, before its draws, with a barrier after the last
//! frame's reads of that buffer and one before this frame's. So every frame draws from the buffer as its own look left
//! it, and nothing waits on the frame's thread. Godot keeps that order only for a buffer it knows is written to, from
//! the first write on: so each surface is written once before it's first drawn (written()). And should a GPU read a
//! run half written, its triangles are still between the piece's own corners, all outside the view.
//!
//! A test's --floor-both has every build upload its mesh as it was before too, the polygons in the order they were
//! built in, and set_floor_plain() draws that: the same floor both ways in one run, for their pictures to be compared
//! (tests/frames_view.gd). --floor-whole builds only that, so everything is drawn, to measure against.

use crate::frames::Eye;
use crate::frames::view::{self, Sides};
use crate::mesh_data::{Piece, Pieces};
use godot::classes::{ArrayMesh, MeshInstance3D, RenderingServer};
use godot::prelude::*;
use std::collections::{BTreeMap, HashMap};
use std::sync::atomic::{AtomicU8, Ordering::Relaxed};
use std::time::Instant;

/// The most index bytes blanked a look; more waits for the next ones (a new level's are most of a megabyte). What
/// comes into the view is never put off. Drawing a frame more what isn't seen costs about what writing it does: this
/// only keeps a frame's writes even.
const BLANKED: usize = 256 << 10;

/// Looks a piece is outside the view before it's blanked: one at the view's edge isn't written back and forth
const LAG: u8 = 2;

/// Runs of one surface with no more than this between them (bytes) are written as one, what's between them as it is:
/// each write to a buffer is a copy with a barrier of its own, one after another
const GAP: usize = 8 << 10;

/// How builds lay their meshes (the run's arguments, read())
#[derive(Clone, Copy, PartialEq)]
pub enum Built {
    /// In pieces, those outside the view left out
    Pieces,
    /// --floor-both: in pieces, and plain beside them, for a test to draw either
    Both,
    /// --floor-whole: plain, everything drawn
    Whole,
}

static BUILT: AtomicU8 = AtomicU8::new(0);

/// How this run's builds lay their meshes
pub fn built() -> Built {
    match BUILT.load(Relaxed) {
        1 => Built::Both,
        2 => Built::Whole,
        _ => Built::Pieces,
    }
}

/// The run's arguments read for built(), on the frame's thread (a build's thread can't ask Godot for them): before
/// any build
pub fn read() {
    let args = crate::util::user_args();
    let has = |name: &str| args.iter().any(|a| a == name);
    BUILT.store(if has("--floor-whole") { 2 } else { u8::from(has("--floor-both")) }, Relaxed);
}

/// A level as it's drawn: its mesh's pieces and what's written of them
struct Level {
    pieces: Vec<Piece>,
    /// Each surface's indices with every piece drawn
    indices: Vec<Vec<u8>>,
    /// Whether each piece's own indices are in the renderer's buffer, and the looks in a row it has been outside the
    /// view (LAG + 1 at the most)
    drawn: Vec<bool>,
    outside: Vec<u8>,
    own: Gd<ArrayMesh>,
    plain: Option<Gd<ArrayMesh>>,
}

/// What the looks have done (stats())
#[derive(Default)]
struct Stats {
    looks: u64,
    total_ms: f64,
    most_ms: f64,
    pieces: usize,
    drawn: usize,
    triangles: usize,
    triangles_drawn: usize,
    writes: usize,
    bytes: usize,
    most_bytes: usize,
    /// A test's check (FloorView::check): each eye's own view against what's drawn, a piece at a time: the pieces its
    /// view reached, and those of them blanked, summed (the first eye's, then the others')
    eyes: [(u64, u64); 2],
}

#[derive(Default)]
pub struct FloorView {
    /// Builds uploaded and not yet written: the mesh they came as, and its pieces
    pending: HashMap<i64, (InstanceId, Pieces)>,
    levels: HashMap<i64, Level>,
    /// A test's: the levels drawn plain (set_plain(); only with --floor-both)
    plain: bool,
    /// A test's: no LAG and no BLANKED
    pub at_once: bool,
    pub check: bool,
    looked_at: Option<([[f32; 3]; 3], Instant)>,
    turning: f64,
    /// Whether the host gives the view, and the ticks since it last did (tick())
    looking: bool,
    unlooked: u32,
    stats: Stats,
}

/// The runs of index bytes to write for the pieces that changed (their places in `pieces`, in order): each the first
/// and the last piece of a run, pieces of one surface with GAP or less between them as one
fn runs(pieces: &[Piece], changed: &[usize]) -> Vec<(usize, usize)> {
    let mut runs: Vec<(usize, usize)> = Vec::new();
    for &at in changed {
        let next = &pieces[at];
        if let Some((_, last)) = runs.last_mut() {
            let before = &pieces[*last];
            if before.surface == next.surface && 2 * (next.first - before.first - before.count) as usize <= GAP {
                *last = at;
                continue;
            }
        }
        runs.push((at, at));
    }
    runs
}

/// The index bytes of a surface (`indices`) from its piece `pieces[0]` to its piece `pieces[last]`, those of a piece
/// not drawn all its first corner's
fn laid(indices: &[u8], pieces: &[Piece], drawn: &[bool], out: &mut Vec<u8>) {
    out.clear();
    for (piece, drawn) in pieces.iter().zip(drawn) {
        let own = &indices[2 * piece.first as usize..2 * (piece.first + piece.count) as usize];
        if *drawn {
            out.extend_from_slice(own);
        } else {
            let corner = [own[0], own[1]];
            out.extend(std::iter::repeat_n(corner, piece.count as usize).flatten());
        }
    }
}

impl Level {
    /// The pieces that changed (their places, in order) written as they're now to be
    fn send(&self, changed: &[usize], stats: &mut Stats) {
        let mut bytes = Vec::new();
        for (a, b) in runs(&self.pieces, changed) {
            let first = &self.pieces[a];
            laid(&self.indices[first.surface as usize], &self.pieces[a..=b], &self.drawn[a..=b], &mut bytes);
            RenderingServer::singleton().mesh_surface_update_index_region(
                self.own.get_rid(),
                first.surface as i32,
                2 * first.first as i32,
                &PackedByteArray::from(&bytes[..]),
            );
            stats.writes += 1;
            stats.bytes += bytes.len();
        }
    }

    /// Every piece drawn
    fn restore(&mut self, stats: &mut Stats) {
        let changed: Vec<usize> = (0..self.pieces.len()).filter(|&at| !self.drawn[at]).collect();
        self.drawn.fill(true);
        self.outside.fill(0);
        self.send(&changed, stats);
    }
}

/// Each eye's own view of a level placed there, as planes in the level's units, for a test's check: by the eyes as the
/// host gave them, and none of the choosing's working
fn planes(
    eyes: &[Eye],
    raw: (&Array<Transform3D>, &Array<Projection>),
    placed: Transform3D,
) -> Vec<(usize, [[f64; 4]; 4])> {
    if eyes.is_empty() {
        return Vec::new();
    }
    let axis = |v: Vector3| [v.x as f64, v.y as f64, v.z as f64];
    let columns = [axis(placed.basis.col_a()), axis(placed.basis.col_b()), axis(placed.basis.col_c())];
    (raw.0.iter_shared().zip(raw.1.iter_shared()).enumerate())
        .filter_map(|(i, (eye, lens))| {
            let rows: [[f64; 4]; 4] = std::array::from_fn(|r| lens.cols.map(|c| [c.x, c.y, c.z, c.w][r] as f64));
            let basis = [axis(eye.basis.col_a()), axis(eye.basis.col_b()), axis(eye.basis.col_c())];
            view::eye_planes(axis(eye.origin), basis, rows, columns, axis(placed.origin)).map(|planes| (i, planes))
        })
        .collect()
}

impl FloorView {
    /// A build's pieces, uploaded as its level's mesh `own`, kept till the level is written
    pub fn ready(&mut self, d: i64, own: &Gd<ArrayMesh>, pieces: Pieces) {
        self.pending.insert(d, (own.instance_id(), pieces));
    }

    /// A level's node given the mesh `own` (built_levels.rs's write_level()): every piece of it is drawn till the next
    /// look
    pub fn written(&mut self, d: i64, node: &mut Gd<MeshInstance3D>, own: &Gd<ArrayMesh>) {
        self.levels.remove(&d);
        let Some((_, laid)) = self.pending.remove(&d).filter(|(id, _)| *id == own.instance_id()) else { return };
        // (each surface's first indices written as they are, before it's drawn: the renderer keeps a buffer's writes and
        // reads in order from its first write on)
        for (surface, indices) in laid.indices.iter().enumerate() {
            let first = PackedByteArray::from(&indices[..indices.len().min(8)]);
            RenderingServer::singleton().mesh_surface_update_index_region(own.get_rid(), surface as i32, 0, &first);
        }
        if let (true, Some(plain)) = (self.plain, &laid.whole) {
            node.set_mesh(plain);
        }
        let count = laid.pieces.len();
        self.levels.insert(
            d,
            Level {
                pieces: laid.pieces,
                indices: laid.indices,
                drawn: vec![true; count],
                // (blanked from its first look)
                outside: vec![LAG; count],
                own: own.clone(),
                plain: laid.whole,
            },
        );
    }

    /// A tick of the map's: a host that gave the view and has stopped (a frame went by without it) has everything
    /// drawn again, as the frames have their pieces (Frames::tick())
    pub fn tick(&mut self) {
        if !self.looking {
            return;
        }
        self.unlooked += 1;
        if self.unlooked > 1 {
            self.looking = false;
            self.looked_at = None;
            for level in self.levels.values_mut() {
                level.restore(&mut self.stats);
            }
        }
    }

    /// A test's: the levels drawn plain, or in pieces again (the levels built with --floor-both: the rest stay as they
    /// are)
    pub fn set_plain(&mut self, plain: bool, nodes: &mut BTreeMap<i64, Gd<MeshInstance3D>>) {
        self.plain = plain;
        for (d, level) in &self.levels {
            if let (Some(node), Some(mesh)) = (nodes.get_mut(d), &level.plain) {
                node.set_mesh(if plain { mesh } else { &level.own });
            }
        }
    }

    /// The eyes this frame's picture is drawn from (frames.rs's given(); none: everything is drawn), and how far an
    /// eye may be from where it's said to be: each level's pieces drawn or blanked by whether they reach the view, with
    /// the frames' margins (frames/view.rs's MARGIN, and LEAD of the view's turning). `ready`: the levels with a build
    /// waiting to be written (the rest's pieces are let go). `raw`: the eyes as the host gave them, for a test's check.
    pub fn look(
        &mut self,
        nodes: &BTreeMap<i64, Gd<MeshInstance3D>>,
        ready: impl Fn(i64) -> bool,
        eyes: &[Eye],
        raw: (&Array<Transform3D>, &Array<Projection>),
        slack: f64,
    ) {
        let start = Instant::now();
        (self.looking, self.unlooked) = (true, 0);
        self.pending.retain(|d, _| ready(*d));
        self.levels.retain(|d, _| nodes.contains_key(d));
        let lens = view::lens(eyes);
        let mut margin = view::MARGIN;
        if let Some(lens) = &lens {
            let axes = lens.axes.map(|a| a.map(|x| x as f32));
            let now = Instant::now();
            let turning = match self.looked_at {
                Some((last, at)) => view::turned(&axes, &last) as f64 / now.duration_since(at).as_secs_f64().max(1e-3),
                None => f64::INFINITY,
            };
            margin += (view::LEAD * turning.max(self.turning)).min(view::LEAD_MOST);
            self.turning = turning;
            self.looked_at = Some((axes, now));
        } else {
            self.looked_at = None;
        }
        let mut checking = 0.0;
        let stats = &mut self.stats;
        let written = stats.bytes;
        (stats.pieces, stats.drawn, stats.triangles, stats.triangles_drawn) = (0, 0, 0, 0);
        let (mut left, lag) = if self.at_once { (usize::MAX, 0) } else { (BLANKED, LAG) };
        let mut changed = Vec::new();
        for (d, node) in nodes {
            let Some(level) = self.levels.get_mut(d) else { continue };
            if !node.is_visible() || (self.plain && level.plain.is_some()) {
                continue;
            }
            let placed = node.get_global_transform();
            let sides = lens
                .as_ref()
                .and_then(|lens| view::local(lens, placed, margin, slack))
                .map(|local| Sides::new(local.eye, &local.axes, local.half, local.margin, local.widen));
            changed.clear();
            for (at, piece) in level.pieces.iter().enumerate() {
                if sides.as_ref().is_none_or(|sides| sides.holds(&piece.ball)) {
                    level.outside[at] = 0;
                    if !level.drawn[at] {
                        level.drawn[at] = true;
                        changed.push(at);
                    }
                } else if level.drawn[at] {
                    let bytes = 2 * piece.count as usize;
                    level.outside[at] = (level.outside[at] + 1).min(LAG + 1);
                    if level.outside[at] > lag && left >= bytes {
                        left -= bytes;
                        level.drawn[at] = false;
                        changed.push(at);
                    }
                }
                stats.pieces += 1;
                stats.triangles += piece.count as usize / 3;
                if level.drawn[at] {
                    stats.drawn += 1;
                    stats.triangles_drawn += piece.count as usize / 3;
                }
            }
            level.send(&changed, stats);
            if self.check {
                let since = Instant::now();
                for (i, planes) in planes(eyes, raw, placed) {
                    let sums = &mut stats.eyes[i.min(1)];
                    for (piece, drawn) in level.pieces.iter().zip(&level.drawn) {
                        if view::eye_reaches(&planes, &piece.ball) {
                            sums.0 += 1;
                            sums.1 += u64::from(!drawn);
                        }
                    }
                }
                checking += since.elapsed().as_secs_f64();
            }
        }
        // (a test's check isn't the game's)
        let took = 1000.0 * (start.elapsed().as_secs_f64() - checking);
        stats.most_bytes = stats.most_bytes.max(stats.bytes - written);
        stats.looks += 1;
        stats.total_ms += took;
        stats.most_ms = stats.most_ms.max(took);
    }

    /// For a test or a log: [looks, their ms in all, the most, the pieces of the levels shown, those of them drawn,
    /// their triangles, those drawn, writes since the start, their bytes, the most bytes of one look, then a test's
    /// check of each eye's own view (NaN: not checked): the pieces the first eye's view reached and those of them not
    /// drawn, and the other eyes']
    pub fn stats(&self) -> PackedFloat64Array {
        let s = &self.stats;
        let mut out = vec![s.looks as f64, s.total_ms, s.most_ms];
        out.extend(
            [s.pieces, s.drawn, s.triangles, s.triangles_drawn, s.writes, s.bytes, s.most_bytes].map(|x| x as f64),
        );
        let eyes = s.eyes.iter().flat_map(|(reached, missed)| [*reached, *missed]);
        out.extend(eyes.map(|x| if self.check { x as f64 } else { f64::NAN }));
        PackedFloat64Array::from(&out[..])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn piece(surface: u32, first: u32, count: u32) -> Piece {
        Piece { surface, first, count, ball: [0.0; 4] }
    }

    #[test]
    fn pieces_near_each_other_are_written_as_one_run() {
        let gap = (GAP / 2) as u32;
        let pieces = [
            piece(0, 0, 3),
            piece(0, 3, gap),
            piece(0, 3 + gap, 3),
            piece(0, 6 + gap, gap + 1),
            piece(0, 7 + 2 * gap, 3),
            piece(1, 0, 3),
        ];
        assert_eq!(runs(&pieces, &[]), []);
        // (over a gap of GAP bytes, not over one of a byte's index more, and never from surface to surface)
        assert_eq!(runs(&pieces, &[0, 2]), [(0, 2)]);
        assert_eq!(runs(&pieces, &[0, 2, 4, 5]), [(0, 2), (4, 4), (5, 5)]);
    }

    #[test]
    fn a_blanked_piece_is_one_corner_over_and_over() {
        let indices: Vec<u8> = (0..12u16).flat_map(|i| (i + 300).to_le_bytes()).collect();
        let pieces = [piece(0, 3, 3), piece(0, 6, 3), piece(0, 9, 3)];
        let mut out = Vec::new();
        laid(&indices, &pieces, &[true, false, true], &mut out);
        let read: Vec<u16> = out.chunks(2).map(|c| u16::from_le_bytes([c[0], c[1]]) - 300).collect();
        assert_eq!(read, [3, 4, 5, 6, 6, 6, 9, 10, 11]);
        laid(&indices, &pieces, &[true; 3], &mut out);
        assert_eq!(out, indices[6..]);
    }
}
