//! What of a copies map is drawn from an eye ([`pick`]): every solid at least a pixel thick there, as numbers a host's
//! shader draws a rounded cone from ([`Shown`]): how far the eye is from its side, which way out, how the side curves
//! and how far it goes on from there. As a flight has them ([`super::near::Limb`]), they tell a point beside the eye as
//! a small difference, whatever the solid's size, so a GPU's floats draw the wall of a trunk a million times the view
//! as true as a twig, and all that's drawn is what the flight measures.
//!
//! What's thinner than a pixel isn't drawn, nor what grows from it once all of it is. That goes by the eye alone, so a
//! twig is there or not by where it's seen from, never by when it was picked: what's picked is all that may be drawn
//! from any eye within [`Picked::slack`] of the one asked for, and the host leaves out what's too thin from where the
//! eye is by then, by [`Shown::distance`]. A click's ray leaves out the same ([`super::Flown::seen`]).

use super::bend::Arc;
use super::block::Block;
use super::cells::{CUT, Cell, MOST_CELLS, MOST_CUT};
use super::disk::Disk;
use super::ends::{Bare, WHOLLY};
use super::near::{Limb, Near, ROUND_DRAWN, Told, Twig};
use super::place::Place;
use super::rules::{Form, Kind, Rules, Solid, across};
use super::{M3, add, dot, less, product, times, turned};
use crate::chart::V3;
use std::f64::consts::TAU;

/// How far the eye may go before what was picked for it may lack something, as a share of how far the surface is
const SLACK: f64 = 0.5;
/// The most pieces looked at for a solid drawn
const MOST_PIECES: usize = 8;
/// How many times coarser it's picked again with more, or with too many cells, up to what's this many radians across
/// (what's about the eye itself is as wide as any)
const COARSER: f64 = 1.5;
const COARSEST: f64 = 1.0;
/// Radii past this many map units are as good as flat
const FLAT: f64 = 1.0e30;
/// An eye nearer a solid than so many times what its camera sees nearest may be in it, for what's drawn (the near plane's
/// corners are that far off: flight's CLIP_CORNER)
const INSIDE: f64 = 2.3;

/// The ball at an end of a bend the eye is in is told by where the bend goes on from there, but for an eye past that and
/// this many times nearer the ball than it's thick: its floats wouldn't do
const BESIDE: f64 = 1.0e3;

/// What's asked for: the map as it is for an eye at a map point, as far as reach, thin being how many radians across
/// what's drawn is at the least, and nothing nearer than least being seen (the camera's near plane). Of more solids than
/// most the widest as the eye has them are drawn: how wide the last of them is goes smoothly from place to place, so that
/// no more than a few at a time go again as the eye flies on into more of them (none do on a map whose finest is enough).
/// Of boxes alone twice as many: each is two triangles or so, of a limb there are ten
#[derive(Clone, Debug)]
pub struct Ask {
    pub place: Place,
    pub eye: V3,
    pub reach: f64,
    pub thin: f64,
    pub least: f64,
    pub most: usize,
}

