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

use super::near::{Limb, Near, Twig};
use super::place::Place;
use super::rules::{Rules, Solid, across};
use super::{add, dot, less, product, times, turned};
use crate::chart::V3;

/// How far the eye may go before what was picked for it may lack something, as a share of how far the surface is
const SLACK: f64 = 0.5;
/// The most solids drawn, and pieces looked at for them: with more, what's drawn is a few pixels thick at the least
/// instead of one
const MOST: usize = 120_000;
const MOST_PIECES: usize = 4 * MOST;
/// How many times coarser it's picked again then
const COARSER: f64 = 1.5;
/// Radii past this many map units are as good as flat
const FLAT: f64 = 1.0e30;

/// What's asked for: the map as it is for an eye at a map point, as far as reach, thin being how many radians across
/// what's drawn is at the least, and nothing nearer than least being seen (the camera's near plane)
#[derive(Clone, Debug)]
pub struct Ask {
    pub place: Place,
    pub eye: V3,
    pub reach: f64,
    pub thin: f64,
    pub least: f64,
}

/// A solid as an eye has it, in map units and axes: its side is a line leaning toward the axis, turned round it, which
/// goes on into a ball at each end
#[derive(Clone, Copy, Debug)]
pub struct Shown {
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
    /// 0xRRGGBB, sRGB
    pub color: u32,
    /// Which piece it's of: a number of the piece's own, of 24 bits, whatever eye it's picked for
    pub mark: u32,
}

impl Shown {
    /// How far the eye is from it (0 or less: inside)
    pub fn distance(&self) -> f64 {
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

    /// Whether it's drawn from an eye that has gone by at the most since
    fn drawn(&self, ask: &Ask, by: f64) -> bool {
        let far = self.distance() - by;
        far <= ask.reach && 2.0 * self.radii[0].max(self.radii[1]) >= ask.thin * far
    }
}

impl Solid {
    /// As a point x of its piece has it, in the piece's units and axes
    fn shown(&self, x: V3, color: u32, mark: u32) -> Shown {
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
            out,
            axis,
            away: aside * cosine + up * sine - self.radii[0],
            curve: 1.0 / aside.max(1.0 / FLAT),
            sine,
            along: [along, self.length * cosine - along],
            radii: self.radii,
            color: self.color.unwrap_or(color),
            mark,
        }
    }
}

impl Limb {
    fn shown(&self) -> Shown {
        let radii = self.radii.map(|r| r.min(FLAT));
        match &self.side {
            Some(side) => Shown {
                out: side.round.out,
                axis: side.axis,
                away: side.round.away,
                curve: side.round.curve,
                sine: side.lean.0,
                along: side.along,
                radii,
                color: self.color,
                mark: self.mark,
            },
            None => {
                let ball = &self.ends[0];
                let (out, axis) = (ball.out, across(ball.out));
                Shown {
                    out,
                    axis,
                    away: ball.away,
                    curve: ball.curve,
                    sine: 0.0,
                    along: [0.0; 2],
                    radii,
                    color: self.color,
                    mark: self.mark,
                }
            }
        }
    }
}

/// What was picked
#[derive(Clone, Debug)]
pub struct Picked {
    pub solids: Vec<Shown>,
    /// How far the surface is from the eye, as far as reach
    pub nearest: f64,
    /// How far the eye may go before something may be missing (map units)
    pub slack: f64,
    /// How many radians across what's drawn is at the least: what was asked for, or more (MOST)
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
    let mut ask = ask.clone();
    loop {
        let mut picked =
            Picked { solids: Vec::new(), nearest, slack: SLACK * least, thin: ask.thin, pieces: near.twigs.len() };
        if near.pick(rules, &ask, least, &mut picked) {
            return picked;
        }
        ask.thin *= COARSER;
    }
}

impl Near {
    /// The solids for an ask, no surface being nearer than least: whether that's all of them (MOST)
    fn pick(&self, rules: &Rules, ask: &Ask, least: f64, picked: &mut Picked) -> bool {
        let slack = picked.slack;
        let limbs = self.limbs.iter().map(Limb::shown);
        picked.solids.extend(limbs.filter(|shown| shown.drawn(ask, slack)));
        // Whether any of a ball may be drawn whose thickest solid is so thick: none of it is nearer than its side
        let seen = |away: f64, thickest: f64| {
            let far = away.max(least) - slack;
            far <= ask.reach && 2.0 * thickest >= ask.thin * far
        };
        let away = |x: V3, (center, radius): (V3, f64)| dot(less(x, center), less(x, center)).sqrt() - radius;
        let mut left: Vec<Twig> = Vec::new();
        for twig in &self.twigs {
            let kind = &rules.kinds[twig.name.kind];
            if seen(away(twig.x, (kind.center, kind.radius)) * twig.size, kind.thickest * twig.size) {
                left.push(*twig);
            }
        }
        while let Some(Twig { name, turn, size, x, color }) = left.pop() {
            let kind = &rules.kinds[name.kind];
            for solid in &kind.solids {
                let own = solid.shown(x, color, name.mark());
                let shown = Shown {
                    out: turned(turn, own.out),
                    axis: turned(turn, own.axis),
                    away: own.away * size,
                    curve: own.curve / size,
                    along: own.along.map(|x| x * size),
                    radii: own.radii.map(|x| x * size),
                    ..own
                };
                if shown.drawn(ask, slack) {
                    picked.solids.push(shown);
                }
            }
            if picked.solids.len() > MOST || picked.pieces > MOST_PIECES {
                return false;
            }
            for (which, spot) in kind.spots.iter().enumerate() {
                let (held, name) = name.copy(rules, &self.home, which);
                picked.pieces += 1;
                if seen(away(x, spot.balls[held]) * size, rules.kinds[name.kind].thickest * spot.scale * size) {
                    left.push(Twig {
                        name,
                        turn: product(&turn, &spot.turn),
                        size: size * spot.scale,
                        x: spot.inward_floats(x),
                        color: rules.color(name.kind, Some(spot)),
                    });
                }
            }
        }
        true
    }
}

impl Shown {
    /// As an eye has it that's by further on, everything else as it was: what the host's shader does with it
    pub fn moved(&self, by: V3) -> Shown {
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
}

fn cross(a: V3, b: V3) -> V3 {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}
