//! The floor's built levels outside the view not drawn. Godot draws a level's whole mesh if any of it is in the view,
//! and every level surrounds the drone: at the user's smooth monkey flight's heavy moments 70% of the floor's 1.4
//! million triangles were wholly outside what both eyes see, and drawn (22 December 2026; in the headset, left out by
//! a test, 55 to 71 frames a second).
//!
//! A level's mesh is cut where it's built (workers.rs's level_mesh(), mesh_data.rs's finish_cut()): each polygon
//! whole in one part, by its direction from the camera the build was asked for. Each part is a mesh and a child
//! node of the level's own (whose mesh has no surfaces then), with the level's one material, so whatever places,
//! shows, hides, colors or orders the level does it to all its parts. Here the host's eyes (the frames' too:
//! frames/view.rs, with the same margins) are held against each part's balls once a frame, and a part none of whose
//! balls reaches the view isn't drawn: nothing is sent to the GPU for that, and such a part has no triangle in the
//! picture.
//!
//! A part is a MultiMesh of one instance, and a part not drawn has none visible: it stays in Godot's list of what
//! it draws, where a hidden node would leave it. Godot sorts that list, and things alike in its eyes (the frames'
//! chunks of one mesh) come out in an order that goes by the whole list: with a part taken out, two frames' faces
//! in one place swapped which was drawn, a pixel here and there (as the frames' own chunks did: frames/view.rs).
//!
//! A test's --floor-both has every build upload its whole mesh too, as it was before, and set_floor_uncut() draws
//! that in place of the parts: the same floor both ways in one run, for their pictures to be compared
//! (tests/frames_view.gd).

use crate::frames::Eye;
use crate::frames::view::{self, Sides};
use crate::mesh_data::Cut;
use godot::classes::multi_mesh::TransformFormat;
use godot::classes::{ArrayMesh, MeshInstance3D, MultiMesh, MultiMeshInstance3D};
use godot::prelude::*;
use std::collections::{BTreeMap, HashMap};
use std::time::Instant;

/// Whether builds upload their whole meshes beside their parts (a test's --floor-both), as read() found it
pub fn both() -> bool {
    BOTH.load(std::sync::atomic::Ordering::Relaxed)
}

static BOTH: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// How fine the directions a mesh is cut into are (mesh_data.rs's SIDE, or a test's --floor-side=<n>)
pub fn side() -> usize {
    CUT_SIDE.load(std::sync::atomic::Ordering::Relaxed)
}

static CUT_SIDE: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(crate::mesh_data::SIDE);

/// What the run's arguments ask of the floor's drawing, to measure it (read())
#[derive(Clone, Copy, Default)]
pub struct Asked {
    /// --floor-whole: the levels drawn whole, as they were before they were cut (the whole meshes kept too)
    pub whole: bool,
    /// --floor-all: every part drawn wherever the view is, none left out by the game or by Godot: what being cut
    /// costs, against --floor-whole
    pub all: bool,
}

/// The run's arguments read for these, on the frame's thread (a build's thread can't ask Godot for them): before
/// any build
pub fn read() -> Asked {
    let args = crate::util::user_args();
    let has = |name: &str| args.iter().any(|a| a == name);
    let asked = Asked { whole: has("--floor-whole"), all: has("--floor-all") };
    BOTH.store(asked.whole || has("--floor-both"), std::sync::atomic::Ordering::Relaxed);
    let side = args.iter().find_map(|a| a.strip_prefix("--floor-side=")?.parse().ok());
    CUT_SIDE.store(side.unwrap_or(crate::mesh_data::SIDE).clamp(1, 8), std::sync::atomic::Ordering::Relaxed);
    asked
}

/// A level's parts as they're drawn: each one's node (a child of the level's), balls and triangles, and whether it's
/// drawn; the level's own mesh (no surfaces) and the whole one, if it was made
struct Level {
    children: Vec<(Gd<MultiMeshInstance3D>, Gd<MultiMesh>)>,
    parts: Vec<(Vec<[f32; 4]>, usize)>,
    shown: Vec<bool>,
    own: Gd<ArrayMesh>,
    whole: Option<Gd<ArrayMesh>>,
    /// The layers its parts are drawn in: the level's node's own (look())
    layers: u32,
}

/// What the looks have done (stats())
#[derive(Default)]
struct Stats {
    looks: u64,
    total_ms: f64,
    most_ms: f64,
    parts: usize,
    shown: usize,
    triangles: usize,
    drawn: usize,
    changed: u64,
    /// A test's check (FloorView::check): each eye's own view against what's shown, a ball at a time: the balls
    /// its view reached, and those of them in a hidden part, summed (the first eye's, then the others')
    eyes: [(u64, u64); 2],
}

