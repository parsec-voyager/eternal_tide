//! What a floor drawn through a lower resolution pass needs whatever it draws (the add-on's auto_resolution.py and the
//! Mandelbrot floor's lens): the share of the view's pixels to draw at, lowered while frames miss the display's refresh
//! (AutoResolution), and the lens the pass is taken through (lens()): the view's own on a screen, on a headset one wide
//! enough for both eyes, so a single pass, taken from between them, serves both. The sphere maps' node and the
//! Mandelbrot floor's (mandelbrot.rs) use these; only the sphere maps' ask for a headset's own count (headset()).

use crate::earth::{HEADSET_HALF_HEIGHT, HEADSET_TANGENTS};
use crate::sphere::passes::headset;
use godot::classes::camera_3d::KeepAspect;
use godot::classes::{Camera3D, DisplayServer, Engine, Viewport};
use godot::prelude::*;
use std::collections::VecDeque;
use std::time::Instant;

/// Auto resolution (the add-on's auto_resolution.py). A frame later than it's due by more than MISSED_FRAME of a refresh
/// missed the display's (at 60 Hz it took two, 33 ms; flight jitters a few ms around 16.7 without missing any). It's due
/// at the next refresh, or the first one after the game's own cap lets it go (held_to(); till 25 December 2026 25 ms
/// were too many on any screen: at 30 Hz, or a cap of 30, every frame was late, and the picture went to its least and
/// stayed there). MISSED_TO_LOWER of the last RECENT_FRAMES lower the resolution a step (a lone hitch doesn't), and
/// FAST_FRAMES_TO_RAISE in a row without a miss raise it a step. A step up that turns out too slow doubles the wait
/// before trying it again (up to MAX_RAISE_WAIT), so a resolution on the edge doesn't pulse. Frames further apart than
/// IN_FLIGHT seconds aren't frames in a row (a tenth of a second till 24 December 2026: a PC at under ten frames a
/// second, the one that needs it most, never had its resolution lowered).
const MISSED_FRAME: f64 = 0.5;
/// The refresh interval (s) of a screen that doesn't tell its rate, or has a quicker one (the picture isn't made coarser
/// for more than 60 frames a second), and with a headset on, where the monitor isn't waited for; and how often the screen
/// is asked (s)
const REFRESH: f64 = 1.0 / 60.0;
const ASKED: f64 = 1.0;
const RECENT_FRAMES: usize = 12;
const MISSED_TO_LOWER: usize = 2;
const FAST_FRAMES_TO_RAISE: usize = 60;
const MAX_RAISE_WAIT: usize = 480;
const RESOLUTION_STEP: f64 = 0.05;
/// The least share drawn at, whatever a map or the panel asks for (the add-on's auto_resolution.MIN_RESOLUTION; the
/// panel's Resolution slider starts there too)
pub(crate) const MIN_RESOLUTION: f64 = 0.2;
const IN_FLIGHT: f64 = 0.5;
/// A headset's. Its frames don't come a refresh or two apart as a screen's do: with the GPU full they come evenly, a
/// little slower than the display (56 a second of 72: 17.8 ms each, none of them a "missed frame" by a screen's
/// count, every one a judder of the whole view), and on a screen's numbers a dive sat there for good. So there the
/// frames of the last HEADSET_FRAMES (a second) are averaged: slower than the display's refresh by HEADSET_SLOW lowers
/// the resolution a step (a loop's one long frame is a seventieth of that second: it doesn't), and after
/// HEADSET_RAISE frames at the display's rate (within HEADSET_KEPT of it) it's raised a step, the wait doubling (up
/// to HEADSET_MAX_RAISE_WAIT) when a step up turns out one too far.
const HEADSET_FRAMES: usize = 72;
const HEADSET_SLOW: f64 = 1.04;
const HEADSET_KEPT: f64 = 1.02;
const HEADSET_RAISE: usize = 216;
const HEADSET_MAX_RAISE_WAIT: usize = 1728;

