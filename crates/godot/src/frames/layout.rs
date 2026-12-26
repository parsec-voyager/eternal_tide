//! The frames' level objects and their lay-out (out of frames.rs: the code review's split of 16 December 2026, moved
//! as they were): the bins (each kind's levels of detail in chunks), a level's slot (its node and MultiMeshes), what a
//! level's pieces' levels of detail are chosen by (Choice, roam(), choice()), and its instances laid out and written.

use super::*;

/// A level object's MultiMeshes (Slot.chunks): its posts' levels of detail, then its beams', each in grid() x grid()
/// chunks; a kind has as many levels of detail as the most any level color's solid of it has (details()), none for
/// a kind the map hasn't. And whether any of a kind's solids is open (FramesMap.open): always drawn from both sides
/// then (inside.rs)
#[derive(Clone, Copy)]
pub(super) struct Bins {
    pub(super) details: [usize; 2],
    pub(super) grid: usize,
    pub(super) open: [bool; 2],
}

impl Bins {
    pub(super) fn len(&self) -> usize {
        (self.details[0] + self.details[1]) * self.grid * self.grid
    }

    /// The bin of a kind's level of detail's chunk
    pub(super) fn at(&self, kind: usize, detail: usize, chunk: usize) -> usize {
        (kind * self.details[0] + detail) * self.grid * self.grid + chunk
    }

    /// A bin's kind and level of detail
    pub(super) fn of(&self, bin: usize) -> (usize, usize) {
        let detail = bin / (self.grid * self.grid);
        if detail < self.details[0] { (0, detail) } else { (1, detail - self.details[0]) }
    }
}

/// What a level's pieces' levels of detail are chosen by (instances()): each kind's levels of detail's errors (its
/// level color's solid's, the full one's 0 first) and whether it has each of them uncut too, after them (straight: a
/// map's beams that bend), how far a piece's corners reach from where its distance is measured
/// (its sizes), the angle an error may fill (radians, 0: every piece in full), how far from the point the level is
/// built round the camera may come before the level is built again (roam(): its cells), and how low over the surface
/// the eye may come before it's laid out again (its cells: half the drone's height at the lay-out); and each kind's
/// solid's bounds and its levels of detail's meshes' boxes, for what's worked out of its instances (Laid)
#[derive(Clone)]
pub(super) struct Choice {
    pub(super) errors: [Vec<f64>; 2],
    pub(super) straight: [bool; 2],
    pub(super) bounds: [Option<Bound>; 2],
    pub(super) boxes: [Vec<Aabb>; 2],
    pub(super) reach: [f64; 2],
    pub(super) limit: f64,
    pub(super) roam: f64,
    pub(super) eye: f64,
    pub(super) bins: Bins,
}

/// The angle (radians) a bent beam may be off on the screen and be drawn straight, half a pixel of a headset's eye,
/// and the nearest an eye is taken to come to one (its own lengths): a bend under a four-thousandth of its length is
/// drawn straight wherever the drone is
pub(super) const STRAIGHT: f64 = 0.5 / PIXELS_A_RADIAN;
pub(super) const STRAIGHT_NEAR: f64 = 0.5;

/// The most level objects the frames make (the map's "count" at first, more as more levels are wanted at once)
pub(super) const SLOTS_MOST: usize = 64;

/// A level object under parent: its node, hidden, and a MultiMesh for each of the bins, with the pieces' material: the
/// one without the faces turned away or, for an open kind's, the one with them (inside.rs)
pub(super) fn new_slot(parent: &mut Gd<Node3D>, bins: Bins, materials: [&Gd<ShaderMaterial>; 2]) -> Slot {
    let mut node = Node3D::new_alloc();
    node.set_visible(false);
    parent.add_child(&node);
    let chunks = (0..bins.len())
        .map(|b| {
            let mut chunk = MultiMeshInstance3D::new_alloc();
            chunk.set_visible(false);
            let mut multimesh = MultiMesh::new_gd();
            multimesh.set_transform_format(TransformFormat::TRANSFORM_3D);
            // (each instance's bend to follow the floor: instances(), the shader's INSTANCE_CUSTOM)
            multimesh.set_use_custom_data(true);
            chunk.set_multimesh(&multimesh);
            chunk.set_material_override(materials[bins.open[bins.of(b).0] as usize]);
            node.add_child(&chunk);
            chunk
        })
        .collect();
    let bins = bins.len();
    Slot {
        level: None,
        early: None,
        node,
        chunks,
        counts: vec![0; bins],
        capacity: vec![0; bins],
        written: vec![Vec::new(); bins],
        seen: Seen::new(bins),
        open: false,
        open_for: 0,
        limit: 0.0,
        eye: f64::NAN,
        built: None,
        failed: None,
        solids: 0,
        laid: None,
        laid_off: 0.0,
        edge: 0.0,
        rim: None,
    }
}

