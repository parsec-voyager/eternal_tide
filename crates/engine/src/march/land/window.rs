//! The square of a level's points that's kept about the eye ([`super`]): which of them are there, and which to work out
//! next as the eye moves. A processor's and a graphics chip's are kept the same way.
//!
//! A point has the same slot however the window moves: its place modulo the grid's size. So only the strips a move brings
//! in are worked out, and a window that can't be filled at once (so many points a frame) grows out from its middle,
//! usable all the while as far as it reaches.

/// Windows move and grow by whole cells of this many points a side
pub const CELL: i32 = 8;
/// How many of the parent's points past a point's own its four by four goes, and one more
const AROUND: i32 = 3;
/// A window whose eye is this many steps over or under its base starts over: its heights are kept in a float32's digits
const FAR: i32 = 1 << 13;

/// Some of a level's points: the first's place (its last 32 bits) and how many across and up
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Patch {
    pub low: [u32; 2],
    pub wide: [i32; 2],
}

impl Patch {
    pub fn points(&self) -> i64 {
        self.wide[0] as i64 * self.wide[1] as i64
    }

    /// The level after's points that lie within these with all they're worked out from
    pub fn children(&self) -> Option<Patch> {
        let wide = self.wide.map(|w| 2 * (w - 2 * AROUND));
        let low = self.low.map(|x| x.wrapping_add_signed(AROUND).wrapping_mul(2));
        wide.iter().all(|w| *w > 0).then_some(Patch { low, wide })
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Window {
    /// Points a side it may hold (a power of two), and those that are there
    pub size: i32,
    pub held: Patch,
    /// The height its points' are told from (whole steps, its last 32 bits)
    pub base: u32,
}

impl Window {
    pub fn new(size: i32) -> Window {
        Window { size, held: Patch::default(), base: 0 }
    }

    /// How many steps from the eye's place (whole steps, its last 32 bits) the nearest edge is: over 0, it's in the window
    pub fn reach(&self, eye: [u32; 2]) -> i32 {
        let least = |k: usize| {
            let past = eye[k].wrapping_sub(self.held.low[k]) as i32;
            past.min(self.held.wide[k].wrapping_sub(1).wrapping_sub(past))
        };
        if self.held.wide[0] > 0 { least(0).min(least(1)) } else { -1 }
    }

    /// The window moved to be about the eye and grown, by at most most points (taken off it), within those that can be
    /// worked out (known: [`Patch::children`] of the level before's; None: all there are): the patches to work out, in
    /// order. What it held stays.
    pub fn follow(&mut self, eye: [u32; 3], known: Option<Patch>, most: &mut i64) -> Vec<Patch> {
        // The square it's to hold, in whole cells, its middle the eye's
        let corner =
            |x: u32| (x.wrapping_add_signed(CELL / 2) & !(CELL as u32 - 1)).wrapping_add_signed(-self.size / 2);
        let low = [corner(eye[0]), corner(eye[1])];
        // (from that corner on, in steps: what it's to hold and what it holds)
        let inside = |patch: Patch| {
            [0, 1].map(|k| {
                let from = patch.low[k].wrapping_sub(low[k]) as i32;
                let to = from.saturating_add(patch.wide[k]);
                // (in whole cells)
                [
                    (from.saturating_add(CELL - 1) & !(CELL - 1)).clamp(0, self.size),
                    (to & !(CELL - 1)).clamp(0, self.size),
                ]
            })
        };
        let wanted = known.map_or([[0, self.size]; 2], inside);
        let mut held = inside(self.held);
        for k in 0..2 {
            held[k] = [held[k][0].max(wanted[k][0]), held[k][1].min(wanted[k][1])];
        }
        let empty = |r: &[[i32; 2]; 2]| r.iter().any(|[from, to]| from >= to);
        let mut patches = Vec::new();
        let mut add = |k: usize, [from, to]: [i32; 2], [across, along]: [i32; 2], most: &mut i64| {
            let (mut at, mut wide) = ([from, across], [to - from, along - across]);
            if k == 1 {
                (at, wide) = ([at[1], at[0]], [wide[1], wide[0]]);
            }
            let patch = Patch { low: [0, 1].map(|k| low[k].wrapping_add_signed(at[k])), wide };
            *most -= patch.points();
            patches.push(patch);
        };
        if empty(&wanted) {
            self.held = Patch::default();
            return patches;
        }
        if empty(&held) || (eye[2].wrapping_sub(self.base) as i32).unsigned_abs() > FAR as u32 {
            if *most <= 0 {
                self.held = Patch::default();
                return patches;
            }
            // (from the cell the eye is in, or as near it as there's one)
            self.base = eye[2];
            let middle = self.size / 2;
            held = wanted.map(|[from, to]| {
                let first = ((middle - CELL / 2) & !(CELL - 1)).clamp(from, to - CELL);
                [first, first + CELL]
            });
            add(0, held[0], held[1], most);
        }
        // Out from there, the side that's nearest the eye first
        while *most > 0 {
            let sides = [0, 1].into_iter().flat_map(|k| [(k, 0), (k, 1)]);
            let open = sides.filter(|&(k, end)| held[k][end] != wanted[k][end]);
            let Some((k, end)) = open.min_by_key(|&(k, end)| (held[k][end] - self.size / 2).abs()) else { break };
            let across = held[1 - k];
            let fit = ((*most / (across[1] - across[0]) as i64) as i32 & !(CELL - 1)).clamp(CELL, self.size / 2);
            let to = if end == 0 { (held[k][0] - fit).max(wanted[k][0]) } else { (held[k][1] + fit).min(wanted[k][1]) };
            add(k, if end == 0 { [to, held[k][0]] } else { [held[k][1], to] }, across, most);
            held[k][end] = to;
        }
        self.held = Patch {
            low: [0, 1].map(|k| low[k].wrapping_add_signed(held[k][0])),
            wide: [0, 1].map(|k| held[k][1] - held[k][0]),
        };
        patches
    }
}
