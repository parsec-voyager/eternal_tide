//! Which piece of a copies map: how many pieces up from the home piece, and which copy down from there at each step
//! ([`Address`]). A piece has one address (the first step down is never back to the home piece's side), and all that's
//! known of a piece comes from its address alone, step by step from the home piece's: its kind, the hash its own copies
//! are picked by, its turn and its size. So however it's come to, it's the same to the last bit, and going back up
//! needs nothing remembered.

use super::cells::Whole;
use super::rules::{Kind, Rules, Spot, mixed};
use super::{M3, columns, product, same};
use crate::place::{Place, Wide};
use dashu::integer::IBig;
use serde_json::{Value, json};

/// The most steps up or down a saved address may have: past any flight's (half an hour's dive at full speed). Another
/// place is found from it step by step, in numbers as long as there are steps: from a million of them a spectator, who
/// takes its pilot's place from the network, never came back
const MOST_STEPS: u64 = 1 << 15;

/// What a piece is, as far as its copies go: they're picked by its hash, but for the one the home piece is in, which is
/// what the way up from there made it
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Name {
    pub kind: usize,
    hash: u64,
    /// How many steps up from home it is, if the home piece is in it (or is it)
    pub height: Option<usize>,
}

impl Name {
    /// A number of the piece's own, the same wherever it's seen from: 24 bits, so a float32 holds it
    pub fn mark(&self) -> u32 {
        (self.hash >> 40) as u32
    }

    /// The copy at one of its spots, and which of the spot's kinds that is; up: the pieces the home piece is in, from
    /// it up to the one under this at the least
    pub fn copy(&self, rules: &Rules, up: &[Piece], which: usize) -> (usize, Name) {
        let spot = &rules.kinds[self.kind].spots[which];
        let below = self.height.and_then(|height| up.get(height.checked_sub(1)?));
        if let Some(home_side) = below.filter(|piece| piece.which() == Some(which)) {
            let kind = home_side.name.kind;
            return (spot.kinds.iter().position(|&held| held == kind).unwrap_or(0), home_side.name);
        }
        let picked = rules.picked(spot, self.hash);
        (picked, Name { kind: spot.kinds[picked], hash: mixed(self.hash, spot.id_hash), height: None })
    }
}

/// What an address makes of its piece
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Piece {
    pub(super) name: Name,
    /// Its axes in the home piece's, which are the map's
    pub turn: M3,
    /// Its unit in the home piece's
    pub size: Wide,
    /// The kind of piece that holds it and which of its spots (None: the top)
    pub(super) above: Option<(usize, usize)>,
}

impl Piece {
    fn home(rules: &Rules) -> Piece {
        let name = Name { kind: rules.home, hash: mixed(rules.seed, 0), height: Some(0) };
        Piece { name, turn: same(), size: Wide::new(1.0, 0), above: rules.holder(rules.home, 0) }
    }

