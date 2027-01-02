//! Automatic resolution for the solid fractals in a headset: the share of the view's pixels their picture is drawn in
//! (march_low.rs), as sharp as the headset's rate allows.
//!
//! The headset's system does most of it. It has the view drawn in a part of its pixels, across and down, and keeps that
//! part as big as the GPU can keep up with (docs/quest.md, "Dynamic resolution"): from all of them to half, in a second
//! or two. The fractal's picture is a share of that part, so its pixels go by the two multiplied, and a view of a
//! fractal gets as many whatever the share: the sponge at an edge had 0.64 of the view at a share of 0.7 and 0.88 at 0.5
//! (24 December 2026), 0.45 and 0.44 of all of them. So the share only keeps the system's part near the top of its
//! range. Under LOW the share goes down, and the part comes up by as much: the fractal's as sharp as it was, all else in
//! view sharper, and there's room again for a heavier view. With all of the view drawn it goes up. While frames are slow
//! it doesn't wait for the system, but takes a jump to what their time says fits: the system may be a second or two late,
//! and in a flight's first eight it left all of the view drawn at 27 frames a second (24 December 2026).
//!
//! A view that opens is felt first, before it's seen (main.gd's draw_unseen()): drawn at the LEAST share, then at as much
//! more as the GPU's time leaves room for, a look every few frames. It began at the map's own share till 1 January 2027:
//! up to five times the pixels that fit, for the half second it took to be told so. What fits is then drawn at once,
//! whatever part the system has the view drawn in, and no more of it while that part comes up: after a heavy map it may be
//! near half still.
//!
//! Another headset's system may leave the view's size alone for good. There the GPU's time says when to stop; where that
//! isn't told either, a step up that turns out one too far is taken back, and tried again after twice as long.

/// The least share. With the least part the picture is a tenth of the view's pixels across: near the Mandelbox 72 frames
/// a second take an eighth.
const LEAST: f64 = 0.2;
/// The system's part of the view's pixels, across or down: kept over LOW, all of them over ALL. It's on its way up where
/// a look finds it RISING times what the last did.
const LOW: f64 = 0.8;
const ALL: f64 = 0.99;
const RISING: f64 = 1.02;
/// For its first so many seconds a view just opened waits for the part to come up by itself, with the GPU less busy than
/// this part of a frame (the system keeps it 0.93 busy, and is a second or two late)
const LATE: f64 = 2.0;
const SPARE: f64 = 0.9;
/// The share goes up and down by STEP at the least and MOST_STEP at the most at a look (but for the jump, which leaves
/// a MOST_STEP of room for the part to come up again). Up by more than STEP only as long as the GPU's own time stays under ROOM of a frame: the
/// headset's own work isn't in it while it's short, some 3 ms, and its clock goes up only once it's busy.
const STEP: f64 = 1.03;
const MOST_STEP: f64 = 1.1;
const ROOM: f64 = 0.7;
/// Frames so many times as long as the display's are slow (the headset's come evenly, a little slower than its display,
/// once the GPU is full)
const SLOW: f64 = 1.04;
/// Seconds of frames looked at together, and the least number of them; frames further apart than IN_FLIGHT aren't in a row
const WINDOW: f64 = 0.5;
const FRAMES: usize = 4;
const IN_FLIGHT: f64 = 0.5;
/// Seconds from a change to a step up after one that was too far: twice as long after each, to this
const MOST_WAIT: f64 = 32.0;

/// While a view opens: the frames till the GPU's time is of one drawn with its shaders made, and from a change of the
/// share till it's of one drawn since (it's told two frames late), and how many of them a look goes by; the part of a
/// frame the GPU is to be busy, under what has the system make the view smaller (0.93); how near to that is near enough,
/// the most more pixels across at a look, and the most looks
const MADE: usize = 5;
const TOLD: usize = 2;
const FELT: usize = 2;
const AIM: f64 = 0.8;
const NEAR: f64 = 1.05;
const MOST_UP: f64 = 1.6;
const LOOKS: usize = 10;

