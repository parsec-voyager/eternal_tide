//! Automatic resolution on a screen, for every kind of map: the share of the view's pixels, across and down, its 3D
//! picture is drawn in and then scaled up to the view (Godot's scaling_3d_scale, set by resolution.gd), lowered while
//! the graphics card can't keep up and raised again as it can. The HUD, the panel and the menu are drawn over it at the
//! view's own pixels. At a share of 1 Godot draws straight into the view, so a card that keeps up draws what it drew
//! without this, to the pixel.
//!
//! Only the card's own lateness counts. A frame held up by the processor, a map loading or a shader being compiled takes
//! as long at any resolution, so what a frame took is held against the time the card says it worked on it. Where a card
//! doesn't tell (Godot's Metal renderer: a Mac), it's taken to be the card's doing while the processor had time to spare.
//!
//! A headset's own system sizes its view (docs/quest.md, "Dynamic resolution"), and scaling_3d_scale draws nothing there.
//! The Mandelbrot floor has had its own since before this, for its one costly picture alone (low_pass.rs): its map's
//! Auto Resolution. While that's on the view is left whole (resolution.gd).

use godot::prelude::*;

/// The share goes by so many steps to the whole: each new one has the view's buffers made anew
const STEPS: f64 = 20.0;
/// Frames that take SLOW times what they may are late: the card's doing where it was at work for FULL of the time a frame
/// may take (the system that puts the picture on the screen takes some too). A frame the processor alone was too long
/// over counts as on time, unless the card took longer still (untold: unless it took less than SPARE of the frame)
const SLOW: f64 = 1.04;
const FULL: f64 = 0.85;
const SPARE: f64 = 0.6;
/// How much of a frame's time the card is to be at work after a change, down or up. Between this and late frames nothing
/// changes, so a view near the edge doesn't pulse
const ROOM: f64 = 0.8;
/// The most a look takes off the share, as a part of it: told the card's time, and untold
const MOST_DOWN: f64 = 0.5;
const MOST_DOWN_UNTOLD: f64 = 0.8;
/// Seconds of frames looked at together, and the least number of them. Frames further apart than APART weren't in a row
const WINDOW: f64 = 0.5;
const FRAMES: usize = 4;
const APART: f64 = 1.0;
/// Frames let go by after a change: the card's times come some frames late, and the first at a new size has its buffers
/// to make
const LATE: usize = 4;
/// Seconds from a change to a step up that fits by the card's time. One that doesn't is tried all the same after WAIT
/// unless the card is at work for FULL of the time: with little to do it lowers its clock, and then says it's busier than
/// it need be. A try that has late frames within PROVED seconds was one too far: it's taken back, and the next waits
/// twice as long, to MOST_WAIT
const SURE: f64 = 1.0;
const WAIT: f64 = 4.0;
const MOST_WAIT: f64 = 128.0;
const PROVED: f64 = 4.0;

/// What a frame took (all in seconds)
#[derive(Clone, Copy)]
pub(crate) struct Told {
    /// From the frame before it to this one, and the most it may be
    pub after: f64,
    pub may: f64,
    /// How long the graphics card worked on it (0: it doesn't tell), and the processor
    pub card: f64,
    pub processor: f64,
}

/// The share of the view's pixels, across and down, and the frames it goes by
pub(crate) struct Share {
    /// In steps, all of them the whole
    now: f64,
    /// Seconds since it changed, and from a change to the next step up that's a try
    since: f64,
    wait: f64,
    /// The last change was a try
    tried: bool,
    /// Frames still to let go by, and those looked at: how many, their time together and their longest, and the card's
    skip: usize,
    frames: usize,
    spent: f64,
    longest: f64,
    card: f64,
}

impl Share {
    pub(crate) fn new() -> Share {
        let (since, spent, longest, card) = (0.0, 0.0, 0.0, 0.0);
        Share { now: STEPS, since, wait: WAIT, tried: false, skip: LATE, frames: 0, spent, longest, card }
    }

