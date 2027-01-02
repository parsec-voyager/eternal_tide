//! What nobody can see of a scene of many triangles left out of what's drawn. In the headset six scenes of a million and
//! a half to four million triangles flew at 37 to 57 frames a second (27 December 2026), and it went by how many of
//! those in the view the GPU had to draw: a third were the far sides of closed things, and where the drone flew close by
//! a wall, nearly all of them were behind it.
//!
//! - A closed object (closed.rs) is drawn without its faces turned away, from outside it: the outlines, its back faces
//!   drawn wider, stay. With an eye in it, or its view's start cutting it open, both sides are.
//! - A mesh, or a part of one (parts.rs), wholly behind the biggest faces near by is left out (the engine's behind.rs).
//! - So is one out of every eye's view. Godot leaves those out itself, but for a headset by one view that holds both
//!   eyes', and that starts at the eyes: in a scene of smaller and smaller copies, all those about the drone, nearer
//!   than what's drawn at all, were sent.
//! - A big one is sent in groups of its triangles, those that are seen (groups.rs).
//!
//! The host says where the eyes are once a frame, after everything that moves them (main.gd's frames_look()). Without
//! them everything is drawn, from both sides.

use super::PART;
use super::closed::WAYS;
use super::sheet::{self, Moves, Placed, Sheet, User};
use crate::drone::map_axes;
use crate::frames::view;
use eternal_tide_engine::behind::{Eye, Screen, Sight, Walls};
use eternal_tide_engine::chart::V3;
use eternal_tide_engine::closest::{Biggest, Block, Owners, Search, Triangles};
use godot::classes::{ArrayMesh, MeshInstance3D, Shader, ShaderMaterial};
use godot::obj::EngineBitfield;
use godot::prelude::*;
use std::collections::{BTreeMap, BTreeSet};
use std::time::Instant;

/// How big a triangle has to look for things to be looked for behind it (a solid angle: some 6 degrees across), and how
/// many of them at the most, the biggest in view (400 hid no more in five scenes, and took twice as long)
const WALL_LEAST: f64 = 0.01;
const WALLS_MOST: usize = 150;
/// They're looked for a little each look, through so many boxes of triangles: among thousands of small ones that takes
/// 5 ms. So those known are some looks old, and the biggest of this many, all round
const BOXES: usize = 1500;
const KNOWN_MOST: usize = 1000;
/// What's behind them is looked for this much past the view's sides too (rad): the head may have turned on a little as
/// the picture is drawn
const ASIDE: f64 = 4.0 * std::f64::consts::PI / 180.0;
/// How far from where it's said to be an eye may be then, of what the host allows for (xr.gd's eyes(): 5 cm, a dash
/// across the room): the headset is asked where it is for one and the same moment both times, a few thousandths of a
/// second apart. The whole of it would leave a wall an arm's length off nothing to hide
const OFF: f64 = 0.2;
/// How many looks an eye has to be out of an object before it's drawn from one side, and how many meshes are changed to
/// that a look (an object's all at once; as many as there are at the first, while the map's still opening): each costs
/// the frame a little, and an eye among struts goes in and out of them
const HELD: u32 = 36;
const CHANGES: usize = 64;
/// How far a mesh may be drawn from where the scene's triangles are, in what it reaches from its object's place: a glTF
/// has a turn and a scale for the object's matrix (export_scene.py's as_it_is()), and numbers of half the length. A
/// wall a hair nearer than its own box hid itself
const APART: f64 = 2e-5;
/// How many ranks there are for objects to be drawn in (Godot's priorities, but for the outlines'); and how many times
/// over the two shaders that draw an object may be made, for more objects than that (ordered())
const RANKS: usize = 255;
const PAIRS_MOST: usize = 8;
/// Where nothing was behind anything, how many looks go by till it's looked for again, twice as many each time up to the
/// most: it costs the frame most of what a look does, and among thin struts nothing ever is
const REST: u32 = 4;
const REST_MOST: u32 = 64;

