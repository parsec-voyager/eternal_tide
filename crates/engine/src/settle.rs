//! A floor's tick in flight, its decisions, with the worker threads building: which finished builds to write, which
//! drawn levels to recolor a fade step, which levels are wanted and how much each shows, which to ask builds of and at
//! what priority, which to let go and whose waiting builds to cancel. Over plain data: the tick's scalars, the levels
//! drawn and the finished builds still to write, each as its record placed in today's map (the host's placed()), and
//! the levels with builds under way. The host carries the actions out in their order (writing meshes, asking for
//! builds) and does what's its own (placing objects, the giant levels' tint, pushing the levels apart).
//!
//! Its arithmetic is Python's, term for term (math.dist is CPython's, compensated: [`py_dist`]; min and max keep
//! Python's way with NaN): the actions come out the same, every tick (the add-on's probe holds them to its own).

use crate::chart::V3;

/// The tunables the host passes in: the floor's fade steps, and the fade's own (fade_grain: what fade() rounds to,
/// finer), and the rest.
#[derive(Debug, Clone, Copy)]
pub struct Tunables {
    pub fade_steps: f64,
    pub fade_grain: f64,
    pub fade_hold: f64,
    pub ink: f64,
    pub urgent_share: f64,
    pub refresh: f64,
    pub view_reach: f64,
    pub urgency_time: f64,
    pub build_slack: f64,
    pub overbuilt: f64,
    pub split_follow: f64,
    pub write_faces: i64,
    /// How much of a floor build's wait a level's rebuilds are led by in a dive ([`Levels::sinking`]): 1 the hosts',
    /// 0 none (the add-on's before 0.29.0, and the ticks recorded from it: vectors/engine/settle.json)
    pub dive_lead: f64,
    /// A level is built again once the drone is lower than this share of the height its part under the drone is cut
    /// for, however far aside of where it was built that is ([`Levels::cut_height`]): 0 never (the ticks
    /// recorded from the add-on's Python)
    pub aside_follow: f64,
    /// How far ahead of a dive levels not showing yet are built ([`Levels::ahead_to`]): each whose bars will be wide
    /// enough to draw within this many of a floor build's waits, and the ones coming before it. 0: the finest alone,
    /// its build let go once a finer one is the finest (the ticks recorded from the add-on's Python)
    pub ahead: f64,
}

/// How many levels past the finest a tick has the size of ([`Tick::shrink`]), so how many are built ahead at most:
/// the hosts'. A dive of 4 heights a second comes to a new level every sixth of a second or so, and a build's wait is
/// taken for half a second at most (motion.rs)
pub const AHEAD_LEVELS: i64 = 4;

/// The share of the drone's height a floor build's bars are cut for (the hosts' split_ahead), and of a part's distance
/// from there it's cut for a drone at: what cut_height() goes by where a record doesn't say
const CUT_SHARE: f64 = 0.5;

/// A level's build as drawn or finished: its middle, the camera its outlines were cut for (if any) and how much
/// bigger map units are than when it was built (all placed in today's map), its window (its own units), how much
/// of its colors it shows, whether it was built coarse, whether a bar holds its whole window (cover), whether it came
/// out empty, the heights it's due again below (split, holds, urgent: its own units) and how many faces it has.
#[derive(Debug, Clone)]
pub struct Record {
    pub center: V3,
    pub camera: Option<V3>,
    pub scale: f64,
    pub window: f64,
    pub shown: f64,
    pub coarse: bool,
    pub cover: bool,
    pub empty: bool,
    pub split_height: Option<f64>,
    pub holds: Option<f64>,
    pub urgent: Option<f64>,
    pub faces: i64,
    /// A build made to hold (cell_floor's BuildAsk::held()), placed in today's map
    pub held: Option<Held>,
    /// Where cells were left out for being too small where they are, till when that holds: its points placed in today's
    /// map, how far they may go in its own units
    pub clear: Option<crate::own_reach::Clear>,
}

