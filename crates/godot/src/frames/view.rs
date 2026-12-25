//! The frames' pieces outside the view left out of what's drawn. Godot culls a level's pieces a chunk at a time (a
//! MultiMesh by its box), and a chunk round the drone always touches the view: of the smooth monkey's frames'
//! triangles drawn in the headset, 47 to 77% were of pieces wholly outside both eyes' view, and leaving them out,
//! with the floor's, took a held view from 51 to 69 frames a second (22 December 2026). Here each chunk sends Godot
//! only the pieces in the view, with a margin: the picture is the same.
//!
//! The host says where the eyes are once a frame, after everything that moves the camera or the levels
//! (Frames::look()). A level's pieces are chosen again only when the view has turned or moved past what the last
//! choosing allowed for (Tested), and a chunk's instances are sent again only when a piece it lacks has come into the
//! view, or when a good share of what it draws has left it.

use super::*;

/// The margin every choosing has past the eyes' own view: for the head's pose at drawing being later than the one
/// the host gave (Godot asks the headset again as it draws), and the eyes' lenses not being the box they're taken for
pub(crate) const MARGIN: f64 = 4.0 * std::f64::consts::PI / 180.0;
/// How far ahead the view's turning is allowed for (s): the margin grows by the angle it turns in that time, up to
/// LEAD_MOST (rad). The host gives the view after everything that turns it, so only the headset's own lateness is
/// left, a few thousandths of a second between its two answers for one frame: 30 is several times that, and a
/// drone's flip (the whole view at 1,000 degrees a second, known to the frame) needn't send every chunk again.
pub(crate) const LEAD: f64 = 0.03;
pub(crate) const LEAD_MOST: f64 = 20.0 * std::f64::consts::PI / 180.0;
/// How far the view may turn before a level's pieces are chosen again (rad), and how much further a chunk's pieces
/// are sent for when it's sent: the first is what a choosing costs the processor, the second what it sends
pub(super) const TURN: f64 = 2.0 * std::f64::consts::PI / 180.0;
pub(super) const TURN_SENT: f64 = 6.0 * std::f64::consts::PI / 180.0;
/// The same for the eye's moving, in a level's pieces' mean radius
pub(super) const MOVE: f32 = 0.5;
pub(super) const MOVE_SENT: f32 = 1.0;
/// The same for the far edge of a level built out ahead (Rim), in its steps
pub(super) const EDGE: f32 = 0.25;
pub(super) const EDGE_SENT: f32 = 1.0;
/// The most chunks sent again in one frame only to drop pieces that have left the view (those sent for a piece come
/// into it are never put off)
pub(super) const TRIMS: usize = 6;

/// Both eyes' views as one: a point, the view's axes there (right, up, back: unit, the world's), the half angles
/// across and up that hold every eye's view, and how far any eye is from the point
#[derive(Clone, Copy, Debug)]
pub(crate) struct Lens {
    pub(crate) eye: [f64; 3],
    pub(crate) axes: [[f64; 3]; 3],
    pub(crate) half: [f64; 2],
    pub(crate) apart: f64,
}

fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn unit(a: [f64; 3]) -> Option<[f64; 3]> {
    let length = dot(a, a).sqrt();
    (length.is_finite() && length > 0.0).then(|| a.map(|x| x / length))
}

/// The lens of some eyes: each one's place and axes (right, up, back: any length) and the tangents of its view's half
/// angles across and up (the wider side's, of a lens off its middle). None with no eye, or one whose view isn't ahead
/// of the first's (nothing is left out then).
pub(crate) fn lens(eyes: &[([f64; 3], [[f64; 3]; 3], [f64; 2])]) -> Option<Lens> {
    let (_, first, _) = eyes.first()?;
    let axes = [unit(first[0])?, unit(first[1])?, unit(first[2])?];
    let mut eye = [0.0; 3];
    for (at, _, _) in eyes {
        for i in 0..3 {
            eye[i] += at[i] / eyes.len() as f64;
        }
    }
    let (mut tangents, mut apart) = ([0.0f64; 2], 0.0f64);
    for (at, own, tangent) in eyes {
        let own = [unit(own[0])?, unit(own[1])?, unit(own[2])?];
        if !(tangent[0] > 0.0 && tangent[1] > 0.0 && tangent[0].is_finite() && tangent[1].is_finite()) {
            return None;
        }
        // (a view's widest across and up, seen from other axes, is at one of its corners)
        for (x, y) in [(-1.0, -1.0), (-1.0, 1.0), (1.0, -1.0), (1.0, 1.0)] {
            let ray: [f64; 3] =
                std::array::from_fn(|i| x * tangent[0] * own[0][i] + y * tangent[1] * own[1][i] - own[2][i]);
            let ahead = -dot(ray, axes[2]);
            if ahead <= 1e-3 {
                return None;
            }
            tangents[0] = tangents[0].max(dot(ray, axes[0]).abs() / ahead);
            tangents[1] = tangents[1].max(dot(ray, axes[1]).abs() / ahead);
        }
        let off: [f64; 3] = std::array::from_fn(|i| at[i] - eye[i]);
        apart = apart.max(dot(off, off).sqrt());
    }
    (eye.iter().all(|x| x.is_finite()) && apart.is_finite()).then_some(Lens {
        eye,
        axes,
        half: tangents.map(f64::atan),
        apart,
    })
}

/// The angle between two views' axes (rad): how far one has turned from the other
pub(crate) fn turned(a: &[[f32; 3]; 3], b: &[[f32; 3]; 3]) -> f32 {
    let trace: f32 = (0..3).map(|i| a[i][0] * b[i][0] + a[i][1] * b[i][1] + a[i][2] * b[i][2]).sum();
    (0.5 * (trace - 1.0)).clamp(-1.0, 1.0).acos()
}

/// How fast the view turns, for the margin of what's chosen by it
#[derive(Default)]
pub(crate) struct Turning {
    last: Option<([[f32; 3]; 3], Instant)>,
    /// rad a second
    rate: f64,
}

impl Turning {
    /// The margin this frame's choosing needs (rad): it grows with how fast the view turns, the faster of the last two
    /// frames' turns. No view: none's needed, and the next one counts as a sudden turn.
    pub(crate) fn margin(&mut self, lens: Option<&Lens>) -> f64 {
        let Some(lens) = lens else {
            self.last = None;
            return MARGIN;
        };
        let axes = lens.axes.map(|a| a.map(|x| x as f32));
        let now = Instant::now();
        let rate = match self.last {
            Some((last, at)) => turned(&axes, &last) as f64 / now.duration_since(at).as_secs_f64().max(1e-3),
            None => f64::INFINITY,
        };
        let margin = MARGIN + (LEAD * rate.max(self.rate)).min(LEAD_MOST);
        (self.rate, self.last) = (rate, Some((axes, now)));
        margin
    }
}

/// A view in a level's own units: the eye, the axes (right, up, back), its half angles' cosines and sines, across and
/// up, and what a piece is kept by: within `widen` of a side, or within the angle whose sine is `sine` of it as the eye
/// sees it
#[derive(Clone, Copy)]
pub(crate) struct Sides {
    eye: [f32; 3],
    axes: [[f32; 3]; 3],
    half: [(f32, f32); 2],
    sine: f32,
    widen: f32,
}

impl Sides {
    /// The sides of a view from `eye` with `axes` (right, up, back: unit) and half angles `half`, widened by `margin`
    /// (rad) and `widen` (the level's units)
    pub(crate) fn new(eye: [f32; 3], axes: &[[f32; 3]; 3], half: [f32; 2], margin: f32, widen: f32) -> Sides {
        Sides { eye, axes: *axes, half: half.map(|h| (h.cos(), h.sin())), sine: margin.sin(), widen }
    }