/// An object's materials, each as one with its outlines to be drawn after it and one without (they're a surface of their
/// own)
pub(super) struct Coats {
    /// What's drawn from one side when it can be; and what never is: a part at a hole, and one seen through it
    closed: [Gd<ShaderMaterial>; 2],
    open: Option<[Gd<ShaderMaterial>; 2]>,
    /// Whose object, in the map's order of them, and of how many meshes and parts of `closed`
    object: usize,
    meshes: usize,
    /// The middle of its holes (closed.rs), and how far they reach from there
    hole: Option<(V3, f64)>,
    /// Whether those of `closed` are drawn from the front only now
    front: bool,
    /// Which of Seen's shaders draw it
    pair: usize,
}

impl Coats {
    pub fn new(object: usize, closed: [Gd<ShaderMaterial>; 2], open: Option<[Gd<ShaderMaterial>; 2]>) -> Coats {
        Coats { closed, open, object, meshes: 0, hole: None, front: false, pair: 0 }
    }

    /// Where its mesh's holes are (in the mesh's own axes, and how far they reach from there): `at` the object's place,
    /// and the mesh's axes there
    pub fn holed(&mut self, hole: Vector4, at: V3, axes: Transform3D) {
        let middle = map_axes(axes * Vector3::new(hole.x, hole.y, hole.z));
        let long = [axes.basis.col_a(), axes.basis.col_b(), axes.basis.col_c()].map(|way| way.length());
        let reach = f64::from(hole.w) * f64::from(long.into_iter().fold(0.0, f32::max));
        self.hole = Some((std::array::from_fn(|k| at[k] + middle[k]), reach));
    }

    /// One more mesh of the object's, given its coat
    pub fn count(&mut self, one: &mut Drawn) {
        self.meshes += usize::from(one.closed);
        self.put_on(one, !one.closed);
    }

    fn put_on(&self, one: &mut Drawn, open: bool) {
        one.open = open;
        let coat = &self.open.as_ref().filter(|_| open).unwrap_or(&self.closed)[usize::from(one.outlined)];
        if one.outlined {
            one.node.set_surface_override_material(0, coat);
        } else {
            one.node.set_material_override(coat);
        }
    }

    /// Whether an eye there could see some of what's in this ball (its middle, and how far it reaches) through a hole of
    /// the object's: it's past them, and not apart from where they are in its view
    fn shows_in(&self, eye: V3, (middle, reach): (V3, f64)) -> bool {
        let Some((hole, wide)) = self.hole else { return false };
        let to = |at: V3| {
            let way: V3 = std::array::from_fn(|k| at[k] - eye[k]);
            (way, way.iter().map(|x| x * x).sum::<f64>().sqrt())
        };
        let ((way, off), (there, away)) = (to(hole), to(middle));
        if off <= wide || away <= reach {
            return true;
        }
        let between = (0..3).map(|k| way[k] * there[k]).sum::<f64>() / off / away;
        away + reach > off - wide && between.clamp(-1.0, 1.0).acos() <= (wide / off).asin() + (reach / away).asin()
    }

    /// Every material it has
    fn all(&mut self) -> impl Iterator<Item = &mut Gd<ShaderMaterial>> {
        self.closed.iter_mut().chain(self.open.iter_mut().flatten())
    }

    fn turn(&mut self, front: bool, shaders: &[[Gd<Shader>; 2]]) {
        self.front = front;
        for coat in &mut self.closed {
            coat.set_shader(&shaders[self.pair][usize::from(front)]);
        }
    }
}

