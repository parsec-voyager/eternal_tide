//! What every surface map's floor is built and drawn by, the same on all of them: a map's file has them too (its
//! "constants", and its frames'), so that a map written before one changed is flown as it was, and a map handed over
//! without them (Blender's) takes these ([`crate::complete`]).

use crate::FRESH;
use crate::frames;
use eternal_return_engine::sphere_pieces::GLOBAL_POINTS;
use serde_json::{Value, json};

/// The finest levels fade in in this many steps: each step writes every corner's color again and sends the mesh to the
/// GPU again, and with FADE_GRAIN, three or four levels fading in at once in a dive came to 70 a second, more than one
/// a tick
const FADE_STEPS: f64 = 8.0;
/// What a level's fade is rounded to before that
const FADE_GRAIN: f64 = 32.0;
/// A level's fade step changes only once its fade is this share of a step past the step's edge
const FADE_HOLD: f64 = 0.25;
/// How much of the view round them a level's bars fill, against the 3D frames' pieces: the same, both are what's
/// missing where they'd be
const INK: f64 = 1.0;
/// A curved level built for a drone STALE_HEIGHT times higher than it is now is built again before what's merely due,
/// at this share of what it'd be worth missing: at its full worth, the 30-odd coarse levels of a dive, each crossing it
/// in turn, kept the workers from the finer levels, which came undrawn
const URGENT_SHARE: f64 = 0.1;
const STALE_HEIGHT: f64 = 64.0;
/// What a build is worth that leaves nothing missing (cut finer for a nearer camera, outlines moved, trimmed), as a
/// share of the view. This small because at 0.1, hovering on the Penrose torus, some twenty coarse levels came due at
/// once, each worth a tenth of the whole view, and the finer levels not drawn at all, their discs a few percent of it,
/// waited behind them in nine ticks of ten. Nothing left missing comes after anything that is.
const REFRESH: f64 = 0.001;
/// The view's reach over the surface, drone heights round the point below (it looks ahead and down)
const VIEW_REACH: f64 = 1.5;
/// How fast a build's worth falls off with how long it is till it's wanted (s), past the soonest it can land
const URGENCY_TIME: f64 = 0.25;
/// A level is built for a window this much wider than its own, and again once the view reaches past it
const BUILD_SLACK: f64 = 1.4;
/// A built window is built again once it's this many times wider than a build now would make it (the drone has shrunk
/// under it). Kept, a level built when it was small on screen kept all its bars out to far past the view as the drone
/// dived on, every level ever drawn (580k faces 36 loops down); and its corners are float32 from its middle, so they'd
/// be a growing share of the drone's height off.
const OVERBUILT: f64 = 4.0;
/// A level whose bars were cut into pieces is built again once the drone's height is this share of what it was: its
/// pieces were cut for that distance, and nearer, their sag grew past the push between layers, so a coarse bar poked up
/// through finer levels until its next build (a dive on the icosphere: 4.5% of pixels at once)
const SPLIT_FOLLOW: f64 = 0.7;
/// ... and its bars are cut for a drone this much lower than it is: diving, a level cut for the drone's height was due
/// again at every 30% of it, most of a dive's builds (532 of 790 on the Penrose sphere), and cut for half of it, each
/// holds three times as far down
const SPLIT_AHEAD: f64 = 0.5;
/// Bars are cut near the camera into pieces about their distance from it across, down to this share of the drone's
/// height
const SPLIT_TILE: f64 = 0.5;
/// A polygon is cut once it's more than this many times bigger than its distance from the middle (or the tile's size
/// near it)
const SPLIT_RATIO: f64 = 4.0;
/// A tick writes at most this many faces of finished builds and recolored levels, and one mesh however big: writing a
/// level's mesh is half a millisecond, and then Blender evaluates it and sends it to the GPU before the next picture (a
/// few ms for a level of 10,000 faces). A dive writes some 30 a second, and the frames two of them fell on were the
/// ones dropped. The rest wait a tick or two. Builds are some 6,000 faces, so 2,000 wrote one a tick, and in a fast
/// glide up to 31 finished builds waited to be written.
const WRITE_FACES: f64 = 20000.0;
/// How many cells either way of a root a face's grid may reach
const CELL_REACH: i64 = 1024;
/// A coarse level is re-rooted at a tile near the drone once its tiles are further than this from their root (its
/// places are good to about 1e-16 of the distance to the root)
const COARSE_COEF: i64 = 16;
/// A coarse level's box reaches this many times its half side, at its corners
const BOX_CORNER: f64 = std::f64::consts::SQRT_2;
/// A coarse level's bar covers its box if it holds a disk this share of the box's half side (its cut corners are mapped
/// back onto the face, a hair off the box's planes)
const COVER_SHARE: f64 = 0.999;
/// A bar piece strays from its face by at most this share of its distance from the camera: with the floor's own, well
/// inside the push between layers
const BAR_FLATNESS: f64 = 2e-3;
/// Layers drawn on one surface (the levels, finer on top, and the plain surface under them all) are kept in order by
/// scaling each about the camera by this much more than the one over it: a share of their distance along its rays,
/// which across the surface is that share of the camera's height over it. A flat piece of a curved layer stands off the
/// surface toward the camera by its sag wherever the surface curves up toward the camera (a bowl's, a tube's inner
/// bend), and seen almost edge-on (gliding, the far wall of a bend) a sag of a thousandth of its distance was hundreds
/// of times the push across it: coarse bars stood up through the finer levels as slabs over the camera's height (the
/// knot). So a piece may stand toward the camera by at most PUSH_SHARE of the push across the surface; sagging away
/// from it never shows, so a convex surface's pieces stay as long as they were.
pub const PUSH_STEP: f64 = 100_000.0 / 16_777_216.0;
const PUSH_SHARE: f64 = 0.5;
/// ... the camera's height over a piece's plane counted as at least this share of the drone's, and as at least the sine
/// of this angle (degrees) times the piece's distance: toward a horizon it falls to nothing, and so would the pieces'
/// length, but a piece seen that nearly edge-on is a sliver a pixel or so tall, whatever's over or under it (the knot's
/// tube seen along its curve: coarse pieces halved 16 times over and still short, every build some 4 times as long)
const PUSH_LEAST_HEIGHT: f64 = 0.25;
const PUSH_LEAST_ANGLE: f64 = 1.0;
/// The map's origin moves under the drone once the drone is this many units from it, or this many of its heights over
/// the surface
const RECENTER_UNITS: f64 = 4.0;
const RECENTER_HEIGHTS: f64 = 2.0;
/// How long a tick may spend building levels of the 3D frames (s); a level not built in time waits for the next tick
const FRAMES_BUDGET: f64 = 0.004;

