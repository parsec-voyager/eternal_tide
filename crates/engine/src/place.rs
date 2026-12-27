//! Where a map is in a fractal, exactly, at any depth: what every fractal map keeps between frames, however it's drawn (the
//! solid fractals, [`crate::march`]; the maps made of copies of themselves, [`crate::copies`]).
//!
//! A map point p is at center + unit p ([`Place`]): the center in fixed point, with as many bits as the dive is deep, the
//! unit a mantissa and an exponent ([`Wide`]). The drone's pose is float64 in map units, and auto scale keeps the drone's
//! size in step with how far the surface is, so a dive makes it ever smaller. Whenever its scale leaves [`LOW`]..[`HIGH`]
//! the host scales the world by [`LOOP`] or one over it about the drone, which lands on the map's origin, its pose, the
//! place and whatever was worked out about the last camera together ([`loop_due`], [`Place::scale`]): the numbers stay near
//! 1 however deep it flies, and nothing in view moves. A power of two changes no unit's digits, whatever the fractal's own
//! scales are, and no direction is ever turned.

use crate::chart::V3;
use crate::mandelbrot::{decimal, float_parts, frexp, shifted, to_float};
use dashu::base::{BitTest, UnsignedAbs};
use dashu::integer::IBig;
use serde_json::{Value, json};

/// The drone's scale is kept between LOW and HIGH map units a meter by scaling the world LOOP times or 1 / LOOP times
/// about the drone
pub const LOW: f64 = 1.0 / LOOP;
pub const HIGH: f64 = LOOP;
pub const LOOP: f64 = 256.0;
/// A drone this many of its own meters from the map's origin has the origin moved to it (a flight let go of the
/// fractal: its floats' digits)
pub const AWAY: f64 = 1.0e6;

/// How many times bigger the world is due to be made about a drone of this scale at the map point p: LOOP or 1 / LOOP,
/// 1 to move the map's origin to it alone (None: neither yet)
pub fn loop_due(scale: f64, p: V3) -> Option<f64> {
    if scale < LOW {
        Some(LOOP)
    } else if scale > HIGH {
        Some(1.0 / LOOP)
    } else if p.iter().any(|x| x.abs() > AWAY * scale) {
        Some(1.0)
    } else {
        None
    }
}

/// Fixed point bits a place has beyond what tells apart points a map unit apart: a float64's worth, and room for the
/// rounding of an orbit's steps to grow along it
pub const MARGIN: i64 = 96;
/// The most bits a saved place's numbers may have, and halvings or doublings its unit: past any flight's (a day at 16
/// halvings a second is a twelfth of them), and 2 MB a number. What says more is broken, or a stranger's: a spectator
/// takes its pilot's place from the network
pub const MOST_BITS: i64 = 1 << 24;
/// The same of a place in a solid fractal ([`Place::from_state`]): its halvings. A frame there goes through as many
/// rounds, each in numbers as long: at so many it takes a tenth of a second to a whole one, so its pilot gets no farther,
/// and at eight times as many a spectator who took it from a stranger was gone for good
const DEEPEST: i64 = 1 << 13;

/// A number whose size no float may hold: value 2^exponent
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Wide {
    pub value: f64,
    pub exponent: i64,
}

impl Wide {
    pub fn new(value: f64, exponent: i64) -> Wide {
        let (mantissa, more) = frexp(value);
        Wide { value: mantissa, exponent: exponent + more }
    }

    /// A fixed point number of bits
    pub fn of(x: &IBig, bits: i64) -> Wide {
        let size = x.unsigned_abs().bit_len() as i64;
        Wide::new(to_float(x, size), size - bits)
    }

    pub fn times(self, k: f64) -> Wide {
        Wide::new(self.value * k, self.exponent)
    }

    /// This many of another
    pub fn by(self, other: Wide) -> Wide {
        Wide::new(self.value * other.value, self.exponent + other.exponent)
    }

    /// This one over another
    pub fn over(self, by: Wide) -> Wide {
        Wide::new(self.value / by.value, self.exponent - by.exponent)
    }

    /// As a float: 0 or an infinity past its range
    pub fn float(self) -> f64 {
        if self.exponent < -1070 {
            return 0.0;
        }
        crate::numbers::ldexp(self.value, self.exponent.min(2000))
    }

    /// A fixed point number of bits over this one, as a float (an infinity past its range)
    pub fn under(self, x: &IBig, bits: i64) -> f64 {
        to_float(x, bits + self.exponent.clamp(-(1 << 40), 1 << 40)) / self.value
    }