/// A mesh drawn: an object's, or a part of it
pub(super) struct Drawn {
    pub node: Gd<MeshInstance3D>,
    /// Its object's coats (Seen's); whether it's of a closed mesh, with no hole in it; whether its outlines are a surface
    /// of their own
    pub coat: usize,
    closed: bool,
    outlined: bool,
    /// Whether it wears the coat of what never is drawn from one side (Coats::open)
    open: bool,
    /// Its box: a corner, and the ways from there to the three next to it (Blender's world units and axes)
    about: [V3; 4],
    /// Where its mesh is drawn: its object's place there, and its axes
    placed: Placed,
    /// How far from there it may be drawn (APART)
    off: f64,
    mirrored: bool,
    /// Whether it's what the object is drawn by from as far off as the camera is (scene.rs's Cut)
    pub near: bool,
    /// Whether it's left out, as behind something, or as out of every eye's view
    behind: bool,
    outside: bool,
}

/// What of a scene is left out
pub(super) struct Seen {
    drawn: Vec<Drawn>,
    coats: Vec<Coats>,
    /// What draws an object from both sides, and from the front only: shaders()
    shaders: Vec<[Gd<Shader>; 2]>,
    biggest: Biggest,
    owners: Owners,
    /// The biggest triangles about, the biggest first; the search for those that come after them, and what it found
    walls: Vec<usize>,
    search: Option<Search>,
    found: Vec<(f64, usize)>,
    /// How many looks no eye has been in each object
    out: Vec<u32>,
    looks: u32,
    /// The look before which nothing's looked for behind anything, and how many it was put off by (REST)
    rests: u32,
    rest: u32,
    /// The meshes sent in groups, and how fast the view turns
    sheets: Vec<Sheet>,
    /// The next of them to be kept near what's to be seen of it while it isn't drawn
    next: usize,
    moves: Moves,
    /// A test's: whether all of them are sent instead
    ungrouped: bool,
    turning: view::Turning,
    /// A test's: how many triangles hid things, how many meshes were behind them, drawn from the front and out of the
    /// view, last look; and what was sent of those sent in groups
    pub told: [usize; 4],
    pub sent: sheet::Told,
}

impl Drawn {
    pub fn new(node: Gd<MeshInstance3D>, coat: usize, closed: bool, outlined: bool) -> Drawn {
        Drawn {
            node,
            coat,
            closed,
            outlined,
            open: false,
            about: [[0.0; 3]; 4],
            placed: Placed::new([0.0; 3], Transform3D::IDENTITY),
            off: 0.0,
            mirrored: false,
            near: true,
            behind: false,
            outside: false,
        }
    }

    /// The ball about its box: its middle, and how far it reaches
    fn ball(&self) -> (V3, f64) {
        let [corner, ways @ ..] = self.about;
        let middle = std::array::from_fn(|k| corner[k] + 0.5 * (ways[0][k] + ways[1][k] + ways[2][k]));
        (middle, 0.5 * ways.iter().flatten().map(|x| x * x).sum::<f64>().sqrt())
    }

    /// Where its box is: `at` the object's place, and its mesh's axes there
    pub fn place(&mut self, at: V3, axes: Transform3D) {
        self.mirrored = axes.basis.determinant() < 0.0;
        self.placed = Placed::new(at, axes);
        let Some(mesh) = self.node.get_mesh() else { return };
        let own = mesh.get_aabb();
        let [across, up, over] = [Vector3::RIGHT, Vector3::UP, Vector3::BACK].map(|way| axes.basis * (own.size * way));
        self.about = [axes * own.position, across, up, over].map(map_axes);
        let long = |way: &V3| way.iter().map(|x| x * x).sum::<f64>().sqrt();
        self.off = APART * self.about.iter().map(long).sum::<f64>();
        self.about[0] = std::array::from_fn(|k| at[k] + self.about[0][k]);
    }