/// A solid as an eye has it, in map units and axes: its side is a line leaning toward the axis, turned round it, which
/// goes on into a ball at each end. Or a disk: away is how far the eye is above the face the axis points out of, along
/// how far it is short of where that ends and the round edge begins and how far from that, as if it were a whole ring,
/// and radii how far out the disk goes and half how thick it is. Or a box: out, axis and the way across both (out x
/// axis) each point straight out of one of its sides, and away and along are how far the eye is above those three. Or a
/// bend ([`Shown::arc`]), told from a place on its middle line: out is from its circle's middle to there, axis the
/// circle's, away how far the eye is above its skin there, along how far it is along the line from where that's nearest
/// and the circle's radius, sine how much thicker a unit along the line is, and radii how thick it is there and at most;
/// a ball at an end that shows is a solid of its own. A cone that's along by as much as it's past its end is a ball: a
/// whole one if that's nothing, or else what of it isn't toward the axis, which is in the bend it ends
#[derive(Clone, Copy, Debug)]
pub struct Shown {
    pub form: Form,
    /// The way straight out from the axis to the eye, and the axis' own from the first end to the second: unit vectors
    /// at right angles
    pub out: V3,
    pub axis: V3,
    /// How far the eye is from the side as if that went on for ever (under 0: behind it), and 1 over how far from the
    /// axis
    pub away: f64,
    pub curve: f64,
    /// How much narrower a unit of the side is
    pub sine: f64,
    /// How far along the side the eye is, from its start and to its end
    pub along: [f64; 2],
    pub radii: [f64; 2],
    /// How far the ball at each end stands out of the other solids of its piece and the one that holds that (0: it's
    /// in them, and nobody outside sees it; ends.rs)
    pub bare: [f64; 2],
    /// Of a box, how much shows of the side each of its three ways points out of, and of the one across from it: 0 if it
    /// lies wholly in another of those solids, which nobody outside sees either, 1 to [`WHOLLY`] of as many parts if not
    pub shows: [[u8; 2]; 3],
    /// 0xRRGGBB, sRGB
    pub color: u32,
    /// Which piece it's of: a number of the piece's own, of 24 bits, whatever eye it's picked for
    pub mark: u32,
}

impl Shown {
    /// How far the eye is from it (0 or less: inside)
    pub fn distance(&self) -> f64 {
        match self.form {
            Form::Cone => (),
            Form::Disk => return self.disk().away().0,
            Form::Block(half) => return self.block(half).away().0,
            Form::Bend(round) => return self.arc(round).distance(),
        }
        // (a ball's tangent to the side where that starts: off it by so much out and so much along)
        let ball = |radius: f64, along: f64| {
            let out = self.away + radius;
            (self.away * (out + radius) + along * along) / ((out * out + along * along).sqrt() + radius)
        };
        if self.along[0] < 0.0 {
            ball(self.radii[0], self.along[0])
        } else if self.along[1] < 0.0 {
            ball(self.radii[1], self.along[1])
        } else {
            self.away
        }
    }

    /// Half as wide as it's seen to be: what's under a pixel isn't drawn
    pub fn wide(&self) -> f64 {
        self.form.wide(self.radii)
    }

    fn disk(&self) -> Disk {
        let [short, ring] = self.along;
        let (out, axis, above, curve) = (self.out, self.axis, self.away, self.curve);
        Disk { out, axis, above, curve, past: -short, ring, thick: self.radii[1] }
    }

    fn of_disk(disk: &Disk, radii: [f64; 2], color: u32, mark: u32) -> Shown {
        Shown {
            form: Form::Disk,
            out: disk.out,
            axis: disk.axis,
            away: disk.above,
            curve: disk.curve,
            sine: 0.0,
            along: [-disk.past, disk.ring],
            radii,
            bare: [0.0; 2],
            shows: [[WHOLLY; 2]; 3],
            color,
            mark,
        }
    }

    fn block(&self, half: V3) -> Block {
        let out = [self.out, self.axis, cross(self.out, self.axis)];
        Block { out, above: [self.away, self.along[0], self.along[1]], half, shows: self.shows }
    }

    fn of_block(block: &Block, radii: [f64; 2], color: u32, mark: u32) -> Shown {
        let Block { out, above, half, shows } = block;
        // (the third way is told by the first two: those the other way round if it's against them, in a mirrored piece or
        // by which sides the eye's nearer)
        let [a, b, c] = if dot(cross(out[0], out[1]), out[2]) > 0.0 { [0, 1, 2] } else { [1, 0, 2] };
        Shown {
            form: Form::Block([half[a], half[b], half[c]]),
            out: out[a],
            axis: out[b],
            away: above[a],
            curve: 0.0,
            sine: 0.0,
            along: [above[b], above[c]],
            radii,
            bare: [0.0; 2],
            shows: [shows[a], shows[b], shows[c]],
            color,
            mark,
        }
    }

