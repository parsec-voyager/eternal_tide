//! Which groups of a mesh's triangles (groups.rs) the eyes may see, and only those in the list that the renderer draws.

use super::groups::{self, Group, Kept, dot};
use crate::drone::{godot_axes, map_axes};
use crate::floor_view;
use crate::mesh_data::Piece;
use eternal_tide_engine::behind::Eye;
use eternal_tide_engine::chart::V3;
use godot::builtin::{Basis, PackedByteArray, Transform3D};
use godot::classes::{ArrayMesh, RenderingServer};
use godot::obj::{Gd, Singleton};
use std::ops::Range;

/// A group's left out once it stays hidden until an eye has come 1.5 times this nearer, of how far off its cell is or at
/// the least of the cell's own size, and sent again once it's less than half of it: one at the edge of being seen isn't
/// written back and forth. A cell past a view's side the same, by how far the eye may turn (rad) too, and left out
/// only from so far aside
const NEARER: f64 = 0.02;
const LEAST: f64 = 0.01;
const TURNED: f64 = 1.0 * std::f64::consts::PI / 180.0;
const ASIDE: f64 = 8.0 * std::f64::consts::PI / 180.0;
const OUT: f64 = 1.5;
const IN: f64 = 0.5;
/// The most index bytes written a look to leave groups out; more waits for the next. What comes to be seen is never put
/// off
pub(super) const LEFT_OUT: usize = 256 << 10;
/// Groups with no more than this between them (bytes) are written as one
const GAP: usize = 4 << 10;
/// The most groups a look that are looked at in turn, to find those that came to be hidden; a mesh and a cell for which
/// that's too early count as so many, for the time that takes
pub(super) const IN_TURN: usize = 6000;
const MESH: usize = 60;
const CELL: usize = 3;
/// The most bytes a look for meshes that aren't drawn now, to keep them near what's to be seen of them: what comes out
/// from behind something, or into the view, had megabytes to write in one frame
pub(super) const UNSEEN: usize = 64 << 10;

/// How far the eyes have moved and turned in all, a frame after another (never less than they have): what was found out
/// of a cell or a group holds up to so much
#[derive(Default)]
pub(super) struct Moves {
    eyes: Vec<Eye>,
    moved: f64,
    turned: f64,
    /// How far an eye may be from where it's said to be, and how much further than its view's sides it may see (rad)
    off: f64,
    aside: f64,
    /// Whether the outlines aren't drawn: none of their triangles are sent
    unlined: bool,
    /// Counted up as nothing found out before holds: other eyes, or the sums so big that a small step is lost in them;
    /// the views' sides then, and the looks since
    anew: u32,
    sides: Vec<[f64; 4]>,
    looks: u32,
}

impl Moves {
    /// This frame's eyes
    pub fn to(&mut self, eyes: &[Eye], off: f64, aside: f64) {
        let (mut moved, mut turned) = (0.0f64, 0.0f64);
        for (then, now) in self.eyes.iter().zip(eyes) {
            let apart = |a: V3, b: V3| (0..3).map(|k| (a[k] - b[k]).powi(2)).sum::<f64>().sqrt();
            moved = moved.max(apart(then.at, now.at));
            // (by the longest of the ways that its axes have gone, 0.8 of what one across the turn has at the least: a
            // small turn's cosine has too few digits)
            let gone = (0..3).map(|i| apart(then.axes[i], now.axes[i])).fold(0.0, f64::max);
            turned = turned.max(2.0 * (0.5 / 0.8 * gone).min(1.0).asin());
        }
        let same = self.sides.len() == eyes.len()
            && self.sides.iter().zip(eyes).all(|(a, b)| a.iter().zip(&b.sides).all(|(a, b)| (a - b).abs() < 1e-4));
        // (a step is never lost, the sum goes up by its last digit then: too much, once the eyes' steps are that small)
        let lost = moved > 0.0 && self.moved > 1e12 * moved && self.looks > 1000;
        if !same || lost {
            (self.moved, self.turned, self.looks) = (0.0, 0.0, 0);
            self.anew = self.anew.wrapping_add(1);
            self.sides = eyes.iter().map(|eye| eye.sides).collect();
        } else {
            let on = |sum: f64, step: f64| if step > 0.0 { (sum + step).next_up() } else { sum };
            (self.moved, self.turned) = (on(self.moved, moved), on(self.turned, turned));
            self.looks = self.looks.saturating_add(1);
        }
        (self.off, self.aside) = (off, aside);
        self.eyes.clear();
        self.eyes.extend_from_slice(eyes);
    }