    /// Whether its box is wholly past one side of an eye's view, or nearer than that starts, for an eye that may be so
    /// far from where it's said to be
    fn out_of(&self, eye: &Eye, off: f64) -> bool {
        let [x, y, back] = eye.axes;
        let [left, right, down, up] = eye.sides;
        let dot = |a: V3, b: V3| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
        let corner: V3 = std::array::from_fn(|k| self.about[0][k] - eye.at[k]);
        // (how much of the box is the farthest from being past: a way that's how far out, and from where on it is)
        let past = |way: V3, from: f64| {
            let long = dot(way, way).sqrt();
            let least = dot(way, corner) + self.about[1..].iter().map(|side| dot(way, *side).min(0.0)).sum::<f64>();
            least - from > (off + self.off) * long
        };
        let side = |way: V3, side: f64, sign: f64| past(std::array::from_fn(|k| sign * (way[k] + side * back[k])), 0.0);
        side(x, left, -1.0) || side(x, right, 1.0) || side(y, down, -1.0) || side(y, up, 1.0) || past(back, -eye.start)
    }

    /// Drawn or not, by which of the object's meshes is, and by what it's behind
    pub fn show(&mut self) {
        let shown = self.shown();
        if self.node.has_meta(PART) {
            self.node.set_visible(shown);
        } else {
            // (by its layers: hidden, a node hides those under it)
            self.node.set_layer_mask(u32::from(shown));
        }
    }

    fn shown(&self) -> bool {
        self.near && !self.behind && !self.outside
    }
}

/// An eye as the host has it, in the scene's own place: `to_scene` takes a point of the host's there, where a unit is
/// `size` of the host's
pub(super) fn eye_of(eye: Transform3D, lens: Projection, to_scene: impl Fn(Vector3) -> V3, size: f64) -> Eye {
    let [x, y, z, w] = lens.cols.map(|c| [c.x, c.y, c.z, c.w].map(f64::from));
    let start = w[2] / (z[2] - 1.0) / size;
    let angles = [(z[0] - 1.0) / x[0], (z[0] + 1.0) / x[0], (z[1] - 1.0) / y[1], (z[1] + 1.0) / y[1]].map(f64::atan);
    let most = std::f64::consts::FRAC_PI_2 - 0.02;
    let sides = [angles[0] - ASIDE, angles[1] + ASIDE, angles[2] - ASIDE, angles[3] + ASIDE];
    let axis = |v: Vector3| map_axes(v.try_normalized().unwrap_or(Vector3::ZERO));
    let axes = [eye.basis.col_a(), eye.basis.col_b(), eye.basis.col_c()].map(axis);
    Eye { at: to_scene(eye.origin), axes, sides: sides.map(|a| a.clamp(-most, most).tan()), start }
}

/// An eye that sees so much further past its view's sides (rad)
pub(super) fn wider(eye: &Eye, aside: f64) -> Eye {
    let most = std::f64::consts::FRAC_PI_2 - 0.02;
    let [left, right, down, up] = eye.sides.map(f64::atan);
    let sides = [left - aside, right + aside, down - aside, up + aside];
    Eye { sides: sides.map(|a| a.clamp(-most, most).tan()), ..*eye }
}

/// Where an eye's view starts: the flat piece of space it's all seen through, as thick as the eye may be off, or turned
fn start_of(eye: &Eye, slack: f64) -> Block {
    let [left, right, down, up] = eye.sides.map(|side| side * eye.start);
    let corner = left.abs().max(right.abs()).hypot(down.abs().max(up.abs()));
    let middle = [0.5 * (left + right), 0.5 * (down + up), -eye.start];
    let middle = std::array::from_fn(|k| eye.at[k] + (0..3).map(|i| middle[i] * eye.axes[i][k]).sum::<f64>());
    let half = [0.5 * (right - left) + slack, 0.5 * (up - down) + slack, slack + corner * ASIDE.tan()];
    Block { middle, axes: eye.axes, half }
}