/// A build made to hold as the drone dives on (cell_floor's BuildAsk::held()): the drone's way down it was made for,
/// from the camera where the drone was when it landed (`from`) to the camera its bars were cut for (`camera`), how
/// many times nearer the surface that one is (`times`), and the share of a part's distance from it the part is cut
/// for a drone at (`share`)
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Held {
    pub from: V3,
    pub camera: V3,
    pub times: f64,
    pub share: f64,
}

/// The tick: the drone's height and point below now and when a build asked for now lands (soon), the camera then,
/// its velocity and speed, how far it flies in a build's wait (flown, in s of velocity), the map's descent rate and
/// the floor's wait, the sight now and climbing ahead, level r's bars' width under the drone, the levels drawn (finest,
/// plain, drawable), each level's size (shrink, from `first_level` on, up to AHEAD_LEVELS past the finest), how far its
/// tiles reach however far the sight is (across) and its outline reach, the fade band, the least bars' width shown, and
/// what a coarse and a plain build cost.
#[derive(Debug, Clone)]
pub struct Tick {
    pub height: f64,
    pub foot: V3,
    pub foot_soon: V3,
    pub camera_soon: V3,
    pub velocity: V3,
    pub speed: f64,
    pub flown: f64,
    pub descent: f64,
    pub floor_wait: f64,
    pub sight: f64,
    pub sight_ahead: f64,
    pub px0: f64,
    pub finest: i64,
    pub plain: i64,
    pub drawable: i64,
    pub first_level: i64,
    pub shrink: Vec<f64>,
    pub across: Vec<f64>,
    pub outline_within: Vec<f64>,
    pub fade: Vec<f64>,
    pub min_bar_px: f64,
    pub cost_coarse: f64,
    pub cost_plain: f64,
}

/// What the host does, in this order.
#[derive(Debug, Clone, PartialEq)]
pub enum Action {
    /// The finished build of level d written, showing shown of its colors
    Write { d: i64, shown: f64 },
    /// The finished build of level d dropped (the level isn't drawn at all now)
    Drop { d: i64 },
    /// Level d's colors rewritten to show shown of them
    Recolor { d: i64, shown: f64 },
    /// A build of level d asked for (built_level() on a worker thread): shown, coarse, at priority (lower first),
    /// urgent (wanted by the time it can land), round center out to reach
    Ask { d: i64, shown: f64, coarse: bool, priority: f64, urgent: bool, center: V3, reach: f64 },
    /// Level d let go (not wanted)
    Free { d: i64 },
    /// Level d's waiting build cancelled
    Cancel { d: i64 },
}

/// The tick's decisions: the actions, the levels wanted (each with how much it shows and whether coarse, finest
/// first), whether a coarse level's bar holds the whole view (covered: no giant tint), and the levels drawn from a
/// build that doesn't reach the drone's point below (absent: [`Levels::absent`])
#[derive(Debug, Clone, Default)]
pub struct Decided {
    pub actions: Vec<Action>,
    pub wanted: Vec<(i64, f64, bool)>,
    pub covered: bool,
    pub absent: Vec<i64>,
}

/// Which levels' builds asked for in a tick (`asked`: level, priority) not to hand to the workers yet: while a level
/// has no build where the drone is, asked for or under way (`under_way`, levels), `most` of those that have one
/// (`built`: CellFloor::is_there()) are renewed at a time, the most pressing first.
///
/// At a slow dive's start the three coarsest levels are due again in the same tick, half a second of the headset's
/// processor or more each, just before a new level is wanted every sixth of a second: they took three builders of
/// four, and every new level came in late, 1 to 3% of the picture in a frame. An old build is a little off till its
/// turn comes; a missing one isn't there. (25 December 2026)
pub fn renewals_held_back(
    asked: &[(i64, f64)],
    under_way: &[i64],
    built: impl Fn(i64) -> bool,
    most: usize,
) -> Vec<i64> {
    if asked.iter().map(|&(d, _)| d).chain(under_way.iter().copied()).all(&built) {
        return Vec::new();
    }
    let mut waiting: Vec<(i64, f64)> =
        asked.iter().copied().filter(|&(d, _)| built(d) && !under_way.contains(&d)).collect();
    waiting.sort_by(|a, b| a.1.total_cmp(&b.1));
    let renewing = under_way.iter().filter(|&&d| built(d)).count();
    waiting.into_iter().skip(most.saturating_sub(renewing)).map(|(d, _)| d).collect()
}