/// What a headset tells as a frame is about to be drawn
pub(crate) struct Told {
    /// Seconds since the last one was, and from one of the display's to the next
    pub after: f64,
    pub refresh: f64,
    /// The part of the view's pixels its system has it drawn in, across or down
    pub part: f64,
    /// The GPU's time for a frame (s; 0: not told)
    pub busy: f64,
}

/// A view that opens, felt for how much of it can be drawn
#[derive(Clone)]
struct Opening {
    /// The map's own share, for where the GPU's time isn't told
    own: f64,
    /// The frames till the next look's first, the looks so far, and of the frames looked at the GPU's time (of a frame's)
    /// and how many of all the view's pixels were drawn in it
    wait: usize,
    looks: usize,
    felt: Vec<(f64, f64)>,
    /// The system's part in the last frames, the oldest first: the GPU's time is of that one
    parts: [f64; TOLD],
    /// The last look's: how many of all the view's pixels were drawn, and the GPU's time
    last: Option<(f64, f64)>,
}

#[derive(Clone)]
pub(crate) struct Share {
    /// The share of the pixels the view is drawn in, across and down
    now: f64,
    /// Seconds since it changed, and from a change to the next step up
    since: f64,
    wait: f64,
    /// The last change was a step up
    raised: bool,
    /// The system's part at the last look
    part: f64,
    /// The frames since then: their time together, the longest, the GPU's, and how many
    spent: f64,
    longest: f64,
    busy: f64,
    frames: usize,
    opening: Option<Opening>,
    /// A view just opened: as many of all the view's pixels, across, as were found to fit, and no more are drawn till the
    /// system has had all of the view drawn once (infinite from then on)
    most: f64,
    /// Seconds left of those it waits for that
    waits: f64,
}

impl Share {
    /// A view that opens, of a map with a share of its own
    pub(crate) fn new(own: f64) -> Share {
        let opening = Opening {
            own: own.clamp(LEAST, 1.0),
            wait: MADE,
            looks: 0,
            felt: Vec::new(),
            parts: [1.0; TOLD],
            last: None,
        };
        Share {
            now: LEAST,
            since: 0.0,
            wait: WINDOW,
            raised: false,
            part: 1.0,
            spent: 0.0,
            longest: 0.0,
            busy: 0.0,
            frames: 0,
            opening: Some(opening),
            most: f64::INFINITY,
            waits: 0.0,
        }
    }

    /// A view that's been drawn at a share for a while
    pub(crate) fn of(now: f64) -> Share {
        Share { now: now.clamp(LEAST, 1.0), opening: None, ..Share::new(now) }
    }

    pub(crate) fn now(&self) -> f64 {
        self.now
    }

    /// Whether the view is still being felt for how much of it can be drawn
    pub(crate) fn opening(&self) -> bool {
        self.opening.is_some()
    }

    /// A frame of a view that opens, however long it took (its shaders are made in the first)
    fn open(&mut self, opening: &mut Opening, Told { refresh, part, busy, .. }: Told) -> bool {
        let drawn = (self.now * opening.parts[0]).powi(2);
        opening.parts.rotate_left(1);
        opening.parts[TOLD - 1] = part;
        if opening.wait > 0 {
            opening.wait -= 1;
            return true;
        }
        opening.felt.push((busy / refresh, drawn));
        if opening.felt.len() < FELT {
            return true;
        }
        // (the least of them: one alone may have something else in it, a shader made or the system's own work)
        let (busy, drawn) = opening.felt.drain(..).fold((f64::INFINITY, drawn), |a, b| if b.0 < a.0 { b } else { a });
        if busy <= 0.0 {
            self.now = opening.own;
            return false;
        }
        // (so many fit if all of the time is the pixels'; more, by what each of them cost since the last look)
        let sure = drawn * AIM / busy;
        let cost = opening.last.map_or(0.0, |last| (busy - last.1) / (drawn - last.0));
        let fits = if busy < AIM && opening.last.is_some() {
            let told = if cost > 0.0 { drawn + (AIM - busy) / cost } else { f64::INFINITY };
            told.min(drawn * MOST_UP * MOST_UP).max(sure)
        } else {
            sure
        };
        let next = (fits.sqrt() / part).clamp(LEAST, 1.0);
        opening.looks += 1;
        let near = opening.looks > 1 && (1.0 / NEAR..NEAR).contains(&(next / self.now));
        let found = near || opening.looks == LOOKS;
        self.now = next;
        if found {
            (self.most, self.waits) = (fits.sqrt(), LATE);
        }
        (opening.last, opening.wait) = (Some((drawn, busy)), TOLD);
        !found
    }

