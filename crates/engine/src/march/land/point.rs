//! One point of a land, out of the sixteen about it on the level before ([`super`]). Whole numbers throughout: a
//! processor and a graphics chip (crates/godot/src/land.glsl, this same arithmetic line by line) come to the same point to
//! its last digit, and so does any way of getting there. A float anywhere would differ in its last digit between two
//! chips, and a level twice as fine makes twice as much of it: some twelve levels down they'd stand on other ground.
//!
//! Heights are in 1 / [`ONE`] of a step, a step being how far apart a level's points are, and angles in 1 / 65,536 of a
//! turn; a name's Q says how many bits of a number are its fraction.

/// A step
pub const ONE: i32 = 256;
/// A place as a grid keeps it: the height over its window's base, and how near a valley's line or a ridge's it is with how
/// steep the land is at large ([`packed`])
pub type Spot = [i32; 2];

/// What a land is made by: the gullies' side slope for a land's of 1 (Q10), how much of its slope a bench of rock keeps
/// (Q12: 4096 makes no layers), and the seed of all its chances
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Knobs {
    pub cut: i32,
    pub hold: i32,
    pub seed: u32,
}

/// The parent's sixteen for a point that lies on one of its own, and halfway between two: how much of each row or column
/// (sixteenths), and how fast that changes across (a cubic through four: the slope's own are its derivative)
const SHARES: [[i32; 4]; 2] = [[0, 16, 0, 0], [-1, 9, 9, -1]];
const SLOPES: [[i32; 4]; 2] = [[-8, 0, 8, 0], [2, -22, 22, -2]];
/// The most a height may differ from its neighbor's, and be from its base (what a float32 holds to its last digit)
const MOST_RISE: i32 = 1 << 20;
const MOST_HIGH: i32 = (1 << 23) - 1;
/// A gully's width in half steps, and the grid its chances are kept in (steps, as a power of two)
const WAVE: i32 = 14;
const CELL: u32 = 3;
/// How far from its middle a chance's gullies reach, squared (Q10: in 1/32 of a step, 1.5 cells)
const REACH: i32 = 9 << 14;
/// Flat land has gullies as if it sloped by this (Q10), and no gully's side is steeper than that
const FLAT: i32 = 512;
const STEEPEST: i32 = 614;
/// How high the land's own small bumps are (Q12 steps)
const BUMPS: i32 = 983;

fn mixed(mut h: u32) -> u32 {
    h ^= h >> 16;
    h = h.wrapping_mul(0x85EB_CA6B);
    h ^= h >> 13;
    h = h.wrapping_mul(0xC2B2_AE35);
    h ^ (h >> 16)
}

/// 32 bits by chance, of two numbers and a seed
pub fn chance(x: u32, y: u32, seed: u32) -> u32 {
    mixed((x.wrapping_mul(0x9E37_79B1) ^ y.wrapping_mul(0x85EB_CA77).rotate_left(13)).wrapping_add(seed))
}

/// The seed of a level's own chances
pub fn level_seed(knobs: &Knobs, level: u32) -> u32 {
    chance(level, 0x1A4D, knobs.seed)
}

/// The whole root of x, at most 2^30: by a float's, which is never further off than 1
fn root(x: i32) -> i32 {
    let mut r = (x as f32).sqrt() as i32;
    r -= (r * r > x) as i32;
    r += ((r + 1) * (r + 1) <= x) as i32;
    r
}

/// Where a whole number's highest bit is (x over 0)
fn highest(x: i32) -> i32 {
    31 - x.leading_zeros() as i32
}

/// a / b, cut towards 0 (b over 0)
fn over(a: i32, b: i32) -> i32 {
    let size = (a.unsigned_abs() / b as u32) as i32;
    if a < 0 { -size } else { size }
}

/// t^2 (3 - 2 t), for t from 0 to 1 (Q12)
fn eased(t: i32) -> i32 {
    (((t * t) >> 12) * (12288 - 2 * t)) >> 12
}

/// The sine of an angle (Q12, in 1/65,536 of a turn), by a cubic: within 0.02 of it, and the same everywhere
fn sine(turn: u32) -> i32 {
    let past = (turn.wrapping_add(16384) & 65535) as i32 - 32768;
    let z = (16384 - past.abs()) >> 2;
    (z * (12288 - ((z * z) >> 12))) >> 13
}

/// How near a line the place is (Q11: -1 in a valley's, 1 on a ridge's) and the slope at large (Q4) in one number, as a
/// float32 holds it to its last digit
pub fn packed(line: i32, large: i32) -> i32 {
    (line.clamp(-2047, 2047) + 2048) | (large.clamp(0, 4095) << 12)
}

pub fn unpacked(both: i32) -> (i32, i32) {
    ((both & 4095) - 2048, both >> 12)
}