/// Python's min and max of two floats: the first unless the second is less (more)
pub(crate) fn py_min(a: f64, b: f64) -> f64 {
    if b < a { b } else { a }
}

pub(crate) fn py_max(a: f64, b: f64) -> f64 {
    if b > a { b } else { a }
}

/// 2^k as a float, exactly (k from -1074 to 1023)
fn two_to(k: i32) -> f64 {
    if k >= -1022 { f64::from_bits(((k + 1023) as u64) << 52) } else { f64::from_bits(1u64 << (k + 1074)) }
}

/// C's frexp's exponent: x = m 2^e with m in [0.5, 1) (x finite, not 0)
fn frexp_exponent(x: f64) -> i32 {
    let bits = x.abs().to_bits();
    let biased = ((bits >> 52) & 0x7ff) as i32;
    if biased == 0 { frexp_exponent(x * two_to(64)) - 64 } else { biased - 1022 }
}

/// The norm of a vector's differences as CPython's math.dist works it out (vector_norm(): scaled to the largest,
/// each square and sum kept in double length, a differential correction): to the bit.
pub fn py_dist(p: V3, q: V3) -> f64 {
    let mut vec = [0.0f64; 3];
    let (mut max, mut found_nan) = (0.0f64, false);
    for k in 0..3 {
        let x = (p[k] - q[k]).abs();
        vec[k] = x;
        found_nan |= x.is_nan();
        if x > max {
            max = x;
        }
    }
    vector_norm(&mut vec, max, found_nan)
}

fn vector_norm(vec: &mut [f64], max: f64, found_nan: bool) -> f64 {
    if max.is_infinite() {
        return max;
    }
    if found_nan {
        return f64::NAN;
    }
    if max == 0.0 || vec.len() <= 1 {
        return max;
    }
    let max_e = frexp_exponent(max);
    if max_e < -1023 {
        for x in vec.iter_mut() {
            *x /= f64::MIN_POSITIVE;
        }
        return f64::MIN_POSITIVE * vector_norm(vec, max / f64::MIN_POSITIVE, found_nan);
    }
    let scale = two_to(-max_e);
    let (mut csum, mut frac1, mut frac2) = (1.0f64, 0.0f64, 0.0f64);
    let mul = |x: f64, y: f64| {
        let z = x * y;
        (z, x.mul_add(y, -z))
    };
    let fast_sum = |a: f64, b: f64| {
        let x = a + b;
        (x, (a - x) + b)
    };
    for &v in vec.iter() {
        let x = v * scale;
        let (hi, lo) = mul(x, x);
        let (sum, rest) = fast_sum(csum, hi);
        csum = sum;
        frac1 += lo;
        frac2 += rest;
    }
    let mut h = (csum - 1.0 + (frac1 + frac2)).sqrt();
    let (hi, lo) = mul(-h, h);
    let (sum, rest) = fast_sum(csum, hi);
    csum = sum;
    frac1 += lo;
    frac2 += rest;
    let x = csum - 1.0 + (frac1 + frac2);
    h += x / (2.0 * h);
    h / scale
}

/// How much of its colors a level shows, its bars px wide under the drone, rounded to the fade's own steps (grain)
pub(crate) fn fade(band: &[f64], px: f64, grain: f64) -> f64 {
    if band.is_empty() {
        return 1.0;
    }
    let mut full = [f64::INFINITY; 4];
    for (k, &b) in band.iter().take(4).enumerate() {
        full[k] = b;
    }
    let [rise_from, rise_to, fall_from, fall_to] = full;
    let ramp = |lo: f64, hi: f64| -> f64 {
        if hi <= lo {
            return if px >= hi { 1.0 } else { 0.0 };
        }
        let t = py_min(1.0, py_max(0.0, (py_max(px, 1e-300) / lo).ln() / (hi / lo).ln()));
        t * t * (3.0 - 2.0 * t)
    };
    let shown = (if rise_to > 0.0 { ramp(rise_from, rise_to) } else { 1.0 }) * (1.0 - ramp(fall_from, fall_to));
    (shown * grain).round_ties_even() / grain
}

