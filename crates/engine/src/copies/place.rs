//! Where the map is in a copies map, exactly: a piece, and a place in it ([`crate::place::Place`]). The piece is one
//! the drone is in, so the numbers it flies by are about its own size however far from home, up or down. Which piece
//! holds the place is bookkeeping ([`Place::hold`]): nothing seen, measured or met depends on it.

use super::address::Address;
use super::rules::Rules;
use super::{columns, length, less, turned};
use crate::chart::V3;
use crate::mandelbrot::shifted;
use crate::place::{Place as Point, Wide};
use dashu::base::{BitTest, UnsignedAbs};
use dashu::integer::IBig;
use serde_json::Value;

/// A copy is gone into once the drone is this far inside the ball about everything it holds (its radii from the
/// middle), and let go of past the second
const HOLD: f64 = 1.0;
const LET_GO: f64 = 1.25;
/// How far off the piece that holds it a saved place in an endless map may be, and how big a map unit there (the piece's
/// units, a power of two): past any flight's, and quickly gone up from
const MOST_OFF: i64 = 1 << 10;
/// How many halvings down or doublings up from the home piece a saved place's unit may be: more than an address has steps
/// for, whatever the copies' scales
const DEEPEST: i64 = 1 << 17;
/// How many pieces from the one that holds a saved place the one it's really in may be (a flight's is it or one near by):
/// a search goes through them all, each within the last
const MOST_AWAY: usize = 1 << 10;
/// Only copies whose ball is this many map units or more are gone into
const LEAST: f64 = 1.0;

#[derive(Clone, Debug)]
pub struct Place {
    piece: Address,
    /// The map's origin in the piece, a map unit there its unit
    at: Point,
    /// A map unit in the home piece's units: only loops change it, each by a power of two
    unit: Wide,
}

impl Place {
    /// From decimal strings, in the home piece and its units
    pub fn new(rules: &Rules, center: [&str; 3], unit: f64) -> Result<Place, String> {
        let at = Point::new(center, unit)?;
        Ok(Place { piece: Address::home(rules), unit: at.unit, at })
    }

    /// The piece that holds the place, for now
    pub fn piece(&self) -> &Address {
        &self.piece
    }

    /// A map unit in the home piece's units
    pub fn unit(&self) -> Wide {
        self.unit
    }

    /// The map point p in the piece
    pub fn point(&self, p: V3) -> Point {
        let p = turned(columns(&self.piece.piece().turn), p);
        Point { center: self.at.at(p), bits: self.at.bits, unit: self.at.unit }
    }

    /// The map scaled by k (a power of two) about pivot, which lands on the map's origin: every piece is where it was
    pub fn scale(&mut self, k: f64, pivot: V3) {
        self.at.scale(k, turned(columns(&self.piece.piece().turn), pivot));
        self.unit = self.unit.times(1.0 / k);
        self.at.unit = self.unit.over(self.piece.piece().size);
    }

    /// The same place, held by another piece
    pub fn held_by(&self, rules: &Rules, piece: Address) -> Place {
        Place { at: self.piece.carried(rules, &self.at, &piece, self.unit), piece, unit: self.unit }
    }

    /// Where another place of the same map has its origin in this one's units and axes, and how many of them one of its
    /// units is: what was worked out there is so many times as big here, about that point
    pub fn finds(&self, rules: &Rules, other: &Place) -> (V3, f64) {
        let finer = if self.unit.log2() < other.unit.log2() { self.unit } else { other.unit };
        let there = other.piece.carried(rules, &other.at, &self.piece, finer);
        let bits = there.bits.max(self.at.bits);
        let off = std::array::from_fn(|k| {
            let there = shifted(&there.center[k], bits - there.bits);
            self.at.unit.under(&(there - shifted(&self.at.center[k], bits - self.at.bits)), bits)
        });
        (turned(self.piece.piece().turn, off), other.unit.over(self.unit).float())
    }

    /// The place held by the piece the drone is in, at the map point p: whether it's another than before
    pub fn hold(&mut self, rules: &Rules, p: V3) -> bool {
        if !p.iter().all(|x| x.is_finite()) {
            return false;
        }
        let piece = self.holder_at(rules, p, usize::MAX).ok().flatten();
        let Some(piece) = piece.filter(|piece| *piece != self.piece) else { return false };
        *self = self.held_by(rules, piece);
        true
    }

    /// The piece the drone is in, at the map point p, from the one that holds the place (None: that one), or Err once
    /// it's more than so many steps away
    fn holder_at(&self, rules: &Rules, p: V3, most: usize) -> Result<Option<Address>, ()> {
        let (mut at, mut piece) = (self.point(p), None::<Address>);
        for steps in 0.. {
            let held = piece.as_ref().unwrap_or(&self.piece);
            let kind = held.piece().kind(rules);
            let (x, map_unit) = (at.floats(), at.unit.float());
            let out = length(less(x, kind.center)) / kind.radius;
            let next = if out > LET_GO || kind.radius < 0.25 * LEAST * map_unit {
                None
            } else {
                let near = kind.spots.iter().enumerate().filter_map(|(which, spot)| {
                    let (center, radius) = spot.balls[held.piece().name.copy(rules, held.home_side(), which).0];
                    let out = length(less(x, center)) / radius;
                    (out < HOLD && radius >= LEAST * map_unit).then_some((which, out))
                });
                match near.min_by(|a, b| a.1.total_cmp(&b.1)) {
                    Some((which, _)) => Some(which),
                    None => break,
                }
            };
            if steps >= most {
                return Err(());
            }
            let (was, to) = (*held.piece(), piece.get_or_insert_with(|| self.piece.clone()));
            // (each step as Address::carried() has it)
            match next {
                Some(which) => {
                    to.go_down(rules, which);
                    let into = to.piece();
                    at = into.spot(rules).map_or(at.clone(), |spot| spot.inward(&at, self.unit.over(into.size)));
                }
                None if to.go_up(rules) => {
                    at = was.spot(rules).map_or(at.clone(), |spot| spot.out(&at, self.unit.over(to.piece().size)));
                }
                None => break,
            }
        }
        Ok(piece)
    }