#[derive(Default)]
pub struct FloorView {
    /// Builds uploaded and not yet written: the level's own mesh they came with, and their parts
    pending: HashMap<i64, (InstanceId, Cut)>,
    levels: HashMap<i64, Level>,
    /// A test's: the whole meshes drawn in place of the parts (set_uncut(); only with --floor-both)
    pub uncut: bool,
    /// Every part drawn (Asked::all)
    pub all: bool,
    pub check: bool,
    looked_at: Option<([[f32; 3]; 3], Instant)>,
    turning: f64,
    /// Whether the host gives the view, and the ticks since it last did (tick())
    looking: bool,
    unlooked: u32,
    stats: Stats,
}

impl FloorView {
    /// A build's parts, uploaded with its level's mesh `own`, kept till the level is written
    pub fn ready(&mut self, d: i64, own: &Gd<ArrayMesh>, cut: Cut) {
        self.pending.insert(d, (own.instance_id(), cut));
    }

    /// A level's node given the mesh `own` (built_levels.rs's write_level()): its parts made the node's children,
    /// all shown till the next look. The children a level had are used again, the rest freed.
    pub fn written(&mut self, d: i64, node: &mut Gd<MeshInstance3D>, own: &Gd<ArrayMesh>) {
        let mut spare: Vec<(Gd<MultiMeshInstance3D>, Gd<MultiMesh>)> = match self.levels.remove(&d) {
            Some(level) => level.children.into_iter().filter(|(c, _)| c.is_instance_valid()).collect(),
            None => Vec::new(),
        };
        // (only the children of this node: a level freed and made again has a new one)
        spare.retain(|(c, _)| c.get_parent().is_some_and(|p| p.instance_id() == node.instance_id()));
        let cut = match self.pending.remove(&d) {
            Some((id, cut)) if id == own.instance_id() => Some(cut),
            _ => None,
        };
        let Some(cut) = cut else {
            for (mut child, _) in spare {
                child.queue_free();
            }
            return;
        };
        let material = node.get_material_override();
        let layers = node.get_layer_mask();
        let uncut = self.uncut && cut.whole.is_some();
        let (mut children, mut parts) = (Vec::with_capacity(cut.parts.len()), Vec::with_capacity(cut.parts.len()));
        for (mesh, aabb, balls, triangles) in cut.parts {
            let (mut child, mut multimesh) = spare.pop().unwrap_or_else(|| {
                let mut multimesh = MultiMesh::new_gd();
                multimesh.set_transform_format(TransformFormat::TRANSFORM_3D);
                multimesh.set_instance_count(1);
                multimesh.set_instance_transform(0, Transform3D::IDENTITY);
                let mut child = MultiMeshInstance3D::new_alloc();
                child.set_multimesh(&multimesh);
                if let Some(material) = &material {
                    child.set_material_override(material);
                }
                node.add_child(&child);
                (child, multimesh)
            });
            multimesh.set_mesh(&mesh);
            // (the part's mesh is the renderer's alone: the ArrayMesh has no bounds of its own to give)
            multimesh.set_custom_aabb(aabb);
            multimesh.set_visible_instance_count(1);
            child.set_layer_mask(layers);
            child.set_visible(!uncut);
            if self.all {
                // (Godot leaves out an object whose box, grown by this, is outside the view)
                child.set_extra_cull_margin(16384.0);
            }
            children.push((child, multimesh));
            parts.push((balls, triangles));
        }
        for (mut child, _) in spare {
            child.queue_free();
        }
        if let (true, Some(whole)) = (self.uncut, &cut.whole) {
            node.set_mesh(whole);
        }
        let shown = vec![true; children.len()];
        self.levels.insert(d, Level { children, parts, shown, own: own.clone(), whole: cut.whole, layers });
    }

