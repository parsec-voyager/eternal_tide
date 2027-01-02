//! A whole made-up planet as a tileset, its tiles worked out as they're asked for: no network, no Google, and ground
//! everywhere, from the whole globe down to streets. A tileset's source "made-up:<folder>" is one (Tileset::new()).
//!
//! What's real in it is what's seen from far away, from four files in the folder (tools/made_up_planet.py): the land's
//! colors and the sea's (NASA's Blue Marble, each filled in under the other), the land's height, and Natural Earth's coast
//! as line segments, all public domain. The rest is noise, the same at every place each time: the coast's bends finer than
//! the segments, mountains and hills, woods, fields, and towns with streets, blocks and buildings. The sun is painted on
//! the ground (from the north-west, as on a map), as it is in Google's photographs.
//!
//! The tree: level z has 2^(z+1) by 2^z tiles of 180 / 2^z degrees, a tileset of its own every LINK_EVERY levels, each
//! tile a picture of SIDE by SIDE pixels over a grid of GRID by GRID cells (from BUILDINGS on with the buildings standing
//! on it), and an error that has it refined where its pixels are bigger than the screen's at a tile error of 16.

use crate::content::{Content, Form, Picture, Piece, Pixels, Trouble, decode_jpeg, finished};
use crate::geo::{V3, add, dot, outward, times};
use serde_json::{Value, json};
use std::collections::HashMap;
use std::path::Path;
use std::sync::Mutex;

/// A made-up planet's source: this, then its folder
pub const SOURCE: &str = "made-up:";
/// Its tileset's root
pub const ROOT: &str = "made://planet/root.json";
const DEEPEST: u32 = 19;
const LINK_EVERY: u32 = 3;
const SIDE: usize = 256;
const GRID: usize = 32;
/// How far from the coast (meters) the land has all its height: the furthest from it any tile needs to know it is
const INLAND: f64 = 14_000.0;
/// How far a tile's edges hang under it, a share of its size
const SKIRT: f64 = 0.012;
/// The levels from which the coast's own bends (finer than its segments) are drawn, and buildings stand
const BENT_COAST: u32 = 6;
const BUILDINGS: u32 = 13;
/// Meters a degree of latitude is
const DEGREE: f64 = 111_195.0;
const EARTH: f64 = 6_371_008.8;
/// The height picture's meters a step
const HEIGHT_STEP: f64 = 26.0;
/// The sun on the ground: from the north-west, 45 degrees up (east, north, up)
const SUN: V3 = [-0.5, 0.5, std::f64::consts::FRAC_1_SQRT_2];
/// A town's blocks (meters, streets' middles apart), its streets' half widths, and every how many streets one's wide
const BLOCK: [f64; 2] = [128.0, 92.0];
const STREET: f64 = 6.5;
const AVENUE: f64 = 13.0;
const AVENUES: i64 = 5;
/// The coast's segments are found by their latitude's band and their cell (this many of each a degree)
const BANDS: usize = 4;

static READ: Mutex<Option<HashMap<String, &'static Planet>>> = Mutex::new(None);

struct Town {
    lat: f64,
    lon: f64,
    /// Meters from its middle to its edge, how far it's turned, and its tallest buildings (meters)
    radius: f64,
    turn: (f64, f64),
    tall: f64,
    seed: u64,
}

pub struct Planet {
    land: Pixels,
    sea: Pixels,
    height: Pixels,
    /// The coast: [lon, lat, lon, lat] a segment (degrees), and whether it's only the picture's edge (Antarctica's)
    coast: Vec<[f64; 4]>,
    edge: Vec<bool>,
    bands: Vec<Vec<u32>>,
    cells: Vec<Vec<u32>>,
    towns: HashMap<(i32, i32), Vec<Town>>,
}

impl std::fmt::Debug for Planet {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "a made-up planet, {} coast segments", self.coast.len())
    }
}