/// A level object (the add-on's pool of them, "count"): the level it holds, its posts' and beams' instances, its build
/// and how its instances were laid out
pub(super) struct Slot {
    pub(super) level: Option<i64>,
    /// When its level was last among a dive's early ones (frames::held(): kept that much longer)
    pub(super) early: Option<std::time::Instant>,
    /// The level's node (its transform: where it is about the camera), and under it its instances: a MultiMesh for
    /// each of its bins (Bins: each kind's levels of detail, in grid() x grid() chunks of the level round the point it
    /// was built round)
    pub(super) node: Gd<Node3D>,
    pub(super) chunks: Vec<Gd<MultiMeshInstance3D>>,
    /// The pieces written in each bin (write()), and how many its MultiMesh holds (view::room(): some more than it was
    /// last sent, as setting the count makes its buffers anew)
    pub(super) counts: Vec<usize>,
    pub(super) capacity: Vec<usize>,
    /// Each bin's instances as last written, for the view's choosing among them (send())
    pub(super) written: Vec<Vec<f32>>,
    /// What its chunks draw of that: the pieces in the view (view.rs)
    pub(super) seen: Seen,
    /// Whether its closed pieces are drawn from both sides too, an eye inside one, and for how many looks yet (inside.rs)
    pub(super) open: bool,
    pub(super) open_for: u32,
    /// The angle the instances were laid out for (Choice.limit): laid out again when it's changed
    pub(super) limit: f64,
    /// The eye's least height over the surface they were laid out for (Choice.eye, cells; NaN: none): laid out again
    /// when the drone comes lower, or climbs past four times it (its pieces may be plainer then)
    pub(super) eye: f64,
    /// Its level color's posts' solid among the meshes (its beams' next)
    pub(super) solids: usize,
    /// The point its pieces' levels of detail were last chosen about, if not the one built round (a level kept
    /// whole, laid out again as the drone moves: its own units), and how far the drone's foot is from it (cells)
    pub(super) laid: Option<V3>,
    pub(super) laid_off: f64,
    /// How far from the point below the drone its pieces are drawn (cells: ahead::rim()), and the same as the view goes
    /// by it (one built out ahead: View Reach; None: whole)
    pub(super) edge: f64,
    pub(super) rim: Option<view::Rim>,
    pub(super) built: Option<Built>,
    /// The world (text) its last build failed in: not asked again there
    pub(super) failed: Option<String>,
}

/// A slot's level let go: its instances emptied and hidden
pub(super) fn clear(slot: &mut Slot) {
    slot.level = None;
    slot.early = None;
    slot.built = None;
    slot.failed = None;
    (slot.edge, slot.rim) = (0.0, None);
    for ((chunk, count), capacity) in slot.chunks.iter_mut().zip(&mut slot.counts).zip(&mut slot.capacity) {
        if let Some(mut multimesh) = chunk.get_multimesh() {
            multimesh.set_instance_count(0);
        }
        chunk.set_visible(false);
        (*count, *capacity) = (0, 0);
    }
    slot.written.fill(Vec::new());
    slot.seen.clear();
    slot.node.set_visible(false);
}