    /// A bend as it's told from that place, round being its form's
    pub fn arc(&self, [way, back, on]: [f64; 3]) -> Arc {
        let circle = self.along[1];
        Arc {
            out: self.out,
            axis: self.axis,
            circle,
            thick: self.radii[0] / circle,
            lean: self.sine,
            above: self.away / circle,
            along: self.along[0] / circle,
            way,
            ends: [back, on],
            ring: on - back >= (1.0 - 1e-12) * TAU,
        }
    }

    /// The ball at an end of a bend as an eye in that has it, if the eye's within near of being in it: but for what's in
    /// the bend
    fn end_of(self, arc: &Arc, end: usize, near: f64) -> Shown {
        let (out, axis, [away, aside, along], sine) = arc.end(end);
        if arc.distance() > near || along < 0.0 && self.radii[0] > BESIDE * self.away.abs() || along == 0.0 {
            return self;
        }
        Shown { out, axis, away, curve: 1.0 / aside.max(1.0 / FLAT), sine, along: [along, -along], ..self }
    }

    fn bent(&self) -> Option<Arc> {
        let Form::Bend(round) = self.form else { return None };
        Some(self.arc(round))
    }

    /// Whether it's what of a bend's end an eye in that bend sees of it
    pub fn is_end(&self) -> bool {
        self.form == Form::Cone && self.along[0] != 0.0 && self.along[0] == -self.along[1]
    }

    fn of_arc(arc: &Arc, color: u32, mark: u32) -> Shown {
        let Arc { out, axis, circle, thick, lean, above, along, way, ends: [back, on], .. } = *arc;
        let most = thick + (lean * back).max(lean * on);
        Shown {
            form: Form::Bend([way, back, on]),
            out,
            axis,
            away: above * circle,
            curve: 1.0 / circle,
            sine: lean,
            along: [along * circle, circle],
            radii: [thick * circle, most * circle],
            bare: [0.0; 2],
            shows: [[WHOLLY; 2]; 3],
            color,
            mark,
        }
    }

    /// How many radians across an eye that has gone by at the most since has it, if that's drawn
    fn drawn(&self, ask: &Ask, by: f64) -> Option<f64> {
        let far = self.distance() - by;
        let across = if far > 0.0 { 2.0 * self.wide() / far } else { f64::INFINITY };
        (far <= ask.reach && across >= ask.thin).then_some(across)
    }
}

impl Solid {
    /// As a point x of its piece has it, a unit of the piece so many map units and turned so
    fn shown(&self, x: V3, (size, turn): (f64, &M3), bare: Bare, color: u32, mark: u32) -> Shown {
        if let Form::Block(half) = self.form {
            let own = Block::new(less(x, self.from), half, bare.shows);
            let (out, above) = (own.out.map(|way| turned(*turn, way)), times(own.above, size));
            let block = Block { out, above, half: times(half, size), ..own };
            return Shown::of_block(&block, self.radii.map(|x| x * size), self.color.unwrap_or(color), mark);
        }
        if let Some(bend) = &self.bend {
            return Shown::of_arc(&bend.arc(x).placed(turn, size), self.color.unwrap_or(color), mark);
        }
        let own = self.shown_there(x, color, mark);
        Shown {
            out: turned(*turn, own.out),
            axis: turned(*turn, own.axis),
            away: own.away * size,
            curve: own.curve / size,
            along: own.along.map(|x| x * size),
            radii: own.radii.map(|x| x * size),
            bare: bare.ends.map(|x| x * size),
            ..own
        }
    }