    /// Whether the outlines are drawn, from now on
    pub fn lined(&mut self, lined: bool) {
        self.unlined = !lined;
        self.anew = self.anew.wrapping_add(1);
    }

    /// Whether what holds up to so far does no more
    fn past(&self, moved: f64, turned: f64) -> bool {
        self.moved + self.off > moved || self.turned + self.aside > turned
    }
}

/// Where a mesh is drawn: its object's place in the scene, the mesh's axes there and how much longer a way can be in the
/// scene than in the mesh's own space, and back from there to that, with how much longer one can be in it. None back
/// for one squashed flat
pub(super) struct Placed {
    at: V3,
    axes: [V3; 3],
    longer: f64,
    back: Option<(Transform3D, f64)>,
}

impl Placed {
    pub fn new(at: V3, axes: Transform3D) -> Placed {
        let back = (axes.basis.determinant() != 0.0)
            .then(|| axes.affine_inverse())
            .map(|back| (back, longest(back.basis)))
            .filter(|(back, longer)| longer.is_finite() && *longer > 0.0 && back.origin.is_finite());
        let ways = [axes.basis.col_a(), axes.basis.col_b(), axes.basis.col_c()];
        Placed { at, axes: ways.map(map_axes), longer: longest(axes.basis), back }
    }
}

/// How many times longer a way gets at the most, by these axes
fn longest(basis: Basis) -> f64 {
    let ways = [basis.col_a(), basis.col_b(), basis.col_c()].map(map_axes);
    let along = |a: V3, b: V3| (0..3).map(|k| a[k] * b[k]).sum::<f64>().abs();
    // (its square's the greatest eigenvalue of the axes' products: no more than a row's sum)
    ways.map(|a| ways.iter().map(|&b| along(a, b)).sum::<f64>()).into_iter().fold(0.0, f64::max).sqrt() * (1.0 + 1e-6)
}

/// An eye in a mesh's own space
struct Local {
    at: [f32; 3],
    /// Its view's sides and what's behind it, each as how far a way in the mesh's space goes out of the view in the
    /// scene
    sides: [[f32; 3]; 5],
    /// How much longer a way can be here than in the scene, and there than here
    longer: f64,
    there: f64,
    /// Whether the object's faces that look away from it aren't drawn
    front: bool,
}

impl Local {
    /// An eye in the space of a mesh that's drawn there
    fn new(eye: &Eye, placed: &Placed, front: bool) -> Option<Local> {
        let (to_own, longer) = placed.back?;
        let at = (to_own * godot_axes(std::array::from_fn(|k| eye.at[k] - placed.at[k]))).to_array();
        let [x, y, back] = eye.axes;
        let [left, right, down, up] = eye.sides;
        // (past a side: along this way from the eye)
        let past = |way: V3, side: f64, sign: f64| -> V3 {
            std::array::from_fn(|k| sign * (way[k] + side * back[k]) / side.hypot(1.0))
        };
        // (and behind it)
        let out = [past(x, left, -1.0), past(x, right, 1.0), past(y, down, -1.0), past(y, up, 1.0), back];
        let sides = out.map(|way| placed.axes.map(|axis| (0..3).map(|k| axis[k] * way[k]).sum::<f64>() as f32));
        let sound = at.iter().chain(sides.as_flattened()).all(|x| x.is_finite());
        sound.then_some(Local { at, sides, longer, there: placed.longer, front })
    }

    /// How far it is from a box at the least, in the scene or more
    fn away(&self, about: &[f32; 6]) -> f64 {
        let past = |k: usize| ((self.at[k] - about[k]).abs() - about[3 + k]).max(0.0);
        let past = [past(0), past(1), past(2)];
        f64::from(dot(past, past).sqrt()) * self.there
    }

    /// How far off the sums here may be that are about a place of the mesh so near some other (its own space)
    fn rounded(&self, [x, y, z]: [f32; 3], near: f32) -> f32 {
        let long = |[x, y, z]: [f32; 3]| x.abs() + y.abs() + z.abs();
        2e-6 * (long(self.at) + long([x, y, z]) + near)
    }