    pub fn kind<'a>(&self, rules: &'a Rules) -> &'a Kind {
        &rules.kinds[self.name.kind]
    }

    /// Its color (Rules::color()), above being the pieces that hold it, the nearest first: as many of them as it takes,
    /// most have nothing to say to it
    pub(super) fn color<'a>(&self, rules: &Rules, above: impl Iterator<Item = &'a Piece>) -> u32 {
        let own = |piece: &Piece| {
            let held = piece.above.map(|(kind, spot)| (kind, spot, Whole::plain_walls()));
            rules.color(piece.name.kind, held)
        };
        let mut color = own(self);
        let Some(whole) = &self.kind(rules).whole else { return color };
        for holder in above {
            if whole.settled(color) || holder.name.kind != self.name.kind {
                break;
            }
            color = whole.filled(color, own(holder));
        }
        color
    }

    /// Where it is in the piece that holds it
    pub(super) fn spot<'a>(&self, rules: &'a Rules) -> Option<&'a Spot> {
        self.above.map(|(kind, spot)| &rules.kinds[kind].spots[spot])
    }

    /// Which of its holder's spots it's at
    pub(super) fn which(&self) -> Option<usize> {
        self.above.map(|(_, spot)| spot)
    }

    /// The piece that holds it, the home piece being in both
    fn holder(&self, rules: &Rules) -> Option<Piece> {
        let ((kind, _), spot, height) = (self.above?, self.spot(rules)?, self.name.height? + 1);
        Some(Piece {
            name: Name { kind, hash: mixed(rules.seed, height as u64), height: Some(height) },
            turn: product(&self.turn, &columns(&spot.turn)),
            size: self.size.times(1.0 / spot.scale),
            above: rules.holder(kind, height),
        })
    }

    /// The copy at one of its spots, being named so (Name::copy()), not one the home piece is in
    pub(super) fn copy(&self, rules: &Rules, which: usize, name: Name) -> Piece {
        let spot = &self.kind(rules).spots[which];
        let (turn, size) = (product(&self.turn, &spot.turn), self.size.times(spot.scale));
        Piece { name, turn, size, above: Some((self.name.kind, which)) }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Address {
    /// The home piece and those above it, as far up as the address goes
    up: Vec<Piece>,
    /// And down from there
    down: Vec<Piece>,
}

impl Address {
    pub fn home(rules: &Rules) -> Address {
        Address { up: vec![Piece::home(rules)], down: Vec::new() }
    }

    pub fn piece(&self) -> &Piece {
        self.down.last().unwrap_or_else(|| self.top())
    }

    /// The highest piece of the address, one of those above home (or home)
    fn top(&self) -> &Piece {
        &self.up[self.up.len() - 1]
    }

    /// How many steps up and then down it is from home
    pub fn steps(&self) -> (usize, usize) {
        (self.up.len() - 1, self.down.len())
    }

    /// The pieces the home piece is in, from it up as far as the address goes
    pub(super) fn home_side(&self) -> &[Piece] {
        &self.up
    }

    /// The pieces that hold this one, the nearest first
    pub(super) fn above<'a>(&'a self, rules: &'a Rules) -> impl Iterator<Item = Piece> + 'a {
        let on_the_way = self.down.iter().rev().skip(1).copied();
        let first = if self.down.is_empty() { self.top().holder(rules) } else { Some(*self.top()) };
        on_the_way.chain(std::iter::successors(first, |piece| piece.holder(rules)))
    }

    /// To the piece that holds this one: whether there is one
    pub fn go_up(&mut self, rules: &Rules) -> bool {
        if self.down.pop().is_some() {
            return true;
        }
        let Some(holder) = self.top().holder(rules) else { return false };
        self.up.push(holder);
        true
    }

    /// To the copy at one of this piece's spots
    pub fn go_down(&mut self, rules: &Rules, which: usize) {
        let piece = *self.piece();
        let (_, name) = piece.name.copy(rules, &self.up, which);
        if name.height.is_some() {
            self.up.pop();
        } else {
            self.down.push(piece.copy(rules, which, name));
        }
    }

    /// The way from this piece to another: how many steps up to one that holds both, then the pieces down from there
    fn way<'a>(&'a self, to: &'a Address) -> (usize, impl Iterator<Item = &'a Piece>) {
        let (high, to_high) = (self.up.len(), to.up.len());
        let shared = if high == to_high {
            self.down.iter().zip(&to.down).take_while(|(a, b)| a.above == b.above).count()
        } else {
            0
        };
        let up = self.down.len() - shared + to_high.saturating_sub(high);
        let home_side = self.up[to_high.min(high) - 1..high - 1].iter().rev();
        (up, home_side.chain(&to.down[shared..]))
    }

    /// A place in this piece as a place in another, whose unit is a map unit in the home piece's units (Place::unit):
    /// each step in whole numbers, rounded once, 96 bits under the unit
    pub fn carried(&self, rules: &Rules, at: &Place, to: &Address, unit: Wide) -> Place {
        let (up, down) = self.way(to);
        let (mut at, mut piece) = (at.clone(), *self.piece());
        for above in self.above(rules).take(up) {
            if let Some(spot) = piece.spot(rules) {
                at = spot.out(&at, unit.over(above.size));
            }
            piece = above;
        }
        for piece in down {
            if let Some(spot) = piece.spot(rules) {
                at = spot.inward(&at, unit.over(piece.size));
            }
        }
        at
    }

    /// Where another piece is from this one, in this one's units and axes: its origin, and its axes with its own unit's
    /// size here. The two addresses' alone, however either was come to
    pub fn between(&self, rules: &Rules, to: &Address) -> (Place, M3, Wide) {
        let (here, there) = (self.piece(), to.piece());
        let least = if here.size.log2() < there.size.log2() { here.size } else { there.size };
        let origin = Place { center: std::array::from_fn(|_| IBig::ZERO), bits: 0, unit: least.over(there.size) };
        let at = to.carried(rules, &origin, self, least);
        (at, product(&columns(&here.turn), &there.turn), there.size.over(here.size))
    }

    /// As text, by the copies' ids: the same piece whatever order the map's file has them in
    pub fn state(&self, rules: &Rules) -> Value {
        let ids = self.down.iter().filter_map(|piece| Some(piece.spot(rules)?.id.as_str()));
        json!({ "up": self.up.len() - 1, "down": ids.collect::<Vec<&str>>() })
    }

    pub fn from_state(rules: &Rules, state: &Value) -> Result<Address, String> {
        let up = state.get("up").and_then(Value::as_u64).ok_or("up: not a whole number")?;
        let down = state.get("down").and_then(Value::as_array).ok_or("down: not a list")?;
        if up > MOST_STEPS || down.len() as u64 > MOST_STEPS {
            return Err(format!("{up} up and {} down: more than {MOST_STEPS}", down.len()));
        }
        let mut address = Address::home(rules);
        for k in 0..up {
            if !address.go_up(rules) {
                return Err(format!("up {up}: the map's top is {k} up from home"));
            }
        }
        for id in down {
            let kind = address.piece().kind(rules);
            let which = kind.spots.iter().position(|spot| Some(spot.id.as_str()) == id.as_str());
            address.go_down(rules, which.ok_or_else(|| format!("down: {} has no copy {id}", kind.name))?);
        }
        Ok(address)
    }
}