/// The point at a level's place at (the last 32 bits of it): from the parent's four by four about it, columns first, the
/// second of each the one it lies on or after; more is what a parent's base is over the level's own (the level's steps),
/// base the level's own (its last 32 bits), seed the level's
pub fn point(about: &[[Spot; 4]; 4], at: [u32; 2], more: i32, base: u32, seed: u32, knobs: &Knobs) -> Spot {
    // The ground the parent has there, twice as big, and how it slopes
    let own = about[1][1][0];
    let [odd_x, odd_y] = at.map(|x| (x & 1) as usize);
    let (mut high, mut line, mut large, mut gx, mut gy) = (0, 0, 0, 0, 0);
    for j in 0..4 {
        for i in 0..4 {
            let [h, both] = about[j][i];
            let (its_line, its_large) = unpacked(both);
            let rise = (h - own).clamp(-MOST_RISE, MOST_RISE);
            let share = SHARES[odd_x][i] * SHARES[odd_y][j];
            high += share * rise;
            line += share * its_line;
            large += share * its_large;
            gx += SLOPES[odd_x][i] * SHARES[odd_y][j] * rise;
            gy += SHARES[odd_x][i] * SLOPES[odd_y][j] * rise;
        }
    }
    let high = 2 * own + ((high + 64) >> 7) + more * ONE;
    let line = ((line + 128) >> 8).clamp(-2047, 2047);
    let large = ((large + 128) >> 8).clamp(0, 4095);
    let (gx, gy) = ((gx + 32) >> 6, (gy + 32) >> 6);

    // How steep that is (Q10), and the way across the slope (Q12)
    let most = gx.abs().max(gy.abs());
    let (mut steep, mut across) = (0, [4096, 0]);
    if most > 0 {
        let shift = highest(most) - 13;
        let [gx, gy] = [gx, gy].map(|g| if shift > 0 { g >> shift } else { g << -shift });
        let size = root(gx * gx + gy * gy);
        across = [over(-gy * 4096, size), over(gx * 4096, size)];
        steep = if shift > 0 { size << shift } else { size >> -shift };
    }

    // Waves across it, each about a place of its own in a cell of the grid: where they add up to a valley, a ridge
    let [cx, cy] = at.map(|x| x >> CELL);
    let [fx, fy] = at.map(|x| ((x & 7) * 32) as i32);
    let (mut re, mut im, mut all, mut hill) = (0, 0, 1, 0);
    for dj in -2..=2i32 {
        for di in -2..=2i32 {
            let cell = [cx.wrapping_add_signed(di), cy.wrapping_add_signed(dj)].map(|c| c & 0x1FFF_FFFF);
            let r = chance(cell[0], cell[1], seed);
            let (px, py) = (fx - di * 256 - (r & 255) as i32, fy - dj * 256 - (r >> 8 & 255) as i32);
            let apart = px * px + py * py;
            if apart >= REACH {
                continue;
            }
            // ((1 - d^2 / R^2)^6: a bell)
            let t = (REACH - apart) / 9;
            let t2 = (t * t) >> 14;
            let weight = (((t2 * t2) >> 14) * t2) >> 14;
            // (4 whole turns on, so that it's over 0)
            let turn = (px * across[0] + py * across[1] + WAVE * (4 << 16)) as u32 / WAVE as u32;
            re += (weight * sine(turn + 16384)) >> 4;
            im += (weight * sine(turn)) >> 4;
            all += weight;
            hill += (weight * ((r >> 16 & 255) as i32 - 128)) >> 7;
        }
    }
    let (re, im) = (re >> 10, im >> 10);
    let long = root(re * re + im * im);
    let strong = ((long << 15) / all).min(4096);
    // The angle they come to, folded: 1 on the ridge down to -1 in the valley, straight sides between (Q12)
    let (short, far) = (re.abs().min(im.abs()), re.abs().max(im.abs()).max(1));
    let ratio = (short << 12) / far;
    let mut arc = ratio + ((((ratio * (4096 - ratio)) >> 12) * 1424) >> 12);
    if im.abs() > re.abs() {
        arc = 8192 - arc;
    }
    if re < 0 {
        arc = 16384 - arc;
    }
    let wave = ((4096 - (arc >> 1)) * strong) >> 12;

    // By the older valleys and ridges it's as they are, twice as far off now in its own gullies
    let near = (2048 - 2 * (2048 - line.abs())).max(0);
    let old = 2 * if line < 0 { -near } else { near };
    let free = eased((((4096 - 2 * near) * 4096) / 2253).min(4096));
    let shown = old + (((wave - old) * free) >> 12);
    let side = root(steep.min(16384).pow(2) + FLAT * FLAT);
    let deep = ((((knobs.cut * side) >> 10).min(STEEPEST)) * WAVE) >> 1;
    let mut out = (deep * (shown - 2048)) >> 12;
    out += (over(hill << 8, all) * BUMPS) >> 8;

    // Rock in layers by height alone: benches a little less steep and cliffs between them, each layer's at a height of its
    // own. The steeper the land at large the thicker, so that a bench has room for gullies; two thicknesses, a part of each
    let large = large + (((steep >> 6).min(4095) - large) >> 2);
    let size = large.max(32);
    let bits = highest(size) - 5;
    let part = ((size << 12) >> (bits + 5)) - 4096;
    // (a wall is steep enough at some 60)
    let wall = eased((((large - 240).clamp(0, 720)) * 4096) / 720);
    let bench = 4096 - knobs.hold - (((4096 - knobs.hold) * wall) >> 12);
    let whole = base.wrapping_mul(ONE as u32).wrapping_add_signed(high);
    let steps = base.wrapping_add_signed(high >> 8);
    let mut layered = 0;
    for (k, part) in [(bits, 4096 - part), (bits + 1, part)] {
        let up = ((whole & ((1 << (k + 12)) - 1)) << 4) as i32 + out;
        let past = up >> (k + 16);
        let t = (up - (past << (k + 16))) >> k;
        let r = chance((steps >> (k + 4)).wrapping_add_signed(past) & 0xF_FFFF, 77, seed);
        let from = 32768 - 9830 + ((r & 255) as i32 - 128) * 161;
        let rise = (((t - from).clamp(0, 19661)) * 13653) >> 13;
        let rise = ((((rise * rise) >> 15) * (98304 - 2 * rise)) >> 15) * 2;
        let loose = ((bench * 2 * (r >> 8 & 255) as i32) >> 8).min(3891);
        layered += (((((rise - t) * loose) >> 12) * part) >> 12) << k;
    }
    let high = (high + ((out + layered + 8) >> 4)).clamp(-MOST_HIGH, MOST_HIGH);
    [high, packed(shown >> 1, large)]
}
