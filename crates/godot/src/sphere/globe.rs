//! A sphere map's world (Globe: the cube's or the icosahedron's levels, the camera's point below and the map's
//! center) and a frame's plan of its levels for the shader (Planned). Out of sphere.rs (the code review's split of 16
//! December 2026), moved as it was.

use super::*;

/// A sphere map's world of either layout: the cube's (sphere_world) or the icosahedron's (sphere_ico), the same
/// functions of each, as the add-on calls its World's and IcoWorld's alike
pub(super) enum Globe {
    Cube(World),
    Ico(IcoWorld),
}

impl Globe {
    /// The world a map's text holds: the icosahedron's if the text starts with its layout's name, else the cube's
    pub(super) fn from_text(text: &str, rho: f64) -> Option<Globe> {
        if text.split_whitespace().next() == Some(ico::LAYOUT) {
            IcoWorld::from_text(text, rho).map(Globe::Ico)
        } else {
            World::from_text(text, rho).map(Globe::Cube)
        }
    }

    /// The layout's name (the add-on's World.layout)
    pub(super) fn layout(&self) -> &'static str {
        match self {
            Globe::Cube(_) => "cube",
            Globe::Ico(_) => ico::LAYOUT,
        }
    }

    /// The layout's shader for a motif
    pub(super) fn shader(&self, motif: Motif) -> &'static str {
        match (self, motif) {
            (Globe::Cube(_), Motif::Stars) => CUBE_SHADER,
            (Globe::Cube(_), Motif::Sierpinski) => CARPET_SHADER,
            (Globe::Ico(_), Motif::Stars) => ICO_SHADER,
            (Globe::Ico(_), Motif::Sierpinski) => GASKET_SHADER,
        }
    }

    /// The layout's tile pass's shader for a motif
    pub(super) fn tile_shader(&self, motif: Motif) -> &'static str {
        match (self, motif) {
            (Globe::Cube(_), Motif::Stars) => CUBE_TILES,
            (Globe::Cube(_), Motif::Sierpinski) => CARPET_TILES,
            (Globe::Ico(_), Motif::Stars) => ICO_TILES,
            (Globe::Ico(_), Motif::Sierpinski) => GASKET_TILES,
        }
    }

    /// n: N = 2^n units (a cube face's half, an icosahedron's edge), the sphere's radius rho N
    pub(super) fn n(&self) -> i64 {
        match self {
            Globe::Cube(w) => w.n,
            Globe::Ico(w) => w.n,
        }
    }

    /// The map units a unit
    pub(super) fn rho(&self) -> f64 {
        match self {
            Globe::Cube(w) => w.rho,
            Globe::Ico(w) => w.rho,
        }
    }

    /// 1 / R in map units (0 once below any float)
    pub(super) fn kappa(&self) -> f64 {
        match self {
            Globe::Cube(w) => w.kappa(),
            Globe::Ico(w) => w.kappa(),
        }
    }

    /// n(A), the anchor's normal in map axes
    pub(super) fn normal(&self) -> V3 {
        match self {
            Globe::Cube(w) => w.normal(),
            Globe::Ico(w) => w.normal(),
        }
    }

    pub(super) fn text(&self) -> String {
        match self {
            Globe::Cube(w) => w.text(),
            Globe::Ico(w) => w.text(),
        }
    }

    /// How far map point p is over the sphere (negative inside)
    pub(super) fn height(&self, p: V3) -> f64 {
        match self {
            Globe::Cube(w) => sphere::height(w, p),
            Globe::Ico(w) => ico::height(w, p),
        }
    }

    /// The unit direction from map point p toward the sphere's center
    pub(super) fn down(&self, p: V3) -> V3 {
        match self {
            Globe::Cube(w) => sphere::down(w, p),
            Globe::Ico(w) => ico::down(w, p),
        }
    }

    /// Where the way r from map point c meets the sphere, in shares of it (infinity: nowhere)
    pub(super) fn ray_hit(&self, c: V3, r: V3) -> f64 {
        match self {
            Globe::Cube(w) => sphere::ray_hit(w, c, r),
            Globe::Ico(w) => ico::ray_hit(w, c, r),
        }
    }

    /// A dive loop by 2^k (the world as it was if it can't)
    pub(super) fn dive(&mut self, k: usize) {
        match self {
            Globe::Cube(w) => sphere::dive(w, k),
            Globe::Ico(w) => ico::dive(w, k),
        }
    }

    pub(super) fn can_climb(&self, k: usize) -> bool {
        match self {
            Globe::Cube(w) => sphere::can_climb(w, k),
            Globe::Ico(w) => ico::can_climb(w, k),
        }
    }

    /// A climb loop by 2^k under map point p: the move of the map's origin before the loop (map units, at the old
    /// scale), or None
    pub(super) fn climb(&mut self, k: usize, p: V3) -> Option<V3> {
        match self {
            Globe::Cube(w) => sphere::climb(w, k, p),
            Globe::Ico(w) => ico::climb(w, k, p),
        }
    }

    /// The anchor onto the lattice point below map point p once it's more than reach units from it: the move of the
    /// map's origin, or None
    pub(super) fn recenter(&mut self, p: V3, reach: f64) -> Option<V3> {
        match self {
            Globe::Cube(w) => sphere::recenter(w, p, reach),
            Globe::Ico(w) => ico::recenter(w, p, reach),
        }
    }

    /// The plan of a motif for a camera at map point camera, over a planet if there's one (Plan::with_planet() of the
    /// stars or the carpet, IcoPlan::with_planet() of the stars or the gasket: without a planet, Plan::new() and
    /// Plan::<Carpet>::with_motif(), IcoPlan::new() and IcoPlan::<Gasket>::with_motif()) and its level rows
    /// (level_buffer()), or None where the add-on raises
    pub(super) fn plan(
        &mut self,
        motif: Motif,
        camera: V3,
        pixel_angle: f64,
        clip_end: f64,
        planet: Option<&Handoff>,
    ) -> Option<(Planned, Vec<[f32; 4]>)> {
        match (self, motif) {
            (Globe::Cube(w), Motif::Stars) => {
                let plan = Plan::<CubeStars>::with_planet(w, camera, pixel_angle, clip_end, planet)?;
                let rows = level_buffer(&plan)?;
                Some((Planned::Cube(plan), rows))
            }
            (Globe::Cube(w), Motif::Sierpinski) => {
                let plan = Plan::<Carpet>::with_planet(w, camera, pixel_angle, clip_end, planet)?;
                let rows = level_buffer(&plan)?;
                Some((Planned::Carpet(plan), rows))
            }
            (Globe::Ico(w), Motif::Stars) => {
                let plan = IcoPlan::<IcoStars>::with_planet(w, camera, pixel_angle, clip_end, planet)?;
                let rows = ico::level_buffer(&plan)?;
                Some((Planned::Ico(plan), rows))
            }
            (Globe::Ico(w), Motif::Sierpinski) => {
                let plan = IcoPlan::<Gasket>::with_planet(w, camera, pixel_angle, clip_end, planet)?;
                let rows = ico::level_buffer(&plan)?;
                Some((Planned::Gasket(plan), rows))
            }
        }
    }
}