/// Python's x ** y of floats: C's pow(), as such. macOS's pow(x, 2) is a last bit off x * x about one time in 750,
/// and the compiler makes x * x of a pow by a constant 2: so the power isn't left for it to see.
fn py_pow(x: f64, y: f64) -> f64 {
    x.powf(std::hint::black_box(y))
}

/// The share of the view a disc of radius round the point below fills, the drone h high
pub(crate) fn view_share(radius: f64, h: f64, view_reach: f64) -> f64 {
    let share = if h > 0.0 { py_pow(radius / (view_reach * h), 2.0) } else { 1.0 };
    if !share.is_nan() { py_min(1.0, share) } else { 1.0 }
}

/// A build's priority (its value's negative, lower first), wanted in needed_in s, a build's wait being wait s, late by
/// urgency_time s halving its worth
pub(crate) fn priority(stake: f64, needed_in: f64, wait: f64, cost: f64, urgency_time: f64) -> f64 {
    let late = py_max(0.0, needed_in - wait);
    -(stake / (1.0 + late / urgency_time) / py_max(cost, 1e-4))
}

struct Levels<'a> {
    tick: &'a Tick,
    tunables: &'a Tunables,
    drawn: std::collections::BTreeMap<i64, (bool, Record)>,
    ready: std::collections::BTreeMap<i64, Record>,
}

