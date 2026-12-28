//! A floor's records, kept by the engine: each level drawn (and whether it has an object) and each finished build still
//! to write, in the map units of the world it was built in, placed in today's map when the tick asks (where each world
//! is in this one's: World::place_of(), worked out once a world while today's stays).

use crate::below::{Places, World, WorldText};
use crate::chart::{Chart, V3};
use crate::mesh::Mesh;
use crate::settle::{self, Record};
use crate::smooth::Stop;
use std::collections::BTreeMap;

/// A level's record as built: its middle and the camera its outlines were cut for (its world's map units), its window
/// (its own units), how much of its colors it shows, whether it was built coarse, whether a bar holds its whole
/// window, whether it came out empty, the heights it's due again below (split, holds, urgent; its world's units) and
/// how many faces it has. settle::Record without the placing.
#[derive(Debug, Clone, PartialEq)]
pub struct Built {
    pub center: V3,
    pub camera: Option<V3>,
    pub window: f64,
    pub shown: f64,
    pub coarse: bool,
    pub cover: bool,
    pub empty: bool,
    pub split_height: Option<f64>,
    pub holds: Option<f64>,
    pub urgent: Option<f64>,
    pub faces: i64,
    /// A build made to hold (cell_floor's BuildAsk::held())
    pub held: Option<crate::settle::Held>,
    /// Where cells were left out for being too small where they are, till when that holds
    pub clear: Option<crate::own_reach::Clear>,
}

/// A level drawn as summary() lists it: (d, with an object or not, its world's text, how much of its colors it shows)
pub type Drawn = (i64, bool, WorldText, f64);

/// The levels drawn and the finished builds still to write, each with its world's text
#[derive(Debug, Default)]
pub struct Records {
    drawn: BTreeMap<i64, (bool, WorldText, Built)>,
    ready: BTreeMap<i64, (WorldText, Built)>,
}

impl Records {
    /// Level d drawn (with an object or not), built in the world of that text
    pub fn set_drawn(&mut self, d: i64, has_object: bool, world: impl Into<WorldText>, built: Built) {
        self.drawn.insert(d, (has_object, world.into(), built));
    }

    /// Level d drawn no more
    pub fn forget_drawn(&mut self, d: i64) {
        self.drawn.remove(&d);
    }

    /// Level d's build finished, still to write: built in the world of that text
    pub fn set_ready(&mut self, d: i64, world: impl Into<WorldText>, built: Built) {
        self.ready.insert(d, (world.into(), built));
    }

    /// Level d's finished build written or let go
    pub fn forget_ready(&mut self, d: i64) {
        self.ready.remove(&d);
    }

    /// Whether level d is drawn (with an object or not)
    pub fn is_drawn(&self, d: i64) -> bool {
        self.drawn.contains_key(&d)
    }

    /// Whether level d has a build, drawn or waiting to be
    pub fn is_built(&self, d: i64) -> bool {
        self.drawn.contains_key(&d) || self.ready.contains_key(&d)
    }

    /// The coarsest level drawn
    pub fn coarsest_drawn(&self) -> Option<i64> {
        self.drawn.keys().next().copied()
    }

    /// How far level d as drawn holds what's to be seen of it, round its middle (its own units)
    pub fn window(&self, d: i64) -> Option<f64> {
        self.drawn.get(&d).map(|(_, _, built)| built.window)
    }

    /// The levels drawn with an object, the finest first
    pub fn with_objects(&self) -> Vec<i64> {
        self.drawn.iter().rev().filter(|(_, (has_object, _, _))| *has_object).map(|(&d, _)| d).collect()
    }

    /// Level d's finished build written, showing shown of its colors: drawn from now on, with an object unless it came
    /// out empty. False if there's none.
    pub fn write(&mut self, d: i64, shown: f64) -> bool {
        let Some((world, mut built)) = self.ready.remove(&d) else { return false };
        built.shown = shown;
        self.drawn.insert(d, (!built.empty, world, built));
        true
    }

    /// Level d's colors rewritten to show shown of them (recolor())
    pub fn recolor(&mut self, d: i64, shown: f64) {
        if let Some((_, _, built)) = self.drawn.get_mut(&d) {
            built.shown = shown;
        }
    }