    /// How far a box is past a side of its view, all of it (in the scene), and how far off its furthest place is at the
    /// most: the eye sees none of it until it has moved so far or turned by as much there. Under 0 in the view
    fn outside(&self, &[x, y, z, wide, high, long]: &[f32; 6]) -> (f64, f64) {
        let to = [x - self.at[0], y - self.at[1], z - self.at[2]];
        let past = |way: &[f32; 3]| dot(*way, to) - (way[0].abs() * wide + way[1].abs() * high + way[2].abs() * long);
        let most = self.sides.iter().map(past).fold(f32::NEG_INFINITY, f32::max);
        let rounded = f64::from(self.rounded([x, y, z], wide + high + long));
        let far = [to[0].abs() + wide, to[1].abs() + high, to[2].abs() + long];
        (f64::from(most) - rounded * self.there, (f64::from(dot(far, far).sqrt()) + rounded) * self.there)
    }

    /// How far it may come in the scene before it can see a triangle of a group from the side that's drawn (for the
    /// outlines the other one). Under 0 if it may now
    fn hidden(&self, group: &Group) -> f64 {
        let outlines = group.piece.surface == 1;
        if !(self.front || outlines) || group.off == f32::INFINITY {
            return f64::NEG_INFINITY;
        }
        let along = dot(group.way, self.at);
        let [x, y, z, reach] = group.piece.ball;
        // (how far the eye's on the other side of every triangle, along the way they look on average)
        let past = if outlines { along - group.high } else { group.low - along } - self.rounded([x, y, z], reach);
        if past <= 0.0 {
            return f64::NEG_INFINITY;
        }
        // (they look up to `off` from that, its tangent: past them all by so much less the further off they are)
        let to = [self.at[0] - x, self.at[1] - y, self.at[2] - z];
        let past = past - (dot(to, to).sqrt() + reach) * group.off;
        f64::from(past / (1.0 + group.off)) / self.longer
    }
}

/// Triangles near each other: their box and their groups
struct Cell {
    about: [f32; 6],
    groups: Range<usize>,
    /// Whether it's past a side of every eye's view
    out: bool,
    /// How far the eyes have moved and turned in all when it has to be looked at again: it may come into the view, or a
    /// group in it may come to be seen
    moved: f64,
    turned: f64,
    /// How far they had when all of it was looked at last
    looked: (f64, f64),
    /// Whether some of its groups aren't yet in the renderer's list as they're wanted
    owed: bool,
}

/// A mesh sent in groups, as it is in the renderer
pub(super) struct Sheet {
    mesh: Gd<ArrayMesh>,
    indices: Vec<(Vec<u8>, usize)>,
    pieces: Vec<Piece>,
    groups: Vec<Group>,
    cells: Vec<Cell>,
    /// Who draws it (Seen's meshes)
    pub users: Vec<usize>,
    /// How far the eyes have moved in all when a hidden group may come to be seen: no end for one that may be now
    until: Vec<f64>,
    /// Whether each group is to be sent, and whether it's in the renderer's list
    wanted: Vec<bool>,
    drawn: Vec<bool>,
    /// How many triangles there are, and how many that list has
    all: usize,
    sent: usize,
    /// Whether that list isn't yet as it's wanted
    owed: bool,
    /// Who of its users it was looked at for, each with whether it's drawn from the front only, and since which
    /// Moves::anew
    known: (Vec<(usize, bool)>, u32),
    /// The least of what its cells have
    moved: f64,
    turned: f64,
    /// The next cell to be looked at in turn
    next: usize,
}

/// What a look at all of them did: the triangles of what's drawn in groups, and those of them that are sent; and since
/// the start, the writes, their bytes and the time it took (s)
#[derive(Clone, Copy, Default)]
pub(super) struct Told {
    pub all: usize,
    pub sent: usize,
    pub writes: usize,
    pub bytes: usize,
    pub took: f64,
}

/// One that draws a mesh: which of Seen's it is, where, and whether from the front only
pub(super) type User<'a> = (usize, &'a Placed, bool);

