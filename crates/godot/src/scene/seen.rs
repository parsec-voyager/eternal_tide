//! What nobody can see of a scene of many triangles left out of what's drawn. In the headset six scenes of a million and
//! a half to four million triangles flew at 37 to 57 frames a second (27 December 2026), and it went by how many of
//! those in the view the GPU had to draw: a third were the far sides of closed things, and where the drone flew close by
//! a wall, nearly all of them were behind it.
//!
//! - A closed object (closed.rs) is drawn without its faces turned away, from outside it: the outlines, its back faces
//!   drawn wider, stay. With an eye in it, or its view's start cutting it open, both sides are.
//! - A mesh, or a part of one (parts.rs), wholly behind the biggest faces near by is left out (the engine's behind.rs).
//!
//! The host says where the eyes are once a frame, after everything that moves them (main.gd's frames_look()). Without
//! them everything is drawn, from both sides.

use super::PART;
use crate::drone::map_axes;
use eternal_return_engine::behind::{Eye, Screen, Sight, Walls};
use eternal_return_engine::chart::V3;
use eternal_return_engine::closest::{Biggest, Block, Owners, Search, Triangles};
use godot::classes::{MeshInstance3D, Shader, ShaderMaterial};
use godot::prelude::*;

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
/// that a look (an object's all at once): each costs the frame a little, and an eye among struts goes in and out of them
const HELD: u32 = 36;
const CHANGES: usize = 64;
/// How many looks a map is drawn from both sides at first, so what draws them is all ready before the drone is in
/// something
const BOTH_FIRST: u32 = 6;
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
}

impl Coats {
    pub fn new(
        object: usize,
        closed: [Gd<ShaderMaterial>; 2],
        open: Option<[Gd<ShaderMaterial>; 2]>,
        hole: Option<(V3, f64)>,
    ) -> Coats {
        Coats { closed, open, object, meshes: 0, hole, front: false }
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

    fn turn(&mut self, front: bool, shaders: &[Gd<Shader>; 2]) {
        self.front = front;
        for coat in &mut self.closed {
            coat.set_shader(&shaders[usize::from(front)]);
        }
    }
}

/// A mesh drawn: an object's, or a part of it
pub(super) struct Drawn {
    pub node: Gd<MeshInstance3D>,
    /// Its object's coats (Seen's); whether it's of a closed mesh, with no hole in it; whether its outlines are a surface
    /// of their own
    coat: usize,
    closed: bool,
    outlined: bool,
    /// Whether it wears the coat of what never is drawn from one side (Coats::open)
    open: bool,
    /// Its box: a corner, and the ways from there to the three next to it (Blender's world units and axes)
    about: [V3; 4],
    /// Whether it's what the object is drawn by from as far off as the camera is (scene.rs's Cut)
    pub near: bool,
    /// Whether it's left out, as behind something
    behind: bool,
}

/// What of a scene is left out
pub(super) struct Seen {
    drawn: Vec<Drawn>,
    coats: Vec<Coats>,
    /// What draws an object from both sides, and from the front only
    shaders: [Gd<Shader>; 2],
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
    /// A test's: how many triangles hid things, and how many meshes were behind them and drawn from the front, last look
    pub told: [usize; 3],
}

impl Drawn {
    pub fn new(node: Gd<MeshInstance3D>, coat: usize, closed: bool, outlined: bool) -> Drawn {
        Drawn { node, coat, closed, outlined, open: false, about: [[0.0; 3]; 4], near: true, behind: false }
    }

    /// The ball about its box: its middle, and how far it reaches
    fn ball(&self) -> (V3, f64) {
        let [corner, ways @ ..] = self.about;
        let middle = std::array::from_fn(|k| corner[k] + 0.5 * (ways[0][k] + ways[1][k] + ways[2][k]));
        (middle, 0.5 * ways.iter().flatten().map(|x| x * x).sum::<f64>().sqrt())
    }

    /// Where its box is: `at` the object's place, and its mesh's axes there
    pub fn place(&mut self, at: V3, axes: Transform3D) {
        let Some(mesh) = self.node.get_mesh() else { return };
        let own = mesh.get_aabb();
        let [across, up, over] = [Vector3::RIGHT, Vector3::UP, Vector3::BACK].map(|way| axes.basis * (own.size * way));
        self.about = [axes * own.position, across, up, over].map(map_axes);
        self.about[0] = std::array::from_fn(|k| at[k] + self.about[0][k]);
    }