/// The share of the view's pixels, across and down, the floor is worked out at (the add-on's AutoResolution): it drops
/// a step while frames miss the display's refresh and comes back up once they've kept up for a while
#[derive(Clone)]
pub(crate) struct AutoResolution {
    /// A multiple of RESOLUTION_STEP, up to the setting
    resolution: Option<f64>,
    fast_frames: usize,
    recent_missed: VecDeque<bool>,
    raise_wait: usize,
    /// The last step was up, so slowing down now means it was one too far
    raised: bool,
    last_draw: Option<Instant>,
    /// The screen's refresh interval (s), when it was asked, and how long after the last a frame is due (s: held_to())
    screen: f64,
    asked: Option<Instant>,
    due: f64,
    /// A headset's refresh interval (s), if it's one that's drawn to (headset())
    headset: Option<f64>,
    /// Frames since the resolution last changed, and the last frames' lengths (s) (a headset's)
    since_change: usize,
    intervals: VecDeque<f64>,
    /// The last judgement lowered it: the next is of the new share's first half second alone (a headset's)
    stepping: bool,
}

impl AutoResolution {
    pub(crate) fn new() -> AutoResolution {
        AutoResolution {
            resolution: None,
            fast_frames: 0,
            recent_missed: VecDeque::new(),
            raise_wait: FAST_FRAMES_TO_RAISE,
            raised: false,
            last_draw: None,
            screen: REFRESH,
            asked: None,
            due: REFRESH,
            headset: None,
            since_change: 0,
            intervals: VecDeque::new(),
            stepping: false,
        }
    }

    /// Drawn to a headset whose display refreshes so many times a second (None: a screen): its misses counted by
    /// that, and no missed frame put up with
    pub(crate) fn headset(&mut self, refresh: Option<f64>) {
        let interval = refresh.filter(|hz| *hz > 1.0).map(|hz| 1.0 / hz);
        if interval.is_some() != self.headset.is_some() {
            self.raise_wait = if interval.is_some() { HEADSET_RAISE } else { FAST_FRAMES_TO_RAISE };
            self.intervals.clear();
        }
        self.headset = interval;
    }

    /// The resolution to draw at now. top: the setting (the most it may draw at), on: whether it adjusts itself
    pub(crate) fn current(&mut self, top: f64, on: bool) -> f64 {
        let top = top.clamp(MIN_RESOLUTION, 1.0);
        if !on {
            return top;
        }
        if self.resolution.is_none_or(|resolution| resolution > top) {
            self.resolution = Some(top);
        }
        self.resolution.unwrap_or(top)
    }

    /// The pace frames are held to now: the screen's, or the headset's (headset()), or that of the game's own cap (frames
    /// a second, 0 for none: the spectator view's, and a PC's headset's while it's asleep, xr.gd). On a screen a capped
    /// frame waits for a refresh too, the first after its time.
    fn held_to(&mut self, screen: f64, cap: f64) {
        let capped = if cap > 0.0 { 1.0 / cap } else { 0.0 };
        let due = match self.headset {
            Some(refresh) => refresh.max(capped),
            // (a cap at the screen's own rate, told a little apart, is no refresh more)
            None => screen * (capped / screen - 0.05).ceil().max(1.0),
        };
        if due != self.due {
            // The frame it changed in was held to neither, and a headset's frames before it were held to the old
            (self.due, self.last_draw) = (due, None);
            self.intervals.clear();
        }
    }

    /// As a frame draws: only frames drawn one after another, as in flight, change the resolution
    pub(crate) fn drawn(&mut self, top: f64, on: bool) {
        let now = Instant::now();
        if on {
            if self.asked.is_none_or(|asked| (now - asked).as_secs_f64() >= ASKED) {
                (self.asked, self.screen) = (Some(now), screen_refresh());
            }
            self.held_to(self.screen, Engine::singleton().get_max_fps() as f64);
        }
        if let Some(last) = self.last_draw {
            let interval = (now - last).as_secs_f64();
            if interval < IN_FLIGHT && on {
                self.adjust(interval, top);
            }
        }
        self.last_draw = Some(now);
    }