    pub(crate) fn frame(&mut self, told: Told) {
        if let Some(mut opening) = self.opening.take() {
            self.look_again(told.part);
            self.opening = self.open(&mut opening, told).then_some(opening);
            return;
        }
        let Told { after, refresh, part, busy } = told;
        self.waits -= after;
        self.now = self.now.min(self.most / part).max(LEAST);
        if part > ALL && self.most.is_finite() {
            // (looked at from here on: no frame before had all of the view drawn)
            (self.most, self.since) = (f64::INFINITY, 0.0);
            return self.look_again(part);
        }
        if after > IN_FLIGHT {
            return self.look_again(part);
        }
        self.since += after;
        (self.spent, self.longest, self.busy) = (self.spent + after, self.longest.max(after), self.busy + busy);
        self.frames += 1;
        if self.spent < WINDOW || self.frames < FRAMES {
            return;
        }
        // (a lone long frame, a shader's first or a loop's, is none of the fractal's)
        let apart = (self.spent - self.longest) / (self.frames - 1) as f64 / refresh;
        let busy = self.busy / self.frames as f64 / refresh;
        // (and frames that come slowly while the GPU has time to spare aren't either)
        let slow = if busy > 0.0 { apart.min(busy) } else { apart };
        let rising = part > RISING * self.part;
        self.look_again(part);
        if slow > SLOW {
            // (a frame's time goes by its pixels, but for what doesn't: a hair too little, and the next look does the rest)
            let fits = 1.0 / slow.sqrt();
            if part > ALL {
                self.wait = if self.raised { (2.0 * self.wait).min(MOST_WAIT) } else { WINDOW };
                self.change(fits.min(1.0 / STEP));
            } else {
                self.change(fits / MOST_STEP);
            }
        } else if part < LOW && !rising && !(self.waits > 0.0 && busy < SPARE) {
            self.change((part / LOW).clamp(1.0 / MOST_STEP, 1.0 / STEP));
        } else if part > ALL && apart <= SLOW && busy * STEP * STEP <= 1.0 && self.since >= self.wait {
            let room = if busy > 0.0 { (ROOM / busy).sqrt() } else { 0.0 };
            self.change(room.clamp(STEP, MOST_STEP));
        }
    }

    fn look_again(&mut self, part: f64) {
        (self.part, self.spent, self.longest, self.busy, self.frames) = (part, 0.0, 0.0, 0.0, 0);
    }

