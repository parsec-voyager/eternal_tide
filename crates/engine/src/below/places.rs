//! Where each world's map is in today's (World::place_of()), kept by the world's text. Out of below.rs (the code
//! review's split of 16 December 2026), moved as it was.

use super::*;

/// Where each world's map is in today's (World::place_of()), by the world's text: worked out once a world while today's
/// stays (a loop or a recenter makes it anew)
#[derive(Debug, Default)]
pub struct Places {
    here: Option<WorldText>,
    /// Today's world as the places were worked out in: its face, cells across and anchor
    at: Option<(usize, IBig, IBig, IBig)>,
    /// Each world's place by its text, and the today it was last asked in (let go after PLACES_UNASKED unasked)
    of: crate::hash::Map<WorldText, (V3, f64, u64)>,
    /// Each world asked for in today's or the last today's, by its text: its levels, and the world made of it (its
    /// anchor's exact point worked out once, kept with it), and the today it was last asked in (`todays`' count)
    worlds: crate::hash::Map<WorldText, (i64, World, u64)>,
    todays: u64,
    /// Today's world and its levels, for the next today's step from it
    last: Option<(World, i64)>,
}

/// How many places a world's are kept for through loops at most (past it those asked for longest ago are let go)
const PLACES_KEPT: usize = 2048;
/// How many todays a place is kept unasked for
const PLACES_UNASKED: u64 = 64;

/// How many levels finer the world `now` is than `was`, if it is the same anchor's point at another level (a loop,
/// or several: under 0 coarser), on faces that split k x k a level: each as (face, cells across, anchor)
pub(super) fn loops_between(was: &(usize, IBig, IBig, IBig), now: &(usize, IBig, IBig, IBig), k: i64) -> Option<i32> {
    if was.0 != now.0 {
        return None;
    }
    let (fine, coarse, sign) = if now.1 >= was.1 { (now, was, 1) } else { (was, now, -1) };
    let (mut factor, mut levels) = (IBig::ONE, 0);
    while &coarse.1 * &factor < fine.1 && levels < 64 {
        factor *= IBig::from(k);
        levels += 1;
    }
    (&coarse.1 * &factor == fine.1 && &coarse.2 * &factor == fine.2 && &coarse.3 * &factor == fine.3)
        .then_some(sign * levels)
}

impl Places {
    /// The world of that text placed in today's (here, its text), on a mesh whose faces split k x k a level, and its
    /// chart: (offset, scale). A text the mesh can't make a world of is an error (Stop::Bad); the chart's needs come
    /// back first (Stop::Need).
    pub fn place(
        &mut self,
        mesh: &Mesh,
        chart: &Chart,
        k: i64,
        here_text: &str,
        here: &World,
        world: &WorldText,
    ) -> Result<(V3, f64), Stop> {
        self.enter(chart, k, here_text, here);
        self.placed(mesh, chart, k, here, world)
    }