/// What draws an object from both sides, and from the front only: a pair for as many objects as there are ranks to draw
/// them in, each pair with greater numbers of Godot's than the one before (ordered())
pub(super) fn shaders(code: &str, objects: usize) -> Vec<[Gd<Shader>; 2]> {
    let pairs = objects.div_ceil(RANKS).clamp(1, PAIRS_MOST);
    let mut all: Vec<Gd<Shader>> = (0..2 * pairs).map(|_| Shader::new_gd()).collect();
    if pairs > 1 {
        // (one has its number as soon as it has any code, and not before)
        all.iter_mut().for_each(|shader| shader.set_code(";"));
        all.sort_by_key(|shader| number(shader.get_rid()));
    }
    // (drawing both sides, Godot turns the normal of a face that it takes for a far one, as it does all those of a mirrored
    // object that are seen: the same here, or one's light changed as the drone came out of it)
    let front = code.replacen("cull_disabled", "cull_back", 1).replacen(
        "void fragment() {",
        "void fragment() {\n    NORMAL = FRONT_FACING ? NORMAL : -NORMAL;",
        1,
    );
    all.iter_mut().zip([code, &front].into_iter().cycle()).for_each(|(shader, code)| shader.set_code(code));
    all.as_chunks::<2>().0.to_vec()
}

/// The number that Godot sorts a material or a shader by
fn number(of: Rid) -> u32 {
    of.to_u64() as u32
}

/// The objects drawn in one order, whichever sides each is drawn from. Where the faces of several lie in one plane, the
/// last drawn is what's seen; and Godot draws by the shader first, then by the material's number, so an object's color
/// came and went as the drone flew into it and out. In the order they'd have by that number; the outlines
/// first of all, as they were
fn ordered(coats: &mut [Coats], outlines: &mut Gd<ShaderMaterial>, shaders: &[[Gd<Shader>; 2]]) {
    outlines.set_render_priority(-128);
    let mut order: Vec<usize> = (0..coats.len()).collect();
    order.sort_by_key(|&i| number(coats[i].closed[0].get_rid()));
    for (k, &i) in order.iter().enumerate() {
        let (priority, pair) = rank(k, order.len(), shaders.len());
        coats[i].pair = pair;
        for material in coats[i].all() {
            material.set_render_priority(priority);
            material.set_shader(&shaders[pair][0]);
        }
    }
}

/// The k-th of so many objects' priority, and its pair of shaders of so many: by the one first, then by the other, none
/// is drawn before one that comes before it
fn rank(k: usize, objects: usize, pairs: usize) -> (i32, usize) {
    // (of more objects than that, some that come after one another share theirs)
    let ranks = RANKS * pairs;
    let own = k * ranks / objects.max(ranks);
    ((own / pairs) as i32 - 127, own % pairs)
}

impl Seen {
    pub fn new(
        drawn: Vec<Drawn>,
        mut coats: Vec<Coats>,
        outlines: &mut Gd<ShaderMaterial>,
        shaders: Vec<[Gd<Shader>; 2]>,
        triangles: &Triangles,
        (owners, objects): (&[usize], usize),
    ) -> Seen {
        ordered(&mut coats, outlines, &shaders);
        // (objects can share a mesh)
        let mut sheets: Vec<Sheet> = Vec::new();
        let mut known: BTreeMap<InstanceId, Option<usize>> = BTreeMap::new();
        for (i, d) in drawn.iter().enumerate().filter(|(_, d)| d.outlined) {
            let Some(mesh) = d.node.get_mesh().and_then(|m| m.try_cast::<ArrayMesh>().ok()) else { continue };
            let sheet = known.entry(mesh.instance_id()).or_insert_with(|| {
                sheets.extend(Sheet::of(&mesh));
                sheets.last().filter(|sheet| *sheet.mesh() == mesh).map(|_| sheets.len() - 1)
            });
            if let Some(sheet) = *sheet {
                sheets[sheet].users.push(i);
            }
        }
        Seen {
            drawn,
            coats,
            shaders,
            biggest: triangles.biggest(),
            owners: triangles.owners(owners, objects),
            walls: Vec::new(),
            search: None,
            found: Vec::new(),
            out: vec![HELD; objects],
            looks: 0,
            rests: 0,
            rest: 0,
            sheets,
            next: 0,
            moves: Moves::default(),
            ungrouped: false,
            turning: view::Turning::default(),
            told: [0; 4],
            sent: sheet::Told::default(),
        }
    }