impl Levels<'_> {
    fn shrink(&self, d: i64) -> f64 {
        self.tick.shrink[(d - self.tick.first_level) as usize]
    }

    fn outline_within(&self, d: i64) -> f64 {
        self.tick.outline_within[(d - self.tick.first_level) as usize]
    }

    fn across(&self, d: i64) -> f64 {
        self.tick.across[(d - self.tick.first_level) as usize]
    }

    fn window(&self, d: i64) -> f64 {
        py_min(self.tick.sight, self.across(d))
    }

    /// Level d's build: its middle, how far it reaches, how far its middle is past where the drone will be
    fn plan(&self, d: i64) -> (V3, f64) {
        let t = self.tick;
        let window = self.window(d);
        let margin = (self.tunables.build_slack - 1.0) * window;
        let past = py_min(margin, t.speed * t.flown);
        let lead = t.speed * t.flown + past;
        let reach = py_max(window + margin, py_min(t.sight_ahead, self.across(d)));
        let center = if lead != 0.0 { [0, 1, 2].map(|k| t.foot[k] + t.velocity[k] * (lead / t.speed)) } else { t.foot };
        (center, reach)
    }

    fn fade_steps(&self, d: i64) -> f64 {
        fade(&self.tick.fade, self.tick.px0 * self.shrink(d), self.tunables.fade_grain) * self.tunables.fade_steps
    }

    /// How soon level d's bars are min_bar_px wide, as the drone comes down (s; 1 if it isn't coming down)
    fn wide_in(&self, d: i64) -> f64 {
        let (t, px) = (self.tick, self.tick.px0 * self.shrink(d));
        if !(t.descent < 0.0 && 0.0 < px) {
            return 1.0;
        }
        py_max((t.min_bar_px / px).ln() / -t.descent, 0.0)
    }

    /// The finest level whose build, not showing yet, is kept: with `ahead`, as fine as the tick has the size of
    fn kept_to(&self) -> i64 {
        let known = self.tick.first_level + self.tick.shrink.len() as i64 - 1;
        if self.tunables.ahead > 0.0 { known.max(self.tick.finest) } else { self.tick.finest }
    }

    /// The finest level built ahead of need: the finest, and in a dive each whose bars will be wide enough to draw
    /// within `ahead` of a build's waits. A dive comes to a new level every quarter of a second or sooner, and on the
    /// headset's processor a build takes as long: with only the next one asked for ahead, it came in a third to half
    /// shown, 1 to 3% of the picture in a frame.
    fn ahead_to(&self) -> i64 {
        let soon = self.tunables.ahead * self.tick.floor_wait;
        let mut d = self.tick.finest;
        while self.tick.descent < 0.0 && d < self.kept_to() && self.wide_in(d + 1) < soon {
            d += 1;
        }
        d
    }

    fn shown_of(&self, d: i64) -> Option<f64> {
        let t = self.tick;
        if !(t.drawable <= d && d <= self.kept_to()) {
            return None;
        }
        if d < t.plain {
            return Some(1.0);
        }
        let steps = self.fade_steps(d);
        if let Some((_, record)) = self.drawn.get(&d)
            && (steps - record.shown * self.tunables.fade_steps).abs() < 0.5 + self.tunables.fade_hold
        {
            return Some(record.shown);
        }
        Some(steps.round_ties_even() / self.tunables.fade_steps)
    }

    /// Whether a window placed at center (scale) holds everything within reach of a point distance from its middle
    fn covers(record: &Record, distance: f64, reach: f64) -> bool {
        distance + reach <= record.scale * record.window
    }

    fn due(&self, d: i64, record: &Record) -> bool {
        let t = self.tick;
        let window = self.window(d);
        if !Self::covers(record, py_dist(record.center, t.foot_soon), window) {
            return true;
        }
        // (the drone come nearer to what was left out for being too small)
        if record.clear.is_some_and(|clear| !clear.holds(record.scale, t.camera_soon, t.foot_soon)) {
            return true;
        }
        if record.empty {
            return false;
        }
        let wanted = self.plan(d).1;
        // (a build made to hold is kept as many times further past its window as it's cut lower: the sight comes
        // in with the drone, and a level whose window is the sight was due again by this at 4 times lower, as often
        // as by its height)
        let held = record.held.map_or(1.0, |held| held.times);
        if !(record.scale * record.window <= self.tunables.overbuilt * held * wanted) {
            return true;
        }
        // (by the drone's height when a build asked for now lands, as a build is made for: sinking())
        let height = t.height * (-self.sinking()).exp();
        let below = |mark: Option<f64>, k: f64| mark.is_some_and(|m| height < k * record.scale * m);
        // (a build made to hold has its camera down the drone's course, and its bars' parts are as fine as their
        // distance from it asks: due where it would be if it weren't held, once the part under the drone is cut for
        // a drone that many times higher than it will be. On its course it's due again once it's that far under
        // the build's camera, and off it as soon as a build not held would be)
        let cut_height = self.cut_height(record);
        let under_cut = |share: f64| cut_height.is_some_and(|cut| height < share * cut);
        let split_follow = self.tunables.split_follow;
        if (below(record.split_height, split_follow) && (record.held.is_none() || under_cut(split_follow)))
            || below(record.holds, 1.0)
            || below(record.urgent, 1.0)
        {
            return true;
        }
        // (and flown aside of where it was built, once its part under the drone is cut for one far higher: the bars there
        // are long straight pieces that lie under the map's own surface, which hid a wide bar whole, for as long as the
        // drone stayed. A dive that turns into level flight left the course a held build was made for, 90 heights
        // aside, on the smooth triangles monkey, and 14.6% of the picture was missing in 8 replays of 8; levels not
        // made to hold had it too, in 4 flights of 6 from the monkey's head to an eye. 23 December 2026)
        if under_cut(self.tunables.aside_follow) {
            return true;
        }
        let outline = self.outline_within(d);
        if height >= outline {
            return false;
        }
        // (a build made to hold is outlined all along the drone's way down)
        match (record.camera, record.held) {
            (None, _) => true,
            (Some(_), Some(held)) => {
                !(crate::bars::away_from_way(t.camera_soon, held.from, held.camera) <= 0.5 * outline)
            }
            (Some(camera), None) => !(py_dist(camera, t.camera_soon) <= 0.5 * outline),
        }
    }

    /// The height of a drone the part of a level under the drone is cut for, when a build asked for now lands: a share
    /// of the part's distance from where the camera was that it was cut from (a build made to hold: down the drone's
    /// course). None for a level with no bar cut, right from any height.
    fn cut_height(&self, record: &Record) -> Option<f64> {
        let straight_down = record.scale * record.split_height?;
        Some(match record.held {
            Some(held) => held.share * py_dist(held.camera, self.tick.foot_soon),
            None => straight_down.hypot(CUT_SHARE * py_dist(record.center, self.tick.foot_soon)),
        })
    }

    /// How far down the drone dives while a build asked for now is made and lands (e-folds of its height: the
    /// floor's wait at the map's descent rate; 0 level or climbing). A level is due again by the drone's height
    /// then, and its build is made for it (CellFloor::build_ask()): a level's bars get their outlines once the drone
    /// is near enough to see them, and are cut finer as it comes lower, and asked for only once the drone was that
    /// low, each build landed a wait late for as long as a dive went on. The smooth knot dived at three heights a
    /// second, only its floor drawn (11 December 2026, tests/xr_loops.gd --only=floor): a level's outlines came in
    /// all at once, 1 to 2% of the picture, 17 to 29 times in 20 s (with no outlines, once); led, 12 to 16.
    fn sinking(&self) -> f64 {
        sinking(self.tick.descent, self.tick.floor_wait) * self.tunables.dive_lead
    }

    fn short(&self, d: i64) -> bool {
        match self.drawn.get(&d) {
            None => true,
            Some((_, record)) => !Self::covers(record, py_dist(record.center, self.tick.foot), self.window(d)),
        }
    }

    /// Whether level d, drawn, isn't there where the drone is: its build doesn't reach the point below. That point goes
    /// from one part of a body to another in a frame: as the triangles monkey's slow dive starts, 5.3 across its head,
    /// where level 2's build, made while the drone hovered, reached 4 round the point before. An old build is a little
    /// off till it's renewed; this one is as good as none.
    fn absent(&self, record: &Record) -> bool {
        !Self::covers(record, py_dist(record.center, self.tick.foot), 0.0)
    }

    /// What a build of level d asked for now puts right: (stake, how soon it's wanted)
    fn worth(&self, d: i64, shown: f64, quality: bool) -> (f64, f64) {
        let (t, u) = (self.tick, self.tunables);
        let window = self.window(d);
        let sinking = sinking(t.descent, t.floor_wait);
        let height_then = t.height * (-sinking).exp();
        let shown = if d >= t.plain {
            py_max(shown, fade(&t.fade, t.px0 * self.shrink(d) * sinking.exp(), u.fade_grain))
        } else {
            shown
        };
        let stake = u.ink * view_share(window, height_then, u.view_reach) * shown;
        let Some((_, record)) = self.drawn.get(&d) else { return (stake, 0.0) };
        if record.urgent.is_some_and(|m| height_then < record.scale * m) {
            return (stake * u.urgent_share, 0.0);
        }
        let reach = record.scale * record.window;
        let gap_now = py_dist(record.center, t.foot) + window - reach;
        let gap_soon = py_dist(record.center, t.foot_soon) + window - reach;
        if quality || !(gap_soon > 0.0) {
            return (stake * u.refresh, 0.0);
        }
        let missing = py_min(1.0, gap_soon / (2.0 * window));
        (stake * missing, if gap_now > 0.0 || t.speed <= 0.0 { 0.0 } else { -gap_now / t.speed })
    }

    /// Level d asked for (its build on a worker thread), unless a finished build of it still to write does for now
    fn ask(&self, actions: &mut Vec<Action>, d: i64, shown: f64, coarse: bool, (stake, needed_in): (f64, f64)) {
        let t = self.tick;
        let cost = if coarse { t.cost_coarse } else { t.cost_plain };
        let priority = priority(stake, needed_in, t.floor_wait, cost, self.tunables.urgency_time);
        if let Some(ready) = self.ready.get(&d)
            && ready.coarse >= coarse
            && !self.due(d, ready)
        {
            return;
        }
        let (center, reach) = self.plan(d);
        actions.push(Action::Ask { d, shown, coarse, priority, urgent: needed_in <= t.floor_wait, center, reach });
    }

    /// The finished builds of the levels shown written (write_ready()): those drawn short of the drone (urgent), or
    /// the rest, the most shown first and the coarser of those, while the tick has written under its faces
    fn write_ready(&mut self, actions: &mut Vec<Action>, wrote: i64, urgent: bool) -> i64 {
        let mut order: Vec<(f64, i64)> = self.ready.keys().map(|&d| (-self.shown_of(d).unwrap_or(0.0), d)).collect();
        order.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal).then(a.1.cmp(&b.1)));
        let mut written = wrote;
        for (_, d) in order {
            if written >= self.tunables.write_faces {
                break;
            }
            let Some(shown) = self.shown_of(d) else {
                self.ready.remove(&d);
                actions.push(Action::Drop { d });
                continue;
            };
            if shown <= 0.0 || self.short(d) != urgent {
                continue;
            }
            let mut record = self.ready.remove(&d).unwrap();
            written += record.faces.max(1);
            record.shown = shown;
            let has_object = !record.empty;
            self.drawn.insert(d, (has_object, record));
            actions.push(Action::Write { d, shown });
        }
        written - wrote
    }
}

