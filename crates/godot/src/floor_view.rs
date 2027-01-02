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
//! A level built again comes in the same way, so that no frame changes much at once (31 December 2026): its new mesh is
//! uploaded with every piece blank (mesh_data.rs's Upload::blank()) and comes in HANDED_OVER looks, a share of its
//! pieces each, over its build before, which then goes as it came. The two lie in one place in one color, and the
//! stencil draws a pixel of a level once, whichever has it. Swapped in one frame, a level whose old build was cut for a
//! drone far higher changed 1 to 2% of the picture at once: the pops at the start of the triangles monkey's slow dive,
//! which no order of its builds took away. A build younger than OUTDATED is swapped at once still: it doesn't show, and
//! the indices written are what this costs, some 0.1 MB a frame in that dive's first two seconds.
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
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering::Relaxed};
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

/// Looks a level built again comes in over, and as many more its build before goes over. Not flown in the headset yet;
/// 8 do no better in the cloud's dives, 4 leave a pop now and then
const HANDED_OVER: u32 = 6;

/// How many times the drone's height has halved since a build was made for it, for the next one to come in so. The
/// picture's change in the frame of a swap (the cloud's slow dives, at the headset's speed): 0.4% on average for a
/// build younger than that or made to last, 0.5 to 1.4% and up to 1.8 for the older ones
const OUTDATED: f64 = 2.0;

/// Pieces beside each other that come in together: a write of theirs is one run, and what lies between two such runs is
/// too much to be written again with them (GAP). One by one it's 1.7 times the bytes
const TOGETHER: usize = 4;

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

/// --levels-at-once: a level built again swapped for its build before in one frame, to measure against
static AT_ONCE: AtomicBool = AtomicBool::new(false);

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
    AT_ONCE.store(has("--levels-at-once"), Relaxed);
}

/// A level as it's drawn: its mesh's pieces and what's written of them
struct Level {
    pieces: Vec<Piece>,
    /// Each surface's indices with every piece drawn, and how many bytes one is
    indices: Vec<(Vec<u8>, usize)>,
    /// Whether each piece's own indices are in the renderer's buffer, and the looks in a row it has been outside the
    /// view (LAG + 1 at the most)
    drawn: Vec<bool>,
    outside: Vec<u8>,
    own: Gd<ArrayMesh>,
    plain: Option<Gd<ArrayMesh>>,
}

/// Where a level's drawn: its middle (map units) and how many of them its mesh's unit is
type Place = ([f64; 3], f64);

/// A level's build before, still drawn as the new one comes in
struct Going {
    /// Its mesh, a child of the level's own node: hidden, placed and drawn with it
    node: Gd<MeshInstance3D>,
    level: Level,
    /// Where it was drawn, till the new one is placed and it by that
    place: Option<Place>,
    looks: u32,
}

/// Whether piece `at` of a level's `count` has had its turn once a `share` of them has: TOGETHER beside each other have
/// theirs at once (one by one in a small level, or it would come in two or three steps), and the next ones far apart
/// from them (the golden ratio's steps)
fn had_turn(at: usize, count: usize, share: f64) -> bool {
    let together = if count < 10 * TOGETHER * HANDED_OVER as usize { 1 } else { TOGETHER };
    ((at / together) as f64 * 0.618_033_988_749_894_9).fract() < share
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
    /// The builds before of those just built again, and where each level was last placed (placed())
    going: HashMap<i64, Going>,
    places: HashMap<i64, Place>,
    /// A test's: the levels drawn plain (set_plain(); only with --floor-both)
    plain: bool,
    /// A test's: no LAG and no BLANKED
    pub at_once: bool,
    pub check: bool,
    turning: view::Turning,
    /// Whether the host gives the view, and the ticks since it last did (tick())
    looking: bool,
    unlooked: u32,
    stats: Stats,
}

/// The runs of index bytes to write for the pieces that changed (their places in `pieces`, in order), an index `wide`
/// bytes: each the first and the last piece of a run, pieces of one surface with GAP or less between them as one
fn runs(pieces: &[Piece], changed: &[usize], wide: usize, gap: usize) -> Vec<(usize, usize)> {
    let mut runs: Vec<(usize, usize)> = Vec::new();
    for &at in changed {
        let next = &pieces[at];
        if let Some((_, last)) = runs.last_mut() {
            let before = &pieces[*last];
            // (of another surface, it starts over)
            let between = || (next.first - before.first - before.count) as usize;
            if before.surface == next.surface && wide * between() <= gap {
                *last = at;
                continue;
            }
        }
        runs.push((at, at));
    }
    runs
}

