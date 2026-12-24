//! Places a host has marked in the map (ErSurfaceMap.mark_places(), the first lesson's arches), carried from world to
//! world as the drone is, however deep it dives past them or far off it flies.

use eternal_return_engine::chart::V3;
use eternal_return_flight::drone::FAR;

/// A marked place and a radius, each `e^log` of these units of the map's: in a dive the units shrink with the drone and
/// what's left behind grows out of a float's range (about 1,000 worlds down), so past LARGE its size goes into the log
#[derive(Clone, Copy, Debug)]
pub struct Mark {
    place: V3,
    radius: f64,
    log: f64,
}

const LARGE: f64 = 1e100;

fn length(v: V3) -> f64 {
    v.iter().map(|x| x * x).sum::<f64>().sqrt()
}

impl Mark {
    pub fn new(place: V3, radius: f64) -> Mark {
        Mark { place, radius, log: 0.0 }
    }

    /// Into the world whose places are `offset + scale * place` (map units)
    pub fn rescale(&mut self, offset: V3, scale: f64) {
        let step = offset.map(|x| x * (-self.log).exp());
        self.place = [0, 1, 2].map(|a| step[a] + scale * self.place[a]);
        self.radius *= scale;
        let size = length(self.place).max(self.radius);
        // (back into the units once it's in their range, as it was: only its own place in them is a sum's again)
        let log = if self.log + size.ln() > LARGE.ln() { self.log + size.ln() } else { 0.0 };
        if log != self.log {
            let by = (self.log - log).exp();
            (self.place, self.radius, self.log) = (self.place.map(|x| x * by), self.radius * by, log);
        }
    }

    /// Where it is from `camera` (map units) and its radius, held within FAR, the way to it and how wide it looks kept
    /// (Godot's floats)
    pub fn from(&self, camera: V3) -> (V3, f64) {
        let from = [0, 1, 2].map(|a| self.place[a] - camera[a] * (-self.log).exp());
        let size = length(from).max(self.radius);
        let by = if size.ln() + self.log > FAR.ln() { FAR / size } else { self.log.exp() };
        (from.map(|x| x * by), self.radius * by)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn near(a: (V3, f64), b: (V3, f64), share: f64) -> bool {
        let size = length(b.0).max(b.1);
        (0..3).all(|k| (a.0[k] - b.0[k]).abs() <= share * size) && (a.1 - b.1).abs() <= share * size
    }

    #[test]
    fn a_mark_is_where_it_was_after_a_dive_past_any_float() {
        let (began, camera) = (([3.0, -110.0, -160.0], 62.85), [0.1, 0.2, 0.3]);
        let mut mark = Mark::new(began.0, began.1);
        let first = mark.from(camera);
        let steps = [([0.3, -0.7, 0.2], 1.9), ([-0.4, 0.1, 0.9], 5.8), ([0.0, 0.5, -0.6], 3.1)];
        // 3,000 worlds down (10^1500), and up again by the same way
        for n in 0..3000 {
            let (offset, scale) = steps[n % 3];
            mark.rescale(offset, scale);
            let (at, radius) = mark.from(camera);
            assert!(length(at).max(radius) <= 1.0001 * FAR && length(at) > 0.0 && radius > 0.0, "{n}: {at:?} {radius}");
        }
        // (from down there it looks as wide as it would from the middle of the world it's in)
        let (at, radius) = mark.from(camera);
        assert!((length(at) - length(mark.place) * radius / mark.radius).abs() < 1e-9 * length(at));
        for n in (0..3000).rev() {
            let (offset, scale) = steps[n % 3];
            mark.rescale(offset.map(|x| -x / scale), 1.0 / scale);
        }
        assert!(near(mark.from(camera), first, 1e-9), "{:?}, was {first:?}", mark.from(camera));
    }

    #[test]
    fn a_mark_far_off_keeps_its_way_and_how_wide_it_looks() {
        let mark = Mark::new([0.0, 6e40, -8e40], 1e40);
        let (at, radius) = mark.from([0.0; 3]);
        assert!(near((at, radius), ([0.0, 0.6 * FAR, -0.8 * FAR], 0.1 * FAR), 1e-12), "{at:?} {radius}");
    }
}