    /// What's told of the last look, in a row
    pub fn stats(&self) -> PackedInt32Array {
        let sheet::Told { all, sent, writes, bytes, took } = self.sent;
        self.told.iter().chain(&[all, sent, writes, bytes, (1e6 * took) as usize]).map(|&n| n as i32).collect()
    }

    pub fn drawn(&mut self, i: usize) -> &mut Drawn {
        &mut self.drawn[i]
    }

    /// One of each kind of mesh there is, the smallest, as it's drawn from both sides and from the front only, and
    /// whether it's mirrored: for all that draws them to be ready with the first picture (first_draws.rs). A kind is what
    /// the renderer makes a pipeline for: the shader, how the mesh's corners are laid out, and which side is its front.
    /// The front only's were made in flight, as the first of a kind was turned to it: a frame of 0.2 s in the headset,
    /// the first times after an install (27 December 2026)
    pub fn kinds(&self) -> Vec<(Gd<MeshInstance3D>, bool)> {
        let mut kinds: BTreeMap<_, (i32, &Drawn, Gd<ArrayMesh>)> = BTreeMap::new();
        let mut from_front = BTreeSet::new();
        for d in &self.drawn {
            let Some(mesh) = d.node.get_mesh().and_then(|m| m.try_cast::<ArrayMesh>().ok()) else { continue };
            let layouts: Vec<u64> = (0..mesh.get_surface_count()).map(|i| mesh.surface_get_format(i).ord()).collect();
            let corners = mesh.surface_get_array_len(0);
            let kind = (self.coats[d.coat].pair, layouts, d.outlined, d.mirrored);
            if d.closed {
                from_front.insert(kind.clone());
            }
            if kinds.get(&kind).is_none_or(|(least, ..)| corners < *least) {
                kinds.insert(kind, (corners, d, mesh));
            }
        }
        let mut all = Vec::new();
        for (kind, (_, d, mesh)) in &kinds {
            let coats = &self.coats[d.coat];
            for shader in &self.shaders[coats.pair][..1 + usize::from(from_front.contains(kind))] {
                let mut coat: Gd<ShaderMaterial> = coats.closed[usize::from(d.outlined)].duplicate_resource();
                coat.set_shader(shader);
                let mut node = MeshInstance3D::new_alloc();
                node.set_mesh(mesh);
                if d.outlined {
                    node.set_surface_override_material(0, &coat);
                    node.set_surface_override_material(1, d.node.get_surface_override_material(1).as_ref());
                } else {
                    node.set_material_override(&coat);
                }
                all.push((node, d.mirrored));
            }
        }
        all
    }

    /// Everything drawn, from both sides
    fn whole(&mut self) {
        self.told = [0; 4];
        for coats in self.coats.iter_mut().filter(|coats| coats.front) {
            coats.turn(false, &self.shaders);
        }
        for d in self.drawn.iter_mut().filter(|d| d.behind || d.outside) {
            (d.behind, d.outside) = (false, false);
            d.show();
        }
        self.sheets.iter_mut().for_each(|sheet| sheet.whole(&mut self.sent));
    }

