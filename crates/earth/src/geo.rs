//! The Earth's shape and small vector arithmetic: tilesets' coordinates are Earth-centered (ECEF: meters, +z the north
//! pole, +x longitude 0), their heights over WGS84's ellipsoid. A host in float64 flies in them as they are: up is the
//! ellipsoid's normal, the way gravity points, and a point's height its distance along it. A host whose map is a
//! sphere has them moved onto one, and one whose map is another shape onto that ([`Globe`], [`crate::shape`]).

use crate::shape::Shape;

pub type V3 = [f64; 3];
/// A 4 x 4 matrix, rows of columns: m[row][column]
pub type M4 = [[f64; 4]; 4];

/// WGS84's ellipsoid
pub const WGS84_A: f64 = 6378137.0;
pub const WGS84_F: f64 = 1.0 / 298.257223563;
pub const WGS84_E2: f64 = WGS84_F * (2.0 - WGS84_F);
/// Its polar radius: the sphere of it is inside the Earth everywhere (the horizon's occluder)
pub const WGS84_B: f64 = WGS84_A * (1.0 - WGS84_F);
/// The Earth's mean radius (IUGG), meters
pub const RADIUS: f64 = 6371008.8;
/// The lowest ground on Earth (the Dead Sea's shore is 430 m below sea level), for the horizon
pub const LOWEST: f64 = -500.0;
/// ... and the highest, with room
pub const HIGHEST: f64 = 9000.0;
/// How deep under a tile's ground its skirt may hang on a shape, of the tile's radius
const SKIRT: f64 = 0.015;