    /// The place in a map made anew (its file changed), where the map point p is just where it was in the same piece,
    /// that piece as big about it: whatever has become of the ones it's in, what's near is as it was, the axes the
    /// map's. Err without such a piece
    pub fn made_anew(&self, rules: &Rules, anew: &Rules, p: V3) -> Result<Place, String> {
        let piece = Address::from_state(anew, &self.piece.state(rules))?;
        let (was, is) = (self.piece.piece(), piece.piece());
        let mut at = self.at.clone();
        if is.turn != was.turn {
            let here = self.point(p);
            at.center = here.at(turned(columns(&is.turn), p).map(|x| -x));
        }
        // (the same number, where no size has changed)
        let unit = if is.size == was.size { self.unit } else { at.unit.by(is.size) };
        Ok(Place { at, piece, unit })
    }

    /// The place held by a piece whose ball is no bigger than most (map units) and has the map point p in it or a
    /// little off it, the nearest there is on the way up from the one that holds it and down again: whether there is
    /// one. A piece may have p in its ball and nothing but air there, what's near p being another's copies'
    pub fn hold_smaller(&mut self, rules: &Rules, p: V3, most: Wide) -> bool {
        let (mut piece, mut at, mut from) = (self.piece.clone(), self.point(p), None);
        loop {
            if self.smaller(rules, &mut piece, &at, from, most) {
                *self = self.held_by(rules, piece);
                return true;
            }
            from = piece.piece().which();
            let below = piece.clone();
            // (no farther up than anything's looked for)
            if !piece.go_up(rules) || piece.steps().0 > self.piece.steps().0 + rules.look_up.unwrap_or(0) {
                return false;
            }
            at = below.carried(rules, &at, &piece, self.unit);
        }
    }

    /// Goes down from a piece, but for one of its copies, to the first that small with a point (at, in the piece) in
    /// its ball or a little off it; back to where it was if there's none
    fn smaller(&self, rules: &Rules, piece: &mut Address, at: &Point, but: Option<usize>, most: Wide) -> bool {
        let (x, map_unit, kind) = (at.floats(), at.unit, piece.piece().kind(rules));
        for (which, spot) in kind.spots.iter().enumerate().filter(|(which, _)| Some(*which) != but) {
            let (center, radius) = spot.balls[piece.piece().name.copy(rules, piece.home_side(), which).0];
            if !(length(less(x, center)) < LET_GO * radius && radius >= LEAST * map_unit.float()) {
                continue;
            }
            piece.go_down(rules, which);
            let at = spot.inward(at, self.unit.over(piece.piece().size));
            if Wide::new(radius, 0).at_most(most.by(map_unit)) || self.smaller(rules, piece, &at, None, most) {
                return true;
            }
            piece.go_up(rules);
        }
        false
    }

    /// How big the piece that holds the place is: its ball's radius in map units
    pub fn holder(&self, rules: &Rules) -> Wide {
        Wide::new(self.piece.piece().kind(rules).radius, 0).over(self.at.unit)
    }

    /// The place as a map's file has it, new()'s arguments: the center in the home piece, in decimals (to a hair of
    /// what tells apart points of the map), and its unit. None past a float's range: a file's unit is one
    pub fn told(&self, rules: &Rules) -> Option<([String; 3], f64)> {
        let unit = Some(self.unit.float()).filter(|unit| unit.is_normal())?;
        let at = self.held_by(rules, Address::home(rules)).at;
        // (each decimal is over three bits)
        let decimals = at.bits.max(0) as usize / 3 + 1;
        let ten = IBig::from(10).pow(decimals);
        let center = at.center.map(|x| {
            let digits = format!("{:0>1$}", shifted(&(&x * &ten), -at.bits).unsigned_abs().to_string(), decimals + 1);
            let (whole, rest) = digits.split_at(digits.len() - decimals);
            format!("{}{whole}.{rest}", if x < IBig::ZERO { "-" } else { "" })
        });
        Some((center, unit))
    }

    /// The place as a follower takes it and a flight's world is saved (from_state()): exact
    pub fn state(&self, rules: &Rules) -> Value {
        let mut state = Point { unit: self.unit, ..self.at.clone() }.state();
        state["piece"] = self.piece.state(rules);
        state
    }

    pub fn from_state(rules: &Rules, state: &Value) -> Result<Place, String> {
        let piece = Address::from_state(rules, state.get("piece").ok_or("piece: missing")?)?;
        let at = Point::read(state, DEEPEST)?;
        let unit = at.unit;
        let at = Point { unit: unit.over(piece.piece().size), ..at };
        // (an endless map's drone is in the piece that holds it or close by: from farther off hold() would go up for ever)
        let digits = at.center.iter().map(|x| x.bit_len() as i64).max().unwrap_or(0);
        let off = (digits - at.bits).max(at.unit.exponent);
        if rules.endless && off > MOST_OFF {
            return Err(format!("2^{off} off the piece that holds it"));
        }
        // (nor one that's really in a piece thousands of times within that one: a stranger's, whose followers' games went
        // through each of them till they had no stack left, and crashed. The map's origin is never far from the drone)
        let place = Place { at, piece, unit };
        if place.holder_at(rules, [0.0; 3], MOST_AWAY).is_err() {
            return Err(format!("in a piece over {MOST_AWAY} from the one that holds it"));
        }
        Ok(place)
    }
}