/// How far from the point a level is built round the drone's foot may come before frames::due() builds the level
/// again, in its cells: its step (moved past "margin"), and on a worker's build, led along the flight, its lead more:
/// the drone stays within the step of the point a lead behind the center (due()'s moved is the point a lead ahead of it),
/// and a lead is "led" at most. (A build that lands later than it's due lets the drone a little further: on the frame's
/// thread, a tick or two behind others.) One built out ahead (View Reach): as far as it's led, or its step past that.
pub(super) fn roam(margin: f64, worker: bool, ahead: Option<&ahead::Ahead>) -> f64 {
    match ahead.map(|ahead| ahead.rolled) {
        Some(due::Rolled { lead, step }) => lead.max(step - lead),
        None => margin + if worker { margin } else { 0.0 },
    }
}

/// What a level's pieces' levels of detail are chosen by (instances()): its level color's solids' errors (meshes:
/// each solid's levels of detail), each kind's reach, the angle an error may fill and how far the drone may roam
/// (cells)
pub(super) fn choice(
    (meshes, bounds): (&[Vec<Detail>], &[Bound]),
    bins: Bins,
    map: &FramesMap,
    level: i64,
    limit: f64,
    roam: f64,
    eye: f64,
) -> Choice {
    let solids = map.phase(level) * 2;
    let details = [0, 1].map(|kind| meshes.get(solids + kind).map_or(&[][..], |d| &d[..]));
    Choice {
        errors: details.map(|d| d.iter().filter(|d| !d.straight).map(|d| d.error).collect()),
        straight: details.map(|d| d.iter().any(|d| d.straight)),
        bounds: [0, 1].map(|kind| bounds.get(solids + kind).copied()),
        boxes: details.map(|d| d.iter().map(|d| d.mesh.get_aabb()).collect()),
        reach: map.reaches,
        limit,
        roam,
        eye,
        bins,
    }
}

/// A bin's instances laid out: their floats, and what's worked out of them one by one, on the level builder's thread
/// with them (a level built ahead (View Reach) is thousands: some 70 ns each, five times that on a headset): their
/// balls (view.rs), and the box they're all in, in the bin's level of detail's mesh (whole_box())
#[derive(Clone, Default)]
pub(super) struct Laid {
    pub(super) floats: Vec<f32>,
    pub(super) balls: view::Balls,
    pub(super) whole: Aabb,
}

/// A level's pieces laid out: its instances (instances()) with what write() needs of them
pub(super) fn lay(pieces: &Pieces, choice: &Choice, about: Option<V3>) -> Vec<Laid> {
    let lay = |(b, floats): (usize, Vec<f32>)| {
        let (kind, detail) = choice.bins.of(b);
        let balls = view::Balls::new(&floats, choice.bounds[kind].as_ref());
        let mesh = choice.boxes[kind].get(detail).copied().unwrap_or_default();
        let whole = if floats.is_empty() { Aabb::default() } else { view::whole_box(&floats, mesh) };
        Laid { floats, balls, whole }
    };
    instances(pieces, choice, about).into_iter().enumerate().map(lay).collect()
}