/// How many e-folds of its height the drone comes down, at the map's descent rate, in a floor build's wait
pub fn sinking(descent: f64, floor_wait: f64) -> f64 {
    py_max(0.0, -descent) * floor_wait
}

/// The tick's decisions in flight (the worker threads building): drawn and ready by level, jobs the levels with builds
/// under way.
pub fn decide(
    tick: &Tick,
    tunables: &Tunables,
    drawn: Vec<(i64, bool, Record)>,
    ready: Vec<(i64, Record)>,
    jobs: &[i64],
) -> Decided {
    let mut levels = Levels {
        tick,
        tunables,
        drawn: drawn.into_iter().map(|(d, has_object, record)| (d, (has_object, record))).collect(),
        ready: ready.into_iter().collect(),
    };
    let mut actions = Vec::new();
    let (finest, plain, drawable) = (tick.finest, tick.plain, tick.drawable);
    // Writing, at most write_faces a tick (and one mesh however big): the finished builds of levels drawn short of the
    // drone first, then a fade step (the level furthest behind its colors), then the rest. A rebuilt level shows the
    // same picture a tick later, but one drawn short shows the floor through, and a level kept waiting for its colors
    // (builds written every tick of a fast dive) jumped several steps at once.
    let mut wrote = levels.write_ready(&mut actions, 0, true);
    let mut behind: Option<(f64, i64)> = None;
    for (&d, (has_object, record)) in &levels.drawn {
        let shown = levels.shown_of(d).unwrap_or(0.0);
        if *has_object && shown > 0.0 {
            let gap = (record.shown - shown).abs();
            // (Python's max of (gap, d) tuples: the biggest gap, the finest of those)
            if behind.is_none_or(|(g, b)| gap > g || gap == g && d > b) {
                behind = Some((gap, d));
            }
        }
    }
    if let Some((gap, d)) = behind
        && gap > 1e-9
        && wrote < tunables.write_faces
    {
        let shown = levels.shown_of(d).unwrap_or(0.0);
        let record = &mut levels.drawn.get_mut(&d).unwrap().1;
        record.shown = shown;
        wrote += record.faces;
        actions.push(Action::Recolor { d, shown });
    }
    wrote += levels.write_ready(&mut actions, wrote, false);
    // What to draw: the plain levels showing anything, then the coarse ones out to the sight, until one's bar holds the
    // whole view. One never drawn is asked for first in line, the walk going on past it until it's drawn. One drawn
    // from a build of when it was plain (diving, every level turns coarse in turn) is built coarse: its plain build
    // reaches past the sight, so it's never due, and it says nothing of a bar holding the view, so the walk went on to
    // the giant levels, every one drawn as it was when plain (50 levels of 8,500 bars where 20 were wanted).
    let mut wanted: std::collections::BTreeMap<i64, (f64, bool)> = std::collections::BTreeMap::new();
    for d in plain..=finest {
        let shown = levels.shown_of(d).unwrap_or(0.0);
        if shown > 0.0 {
            wanted.insert(d, (shown, false));
        }
    }
    let mut covered = false;
    let mut fresh = std::collections::BTreeSet::new();
    let mut d = plain - 1;
    while d >= drawable {
        wanted.insert(d, (1.0, true));
        let entry = levels.drawn.get(&d).map(|(_, record)| record.clone());
        match &entry {
            None => levels.ask(&mut actions, d, 1.0, true, levels.worth(d, 1.0, false)),
            Some(record) if levels.due(d, record) => {
                levels.ask(&mut actions, d, 1.0, true, levels.worth(d, 1.0, false))
            }
            Some(record) if !record.coarse => levels.ask(&mut actions, d, 1.0, true, levels.worth(d, 1.0, true)),
            _ => {}
        }
        fresh.insert(d);
        if entry.is_some_and(|record| record.cover) {
            covered = true;
            break;
        }
        d -= 1;
    }
    // The levels not wanted let go, and their builds still waiting (all but those built ahead of need below): diving,
    // those of the levels left behind stayed in line, some 230 ten seconds into a fast dive. (With `ahead`, the ones
    // between the finest shown and the finest too: a level is the finest for a loop's fall and shows at a third of the
    // next one's, and its first build, still under way between the two on a slow processor, was thrown away when it
    // was done and asked for all over again: each new level of a slow dive a build's time late. 25 December 2026)
    let finest_wanted = wanted.keys().next_back().copied().unwrap_or(plain - 1);
    let kept_to = levels.kept_to();
    let early = |d: i64| d == finest || tunables.ahead > 0.0 && finest_wanted < d && d <= kept_to;
    let freed: Vec<i64> = levels.drawn.keys().copied().filter(|d| !wanted.contains_key(d)).collect();
    for d in freed {
        levels.drawn.remove(&d);
        actions.push(Action::Free { d });
    }
    for &d in jobs {
        if !wanted.contains_key(&d) && !early(d) {
            actions.push(Action::Cancel { d });
        }
    }
    // The finest first: they're the ones under the drone. Asked for, a level stays as it is (or, new, undrawn: its bars
    // are a fraction of a pixel wide) until its build is done.
    let order: Vec<(i64, f64, bool)> = wanted.iter().rev().map(|(&d, &(shown, coarse))| (d, shown, coarse)).collect();
    for &(d, shown, coarse) in &order {
        let entry = levels.drawn.get(&d).map(|(_, record)| record.clone());
        if !fresh.contains(&d) && entry.as_ref().is_none_or(|record| levels.due(d, record)) {
            levels.ask(&mut actions, d, shown, coarse, levels.worth(d, shown, false));
        }
        if let Some((true, record)) = levels.drawn.get_mut(&d)
            && (record.shown - shown).abs() > 1e-9
            && wrote < tunables.write_faces
        {
            record.shown = shown;
            wrote += record.faces;
            actions.push(Action::Recolor { d, shown });
        }
    }
    // The next finer levels built ahead of need, kept until they fade in (write_ready()): diving, a new level comes in
    // every quarter of a second or so, and asked for only once it showed, it came in half faded in (the Penrose
    // sphere's dive: a level that should have been drawn half shown missing in two thirds of the ticks). Worth what one
    // shows once it fades in (its first step), wanted once its bars are min_bar_px wide: diving, the drone's height
    // falls and its bars widen.
    let from = if tunables.ahead > 0.0 && tick.descent < 0.0 { plain.max(finest_wanted + 1) } else { finest };
    for d in from..=levels.ahead_to() {
        if d < plain || wanted.contains_key(&d) {
            continue;
        }
        let ready = levels.ready.get(&d).cloned();
        if ready.as_ref().is_none_or(|record| levels.due(d, record)) {
            let stake = levels.worth(d, 1.0 / tunables.fade_steps, false).0;
            levels.ask(&mut actions, d, 0.0, false, (stake, levels.wide_in(d)));
        }
    }
    let absent = levels.drawn.iter().filter(|(_, (_, record))| levels.absent(record)).map(|(&d, _)| d).collect();
    Decided { actions, wanted: order, covered, absent }
}