impl Sheet {
    /// A mesh's, if it's to be sent in groups
    pub fn of(mesh: &Gd<ArrayMesh>) -> Option<Sheet> {
        let Kept { indices, groups, cells } = groups::kept(mesh)?;
        // (what the renderer keeps in order from a buffer's first write on: floor_view.rs)
        for (s, (own, wide)) in indices.iter().enumerate() {
            let first = PackedByteArray::from(&own[..*wide]);
            RenderingServer::singleton().mesh_surface_update_index_region(mesh.get_rid(), s as i32, 0, &first);
        }
        let (count, end) = (groups.len(), f64::INFINITY);
        let cell = |(about, groups)| {
            let looked = (-end, -end);
            Cell { about, groups, out: false, moved: end, turned: end, looked, owed: false }
        };
        let pieces: Vec<Piece> = groups.iter().map(|g| g.piece).collect();
        let all = pieces.iter().map(|piece| piece.count as usize / 3).sum();
        Some(Sheet {
            mesh: mesh.clone(),
            indices,
            pieces,
            groups,
            cells: cells.into_iter().map(cell).collect(),
            users: Vec::new(),
            until: vec![end; count],
            wanted: vec![true; count],
            drawn: vec![true; count],
            all,
            sent: all,
            owed: false,
            known: (Vec::new(), 0),
            moved: end,
            turned: end,
            next: 0,
        })
    }

    pub fn mesh(&self) -> &Gd<ArrayMesh> {
        &self.mesh
    }

    /// All of it sent
    pub fn whole(&mut self, told: &mut Told) {
        self.all_wanted();
        self.write(true, &mut 0, told);
    }

    /// The groups that some eye may see sent, by all its users that are drawn; `left`: the bytes for leaving others out
    pub fn look(&mut self, moves: &Moves, users: &[User], left: &mut usize, told: &mut Told) {
        self.known(moves, users);
        if moves.past(self.moved, self.turned) {
            let locals = locals(&moves.eyes, users);
            (self.moved, self.turned) = (f64::INFINITY, f64::INFINITY);
            for k in 0..self.cells.len() {
                if moves.past(self.cells[k].moved, self.cells[k].turned) {
                    self.again(k, moves, &locals);
                }
                self.least(k);
            }
        }
        if self.owed {
            self.write(true, left, told);
        }
        told.all += users.len() * self.all;
        told.sent += users.len() * self.sent;
    }

    /// Some of its cells looked at in turn, `groups` of them at the most, for what came to be hidden; for one that
    /// isn't `shown` now only by the way the groups look, with `left` bytes to write. Whether its turn is over
    pub fn turn(
        &mut self,
        moves: &Moves,
        users: &[User],
        shown: bool,
        groups: &mut usize,
        left: &mut usize,
        told: &mut Told,
    ) -> bool {
        *groups = groups.saturating_sub(MESH);
        self.known(moves, users);
        let locals = locals(&moves.eyes, users);
        while self.next < self.cells.len() && *groups > 0 {
            let k = self.next;
            self.next += 1;
            *groups = groups.saturating_sub(CELL);
            let nearer = self.nearer(k, &locals);
            let cell = &self.cells[k];
            let still = moves.moved - cell.looked.0 < 0.25 * nearer && moves.turned - cell.looked.1 < 0.25 * TURNED;
            if still && cell.out <= shown {
                continue;
            }
            *groups = groups.saturating_sub(cell.groups.len());
            self.all(k, moves, &locals, nearer, shown);
            self.least(k);
        }
        if !shown && self.owed {
            self.write(false, left, told);
        }
        let over = self.next >= self.cells.len();
        if over {
            self.next = 0;
        }
        over
    }

    /// Looked at for these from now on. What was found out is forgotten if it was for other eyes, or without one of
    /// these; it holds without some it was found out for too, but more may be hidden then
    fn known(&mut self, moves: &Moves, users: &[User]) {
        let same = self.known.1 == moves.anew;
        if same && self.known.0.iter().copied().eq(users.iter().map(|&(user, _, front)| (user, front))) {
            return;
        }
        let holds = |&(user, _, front): &User| self.known.0.iter().any(|&(own, only)| own == user && (front || !only));
        if !(same && users.iter().all(holds)) {
            (self.moved, self.turned) = (-1.0, -1.0);
            self.until.iter_mut().filter(|until| until.is_finite()).for_each(|until| *until = -1.0);
            self.cells.iter_mut().for_each(|cell| (cell.moved, cell.turned) = (-1.0, -1.0));
        }
        self.cells.iter_mut().for_each(|cell| cell.looked = (f64::NEG_INFINITY, f64::NEG_INFINITY));
        self.known = (users.iter().map(|&(user, _, front)| (user, front)).collect(), moves.anew);
    }

    fn least(&mut self, k: usize) {
        self.moved = self.moved.min(self.cells[k].moved);
        self.turned = self.turned.min(self.cells[k].turned);
    }