    /// What the eyes see drawn, and the rest left out; `slack`: how far they may be from there when the picture is drawn
    pub fn look(&mut self, eyes: &[Eye], slack: f64, triangles: &Triangles, owners: &[usize]) {
        let sound = |eye: &Eye| eye.at.iter().chain(&eye.sides).all(|x| x.is_finite()) && eye.start > 0.0;
        if eyes.is_empty() || !eyes.iter().all(sound) {
            return self.whole();
        }
        let slack = OFF * slack;
        self.looks = self.looks.saturating_add(1);
        // Objects drawn from the side that's seen
        self.find_inside(eyes, slack, triangles, owners);
        let mut changes = if self.looks == 1 { usize::MAX } else { CHANGES };
        for coats in self.coats.iter_mut().filter(|coats| coats.meshes > 0) {
            let front = self.out[coats.object] > HELD;
            if front != coats.front && (!front || changes > 0) {
                changes = changes.saturating_sub(if front { coats.meshes } else { 0 });
                coats.turn(front, &self.shaders);
            }
        }
        // Meshes behind the biggest triangles about
        self.find_walls(eyes, triangles);
        let screens: Vec<Screen> = if self.looks < self.rests {
            Vec::new()
        } else {
            let walls = self.walls.iter().map(|&t| triangles.triangle(t));
            let walls = Walls::new(walls.filter(|t| !eyes.iter().all(|eye| eye.misses(t))).take(WALLS_MOST).collect());
            self.told[0] = walls.len();
            let started = |eye: &Eye| Eye { start: eye.start + slack, ..*eye };
            eyes.iter().map(|eye| Screen::new(started(eye), &walls, slack)).collect()
        };
        // How much further than ASIDE the view may have turned on, by how fast it does
        let lens = view::Lens { eye: eyes[0].at, axes: eyes[0].axes, half: [0.0; 2], apart: 0.0 };
        let aside = (self.turning.margin(Some(&lens)) - view::MARGIN).max(0.0);
        let wider: Vec<Eye> = eyes.iter().map(|eye| wider(eye, aside)).collect();
        self.told = [self.told[0], 0, 0, 0];
        for d in self.drawn.iter_mut().filter(|d| d.near) {
            let outside = wider.iter().all(|eye| d.out_of(eye, slack));
            // (out of one eye's view and behind something for the other: behind it)
            let mut behind = false;
            for screen in &screens {
                match screen.sees(&d.about, d.off) {
                    Sight::Seen => {
                        behind = false;
                        break;
                    }
                    Sight::Behind => behind = true,
                    Sight::Outside => {}
                }
            }
            if (behind, outside) != (d.behind, d.outside) {
                (d.behind, d.outside) = (behind, outside);
                d.show();
            }
            let coats = &self.coats[d.coat];
            if d.closed && coats.hole.is_some() {
                let ball = d.ball();
                let open = eyes.iter().any(|eye| coats.shows_in(eye.at, ball));
                if open != d.open {
                    coats.put_on(d, open);
                }
            }
            self.told[1] += usize::from(behind);
            self.told[2] += usize::from(!d.open && !behind && coats.front);
            self.told[3] += usize::from(outside);
        }
        self.send(eyes, slack, aside);
        if self.told[1] > 0 {
            self.rest = 0;
        } else if self.looks >= self.rests {
            self.rest = (2 * self.rest).clamp(REST, REST_MOST);
            self.rests = self.looks.saturating_add(self.rest);
        }
    }

    /// Whether the outlines are drawn, from now on
    pub fn lined(&mut self, lined: bool) {
        self.moves.lined(lined);
    }

    /// A test's: the big meshes sent whole, or in groups again
    pub fn group(&mut self, on: bool) {
        self.ungrouped = !on;
        self.sheets.iter_mut().for_each(|sheet| sheet.whole(&mut self.sent));
    }