    fn adjust(&mut self, interval: f64, top: f64) {
        let top = top.clamp(MIN_RESOLUTION, 1.0);
        let current = self.current(top, true);
        if self.headset.is_some() {
            let refresh = self.due;
            if self.intervals.len() == HEADSET_FRAMES {
                self.intervals.pop_front();
            }
            self.intervals.push_back(interval);
            self.since_change += 1;
            // Judged on a second's frames; after a step down on the new share's first half second alone, so a view far
            // too heavy comes down two steps a second, not one
            let needed = if self.stepping { HEADSET_FRAMES / 2 } else { HEADSET_FRAMES };
            if self.intervals.len() < needed {
                return;
            }
            let mean = self.intervals.iter().sum::<f64>() / self.intervals.len() as f64;
            if mean > HEADSET_SLOW * refresh && current > MIN_RESOLUTION {
                let lower = ((current - RESOLUTION_STEP) / RESOLUTION_STEP).round() * RESOLUTION_STEP;
                self.resolution = Some(lower.max(MIN_RESOLUTION));
                self.raise_wait =
                    if self.raised { (self.raise_wait * 2).min(HEADSET_MAX_RAISE_WAIT) } else { HEADSET_RAISE };
                self.raised = false;
                // (the old share's frames forgotten: half of them kept, as till 18 December 2026, were half of the next
                // judgement, and a view 9% slow that one step mended was lowered a second step; the code review of 17
                // December)
                self.intervals.clear();
                self.stepping = true;
                self.since_change = 0;
            } else if self.since_change >= self.raise_wait && mean <= HEADSET_KEPT * refresh && current < top {
                self.resolution = Some((current + RESOLUTION_STEP).min(top));
                self.raised = true;
                self.intervals.clear();
                self.stepping = false;
                self.since_change = 0;
            } else {
                self.stepping = false;
            }
            return;
        }
        let missed = interval > self.due + MISSED_FRAME * self.screen;
        if self.recent_missed.len() == RECENT_FRAMES {
            self.recent_missed.pop_front();
        }
        self.recent_missed.push_back(missed);
        self.fast_frames = if missed { 0 } else { self.fast_frames + 1 };
        if self.recent_missed.iter().filter(|missed| **missed).count() >= MISSED_TO_LOWER && current > MIN_RESOLUTION {
            let lower = ((current - RESOLUTION_STEP) / RESOLUTION_STEP).round() * RESOLUTION_STEP;
            self.resolution = Some(lower.max(MIN_RESOLUTION));
            self.raise_wait =
                if self.raised { (self.raise_wait * 2).min(MAX_RAISE_WAIT) } else { FAST_FRAMES_TO_RAISE };
            self.raised = false;
            self.recent_missed.clear();
            self.fast_frames = 0;
        } else if self.fast_frames >= self.raise_wait && current < top {
            self.resolution = Some((current + RESOLUTION_STEP).min(top));
            self.raised = true;
            self.fast_frames = 0;
        }
    }
}

/// The refresh interval of the screen the game's window is on (s), REFRESH at the least
fn screen_refresh() -> f64 {
    let rate = if headset().is_some() { 0.0 } else { DisplayServer::singleton().screen_get_refresh_rate() as f64 };
    if rate > 1.0 { REFRESH.max(1.0 / rate) } else { REFRESH }
}

/// A view's lens: the tangents of its half angles across and up, and its pixels to a unit of tangent
pub(crate) struct Lens {
    pub across: f64,
    pub up: f64,
    pub pixels: f64,
}