    /// How far inside the side it's least inside a ball's middle is (outside: under 0), and how far it is from the eye:
    /// the same for any margins (keeps()), so a piece is measured once for all of a choosing's
    #[inline]
    fn measure(&self, ball: &[f32; 4]) -> (f32, f32) {
        let d = [ball[0] - self.eye[0], ball[1] - self.eye[1], ball[2] - self.eye[2]];
        let [x, y, back] = self.axes.map(|a| a[0] * d[0] + a[1] * d[1] + a[2] * d[2]);
        // (two sides at once, the one the middle is nearer: they're each other's mirror image)
        let side = |along: f32, (cos, sin): (f32, f32)| -cos * along.abs() - sin * back;
        let inside = side(x, self.half[0]).min(side(y, self.half[1]));
        (inside, (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt())
    }

    /// Whether a ball so measured may show: no side has it wholly outside, the margins counted
    #[inline]
    fn keeps(&self, ball: &[f32; 4], (inside, away): (f32, f32)) -> bool {
        inside >= -(ball[3] + self.widen + self.sine * away)
    }

    /// Whether a ball (its middle and radius) may show: no side has it wholly outside, the margins counted
    #[inline]
    pub(crate) fn holds(&self, ball: &[f32; 4]) -> bool {
        self.keeps(ball, self.measure(ball))
    }

    /// Whether a ball is wholly inside the view itself, no margin counted: everything in it shows
    #[inline]
    pub(super) fn within(&self, ball: &[f32; 4]) -> bool {
        self.measure(ball).0 >= ball[3]
    }
}

/// A solid's bounds for its pieces' balls: its box's middle and half sizes (its own units, the point its instance is
/// placed by counted in: the part under the ground draws the rest of a solid there), and the most the bend's
/// parabola, 4 x (1 - x), is across it
#[derive(Clone, Copy, Debug)]
pub(super) struct Bound {
    pub(super) middle: [f32; 3],
    pub(super) half: [f32; 3],
    pub(super) bend: f32,
}

impl Bound {
    /// Of a box from `low` to `high`
    pub(super) fn new(low: [f32; 3], high: [f32; 3]) -> Bound {
        let (low, high) = (low.map(|x| x.min(0.0)), [high[0].max(0.0), high[1].max(0.0), high[2].max(0.0)]);
        let parabola = |x: f32| (4.0 * x * (1.0 - x)).abs();
        let inside = if low[0] <= 0.5 && high[0] >= 0.5 { 1.0 } else { 0.0 };
        Bound {
            middle: std::array::from_fn(|i| 0.5 * (low[i] + high[i])),
            half: std::array::from_fn(|i| 0.5 * (high[i] - low[i])),
            bend: parabola(low[0]).max(parabola(high[0])).max(inside),
        }
    }