    pub(crate) fn now(&self) -> f64 {
        self.now / STEPS
    }

    /// A frame drawn, and the share for the next: never under least
    pub(crate) fn frame(&mut self, told: Told, least: f64) -> f64 {
        self.look(told, (least * STEPS - 1e-6).ceil().clamp(1.0, STEPS));
        self.now()
    }

    fn look(&mut self, told: Told, least: f64) {
        if self.now < least {
            self.change(least);
        }
        if !(told.after > 0.0 && told.after <= APART && told.may > 0.0) {
            return self.look_again();
        }
        self.since += told.after;
        if self.skip > 0 {
            self.skip -= 1;
            return;
        }
        let tells = told.card > 0.0;
        let own = told.processor > told.may
            && if tells { told.processor > told.card } else { told.processor > SPARE * told.after };
        let after = if own { told.may } else { told.after };
        self.frames += 1;
        self.spent += after;
        self.longest = self.longest.max(after);
        self.card += told.card;
        if self.spent < WINDOW || self.frames < FRAMES {
            return;
        }
        // (a lone long frame aside)
        let took = (self.spent - self.longest) / (self.frames - 1) as f64;
        let card = self.card / self.frames as f64;
        self.look_again();
        let (late, full) = (took > SLOW * told.may, card > FULL * told.may);
        if late && (full || !tells) {
            if self.tried && self.since < PROVED {
                self.wait = (2.0 * self.wait).min(MOST_WAIT);
                self.change(self.now - 1.0);
            } else {
                // (its time goes by its pixels, but for what doesn't, so the next look may take off more)
                let most = if tells { MOST_DOWN } else { MOST_DOWN_UNTOLD };
                let fits = (ROOM * told.may / if tells { card } else { took }).sqrt().max(most);
                self.wait = WAIT;
                self.change((self.now * fits).floor().min(self.now - 1.0).max(least));
            }
        } else if !late && self.now < STEPS {
            let up = self.now + 1.0;
            let fits = tells && card * (up / self.now).powi(2) < ROOM * told.may;
            if fits && self.since >= SURE {
                self.change(up);
            } else if !full && self.since >= self.wait {
                self.change(up);
                self.tried = true;
            }
        }
    }

    /// Frames in a row begin anew
    fn look_again(&mut self) {
        (self.frames, self.spent, self.longest, self.card) = (0, 0.0, 0.0, 0.0);
    }

    fn change(&mut self, steps: f64) {
        self.now = steps;
        (self.since, self.skip, self.tried) = (0.0, LATE, false);
        self.look_again();
    }
}

/// For resolution.gd: `ErViewShare.make()`, anew each time Auto Resolution goes on
#[derive(GodotClass)]
#[class(base = RefCounted, no_init)]
pub struct ErViewShare {
    share: Share,
}

#[godot_api]
impl ErViewShare {
    #[func]
    fn make() -> Gd<ErViewShare> {
        Gd::from_object(ErViewShare { share: Share::new() })
    }