    /// Whether it's no more than another
    pub fn at_most(self, other: Wide) -> bool {
        self.over(other).float() <= 1.0
    }

    /// Another number in this one's power of two
    pub fn share(self, other: Wide) -> f64 {
        Wide { value: other.value, exponent: other.exponent - self.exponent }.float()
    }

    pub fn log2(self) -> f64 {
        self.value.log2() + self.exponent as f64
    }
}

/// Where the map is in the fractal, exactly: a map point p is at center + unit p, the center in fixed point, the unit
/// (the fractal's own a map unit) as a mantissa and an exponent
#[derive(Clone, Debug)]
pub struct Place {
    pub center: [IBig; 3],
    pub bits: i64,
    pub unit: Wide,
}

impl Place {
    /// The bits a place needs at a unit's size
    pub(crate) fn bits_at(unit: Wide) -> i64 {
        MARGIN + ((-unit.log2()).ceil() as i64).max(0)
    }

    /// From decimal strings, exact to their last digit
    pub fn new(center: [&str; 3], unit: f64) -> Result<Place, String> {
        if !(unit > 0.0 && unit.is_finite()) {
            return Err(format!("the unit: {unit}"));
        }
        let unit = Wide::new(unit, 0);
        let digits = center.iter().map(|c| c.len()).max().unwrap_or(0) as i64;
        let bits = Place::bits_at(unit).max(4 * digits + MARGIN);
        let [x, y, z] = center.map(|c| decimal(c, bits));
        Ok(Place { center: [x?, y?, z?], bits, unit })
    }

    /// The center as floats
    pub fn floats(&self) -> V3 {
        self.center.each_ref().map(|x| to_float(x, self.bits))
    }

    /// Where a map point is, in the place's bits
    pub fn at(&self, p: V3) -> [IBig; 3] {
        let (mantissa, power) = float_parts(self.unit.value);
        std::array::from_fn(|k| {
            let (along, its) = float_parts(p[k]);
            &self.center[k] + shifted(&(&mantissa * along), power + its + self.unit.exponent + self.bits)
        })
    }

    /// The map scaled by k about pivot, which lands on the map's origin: every point of the fractal is where it was
    pub fn scale(&mut self, k: f64, pivot: V3) {
        let center = self.at(pivot);
        self.unit = self.unit.times(1.0 / k);
        let bits = Place::bits_at(self.unit);
        (self.center, self.bits) = (center.map(|x| shifted(&x, bits - self.bits)), bits);
    }

    /// The place as a follower takes it and a flight's world is saved (from_state()): exact
    pub fn state(&self) -> Value {
        json!({
            "center": self.center.each_ref().map(|c| format!("{c:x}")), "bits": self.bits,
            // (the shortest text that reads back as the same float)
            "unit": self.unit.value.to_string(), "exponent": self.unit.exponent,
        })
    }

    pub fn from_state(state: &Value) -> Result<Place, String> {
        Place::read(state, DEEPEST)
    }

    /// from_state(), of a place so many halvings down (or doublings up) at the most
    pub(crate) fn read(state: &Value, deepest: i64) -> Result<Place, String> {
        let part = |k: usize| -> Result<IBig, String> {
            let text = state.get("center").and_then(|c| c.get(k)).and_then(Value::as_str);
            let text = text.ok_or("the center: not three numbers")?;
            IBig::from_str_radix(text, 16).map_err(|_| format!("the center: {text} isn't a number"))
        };
        let whole =
            |key: &str| state.get(key).and_then(Value::as_i64).ok_or_else(|| format!("{key}: not a whole number"));
        let value = state.get("unit").and_then(Value::as_str).ok_or("unit: missing")?;
        let value: f64 = value.parse().map_err(|_| format!("unit: {value} isn't a number"))?;
        let (bits, exponent) = (whole("bits")?, whole("exponent")?);
        let center = [part(0)?, part(1)?, part(2)?];
        // (the bits follow from the unit at the next change of scale; till then a map's file may have given it more)
        if !(0.5..1.0).contains(&value) || !(0..2 * deepest).contains(&bits) || !(-deepest..deepest).contains(&exponent)
        {
            return Err(format!("a unit {value} 2^{exponent}, {bits} bits"));
        }
        Ok(Place { center, bits, unit: Wide { value, exponent } })
    }
}