    /// The balls at a bend's ends that show, as solids of their own, or all of them
    fn end_balls(&self, bare: Bare, all: bool) -> impl Iterator<Item = (usize, Solid, Bare)> + '_ {
        let ends = self.bend.as_ref().map_or([(self.from, 0.0); 2], |bend| bend.ends());
        let open = self.bend.as_ref().is_some_and(|bend| !bend.ring);
        (0..2).filter(move |&end| open && (all || bare.ends[end] > 0.0)).map(move |end| {
            let (center, radius) = ends[end];
            (end, Solid::ball(center, radius, self.color), Bare { ends: [bare.ends[end]; 2], ..bare })
        })
    }

    /// The same of a cone or a disk, in the piece's units and axes
    fn shown_there(&self, x: V3, color: u32, mark: u32) -> Shown {
        if self.form == Form::Disk {
            return Shown::of_disk(&Disk::new(self, x), self.radii, self.color.unwrap_or(color), mark);
        }
        let from = less(x, self.from);
        let (sine, cosine) = self.lean.unwrap_or((0.0, 1.0));
        // (a ball's axis: any across the way to it)
        let far = |v: V3| dot(v, v).sqrt();
        let axis =
            if self.lean.is_some() || far(from) == 0.0 { self.axis } else { across(times(from, 1.0 / far(from))) };
        let up = dot(from, axis);
        let round = less(from, times(axis, up));
        let aside = far(round);
        let out = if aside > 0.0 { times(round, 1.0 / aside) } else { across(axis) };
        let along = if self.lean.is_some() { up * cosine - aside * sine } else { 0.0 };
        Shown {
            form: Form::Cone,
            out,
            axis,
            away: aside * cosine + up * sine - self.radii[0],
            curve: 1.0 / aside.max(1.0 / FLAT),
            sine,
            along: [along, self.length * cosine - along],
            radii: self.radii,
            bare: [0.0; 2],
            shows: [[WHOLLY; 2]; 3],
            color: self.color.unwrap_or(color),
            mark,
        }
    }
}

impl Limb {
    /// As the eye has it, all of it that's within reach: a solid, and those of a bend's ends that show, or all for an eye
    /// that's in some solid, or within so much of that
    fn shown(&self, reach: f64, inside: Option<f64>) -> impl Iterator<Item = Shown> + use<> {
        let limb = self.wall(reach, ROUND_DRAWN);
        let radii = limb.radii.map(|r| r.min(FLAT));
        let ball = |end: usize| {
            let (out, axis) = (limb.ends[end].out, across(limb.ends[end].out));
            Shown {
                form: Form::Cone,
                out,
                axis,
                away: limb.ends[end].away,
                curve: limb.ends[end].curve,
                sine: 0.0,
                along: [0.0; 2],
                radii: [radii[end]; 2],
                bare: [limb.bare.ends[end]; 2],
                shows: [[WHOLLY; 2]; 3],
                color: limb.color,
                mark: limb.mark,
            }
        };
        let own = match &limb.told {
            Told::Disk(disk) => Shown::of_disk(disk, radii, limb.color, limb.mark),
            Told::Bend(arc) => Shown::of_arc(arc, limb.color, limb.mark),
            Told::Block(block) => Shown::of_block(block, radii, limb.color, limb.mark),
            // (past an end, with the side out of reach, the ball there is all there is: told by the side, however far it
            // is, the wall right by the eye was the difference of two such lengths. 26 December 2026)
            Told::Cone(Some(side)) if side.along[0] < -reach => ball(0),
            Told::Cone(Some(side)) if side.along[1] < -reach => ball(1),
            Told::Cone(Some(side)) => Shown {
                form: Form::Cone,
                out: side.round.out,
                axis: side.axis,
                away: side.round.away,
                curve: side.round.curve,
                sine: side.lean.0,
                along: side.along,
                radii,
                bare: limb.bare.ends,
                shows: [[WHOLLY; 2]; 3],
                color: limb.color,
                mark: limb.mark,
            },
            Told::Cone(None) => ball(0),
        };
        let ends = [0, 1].map(|end| {
            let Told::Bend(arc) = &limb.told else { return None };
            let shows = !arc.ring && (inside.is_some() || limb.bare.ends[end] > 0.0);
            shows.then(|| inside.map_or(ball(end), |near| ball(end).end_of(arc, end, near)))
        });
        std::iter::once(own).chain(ends.into_iter().flatten())
    }
}