/// A number from others, every bit of it as likely 0 as 1 (splitmix64's steps)
fn mixed(a: u64) -> u64 {
    let a = (a ^ (a >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    let a = (a ^ (a >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    a ^ (a >> 31)
}

fn hashed(x: i64, y: i64, z: i64, seed: u64) -> u64 {
    let a = (x as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15)
        ^ (y as u64).wrapping_mul(0xc2b2_ae3d_27d4_eb4f)
        ^ (z as u64).wrapping_mul(0x1656_67b1_9e37_79f9);
    mixed(a.wrapping_add(seed.wrapping_mul(0xd6e8_feb8_6659_fd93)))
}

/// The k-th of a hash's shares from 0 to 1
fn share(h: u64, k: u32) -> f64 {
    ((h >> (12 * k)) & 0xfff) as f64 / 4095.0
}

/// Gradient noise at p, about -1 to 1, its bumps about a unit wide. (Most of a tile's time is this: each lattice corner's
/// hash is one multiplication of its three coordinates' own, which the corners share.)
fn noise(p: V3, seed: u64) -> f64 {
    let cell = p.map(f64::floor);
    let f = [p[0] - cell[0], p[1] - cell[1], p[2] - cell[2]];
    let w = f.map(|t| t * t * t * (t * (t * 6.0 - 15.0) + 10.0));
    let part = |k: usize, by: u64| {
        let i = cell[k] as i64;
        [(i as u64).wrapping_mul(by), ((i + 1) as u64).wrapping_mul(by)]
    };
    let (x, y, z) = (part(0, 0x9e37_79b9_7f4a_7c15), part(1, 0xc2b2_ae3d_27d4_eb4f), part(2, 0x1656_67b1_9e37_79f9));
    let seed = seed.wrapping_mul(0xd6e8_feb8_6659_fd93);
    let corner = |i: usize, j: usize, k: usize| {
        let d = [f[0] - i as f64, f[1] - j as f64, f[2] - k as f64];
        let h = (x[i] ^ y[j] ^ z[k]).wrapping_add(seed);
        let h = (h ^ (h >> 29)).wrapping_mul(0xbf58_476d_1ce4_e5b9) >> 32;
        // One of the twelve ways to a cube's edges' middles
        let left_out = (((h & 0xffff) * 3) >> 16) as usize;
        let (u, v) = (d[(left_out + 1) % 3], d[(left_out + 2) % 3]);
        (if h & 0x10000 == 0 { u } else { -u }) + if h & 0x20000 == 0 { v } else { -v }
    };
    let across = |j: usize, k: usize| {
        let (a, b) = (corner(0, j, k), corner(1, j, k));
        a + (b - a) * w[0]
    };
    let (a, b, c, d) = (across(0, 0), across(1, 0), across(0, 1), across(1, 1));
    let (low, high) = (a + (b - a) * w[1], c + (d - c) * w[1]);
    1.4 * (low + (high - low) * w[2])
}

/// Noise about `wide` meters a bump over the ground, that way from the Earth's center
fn bumps(way: V3, wide: f64, seed: u64) -> f64 {
    let s = EARTH / wide;
    // (off the axes' planes, where the lattice's cells would line up with the equator)
    noise([way[0] * s + 0.37 * way[1] * s, way[1] * s - 0.21 * way[2] * s, way[2] * s + 0.29 * way[0] * s], seed)
}

fn smooth(from: f64, to: f64, x: f64) -> f64 {
    let t = ((x - from) / (to - from)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn mix(a: V3, b: V3, t: f64) -> V3 {
    [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t]
}

/// A picture of the whole Earth at a latitude and longitude (degrees), its pixels blended smoothly (a cubic B-spline)
fn sampled(picture: &Pixels, lat: f64, lon: f64) -> V3 {
    let (w, h) = (picture.width as i64, picture.height as i64);
    let (x, y) = ((lon + 180.0) / 360.0 * w as f64 - 0.5, (90.0 - lat) / 180.0 * h as f64 - 0.5);
    let (i, j) = (x.floor(), y.floor());
    let weights = |t: f64| {
        let s = 1.0 - t;
        [
            s * s * s / 6.0,
            (3.0 * t * t * t - 6.0 * t * t + 4.0) / 6.0,
            (3.0 * s * s * s - 6.0 * s * s + 4.0) / 6.0,
            t * t * t / 6.0,
        ]
    };
    let (wx, wy) = (weights(x - i), weights(y - j));
    let mut out = [0.0; 3];
    for (b, down) in wy.iter().enumerate() {
        let row = (j as i64 + b as i64 - 1).clamp(0, h - 1);
        for (a, across) in wx.iter().enumerate() {
            let at = 4 * (row * w + (i as i64 + a as i64 - 1).rem_euclid(w)) as usize;
            for (k, x) in out.iter_mut().enumerate() {
                *x += picture.rgba[at + k] as f64 * down * across;
            }
        }
    }
    out
}

/// A field over a tile, worked out at (n + 1) by (n + 1) places of it and straight between them
struct Coarse<const N: usize> {
    n: usize,
    values: Vec<[f64; N]>,
}

impl<const N: usize> Coarse<N> {
    fn new(n: usize, f: impl Fn(f64, f64) -> [f64; N]) -> Coarse<N> {
        let values = (0..(n + 1) * (n + 1))
            .map(|k| f((k % (n + 1)) as f64 / n as f64, (k / (n + 1)) as f64 / n as f64))
            .collect();
        Coarse { n, values }
    }

    /// At shares u and v of the tile (0 to 1, a little past them as at the edge)
    fn at(&self, u: f64, v: f64) -> [f64; N] {
        let n = self.n as f64;
        let (x, y) = ((u * n).clamp(0.0, n), (v * n).clamp(0.0, n));
        let (i, j) = ((x as usize).min(self.n - 1), (y as usize).min(self.n - 1));
        let (s, t) = (x - i as f64, y - j as f64);
        let row = self.n + 1;
        let (a, b, c, d) = (
            &self.values[j * row + i],
            &self.values[j * row + i + 1],
            &self.values[(j + 1) * row + i],
            &self.values[(j + 1) * row + i + 1],
        );
        std::array::from_fn(|k| (a[k] * (1.0 - s) + b[k] * s) * (1.0 - t) + (c[k] * (1.0 - s) + d[k] * s) * t)
    }
}

/// A tile's place: its level, column and row (from the south), its south-west corner and size (degrees)
#[derive(Clone, Copy)]
struct Place {
    z: u32,
    south: f64,
    west: f64,
    size: f64,
}

impl Place {
    fn new(z: u32, x: u32, y: u32) -> Place {
        let size = 180.0 / (1u64 << z) as f64;
        Place { z, south: -90.0 + y as f64 * size, west: -180.0 + x as f64 * size, size }
    }

    fn at(&self, u: f64, v: f64) -> (f64, f64) {
        (self.south + v * self.size, self.west + u * self.size)
    }

    /// Meters a side, along a meridian; and a pixel of it
    fn meters(&self) -> f64 {
        self.size * DEGREE
    }

    fn pixel(&self) -> f64 {
        self.meters() / SIDE as f64
    }
}

fn way(lat: f64, lon: f64) -> V3 {
    outward(lat.to_radians(), lon.to_radians())
}

/// What a town's ground is at a point of it
enum Spot {
    Street {
        middle: bool,
    },
    /// A building's footprint, by its hash
    Building(u64),
    Yard,
    Park,
}

impl Town {
    /// A latitude and longitude in the town's own axes (meters along its streets), and how far from its middle
    fn own(&self, lat: f64, lon: f64) -> (f64, f64, f64) {
        let (e, n) = ((lon - self.lon) * DEGREE * self.lat.to_radians().cos(), (lat - self.lat) * DEGREE);
        (e * self.turn.0 + n * self.turn.1, n * self.turn.0 - e * self.turn.1, e.hypot(n))
    }

    fn back(&self, x: f64, y: f64) -> (f64, f64) {
        let (e, n) = (x * self.turn.0 - y * self.turn.1, y * self.turn.0 + x * self.turn.1);
        (self.lat + n / DEGREE, self.lon + e / (DEGREE * self.lat.to_radians().cos()))
    }

    /// How much of a town a point is: over 0 in it, up to 1.2 in its middle
    fn built(&self, lat: f64, lon: f64, d: f64) -> f64 {
        if d > 1.6 * self.radius {
            return -1.0;
        }
        1.1 - d / self.radius
            + 0.28 * bumps(way(lat, lon), 1700.0, self.seed)
            + 0.12 * bumps(way(lat, lon), 600.0, self.seed + 1)
    }

    /// The building on lot (i, j) (three across a block, two deep): its middle and half sides (meters, the town's own
    /// axes), height and hash; None where there's none (a park, the town's edge)
    fn building(&self, i: i64, j: i64) -> Option<(f64, f64, f64, f64, f64, u64)> {
        let block = (i.div_euclid(3), j.div_euclid(2));
        let h = hashed(i, j, 1, self.seed);
        let yard = hashed(block.0, block.1, 2, self.seed);
        if share(yard, 0) < 0.09 || share(h, 0) < 0.05 {
            return None;
        }
        let side = |street: i64| if street.rem_euclid(AVENUES) == 0 { AVENUE } else { STREET } + 3.0;
        let (x0, x1) = (block.0 as f64 * BLOCK[0] + side(block.0), (block.0 + 1) as f64 * BLOCK[0] - side(block.0 + 1));
        let (y0, y1) = (block.1 as f64 * BLOCK[1] + side(block.1), (block.1 + 1) as f64 * BLOCK[1] - side(block.1 + 1));
        let (w, d) = ((x1 - x0) / 3.0, (y1 - y0) / 2.0);
        let (x, y) = (x0 + (i.rem_euclid(3) as f64 + 0.5) * w, y0 + (j.rem_euclid(2) as f64 + 0.5) * d);
        let (lat, lon) = self.back(x, y);
        let built = self.built(lat, lon, x.hypot(y));
        if built < 0.12 {
            return None;
        }
        let downtown = smooth(0.62, 1.15, built);
        let r = share(h, 1);
        let height = 5.0 + 9.0 * r + 16.0 * built * share(h, 2) + self.tall * downtown * (0.12 + 0.88 * r * r * r);
        let snug = 0.5 - (0.05 + 0.16 * share(h, 3) * (1.0 - downtown));
        Some((x, y, w * snug, d * snug, height, h))
    }

    /// What's at a point of the town (its own axes)
    fn spot(&self, x: f64, y: f64) -> Spot {
        let block = ((x / BLOCK[0]).floor() as i64, (y / BLOCK[1]).floor() as i64);
        let half = |street: i64| if street.rem_euclid(AVENUES) == 0 { AVENUE } else { STREET };
        let (fx, fy) = (x - block.0 as f64 * BLOCK[0], y - block.1 as f64 * BLOCK[1]);
        let nearest = [(fx, block.0), (BLOCK[0] - fx, block.0 + 1), (fy, block.1), (BLOCK[1] - fy, block.1 + 1)];
        for (off, street) in nearest {
            if off < half(street) {
                return Spot::Street { middle: off < 0.25 };
            }
        }
        if share(hashed(block.0, block.1, 2, self.seed), 0) < 0.09 {
            return Spot::Park;
        }
        let side = |street: i64| half(street) + 3.0;
        let (x0, x1) = (side(block.0), BLOCK[0] - side(block.0 + 1));
        let (y0, y1) = (side(block.1), BLOCK[1] - side(block.1 + 1));
        let i = 3 * block.0 + (((fx - x0) / (x1 - x0) * 3.0).floor() as i64).clamp(0, 2);
        let j = 2 * block.1 + (((fy - y0) / (y1 - y0) * 2.0).floor() as i64).clamp(0, 1);
        match self.building(i, j) {
            Some((cx, cy, a, b, _, h)) if (x - cx).abs() <= a && (y - cy).abs() <= b => Spot::Building(h),
            _ => Spot::Yard,
        }
    }
}

/// A roof's color, by its building's hash
fn roof(h: u64) -> V3 {
    const ROOFS: [V3; 6] = [
        [148.0, 142.0, 136.0],
        [112.0, 112.0, 116.0],
        [164.0, 96.0, 72.0],
        [186.0, 178.0, 166.0],
        [128.0, 88.0, 72.0],
        [92.0, 100.0, 108.0],
    ];
    times(ROOFS[(h % 6) as usize], 0.85 + 0.3 * share(h, 4))
}

/// The four walls' patterns painted under a tile's picture, each a quarter of its width: rows of windows
fn walls(rgba: &mut Vec<u8>) {
    const WALLS: [V3; 4] = [[176.0, 160.0, 140.0], [128.0, 140.0, 152.0], [168.0, 118.0, 94.0], [150.0, 150.0, 148.0]];
    for y in 0..SIDE {
        for x in 0..SIDE {
            let (kind, across) = (x / (SIDE / 4), x % (SIDE / 4));
            let h = hashed((across / 4) as i64, (y / 4) as i64, kind as i64, 77);
            let window = y % 4 >= 1 && y % 4 <= 2 && (across % 4 != 0 || kind == 1);
            let c = if window { times([70.0, 86.0, 104.0], 0.7 + 0.8 * share(h, 0)) } else { WALLS[kind] };
            rgba.extend([c[0] as u8, c[1] as u8, c[2] as u8, 255]);
        }
    }
}

impl Planet {
    /// The planet in a folder: read once a run
    pub fn at_path(folder: &str) -> Result<&'static Planet, String> {
        let mut read = READ.lock().unwrap_or_else(|e| e.into_inner());
        let known = read.get_or_insert_with(HashMap::new);
        if let Some(planet) = known.get(folder) {
            return Ok(planet);
        }
        let planet: &'static Planet = Box::leak(Box::new(Planet::read(Path::new(folder))?));
        known.insert(folder.to_string(), planet);
        Ok(planet)
    }

    fn read(folder: &Path) -> Result<Planet, String> {
        let file =
            |name: &str| std::fs::read(folder.join(name)).map_err(|e| format!("the made-up planet's {name}: {e}"));
        let bytes = file("coast.bin")?;
        let count = bytes.first_chunk::<4>().map_or(0, |b| u32::from_le_bytes(*b) as usize);
        if bytes.len() != 4 + 17 * count {
            return Err("the made-up planet's coast cut short".into());
        }
        let floats: Vec<f64> =
            bytes[4..4 + 16 * count].as_chunks::<4>().0.iter().map(|b| f32::from_le_bytes(*b) as f64).collect();
        let coast = floats.as_chunks::<4>().0.to_vec();
        let edge = bytes[4 + 16 * count..].iter().map(|b| *b != 0).collect();
        let (land, sea, height) =
            (decode_jpeg(&file("land.jpg")?)?, decode_jpeg(&file("sea.jpg")?)?, decode_jpeg(&file("height.jpg")?)?);
        Ok(Planet::new(land, sea, height, coast, edge))
    }

    fn new(land: Pixels, sea: Pixels, height: Pixels, coast: Vec<[f64; 4]>, edge: Vec<bool>) -> Planet {
        let mut bands = vec![Vec::new(); 180 * BANDS];
        let mut cells = vec![Vec::new(); 360 * BANDS * 180 * BANDS];
        let band = |lat: f64| (((lat + 90.0) * BANDS as f64) as usize).min(180 * BANDS - 1);
        let column = |lon: f64| (((lon + 180.0) * BANDS as f64) as usize).min(360 * BANDS - 1);
        for (k, s) in coast.iter().enumerate() {
            let (low, high) = (band(s[1].min(s[3])), band(s[1].max(s[3])));
            for row in bands[low..=high].iter_mut() {
                row.push(k as u32);
            }
            if !edge[k] {
                for row in low..=high {
                    for c in column(s[0].min(s[2]))..=column(s[0].max(s[2])) {
                        cells[row * 360 * BANDS + c].push(k as u32);
                    }
                }
            }
        }
        let mut planet = Planet { land, sea, height, coast, edge, bands, cells, towns: HashMap::new() };
        planet.settle();
        planet
    }

    /// The towns, one or none a cell of about a degree: on land that isn't high, icy or bare
    fn settle(&mut self) {
        let mut towns: HashMap<(i32, i32), Vec<Town>> = HashMap::new();
        for band in -60..72i32 {
            let around = Planet::cells_around(band);
            let crossings = |lat: f64| self.crossings(lat);
            for cell in 0..around {
                let h = hashed(band as i64, cell as i64, 0, 5);
                let lat = band as f64 + 0.1 + 0.8 * share(h, 0);
                let lon = -180.0 + (cell as f64 + 0.1 + 0.8 * share(h, 1)) * 360.0 / around as f64;
                if share(h, 2) > 0.8 || !inside(&crossings(lat), lon) {
                    continue;
                }
                let (color, high) = (sampled(&self.land, lat, lon), sampled(&self.height, lat, lon)[0] * HEIGHT_STEP);
                let bright = (color[0] + color[1] + color[2]) / 3.0;
                if high > 1500.0 || bright > 150.0 {
                    continue;
                }
                let big = share(h, 3);
                let (s, c) = (share(h, 4) * std::f64::consts::TAU).sin_cos();
                let radius = 1500.0 + 9000.0 * big * big * big;
                towns.entry((band, cell)).or_default().push(Town {
                    lat,
                    lon,
                    radius,
                    turn: (c, s),
                    tall: 0.022 * radius,
                    seed: h,
                });
            }
        }
        self.towns = towns;
    }

    /// The made-up towns within so many degrees of a place, the biggest first: each one's latitude and longitude (degrees),
    /// its radius (meters), and which way its avenues run (degrees east of north: two cross in its middle), for a view
    pub fn towns_near(&self, lat: f64, lon: f64, within: f64) -> Vec<[f64; 4]> {
        let near = |t: &&Town| (t.lat - lat).abs() < within && (t.lon - lon).abs() < within;
        let mut found: Vec<_> = self
            .towns
            .values()
            .flatten()
            .filter(near)
            .map(|t| [t.lat, t.lon, t.radius, -t.turn.1.atan2(t.turn.0).to_degrees()])
            .collect();
        found.sort_by(|a, b| b[2].total_cmp(&a[2]));
        found
    }

    fn cells_around(band: i32) -> i32 {
        (360.0 * (band as f64 + 0.5).to_radians().cos()).round().max(1.0) as i32
    }

    /// The towns that reach into a tile
    fn towns_in(&self, place: &Place) -> Vec<&Town> {
        let mut found = Vec::new();
        if place.size > 3.0 {
            return found;
        }
        let room = 17000.0 / DEGREE;
        for band in (place.south - room).floor() as i32..=(place.south + place.size + room).floor() as i32 {
            let around = Planet::cells_around(band) as f64;
            let wide = room / (band as f64 + 0.5).to_radians().cos().max(0.05);
            let cell = |lon: f64| ((lon + 180.0) / 360.0 * around).floor() as i32;
            for c in cell(place.west - wide)..=cell(place.west + place.size + wide) {
                found.extend(self.towns.get(&(band, c.rem_euclid(around as i32))).into_iter().flatten());
            }
        }
        found.retain(|t| {
            let reach = 1.6 * t.radius / DEGREE;
            let across = reach / t.lat.to_radians().cos();
            t.lat + reach > place.south
                && t.lat - reach < place.south + place.size
                && t.lon + across > place.west
                && t.lon - across < place.west + place.size
        });
        found
    }

    /// Where the coast crosses a latitude: longitudes, from the west (land from the first to the second, and so on)
    fn crossings(&self, lat: f64) -> Vec<f64> {
        let band = (((lat + 90.0) * BANDS as f64).max(0.0) as usize).min(180 * BANDS - 1);
        let mut found: Vec<f64> = self.bands[band]
            .iter()
            .filter_map(|k| {
                let [x0, y0, x1, y1] = self.coast[*k as usize];
                ((y0 <= lat) != (y1 <= lat)).then(|| x0 + (lat - y0) / (y1 - y0) * (x1 - x0))
            })
            .collect();
        found.sort_by(f64::total_cmp);
        found
    }

    /// How far (meters) each of (n + 1) by (n + 1) places of a tile and `room` degrees round it is from the coast, land
    /// positive, no further than `most`
    fn shore(&self, place: &Place, room: f64, n: usize, most: f64) -> Coarse<1> {
        let (south, west, size) = (place.south - room, place.west - room, place.size + 2.0 * room);
        let cos = (place.south + 0.5 * place.size).to_radians().cos().max(0.02);
        let reach = most / DEGREE;
        let row = |lat: f64| (((lat + 90.0) * BANDS as f64).max(0.0) as usize).min(180 * BANDS - 1);
        let column = |lon: f64| ((lon + 180.0) * BANDS as f64).floor() as i64;
        let mut near: Vec<u32> = Vec::new();
        for r in row(south - reach)..=row(south + size + reach) {
            for c in column(west - reach / cos)..=column(west + size + reach / cos) {
                near.extend(&self.cells[r * 360 * BANDS + c.rem_euclid(360 * BANDS as i64) as usize]);
            }
        }
        near.sort_unstable();
        near.dedup();
        // In meters about the tile's middle, over the date line too
        let (mid_lat, mid_lon) = (south + 0.5 * size, west + 0.5 * size);
        let flat = |lon: f64, lat: f64| {
            let d = (lon - mid_lon + 540.0).rem_euclid(360.0) - 180.0;
            (d * DEGREE * cos, (lat - mid_lat) * DEGREE)
        };
        let lines: Vec<[f64; 4]> = near
            .iter()
            .filter(|k| !self.edge[**k as usize])
            .map(|k| {
                let [x0, y0, x1, y1] = self.coast[*k as usize];
                let (a, b) = (flat(x0, y0), flat(x1, y1));
                [a.0, a.1, b.0 - a.0, b.1 - a.1]
            })
            .collect();
        let rows: Vec<Vec<f64>> = (0..=n).map(|j| self.crossings(south + size * j as f64 / n as f64)).collect();
        Coarse::new(n, |u, v| {
            let (lat, lon) = (south + size * v, west + size * u);
            let p = flat(lon, lat);
            let mut least = most * most;
            for [x, y, dx, dy] in &lines {
                let (px, py) = (p.0 - x, p.1 - y);
                let t = ((px * dx + py * dy) / (dx * dx + dy * dy).max(1e-12)).clamp(0.0, 1.0);
                let d = (px - t * dx).powi(2) + (py - t * dy).powi(2);
                least = least.min(d);
            }
            let land = inside(&rows[(v * n as f64).round() as usize], (lon + 540.0).rem_euclid(360.0) - 180.0);
            [if land { least.sqrt() } else { -least.sqrt() }]
        })
    }

    /// Any of the planet's tilesets or tiles: a tileset's JSON, by its URL
    pub fn tileset(&self, url: &str) -> Result<Value, String> {
        let root = if url == ROOT {
            json!({"boundingVolume": {"region": region(-90.0, -180.0, 180.0, 360.0, -100.0, 9000.0)}, "geometricError": 1.0e8,
                "refine": "REPLACE", "children": [self.node(0, 0, 0, true), self.node(0, 1, 0, true)]})
        } else {
            let (z, x, y) = numbered(url)?;
            self.node(z, x, y, true)
        };
        Ok(json!({"asset": {"version": "1.0"}, "geometricError": 1.0e8, "root": root}))
    }

    /// A tile in a tileset's JSON, with those under it down to the next tilesets' links; top: a tileset's own root
    fn node(&self, z: u32, x: u32, y: u32, top: bool) -> Value {
        let place = Place::new(z, x, y);
        let highest = [0.0, 0.5, 1.0]
            .iter()
            .flat_map(|v| [0.0, 0.5, 1.0].map(|u| place.at(u, *v)))
            .map(|(lat, lon)| sampled(&self.height, lat, lon)[0] * HEIGHT_STEP)
            .fold(0.0, f64::max);
        let high = if z < 6 { 9000.0 } else { 1.3 * highest + 500.0 };
        let volume = json!({"region": region(place.south, place.west, place.size, place.size, -60.0, high)});
        let error = place.meters() / 16.0;
        if !top && z.is_multiple_of(LINK_EVERY) {
            return json!({"boundingVolume": volume, "geometricError": error,
                "content": {"uri": format!("made://planet/{z}/{x}/{y}.json")}});
        }
        let mut node = json!({"boundingVolume": volume, "geometricError": if z < DEEPEST { error } else { 0.0 },
            "refine": "REPLACE", "content": {"uri": format!("made://planet/{z}/{x}/{y}.glb")}});
        if z < DEEPEST {
            let under = [(0, 0), (1, 0), (0, 1), (1, 1)].map(|(i, j)| self.node(z + 1, 2 * x + i, 2 * y + j, false));
            node["children"] = Value::Array(under.to_vec());
        }
        node
    }

    /// A tile's content, by its URL
    pub fn tile(&self, url: &str, form: Form) -> Result<Content, Trouble> {
        let (z, x, y) = numbered(url)?;
        let place = Place::new(z, x, y);
        let pixel = place.pixel();
        let towns = self.towns_in(&place);

        // How far from the coast, its own bends drawn: the place looked up moved about by noise finer than the segments
        let bend = 700.0f64.min(0.25 * place.meters());
        let room = 1.2 * bend / DEGREE / (place.south + 0.5 * place.size).to_radians().cos().max(0.1);
        let shore = (z >= BENT_COAST).then(|| self.shore(&place, room, 48, INLAND + 1000.0));
        let covers = if shore.is_none() { self.covered(&place) } else { Vec::new() };

        // What changes slowly over the tile: the colors, the land's height, how rugged it is, and the noise wider than it
        let slow = Coarse::<8>::new(if place.size > 1.0 { SIDE } else { 32 }, |u, v| {
            let (lat, lon) = place.at(u, v);
            let (land, sea) = (sampled(&self.land, lat, lon), sampled(&self.sea, lat, lon));
            let high = sampled(&self.height, lat, lon)[0] * HEIGHT_STEP;
            let rough = 0.5 + 0.5 * bumps(way(lat, lon), 90_000.0, 11);
            [
                land[0],
                land[1],
                land[2],
                sea[0],
                sea[1],
                sea[2],
                high,
                (high / 1800.0).clamp(0.04, 1.0) * (0.35 + 0.9 * rough),
            ]
        });
        let hills = octaves(60_000.0, 2.2 * pixel);
        let wide = hills.iter().filter(|w| **w > 0.3 * place.meters()).count();
        let relief = |w: V3, waves: &[f64], first: usize, rugged: f64| -> f64 {
            let mut sum = 0.0;
            for (k, wave) in waves.iter().enumerate() {
                let n = bumps(w, *wave, 21 + (first + k) as u64);
                // Ridges where it's rugged, rolling hills where it isn't
                let ridge = 0.45 - 1.5 * n.abs();
                sum += 0.11 * wave.powf(0.82) * (n + (ridge - n) * (1.6 * rugged - 0.2).clamp(0.0, 1.0));
            }
            sum * rugged
        };
        let broad = Coarse::<1>::new(32, |u, v| {
            let (lat, lon) = place.at(u, v);
            [relief(way(lat, lon), &hills[..wide], 0, slow.at(u, v)[7])]
        });

        // The ground's height at the pixels' corners, and how far each is from the coast
        let row = SIDE + 1;
        let mut heights = vec![0.0f64; row * row];
        let mut coast = vec![0.0f64; row * row];
        for j in 0..row {
            for i in 0..row {
                let (u, v) = (i as f64 / SIDE as f64, j as f64 / SIDE as f64);
                let (lat, lon) = place.at(u, v);
                let w = way(lat, lon);
                let off = match &shore {
                    Some(shore) => {
                        let (mut e, mut n) = (0.0, 0.0);
                        let mut wave = 2.4 * bend;
                        for k in 0..5 {
                            if wave < 2.0 * pixel {
                                break;
                            }
                            e += 0.33 * wave * bumps(w, wave, 41 + k);
                            n += 0.33 * wave * bumps(w, wave, 61 + k);
                            wave *= 0.45;
                        }
                        let whole = place.size + 2.0 * room;
                        let cos = lat.to_radians().cos().max(0.02);
                        shore.at(
                            (u * place.size + room + e / DEGREE / cos) / whole,
                            (v * place.size + room + n / DEGREE) / whole,
                        )[0]
                    }
                    None => (covers[j.min(SIDE - 1) * SIDE + i.min(SIDE - 1)] - 0.5) * 2.0 * pixel.max(20_000.0),
                };
                coast[j * row + i] = off;
                if off <= 0.0 {
                    continue;
                }
                let s = slow.at(u, v);
                let mut fine = relief(w, &hills[wide..], wide, s[7]);
                let mut town = 0.0f64;
                for t in &towns {
                    let (_, _, d) = t.own(lat, lon);
                    town = town.max(smooth(-0.25, 0.1, t.built(lat, lon, d)));
                }
                fine *= 1.0 - 0.94 * town;
                let inland = smooth(0.0, INLAND, off);
                let shoreline = smooth(0.0, 900.0, off);
                heights[j * row + i] = 2.0 * smooth(0.0, 60.0, off)
                    + ((s[6] * inland).max(0.0)
                        + (broad.at(u, v)[0] * (1.0 - 0.8 * town) + fine) * shoreline * (0.25 + 0.75 * inland))
                        .max(3.0 * shoreline);
            }
        }

        let standing = z >= BUILDINGS && !towns.is_empty();
        let mut rgba = Vec::with_capacity(SIDE * SIDE * if standing { 8 } else { 4 });
        // Rows top down: from the north
        let steep = (pixel / 60.0).clamp(1.0, 9.0);
        for b in 0..SIDE {
            let j = SIDE - 1 - b;
            for i in 0..SIDE {
                let (u, v) = ((i as f64 + 0.5) / SIDE as f64, (j as f64 + 0.5) / SIDE as f64);
                let (lat, lon) = place.at(u, v);
                let w = way(lat, lon);
                let at = |di: usize, dj: usize| (j + dj) * row + i + di;
                let corners = [at(0, 0), at(1, 0), at(0, 1), at(1, 1)];
                let off = corners.iter().map(|k| coast[*k]).sum::<f64>() / 4.0;
                let s = slow.at(u, v);
                let cos = lat.to_radians().cos().max(0.05);
                let grain = bumps(w, 9.0 * pixel, 31) * 0.6 + bumps(w, 3.5 * pixel, 32) * 0.4;
                let mut color = [0.0; 3];
                // How much of the pixel is land (past the coarse levels a pixel's soft edge)
                let dry = match shore {
                    Some(_) => (0.5 + off / pixel).clamp(0.0, 1.0),
                    None => covers[j * SIDE + i],
                };
                if dry < 1.0 {
                    let depth = if shore.is_some() { (off / 1500.0).exp().min(1.0) } else { 0.0 };
                    let sea = mix([s[3], s[4], s[5]], [38.0, 120.0, 138.0], 0.55 * depth);
                    color = times(sea, 1.0 + 0.10 * grain + 0.05 * bumps(w, 40.0 * pixel, 33));
                }
                if dry > 0.0 {
                    let high = corners.iter().map(|k| heights[*k]).sum::<f64>() / 4.0;
                    let mut land = self.country(w, lat, lon, pixel, &s, high, off, grain);
                    for t in &towns {
                        let (x, y, d) = t.own(lat, lon);
                        let built = t.built(lat, lon, d);
                        if built > 0.0 {
                            land = in_town(t, x, y, built, pixel, land, grain);
                        }
                    }
                    let slope_e =
                        (heights[corners[1]] + heights[corners[3]] - heights[corners[0]] - heights[corners[2]])
                            / (2.0 * pixel * cos);
                    let slope_n =
                        (heights[corners[2]] + heights[corners[3]] - heights[corners[0]] - heights[corners[1]])
                            / (2.0 * pixel);
                    let (e, n) = (-slope_e * steep, -slope_n * steep);
                    let lit = dot([e, n, 1.0], SUN).max(0.0) / (e * e + n * n + 1.0).sqrt() / SUN[2];
                    land = times(land, 0.38 + 0.62 * lit.min(1.5));
                    color = mix(color, land, dry);
                }
                rgba.extend([color[0], color[1], color[2]].map(|x| x.clamp(0.0, 255.0) as u8));
                rgba.push(255);
            }
        }
        if standing {
            walls(&mut rgba);
        }
        let tall = if standing { 2 * SIDE } else { SIDE };

        // The ground's grid, and a skirt under its edge, so a coarser neighbor's edge leaves no crack
        let step = SIDE / GRID;
        let (mut places, mut uv, mut triangles) = (Vec::new(), Vec::new(), Vec::new());
        let half = 0.5 / SIDE as f64;
        let texture = |u: f64, v: f64| {
            [
                (half + u * (1.0 - 2.0 * half)) as f32,
                ((half + (1.0 - v) * (1.0 - 2.0 * half)) * SIDE as f64 / tall as f64) as f32,
            ]
        };
        for j in 0..=GRID {
            for i in 0..=GRID {
                let (u, v) = (i as f64 / GRID as f64, j as f64 / GRID as f64);
                let (lat, lon) = place.at(u, v);
                places.push((way(lat, lon), heights[j * step * row + i * step]));
                uv.push(texture(u, v));
            }
        }
        let grid = GRID as u32 + 1;
        for j in 0..GRID as u32 {
            for i in 0..GRID as u32 {
                let a = j * grid + i;
                if place.at(0.0, j as f64 / GRID as f64).0 > -90.0 {
                    triangles.push([a, a + 1, a + grid + 1]);
                }
                if place.at(0.0, (j + 1) as f64 / GRID as f64).0 < 90.0 {
                    triangles.push([a, a + grid + 1, a + grid]);
                }
            }
        }
        let g = GRID as u32;
        let rim: Vec<u32> = (0..g)
            .chain((0..g).map(|j| j * grid + g))
            .chain((0..g).map(|i| g * grid + g - i))
            .chain((0..g).map(|j| (g - j) * grid))
            .collect();
        let under = places.len() as u32;
        let drop = SKIRT * place.meters();
        for k in &rim {
            let (w, h) = places[*k as usize];
            places.push((w, h - drop));
            uv.push(uv[*k as usize]);
        }
        for k in 0..rim.len() {
            let next = (k + 1) % rim.len();
            triangles.push([rim[k], under + k as u32, under + next as u32]);
            triangles.push([rim[k], under + next as u32, rim[next]]);
        }
        if standing {
            for t in &towns {
                raise(t, &place, &heights, &coast, &texture, &mut places, &mut uv, &mut triangles);
            }
        }
        let pixels = Pixels { width: SIDE as u32, height: tall as u32, rgba };
        let credit = "Made up on NASA's Blue Marble and Natural Earth".to_string();
        finished(vec![Piece::of_ways(form.globe, places, uv, triangles, Some(Picture::Pixels(pixels)))], credit, form)
    }

    /// How much of each pixel of a coarse tile is land (rows from the south)
    fn covered(&self, place: &Place) -> Vec<f64> {
        const LINES: usize = 3;
        let mut covers = vec![0.0; SIDE * SIDE];
        let pixel = place.size / SIDE as f64;
        for j in 0..SIDE {
            for line in 0..LINES {
                let lat = place.south + (j as f64 + (line as f64 + 0.5) / LINES as f64) * pixel;
                let found = self.crossings(lat);
                for pair in found.as_chunks::<2>().0 {
                    let from = ((pair[0] - place.west) / pixel).clamp(0.0, SIDE as f64);
                    let to = ((pair[1] - place.west) / pixel).clamp(0.0, SIDE as f64);
                    for i in from as usize..(to.ceil() as usize).min(SIDE) {
                        let part = (to.min(i as f64 + 1.0) - from.max(i as f64)).max(0.0);
                        covers[j * SIDE + i] += part / LINES as f64;
                    }
                }
            }
        }
        covers
    }

    /// The land's color out of town: the Blue Marble's, with what it's too coarse for (woods, fields, bare tops, beaches)
    #[allow(clippy::too_many_arguments)]
    fn country(&self, w: V3, lat: f64, lon: f64, pixel: f64, s: &[f64; 8], high: f64, off: f64, grain: f64) -> V3 {
        let base = [s[0], s[1], s[2]];
        let bright = (base[0] + base[1] + base[2]) / 3.0;
        let green = smooth(-6.0, 14.0, base[1] - base[0]);
        // (the photographs are dark where it's green: a little lighter close by, as an eye there would have it)
        let near = smooth(900.0, 30.0, pixel);
        let mut color = mix(base, add(times(base, 1.35), [12.0, 16.0, 6.0]), near * smooth(130.0, 60.0, bright));
        let mut tone = 1.0 + 0.16 * bumps(w, 14_000.0, 51) + 0.12 * bumps(w, 3_300.0, 52) + 0.16 * grain;
        if pixel < 1500.0 {
            let ice = smooth(170.0, 215.0, bright);
            let woods = smooth(0.0, 0.25, bumps(w, 5_200.0, 53) + 0.5 * bumps(w, 1_300.0, 54) + 0.6 * green - 0.35)
                * (1.0 - ice);
            color = mix(color, [34.0, 56.0, 26.0], 0.62 * woods * smooth(140.0, 90.0, bright));
            if pixel < 12.0 {
                tone += woods * 0.5 * bumps(w, 11.0, 55);
            }
            // Fields where it's neither wooded, steep, dry nor icy
            let farmed = smooth(-0.1, 0.2, bumps(w, 26_000.0, 56))
                * (1.0 - woods)
                * smooth(150.0, 115.0, bright)
                * smooth(0.55, 0.25, s[7]);
            if pixel < 160.0 && farmed > 0.0 {
                let line = lat.floor();
                let (x, y) = ((lon * DEGREE * (line + 0.5).to_radians().cos()) / 310.0, (lat - line) * DEGREE / 190.0);
                let h = hashed(x.floor() as i64, y.floor() as i64, line as i64, 57);
                let crop = [[112.0, 116.0, 58.0], [84.0, 104.0, 46.0], [146.0, 130.0, 82.0], [98.0, 84.0, 58.0]]
                    [(h % 4) as usize];
                let hedge = (x - x.floor()).min(1.0 - (x - x.floor())) * 310.0;
                let hedge = hedge.min((y - y.floor()).min(1.0 - (y - y.floor())) * 190.0);
                let field = times(crop, (0.8 + 0.4 * share(h, 1)) * if hedge < 3.0 && pixel < 6.0 { 0.6 } else { 1.0 });
                color = mix(color, field, 0.6 * farmed * smooth(160.0, 60.0, pixel));
            }
            // Bare rock, then snow, up high
            let snow = 5200.0 - 62.0 * lat.abs() + 350.0 * bumps(w, 2_000.0, 58);
            color = mix(color, [112.0, 102.0, 92.0], 0.7 * smooth(snow - 1500.0, snow - 500.0, high) * (1.0 - ice));
            color = mix(color, [236.0, 240.0, 246.0], smooth(snow - 150.0, snow + 250.0, high));
        }
        if pixel < 60.0 {
            color = mix(color, [206.0, 190.0, 150.0], smooth(70.0, 25.0, off) * smooth(60.0, 20.0, pixel));
        }
        times(color, tone)
    }
}

/// Whether a longitude is between an odd crossing and the next
fn inside(crossings: &[f64], lon: f64) -> bool {
    crossings.partition_point(|x| *x <= lon) % 2 == 1
}

/// A 3D Tiles region: radians, meters
fn region(south: f64, west: f64, tall: f64, wide: f64, low: f64, high: f64) -> [f64; 6] {
    [west.to_radians(), south.to_radians(), (west + wide).to_radians(), (south + tall).to_radians(), low, high]
}

/// A tile's level, column and row in its URL
fn numbered(url: &str) -> Result<(u32, u32, u32), String> {
    let wrong = || format!("no such made-up tile: {url}");
    let name = url.strip_prefix("made://planet/").and_then(|n| n.split('.').next()).ok_or_else(wrong)?;
    let numbers: Vec<u32> = name.split('/').filter_map(|n| n.parse().ok()).collect();
    match numbers[..] {
        [z, x, y] if z <= DEEPEST && x < 2 << z && y < 1 << z => Ok((z, x, y)),
        _ => Err(wrong()),
    }
}

/// Widths from the widest down to the finest, each half the one before
fn octaves(widest: f64, finest: f64) -> Vec<f64> {
    std::iter::successors(Some(widest), |w| Some(0.5 * w)).take_while(|w| *w > finest).collect()
}

/// A town's color at a point of it, over the country's
fn in_town(t: &Town, x: f64, y: f64, built: f64, pixel: f64, land: V3, grain: f64) -> V3 {
    let edge = smooth(0.02, 0.14, built);
    // From far away a grey that shimmers, block by block
    let block = hashed((x / BLOCK[0]).floor() as i64, (y / BLOCK[1]).floor() as i64, 9, t.seed);
    let from_afar = times([116.0, 108.0, 102.0], 0.86 + 0.2 * share(block, 0) + 0.16 * grain);
    if pixel > 26.0 {
        return mix(land, from_afar, 0.85 * edge);
    }
    let street = [84.0, 84.0, 88.0];
    let close = match t.spot(x, y) {
        Spot::Street { middle } if middle && pixel < 0.7 => [170.0, 166.0, 150.0],
        Spot::Street { .. } => street,
        Spot::Building(h) => roof(h),
        Spot::Yard if built < 0.5 => mix(land, [104.0, 120.0, 72.0], 0.6),
        Spot::Yard => [128.0, 124.0, 116.0],
        Spot::Park => times([74.0, 104.0, 52.0], 1.0 + 0.3 * grain),
    };
    let close = times(close, 1.0 + 0.05 * grain);
    mix(land, mix(close, from_afar, smooth(9.0, 26.0, pixel)), edge)
}

/// A town's buildings whose middles are in a tile, stood on its ground: their walls and roofs added to its mesh
#[allow(clippy::too_many_arguments)]
fn raise(
    t: &Town,
    place: &Place,
    heights: &[f64],
    coast: &[f64],
    texture: &dyn Fn(f64, f64) -> [f32; 2],
    places: &mut Vec<(V3, f64)>,
    uv: &mut Vec<[f32; 2]>,
    triangles: &mut Vec<[u32; 3]>,
) {
    // The tile's corners in the town's axes: the lots to look through
    let (mut low, mut high) = ([f64::INFINITY; 2], [f64::NEG_INFINITY; 2]);
    for (u, v) in [(0.0, 0.0), (1.0, 0.0), (0.0, 1.0), (1.0, 1.0)] {
        let (lat, lon) = place.at(u, v);
        let (x, y, _) = t.own(lat, lon);
        low = [low[0].min(x), low[1].min(y)];
        high = [high[0].max(x), high[1].max(y)];
    }
    let reach = 1.6 * t.radius;
    let blocks = |k: usize| {
        let (a, b) = (low[k].max(-reach) / BLOCK[k], high[k].min(reach) / BLOCK[k]);
        a.floor() as i64..b.floor() as i64 + 1
    };
    let least = if place.z == BUILDINGS { 24.0 } else { 0.0 };
    for j in blocks(1).flat_map(|b| [2 * b, 2 * b + 1]) {
        for i in blocks(0).flat_map(|b| [3 * b, 3 * b + 1, 3 * b + 2]) {
            let Some((x, y, a, b, tall, h)) = t.building(i, j).filter(|b| b.4 >= least) else { continue };
            let share_of = |x: f64, y: f64| {
                let (lat, lon) = t.back(x, y);
                ((lat, lon), (lon - place.west) / place.size, (lat - place.south) / place.size)
            };
            let (_, u, v) = share_of(x, y);
            if !(0.0..1.0).contains(&u) || !(0.0..1.0).contains(&v) {
                continue;
            }
            let at = (v * SIDE as f64) as usize * (SIDE + 1) + (u * SIDE as f64) as usize;
            if coast[at] < 25.0 {
                continue;
            }
            let ground = heights[at];
            let corners = [(-a, -b), (a, -b), (a, b), (-a, b)].map(|(p, q)| share_of(x + p, y + q));
            let first = places.len() as u32;
            // The roof: the ground's own picture under it, painted as the roof's (clamped to the tile at its edge)
            for ((lat, lon), _, _) in corners {
                places.push((way(lat, lon), ground + tall));
                uv.push(texture(u, v));
            }
            triangles.push([first, first + 1, first + 2]);
            triangles.push([first, first + 2, first + 3]);
            let kind = (h >> 20) % 4;
            for k in 0..4 {
                let (p, q) = (corners[k].0, corners[(k + 1) % 4].0);
                let long = if k % 2 == 0 { 2.0 * a } else { 2.0 * b };
                // (a pixel half a meter across, a story four pixels of the wall's picture: 3.5 m)
                let across = (long / 32.0).min(0.96) * 0.25;
                let (left, up) = (0.25 * kind as f64 + 0.004, (tall / 3.5 * 4.0 / SIDE as f64).min(0.98));
                let base = places.len() as u32;
                for (corner, s, lift) in [(p, 0.0, false), (q, 1.0, false), (q, 1.0, true), (p, 0.0, true)] {
                    places.push((way(corner.0, corner.1), if lift { ground + tall } else { ground - 4.0 }));
                    let down = if lift { 0.004 } else { up };
                    uv.push([(left + s * across) as f32, (0.5 + 0.5 * down) as f32]);
                }
                triangles.push([base, base + 1, base + 2]);
                triangles.push([base, base + 2, base + 3]);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geo::{geodetic, length, sub};

    fn plain(color: [u8; 3], width: u32) -> Pixels {
        let height = width / 2;
        let rgba = (0..width * height).flat_map(|_| [color[0], color[1], color[2], 255]).collect();
        Pixels { width, height, rgba }
    }

    /// A planet of one square island, 20 degrees a side about 0, 0
    fn island() -> Planet {
        let corners = [(-10.0, -10.0), (10.0, -10.0), (10.0, 10.0), (-10.0, 10.0)];
        let coast = (0..4)
            .map(|k| {
                let (a, b): ((f64, f64), (f64, f64)) = (corners[k], corners[(k + 1) % 4]);
                [a.0, a.1, b.0, b.1]
            })
            .collect();
        Planet::new(plain([90, 100, 50], 64), plain([10, 30, 90], 64), plain([12, 12, 12], 64), coast, vec![false; 4])
    }

    /// Land where the island is, sea where it isn't, the same from a coarse tile and a fine one; and tiles side by side
    /// meet at one height
    #[test]
    fn an_island() {
        let planet = island();
        let form = Form { mipmaps: false, ..Form::default() };
        for (z, x, y, land) in [(6, 65, 33, true), (6, 80, 33, false), (12, 4100, 2060, true), (12, 100, 100, false)] {
            let content = planet.tile(&format!("made://planet/{z}/{x}/{y}.glb"), form).unwrap();
            let picture = content.parts[0].pixels.as_ref().unwrap();
            let at = 4 * (SIDE * SIDE / 2 + SIDE / 2);
            let blue = picture.rgba[at + 2] > picture.rgba[at + 1];
            assert_eq!(blue, !land, "{z}/{x}/{y}: {:?}", &picture.rgba[at..at + 3]);
        }
        let edge = |x: u32, side: usize| -> Vec<V3> {
            let content = planet.tile(&format!("made://planet/14/{x}/8200.glb"), form).unwrap();
            let part = &content.parts[0];
            (0..=GRID).map(|j| add(content.center, part.positions[j * (GRID + 1) + side].map(|x| x as f64))).collect()
        };
        for (a, b) in edge(16400, GRID).iter().zip(edge(16401, 0)) {
            assert!(length(sub(*a, b)) < 0.01, "{:?} and {:?}", geodetic(*a), geodetic(b));
        }
        // And a tile's ground is where its children's is, but for the hills too small for it: within its skirt
        let height = |z: u32, x: u32, y: u32, i: usize, j: usize| {
            let content = planet.tile(&format!("made://planet/{z}/{x}/{y}.glb"), form).unwrap();
            geodetic(add(content.center, content.parts[0].positions[j * (GRID + 1) + i].map(|x| x as f64))).2
        };
        for z in 7..15 {
            let (x, y) = ((183.3 / 180.0 * (1 << z) as f64) as u32, (94.4 / 180.0 * (1 << z) as f64) as u32);
            let (coarse, fine) = (height(z, x, y, 0, 0), height(z + 1, 2 * x, 2 * y, 0, 0));
            let skirt = SKIRT * Place::new(z, x, y).meters();
            assert!((coarse - fine).abs() < 0.5 * skirt, "{z}: {coarse} and {fine}, skirt {skirt}");
        }
    }

    /// Every tileset's tiles are inside their parents' regions, and its links lead on to the deepest level
    #[test]
    fn the_tree() {
        let planet = island();
        let mut url = ROOT.to_string();
        let mut deepest = 0;
        while deepest < DEEPEST {
            let tileset = planet.tileset(&url).unwrap();
            let mut node = &tileset["root"];
            while let Some(children) = node.get("children").and_then(|c| c.as_array()) {
                node = &children[children.len() - 1];
            }
            let uri = node["content"]["uri"].as_str().unwrap().to_string();
            deepest = numbered(&uri).unwrap().0;
            assert!(uri != url);
            url = uri;
        }
        assert!(url.ends_with(".glb"));
    }

    /// A drone under the ground of a globe or a shape (a finer tile come in over it) is put out of it wherever it is, and
    /// at once: by a tile's edge the nearest way out goes through its skirt into the ground beside it, and it sat there
    /// half a second, on a globe till it was flown on
    #[test]
    fn lifted_out_of_the_ground() {
        use crate::geo::Globe;
        READ.lock().unwrap().get_or_insert_with(HashMap::new).insert("island".into(), Box::leak(Box::new(island())));
        let [shape, hollow]: [&'static _; 2] =
            [crate::shape::tests::sphere, crate::shape::tests::hollow].map(|made| &*Box::leak(Box::new(made(40, 1.0))));
        std::thread::scope(|threads| {
            for globe in [Globe::Shape(shape), Globe::Shape(hollow), Globe::Ellipsoid, Globe::Sphere] {
                threads.spawn(move || lifted_out_of(globe));
            }
        });
    }

    fn lifted_out_of(globe: crate::geo::Globe) {
        use crate::flight::{Ground, LEAST, Settings};
        use crate::geo::{across, sub, times};
        use crate::tileset::{Limits, Tileset, View};
        use std::time::{Duration, Instant};
        let limits = Limits { workers: 2, decoders: 2, in_flight: 16, memory: 400_000_000 };
        let form = Form { globe, mipmaps: false, made_up: None };
        let mut tiles = Tileset::new("made-up:island", None, limits, form);
        let camera = globe.at(0.03, 0.05, 20_000.0);
        let down = times(globe.up_and_height(camera).0, -1.0);
        let (side, other) = across(down);
        let planes = [side, times(side, -1.0), other, times(other, -1.0)]
            .map(|n| add(times(down, 0.5f64.sqrt()), times(n, 0.5f64.sqrt())))
            .map(|n| [n[0], n[1], n[2], 0.0])
            .to_vec();
        let view = View { name: String::new(), drone: true, camera, forward: down, planes, k: 60.0, target: 16.0 };
        let started = Instant::now();
        while !tiles.latest().is_some_and(|s| s.complete && s.wanted() == 0) || tiles.requests().1 > 0 {
            assert!(started.elapsed() < Duration::from_secs(120), "never complete: {}", tiles.info());
            tiles.take_results(&mut || true, &mut |_, _| {});
            tiles.selection(&view, 20_000.0, false);
            std::thread::sleep(Duration::from_millis(20));
        }
        let mut ground = Ground::new(Settings::default(), globe);
        let (mut still, mut nearer) = (0, 0);
        for k in 0..2000 {
            let (r, a) = (15_000.0 * (k as f64 * 0.618034).fract().sqrt(), k as f64 * 2.399963);
            let over = add(camera, add(times(side, r * a.cos()), times(other, r * a.sin())));
            let far = ground.ground_height(&mut tiles, over).expect("ground under it");
            let deep = 5.0 + 95.0 * (k as f64 * 0.754878).fract();
            let point = sub(over, times(globe.up_and_height(over).0, far + deep));
            let moved = ground.floor_move(&mut tiles, point).unwrap_or([0.0; 3]);
            still += ground.ground_height(&mut tiles, add(point, moved)).is_some_and(|h| h < 0.0) as usize;
            nearer += tiles.nearest_ground(add(point, moved), 10.0).is_some_and(|near| near.0 < 0.95 * LEAST) as usize;
        }
        assert_eq!(still, 0, "of 2000 places under the ground, still under it: {globe:?}");
        // (between two walls, or by a skirt's edge)
        assert!(nearer < 40, "of 2000 places, {nearer} left nearer the ground than the floor");
    }
}