    /// How far the eyes may come before they're near enough to a cell for a look at all of it
    fn nearer(&self, k: usize, eyes: &[Local]) -> f64 {
        let about = &self.cells[k].about;
        let size = f64::from(about[3].max(about[4]).max(about[5]));
        let near = |eye: &Local| (NEARER * eye.away(about)).max(LEAST * size * eye.there);
        eyes.iter().map(near).fold(f64::INFINITY, f64::min)
    }

    /// Whether a cell's out of every eye's view, and by enough; `still`: to stay so
    fn outside(&mut self, k: usize, moves: &Moves, eyes: &[Local], nearer: f64, still: bool) {
        let cell = &mut self.cells[k];
        let (mut moved, mut turned) = (f64::INFINITY, f64::INFINITY);
        for eye in eyes {
            // (half of it for the eye's way, half for its turning, as far off as it may be by then)
            let (past, far) = eye.outside(&cell.about);
            moved = moved.min(0.5 * past);
            turned = turned.min(0.5 * past / (far + 0.5 * past.max(0.0)));
        }
        let (times, most) = if still { (IN, IN * TURNED) } else { (OUT, ASIDE) };
        cell.out = !eyes.is_empty() && moved > moves.off + times * nearer && turned > moves.aside + most;
        (cell.moved, cell.turned) =
            if cell.out { (moves.moved + moved, moves.turned + turned) } else { (f64::INFINITY, f64::INFINITY) };
    }

    /// Whether a group's hidden from every eye, and by enough; `still`: to stay so
    fn hide(&mut self, i: usize, moves: &Moves, eyes: &[Local], nearer: f64, still: bool) {
        let least = moves.off + if still { IN } else { OUT } * nearer;
        if moves.unlined && self.groups[i].piece.surface == 1 {
            self.until[i] = f64::MAX;
            return;
        }
        let mut hidden = if eyes.is_empty() { f64::NEG_INFINITY } else { f64::INFINITY };
        for eye in eyes {
            hidden = hidden.min(eye.hidden(&self.groups[i]));
            if hidden <= least {
                break;
            }
        }
        self.until[i] = if hidden > least { moves.moved + hidden } else { f64::INFINITY };
    }

    /// A cell looked at again as it has to be: what was hidden in it, if that no longer holds
    fn again(&mut self, k: usize, moves: &Moves, eyes: &[Local]) {
        let nearer = self.nearer(k, eyes);
        if self.cells[k].out {
            self.outside(k, moves, eyes, nearer, true);
        }
        if !self.cells[k].out {
            // (with those that have to be soon: one write for more of them)
            let soon = moves.moved + moves.off + nearer;
            for i in self.cells[k].groups.clone() {
                if self.until[i] < soon {
                    self.hide(i, moves, eyes, nearer, true);
                }
            }
        }
        self.want(k);
    }

    /// All of a cell looked at
    fn all(&mut self, k: usize, moves: &Moves, eyes: &[Local], nearer: f64, shown: bool) {
        self.cells[k].looked = (moves.moved, moves.turned);
        if shown {
            self.outside(k, moves, eyes, nearer, self.cells[k].out);
        } else {
            self.cells[k].out = false;
        }
        if !self.cells[k].out {
            for i in self.cells[k].groups.clone() {
                self.hide(i, moves, eyes, nearer, self.until[i].is_finite());
            }
        }
        self.want(k);
    }

    /// A cell's groups wanted that may be seen, and till when that holds
    fn want(&mut self, k: usize) {
        let cell = &mut self.cells[k];
        let mut moved = f64::INFINITY;
        cell.owed = false;
        for i in cell.groups.clone() {
            self.wanted[i] = !cell.out && self.until[i] == f64::INFINITY;
            cell.owed |= self.wanted[i] != self.drawn[i];
            moved = moved.min(self.until[i]);
        }
        if !cell.out {
            (cell.moved, cell.turned) = (moved, f64::INFINITY);
        }
        self.owed |= cell.owed;
    }

    fn all_wanted(&mut self) {
        let end = f64::INFINITY;
        self.until.fill(end);
        self.wanted.fill(true);
        for cell in &mut self.cells {
            (cell.out, cell.moved, cell.turned, cell.owed) = (false, end, end, true);
            cell.looked = (-end, -end);
        }
        (self.moved, self.turned, self.owed) = (end, end, true);
    }