/// What was picked
#[derive(Clone, Debug)]
pub struct Picked {
    pub solids: Vec<Shown>,
    /// The pieces of kinds with a whole shape, each to be seen into from here on by the host
    pub cells: Vec<Cell>,
    /// How far the surface is from the eye, as far as reach
    pub nearest: f64,
    /// How far the eye may go before something may be missing (map units)
    pub slack: f64,
    /// How many radians across what's drawn is at the least: what was asked for, or more (the map's finest, Ask's most)
    pub thin: f64,
    /// How many pieces were looked at
    pub pieces: usize,
}

/// Every solid that may be drawn from the eye, or from one within slack of it
pub fn pick(rules: &Rules, ask: &Ask) -> Picked {
    // (an eye that goes on by the slack sees so much further)
    let near = Near::new(rules, &ask.place, ask.eye, (1.0 + SLACK) * ask.reach);
    let nearest = near.nearest(rules, ask.eye, 0.0, false).distance.clamp(0.0, ask.reach);
    let least = nearest.max(ask.least).min(ask.reach);
    let (mut ask, mut cut, mut inside) = (Ask { thin: ask.thin.max(rules.finest), ..ask.clone() }, CUT, None);
    if rules.kinds.iter().flat_map(|kind| &kind.solids).all(|solid| matches!(solid.form, Form::Block(_))) {
        ask.most *= 2;
    }
    loop {
        let mut picked = Picked {
            solids: Vec::new(),
            cells: Vec::new(),
            nearest,
            slack: SLACK * least,
            thin: ask.thin,
            pieces: near.twigs.len(),
        };
        if near.pick(rules, &ask, least, cut, inside, &mut picked) || ask.thin > COARSEST {
            // (from in one solid, a bend's end that's in it is seen)
            let within = picked.slack + INSIDE * ask.least;
            let bend = |shown: &Shown| matches!(shown.form, Form::Bend(_));
            if inside.is_some()
                || !picked.solids.iter().any(bend)
                || !picked.solids.iter().any(|shown| shown.distance() < within)
            {
                return picked;
            }
            inside = Some(within);
            continue;
        }
        // (bigger cells look the same)
        if picked.cells.len() > MOST_CELLS && cut < MOST_CUT {
            cut *= 2.0;
        } else {
            ask.thin *= COARSER;
        }
    }
}