pub fn add(a: V3, b: V3) -> V3 {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

pub fn sub(a: V3, b: V3) -> V3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

pub fn times(a: V3, s: f64) -> V3 {
    [a[0] * s, a[1] * s, a[2] * s]
}

pub fn dot(a: V3, b: V3) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

pub fn cross(a: V3, b: V3) -> V3 {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}

pub fn length(a: V3) -> f64 {
    dot(a, a).sqrt()
}

/// a made a unit vector (as it is, if it has no length)
pub fn unit(a: V3) -> V3 {
    let l = length(a);
    if l > 0.0 { times(a, 1.0 / l) } else { a }
}

pub const IDENTITY: M4 = [[1.0, 0.0, 0.0, 0.0], [0.0, 1.0, 0.0, 0.0], [0.0, 0.0, 1.0, 0.0], [0.0, 0.0, 0.0, 1.0]];

pub fn multiply(a: &M4, b: &M4) -> M4 {
    let mut out = [[0.0; 4]; 4];
    for (i, row) in out.iter_mut().enumerate() {
        for (j, x) in row.iter_mut().enumerate() {
            *x = (0..4).map(|k| a[i][k] * b[k][j]).sum();
        }
    }
    out
}

/// A point through a matrix
pub fn transform_point(m: &M4, p: V3) -> V3 {
    [
        m[0][0] * p[0] + m[0][1] * p[1] + m[0][2] * p[2] + m[0][3],
        m[1][0] * p[0] + m[1][1] * p[1] + m[1][2] * p[2] + m[1][3],
        m[2][0] * p[0] + m[2][1] * p[1] + m[2][2] * p[2] + m[2][3],
    ]
}

/// A direction through a matrix (its linear part)
pub fn transform_vector(m: &M4, v: V3) -> V3 {
    [
        m[0][0] * v[0] + m[0][1] * v[1] + m[0][2] * v[2],
        m[1][0] * v[0] + m[1][1] * v[1] + m[1][2] * v[2],
        m[2][0] * v[0] + m[2][1] * v[1] + m[2][2] * v[2],
    ]
}

/// A matrix from glTF's or 3D Tiles' sixteen numbers (column after column)
pub fn matrix_from_columns(values: &[f64]) -> Option<M4> {
    if values.len() != 16 {
        return None;
    }
    let mut m = [[0.0; 4]; 4];
    for (k, x) in values.iter().enumerate() {
        m[k % 4][k / 4] = *x;
    }
    Some(m)
}

/// An ECEF point's geodetic latitude, longitude (radians) and height over WGS84's ellipsoid (meters). The latitude by
/// fixed-point iteration from Bowring's guess, each step e^2 = 0.0067 times closer, so 5 are float64's; the height as
/// r cos(lat) + z sin(lat) - a sqrt(1 - e^2 sin^2(lat)), which doesn't cancel.
pub fn geodetic(p: V3) -> (f64, f64, f64) {
    let [x, y, z] = p;
    let lon = y.atan2(x);
    let r = x.hypot(y);
    let mut lat = z.atan2(r * (1.0 - WGS84_E2));
    for _ in 0..5 {
        let s = lat.sin();
        lat = (z + WGS84_E2 * WGS84_A / (1.0 - WGS84_E2 * s * s).sqrt() * s).atan2(r);
    }
    let (s, c) = lat.sin_cos();
    (lat, lon, r * c + z * s - WGS84_A * (1.0 - WGS84_E2 * s * s).sqrt())
}

/// Geodetic latitude, longitude (radians) and height (meters) as an ECEF point
pub fn ecef(lat: f64, lon: f64, h: f64) -> V3 {
    let s = lat.sin();
    let n = WGS84_A / (1.0 - WGS84_E2 * s * s).sqrt();
    [(n + h) * lat.cos() * lon.cos(), (n + h) * lat.cos() * lon.sin(), (n * (1.0 - WGS84_E2) + h) * s]
}

/// The way up at an ECEF point (the ellipsoid's normal there: a unit vector) and the point's height over the
/// ellipsoid (meters)
pub fn up_and_height(p: V3) -> (V3, f64) {
    let (lat, lon, h) = geodetic(p);
    (outward(lat, lon), h)
}

/// The unit vector straight up at a geodetic latitude and longitude (radians)
pub fn outward(lat: f64, lon: f64) -> V3 {
    [lat.cos() * lon.cos(), lat.cos() * lon.sin(), lat.sin()]
}

/// The Earth a host's tiles are put on: the coordinates its tileset has (Content's points, Records' volumes, the
/// camera's place, the drone's) are its
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Globe {
    /// As it is: ECEF, up the ellipsoid's normal, heights over the ellipsoid
    #[default]
    Ellipsoid,
    /// A sphere of RADIUS meters, every point moved onto it with its geodetic latitude, longitude and height (the
    /// Blender add-on's, whose Earth is a sphere map): the sphere is the planet's sea level and its normal the
    /// planet's up everywhere, and nothing's shape changes by more than the ellipsoid's 0.6% from a sphere
    Sphere,
    /// Any closed shape without holes, the whole Earth wrapped onto it keeping its angles: a place is where its geodetic
    /// latitude and longitude are on it, its height along the shape's normal times the scale of the ground there
    Shape(&'static Shape),
}

/// The most a point moves onto the sphere (the ellipsoid is 14 km inside it at the poles, 7 km outside at the equator,
/// and the geodetic latitude is up to 0.19 degrees from the geocentric), meters: room around volumes too big to move
const MOVED_MOST: f64 = 30000.0;
/// A volume whose radius is over this share of RADIUS is too big to move by its center alone
const MOVED_WHOLE: f64 = 0.05;

/// How far from sea level a shape's ground is looked for (Globe::plumb()), the Earth's meters
const RELIEF: f64 = 25_000.0;

impl Globe {
    /// The point at a geodetic latitude and longitude (radians) and height (meters)
    pub fn at(self, lat: f64, lon: f64, h: f64) -> V3 {
        match self {
            Globe::Ellipsoid => ecef(lat, lon, h),
            Globe::Sphere => times(outward(lat, lon), RADIUS + h),
            Globe::Shape(shape) => shape.at(outward(lat, lon), h),
        }
    }

    /// An ECEF point's place on it
    pub fn place(self, p: V3) -> V3 {
        match self {
            Globe::Ellipsoid => p,
            Globe::Sphere | Globe::Shape(_) => {
                let (lat, lon, h) = geodetic(p);
                self.at(lat, lon, h)
            }
        }
    }

    /// The way up at a point of it (a unit vector) and the point's height over sea level (meters; on a shape, its own, the
    /// ground's scale times the Earth's)
    pub fn up_and_height(self, p: V3) -> (V3, f64) {
        match self {
            Globe::Ellipsoid => up_and_height(p),
            Globe::Sphere => (unit(p), length(p) - RADIUS),
            Globe::Shape(shape) => {
                let near = shape.near(p);
                (near.up, near.height)
            }
        }
    }

    /// How far off sea level is along a way (a unit vector) from a point over it, infinity where the way doesn't come to
    /// it; None for a shape's, which is only told by its height ([`Globe::up_and_height`])
    pub fn sea_ahead(self, from: V3, way: V3) -> Option<f64> {
        // (the ellipsoid drawn out into a sphere along its axis, the way with it: as many of its lengths to the sea)
        let (radius, drawn) = match self {
            Globe::Ellipsoid => (WGS84_A, WGS84_A / WGS84_B),
            Globe::Sphere => (RADIUS, 1.0),
            Globe::Shape(_) => return None,
        };
        let [from, way] = [from, way].map(|[x, y, z]| [x, y, z * drawn]);
        let (a, b, c) = (dot(way, way), -dot(from, way), dot(from, from) - radius * radius);
        let under = b * b - a * c;
        Some(if b > 0.0 && under >= 0.0 { c / (b + under.sqrt()) } else { f64::INFINITY })
    }

    /// Where on Earth a point of it is over: the latitude and longitude (radians), and its height (up_and_height()'s)
    pub fn over(self, p: V3) -> (f64, f64, f64) {
        match self {
            Globe::Ellipsoid => geodetic(p),
            Globe::Sphere => (unit(p)[2].clamp(-1.0, 1.0).asin(), p[1].atan2(p[0]), length(p) - RADIUS),
            Globe::Shape(shape) => {
                let near = shape.near(p);
                (near.way[2].clamp(-1.0, 1.0).asin(), near.way[1].atan2(near.way[0]), near.height)
            }
        }
    }

    /// The ways up and north at a latitude and longitude (radians) of it (unit vectors)
    pub fn up_and_north(self, lat: f64, lon: f64) -> (V3, V3) {
        let north = [-lat.sin() * lon.cos(), -lat.sin() * lon.sin(), lat.cos()];
        let Globe::Shape(shape) = self else { return (outward(lat, lon), north) };
        // (from the ground a hair south to that a hair north, and off it what isn't square to up)
        let way = outward(lat, lon);
        let ground = |step: f64| shape.ground(unit(add(way, times(north, step)))).place;
        let (up, along) = (unit(shape.ground(way).up), sub(ground(1e-6), ground(-1e-6)));
        (up, unit(sub(along, times(up, dot(along, up)))))
    }

    /// How many times its size on Earth the ground nearest a point of it is
    pub fn scale(self, p: V3) -> f64 {
        match self {
            Globe::Ellipsoid | Globe::Sphere => 1.0,
            Globe::Shape(shape) => shape.near(p).scale,
        }
    }

    /// How far straight down from a point of it, and how far straight up, the tiles' ground under it (or over it, from under
    /// the ground) can be, meters: down to the planet's center, since the line's next surface from under the ground is the
    /// planet's far side. A shape's far side can be near, and another part of it overhead: there no further than sea
    /// level, and RELIEF more for mountains and the straight sides of coarse tiles.
    pub fn plumb(self, p: V3) -> (f64, f64) {
        let Globe::Shape(shape) = self else { return (length(p), f64::INFINITY) };
        let near = shape.near(p);
        let room = RELIEF * near.scale;
        (1.05 * near.height.max(0.0) + room, 1.05 * (-near.height).max(0.0) + room)
    }

    /// What hides the ground past the horizon: the ellipsoid (or sphere) under the ground everywhere, as what its axes'
    /// lengths are multiplied by to be 1, so space scaled by them has it as a ball of radius 1 and hides behind it what's
    /// hidden here. None on a shape, whose far side can show past its near one.
    pub fn inside(self) -> Option<V3> {
        match self {
            Globe::Ellipsoid => Some([WGS84_A, WGS84_A, WGS84_B].map(|axis| 1.0 / (LOWEST + axis))),
            Globe::Sphere => Some([1.0 / (LOWEST + RADIUS); 3]),
            Globe::Shape(_) => None,
        }
    }

    /// How far from a point of it any of its ground can be seen, meters: over a globe, as far as its highest ground shows
    /// over the horizon of its lowest; a shape's, as far as its far side
    pub fn sight(self, p: V3) -> f64 {
        if let Globe::Shape(shape) = self {
            return length(sub(p, shape.center)) + shape.reach();
        }
        let horizon = |height: f64| (height.max(0.0) * (2.0 * WGS84_A + height.max(0.0))).sqrt();
        horizon(self.up_and_height(p).1 - LOWEST) + horizon(HIGHEST - LOWEST)
    }

    /// A bounding volume (ECEF: center, radius, unit axes, half lengths along them) around its points on it. A box
    /// moved onto the sphere keeps its axes (latitude, longitude and height stay, and the sphere's up at a latitude is
    /// the ellipsoid's normal there), stretched by at most 1% (the ellipsoid's radii of curvature are 6335 to 6400 km)
    /// and bent by its size squared over RADIUS; a big one stays, a cube with room for the most a point moves. On a shape,
    /// a box around where a few of its points are. Last, the most its ground is scaled by.
    pub fn volume(self, center: V3, radius: f64, axes: [V3; 3], halves: V3) -> (V3, f64, [V3; 3], V3, f64) {
        if self == Globe::Ellipsoid {
            return (center, radius, axes, halves, 1.0);
        }
        if let Globe::Shape(shape) = self {
            if length(center) < 0.5 * RADIUS {
                return shape.bounds(&[], LOWEST, HIGHEST, f64::INFINITY);
            }
            let (mut ways, mut low, mut high) = (Vec::with_capacity(75), f64::INFINITY, f64::NEG_INFINITY);
            for k in 0..75 {
                let out = [k % 5, k / 5 % 5, k / 25 * 2].map(|i| i as f64 / 2.0 - 1.0);
                let p = (0..3).fold(center, |p, a| add(p, times(axes[a], out[a] * halves[a])));
                let (lat, lon, h) = geodetic(p);
                ways.push(outward(lat, lon));
                (low, high) = (low.min(h), high.max(h));
            }
            let [least, most] = heights(radius);
            return shape.bounds(&ways, low.clamp(least, most), high.clamp(least, most), 0.5 * radius / RADIUS);
        }
        if radius > MOVED_WHOLE * RADIUS || length(center) < 0.5 * RADIUS {
            let radius = radius + MOVED_MOST;
            return (center, radius, [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]], [radius; 3], 1.0);
        }
        let grown = |x: f64| x * 1.01 + radius * radius / RADIUS + 1.0;
        (self.place(center), grown(radius), axes, halves.map(grown), 1.0)
    }
}

/// The heights the ground of a tile this big (its radius, meters) can have on a shape. Google's coarsest tiles are flat
/// triangles hundreds of kilometers across, with corners up to 40 km over sea level and 200 km under it, and their boxes
/// reach thousands of kilometers up and down; on ground scaled 32 times that would stick out of a shape's other side.
pub fn heights(radius: f64) -> [f64; 2] {
    [LOWEST - SKIRT * radius, HIGHEST]
}

/// Two unit vectors across up, square to each other: with up, a frame (side, other, up) with side x other = up
pub fn across(up: V3) -> (V3, V3) {
    let side = unit(cross(up, if up[2].abs() < 0.9 { [0.0, 0.0, 1.0] } else { [1.0, 0.0, 0.0] }));
    (side, cross(up, side))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn geodetic_round_trip() {
        for (lat, lon, h) in
            [(45.98f64, 7.66f64, 4478.0), (-33.9, 151.2, 0.0), (89.9, -120.0, -430.0), (0.0, 0.0, 4.0e7)]
        {
            let p = ecef(lat.to_radians(), lon.to_radians(), h);
            let (a, b, c) = geodetic(p);
            assert!((a.to_degrees() - lat).abs() < 1e-9 && (b.to_degrees() - lon).abs() < 1e-9 && (c - h).abs() < 1e-6);
            let (up, height) = up_and_height(p);
            let foot = sub(p, times(up, height));
            assert!(geodetic(foot).2.abs() < 1e-6);
        }
    }

    /// The sea ahead is where the height is 0 for the first time, from under a hair past the horizon to straight down;
    /// and there's none a hair over it, or up
    #[test]
    fn the_sea_ahead_is_where_the_height_runs_out() {
        for globe in [Globe::Sphere, Globe::Ellipsoid] {
            for (lat, height) in [(0.0, 2.0), (0.4, 1000.0), (-1.2, 4.0e5), (1.5, 4.0e7)] {
                let from = globe.at(lat, 1.1, height);
                let (up, north) = globe.up_and_north(lat, 1.1);
                let way = |down: f64| sub(times(north, down.cos()), times(up, down.sin()));
                let far = |down: f64| globe.sea_ahead(from, way(down)).unwrap();
                // (how far down the horizon is, by halves)
                let (mut over, mut under) = (0.0, std::f64::consts::FRAC_PI_2);
                while under - over > 1e-12 {
                    let middle = 0.5 * (over + under);
                    if far(middle).is_finite() { under = middle } else { over = middle }
                }
                let ball = (RADIUS / (RADIUS + height)).acos();
                assert!((under / ball - 1.0).abs() < 0.02, "{height} m up: the horizon {under} down, not {ball}");
                for down in [under + 1e-6, 1.001 * under, 0.5 * (under + 1.5), 1.5] {
                    let (far, height) = (far(down), |far: f64| globe.up_and_height(add(from, times(way(down), far))).1);
                    assert!(height(far).abs() < 1e-3, "{down} down: {} m high at the sea", height(far));
                    assert!((0..100).all(|k| height(0.01 * k as f64 * far) > 0.0), "{down} down: under the sea before");
                }
                assert!([-1.0, 0.0, 0.999 * under].iter().all(|&down| far(down) == f64::INFINITY));
            }
        }
    }

    /// The highest mountain there could be is hidden just past where the ground can be seen to (sight()), and shows a little
    /// before it, from any height
    #[test]
    fn as_far_as_the_ground_shows() {
        for globe in [Globe::Sphere, Globe::Ellipsoid] {
            for height in [1.0, 300.0, 4000.0, 4.0e5, 4.0e7] {
                let (lat, lon) = (0.4, 1.1);
                let eye = globe.at(lat, lon, height);
                let sight = globe.sight(eye);
                // Whether the line from the eye to a peak that far off comes under the lowest ground on its way
                let hidden = |far: f64| {
                    let mut turn = [0.0, std::f64::consts::PI];
                    for _ in 0..60 {
                        let middle = 0.5 * (turn[0] + turn[1]);
                        let near = length(sub(globe.at(lat - middle, lon, HIGHEST), eye)) < far;
                        turn[if near { 0 } else { 1 }] = middle;
                    }
                    let way = sub(globe.at(lat - turn[0], lon, HIGHEST), eye);
                    (1..4000).any(|k| globe.up_and_height(add(eye, times(way, k as f64 / 4000.0))).1 < LOWEST)
                };
                assert!(hidden(1.01 * sight), "a peak past {sight} m shows from {height} m up");
                assert!(!hidden(0.98 * sight), "a peak within {sight} m doesn't show from {height} m up");
            }
        }
    }

    /// On the sphere, up and the height are the same as on the ellipsoid, and a volume moved with its points still
    /// holds them, small or as big as the planet
    #[test]
    fn moved_onto_the_sphere() {
        let globe = Globe::Sphere;
        for (lat, lon, h) in [(45.98f64, 7.66f64, 4478.0), (-33.9, 151.2, 0.0), (89.9, -120.0, -430.0)] {
            let p = ecef(lat.to_radians(), lon.to_radians(), h);
            let q = globe.place(p);
            let ((up, height), (up_there, height_there)) = (up_and_height(p), globe.up_and_height(q));
            assert!((height - height_there).abs() < 1e-6 && length(sub(up, up_there)) < 1e-9);
            assert!((length(q) - RADIUS - h).abs() < 1e-6 && length(sub(p, q)) < MOVED_MOST);
            let (side, other) = across(up);
            for size in [100.0, 1.0e4, 2.0e5, 3.0e6] {
                let halves = [size, 0.5 * size, 0.1 * size];
                let volume = globe.volume(p, length(halves), [side, other, up], halves);
                for corner in 0..8 {
                    let sign = |k: usize| if corner >> k & 1 == 1 { 1.0 } else { -1.0 };
                    let out = add(
                        times(side, sign(0) * halves[0]),
                        add(times(other, sign(1) * halves[1]), times(up, sign(2) * halves[2])),
                    );
                    let there = sub(globe.place(add(p, out)), volume.0);
                    assert!(length(there) <= volume.1, "{size} m at {lat}: out of its sphere");
                    for k in 0..3 {
                        assert!(dot(volume.2[k], there).abs() <= volume.3[k], "{size} m at {lat}: out of its box");
                    }
                }
            }
        }
    }

    /// Google's boxes round its coarsest tiles reach thousands of kilometers over the ground and under it: on a shape
    /// they're put round the ground alone
    #[test]
    fn a_loose_box_on_a_shape() {
        let shape: &'static Shape = Box::leak(Box::new(crate::shape::tests::sphere(30, 2.0)));
        let globe = Globe::Shape(shape);
        for (lat, lon, size) in [(45.0f64, 45.0f64, 90.0f64), (-20.0, 130.0, 45.0), (10.0, -70.0, 11.25)] {
            let up = outward(lat.to_radians(), lon.to_radians());
            let (east, north) = across(up);
            let axes = [east, north, up];
            let place = |i: usize, j: usize, h: f64| {
                let at = |k: usize| size * (k as f64 / 8.0 - 0.5);
                ((lat + at(i)).to_radians(), (lon + at(j)).to_radians(), h)
            };
            let (mut least, mut most) = ([f64::INFINITY; 3], [f64::NEG_INFINITY; 3]);
            for k in 0..162 {
                let (a, b, h) = place(k % 9, k / 9 % 9, if k < 81 { 0.0 } else { HIGHEST });
                let p = ecef(a, b, h);
                least = [0, 1, 2].map(|k| least[k].min(dot(p, axes[k])));
                most = [0, 1, 2].map(|k| most[k].max(dot(p, axes[k])));
            }
            let center = (0..3).fold([0.0; 3], |c, k| add(c, times(axes[k], 0.5 * (least[k] + most[k]))));
            let halves = [0, 1, 2].map(|k| 0.5 * (most[k] - least[k]));
            let (middle, radius, turned, wide, _) = globe.volume(center, length(halves), axes, halves);
            for k in 0..162 {
                let (a, b, h) = place(k % 9, k / 9 % 9, if k < 81 { 0.0 } else { HIGHEST });
                let d = sub(globe.at(a, b, h), middle);
                assert!((0..3).all(|k| dot(d, turned[k]).abs() <= wide[k]), "{size}: out of its box");
            }
            // (twice the Earth's size, so twice as big, and little more: 1.4 and 1.9 times that with the boxes' own heights)
            assert!(radius < 2.0 * 1.3 * length(halves), "{size}: {} times", radius / length(halves));
        }
    }
}