    /// A frame drawn (after: from the one before it to this; may: the most that may be; card, processor: how long each
    /// worked on it, the card's 0 where it isn't told; all in seconds): the share of the view's pixels to draw the next
    /// at, across and down, never under least
    #[func]
    fn frame(&mut self, after: f64, may: f64, card: f64, processor: f64, least: f64) -> f64 {
        self.share.frame(Told { after, may, card, processor }, least)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MAY: f64 = 1.0 / 60.0;
    const LEAST: f64 = 0.25;
    /// Of a view's time on the card, what doesn't go by its pixels (s)
    const REST: f64 = 0.002;

    /// How a screen takes its frames: at its refreshes, with frames waiting in line or each waited for, or as they come
    #[derive(Clone, Copy, Debug, PartialEq)]
    enum Sync {
        Line,
        Each,
        Free,
    }

    /// A made-up graphics card and its screen
    struct Screen {
        sync: Sync,
        refresh: f64,
        /// Whether the card tells its time, and whether it slows its clock down till it's 0.85 busy (a laptop's), and how
        /// fast that is now
        tells: bool,
        saves: bool,
        clock: f64,
        /// The processor's time for a frame
        processor: f64,
        /// When the card is done with the last frame, and when that was shown
        done: f64,
        shown: f64,
        share: Share,
    }

    /// What a flight had: seconds of late frames, the least and the most share, and how many times it changed
    #[derive(Debug)]
    struct Flown {
        late: f64,
        least: f64,
        most: f64,
        changes: usize,
    }

    impl Screen {
        fn new(sync: Sync, hertz: f64) -> Screen {
            let (tells, saves, clock, processor) = (true, false, 1.0, 0.003);
            let share = Share::new();
            Screen { sync, refresh: 1.0 / hertz, tells, saves, clock, processor, done: 0.0, shown: 0.0, share }
        }

        /// The least time a frame may take, as resolution.gd has it
        fn may(&self) -> f64 {
            self.refresh.max(MAY)
        }

        /// So many seconds of a view that would take the card so long (s) at all its pixels
        fn fly(&mut self, seconds: f64, whole: f64) -> Flown {
            let mut flown = Flown { late: 0.0, least: 1.0, most: 0.0, changes: 0 };
            let until = self.shown + seconds;
            while self.shown < until {
                let work = REST + whole * self.share.now().powi(2);
                let card = work / self.clock;
                let shown = match self.sync {
                    Sync::Free => self.shown + card.max(self.refresh).max(self.processor),
                    Sync::Each => {
                        self.shown + (card.max(self.processor) / self.refresh - 1e-6).ceil().max(1.0) * self.refresh
                    }
                    Sync::Line => {
                        // (begun once the one before is done, two of them waiting at the most)
                        let begun = self.done.max(self.shown - 2.0 * self.refresh) + (self.processor - card).max(0.0);
                        self.done = begun + card;
                        ((self.done / self.refresh - 1e-6).ceil() * self.refresh).max(self.shown + self.refresh)
                    }
                };
                let after = shown - self.shown;
                self.shown = shown;
                if self.saves {
                    let busy = card / after;
                    self.clock = (self.clock * (busy / 0.85).powf(0.1)).clamp(0.3, 1.0);
                }
                let before = self.share.now();
                let told = Told {
                    after,
                    may: self.may(),
                    card: if self.tells { card } else { 0.0 },
                    processor: self.processor,
                };
                let share = self.share.frame(told, LEAST);
                flown.late += if card.max(self.processor) > SLOW * self.may() { after } else { 0.0 };
                flown.changes += (share != before) as usize;
                (flown.least, flown.most) = (flown.least.min(share), flown.most.max(share));
            }
            flown
        }
    }

    const SYNCS: [Sync; 3] = [Sync::Line, Sync::Each, Sync::Free];
    /// Views' times on the card at all their pixels (s): from a little too slow to ten times
    const VIEWS: [f64; 5] = [0.018, 0.025, 0.040, 0.080, 0.150];

    /// The share at which such a view takes the card so much of the time a frame may take
    fn fits(whole: f64, may: f64, busy: f64) -> f64 {
        ((busy * may - REST) / whole).sqrt().clamp(LEAST, 1.0)
    }

    /// A card that keeps up has every pixel drawn, whatever else holds frames up: long ones now and then, a processor too
    /// slow for the map, ten seconds of a map loading
    #[test]
    fn a_card_that_keeps_up_draws_every_pixel() {
        for sync in SYNCS {
            for hertz in [60.0, 75.0, 144.0] {
                for tells in [true, false] {
                    let mut screen = Screen::new(sync, hertz);
                    screen.tells = tells;
                    // (where each frame is waited for, one a hair past a refresh of a quicker screen takes the next)
                    let whole = if sync == Sync::Each { 0.9 * screen.refresh.min(MAY) - REST } else { 0.0135 };
                    for k in 0..60 {
                        screen.processor = [0.003, 0.003, 0.030, 0.200][k % 4];
                        let flown = screen.fly(1.0, whole);
                        assert_eq!(flown.least, 1.0, "{sync:?} at {hertz}, told {tells}: {flown:?} with {k}");
                    }
                }
            }
        }
    }

    /// A view too heavy is at its rate again in a few seconds, and stays there with as many pixels as fit
    #[test]
    fn a_heavy_view_comes_to_rest_at_its_rate() {
        for sync in SYNCS {
            for hertz in [50.0, 60.0, 75.0, 144.0] {
                for whole in VIEWS {
                    let mut screen = Screen::new(sync, hertz);
                    let first = screen.fly(6.0, whole);
                    assert!(first.late < 3.0, "{sync:?} at {hertz}, {whole}: {first:?}");
                    let flown = screen.fly(120.0, whole);
                    let case = format!("{sync:?} at {hertz}, {whole}: {flown:?}");
                    assert!(flown.late < 3.0, "{case}");
                    assert!(flown.least > fits(whole, screen.may(), ROOM) - 1.5 / STEPS, "{case}");
                    assert!(flown.changes < 14, "{case}");
                }
            }
        }
    }

    /// Untold, it's there too, by trying
    #[test]
    fn untold_it_comes_to_rest_by_trying() {
        for sync in SYNCS {
            for whole in VIEWS {
                let mut screen = Screen::new(sync, 60.0);
                screen.tells = false;
                let first = screen.fly(10.0, whole);
                assert!(first.late < 6.0, "{sync:?}, {whole}: {first:?}");
                screen.fly(120.0, whole);
                let flown = screen.fly(120.0, whole);
                let case = format!("{sync:?}, {whole}: {flown:?}");
                assert!(flown.late < 4.0, "{case}");
                assert!(flown.least > fits(whole, MAY, 1.0) - 2.5 / STEPS, "{case}");
            }
        }
    }

    /// Past a heavy view every pixel is drawn again, though a card that lowers its clock says it's as busy as before
    #[test]
    fn past_a_heavy_view_every_pixel_is_drawn_again() {
        for sync in SYNCS {
            for (tells, saves, within) in [(true, false, 15.0), (true, true, 90.0), (false, false, 120.0)] {
                let mut screen = Screen::new(sync, 60.0);
                (screen.tells, screen.saves) = (tells, saves);
                let heavy = screen.fly(10.0, 0.040);
                assert!(heavy.least < 0.7, "{sync:?}: {heavy:?}");
                screen.fly(within, 0.008);
                assert_eq!(screen.share.now(), 1.0, "{sync:?}, told {tells}, saves {saves}");
            }
        }
    }

    /// At five frames a second it's lowered all the same, as far as it may be and no further
    #[test]
    fn five_frames_a_second() {
        for tells in [true, false] {
            let mut screen = Screen::new(Sync::Line, 60.0);
            screen.tells = tells;
            let flown = screen.fly(20.0, 0.5);
            assert!((flown.least - LEAST).abs() < 1e-9 && (screen.share.now() - LEAST).abs() < 1e-9, "{flown:?}");
        }
    }

    /// The least it may be raised (a smaller window), the share is raised to it, and a view already small enough stays whole
    #[test]
    fn never_under_the_least() {
        let mut screen = Screen::new(Sync::Free, 60.0);
        screen.fly(20.0, 0.5);
        let told = Told { after: 0.1, may: MAY, card: 0.1, processor: 0.003 };
        assert!((screen.share.frame(told, 0.62) - 0.65).abs() < 1e-9);
        for _ in 0..100 {
            assert_eq!(screen.share.frame(told, 1.7), 1.0);
        }
        // (at the least it can still come up)
        for least in 5..20 {
            let least = least as f64 / STEPS;
            let mut share = Share::new();
            let mut fly = |card: f64| {
                let told = Told { after: MAY.max(card), card, ..told };
                (0..4000).map(|_| share.frame(told, least)).last().unwrap()
            };
            assert_eq!([fly(1.0), fly(0.003)], [least, 1.0]);
        }
    }
}
