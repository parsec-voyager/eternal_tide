# Flight features

What the drone's flight features do, in the core (`crates/core/src/features.rs`) for any host: the brake, auto scale,
the scale and zoom controls, lens clip, stop at surface, tidal lock, gravity, orbit, wrap, loop, and the HUD's
readouts. They were the add-on's first, in its own Python, and flights recorded from it then are still what the core is
checked against (`vectors/features/`, `spec/vectors.md`). Since December 2026 the add-on flies by the core like any
other host.

## What goes in and out

- **Pose** (the host's to keep): the drone camera's `position` (world or map units, f64), the drone's `orientation`
  (w, x, y, z, in the world's axes), the physics' `frame` (the add-on's Drone object's rotation: the physics flies in
  its axes; tidal lock and orbit turn it, so the velocity and the way auto leveling levels turn with the drone; a host
  with no such object, Godot, starts it as the drone is turned, so level is the view a flight starts with), and
  `scale` (world units a drone meter).
- **DroneState**: the physics' velocity (world axes, drone meters a second); its position and orientation are unused.
- **Controls**, each frame: the flight's commands (`spec/rates.md`), the scale, zoom, lens clip and brake controls as
  factors a second (1 at rest: `convert_control`, the add-on's `controls.convert_control`), and the orbit switch's
  position (0 to 1: `control_position`).
- **Settings**: the scene's (the add-on's `control_settings`, its physics, and its camera's rotation on the drone and
  tilt). The scale's limits and the loop are settings (see "A float64 host").
- **Surroundings**, the host's answers: `measure(p)`, the selected object from the camera at p (a `Target`: its
  origin, the nearest point of its surface if the host has one, whether it's always measured to its surface, its
  rotation, which selection it is), or nothing selected; `crossing(a, b)`, whether a move crosses its surface (the
  signed distances of a and b from it); `close()`, how near the surface the drone is too big for its place, on a map
  whose camera is made to fit there (below); `floor(p)`, how near any surface the drone may come (a float32 host's
  precision, selected or not).
- Out: the pose, the clip planes (`clip_start`, `clip_end`, world units), the readouts, and `shown()`, the pose to
  draw.

## Time

The features step in fixed `STEP`s of 0.01 s (the add-on's modal tick), whatever the host's frame rate; a frame's time
is capped at `MOST_FRAME` (0.1 s). The host draws `shown()`: the pose between the last two steps by how far the frame
got toward the next (positions in a straight line, the scale by the same share of its ratio, turns the shorter way; an
orbit's step along its arc about the pivot, whose straight line passes under a big globe's surface).
`shown_velocity()` is the velocity at that same moment, for a host that records the flight at its frames.
A jump (a wrap, a loop, the host's own rescale) moves the pose a step ago with it, so nothing streaks across.

## One step, in the add-on's order

1. **Brake**: with no thrust and Auto Brake on, or the brake control held, the air thickens by (factor x 100) a second,
   up to `MAX_DRAG`; the scene's air again once it lets go.
2. **Physics** (`spec/physics.md`) in the frame's axes, gravity's pull as the last step left it (with nothing selected,
   down the frame's Z at its strength); the move is scaled into world units by the drone's scale. While orbiting
   (the switch on, something selected as of the last step) only the throttle flies: orbit turns the drone itself.
   **Too big for its place**, the drone is a point, that only what's in the way of its move is anything to: where the
   step before left it nearer the selected surface than `close` (in its own meters: where a near plane its own size
   would cut the surface), or anywhere with auto scale off.
   With auto scale on it nears that, met at any slant, as a drone of the size that just fits that far off it would
   (the move times the way to it / `close`, by no more than auto scale's most of the way a step), and once that's nearer
   than `close` it's made as much smaller (after step 9, which leaves it its size there): it's never stopped, and never
   flies through. It keeps its velocity. While it nears something it stays in step with that, so shrinking it by hand
   slows it at once. With nothing in its way it keeps its size and its speed. But where a step ends nearer anything
   than 1% of `close` it's made as small as it takes for that to be 1%, and the step is halved till it ends at least half
   as far off as it began, or as that 1%. Where the scale's lower limit doesn't let it be as small as all that (a scene
   that doesn't loop), it's stopped as with auto scale off. The way it nears with the zoom control held isn't owed to
   auto scale as that's let go.
   With auto scale off, what's in its way stops it: 5% of `close` off its surface, or 5% of the way
   across to what's opposite where that's less, and no further off than what's beside it there (where it is, if that's
   nearer). The speed into the surface is removed, and as much of the speed along it (so straighter on than 45 degrees
   it stops there); the rest of the move goes on along it as slowed, for up to 4 surfaces. A step that ends nearer the
   surface than 1% of `close` goes only as far as it's no nearer than that, or from a place as narrow as that (the drone
   grown there) than 5% of how near it began. So a drone of any size goes through any gap and from wall to wall, and stops at what it flies
   into, and doesn't end in a fractal's ever smaller holes.
   One selected inside the object (`close` told, and nothing to `measure`), into which it flew with nothing selected, or
   in a crack of it (between two surfaces less than 10% of `close` from each other, or on one), is stopped by nothing
   till it's out and no longer too big for its place.
3. **The host's floor**: no nearer the surface than `floor` allows, the speed into it removed.
4. **Measure** the selected object. Nothing selected: the scale control (unbounded) and zoom (about the camera: the
   add-on's selection falls back to the drone camera), then lens clip, wrap about the world's origin (or the Pivot),
   and the readouts; a scale outside its limits brought within them. Nothing else.
5. **Stop at surface** (with auto scale, but not where the drone is too big for its place): a step that crossed the surface auto scale measures to (the host's `crossing`
   with its To Surface or on a surface map; a plane with Split Axes on one axis) goes back to halfway to it, no
   nearer than half the lower bound (`default_clip_start` x scale). But one grown too big for that still goes auto
   scale's most of the way there a step (and is made as much smaller in step 9), unless its scale is at its lower
   limit and the scene doesn't loop: it's stopped then. A host whose selected object moved since the last
   step says where that took the step's start (`surface_start_moved`), so a surface moving over the drone stops it too.
   What's shown between the steps then goes from there, not from where the drone was in the world, past the surface now.
   One that ended in a solid whose host tells nothing in there (`close` told, nothing to `measure`), the drone outside
   it before, goes back the same.
6. **Tidal lock**: the drone turned about its camera by how much the way to its point (origin, or nearest point with
   its To Surface, along its Split Axes) changed since the last step; not across a selection change or more than
   `TIDAL_LOCK_MOST` (90 degrees), nor when its To Surface or Split Axes are switched (the way jumps then).
7. Another selection: auto scale starts over. **Outside the scale's limits** (a click's config changed them): within
   them at once, looping if the scene loops, else held in place (the add-on's `fit_scale_range`).
8. **Wrap**, before measuring too: back within the ranges by whole ranges, a jump; the selected object measured again.
9. **Auto scale** (on): the drone's scale kept in step with its distance (to the origin, or the nearest point with its
   To Surface, along its Split Axes) since the selection, starting over when its To Surface or Split Axes are
   switched (another measure); nothing while zoom is held (within the lower bound it goes on in step too: the user
   grows the drone past there by hand). With **Max Distance** (`auto_scale_max_distance`, 0 for none) both distances of a step
   are taken at most that far: past it the scale holds, back within it auto scale goes on from there. It's measured
   where the object was selected: loops, the scale limits' fit and the host's rescales carry it, as they carry the
   reference distance (zoom, which moves the drone, doesn't). With **From the Start** (`auto_scale_max_at_start`, the add-on's default) the cap is
   instead the distance auto scale first measured in the flight, carried the same way and kept when another object is
   selected: the drone grows no bigger than it started. To Surface or Split Axes switched, it's `D max(1, start / d)`, d and D
   the distance by the old measure and the new: where the new one has the drone at its starting size.
   **Selected from on it**, nearer than `ON_SURFACE` (0.001 drone meters: a drone standing on what it measures to, or in
   its origin; how near is only rounding), the drone keeps its size until it's `LEAST_START` off (0.1), and is in step
   from there. Till then it shrinks in step on its way back in, no further than `ON_SURFACE`. For the cap, too, it
   started `LEAST_START` off, and `d` is at least that while it's still about there. Selected from any further off, it's
   in step from where it is, however many times bigger its meter is than that's far.
   With **Ahead First** (`auto_scale_ahead_first`, off by default; `ahead.rs`) that in-step size is where the drone's own
   goes at once for what it flies straight at, and slowly for the rest. Lengths are in its heights, a height being how far
   off auto scale would have a drone of its size (`distance x eased`, eased: its size over the in-step one; never by time,
   which a fast dive outruns). Each step, flown `f` heights along `u`:
   - What's **ahead** is `x` off, the least over `t` up to 3 of `t + 6 D(t)`, `D(t)` the distance measured from `t` along
     `u` (the host's `look`): a drop-shaped feeler, its point ahead. It makes the drone `e^(-f n(x))` times its size,
     `n(x) = (x^-3 - 3^-3) / (1 - 3^-3)`, at the most `1/x + 3`, and no smaller than for `x` to be 1, or 3 where it's 1 or
     more already. Flown straight at a wall, `x` stays 1: as without Ahead First.
   - What it leaves **straight behind** makes it bigger in step: the distance's change, to the power of the cosine of how
     straight to the 2.5 `auto_scale_side_smoothing`.
   - **The rest** (what's beside it, or behind aslant) takes `auto_scale_side_smoothing` heights flown (12 by default): a
     share `1 - e^(-f / that)` of the way to the in-step size, in e-folds.
   - It's never bigger than in step by growing straight away, and the nearest surface comes no nearer for its size than two
     of its default clip starts (and 1.05 `close`), or than in step if that's nearer. Grown by hand past that, it stays.
   - Only a distance's change by no more than it flew is flight. The rest of it (an object that moves, a finer surface drawn,
     a zoom let go) changes its size at once, less what its size is ahead of the in-step one that way already.
   - Taking off from a surface, and too big for its place, it's in step as without it. A new reference starts it in step.
   Switched off in flight, what it's short of the in-step size is paid back over about a height flown.
   **Too big for its place** (step 2), the drone keeps its size however its distance changes, and is in step again from
   where its size fits: a distance of `close` of its meters, both ways.
10. **Scale control**: about the camera (Bounded holds the clip start alone, no nearer than the lower bound); what
    auto scale still owes scales with it, but never to more: held on at a scale limit, the control itself is owed nothing,
    and the other way it's felt at once. With `scale_camera` off, the camera's own size takes back what the control did
    (`Frame::camera`), so it stays the size it was in the world; `scale_camera_zoom` off, what zoom did.
11. **Zoom**: about the selected object's origin (in a map so deep that its center is over `PIVOT_REACH`, 1e12 units,
    off, about the nearest point of its surface: float64 loses the drone's height about the center); the distance and auto scale's reference scale with it (toward a
    surface the distance is measured again, and the reference goes to where the zoom would have left the drone had it not
    flown meanwhile, never under a quarter of its lengths from the surface, or its own distance where that is nearer).
    Then the host's own floor (step 3) holds once more: about a globe's center it takes the drone into the ground.
12. A **loop** in 9-11 (the scale past its limits, the scene looping): the drone scaled by the loop factor's power that
    brings it within them, about auto scale's point, the clip planes with it, a jump; auto scale's reference scaled by
    the jump.
13. **Orbit** (the switch past 0): the sticks' turns this step (yaw, pitch, roll, as euler (pitch, -roll, -yaw) with the
    camera tilted past 45 degrees, else (pitch, yaw, -roll)) turn the drone about the selected object's origin
    (or zoom's nearest point), in the camera's, the object's or the world's axes.
14. **Lens clip**: the clip start moved by the control (Bounded: only toward a little short of the distance, auto
    scale's, along its Split Axes; never nearer than the lower bound; else the clip end with it).
15. **Wrap** again. Then what the next step reads: where it ended (stop at surface), the way tidal lock keeps,
    gravity's pull (its strength toward the origin, or the surface with its To Surface, along auto scale's Split
    Axes; negative pulls in).
16. **Readouts**, every `READ_STEPS` (0.1 s): Altitude (the distance auto scale measures, or the height over Z = 0 with
    nothing selected), Speed (the path flown, jumps left out), Scale (the drone's in the world's meters) and Scale
    Speed, as log10s; a world that goes deeper (a surface map's loop, the host's rescale) relabels its meters.

Composed quaternions are renormalized every step: a turn's rounding fed through the frame and the camera into the
next turn grew without bound.

What a step's physics was given is kept (`Features::flown`: the commands, the parameters with gravity's pull and the
brake's air, the share of the move that was made), for a host that records the flight's inputs.

A step that leaves the numbers' range (a pose, a scale or a clip plane that isn't a finite number, a scale or clip
plane not above zero) is undone whole: the pose, the clip planes and the readouts' path as the step found them (a
wrap's or a loop's jump in it too), the drone stopped, auto scale, tidal lock and gravity's pull starting over.

## The host

- Draws `shown()`, sets its camera's clip planes after the frame's step, and moves its own world (a map's loop or
  recenter) with `rescale(s, offset)`.
- Moves the drone with what it rides on (a Blender drone parented to another object) with `carry(turn, s, offset)`:
  the pose, the pose a step ago, the velocity's way and the clip planes go along, and what the features measured in the
  world stays. So a ride counts as flight: auto scale scales the drone by it, stop at surface stops it.
- Turns the drone outright with `look(turn)`, as a mouse does a camera, in place of a stick's rate: the pose a step ago
  turns too, so all of it shows at once, and the velocity keeps its way. The Easy controls' view is turned so
  (`crates/flight/src/look.rs`): by the hand, then a share 1 - e^(-dt / 0.6 s) of the way to level with the ground
  below, whose up is itself eased round by the same share.
- Picks: a click selects what the view points at (an object's `scaling_target` in its place), applying its scaling
  config (the add-on's `set_scaling_config`: only the keys it has); a click at nothing selects nothing; letting go
  with Auto Deselect selects nothing and applies the scene's `default_config`; a selection the scene pins stays.
  With Select Nearest (`select_nearest`), every 0.1 s the object whose surface is nearest the camera is selected as a
  click on it would be (its target, its config), once it's a tenth nearer than the selected one's surface; a pinned
  selection stays.
- Measures as the add-on does: the selected object's own surface with their To Surface; a surface map always to its
  surface, its origin the mesh's (a torus's center), the point below past float32's range.

## A float64 host

The add-on's scale limits (`min_scale`, `max_scale`) keep a float32 drone in range; a float64 host passes none (0 and
infinity) unless the scene loops, where the limits are where it loops and the scene is self-similar by the loop
factor. A surface map's loops are its world's (the host's), so the core's loop stays off there. Keep Drone at Origin
(float32) and the camera control (a VR viewer's scale) aren't the core's.