    fn change(&mut self, by: f64) {
        let share = (self.now * by).clamp(LEAST, 1.0);
        if share != self.now {
            (self.now, self.since, self.raised) = (share, 0.0, by > 1.0);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const REFRESH: f64 = 1.0 / 72.0;

    /// A made-up headset: a frame's GPU time is what's drawn whatever the fractal and so much for all the view's pixels,
    /// told two frames late, and its system moves the part it has the view drawn in to where the GPU is kept FULL busy, two thirds of the way in
    /// TAKES seconds. (As the log of 24 December 2026 has it: 0.93, and there in a second or two.)
    struct Headset {
        part: f64,
        least: f64,
        /// Whether it tells the GPU's time, and the last two frames', to be told
        tells: bool,
        late: [f64; 2],
        /// What's drawn whatever the fractal (s)
        rest: f64,
        /// How far off the time it tells may be, and the last of the numbers drawn for it
        off: f64,
        random: u64,
        share: Share,
    }

    const FULL: f64 = 0.93;
    const TAKES: f64 = 0.7;
    const REST: f64 = 0.002;

    impl Headset {
        fn new(share: f64) -> Headset {
            let (late, rest, share) = ([0.0; 2], REST, Share::new(share));
            Headset { part: 1.0, least: 0.5, tells: true, late, rest, off: 0.0, random: 1, share }
        }

        fn time(&self, whole: f64) -> f64 {
            self.rest + whole * (self.share.now() * self.part).powi(2)
        }

        /// So many seconds of a view whose fractal would take a time (s) at all the view's pixels: how many of them had
        /// slow frames, and the least and most share meanwhile
        fn fly(&mut self, seconds: f64, whole: f64) -> (f64, f64, f64) {
            let (mut at, mut slow, mut least, mut most) = (0.0, 0.0, 1.0_f64, 0.0_f64);
            while at < seconds {
                let busy = self.time(whole);
                let frame = busy.max(REFRESH);
                at += frame;
                slow += if frame > SLOW * REFRESH { frame } else { 0.0 };
                let fits = self.part * ((FULL * REFRESH - self.rest) / (busy - self.rest)).sqrt();
                self.part = (self.part + (fits - self.part) * (frame / TAKES).min(1.0)).clamp(self.least, 1.0);
                let [told, next] = self.late;
                self.late = [next, busy];
                self.random = self.random.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
                let off = 1.0 + self.off * (2.0 * (self.random >> 32) as f64 / u32::MAX as f64 - 1.0);
                let busy = if self.tells { told * off } else { 0.0 };
                self.share.frame(Told { after: frame, refresh: REFRESH, part: self.part, busy });
                (least, most) = (least.min(self.share.now()), most.max(self.share.now()));
            }
            (slow, least, most)
        }
    }

    /// What the log's views would take at all the view's pixels (s): from the sponge seen whole to near the Mandelbox
    const VIEWS: [f64; 6] = [0.010, 0.030, 0.055, 0.15, 0.20, 0.40];

    /// Whatever the view and the share it starts at, it comes to rest with the headset's rate held, the most pixels that
    /// allows and the view's own part big
    #[test]
    fn as_sharp_as_the_rate_allows() {
        for whole in VIEWS {
            for first in [0.2, 0.5, 1.0] {
                let mut headset = Headset::new(first);
                headset.fly(20.0, whole);
                let (slow, least, most) = headset.fly(20.0, whole);
                let (share, part) = (headset.share.now(), headset.part);
                assert!(slow == 0.0 && least == most, "{whole} from {first}: {slow} s slow, {least} to {most}");
                let fits = ((FULL * REFRESH - REST) / whole).sqrt().min(1.0);
                assert!(share * part > 0.98 * fits, "{whole} from {first}: {share} of {part}, {fits} fits");
                assert!(part > LOW - 0.01 || share == LEAST, "{whole} from {first}: the view at {part}");
            }
        }
    }

    /// A view opens with no slow frame, however heavy and whatever its map's share, whether all of its time goes by its
    /// pixels or half a frame doesn't, from all of the view drawn or half (a heavy view before it): felt within half a
    /// second, and then as sharp as nearly fits, with nothing slow after
    #[test]
    fn a_view_opens_at_what_fits() {
        for (whole, rest) in VIEWS.iter().flat_map(|whole| [(*whole, REST), (*whole, 0.5 * REFRESH)]) {
            for (own, part) in [(0.5, 1.0), (1.0, 1.0), (0.5, 0.5)] {
                let mut headset = Headset::new(own);
                (headset.rest, headset.part) = (rest, part);
                let (mut frames, mut slow) = (0, 0.0);
                while headset.share.opening() {
                    frames += 1;
                    slow += headset.fly(0.5 * REFRESH, whole).0;
                }
                let fits = ((FULL * REFRESH - rest) / whole).sqrt().min(1.0);
                let said = format!("{whole} of {rest}, {own}, {part}: {frames} frames, {slow} s slow, {fits} fits");
                let drawn = headset.share.now() * headset.part;
                // (too heavy for the least share, it waits for the system to draw less of the view)
                let heavy = fits < LEAST;
                assert!(frames <= 36 && (slow == 0.0 || heavy), "{said}");
                // (no sharper than all of what the system has drawn)
                let sharp = fits.min(headset.part);
                assert!(drawn <= fits.max(LEAST) && drawn >= 0.8 * sharp, "{said}, {drawn}");
                let (slow, ..) = headset.fly(20.0, whole);
                assert!(slow == 0.0 || heavy, "{said}, {drawn}, then {slow} s slow");
            }
        }
    }

    /// After a heavy map the system has only half of the view drawn as the next one opens, for a second and a half yet,
    /// and then all of it at once: the picture is as sharp as fits from the start, and stays so, with no slow frame
    #[test]
    fn a_view_opens_after_a_heavy_one() {
        for whole in VIEWS {
            let mut share = Share::new(0.5);
            let (mut late, mut opened, mut first) = ([0.0; 2], 0, 0.0);
            while opened < 4 * 72 {
                let part = if opened < 108 { 0.53 } else { 1.0 };
                let drawn = share.now() * part;
                let busy = REST + whole * drawn * drawn;
                share.frame(Told { after: REFRESH, refresh: REFRESH, part, busy: late[0] });
                late = [late[1], busy];
                if share.opening() {
                    continue;
                }
                let drawn = share.now() * part;
                if opened == 0 {
                    first = drawn;
                    let fits = ((FULL * REFRESH - REST) / whole).sqrt().clamp(0.53 * LEAST, 0.53);
                    assert!(drawn > 0.8 * fits && drawn <= fits, "{whole}: {drawn} of {fits}");
                }
                let slow = REST + whole * drawn * drawn > REFRESH;
                // (too heavy for the least share, or not all of what fits with half the view drawn)
                assert!(!slow || share.now() == LEAST, "{whole}, {opened}: {drawn}");
                assert!(drawn >= 0.99 * first, "{whole}, {opened}: {drawn} after {first}");
                // (with all of the view drawn, as sharp as was found to fit, at once)
                let fits = ((FULL * REFRESH - REST) / whole).sqrt().min(1.0);
                assert!(
                    part < 1.0 || drawn >= 0.99 * (0.8 * fits).min(1.5 * 0.53),
                    "{whole}, {opened}: {drawn} of {fits}"
                );
                opened += 1;
            }
        }
    }

    /// The system's part coming up while the view's being felt, all at once and in any frame, doesn't have more found than
    /// fits
    #[test]
    fn a_view_opens_as_the_part_comes_up() {
        for (whole, to) in VIEWS.iter().flat_map(|whole| [0.6, 0.65, 0.7, 0.8, 1.0].map(|to| (*whole, to))) {
            for at in 0..40 {
                let mut share = Share::new(0.5);
                let (mut late, mut frame, mut opened) = ([0.0; 2], 0, 0);
                while opened < 72 {
                    let part = if frame < at { 0.5 } else { to };
                    let drawn = share.now() * part;
                    let busy = REST + whole * drawn * drawn;
                    share.frame(Told { after: REFRESH, refresh: REFRESH, part, busy: late[0] });
                    (late, frame) = ([late[1], busy], frame + 1);
                    if !share.opening() {
                        opened += 1;
                        let busy = REST + whole * (share.now() * part).powi(2);
                        assert!(busy <= REFRESH || share.now() == LEAST, "{whole}, to {to} at {at}: {busy} s");
                    }
                    assert!(frame < 72 + 80, "{whole}, to {to} at {at}: still not open");
                }
            }
        }
    }

    /// The same by a clock a tenth off either way: nearly as sharp, and hardly a slow frame
    #[test]
    fn a_view_opens_by_a_shaky_clock() {
        for (whole, seed) in VIEWS.iter().flat_map(|whole| (1..200).map(move |seed| (*whole, seed))) {
            let mut headset = Headset::new(0.5);
            (headset.off, headset.random) = (0.1, seed);
            let (mut frames, mut slow) = (0, 0.0);
            while headset.share.opening() {
                frames += 1;
                slow += headset.fly(0.5 * REFRESH, whole).0;
            }
            let fits = ((FULL * REFRESH - REST) / whole).sqrt().min(1.0);
            let drawn = headset.share.now();
            let said = format!("{whole}, {seed}: {frames} frames, {slow} s slow, {drawn} of {fits}");
            assert!(frames <= 45 && (slow < 0.1 || fits < LEAST), "{said}");
            assert!(drawn <= 1.05 * fits.max(LEAST) && drawn >= 0.7 * fits, "{said}");
        }
    }

    /// Where the GPU's time isn't told, it opens at the map's own share
    #[test]
    fn a_view_opens_untold() {
        let mut headset = Headset::new(0.6);
        headset.tells = false;
        headset.fly(0.3, VIEWS[1]);
        assert!(!headset.share.opening() && headset.share.now() == 0.6);
    }

    /// The heaviest view all at once after the lightest has the rate back in a second and a half
    #[test]
    fn a_heavy_view_all_at_once() {
        let mut headset = Headset::new(1.0);
        headset.fly(10.0, VIEWS[0]);
        let (slow, ..) = headset.fly(10.0, VIEWS[5]);
        assert!(slow > 0.0 && slow < 1.5, "{slow} s of slow frames");
    }

    /// A flight that starts in a heavy view has it from the start, though its system leaves all of it drawn for its first eight seconds
    #[test]
    fn a_flight_starts_in_a_heavy_view() {
        let mut headset = Headset::new(0.5);
        headset.least = 1.0;
        let (slow, ..) = headset.fly(8.0, VIEWS[3]);
        assert!(slow == 0.0, "{slow} s of slow frames");
        headset.least = 0.5;
        let (slow, ..) = headset.fly(20.0, VIEWS[3]);
        assert!(slow == 0.0 && headset.part > LOW, "{slow} s of slow frames, the view at {}", headset.part);
    }

    /// Coming nearer for twenty seconds, twenty times the work at their end, no frame is slow, and going away it gets as
    /// sharp as it was
    #[test]
    fn nearer_and_away() {
        let mut headset = Headset::new(0.5);
        headset.fly(20.0, VIEWS[0]);
        let near = |k: usize| VIEWS[0] * (VIEWS[4] / VIEWS[0]).powf(k as f64 / 100.0);
        let slow: f64 = (0..=100).map(|k| headset.fly(0.2, near(k)).0).sum();
        assert!(slow == 0.0, "{slow} s of slow frames");
        headset.fly(20.0, VIEWS[0]);
        assert_eq!(headset.share.now(), 1.0);
    }

    /// Where the system leaves the view's size alone, the rate is there in some seconds and held, but for a step too
    /// far now and then if the GPU's time isn't told (all but in the heaviest view, too heavy for the least share alone)
    #[test]
    fn a_view_always_drawn_whole() {
        for (whole, tells) in VIEWS[..5].iter().flat_map(|whole| [(whole, true), (whole, false)]) {
            let mut headset = Headset::new(0.5);
            (headset.least, headset.tells) = (1.0, tells);
            let (slow, ..) = headset.fly(90.0, *whole);
            assert!(slow < if tells { 2.5 } else { 12.0 }, "{whole}: {slow} s slow at first");
            let (slow, least, most) = headset.fly(120.0, *whole);
            assert!(
                slow < if tells { 0.1 } else { 6.0 } && most <= least * STEP * 1.001,
                "{whole}: {slow} s slow, {least} to {most}"
            );
        }
    }

    /// Long frames now and then change nothing, nor do slow ones that aren't the GPU's
    #[test]
    fn not_the_gpus() {
        for (part, busy) in [(0.9, 0.5 * REFRESH), (1.0, 0.9 * REFRESH)] {
            // (the view open since long ago)
            let mut share = Share::of(0.6);
            let mut fly = |count: usize, long: usize, slow: f64| {
                for k in 1..=count {
                    let after = if k % long == 0 { 0.2 } else { slow * REFRESH };
                    share.frame(Told { after, refresh: REFRESH, part, busy });
                }
                share.now()
            };
            assert!(part > ALL || fly(7200, 200, 1.0) == 0.6);
            assert_eq!(fly(720, 200, 1.5), 0.6, "{part}, {busy}");
        }
    }
}