    /// A tick of the map's: a host that gave the view and has stopped (a frame went by without it) has every part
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
                for ((_, multimesh), shown) in level.children.iter_mut().zip(level.shown.iter_mut()) {
                    if !*shown {
                        multimesh.set_visible_instance_count(1);
                        *shown = true;
                    }
                }
            }
        }
    }

    /// A test's: the levels' whole meshes drawn in place of their parts, or back (the levels built with
    /// --floor-both: the rest stay as they are)
    pub fn set_uncut(&mut self, uncut: bool, nodes: &mut BTreeMap<i64, Gd<MeshInstance3D>>) {
        self.uncut = uncut;
        for (d, level) in self.levels.iter_mut() {
            let (Some(node), Some(whole)) = (nodes.get_mut(d), &level.whole) else { continue };
            node.set_mesh(if uncut { whole } else { &level.own });
            for ((child, multimesh), shown) in level.children.iter_mut().zip(level.shown.iter_mut()) {
                child.set_visible(!uncut);
                multimesh.set_visible_instance_count(1);
                *shown = true;
            }
        }
    }

    /// The eyes this frame's picture is drawn from (frames.rs's given(); none: everything is drawn), and how far an
    /// eye may be from where it's said to be: each level's parts shown or hidden by whether a ball of theirs reaches
    /// the view, with the frames' margins (frames/view.rs's MARGIN, and LEAD of the view's turning). `ready`: the
    /// levels with a build waiting to be written (the rest's parts are let go). `raw`: the eyes as the host gave
    /// them, for a test's check.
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
        (stats.parts, stats.shown, stats.triangles, stats.drawn) = (0, 0, 0, 0);
        for (d, level) in self.levels.iter_mut() {
            let Some(node) = nodes.get(d) else { continue };
            // (a level taken out of a camera's layers, as the tests' pictures of the frames alone do, takes its
            // parts with it: layers aren't a child's from its parent, as being shown is)
            let layers = node.get_layer_mask();
            if layers != level.layers {
                level.layers = layers;
                for (child, _) in level.children.iter_mut() {
                    child.set_layer_mask(layers);
                }
            }
            if !node.is_visible() || (self.uncut && level.whole.is_some()) {
                continue;
            }
            let placed = node.get_global_transform();
            let sides = lens
                .as_ref()
                .filter(|_| !self.all)
                .and_then(|lens| view::local(lens, placed, margin, slack))
                .map(|local| Sides::new(local.eye, &local.axes, local.half, local.margin, local.widen));
            for (at, (balls, triangles)) in level.parts.iter().enumerate() {
                let show = sides.as_ref().is_none_or(|sides| balls.iter().any(|ball| sides.holds(ball)));
                if show != level.shown[at] {
                    level.children[at].1.set_visible_instance_count(i32::from(show));
                    level.shown[at] = show;
                    stats.changed += 1;
                }
                stats.parts += 1;
                stats.triangles += triangles;
                if show {
                    stats.shown += 1;
                    stats.drawn += triangles;
                }
            }
            if self.check {
                let since = Instant::now();
                let axis = |v: Vector3| [v.x as f64, v.y as f64, v.z as f64];
                let columns = [axis(placed.basis.col_a()), axis(placed.basis.col_b()), axis(placed.basis.col_c())];
                for (i, (eye, lens)) in raw.0.iter_shared().zip(raw.1.iter_shared()).enumerate() {
                    if eyes.is_empty() {
                        break;
                    }
                    let rows: [[f64; 4]; 4] =
                        std::array::from_fn(|r| lens.cols.map(|c| [c.x, c.y, c.z, c.w][r] as f64));
                    let basis = [axis(eye.basis.col_a()), axis(eye.basis.col_b()), axis(eye.basis.col_c())];
                    let Some(planes) = view::eye_planes(axis(eye.origin), basis, rows, columns, axis(placed.origin))
                    else {
                        continue;
                    };
                    let sums = &mut stats.eyes[i.min(1)];
                    for (at, (balls, _)) in level.parts.iter().enumerate() {
                        let reached = balls.iter().filter(|ball| view::eye_reaches(&planes, ball)).count() as u64;
                        sums.0 += reached;
                        if !level.shown[at] {
                            sums.1 += reached;
                        }
                    }
                }
                checking += since.elapsed().as_secs_f64();
            }
        }
        // (a test's check isn't the game's)
        let took = 1000.0 * (start.elapsed().as_secs_f64() - checking);
        stats.looks += 1;
        stats.total_ms += took;
        stats.most_ms = stats.most_ms.max(took);
    }

    /// For a test or a log: [looks, their ms in all, the most, the parts of the levels shown, those of them shown,
    /// their triangles, those drawn, parts shown or hidden since the start, then a test's check of each eye's own
    /// view (NaN: not checked): the balls the first eye's view reached and those of them in a hidden part, and the
    /// other eyes']
    pub fn stats(&self) -> PackedFloat64Array {
        let s = &self.stats;
        let eye = |x: u64| if self.check { x as f64 } else { f64::NAN };
        PackedFloat64Array::from(
            &[
                s.looks as f64,
                s.total_ms,
                s.most_ms,
                s.parts as f64,
                s.shown as f64,
                s.triangles as f64,
                s.drawn as f64,
                s.changed as f64,
                eye(s.eyes[0].0),
                eye(s.eyes[0].1),
                eye(s.eyes[1].0),
                eye(s.eyes[1].1),
            ][..],
        )
    }
}