/// A frame's plan of either layout and either motif (sphere_plan::Plan, sphere_ico::IcoPlan, of the stars or of the
/// layout's Sierpinski motif)
pub(super) enum Planned {
    Cube(Plan),
    Carpet(Plan<Carpet>),
    Ico(IcoPlan),
    Gasket(IcoPlan<Gasket>),
}

impl Planned {
    /// The shader's sphere rows for a frame (sphere_rows())
    pub(super) fn rows(&self, frame: &Frame) -> Vec<[f32; 4]> {
        match self {
            Planned::Cube(plan) => sphere_rows(plan, frame),
            Planned::Carpet(plan) => sphere_rows(plan, frame),
            Planned::Ico(plan) => ico::sphere_rows(plan, frame),
            Planned::Gasket(plan) => ico::sphere_rows(plan, frame),
        }
    }

    /// The anchor's fold G by rows (the cube's a signed permutation, the icosahedron's in floats)
    pub(super) fn fold(&self) -> [[f32; 3]; 3] {
        match self {
            Planned::Cube(plan) => plan.fold.map(|row| row.map(|x| x as f32)),
            Planned::Carpet(plan) => plan.fold.map(|row| row.map(|x| x as f32)),
            Planned::Ico(plan) => plan.fold.map(|row| row.map(|x| x as f32)),
            Planned::Gasket(plan) => plan.fold.map(|row| row.map(|x| x as f32)),
        }
    }

    /// Whether the planet is under the levels drawn (none of the motif's covers the view), and the first level walked
    /// (the motif's first, or the planet's handoff)
    pub(super) fn planet(&self) -> (bool, i64) {
        match self {
            Planned::Cube(plan) => (plan.on_planet, plan.first),
            Planned::Carpet(plan) => (plan.on_planet, plan.first),
            Planned::Ico(plan) => (plan.on_planet, plan.first),
            Planned::Gasket(plan) => (plan.on_planet, plan.first),
        }
    }

    /// The levels drawn, the finest level and the Newton steps of the anchor's and the corner's inverses
    pub(super) fn summary(&self) -> (usize, i64, (usize, usize)) {
        match self {
            Planned::Cube(plan) => (plan.levels.len(), plan.finest, plan.newton),
            Planned::Carpet(plan) => (plan.levels.len(), plan.finest, plan.newton),
            Planned::Ico(plan) => (plan.levels.len(), plan.finest, plan.newton),
            Planned::Gasket(plan) => (plan.levels.len(), plan.finest, plan.newton),
        }
    }
}

/// The point of the sphere straight below map point p (the add-on's surface_vector() from p), with no cancellation
pub(super) fn point_below(world: &Globe, p: V3) -> Option<V3> {
    let (h, d) = (world.height(p), world.down(p));
    let q = [0, 1, 2].map(|i| p[i] + h * d[i]);
    q.iter().all(|x| x.is_finite()).then_some(q)
}

/// The sphere's center, -R n(A) in map coordinates (the add-on's center_vector()), what zoom and orbit scale and turn
/// the drone about; None past float32's range (2^128 units deep), where Blender's drone couldn't be turned about it
/// either
pub(super) fn center(world: &Globe) -> Option<V3> {
    let radius = if world.n() < 1100 { ldexp(world.rho(), world.n()) } else { f64::INFINITY };
    let c = world.normal().map(|x| -radius * x);
    c.iter().all(|x| x.abs() <= f32::MAX as f64).then_some(c)
}