impl Near {
    /// The solids for an ask, no surface being nearer than least, with all the bends' ends for an eye that's in some
    /// solid, or within so much of that, or else those that show from outside: whether that's all of them that are as
    /// wide as picked.thin, which is more than was asked for if they're too many
    fn pick(&self, rules: &Rules, ask: &Ask, least: f64, cut: f64, inside: Option<f64>, picked: &mut Picked) -> bool {
        let (slack, mut ask) = (picked.slack, ask.clone());
        // (a cell is as it was picked however wide the rest is)
        let whole = rules.kinds.iter().any(|kind| kind.whole.is_some());
        // (and how many radians across each solid is)
        let mut across: Vec<f64> = Vec::new();
        let add = |picked: &mut Picked, across: &mut Vec<f64>, ask: &Ask, shown: Shown| {
            if let Some(wide) = shown.drawn(ask, slack) {
                picked.solids.push(shown);
                across.push(wide);
            }
        };
        for shown in self.limbs.iter().flat_map(|limb| limb.shown(self.reach, inside)) {
            add(picked, &mut across, &ask, shown);
        }
        // Whether any of a kind's ball may be drawn, one a unit of which is so big: none of it is nearer than its side.
        // (What's of a kind with a whole shape is there as far down as that's seen into)
        let seen = |away: f64, kind: &Kind, size: f64, thin: f64| {
            let far = away.max(least) - slack;
            far <= ask.reach && (kind.whole.is_some() || 2.0 * kind.thickest * size >= thin * far)
        };
        let away = |x: V3, (center, radius): (V3, f64)| dot(less(x, center), less(x, center)).sqrt() - radius;
        let mut left: Vec<Twig> = Vec::new();
        for twig in &self.twigs {
            let kind = &rules.kinds[twig.name.kind];
            if seen(away(twig.x, (kind.center, kind.radius)) * twig.size, kind, twig.size, ask.thin) {
                left.push(*twig);
            }
        }
        while let Some(twig) = left.pop() {
            let Twig { name, turn, size, x, color, above } = twig;
            let (held_by, kind) = (name.kind, &rules.kinds[name.kind]);
            if let Some(whole) = &kind.whole
                && let Some(cell) = Cell::of(&twig, whole, slack, least, ask.thin, cut)
            {
                picked.cells.push(cell);
                continue;
            }
            // (what's too thin from wherever the kind's nearest isn't worked out: of hundreds of solids most are)
            let thinnest = ask.thin * ((away(x, (kind.center, kind.radius)) * size).max(least) - slack);
            for (solid, &bare) in kind.solids.iter().zip(rules.bare(name.kind, above)) {
                if 2.0 * solid.wide() * size < thinnest {
                    continue;
                }
                let shown = |solid: &Solid, bare: Bare| solid.shown(x, (size, &turn), bare, color, name.mark());
                let own = shown(solid, bare);
                add(picked, &mut across, &ask, own);
                for (end, ball, bare) in solid.end_balls(bare, inside.is_some()) {
                    let (ball, arc) = (shown(&ball, bare), inside.zip(own.bent()));
                    let ball = arc.map_or(ball, |(near, arc)| ball.end_of(&arc, end, near));
                    add(picked, &mut across, &ask, ball);
                }
            }
            if picked.cells.len() > MOST_CELLS || picked.pieces > MOST_PIECES * ask.most {
                return false;
            }
            if whole && picked.solids.len() > ask.most {
                return false;
            }
            // (those found so far tell how wide the last one drawn is at the least: the rest needn't be looked at)
            if picked.solids.len() > 2 * ask.most {
                picked.keep_widest(&mut across, ask.most);
                ask.thin = picked.thin;
                if picked.solids.len() > 2 * ask.most {
                    return false;
                }
            }
            if 2.0 * kind.held * size < thinnest {
                continue;
            }
            for (which, spot) in kind.spots.iter().enumerate() {
                let (held, name) = name.copy(rules, &self.home, which);
                picked.pieces += 1;
                if seen(away(x, spot.balls[held]) * size, &rules.kinds[name.kind], spot.scale * size, ask.thin) {
                    left.push(Twig {
                        name,
                        turn: product(&turn, &spot.turn),
                        size: size * spot.scale,
                        x: spot.inward_floats(x),
                        color: rules.color(name.kind, Some((held_by, which, color))),
                        above: Some((held_by, which)),
                    });
                }
            }
        }
        if picked.solids.len() > ask.most {
            picked.keep_widest(&mut across, ask.most);
        }
        picked.solids.len() <= 2 * ask.most
    }
}

impl Picked {
    /// So many of its solids left, those the widest across, and any as wide as the last of them
    fn keep_widest(&mut self, across: &mut Vec<f64>, most: usize) {
        let mut sorted = across.clone();
        let (_, &mut last, _) = sorted.select_nth_unstable_by(most.saturating_sub(1), |a, b| b.total_cmp(a));
        let thin = self.thin.max(last.min(COARSEST));
        let mut each = across.iter();
        self.solids.retain(|_| each.next().is_some_and(|&wide| wide >= thin));
        across.retain(|&wide| wide >= thin);
        self.thin = thin;
    }
}