/// The index bytes of a surface (`indices`, each `wide` bytes) from its piece `pieces[0]` to its piece `pieces[last]`,
/// those of a piece not drawn all its first corner's
fn laid(indices: &[u8], pieces: &[Piece], drawn: &[bool], wide: usize, out: &mut Vec<u8>) {
    out.clear();
    for (piece, drawn) in pieces.iter().zip(drawn) {
        let own = &indices[wide * piece.first as usize..wide * (piece.first + piece.count) as usize];
        if *drawn {
            out.extend_from_slice(own);
        } else {
            (0..piece.count).for_each(|_| out.extend_from_slice(&own[..wide]));
        }
    }
}

/// A mesh's pieces that changed (their places, in order) written as they're now to be: `indices` each surface's with
/// every piece drawn, an index so many bytes. How many writes that was, and their bytes
pub(crate) fn send(
    mesh: Rid,
    pieces: &[Piece],
    drawn: &[bool],
    indices: &[(Vec<u8>, usize)],
    changed: &[usize],
    gap: usize,
) -> (usize, usize) {
    let (mut bytes, mut writes, mut all) = (Vec::new(), 0, 0);
    // (each surface's by itself: the two may have indices of unlike widths)
    for changed in changed.chunk_by(|&a, &b| pieces[a].surface == pieces[b].surface) {
        let surface = pieces[changed[0]].surface;
        let (own, wide) = &indices[surface as usize];
        for (a, b) in runs(pieces, changed, *wide, gap) {
            laid(own, &pieces[a..=b], &drawn[a..=b], *wide, &mut bytes);
            RenderingServer::singleton().mesh_surface_update_index_region(
                mesh,
                surface as i32,
                (wide * pieces[a].first as usize) as i32,
                &PackedByteArray::from(&bytes[..]),
            );
            writes += 1;
            all += bytes.len();
        }
    }
    (writes, all)
}

impl Level {
    /// The pieces that changed (their places, in order) written as they're now to be
    fn send(&self, changed: &[usize], stats: &mut Stats) {
        let (writes, bytes) = send(self.own.get_rid(), &self.pieces, &self.drawn, &self.indices, changed, GAP);
        stats.writes += writes;
        stats.bytes += bytes;
    }