/// The floor's constants, as a map's file has them ("constants")
pub fn floor() -> Value {
    let least_angle = PUSH_LEAST_ANGLE.to_radians().sin();
    json!({
        "tunables": [FADE_STEPS, FADE_GRAIN, FADE_HOLD, INK, URGENT_SHARE, REFRESH, VIEW_REACH, URGENCY_TIME,
                     BUILD_SLACK, OVERBUILT, SPLIT_FOLLOW, WRITE_FACES],
        "fade_grain": FADE_GRAIN, "fade_steps": FADE_STEPS, "cell_reach": CELL_REACH, "coarse_coef": COARSE_COEF,
        "box_corner": BOX_CORNER, "cover_share": COVER_SHARE,
        "measures": [BAR_FLATNESS, PUSH_SHARE, PUSH_STEP, PUSH_LEAST_HEIGHT, least_angle, SPLIT_AHEAD],
        "split_ahead": SPLIT_AHEAD, "split_tile": SPLIT_TILE, "split_ratio": SPLIT_RATIO, "stale_height": STALE_HEIGHT,
        "push_step": PUSH_STEP, "fresh": FRESH, "recenter_units": RECENTER_UNITS,
        "recenter_heights": RECENTER_HEIGHTS,
    })
}

/// The 3D frames' constants, as a map's file has them (its frames' "constants")
pub fn frames() -> Value {
    json!({
        "build_budget": FRAMES_BUDGET, "loops_stale": frames::LOOPS_STALE, "ink": frames::INK,
        "lead_most": frames::LEAD_MOST, "cost_first": frames::COST_FIRST, "level_batch": frames::BATCH,
        "rising_late": frames::RISING_LATE, "global_points": GLOBAL_POINTS,
        "first_reach": crate::frames_ground::FIRST_REACH, "level_cells": frames::LEVEL_CELLS,
        "climb_lead": frames::CLIMB_LEAD, "views_least": frames::VIEWS_LEAST, "views_most": frames::VIEWS_MOST,
        "shell_step": frames::SHELL_STEP, "overbuilt": frames::OVERBUILT,
    })
}