/// The lens of the view drawn to. A headset's (eye: its eye's pixels): wide enough for both eyes' sides (and the head
/// free to turn a little), its eye's pixels over the tangents they span (both as the Earth's view() takes them).
/// A screen's: its camera's, over it the viewport's pixels at its 3D scale (resolution.gd's).
pub(crate) fn lens(viewport: &Gd<Viewport>, camera: &Gd<Camera3D>, eye: Option<Vector2>) -> Option<Lens> {
    if let Some(size) = eye {
        let (across, up) = HEADSET_TANGENTS;
        return (size.y >= 1.0).then(|| Lens { across, up, pixels: 0.5 * size.y as f64 / HEADSET_HALF_HEIGHT });
    }
    let size = viewport.get_visible_rect().size * viewport.get_scaling_3d_scale();
    if !(size.x >= 1.0 && size.y >= 1.0) {
        return None;
    }
    let (half, aspect) = ((0.5 * camera.get_fov() as f64).to_radians().tan(), (size.x / size.y) as f64);
    // (fly.gd keeps the lens's width: the field of view is across)
    let (across, up) =
        if camera.get_keep_aspect_mode() == KeepAspect::WIDTH { (half, half / aspect) } else { (half * aspect, half) };
    Some(Lens { across, up, pixels: 0.5 * size.y as f64 / up })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn headset() -> AutoResolution {
        let mut auto = AutoResolution::new();
        auto.headset(Some(72.0));
        auto.held_to(REFRESH, 0.0);
        auto
    }

    /// Frames of a headset's so much longer than its refresh
    fn frames(auto: &mut AutoResolution, count: usize, slow: f64) {
        for _ in 0..count {
            auto.adjust(slow / 72.0, 1.0);
        }
    }

    /// A screen refreshing at a rate, the game's frames capped or not (0)
    fn screen(auto: &mut AutoResolution, rate: f64, cap: f64) {
        auto.screen = REFRESH.max(1.0 / rate);
        auto.held_to(auto.screen, cap);
    }

    /// Frames that come when they're due leave the picture whole, whatever they're held to; twice as late, it's lowered
    #[test]
    fn a_slow_pace_isnt_a_slow_card() {
        for (rate, cap) in [(60.0, 0.0), (144.0, 0.0), (30.0, 0.0), (23.976, 0.0), (60.0, 30.0), (144.0, 30.0)] {
            let mut auto = AutoResolution::new();
            screen(&mut auto, rate, cap);
            let due = 1.0 / rate.min(60.0).min(if cap > 0.0 { cap } else { 60.0 });
            for i in 0..600 {
                auto.adjust(due * [1.1, 0.9][i % 2], 1.0);
            }
            assert_eq!(auto.current(1.0, true), 1.0, "{rate} Hz, capped at {cap}");
            for _ in 0..RECENT_FRAMES {
                auto.adjust(2.0 * due, 1.0);
            }
            assert!(auto.current(1.0, true) < 0.8, "{rate} Hz, capped at {cap}: twice as long");
        }
    }

    /// The spectator view's 50 a second on a screen of 60: a frame in six waits for a second refresh
    #[test]
    fn a_cap_between_two_refreshes() {
        let mut auto = AutoResolution::new();
        screen(&mut auto, 60.0, 50.0);
        for i in 0..600 {
            auto.adjust(if i % 5 == 0 { 2.0 / 60.0 } else { 1.0 / 60.0 }, 1.0);
        }
        assert_eq!(auto.current(1.0, true), 1.0);
    }

    /// A PC's headset asleep, its frames held to 30 a second, and awake again: whole all along, and none of the sleep's
    /// frames counted once it's awake
    #[test]
    fn a_sleeping_headset_keeps_the_picture_whole() {
        let mut auto = AutoResolution::new();
        auto.headset(Some(90.0));
        auto.held_to(REFRESH, 30.0);
        for _ in 0..300 {
            auto.adjust(1.0 / 30.0, 1.0);
        }
        assert_eq!(auto.current(1.0, true), 1.0);
        auto.last_draw = Some(Instant::now());
        auto.held_to(REFRESH, 0.0);
        assert!(auto.last_draw.is_none(), "the frame it wakes in isn't judged");
        for _ in 0..2 * HEADSET_FRAMES {
            auto.adjust(1.0 / 90.0, 1.0);
            assert_eq!(auto.current(1.0, true), 1.0);
        }
        // (awake, 30 a second is slow)
        for _ in 0..HEADSET_FRAMES {
            auto.adjust(1.0 / 30.0, 1.0);
        }
        assert!(auto.current(1.0, true) < 1.0);
    }

    /// A headset's view 9% slow that one step mends is lowered that one step: the second's frames after it are
    /// judged alone, not half with the slow ones before it
    #[test]
    fn one_step_where_one_mends_it() {
        let mut auto = headset();
        frames(&mut auto, HEADSET_FRAMES, 1.09);
        assert!((auto.current(1.0, true) - (1.0 - RESOLUTION_STEP)).abs() < 1e-9);
        // (two seconds at the display's rate: short of HEADSET_RAISE, which would bring it back up)
        frames(&mut auto, 2 * HEADSET_FRAMES, 1.0);
        assert!((auto.current(1.0, true) - (1.0 - RESOLUTION_STEP)).abs() < 1e-9);
    }

    /// A view that stays slow comes down a step each half second after the first
    #[test]
    fn two_steps_a_second_while_slow() {
        let mut auto = headset();
        frames(&mut auto, HEADSET_FRAMES, 1.2);
        frames(&mut auto, HEADSET_FRAMES, 1.2);
        assert!((auto.current(1.0, true) - (1.0 - 3.0 * RESOLUTION_STEP)).abs() < 1e-9);
    }
}