impl Shown {
    /// As an eye has it that's by further on, everything else as it was: what the host's shader does with it
    pub fn moved(&self, by: V3) -> Shown {
        match self.form {
            Form::Cone => (),
            Form::Disk => return Shown::of_disk(&self.disk().moved(by), self.radii, self.color, self.mark),
            Form::Block(half) => {
                let [away, one, two] = self.block(half).moved(by).above;
                return Shown { away, along: [one, two], ..*self };
            }
            Form::Bend(round) => return Shown::of_arc(&self.arc(round).moved(by), self.color, self.mark),
        }
        let cosine = (1.0 - self.sine * self.sine).sqrt();
        let up = dot(by, self.axis);
        let across = less(by, times(self.axis, up));
        let out = add(self.out, times(across, self.curve));
        let far = dot(out, out).sqrt();
        let more = (2.0 * dot(self.out, across) + self.curve * dot(across, across)) / (1.0 + far);
        let along = up * cosine - more * self.sine;
        Shown {
            out: if far > 0.0 { times(out, 1.0 / far) } else { self.out },
            away: self.away + more * cosine + up * self.sine,
            curve: self.curve / far.max(1.0 / FLAT),
            along: [self.along[0] + along, self.along[1] - along],
            ..*self
        }
    }

    /// A point of its side from the eye, turn radians round from where the eye is and far along the side from there:
    /// the shader's too
    pub fn side(&self, turn: f64, far: f64) -> V3 {
        let cosine = (1.0 - self.sine * self.sine).sqrt();
        let normal = add(times(self.out, cosine), times(self.axis, self.sine));
        let down = less(times(self.axis, cosine), times(self.out, self.sine));
        let aside = cross(self.axis, self.out);
        let radius = 1.0 / self.curve - self.away * cosine - self.sine * far;
        let round = add(times(self.out, -2.0 * (0.5 * turn).sin().powi(2)), times(aside, turn.sin()));
        add(add(times(normal, -self.away), times(down, far)), times(round, radius))
    }

    /// Of a disk, how far along the face from the point beside the eye it begins and ends, turn radians round from the
    /// way to its axis (None: it's not that way): the shader's too
    pub fn face(&self, turn: f64) -> Option<[f64; 2]> {
        let [short, _] = self.along;
        let edge = self.radii[0] - self.radii[1];
        let far = edge - short;
        // (where the way crosses the round of the edge, both ways: its product and half its sum)
        let (both, half) = (short * (far + edge), far * turn.cos());
        let root = (half * half + both).max(0.0).sqrt();
        if short >= 0.0 {
            return Some([0.0, if half >= 0.0 { half + root } else { both / (root - half) }]);
        }
        (half > 0.0 && half * half + both >= 0.0).then(|| [-both / (half + root), half + root])
    }

    /// A point of a disk's face from the eye, so far along it that way
    pub fn on_face(&self, turn: f64, far: f64) -> V3 {
        let aside = cross(self.axis, self.out);
        let way = add(times(self.out, -turn.cos()), times(aside, turn.sin()));
        add(times(self.axis, -self.away), times(way, far))
    }

    /// A point of a disk's round edge from the eye, turn radians round the axis from where the eye is and lean radians
    /// round the edge, toward the axis' own way, from where that's nearest the eye: the shader's too
    pub fn edge(&self, turn: f64, lean: f64) -> V3 {
        let ([short, ring], thick) = (self.along, self.radii[1]);
        let long = ring + thick;
        let (cosine, sine) = (-short / long, (self.away + thick) / long);
        let (half, rest) = (0.5 * lean).sin_cos();
        // (how far the ring's point is out and up of the one nearest the eye)
        let out = -2.0 * half * (sine * rest + cosine * half) * thick;
        let up = 2.0 * half * (cosine * rest - sine * half) * thick;
        let radius = self.radii[0] - thick + thick * cosine + out;
        let round =
            add(times(self.out, -2.0 * (0.5 * turn).sin().powi(2)), times(cross(self.axis, self.out), turn.sin()));
        let near = add(times(self.out, out - ring * cosine), times(self.axis, up - ring * sine));
        add(near, times(round, radius))
    }
}

fn cross(a: V3, b: V3) -> V3 {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}