    /// Each level drawn (d, with an object or not, its world's text, how much of its colors it shows) and the levels
    /// whose builds wait to be written
    pub fn summary(&self) -> (Vec<Drawn>, Vec<i64>) {
        let drawn = self
            .drawn
            .iter()
            .map(|(&d, (has_object, world, built))| (d, *has_object, world.clone(), built.shown))
            .collect();
        (drawn, self.ready.keys().copied().collect())
    }

    /// Each level drawn from a build, for a test's stats line: its number, C if a bar holds its whole window, E if it
    /// came out empty, O if its tiles near the camera are outlined, and how many faces it has
    pub fn debug(&self) -> String {
        let levels: Vec<String> = self
            .drawn
            .iter()
            .map(|(d, (_, _, built))| {
                let flag = |on: bool, mark: &'static str| if on { mark } else { "" };
                format!(
                    "{d}{}{}{}:{}",
                    flag(built.cover, "C"),
                    flag(built.empty, "E"),
                    flag(built.camera.is_some(), "O"),
                    built.faces
                )
            })
            .collect();
        levels.join(" ")
    }

    /// How many levels are drawn and how many builds wait to be written
    pub fn counts(&self) -> (usize, usize) {
        (self.drawn.len(), self.ready.len())
    }

    /// Every record placed in today's map (here, its text; on a mesh whose faces split k x k a level, and its chart;
    /// places: where each world is in today's, the owner's):
    /// the levels drawn as (d, has_object, record) and the builds to write as (d, record), each level's least first, as
    /// settle::decide() takes them. Each world's place is kept while today's stays; a world's text the mesh can't
    /// place is an error (Stop::Bad), and the chart's needs come back first (Stop::Need).
    #[allow(clippy::type_complexity)]
    pub fn placed(
        &self,
        places: &mut Places,
        mesh: &Mesh,
        chart: &Chart,
        k: i64,
        here_text: &str,
        here: &World,
    ) -> Result<(Vec<(i64, bool, Record)>, Vec<(i64, Record)>), Stop> {
        let mut place = |world: &WorldText, built: &Built| -> Result<Record, Stop> {
            let (offset, scale) = places.place(mesh, chart, k, here_text, here, world)?;
            let at = |p: V3| [offset[0] + scale * p[0], offset[1] + scale * p[1], offset[2] + scale * p[2]];
            Ok(Record {
                center: at(built.center),
                camera: built.camera.map(at),
                scale,
                window: built.window,
                shown: built.shown,
                coarse: built.coarse,
                cover: built.cover,
                empty: built.empty,
                split_height: built.split_height,
                holds: built.holds,
                urgent: built.urgent,
                faces: built.faces,
                held: built.held.map(|held| crate::settle::Held {
                    from: at(held.from),
                    camera: at(held.camera),
                    ..held
                }),
                clear: built.clear.map(|clear| clear.placed(at)),
            })
        };
        let mut drawn = Vec::with_capacity(self.drawn.len());
        for (&d, (has_object, world, built)) in &self.drawn {
            drawn.push((d, *has_object, place(world, built)?));
        }
        let mut ready = Vec::with_capacity(self.ready.len());
        for (&d, (world, built)) in &self.ready {
            ready.push((d, place(world, built)?));
        }
        Ok((drawn, ready))
    }

    /// The floor's tick decided from the records kept (placed()), as settle::decide() decides it
    #[allow(clippy::too_many_arguments)]
    pub fn decide(
        &self,
        places: &mut Places,
        mesh: &Mesh,
        chart: &Chart,
        k: i64,
        here_text: &str,
        here: &World,
        tick: &settle::Tick,
        tunables: &settle::Tunables,
        jobs: &[i64],
    ) -> Result<settle::Decided, Stop> {
        let (drawn, ready) = self.placed(places, mesh, chart, k, here_text, here)?;
        Ok(settle::decide(tick, tunables, drawn, ready, jobs))
    }
}

impl Records {
    /// Every world a record was built in (their texts)
    pub fn worlds(&self) -> impl Iterator<Item = &WorldText> {
        self.drawn.values().map(|(_, world, _)| world).chain(self.ready.values().map(|(world, _)| world))
    }
}