    /// The groups that are wanted put in the renderer's list (`at_once`: whatever it takes), and the others written
    /// over, with `left` bytes for that
    fn write(&mut self, at_once: bool, left: &mut usize, told: &mut Told) {
        let mut changed = Vec::new();
        self.owed = false;
        for cell in self.cells.iter_mut().filter(|cell| cell.owed) {
            cell.owed = false;
            for i in cell.groups.clone() {
                if self.wanted[i] == self.drawn[i] {
                    continue;
                }
                let piece = &self.pieces[i];
                if self.drawn[i] || !at_once {
                    let bytes = self.indices[piece.surface as usize].1 * piece.count as usize;
                    if *left < bytes {
                        (cell.owed, self.owed) = (true, true);
                        continue;
                    }
                    *left -= bytes;
                }
                self.drawn[i] = self.wanted[i];
                let triangles = piece.count as usize / 3;
                self.sent = if self.drawn[i] { self.sent + triangles } else { self.sent - triangles };
                changed.push(i);
            }
        }
        if !changed.is_empty() {
            let sent = floor_view::send(self.mesh.get_rid(), &self.pieces, &self.drawn, &self.indices, &changed, GAP);
            told.writes += sent.0;
            told.bytes += sent.1;
        }
    }
}

/// The eyes in the space of a mesh, by each of its users. None at all if it can't be told for one
fn locals(eyes: &[Eye], users: &[User]) -> Vec<Local> {
    let each = users.iter().flat_map(|&(_, placed, front)| eyes.iter().map(move |eye| (eye, placed, front)));
    each.map(|(eye, placed, front)| Local::new(eye, placed, front)).collect::<Option<_>>().unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scene::groups::{Made, tests::round};
    use godot::builtin::{Quaternion, Vector3};

    /// Any number from 0 to 1, a new one each time
    fn any(seed: &mut u64) -> f64 {
        *seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        (*seed >> 33) as f64 / (1u64 << 31) as f64
    }

    /// An eye there, turned by this from looking along Blender's y
    fn eye(at: V3, turned: Quaternion) -> Eye {
        let axes = [Vector3::RIGHT, Vector3::UP, Vector3::BACK].map(|way| map_axes(turned * way));
        Eye { at, axes, sides: [-1.2, 0.9, -1.0, 1.1], start: 1e-3 }
    }

    /// A ball's groups, a little moved, turned and stretched in its scene, and where its triangles are there
    fn scene(front: bool, surface: u32) -> (Made, Vec<[V3; 3]>, Placed, bool) {
        let (places, indices) = round(64);
        let made = Made::new(&places, &indices, surface);
        let at = [3.0, -2.0, 1.0];
        let basis = Basis::from_quaternion(Quaternion::from_axis_angle(Vector3::new(0.6, 0.0, 0.8), 0.7))
            * Basis::from_scale(Vector3::new(0.5, 2.0, 1.0));
        let placed = Placed::new(at, Transform3D::new(basis, Vector3::new(0.3, 0.1, -0.2)));
        let there = |i: i32| {
            let own = map_axes(Transform3D::new(basis, Vector3::new(0.3, 0.1, -0.2)) * places[i as usize]);
            std::array::from_fn(|k| at[k] + own[k])
        };
        let triangles = made.indices.as_chunks::<3>().0.iter().map(|t| t.map(there)).collect();
        (made, triangles, placed, front)
    }

    /// Whether a triangle's side that's drawn can be seen from there: the one it's wound clockwise from
    fn faces(at: V3, [a, b, c]: &[V3; 3]) -> f64 {
        let less = |p: &V3, q: &V3| -> V3 { std::array::from_fn(|k| p[k] - q[k]) };
        let (u, v, w) = (less(b, a), less(c, a), less(&at, a));
        let cross = [v[1] * u[2] - v[2] * u[1], v[2] * u[0] - v[0] * u[2], v[0] * u[1] - v[1] * u[0]];
        (0..3).map(|k| cross[k] * w[k]).sum()
    }

    fn in_view(eye: &Eye, p: V3) -> bool {
        let to: V3 = std::array::from_fn(|k| p[k] - eye.at[k]);
        let [x, y, back] = eye.axes.map(|way| (0..3).map(|k| way[k] * to[k]).sum::<f64>());
        let [left, right, down, up] = eye.sides;
        back < 0.0 && (-left * back..=-right * back).contains(&x) && (-down * back..=-up * back).contains(&y)
    }

    #[test]
    fn what_is_hidden_stays_so_as_far_as_it_is_said_to() {
        let mut seed = 5;
        let mut turn = move || {
            let way =
                Vector3::new(any(&mut seed) as f32 - 0.5, any(&mut seed) as f32 - 0.5, any(&mut seed) as f32 - 0.5);
            (way.normalized(), any(&mut seed))
        };
        let (mut hidden, mut out, mut groups, mut cells) = (0, 0, 0, 0);
        for surface in [0, 1] {
            let (made, triangles, placed, front) = scene(true, surface);
            for _ in 0..40 {
                let (way, far) = turn();
                let at = map_axes(way * (0.3 + 4.0 * far as f32));
                let (axis, angle) = turn();
                let turned = Quaternion::from_axis_angle(axis, 6.0 * angle as f32);
                let here = eye(std::array::from_fn(|k| placed.at[k] + at[k]), turned);
                let local = Local::new(&here, &placed, front).unwrap();
                for g in made.groups() {
                    groups += 1;
                    let reach = local.hidden(g);
                    if reach <= 0.0 {
                        continue;
                    }
                    hidden += 1;
                    let own = (g.piece.first / 3) as usize..((g.piece.first + g.piece.count) / 3) as usize;
                    for t in &triangles[own] {
                        let (way, _) = turn();
                        let gone = map_axes(way * (0.999 * reach) as f32);
                        let sees = faces(std::array::from_fn(|k| here.at[k] + gone[k]), t);
                        assert!(if surface == 1 { sees > -1e-9 } else { sees < 1e-9 }, "{sees} after {reach}");
                    }
                }
                let mut first = 0;
                for (count, about) in made.cells() {
                    cells += 1;
                    let own = &made.groups()[first..first + count];
                    first += count;
                    let (past, far) = local.outside(about);
                    if past <= 0.0 {
                        continue;
                    }
                    out += 1;
                    // (half of it by going, half by turning, as the sheet has it)
                    let (way, _) = turn();
                    let (axis, _) = turn();
                    let gone = map_axes(way * (0.499 * past) as f32);
                    let angle = (0.499 * past / (far + 0.5 * past)) as f32;
                    let then = eye(
                        std::array::from_fn(|k| here.at[k] + gone[k]),
                        Quaternion::from_axis_angle(axis, angle) * turned,
                    );
                    for g in own {
                        let of = (g.piece.first / 3) as usize..((g.piece.first + g.piece.count) / 3) as usize;
                        assert!(triangles[of].as_flattened().iter().all(|&p| !in_view(&then, p)), "{past} past");
                    }
                }
            }
        }
        // (a stretched ball in full view has nearly half its groups turned away)
        assert!(
            4 * hidden > groups && 4 * out > cells,
            "{hidden} of {groups} hidden, {out} of {cells} out of the view"
        );
    }

    #[test]
    fn the_sums_are_never_less_than_the_eyes_have_gone() {
        let still = Quaternion::from_axis_angle(Vector3::UP, 0.0);
        let mut moves = Moves::default();
        moves.to(&[eye([0.0; 3], still)], 0.0, 0.0);
        let anew = moves.anew;
        for k in 1..=100 {
            let turned = Quaternion::from_axis_angle(Vector3::new(0.48, 0.6, 0.64), 0.01 * k as f32);
            moves.to(&[eye([0.1 * f64::from(k), 0.0, 0.0], turned)], 0.0, 0.0);
        }
        assert!(moves.moved >= 10.0 && moves.moved < 10.001 && moves.anew == anew);
        assert!(moves.turned >= 1.0 && moves.turned < 1.3, "{}", moves.turned);
        // (a step too small for the sum's digits counts still, and another lens has everything looked at again)
        let before = moves.moved;
        let turned = Quaternion::from_axis_angle(Vector3::new(0.48, 0.6, 0.64), 1.0);
        moves.to(&[eye([10.0, 1e-17, 0.0], turned)], 0.0, 0.0);
        assert!(moves.moved > before && moves.anew == anew);
        moves.to(&[Eye { sides: [-1.0, 1.0, -1.0, 1.0], ..eye([10.0, 0.0, 0.0], turned) }], 0.0, 0.0);
        assert!(moves.anew != anew && moves.moved == 0.0);
    }
}