    /// The big meshes sent in groups, those the eyes may see
    fn send(&mut self, eyes: &[Eye], slack: f64, aside: f64) {
        let began = Instant::now();
        self.moves.to(eyes, slack, aside);
        let (drawn, coats) = (&self.drawn, &self.coats);
        let user = |&i: &usize| -> User { (i, &drawn[i].placed, coats[drawn[i].coat].front && !drawn[i].open) };
        let mut left = sheet::LEFT_OUT;
        let mut users: Vec<User> = Vec::new();
        (self.sent.all, self.sent.sent) = (0, 0);
        if self.ungrouped {
            return;
        }
        for sheet in &mut self.sheets {
            users.clear();
            users.extend(sheet.users.iter().filter(|&&i| drawn[i].shown()).map(user));
            if !users.is_empty() {
                sheet.look(&self.moves, &users, &mut left, &mut self.sent);
            }
        }
        // And some in turn
        let (count, mut groups, mut unseen) = (self.sheets.len(), sheet::IN_TURN, sheet::UNSEEN);
        for _ in 0..count {
            if groups == 0 || unseen == 0 {
                break;
            }
            let sheet = &mut self.sheets[self.next];
            let shown = sheet.users.iter().any(|&i| drawn[i].shown());
            users.clear();
            users.extend(sheet.users.iter().filter(|&&i| !shown || drawn[i].shown()).map(user));
            if sheet.turn(&self.moves, &users, shown, &mut groups, &mut unseen, &mut self.sent) {
                self.next = (self.next + 1) % count;
            }
        }
        self.sent.took += began.elapsed().as_secs_f64();
    }

    /// The search for the biggest triangles about gone on with, and begun again from where the eyes are now once it's
    /// done
    fn find_walls(&mut self, eyes: &[Eye], triangles: &Triangles) {
        let search = self.search.get_or_insert_with(|| {
            let middle = std::array::from_fn(|k| eyes.iter().map(|eye| eye.at[k]).sum::<f64>() / eyes.len() as f64);
            triangles.search(middle, eyes.iter().map(|eye| eye.start).fold(f64::INFINITY, f64::min))
        });
        if triangles.big_from(search, &self.biggest, WALL_LEAST, BOXES, |t, size| self.found.push((size, t))) {
            self.search = None;
            self.found.sort_unstable_by(|a, b| b.0.total_cmp(&a.0));
            self.walls.clear();
            self.walls.extend(self.found.iter().take(KNOWN_MOST).map(|&(_, t)| t));
            self.found.clear();
        }
    }

    /// For how long no eye has been in each object: neither where its view starts, nor cut open there. All it sees of a
    /// closed object is its outside then
    fn find_inside(&mut self, eyes: &[Eye], slack: f64, triangles: &Triangles, owners: &[usize]) {
        let mut outside = vec![true; self.out.len()];
        // (how many of each object's surfaces a point is in: those a ray from it goes out through, less those it goes in
        // through. Another way each look: a ray along a side of two triangles may miss both)
        let mut depths = vec![0; self.out.len()];
        let way = WAYS[self.looks as usize % WAYS.len()];
        for eye in eyes {
            let start = start_of(eye, slack);
            triangles.touching(&start, &self.owners, |object| outside[object] = false);
            depths.fill(0);
            triangles.through(start.middle, way, |t, front| depths[owners[t]] += if front { -1 } else { 1 });
            for (outside, &depth) in outside.iter_mut().zip(&depths) {
                *outside &= depth == 0;
            }
        }
        for (out, outside) in self.out.iter_mut().zip(outside) {
            *out = if outside { out.saturating_add(1) } else { 0 };
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_object_is_drawn_after_the_one_before_it() {
        for objects in [1usize, 2, 40, 255, 256, 845, 2040, 5000] {
            let pairs = objects.div_ceil(RANKS).clamp(1, PAIRS_MOST);
            let ranks: Vec<_> = (0..objects).map(|k| rank(k, objects, pairs)).collect();
            assert!(ranks.is_sorted(), "{objects}");
            assert!(ranks.iter().all(|&(priority, pair)| (-127..=127).contains(&priority) && pair < pairs));
            let shared = ranks.windows(2).filter(|two| two[0] == two[1]).count();
            assert_eq!(shared, objects.saturating_sub(RANKS * PAIRS_MOST), "{objects}");
        }
    }
}