    /// Drawn or not, by which of the object's meshes is, and by what it's behind
    pub fn show(&mut self) {
        let shown = self.near && !self.behind;
        if self.node.has_meta(PART) {
            self.node.set_visible(shown);
        } else {
            // (by its layers: hidden, a node hides those under it)
            self.node.set_layer_mask(u32::from(shown));
        }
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

/// Where an eye's view starts: the flat piece of space it's all seen through, as thick as the eye may be off, or turned
fn start_of(eye: &Eye, slack: f64) -> Block {
    let [left, right, down, up] = eye.sides.map(|side| side * eye.start);
    let corner = left.abs().max(right.abs()).hypot(down.abs().max(up.abs()));
    let middle = [0.5 * (left + right), 0.5 * (down + up), -eye.start];
    let middle = std::array::from_fn(|k| eye.at[k] + (0..3).map(|i| middle[i] * eye.axes[i][k]).sum::<f64>());
    let half = [0.5 * (right - left) + slack, 0.5 * (up - down) + slack, slack + corner * ASIDE.tan()];
    Block { middle, axes: eye.axes, half }
}

/// Ways to look out of a thing by, along nothing in particular
const WAYS: [V3; 2] = [[0.5257, -0.3114, 0.7917], [-0.6733, 0.6121, 0.4147]];

/// Whether an object's faces look out of it: right before a few dozen of them, a point isn't inside less than nothing,
/// which it is of one turned inside out. (`turned`: its axes are mirrored, and its faces with them.)
pub(super) fn looks_out(triangles: &Triangles, start: usize, count: usize, turned: bool) -> bool {
    const TRIED: usize = 64;
    let mut wrong = 0;
    for k in 0..TRIED.min(count) {
        let [a, b, c] = triangles.triangle(start + (2 * k + 1) * count / (2 * TRIED.min(count)));
        let (u, v): (V3, V3) = (std::array::from_fn(|k| b[k] - a[k]), std::array::from_fn(|k| c[k] - a[k]));
        let sign = if turned { -1.0 } else { 1.0 };
        let way = [u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0]].map(|x| sign * x);
        let long = way.iter().map(|x| x * x).sum::<f64>().sqrt();
        if long == 0.0 {
            continue;
        }
        // (a hair off the face's middle, of its size; and not straight on, along other faces' sides)
        let off = 1e-3 / long.sqrt();
        let from = std::array::from_fn(|k| (a[k] + b[k] + c[k]) / 3.0 + off * way[k]);
        let ray = std::array::from_fn(|k| way[k] / long + 0.1 * WAYS[0][k]);
        let mut depth = 0;
        triangles.through(from, ray, |t, front| {
            if (start..start + count).contains(&t) {
                depth += if front != turned { -1 } else { 1 };
            }
        });
        wrong += usize::from(depth < 0);
    }
    wrong <= 1
}

/// The objects drawn in one order, whichever sides each is drawn from. Where the faces of several lie in one plane, the
/// last drawn is what's seen; and Godot draws by the shader first, then by the material's number, so an object's color
/// came and went as the drone flew into it and out. In the order they'd have by that number; the outlines
/// first of all, as they were
fn ordered(coats: &mut [Coats], outlines: &mut Gd<ShaderMaterial>) {
    outlines.set_render_priority(-128);
    let mut order: Vec<usize> = (0..coats.len()).collect();
    order.sort_by_key(|&i| coats[i].closed[0].get_rid().to_u64() as u32);
    for (rank, &i) in order.iter().enumerate() {
        // (there are 255 left: of more objects, some that come after one another share theirs)
        let rank = -127 + (rank * 255 / order.len().max(255)) as i32;
        coats[i].all().for_each(|material| material.set_render_priority(rank));
    }
}

impl Seen {
    pub fn new(
        drawn: Vec<Drawn>,
        mut coats: Vec<Coats>,
        outlines: &mut Gd<ShaderMaterial>,
        shaders: [Gd<Shader>; 2],
        triangles: &Triangles,
        (owners, objects): (&[usize], usize),
    ) -> Seen {
        ordered(&mut coats, outlines);
        Seen {
            drawn,
            coats,
            shaders,
            biggest: triangles.biggest(),
            owners: triangles.owners(owners, objects),
            walls: Vec::new(),
            search: None,
            found: Vec::new(),
            out: vec![0; objects],
            looks: 0,
            rests: 0,
            rest: 0,
            told: [0; 3],
        }
    }

    pub fn drawn(&mut self, i: usize) -> &mut Drawn {
        &mut self.drawn[i]
    }

    /// Everything drawn, from both sides
    fn whole(&mut self) {
        self.told = [0; 3];
        for coats in self.coats.iter_mut().filter(|coats| coats.front) {
            coats.turn(false, &self.shaders);
        }
        for d in self.drawn.iter_mut().filter(|d| d.behind) {
            d.behind = false;
            d.show();
        }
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
        let mut changes = CHANGES;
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
        (self.told[1], self.told[2]) = (0, 0);
        for d in self.drawn.iter_mut().filter(|d| d.near) {
            // (out of one eye's view and behind something for the other: behind it)
            let mut behind = false;
            for screen in &screens {
                match screen.sees(&d.about) {
                    Sight::Seen => {
                        behind = false;
                        break;
                    }
                    Sight::Behind => behind = true,
                    Sight::Outside => {}
                }
            }
            if behind != d.behind {
                d.behind = behind;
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
        }
        if self.told[1] > 0 {
            self.rest = 0;
        } else if self.looks >= self.rests {
            self.rest = (2 * self.rest).clamp(REST, REST_MOST);
            self.rests = self.looks.saturating_add(self.rest);
        }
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
        let mut outside = vec![self.looks > BOTH_FIRST; self.out.len()];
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