    /// Each of those worlds placed in today's, as [`Places::place`] places one, for what's asked of them next: today's
    /// text is held against the last one once for them all
    pub fn place_all<'a>(
        &mut self,
        mesh: &Mesh,
        chart: &Chart,
        k: i64,
        here_text: &str,
        here: &World,
        worlds: impl Iterator<Item = &'a WorldText>,
    ) -> Result<(), Stop> {
        self.enter(chart, k, here_text, here);
        for world in worlds {
            self.placed(mesh, chart, k, here, world)?;
        }
        Ok(())
    }

    /// Today's text, for keeping: the letters shared with everything else kept from today, once anything's been placed
    /// in it
    pub fn todays_text(&self, here_text: &str) -> WorldText {
        match &self.here {
            Some(here) if **here == *here_text => here.clone(),
            _ => here_text.into(),
        }
    }

    /// Today's world from here on: if it's another than the last, each place kept moved into it
    fn enter(&mut self, chart: &Chart, k: i64, here_text: &str, here: &World) {
        if self.here.as_deref() != Some(here_text) {
            // Another today. After a loop it's the same anchor's point a level finer (or coarser), and a world's
            // place there is its place before times k, as is its scale: with k 2 exactly so, bit for bit what
            // working it out again gives (a float doubled, and the whole number it was rounded from doubled). Worked
            // out again each was an exact point of as many digits as the dive is deep: at 35 loops a second a
            // thousand levels down, a third of the Mac's tick and 4 ms of the headset's (11 December 2026).
            let now = (here.face, here.n.clone(), here.u.clone(), here.v.clone());
            // The last today's map in this one: after a loop its origin, doubled; else (the anchor moved, as the
            // drone glides on: a loop's anchor is the point below a level finer, the old one's doubled or a cell on
            // from it, and that was a third of the loops in a fast dive; a recenter) worked out, once. Every place
            // kept is moved by it, and the last today kept at its own (what was cut in it is asked for next). Through
            // a loop bit for bit what working each out again gives; else to a rounding a step (each was worked out
            // again, some 30 of as many digits as the dive is deep every few loops: 6% of the headset's frame)
            let was_here = self.here.take();
            let step = match (&was_here, self.at.as_ref().and_then(|was| loops_between(was, &now, k))) {
                (Some(_), Some(levels)) if k == 2 => Some((None, 2f64.powi(levels))),
                (Some(_), _) => here_text
                    .split_whitespace()
                    .next()
                    .and_then(|w| w.parse::<i64>().ok())
                    .zip(self.last.as_ref())
                    .and_then(|(levels, (other, then))| here.place_of(chart, other, k, levels, *then).ok())
                    .map(|(offset, scale)| (Some(offset), scale)),
                _ => None,
            };
            self.last = here_text
                .split_whitespace()
                .next()
                .and_then(|w| w.parse::<i64>().ok())
                .map(|levels| (here.copied(), levels));
            match step {
                Some((moved, times)) if times.is_finite() && times > 0.0 => {
                    if let Some(was_here) = was_here {
                        self.of.insert(was_here, ([0.0; 3], 1.0, self.todays));
                    }
                    for (offset, scale, _) in self.of.values_mut() {
                        *offset = match moved {
                            None => offset.map(|x| x * times),
                            Some(o) => [0, 1, 2].map(|a| o[a] + times * offset[a]),
                        };
                        *scale *= times;
                    }
                }
                _ => self.of.clear(),
            }
            self.here = Some(here_text.into());
            self.at = Some(now);
            // (the worlds the last today asked for kept: a dive's giant levels' answers and walk are a world a loop,
            // all of them placed again each today, and made again from their texts each was an exact point as deep
            // as the dive, a thousand of them worked out at every loop a thousand levels down: placing them took a
            // third of the headset's frame and grew with the depth, 12 December 2026; the places as long again, as
            // a dive adds one every loop and they were all let go every PLACES_KEPT loops: kept PLACES_UNASKED
            // todays unasked, as some are asked only now and then, and let go after two they were worked out again
            // and again: the headset's placing went up by half, 12 December 2026)
            self.todays += 1;
            let todays = self.todays;
            self.worlds.retain(|_, (_, _, asked)| *asked + 1 >= todays);
            self.of.retain(|_, (_, _, asked)| *asked + PLACES_UNASKED >= todays);
            // (past PLACES_KEPT the ones asked for longest ago let go, not all: the places were let go every loop once
            // there were more, and each worked out again: 13,000 a second in the headset's fast dive)
            if self.of.len() > PLACES_KEPT {
                let mut asked: Vec<u64> = self.of.values().map(|(_, _, asked)| *asked).collect();
                asked.sort_unstable_by(|a, b| b.cmp(a));
                let least = asked[PLACES_KEPT - 1];
                self.of.retain(|_, (_, _, asked)| *asked >= least);
            }
        }
    }

    /// The world of that text placed in today's (here), entered before
    fn placed(
        &mut self,
        mesh: &Mesh,
        chart: &Chart,
        k: i64,
        here: &World,
        world: &WorldText,
    ) -> Result<(V3, f64), Stop> {
        let here_text = self.here.as_ref().expect("entered");
        // (today's own: where it is in itself)
        if world == here_text {
            return Ok(([0.0; 3], 1.0));
        }
        let todays = self.todays;
        if let Some((offset, scale, asked)) = self.of.get_mut(world) {
            *asked = todays;
            return Ok((*offset, *scale));
        }
        let bad = |text: &str| Stop::Bad(format!("a world's text: {text}"));
        let levels: i64 =
            here_text.split_whitespace().next().and_then(|w| w.parse().ok()).ok_or_else(|| bad(here_text))?;
        if !self.worlds.contains_key(world) {
            let (then, other) = World::from_text(world, here.rho, k, mesh).ok_or_else(|| bad(world))?;
            self.worlds.insert(world.clone(), (then, other, self.todays));
        }
        let (then, other, asked) = self.worlds.get_mut(world).expect("just kept");
        *asked = self.todays;
        let found = here.place_of(chart, other, k, levels, *then)?;
        self.of.insert(world.clone(), (found.0, found.1, todays));
        Ok(found)
    }
}