    /// A look: each piece drawn while it's `wanted` and reaches the view (no `sides`: every piece does), and blanked
    /// once it's not wanted, or has been outside the view for more than `lag` looks with `left` bytes to blank it
    fn look(
        &mut self,
        sides: Option<&Sides>,
        wanted: impl Fn(usize, usize) -> bool,
        lag: u8,
        left: &mut usize,
        stats: &mut Stats,
    ) {
        let mut changed = Vec::new();
        for (at, piece) in self.pieces.iter().enumerate() {
            let bytes = 2 * piece.count as usize;
            if !wanted(at, self.pieces.len()) {
                if self.drawn[at] {
                    self.drawn[at] = false;
                    changed.push(at);
                }
            } else if sides.is_none_or(|sides| sides.holds(&piece.ball)) {
                self.outside[at] = 0;
                if !self.drawn[at] {
                    self.drawn[at] = true;
                    changed.push(at);
                }
            } else if self.drawn[at] {
                self.outside[at] = (self.outside[at] + 1).min(LAG + 1);
                if self.outside[at] > lag && *left >= bytes {
                    *left -= bytes;
                    self.drawn[at] = false;
                    changed.push(at);
                }
            }
            stats.pieces += 1;
            stats.triangles += piece.count as usize / 3;
            if self.drawn[at] {
                stats.drawn += 1;
                stats.triangles_drawn += piece.count as usize / 3;
            }
        }
        self.send(&changed, stats);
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

    /// Whether a build of the level drawn by `node` is to be uploaded blank, to come in over the one there now, made
    /// when the drone was 2^halved times higher
    pub fn hands_over(&self, node: Option<&Gd<MeshInstance3D>>, halved: Option<f64>) -> bool {
        self.looking
            && built() == Built::Pieces
            && !AT_ONCE.load(Relaxed)
            && halved.is_some_and(|halved| halved >= OUTDATED)
            && node.is_some_and(|node| node.is_visible())
    }

    /// A level's node given the mesh `own` (built_levels.rs's write_level()): every piece of it is drawn till the next
    /// look, or none of one uploaded blank, its build before still there
    pub fn written(&mut self, d: i64, node: &mut Gd<MeshInstance3D>, own: &Gd<ArrayMesh>) {
        let (before, place) = (self.levels.remove(&d), self.places.remove(&d));
        self.let_go(d);
        let Some((_, laid)) = self.pending.remove(&d).filter(|(id, _)| *id == own.instance_id()) else { return };
        // (each surface's first indices written as they are, before it's drawn: the renderer keeps a buffer's writes and
        // reads in order from its first write on)
        for (surface, indices) in laid.indices.iter().enumerate() {
            let first = indices.len().min(8);
            let first = if laid.blank { PackedByteArray::from(vec![0; first]) } else { indices[..first].into() };
            RenderingServer::singleton().mesh_surface_update_index_region(own.get_rid(), surface as i32, 0, &first);
        }
        if let (true, Some(plain)) = (self.plain, &laid.whole) {
            node.set_mesh(plain);
        }
        let count = laid.pieces.len();
        let mut level = Level {
            pieces: laid.pieces,
            indices: laid.indices.into_iter().map(|own| (own, 2)).collect(),
            drawn: vec![!laid.blank; count],
            // (blanked from its first look)
            outside: vec![LAG; count],
            own: own.clone(),
            plain: laid.whole,
        };
        if laid.blank && !self.looking {
            level.restore(&mut self.stats);
        } else if laid.blank
            && let (Some(before), Some(place)) = (before, place)
        {
            let mut old = MeshInstance3D::new_alloc();
            old.set_mesh(&before.own);
            if let Some(material) = node.get_material_override() {
                old.set_material_override(&material);
            }
            old.set_visible(false);
            node.add_child(&old);
            self.going.insert(d, Going { node: old, level: before, place: Some(place), looks: 0 });
        }
        self.levels.insert(d, level);
    }

    /// Level d's build before no longer drawn
    fn let_go(&mut self, d: i64) {
        // (its node may have gone with the level's own)
        if let Some(mut going) = self.going.remove(&d)
            && going.node.is_instance_valid()
        {
            going.node.queue_free();
        }
    }

    /// Level d's node placed for this frame, its middle there (map units) at that scale: its build before put where it
    /// was, by the new one
    pub fn placed(&mut self, d: i64, center: [f64; 3], scale: f64) {
        self.places.insert(d, (center, scale));
        if let Some(going) = self.going.get_mut(&d)
            && let Some((was, size)) = going.place.take()
        {
            let at = std::array::from_fn(|a| ((was[a] - center[a]) / scale) as f32);
            let size = (size / scale) as f32;
            if crate::placeable(&[at[0], at[1], at[2], size]) {
                going.node.set_position(Vector3::from_array(at));
                going.node.set_scale(Vector3::splat(size));
                going.node.set_visible(true);
            } else {
                self.let_go(d);
            }
        }
    }

    /// How many map units level d's mesh's unit is where it was last placed, in the world as it is now
    pub fn scale_of(&self, d: i64) -> Option<f64> {
        self.places.get(&d).map(|place| place.1)
    }

    /// Whether no level is coming in over its build before
    pub fn settled(&self) -> bool {
        self.going.is_empty()
    }

    /// The map's world changed for another (a loop, a recenter): where the one before is in it, and how many times
    /// bigger its units are (None: not known)
    pub fn moved(&mut self, placing: Option<Place>) {
        let Some((offset, scale)) = placing else { return self.places.clear() };
        for (center, size) in self.places.values_mut() {
            *center = std::array::from_fn(|a| offset[a] + scale * center[a]);
            *size *= scale;
        }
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
            self.turning = view::Turning::default();
            for d in self.going.keys().copied().collect::<Vec<_>>() {
                self.let_go(d);
            }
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
        self.places.retain(|d, _| nodes.contains_key(d));
        for going in self.going.values_mut() {
            going.looks += 1;
        }
        let over = |d: &i64, looks| looks >= 2 * HANDED_OVER || !nodes.get(d).is_some_and(|node| node.is_visible());
        let gone: Vec<i64> = self.going.iter().filter(|(d, going)| over(d, going.looks)).map(|(d, _)| *d).collect();
        for d in gone {
            self.let_go(d);
        }
        let lens = view::lens(eyes);
        let margin = self.turning.margin(lens.as_ref());
        let mut checking = 0.0;
        let stats = &mut self.stats;
        let written = stats.bytes;
        (stats.pieces, stats.drawn, stats.triangles, stats.triangles_drawn) = (0, 0, 0, 0);
        let (mut left, lag) = if self.at_once { (usize::MAX, 0) } else { (BLANKED, LAG) };
        for (d, node) in nodes {
            let Some(level) = self.levels.get_mut(d) else { continue };
            if !node.is_visible() || (self.plain && level.plain.is_some()) {
                continue;
            }
            let placed = node.get_global_transform();
            let sides = |placed: Transform3D| {
                lens.as_ref()
                    .and_then(|lens| view::local(lens, placed, margin, slack))
                    .map(|local| Sides::new(local.eye, &local.axes, local.half, local.margin, local.widen))
            };
            let mut came = 1.0;
            if let Some(Going { node, level, looks, .. }) = self.going.get_mut(d) {
                came = *looks as f64 / HANDED_OVER as f64;
                let old = sides(node.get_global_transform());
                level.look(old.as_ref(), |at, count| !had_turn(at, count, came - 1.0), lag, &mut left, stats);
            }
            level.look(sides(placed).as_ref(), |at, count| had_turn(at, count, came), lag, &mut left, stats);
            if self.check {
                let since = Instant::now();
                for (i, planes) in planes(eyes, raw, placed) {
                    let sums = &mut stats.eyes[i.min(1)];
                    for (at, (piece, drawn)) in level.pieces.iter().zip(&level.drawn).enumerate() {
                        if had_turn(at, level.pieces.len(), came) && view::eye_reaches(&planes, &piece.ball) {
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
        assert_eq!(runs(&pieces, &[], 2, GAP), []);
        // (over a gap of GAP bytes, not over one of a byte's index more, and never from surface to surface)
        assert_eq!(runs(&pieces, &[0, 2], 2, GAP), [(0, 2)]);
        assert_eq!(runs(&pieces, &[0, 2, 4, 5], 2, GAP), [(0, 2), (4, 4), (5, 5)]);
    }

    #[test]
    fn a_level_built_again_comes_in_evenly() {
        // (as many pieces as a big level's: a share of them each look, those that come together apart from the next, all
        // in the end)
        let count = 1000 * TOGETHER;
        let turns = |look: u32| {
            (0..count).filter(|&at| had_turn(at, count, look as f64 / HANDED_OVER as f64)).collect::<Vec<usize>>()
        };
        assert!(turns(0).is_empty());
        for look in 1..=HANDED_OVER {
            let (before, now) = (turns(look - 1), turns(look));
            let came: Vec<usize> = now.iter().copied().filter(|at| !before.contains(at)).collect();
            assert!(before.iter().all(|at| now.contains(at)));
            assert!(came.len().abs_diff(count / HANDED_OVER as usize) <= 3 * TOGETHER, "look {look}: {}", came.len());
            assert!(
                came.chunks(TOGETHER).all(|run| run[0] % TOGETHER == 0 && run.windows(2).all(|p| p[1] == p[0] + 1))
            );
            assert!(came.chunks(TOGETHER).map(|run| run[0]).is_sorted_by(|a, b| b - a > TOGETHER));
        }
        assert_eq!(turns(HANDED_OVER).len(), count);
        assert_eq!(turns(HANDED_OVER + 3).len(), count);
        // (and a small one a piece or a few at a time)
        let small = |look: u32| (0..12).filter(|&at| had_turn(at, 12, look as f64 / HANDED_OVER as f64)).count();
        assert!((1..=HANDED_OVER).all(|look| (1..=3).contains(&(small(look) - small(look - 1)))));
        assert_eq!(small(HANDED_OVER), 12);
    }

    #[test]
    fn a_blanked_piece_is_one_corner_over_and_over() {
        let indices: Vec<u8> = (0..12u16).flat_map(|i| (i + 300).to_le_bytes()).collect();
        let pieces = [piece(0, 3, 3), piece(0, 6, 3), piece(0, 9, 3)];
        let mut out = Vec::new();
        laid(&indices, &pieces, &[true, false, true], 2, &mut out);
        let read: Vec<u16> = out.chunks(2).map(|c| u16::from_le_bytes([c[0], c[1]]) - 300).collect();
        assert_eq!(read, [3, 4, 5, 6, 6, 6, 9, 10, 11]);
        laid(&indices, &pieces, &[true; 3], 2, &mut out);
        assert_eq!(out, indices[6..]);
    }
}
