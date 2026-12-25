//! What a host draws a Mandelbrot floor by: a reference orbit of [`References`]' with its skip-ahead tables, the long
//! work on them (a spare reference, 15 to 50 ms, and the tables, up to 10 ms) on threads of its own, so a frame has none
//! of it. What was drawn by before is drawn by until the next is whole: it still holds then, a reference further out
//! than it may be being replaced at once ([`Handover::Replaced`]), and tables made at another scale holding for offsets
//! up to their own `c_max` (a pixel further out only skips less).

use super::{Fixed, Handover, MAX_ITERATIONS, Orbit, References, skip_tables};
use crate::threads::Ahead;
use std::sync::Arc;

/// Skip-ahead tables ([`skip_tables`]) as a host's textures take them
pub struct Skips {
    /// The view's scale they were made at (complex units a drone height), and the offsets of c from the reference's they
    /// hold for
    pub units_per_height: f64,
    pub c_max: f64,
    /// [`super::SkipTables`]' numbers; no levels where the orbit is too short for any
    pub levels: usize,
    pub count: usize,
    pub span: usize,
    pub rows: usize,
    pub max_log_r: f64,
    /// Its factors (four float32 a texel) and log2 of its radii (one), rows of [`super::SKIP_WIDTH`] texels, in this
    /// machine's byte order
    pub ab: Vec<u8>,
    pub log_r: Vec<u8>,
}

impl Skips {
    /// For offsets up to reach drone heights at this scale
    pub fn made(orbit: &Orbit, units_per_height: f64, reach: f64) -> Skips {
        let c_max = reach * units_per_height;
        let bytes = |floats: &[f32]| floats.iter().flat_map(|x| x.to_ne_bytes()).collect::<Vec<u8>>();
        match skip_tables(&orbit.values, c_max).filter(|_| c_max > 0.0) {
            Some(tables) => Skips {
                units_per_height,
                c_max,
                levels: tables.levels,
                count: tables.count,
                span: tables.span,
                rows: tables.rows,
                max_log_r: tables.max_log_r,
                ab: bytes(&tables.ab),
                log_r: bytes(&tables.log_r),
            },
            None => Skips {
                units_per_height,
                c_max,
                levels: 0,
                count: 0,
                span: 0,
                rows: 0,
                max_log_r: super::NO_RADIUS,
                ab: Vec::new(),
                log_r: Vec::new(),
            },
        }
    }
}

/// What's to be drawn by from now: a reference (the one before, or another) and, unless it goes without, its tables
pub struct Made {
    pub orbit: Arc<Orbit>,
    pub skips: Option<Skips>,
}

/// A floor's references, and the one of them drawn by
#[derive(Default)]
pub struct Drawing {
    pub references: References,
    /// A spare reference being iterated ([`References::next_spare`])
    spare: Option<Ahead<Orbit>>,
    /// The orbit drawn by, and the units a height its tables were made at, if it has any
    shown: Option<(Arc<Orbit>, Option<f64>)>,
    /// Tables being made, and the orbit they're for: the next reference, or the shown one at another scale
    making: Option<Ahead<(Arc<Orbit>, Skips)>>,
}

impl Drawing {
    /// A frame's update ([`References::update_stepping`]), with skip-ahead tables for offsets up to reach drone heights
    /// (None: without), made again once the view has zoomed a factor of 2 either way: zoomed in they'd hold, but jump
    /// less than they could. Says what became of the reference, and what's to be drawn by from now where that changed.
    pub fn update(
        &mut self,
        below: &Fixed,
        units_per_height: f64,
        max_iterations: usize,
        orbit_steps: usize,
        reach: Option<f64>,
    ) -> (Option<Handover>, Option<Made>) {
        if let Some(orbit) = Ahead::taken(&mut self.spare) {
            self.references.offer(orbit);
        }
        let change = self.references.update_stepping(below, units_per_height, max_iterations, orbit_steps);
        if self.references.spare_wanted && self.spare.is_none() {
            let mut orbit = References::next_spare(below, units_per_height, max_iterations);
            // (no thread to be had: the reference is replaced at once when it has to be)
            self.spare = Ahead::begin("er spare orbit", move || {
                orbit.step(MAX_ITERATIONS + 1);
                orbit
            });
        }
        let Some(latest) = self.references.reference.clone() else { return (change, None) };
        if change == Some(Handover::Replaced) {
            self.making = None;
            let skips = reach.map(|reach| Skips::made(&latest, units_per_height, reach));
            return (change, Some(self.show(latest, skips)));
        }
        let mut made = Ahead::taken(&mut self.making).map(|(orbit, skips)| self.show(orbit, Some(skips)));
        if self.making.is_some() {
            return (change, None);
        }
        let near = |made_at: f64| (0.5..2.0).contains(&(units_per_height / made_at));
        let (shown, scale) = self.shown.as_ref().map_or((None, None), |(orbit, scale)| (Some(orbit), *scale));
        let another = !shown.is_some_and(|shown| Arc::ptr_eq(shown, &latest));
        match reach {
            Some(reach) if another || !scale.is_some_and(near) => {
                let orbit = latest.clone();
                self.making = Ahead::begin("er skip tables", move || {
                    let skips = Skips::made(&orbit, units_per_height, reach);
                    (orbit, skips)
                });
                // (no thread to be had: here)
                if self.making.is_none() {
                    let skips = Skips::made(&latest, units_per_height, reach);
                    made = Some(self.show(latest, Some(skips)));
                }
            }
            None if another => made = Some(self.show(latest, None)),
            _ => {}
        }
        (change, made)
    }

    fn show(&mut self, orbit: Arc<Orbit>, skips: Option<Skips>) -> Made {
        self.shown = Some((orbit.clone(), skips.as_ref().map(|skips| skips.units_per_height)));
        Made { orbit, skips }
    }

    /// The orbit drawn by
    pub fn shown(&self) -> Option<&Arc<Orbit>> {
        self.shown.as_ref().map(|(orbit, _)| orbit)
    }

    /// Whether tables are being made
    pub fn making(&self) -> bool {
        self.making.is_some()
    }
}