    /// The ball holding one instance of the solid: `instance` its 16 floats as sent (INSTANCE_FLOATS: a 3 x 4
    /// transform by rows, then its bend)
    pub(super) fn ball(&self, instance: &[f32]) -> [f32; 4] {
        let column = |c: usize| [instance[c], instance[4 + c], instance[8 + c]];
        let length = |v: [f32; 3]| (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
        let columns = [column(0), column(1), column(2)];
        let lengths = columns.map(length);
        let mut ball = [instance[3], instance[7], instance[11], 0.0];
        for (c, column) in columns.iter().enumerate() {
            for i in 0..3 {
                ball[i] += column[i] * self.middle[c];
            }
        }
        // The box's half diagonal where the instance's axes are square to each other (a turn and a size along each,
        // as the frames lay them), else the sum of its half sides, which holds whatever they are
        let across = |a: usize, b: usize| {
            (columns[a][0] * columns[b][0] + columns[a][1] * columns[b][1] + columns[a][2] * columns[b][2]).abs()
                <= 1e-4 * lengths[a] * lengths[b]
        };
        let sides: [f32; 3] = std::array::from_fn(|c| lengths[c] * self.half[c]);
        ball[3] = if across(0, 1) && across(0, 2) && across(1, 2) {
            (sides[0] * sides[0] + sides[1] * sides[1] + sides[2] * sides[2]).sqrt()
        } else {
            sides[0] + sides[1] + sides[2]
        };
        ball[3] += instance[12].abs() * self.bend * lengths[2];
        // (and the floats' own rounding, here and in the shader)
        ball[3] = 1.01 * ball[3] + 1e-6 * (ball[0].abs() + ball[1].abs() + ball[2].abs());
        ball
    }
}

/// The box of a MultiMesh with these instances of a mesh with the box `mesh`, as Godot works it out (its
/// _multimesh_re_create_aabb(), Transform3D::xform(AABB) and AABB::merge_with(), step for step in its floats);
/// with the spare places past them counted, which are at the origin (a write leaves some nearly always, and a box
/// that went by whether it had would go by the writes before it)
pub(super) fn whole_box(buffer: &[f32], mesh: Aabb) -> Aabb {
    let low = [mesh.position.x, mesh.position.y, mesh.position.z];
    let high = [low[0] + mesh.size.x, low[1] + mesh.size.y, low[2] + mesh.size.z];
    let mut whole: Option<([f32; 3], [f32; 3])> = None;
    let mut merge = |position: [f32; 3], size: [f32; 3]| {
        whole = Some(match whole {
            None => (position, size),
            Some((at, extent)) => {
                let mut merged = ([0.0; 3], [0.0; 3]);
                for i in 0..3 {
                    let (end, other) = (extent[i] + at[i], size[i] + position[i]);
                    merged.0[i] = if at[i] < position[i] { at[i] } else { position[i] };
                    merged.1[i] = (if end > other { end } else { other }) - merged.0[i];
                }
                merged
            }
        });
    };
    for instance in buffer.chunks_exact(INSTANCE_FLOATS) {
        let (mut least, mut most) = ([0.0f32; 3], [0.0f32; 3]);
        for i in 0..3 {
            least[i] = instance[4 * i + 3];
            most[i] = instance[4 * i + 3];
            for j in 0..3 {
                let (e, f) = (instance[4 * i + j] * low[j], instance[4 * i + j] * high[j]);
                if e < f {
                    least[i] += e;
                    most[i] += f;
                } else {
                    least[i] += f;
                    most[i] += e;
                }
            }
        }
        merge(least, std::array::from_fn(|i| most[i] - least[i]));
    }
    merge([0.0; 3], [0.0; 3]);
    let (at, extent) = whole.unwrap_or_default();
    Aabb::new(Vector3::new(at[0], at[1], at[2]), Vector3::new(extent[0], extent[1], extent[2]))
}

/// The ball holding some balls: about their box's middle
fn around(balls: &[[f32; 4]]) -> [f32; 4] {
    let (mut low, mut high) = ([f32::INFINITY; 3], [f32::NEG_INFINITY; 3]);
    for ball in balls {
        for i in 0..3 {
            low[i] = low[i].min(ball[i]);
            high[i] = high[i].max(ball[i]);
        }
    }
    let middle: [f32; 3] = std::array::from_fn(|i| 0.5 * (low[i] + high[i]));
    let radius = balls
        .iter()
        .map(|b| {
            let d = [b[0] - middle[0], b[1] - middle[1], b[2] - middle[2]];
            (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt() + b[3]
        })
        .fold(0.0, f32::max);
    [middle[0], middle[1], middle[2], radius]
}

/// A bin's pieces' balls (Bound::ball(): the level's units), in the order laid out, and the ball holding them all
#[derive(Clone, Default)]
pub(super) struct Balls {
    pub(super) each: Vec<[f32; 4]>,
    pub(super) all: [f32; 4],
}

impl Balls {
    /// Of a bin's instances (instances()): none without its solid's bounds
    pub(super) fn new(floats: &[f32], bound: Option<&Bound>) -> Balls {
        let Some(bound) = bound.filter(|_| !floats.is_empty()) else { return Balls::default() };
        let each: Vec<[f32; 4]> = floats.chunks_exact(INSTANCE_FLOATS).map(|instance| bound.ball(instance)).collect();
        let all = around(&each);
        Balls { each, all }
    }
}

/// How far out a level is drawn whose far edge goes with the drone (ahead::rim()): the pieces whose middles are within
/// `far` of the point below the drone, and how far out more are sent at a time (all the level's units)
#[derive(Clone, Copy, Debug)]
pub(crate) struct Rim {
    pub(crate) about: [f32; 3],
    pub(crate) far: f32,
    pub(crate) step: f32,
}

impl Rim {
    /// So many steps further out
    fn wider(self, steps: f32) -> Rim {
        Rim { far: self.far + steps * self.step, ..self }
    }

    fn off(&self, at: &[f32]) -> f32 {
        (0..3).map(|i| (at[i] - self.about[i]).powi(2)).sum::<f32>()
    }

    fn holds(&self, ball: &[f32; 4]) -> bool {
        self.off(ball) <= self.far * self.far
    }

    /// Whether some of the pieces, and whether all, may be within it, whose balls this one holds
    fn some(&self, all: &[f32; 4]) -> bool {
        self.off(all).sqrt() - all[3] <= self.far
    }

    fn whole(&self, all: &[f32; 4]) -> bool {
        self.off(all).sqrt() + all[3] <= self.far
    }

    /// Whether what was chosen by `last` still does for this one: nothing in this one is out of it, and it's not so much
    /// further out that a sending would leave some
    fn within(&self, last: &Rim) -> bool {
        self.off(&last.about).sqrt() + self.far <= last.far && last.far <= self.wider(EDGE_SENT).far
    }
}

/// What a choosing allowed for: the view it was made for (the level's units) and its margins. It holds while the view
/// has turned and moved, and its own margin grown, by no more than that.
#[derive(Clone, Copy)]
pub(super) struct Tested {
    eye: [f32; 3],
    axes: [[f32; 3]; 3],
    half: [f32; 2],
    /// The margin tested with (rad) and the widening (the level's units)
    margin: f32,
    widen: f32,
    rim: Option<Rim>,
}

/// The view a level is seen by this frame, in its own units: the eye, the axes, the half angles, the margin the
/// frame needs (rad) and the widening it needs (the eyes' distance from the lens's point, and the host's slack), and how
/// far out it's drawn (None: whole)
#[derive(Clone, Copy)]
pub(crate) struct Local {
    pub(crate) eye: [f32; 3],
    pub(crate) axes: [[f32; 3]; 3],
    pub(crate) half: [f32; 2],
    pub(crate) margin: f32,
    pub(crate) widen: f32,
    pub(crate) rim: Option<Rim>,
}

impl Local {
    /// Every way at once: of a level drawn out to `rim`, all of it
    pub(crate) fn everywhere(rim: Rim) -> Local {
        let axes = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
        Local { eye: rim.about, axes, half: [1.0; 2], margin: 0.0, widen: f32::INFINITY, rim: Some(rim) }
    }
}

/// A lens's view in the units of an object placed in the world (a level's node: its place and one scale, with its
/// parent's turn if any), with the margin the frame needs (rad) and the host's slack (the world's units). None if
/// the object's scale isn't one, or isn't a number.
pub(crate) fn local(lens: &Lens, placed: Transform3D, margin: f64, slack: f64) -> Option<Local> {
    let columns = [placed.basis.col_a(), placed.basis.col_b(), placed.basis.col_c()]
        .map(|c| [c.x as f64, c.y as f64, c.z as f64]);
    let lengths = columns.map(|c| (c[0] * c[0] + c[1] * c[1] + c[2] * c[2]).sqrt());
    let scale = lengths[0].min(lengths[1]).min(lengths[2]);
    let even = lengths.iter().all(|l| (l - scale).abs() <= 1e-4 * scale);
    if !(scale > 0.0 && scale.is_finite() && even) {
        return None;
    }
    let off = [
        lens.eye[0] - placed.origin.x as f64,
        lens.eye[1] - placed.origin.y as f64,
        lens.eye[2] - placed.origin.z as f64,
    ];
    let into = |v: [f64; 3], by: f64| -> [f32; 3] {
        std::array::from_fn(|c| {
            ((columns[c][0] * v[0] + columns[c][1] * v[1] + columns[c][2] * v[2]) / (lengths[c] * by)) as f32
        })
    };
    let local = Local {
        eye: into(off, scale),
        axes: lens.axes.map(|a| into(a, 1.0)),
        half: lens.half.map(|h| h as f32),
        margin: margin as f32,
        widen: ((lens.apart + slack) / scale) as f32,
        rim: None,
    };
    (local.eye.iter().all(|x| x.is_finite()) && local.widen.is_finite()).then_some(local)
}

/// Some of a bin's pieces: whether each is one, in the order written, and how many are
#[derive(Clone, Default)]
pub(super) struct Kept {
    each: Vec<bool>,
    count: usize,
}

impl Kept {
    /// None of so many
    fn none(count: usize) -> Kept {
        Kept { each: vec![false; count], count: 0 }
    }
}

/// A bin's pieces against a view: whether each is in it, its margins counted, and whether it's in what a sending keeps
#[derive(Default)]
struct Chosen {
    must: Vec<bool>,
    may: Vec<bool>,
}

impl Chosen {
    /// The pieces with these balls: `must` the view, `may` the same view with the margins a sending has. Eight at a time,
    /// nothing in it that goes one way or the other by a piece, so the compiler does them four or eight at once: a
    /// level built ahead (View Reach) is thousands, and one at a time they were 10 ns each in the cloud, three quarters
    /// of what a turn cost.
    fn choose(&mut self, balls: &[[f32; 4]], must: &Sides, may: &Sides) {
        const LANES: usize = 8;
        self.must.resize(balls.len(), false);
        self.may.resize(balls.len(), false);
        let (eights, rest) = balls.as_chunks::<LANES>();
        let (musts, must_rest) = self.must.as_chunks_mut::<LANES>();
        let (mays, may_rest) = self.may.as_chunks_mut::<LANES>();
        for ((balls, musts), mays) in eights.iter().zip(musts).zip(mays) {
            let (mut inside, mut away) = ([0.0; LANES], [0.0; LANES]);
            for i in 0..LANES {
                (inside[i], away[i]) = must.measure(&balls[i]);
            }
            *musts = std::array::from_fn(|i| must.keeps(&balls[i], (inside[i], away[i])));
            *mays = std::array::from_fn(|i| may.keeps(&balls[i], (inside[i], away[i])));
        }
        for ((ball, must_be), may_be) in rest.iter().zip(must_rest).zip(may_rest) {
            let measured = must.measure(ball);
            (*must_be, *may_be) = (must.keeps(ball, measured), may.keeps(ball, measured));
        }
    }

    /// Of those chosen (choose()), the ones `rim` holds: with the margins, those further than each allows let go
    fn trim(&mut self, balls: &[[f32; 4]], rim: &Rim) {
        let (must, may) = (rim.wider(EDGE), rim.wider(EDGE_SENT));
        for ((ball, must_be), may_be) in balls.iter().zip(&mut self.must).zip(&mut self.may) {
            (*must_be, *may_be) = (*must_be & must.holds(ball), *may_be & may.holds(ball));
        }
    }

    /// How many are in the view, whether one of them isn't among those sent (`kept`; None: all of them were), and how
    /// many of those sent a sending now wouldn't keep
    fn against(&self, kept: Option<&Kept>) -> (usize, bool, usize) {
        fn count(each: impl Iterator<Item = bool>) -> usize {
            each.map(u32::from).sum::<u32>() as usize
        }
        let inside = count(self.must.iter().copied());
        let Some(kept) = kept else { return (inside, false, count(self.may.iter().map(|may| !may))) };
        let lacked = count(self.must.iter().zip(&kept.each).map(|(must, sent)| must & !sent));
        let left = count(self.may.iter().zip(&kept.each).map(|(may, sent)| !may & sent));
        (inside, lacked > 0, left)
    }

    /// The pieces to send (None: all)
    fn kept(&self) -> Option<Kept> {
        let count = self.may.iter().filter(|&&may| may).count();
        (count < self.may.len()).then(|| Kept { each: self.may.clone(), count })
    }
}

/// What a level object's chunks draw of what's written in them
#[derive(Default)]
pub(super) struct Seen {
    /// Each bin's pieces' balls, and their mean radius over the bins
    balls: Vec<Balls>,
    radius: f32,
    /// The pieces each bin's MultiMesh has been sent (None: all of them), and whether a write waits to be sent (look()
    /// sends it: the pieces in the view alone)
    kept: Vec<Option<Kept>>,
    waiting: Vec<bool>,
    any_waiting: bool,
    /// Whether each bin is to be drawn at all (write()'s and dress()'s say), and whether nothing of it is in the view
    /// (none of its instances drawn then: draw())
    pub(super) shown: Vec<bool>,
    out: Vec<bool>,
    last: Option<Tested>,
    /// Where an eye was last looked for among the pieces' solids, and how far it was from any (inside.rs)
    pub(super) away: Option<([f32; 3], f32)>,
}

/// What a look did, for the stats: the pieces written in the levels shown and those sent to be drawn, the chunks
/// sent again and their floats, the levels whose pieces were chosen again
#[derive(Default, Clone, Copy)]
pub(super) struct Looked {
    pub(super) written: usize,
    pub(super) drawn: usize,
    pub(super) sends: usize,
    pub(super) floats: usize,
    pub(super) chosen: usize,
    /// The levels drawn from both sides (inside.rs)
    pub(super) open: usize,
}

impl Seen {
    pub(super) fn new(bins: usize) -> Seen {
        Seen {
            balls: vec![Balls::default(); bins],
            radius: 0.0,
            kept: vec![None; bins],
            waiting: vec![false; bins],
            any_waiting: false,
            shown: vec![false; bins],
            out: vec![false; bins],
            last: None,
            away: None,
        }
    }

    /// A bin written anew: its pieces' balls; `waiting`, its instances not sent yet
    pub(super) fn wrote(&mut self, b: usize, balls: Balls, waiting: bool) {
        self.kept[b] = None;
        self.waiting[b] = waiting && !balls.each.is_empty();
        self.balls[b] = balls;
        self.any_waiting |= self.waiting[b];
        self.out[b] = false;
        self.last = None;
        self.away = None;
    }

    /// The level's bins all written: their pieces' mean radius
    pub(super) fn wrote_all(&mut self) {
        let (sum, count) = (self.balls.iter().flat_map(|balls| &balls.each))
            .fold((0.0f64, 0usize), |(sum, count), ball| (sum + ball[3] as f64, count + 1));
        self.radius = if count > 0 { (sum / count as f64) as f32 } else { 0.0 };
    }

    pub(super) fn clear(&mut self) {
        *self = Seen::new(self.balls.len());
    }

    /// Whether any bin has been sent less than what's written in it, or is hidden as out of the view
    fn partly(&self) -> bool {
        self.kept.iter().any(Option::is_some) || self.out.iter().any(|&out| out)
    }

    /// A bin's pieces' balls, in the order written, and the ball holding them all
    pub(super) fn balls(&self, b: usize) -> (&[[f32; 4]], &[f32; 4]) {
        (&self.balls[b].each, &self.balls[b].all)
    }

    /// How many of a bin's pieces its MultiMesh has been sent
    fn sent(&self, b: usize) -> usize {
        self.kept[b].as_ref().map_or(self.balls[b].each.len(), |kept| kept.count)
    }
}

/// A bin's chunk shown or not, as write() and dress() say
pub(super) fn show(slot: &mut Slot, b: usize, shown: bool) {
    slot.seen.shown[b] = shown;
    if slot.chunks[b].is_visible() != shown {
        slot.chunks[b].set_visible(shown);
    }
}

/// A bin with nothing in the view draws none of its instances, and one with something those it was sent. Its chunk
/// stays among what Godot draws either way, at its box as written (whole_box()): Godot's order for chunks of one
/// mesh at one distance goes by the whole list of them, and with a chunk taken out, which of two faces in one place
/// was drawn changed at a pixel here and there (13 to 25 of 359 views of the smooth monkey, 22 December 2026).
fn draw(slot: &mut Slot, b: usize) {
    let count = if slot.seen.out[b] { 0 } else { slot.seen.sent(b) };
    if let Some(mut multimesh) = slot.chunks[b].get_multimesh() {
        multimesh.set_visible_instance_count(count as i32);
    }
}

/// How many instances a MultiMesh that holds `capacity` is to hold for `count` of them: what it holds while that's
/// enough and not twice too many, as setting it makes its buffer anew; else a quarter more than are sent. The whole
/// buffer goes to the GPU with every send, spare places and all: with room for twice what the level has, as before 25
/// December 2026, four times what's in the view did, 100 kB a frame as the view turned.
fn room(capacity: usize, count: usize) -> usize {
    if count <= capacity && capacity <= 2 * count + 32 { capacity } else { (count + count / 4).next_multiple_of(16) }
}

/// A bin's MultiMesh sent the pieces `kept` of what's written in it (None: all)
pub(super) fn send(slot: &mut Slot, b: usize, kept: Option<Kept>, looked: &mut Looked) {
    slot.seen.waiting[b] = false;
    let Some(mut multimesh) = slot.chunks[b].get_multimesh() else { return };
    let count = kept.as_ref().map_or(slot.counts[b], |kept| kept.count);
    let capacity = room(slot.capacity[b], count);
    if capacity != slot.capacity[b] {
        multimesh.set_instance_count(capacity as i32);
        slot.capacity[b] = capacity;
    }
    multimesh.set_visible_instance_count(count as i32);
    if count > 0 {
        let mut buffer = PackedFloat32Array::new();
        buffer.resize(capacity * INSTANCE_FLOATS);
        let (from, to) = (&slot.written[b], buffer.as_mut_slice());
        match &kept {
            None => to[..from.len()].copy_from_slice(from),
            Some(kept) => {
                let from = from.chunks_exact(INSTANCE_FLOATS).zip(&kept.each).filter(|(_, kept)| **kept);
                for (to, (from, _)) in to.chunks_exact_mut(INSTANCE_FLOATS).zip(from) {
                    to.copy_from_slice(from);
                }
            }
        }
        multimesh.set_buffer(&buffer);
    }
    looked.sends += 1;
    looked.floats += capacity * INSTANCE_FLOATS;
    slot.seen.kept[b] = kept;
}

/// A bin sent again as it last was (remesh(): its MultiMesh emptied for another mesh); one whose write still waits
/// is left to look()
pub(super) fn resend(slot: &mut Slot, b: usize) {
    if slot.seen.waiting[b] {
        return;
    }
    let kept = slot.seen.kept[b].take();
    send(slot, b, kept, &mut Looked::default());
    if slot.seen.out[b] {
        draw(slot, b);
    }
}

/// How a level object is looked at: by a view; hidden (left as it is till it shows: a level built before its time is
/// sent then, its pieces in the view alone); or whole, everything written drawn (no view given)
pub(super) enum Look<'a> {
    View(&'a Local),
    Hidden,
    Whole,
}

/// A level object's chunks brought to the view. `trims` is how many chunks may still be sent again this frame only
/// to drop pieces.
pub(super) fn look(slot: &mut Slot, by: Look, trims: &mut usize, looked: &mut Looked) {
    let bins = slot.chunks.len();
    let view = match by {
        Look::View(view) => view,
        // (a view chooses anew after either)
        Look::Hidden => {
            slot.seen.last = None;
            return;
        }
        Look::Whole => {
            if slot.seen.any_waiting || slot.seen.last.is_some() || slot.seen.partly() {
                for b in 0..bins {
                    if slot.counts[b] == 0 {
                        continue;
                    }
                    if slot.seen.waiting[b] || slot.seen.kept[b].is_some() {
                        send(slot, b, None, looked);
                    }
                    if slot.seen.out[b] {
                        slot.seen.out[b] = false;
                        draw(slot, b);
                    }
                }
                slot.seen.any_waiting = false;
            }
            slot.seen.last = None;
            return;
        }
    };
    // Whether the last choosing still holds: the view within what it allowed for
    let holds = !slot.seen.any_waiting
        && slot.seen.last.is_some_and(|last| {
            let moved = (0..3).map(|i| (view.eye[i] - last.eye[i]).powi(2)).sum::<f32>().sqrt();
            turned(&view.axes, &last.axes) + view.margin <= last.margin
                // (twice: a move also changes how far each piece is, which the margin's angle is counted over)
                && 2.0 * moved + view.widen <= last.widen
                && view.half[0] <= last.half[0]
                && view.half[1] <= last.half[1]
                && match (&view.rim, &last.rim) {
                    (Some(rim), Some(last)) => rim.within(last),
                    (rim, last) => rim.is_none() && last.is_none(),
                }
        });
    if holds {
        return;
    }
    looked.chosen += 1;
    let (margin, widen) = (view.margin + TURN as f32, view.widen + MOVE * slot.seen.radius);
    let must = Sides::new(view.eye, &view.axes, view.half, margin, widen);
    let may =
        Sides::new(view.eye, &view.axes, view.half, margin + TURN_SENT as f32, widen + MOVE_SENT * slot.seen.radius);
    let mut chosen = Chosen::default();
    for b in 0..bins {
        let count = slot.counts[b];
        if count == 0 || slot.seen.balls[b].each.len() != count {
            continue;
        }
        let waiting = slot.seen.waiting[b];
        let was_out = slot.seen.out[b];
        let all = slot.seen.balls[b].all;
        let rim = view.rim.map(|rim| rim.wider(EDGE));
        if !must.holds(&all) || rim.is_some_and(|rim| !rim.some(&all)) {
            // Nothing of it in the view: none of it drawn, and nothing sent till something is
            if waiting {
                slot.seen.waiting[b] = false;
                slot.seen.kept[b] = Some(Kept::none(count));
            }
            slot.seen.out[b] = true;
        } else if must.within(&all) && rim.is_none_or(|rim| rim.whole(&all)) {
            if waiting || slot.seen.kept[b].is_some() {
                send(slot, b, None, looked);
            }
            slot.seen.out[b] = false;
        } else {
            // A piece at a time: whether one in the view isn't among those sent, how many are in it, and how many of
            // those sent are past even what a sending keeps (`left`)
            chosen.choose(&slot.seen.balls[b].each, &must, &may);
            if let Some(rim) = &view.rim {
                chosen.trim(&slot.seen.balls[b].each, rim);
            }
            let (inside, need, left) = chosen.against(slot.seen.kept[b].as_ref());
            let sent = slot.seen.sent(b);
            if inside == 0 {
                if waiting {
                    slot.seen.waiting[b] = false;
                    slot.seen.kept[b] = Some(Kept::none(count));
                }
                slot.seen.out[b] = true;
            } else if need || waiting {
                send(slot, b, chosen.kept(), looked);
                slot.seen.out[b] = false;
            } else {
                // (an eighth of those sent have left the view: sent again without them, a few chunks a frame)
                if *trims > 0 && left > 8 + sent / 8 {
                    send(slot, b, chosen.kept(), looked);
                    *trims -= 1;
                }
                slot.seen.out[b] = false;
            }
        }
        if slot.seen.out[b] != was_out || (waiting && slot.seen.out[b]) {
            draw(slot, b);
        }
    }
    slot.seen.any_waiting = false;
    slot.seen.last = Some(Tested {
        eye: view.eye,
        axes: view.axes,
        half: view.half,
        margin,
        widen: view.widen + MOVE * slot.seen.radius,
        rim: view.rim.map(|rim| rim.wider(EDGE)),
    });
}

/// A test's check of look(), a piece at a time with nothing remembered: how many pieces this frame's view holds
/// (its own margins, none of the choosing's) that the level's chunks don't draw: 0, always
pub(super) fn missed(slot: &Slot, view: &Local) -> usize {
    let needed = Sides::new(view.eye, &view.axes, view.half, view.margin, view.widen);
    let mut missed = 0;
    for b in 0..slot.chunks.len() {
        if slot.counts[b] == 0 || !slot.seen.shown[b] {
            continue;
        }
        let drawn = |ball: &[f32; 4]| view.rim.is_none_or(|rim| rim.holds(ball));
        let held = slot.seen.balls[b].each.iter().enumerate().filter(|(_, ball)| needed.holds(ball) && drawn(ball));
        missed += match &slot.seen.kept[b] {
            _ if slot.seen.out[b] || slot.seen.waiting[b] => held.count(),
            None => 0,
            Some(kept) => held.filter(|(i, _)| !kept.each[*i]).count(),
        };
    }
    missed
}

/// One eye's own view for a test's check of it (eye_missed()): its four sides as planes in a level's own units,
/// each [a, b, c, d] with a x + b y + c z + d >= 0 inside and (a, b, c) unit. Made straight from what the host gave,
/// by none of the choosing's working: the eye's place and axes as columns (any lengths), its projection's rows, and
/// the level's node's columns and place. None if the eye's axes or the level's are flat.
pub(crate) fn eye_planes(
    origin: [f64; 3],
    basis: [[f64; 3]; 3],
    lens: [[f64; 4]; 4],
    placed: [[f64; 3]; 3],
    at: [f64; 3],
) -> Option<[[f64; 4]; 4]> {
    let [a, b, c] = basis;
    let cross =
        |u: [f64; 3], v: [f64; 3]| [u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0]];
    let volume = dot(a, cross(b, c));
    if !(volume.is_finite() && volume != 0.0) {
        return None;
    }
    // The rows of the axes' inverse: a point of the world, less the eye's place, into the eye's own
    let rows = [cross(b, c), cross(c, a), cross(a, b)].map(|r| r.map(|x| x / volume));
    let off: [f64; 3] = std::array::from_fn(|i| at[i] - origin[i]);
    let moved = rows.map(|r| dot(r, off));
    let turned: [[f64; 3]; 3] = std::array::from_fn(|r| std::array::from_fn(|c| dot(rows[r], placed[c])));
    let mut planes = [[0.0; 4]; 4];
    for (plane, (row, sign)) in planes.iter_mut().zip([(0, 1.0), (0, -1.0), (1, 1.0), (1, -1.0)]) {
        // (in the eye's own: w + x >= 0, w - x >= 0, w + y >= 0, w - y >= 0)
        let own: [f64; 4] = std::array::from_fn(|i| lens[3][i] + sign * lens[row][i]);
        let normal: [f64; 3] = std::array::from_fn(|c| (0..3).map(|r| own[r] * turned[r][c]).sum());
        let length = dot(normal, normal).sqrt();
        if !(length.is_finite() && length > 0.0) {
            return None;
        }
        let d = own[0] * moved[0] + own[1] * moved[1] + own[2] * moved[2] + own[3];
        *plane = [normal[0] / length, normal[1] / length, normal[2] / length, d / length];
    }
    Some(planes)
}

/// Whether a ball (its middle and radius) comes into a view of eye_planes()'s: the distance from its middle to the
/// view, exactly. Within its radius of every side isn't enough: a big ball beside or behind the eye can be, and no
/// point of the view in it (the floor's balls, wider than they are far, in a fast dive: 22 December 2026). A view's
/// nearest point to a ball's middle is the middle itself, or its foot on a side or on an edge two sides meet in, or
/// the eye: the nearest of those that are in the view
pub(crate) fn eye_reaches(planes: &[[f64; 4]; 4], ball: &[f32; 4]) -> bool {
    let (at, radius) = ([ball[0] as f64, ball[1] as f64, ball[2] as f64], ball[3] as f64);
    let heights = planes.map(|p| p[0] * at[0] + p[1] * at[1] + p[2] * at[2] + p[3]);
    if heights.iter().any(|h| *h < -radius) {
        return false;
    }
    if heights.iter().all(|h| *h >= 0.0) {
        return true;
    }
    let normals = planes.map(|p| [p[0], p[1], p[2]]);
    let cross =
        |u: [f64; 3], v: [f64; 3]| [u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0]];
    // A step from the middle, if it ends in the view (to rounding: a foot on a side is on it only so nearly; counted
    // in when in doubt)
    let slip = 1e-9 * (radius + heights.iter().fold(0.0f64, |most, h| most.max(h.abs())));
    let near = |step: [f64; 3]| {
        dot(step, step) <= radius * radius && (0..4).all(|i| heights[i] + dot(normals[i], step) >= -slip)
    };
    for i in 0..4 {
        if near(normals[i].map(|x| -heights[i] * x)) {
            return true;
        }
    }
    // (sides 0 and 1 face each other, and 2 and 3: a view's edges are where one of each meet)
    for (i, j) in [(0, 2), (0, 3), (1, 2), (1, 3)] {
        let along = dot(normals[i], normals[j]);
        let square = 1.0 - along * along;
        let (a, b) = ((along * heights[j] - heights[i]) / square, (along * heights[i] - heights[j]) / square);
        if near(std::array::from_fn(|k| a * normals[i][k] + b * normals[j][k])) {
            return true;
        }
    }
    // The eye: where three of the sides meet
    let volume = dot(normals[0], cross(normals[1], normals[2]));
    let (a, b, c) = (cross(normals[1], normals[2]), cross(normals[2], normals[0]), cross(normals[0], normals[1]));
    let eye: [f64; 3] = std::array::from_fn(|k| -(heights[0] * a[k] + heights[1] * b[k] + heights[2] * c[k]) / volume);
    dot(eye, eye) <= radius * radius
}

/// A test's check of one eye by itself: the pieces of a level whose balls reach into that eye's view (no margin at
/// all), and those of them its chunks don't draw: 0, always
pub(super) fn eye_missed(slot: &Slot, planes: &[[f64; 4]; 4]) -> (usize, usize) {
    let (mut held, mut missed) = (0, 0);
    for b in 0..slot.chunks.len() {
        if slot.counts[b] == 0 || !slot.seen.shown[b] {
            continue;
        }
        for (i, ball) in slot.seen.balls[b].each.iter().enumerate() {
            if !eye_reaches(planes, ball) || slot.rim.is_some_and(|rim| !rim.holds(ball)) {
                continue;
            }
            held += 1;
            let drawn = !slot.seen.out[b]
                && !slot.seen.waiting[b]
                && slot.seen.kept[b].as_ref().is_none_or(|kept| kept.each[i]);
            missed += usize::from(!drawn);
        }
    }
    (held, missed)
}

/// The pieces a level object's chunks draw now, and those written in them
pub(super) fn count(slot: &Slot, looked: &mut Looked) {
    for b in 0..slot.chunks.len() {
        if slot.counts[b] == 0 || !slot.seen.shown[b] {
            continue;
        }
        looked.written += slot.counts[b];
        if !slot.seen.out[b] {
            looked.drawn += slot.seen.sent(b);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const AXES: [[f32; 3]; 3] = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];

    fn degrees(d: f64) -> f32 {
        d.to_radians() as f32
    }

    /// A lens off its middle as a projection's rows: the tangents of its left, right, lower and upper sides
    fn rows(left: f64, right: f64, down: f64, up: f64) -> [[f64; 4]; 4] {
        [
            [2.0 / (right - left), 0.0, (right + left) / (right - left), 0.0],
            [0.0, 2.0 / (up - down), (up + down) / (up - down), 0.0],
            [0.0, 0.0, -1.0, -0.1],
            [0.0, 0.0, -1.0, 0.0],
        ]
    }

    const PLAIN: [[f64; 3]; 3] = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];

    #[test]
    fn an_eyes_own_planes_are_its_lens_off_the_middle() {
        // (wider to the right and down, the eye half a unit to the right; the level's node twice the size, moved)
        let planes = eye_planes(
            [0.5, 0.0, 0.0],
            PLAIN,
            rows(-0.5, 2.0, -1.5, 1.0),
            PLAIN.map(|c| c.map(|x| 2.0 * x)),
            [0.0, 0.0, 1.0],
        )
        .unwrap();
        let inside = |p: [f64; 3], r: f64| planes.iter().all(|s| s[0] * p[0] + s[1] * p[1] + s[2] * p[2] + s[3] >= -r);
        // (the node's own point p is the world's 2 p + (0, 0, 1): ten ahead of the eye is z = -5.5 there)
        assert!(inside([0.25, 0.0, -5.5], 0.0));
        assert!(inside([0.25 + 0.5 * 19.9, 0.0, -5.5], 0.0) && !inside([0.25 + 0.5 * 20.1, 0.0, -5.5], 0.0));
        assert!(inside([0.25 - 0.5 * 4.9, 0.0, -5.5], 0.0) && !inside([0.25 - 0.5 * 5.1, 0.0, -5.5], 0.0));
        assert!(inside([0.25, -0.5 * 14.9, -5.5], 0.0) && !inside([0.25, -0.5 * 15.1, -5.5], 0.0));
        assert!(inside([0.25, 0.5 * 9.9, -5.5], 0.0) && !inside([0.25, 0.5 * 10.1, -5.5], 0.0));
        assert!(inside([0.25 - 0.5 * 5.1, 0.0, -5.5], 0.1) && !inside([0.25, 0.0, 5.0], 1.0));
    }

    #[test]
    fn what_either_eye_sees_the_one_view_of_both_holds() {
        // Two eyes apart, each lens wider outward and down, the second turned a little: any ball an eye's own planes
        // reach is held by the view made of both, with no margin but the eyes' distance from its point
        let turn = 0.05f64;
        let eyes = [
            ([-0.4, 0.0, 0.0], PLAIN, rows(-1.4, 0.85, -1.35, 0.95)),
            (
                [0.4, 0.1, 0.0],
                [[turn.cos(), 0.0, -turn.sin()], [0.0, 1.0, 0.0], [turn.sin(), 0.0, turn.cos()]],
                rows(-0.85, 1.4, -1.35, 0.95),
            ),
        ];
        let given: Vec<_> = eyes
            .iter()
            .map(|(at, axes, lens)| {
                (*at, *axes, [(1.0 + lens[0][2].abs()) / lens[0][0].abs(), (1.0 + lens[1][2].abs()) / lens[1][1].abs()])
            })
            .collect();
        let lens = lens(&given).unwrap();
        let sides = Sides::new(
            lens.eye.map(|x| x as f32),
            &lens.axes.map(|a| a.map(|x| x as f32)),
            lens.half.map(|h| h as f32),
            0.0,
            lens.apart as f32 + 1e-3,
        );
        let mut seed = 12345u64;
        let mut random = move || {
            seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            (seed >> 33) as f64 / (1u64 << 31) as f64
        };
        let (mut reached, mut outside) = (0, 0);
        for _ in 0..200_000 {
            let far = 0.5 + 40.0 * random() * random();
            let ball = [
                far * (2.0 * random() - 1.0),
                far * (2.0 * random() - 1.0),
                far * (2.0 * random() - 1.0),
                // (a frame's piece's, and as wide as it is far: the floor's)
                if random() < 0.5 { 0.3 * random() } else { far * random() },
            ];
            let by_an_eye = eyes.iter().any(|(at, axes, rows)| {
                let planes = eye_planes(*at, *axes, *rows, PLAIN, [0.0; 3]).unwrap();
                eye_reaches(&planes, &ball.map(|x| x as f32))
            });
            if by_an_eye {
                reached += 1;
                assert!(sides.holds(&ball.map(|x| x as f32)), "{ball:?}");
            } else {
                outside += usize::from(!sides.holds(&ball.map(|x| x as f32)));
            }
        }
        assert!(reached > 10_000 && outside > 10_000, "{reached} {outside}");
    }

    #[test]
    fn a_ball_reaches_an_eyes_view_where_a_point_of_the_view_is_in_it() {
        // Against the view's own points: the nearest to the ball on each of 81 x 81 lines from the eye, its corners'
        // among them. A ball one of them is in reaches; one that reaches has one in it, or as near as lines are apart
        let planes = eye_planes([0.0; 3], PLAIN, rows(-1.4, 0.85, -1.35, 0.95), PLAIN, [0.0; 3]).unwrap();
        let mut seed = 777u64;
        let mut random = move || {
            seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            (seed >> 33) as f64 / (1u64 << 31) as f64
        };
        let mut lines = Vec::new();
        for i in 0..=80 {
            for j in 0..=80 {
                let (x, y) = (-1.4 + 2.25 * i as f64 / 80.0, -1.35 + 2.3 * j as f64 / 80.0);
                lines.push(unit([x, y, -1.0]).unwrap());
            }
        }
        let (mut reached, mut missed, mut only_sides) = (0, 0, 0);
        for _ in 0..10_000 {
            let at = [0, 1, 2].map(|_| 10.0 * (2.0 * random() - 1.0));
            let far = dot(at, at).sqrt();
            let radius = 1.1 * far * random();
            let ball = [at[0] as f32, at[1] as f32, at[2] as f32, radius as f32];
            let nearest = lines
                .iter()
                .map(|line| {
                    let along = dot(at, *line).max(0.0);
                    let off: [f64; 3] = std::array::from_fn(|k| at[k] - along * line[k]);
                    dot(off, off).sqrt()
                })
                .fold(f64::INFINITY, f64::min);
            let reaches = eye_reaches(&planes, &ball);
            if nearest <= radius - 1e-5 * far {
                assert!(reaches, "{ball:?}: a point of the view {nearest} from its middle");
            }
            if nearest > radius + 0.03 * far {
                assert!(!reaches, "{ball:?}: no point of the view nearer than {nearest}");
            }
            reached += usize::from(reaches);
            missed += usize::from(!reaches);
            let sides = planes.iter().all(|p| p[0] * at[0] + p[1] * at[1] + p[2] * at[2] + p[3] >= -radius);
            only_sides += usize::from(sides && !reaches);
        }
        assert!(reached > 500 && missed > 500 && only_sides > 50, "{reached} {missed} {only_sides}");
    }

    #[test]
    fn a_ball_is_held_by_the_view_it_touches() {
        let sides = Sides::new([0.0; 3], &AXES, [degrees(45.0), degrees(30.0)], 0.0, 0.0);
        // Straight ahead (the view looks down -z), and behind
        assert!(sides.holds(&[0.0, 0.0, -10.0, 0.1]));
        assert!(!sides.holds(&[0.0, 0.0, 10.0, 0.1]));
        // Past the right side (45 degrees: x = 10 at z = -10), by more than its radius and by less
        assert!(!sides.holds(&[11.0, 0.0, -10.0, 0.5]));
        assert!(sides.holds(&[11.0, 0.0, -10.0, 0.8]));
        // Over the top (30 degrees: y = 5.77)
        assert!(!sides.holds(&[0.0, 7.0, -10.0, 0.5]));
        assert!(sides.holds(&[0.0, 6.0, -10.0, 0.5]));
        // Wholly inside, and not when it crosses a side
        assert!(sides.within(&[0.0, 0.0, -10.0, 1.0]));
        assert!(!sides.within(&[9.5, 0.0, -10.0, 1.0]));
    }

    #[test]
    fn the_margins_hold_what_a_turned_or_moved_view_sees() {
        // Every point a view sees after turning up to 5 degrees about any axis and moving up to 0.3 any way is held
        // by the first view's sides widened by those
        let half = [degrees(50.0), degrees(40.0)];
        let wide = Sides::new([0.0; 3], &AXES, half, degrees(5.0), 0.3);
        let mut state = 12345u64;
        let mut random = move || {
            state = state.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            ((state >> 33) as f64 / (1u64 << 31) as f64) as f32
        };
        let mut seen = 0;
        for _ in 0..20000 {
            // (a turn: about a random axis by up to 5 degrees)
            let axis = unit([random() as f64 - 0.5, random() as f64 - 0.5, random() as f64 - 0.5]).unwrap();
            let angle = (5.0f64).to_radians() * random() as f64;
            let turn = |v: [f32; 3]| -> [f32; 3] {
                let v = v.map(|x| x as f64);
                let (sin, cos) = angle.sin_cos();
                let cross =
                    [axis[1] * v[2] - axis[2] * v[1], axis[2] * v[0] - axis[0] * v[2], axis[0] * v[1] - axis[1] * v[0]];
                let along = dot(axis, v);
                std::array::from_fn(|i| (v[i] * cos + cross[i] * sin + axis[i] * along * (1.0 - cos)) as f32)
            };
            let axes = [turn(AXES[0]), turn(AXES[1]), turn(AXES[2])];
            assert!(turned(&axes, &AXES) <= degrees(5.0) + 1e-4);
            let step = unit([random() as f64 - 0.5, random() as f64 - 0.5, random() as f64 - 0.5]).unwrap();
            let moved = 0.3 * random();
            let eye: [f32; 3] = std::array::from_fn(|i| step[i] as f32 * moved);
            let view = Sides::new(eye, &axes, half, 0.0, 0.0);
            let point = [40.0 * (random() - 0.5), 40.0 * (random() - 0.5), 40.0 * (random() - 0.5), 0.0];
            if view.holds(&point) {
                seen += 1;
                assert!(wide.holds(&point), "{point:?} seen from {eye:?} {axes:?}");
            }
        }
        assert!(seen > 2000);
    }

    #[test]
    fn pieces_chosen_eight_at_a_time_are_those_the_view_holds() {
        let mut state = 12345u64;
        let mut random = move || {
            state = state.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            ((state >> 33) as f64 / (1u64 << 31) as f64) as f32
        };
        let sides =
            |margin: f64| Sides::new([0.1, -0.2, 0.3], &AXES, [degrees(50.0), degrees(40.0)], degrees(margin), 0.3);
        let (must, may) = (sides(6.0), sides(12.0));
        let mut chosen = Chosen::default();
        // (fewer the second time than the first: nothing of the first left)
        for count in [2005, 1003] {
            let balls: Vec<[f32; 4]> =
                (0..count).map(|_| [30.0 * (random() - 0.5), 30.0 * (random() - 0.5), random() - 9.0, 0.6]).collect();
            chosen.choose(&balls, &must, &may);
            let held = |sides: &Sides| balls.iter().map(|ball| sides.holds(ball)).collect::<Vec<bool>>();
            assert_eq!((&chosen.must, &chosen.may), (&held(&must), &held(&may)));
            let kept = chosen.kept().expect("some are outside");
            let counts = [&chosen.must, &chosen.may].map(|each| each.iter().filter(|&&held| held).count());
            assert!(0 < counts[0] && counts[0] < counts[1] && counts[1] < count);
            assert_eq!((&kept.each, kept.count), (&chosen.may, counts[1]));
            // Sent just those, all of them, or none
            assert_eq!(chosen.against(Some(&kept)), (counts[0], false, 0));
            assert_eq!(chosen.against(None), (counts[0], false, count - counts[1]));
            assert_eq!(chosen.against(Some(&Kept::none(count))), (counts[0], true, 0));
        }
    }

    #[test]
    fn two_eyes_make_one_lens() {
        let axes = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
        // The headset's: 6.4 cm apart, each 54 degrees across at its wider side and 50 up
        let tangent = [(54.0f64).to_radians().tan(), (50.0f64).to_radians().tan()];
        let both = lens(&[([-0.032, 1.0, 0.0], axes, tangent), ([0.032, 1.0, 0.0], axes, tangent)]).unwrap();
        assert!((both.eye[0]).abs() < 1e-12 && (both.eye[1] - 1.0).abs() < 1e-12);
        assert!((both.half[0].to_degrees() - 54.0).abs() < 1e-9 && (both.half[1].to_degrees() - 50.0).abs() < 1e-9);
        assert!((both.apart - 0.032).abs() < 1e-12);
        // An eye turned 10 degrees outward widens it by that much across
        let (sin, cos) = (10.0f64).to_radians().sin_cos();
        let out = [[cos, 0.0, -sin], [0.0, 1.0, 0.0], [sin, 0.0, cos]];
        let canted = lens(&[([-0.032, 1.0, 0.0], axes, tangent), ([0.032, 1.0, 0.0], out, tangent)]).unwrap();
        assert!((canted.half[0].to_degrees() - 64.0).abs() < 1e-6, "{}", canted.half[0].to_degrees());
        assert!(canted.half[1].to_degrees() >= 50.0);
        // No eyes, or one looking the other way: no lens
        assert!(lens(&[]).is_none());
        let back = [[-1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, -1.0]];
        assert!(lens(&[([0.0; 3], axes, tangent), ([0.0; 3], back, tangent)]).is_none());
    }

    #[test]
    fn a_chunks_box_is_everything_written_in_it() {
        // Two instances of a unit box: one as it is at (1, 2, 3), one turned a quarter about z and doubled at (-4, 0, 0)
        let mesh = Aabb::new(Vector3::new(0.0, 0.0, 0.0), Vector3::new(1.0, 1.0, 1.0));
        let mut buffer = vec![1.0, 0.0, 0.0, 1.0, 0.0, 1.0, 0.0, 2.0, 0.0, 0.0, 1.0, 3.0, 0.0, 0.0, 0.0, 0.0];
        buffer.extend([0.0, -2.0, 0.0, -4.0, 2.0, 0.0, 0.0, 0.0, 0.0, 0.0, 2.0, 0.0, 0.0, 0.0, 0.0, 0.0]);
        let whole = whole_box(&buffer, mesh);
        assert_eq!(whole.position, Vector3::new(-6.0, 0.0, 0.0));
        assert_eq!(whole.position + whole.size, Vector3::new(2.0, 3.0, 4.0));
        // Of the first alone: with the origin, where its spare places are
        let one = whole_box(&buffer[..16], mesh);
        assert_eq!((one.position, one.size), (Vector3::new(0.0, 0.0, 0.0), Vector3::new(2.0, 3.0, 4.0)));
    }

    #[test]
    fn a_pieces_ball_holds_its_solid() {
        // A solid from (0, -0.1, -0.1) to (1, 0.1, 0.3), its instance scaled by 2, turned a quarter about z, placed at
        // (5, 6, 7) and bent by 0.25: every corner, bent or not, is in the ball
        let bound = Bound::new([0.0, -0.1, -0.1], [1.0, 0.1, 0.3]);
        assert_eq!(bound.bend, 1.0);
        let instance = [0.0, -2.0, 0.0, 5.0, 2.0, 0.0, 0.0, 6.0, 0.0, 0.0, 2.0, 7.0, 0.25, 0.0, 0.0, 0.0];
        let ball = bound.ball(&instance);
        for x in [0.0f32, 0.25, 0.5, 0.75, 1.0] {
            for y in [-0.1f32, 0.1] {
                for z in [-0.1f32, 0.3] {
                    for bend in [0.0f32, 0.25] {
                        let z = z + bend * 4.0 * x * (1.0 - x);
                        let at = [5.0 - 2.0 * y, 6.0 + 2.0 * x, 7.0 + 2.0 * z];
                        let off = (0..3).map(|i| (at[i] - ball[i]).powi(2)).sum::<f32>().sqrt();
                        assert!(off <= ball[3], "{at:?} outside {ball:?}");
                    }
                }
            }
        }
        // (and the point the instance is placed by)
        let off = (0..3).map(|i| ([5.0f32, 6.0, 7.0][i] - ball[i]).powi(2)).sum::<f32>().sqrt();
        assert!(off <= ball[3]);
        // An instance whose axes aren't square to each other (sheared): the sum of the half sides holds it
        let sheared = [1.0, 0.9, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0];
        let ball = bound.ball(&sheared);
        for (x, y, z) in [(0.0f32, -0.1f32, -0.1f32), (1.0, 0.1, 0.3), (1.0, -0.1, 0.3), (0.0, 0.1, -0.1)] {
            let at = [x + 0.9 * y, y, z];
            let off = (0..3).map(|i| (at[i] - ball[i]).powi(2)).sum::<f32>().sqrt();
            assert!(off <= ball[3], "{at:?} outside {ball:?}");
        }
        // A solid off to one side of its point still counts the point in
        let aside = Bound::new([2.0, 2.0, 2.0], [3.0, 3.0, 3.0]);
        assert_eq!(aside.middle, [1.5, 1.5, 1.5]);
        assert!(aside.bend >= 24.0);
    }

    /// A level drawn out to an edge that goes with the drone: the pieces within it, whichever way they are, none past
    /// what a sending has over; and what was chosen holds while the drone has gone no further than that
    #[test]
    fn a_level_is_drawn_out_to_its_rim() {
        let balls: Vec<[f32; 4]> = (0..200).map(|i| [0.1 * i as f32 - 10.0, 0.0, 0.0, 0.3]).collect();
        let rim = Rim { about: [1.0, 0.0, 0.0], far: 4.0, step: 1.0 };
        let view = Local::everywhere(rim);
        let sides = Sides::new(view.eye, &view.axes, view.half, view.margin, view.widen);
        let mut chosen = Chosen::default();
        chosen.choose(&balls, &sides, &sides);
        assert!(chosen.must.iter().chain(&chosen.may).all(|&kept| kept));
        chosen.trim(&balls, &rim);
        for ((ball, must), may) in balls.iter().zip(&chosen.must).zip(&chosen.may) {
            let off = (ball[0] - 1.0).abs();
            assert!((*must || off > 4.0 - 1e-4) && (!*must || off <= 4.25 + 1e-4), "{off}");
            assert!((*may || off > 5.0 - 1e-4) && (!*may || off <= 5.0 + 1e-4), "{off}");
        }
        let last = rim.wider(EDGE);
        let gone = |x: f32, far: f32| Rim { about: [1.0 + x, 0.0, 0.0], far, step: 1.0 };
        assert!(gone(0.2, 4.0).within(&last) && !gone(0.3, 4.0).within(&last));
        assert!(!gone(0.0, 4.3).within(&last) && !gone(0.0, 3.0).within(&last));
        let all = around(&balls);
        assert!(rim.some(&all) && !rim.whole(&all));
        assert!(!Rim { about: [40.0, 0.0, 0.0], ..rim }.some(&all) && Rim { far: 25.0, ..rim }.whole(&all));
    }
}