/// A level's pieces as its slot's instances: its posts' and its beams', each its place and its frame times its size, in
/// the level's own units, a 3 x 4 transform each. Each kind in grid() x grid() chunks across the surface round the
/// point built round (along two ways square to its up): one, unless a test asks for more. And each piece in the
/// coarsest of its solid's levels of detail whose error stays under the choice's limit from wherever the camera is
/// until the level is built again: the error times the piece's size, over how far the piece is from the point built
/// round less how far the drone may roam from it and the piece's own reach. Chosen once a build, for its pieces one by
/// one: chosen a chunk at a time each tick, the chunk the drone is in, most of what's on screen, never changed. Made on
/// the level builder's thread for a smooth map (a level is tens of thousands of pieces: worked out on the frame's
/// thread, a few ms of it).
///
/// about: the point the levels of detail are chosen about, if not the one built round (the level's own units): a
/// level kept whole is never built again, so its pieces are laid out again about the drone as it moves
/// (Frames::tick(): chosen once, about where the drone was when the map loaded, a whole level's arches stood in
/// their plainest solids wherever else the drone flew up to them: the user's screenshot, 7 December 2026).
///
/// And a beam whose bend shows nowhere the drone may be (STRAIGHT) is one of the solid's that aren't cut for it, 12
/// triangles for 20: deep down every level's, and higher up those further off.
pub(super) fn instances(pieces: &Pieces, choice: &Choice, about: Option<V3>) -> Vec<Vec<f32>> {
    let (from, up) = (pieces.center.0, pieces.center.1);
    let near = about.unwrap_or(from);
    let helper = if up[0].abs() < 0.9 { [1.0, 0.0, 0.0] } else { [0.0, 1.0, 0.0] };
    let cross = |a: V3, b: V3| [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
    let unit = |a: V3| {
        let l = (a[0] * a[0] + a[1] * a[1] + a[2] * a[2]).sqrt().max(1e-300);
        a.map(|x| x / l)
    };
    let across = unit(cross(up, helper));
    let along = cross(up, across);
    let dot = |a: V3, b: V3| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
    let plan: Vec<(f64, f64)> = pieces
        .places
        .iter()
        .map(|p| {
            let d = [p[0] - from[0], p[1] - from[1], p[2] - from[2]];
            (dot(d, across), dot(d, along))
        })
        .collect();
    let extent = plan.iter().map(|(u, v)| u.abs().max(v.abs())).fold(1e-300, f64::max);
    let (bins, grid) = (choice.bins, choice.bins.grid);
    let bin = |x: f64| (((x / extent + 1.0) * grid as f64 / 2.0).floor() as i64).clamp(0, grid as i64 - 1) as usize;
    let (roam, eye) = (choice.roam * pieces.center.2, choice.eye * pieces.center.2);
    let mut buffers: Vec<Vec<f32>> = vec![Vec::new(); bins.len()];
    for (n, &kind) in pieces.kinds.iter().enumerate() {
        let (f, s, p, kind) = (pieces.frames[n], pieces.sizes[n], pieces.places[n], kind as usize);
        let bend = pieces.bends.get(n).copied().unwrap_or(0.0);
        let mut detail = 0;
        if choice.limit > 0.0 || choice.straight[kind] {
            let d = pieces.distance_points.get(n).unwrap_or(&p);
            // (along the surface past where the drone may roam, and up to the eye's least height, each less the
            // piece's own reach toward it: a level's pieces seen from the drone's height, its finest some 32 of its
            // cells up, all its pieces far; along the surface only, Plainer Far Frames drew none plainer in the
            // headset, its levels 9.8 cells round a roam of 6: 16 December 2026)
            let reach = choice.reach[kind] * s;
            let along =
                ((d[0] - near[0]).powi(2) + (d[1] - near[1]).powi(2) + (d[2] - near[2]).powi(2)).sqrt() - roam - reach;
            // (with every piece in full nothing is laid out again as the eye comes lower: along the surface only)
            let up = if eye.is_finite() && choice.limit > 0.0 { eye - reach } else { 0.0 };
            let away = if up > 0.0 { (along.max(0.0).powi(2) + up * up).sqrt() } else { along };
            let errors = &choice.errors[kind];
            if choice.limit > 0.0 {
                // (the full solid's error is 0: in full wherever the camera may come nearer than that)
                detail = errors.iter().rposition(|&error| error * s <= choice.limit * away).unwrap_or(0);
            }
            if choice.straight[kind] && bend.abs() * s <= STRAIGHT * away.max(STRAIGHT_NEAR * s) {
                detail += errors.len();
            }
        }
        let buffer = &mut buffers[bins.at(kind, detail, bin(plan[n].0) * grid + bin(plan[n].1))];
        // A 3 x 4 transform row by row: the frame's row times the size, then the place's coordinate; then its custom
        // data, its bend to follow the floor (the shader's) and its number among the level's pieces (0 to 1: solids.rs's
        // PIECE_NUMBER)
        for r in 0..3 {
            buffer.extend([(f[3 * r] * s) as f32, (f[3 * r + 1] * s) as f32, (f[3 * r + 2] * s) as f32, p[r] as f32]);
        }
        let number = (0.618034 * n as f64).fract() as f32;
        buffer.extend([bend as f32, number, 0.0, 0.0]);
    }
    buffers
}

/// A level's instances (lay()) written into its slot, each bin's in its kind's level of detail's mesh, an empty
/// one hidden (a MultiMesh of no instances with a mesh is still drawn, an object and a draw call each: with the levels
/// of detail on, a plane's empty bins were some 30 more); solids the level color's posts' among meshes (its beams'
/// next), limit the angle they were laid out for; under the solids' parts under the ground, from under the surface
pub(super) fn write(
    slot: &mut Slot,
    meshes: &[Vec<Detail>],
    bins: Bins,
    laid: Vec<Laid>,
    solids: usize,
    limit: f64,
    eye: f64,
    under: Option<&[Option<Gd<ArrayMesh>>]>,
    wait: bool,
) {
    slot.solids = solids;
    slot.limit = limit;
    slot.eye = eye;
    // (laid out about the point built round, unless the caller says otherwise after)
    slot.laid = None;
    slot.laid_off = 0.0;
    for (b, Laid { floats, balls, whole }) in laid.into_iter().enumerate().take(slot.chunks.len()) {
        let chunk = &mut slot.chunks[b];
        let count = floats.len() / INSTANCE_FLOATS;
        if count == 0 && slot.counts[b] == 0 {
            continue;
        }
        slot.counts[b] = count;
        let mut shown = count > 0;
        let Some(mut multimesh) = chunk.get_multimesh() else { continue };
        let (kind, detail) = bins.of(b);
        let solid = meshes.get(solids + kind).and_then(|d| d.get(detail)).filter(|_| count > 0);
        // (from under the surface: the solid's part under its ground, if it has one, in every level of detail's place)
        let mesh = solid.map(|solid| match under.map(|list| list.get(solids + kind).and_then(|m| m.as_ref())) {
            None => &solid.mesh,
            Some(Some(mesh)) => mesh,
            Some(None) => {
                shown = false;
                &solid.mesh
            }
        });
        // (a mesh set where there are instances reads them back from the GPU: emptied first; a big one emptied when
        // none are left, a small one kept for the next write)
        let had = multimesh.get_mesh().map(|m| m.instance_id());
        let Some(mesh) = mesh else {
            if slot.capacity[b] > 64 {
                multimesh.set_instance_count(0);
                slot.capacity[b] = 0;
            } else {
                multimesh.set_visible_instance_count(0);
            }
            slot.written[b] = Vec::new();
            slot.seen.wrote(b, view::Balls::default(), false);
            slot.seen.shown[b] = false;
            chunk.set_visible(false);
            continue;
        };
        if had != Some(mesh.instance_id()) {
            multimesh.set_instance_count(0);
            multimesh.set_mesh(mesh);
            slot.capacity[b] = 0;
        }
        // Its box said as Godot would work it out from everything written (with spare places, at the level's
        // origin): Godot orders what it draws by the boxes, so a box that changed with the pieces sent would change
        // which of two faces in one place is drawn (a pixel here and there). And Godot needn't work it out each send.
        let whole = if under.is_some() { view::whole_box(&floats, mesh.get_aabb()) } else { whole };
        multimesh.set_custom_aabb(whole);
        slot.written[b] = floats;
        slot.seen.wrote(b, balls, wait);
        slot.seen.shown[b] = shown;
        chunk.set_visible(shown);
        // (with a view to come this frame, Frames::look() sends them: the pieces in the view alone)
        if !wait {
            view::send(slot, b, None, &mut view::Looked::default());
        }
    }
    slot.seen.wrote_all();
}

/// A bin's instances given another mesh (the camera gone under the surface, or back over it: Frames::dress()):
/// emptied first and sent again as they last were (the pieces in the view: view.rs). A mesh set where there are instances reads them back from the
/// GPU, a wait each (Godot's _multimesh_set_mesh(): "calling this has a penalty"): every chunk's at once held the
/// tick the camera first went under 22 ms in the headset, the triangles monkey's first climb, 18 December 2026.
pub(super) fn remesh(slot: &mut Slot, b: usize, mesh: &Gd<ArrayMesh>) {
    let Some(mut multimesh) = slot.chunks[b].get_multimesh() else { return };
    if multimesh.get_mesh().map(|m| m.instance_id()) == Some(mesh.instance_id()) {
        return;
    }
    multimesh.set_instance_count(0);
    multimesh.set_mesh(mesh);
    slot.capacity[b] = 0;
    multimesh.set_custom_aabb(view::whole_box(&slot.written[b], mesh.get_aabb()));
    view::resend(slot, b);
}
