# Testing the add-on

Blender runs the lighter set (since 14 December 2026): the user flies the Godot game, and Blender's tests guard that
the add-on works, not how its flights feel. The rules for testing in general (measure what the pilot sees, when a
bug counts as fixed, the test gaps) are in [the game's](../../docs/testing.md); the summary of what to run is in
[AGENTS.md](../AGENTS.md).

## What to run for a change

- **Every push that changes `blender/`:** the add-on's CI (compile, `tools/checks/defined_twice.py`, the manifest,
  build, register, the selection check, the live bridge's check, the solid fractals' pictures).
- **How maps are made, kept, removed or undone, how a flight starts, goes and ends, or an exporter:** the random tests
  of it (`tools/random_tests`), some hundreds of seeds no one made before: `edits.py` (tiled maps renamed, moved,
  deleted, copied, saved, with undo and redo; 25 a second on 4 cores), `flights.py` (any stick and setting, on any
  map; 3 a second), `shapes.py` (any object of Blender's tiled any way; 1 a second) and `exports.py` (scenes and maps
  for the game; 1 to 2 a second). `Blender -b --python tools/random_tests/edits.py -- 100000 200` makes 200 from seed
  100000 on; `BLENDER=<Blender> python3 tools/random_tests/night.py edits 100000 2000` shares them out to a Blender a
  core. One that fails says its seed and what was done; `-- <seed> 1` makes it again, until the tests or the add-on's
  settings change. Give the fault a check of its own (`tools/checks`) with its mend. Each night GitHub makes new ones
  of all four on main (the repo's `.github/workflows/random_blender.yml`; its page lists what failed), and no pull
  request waits for them. New ones of a branch by hand: `gh workflow run random_blender.yml --ref <branch>`.
- **The live bridge or the Design panel:** `tools/install_test.sh <profile>`, then `python3 tools/bridge_check.py
  <profile> [<out>]`: the real command against a Blender with its window open, a minute, never the user's own Blender or
  bridge folder. It opens a window on the Mac's screen without taking the focus. The label `mac-addon` on a pull request
  runs it on one of GitHub's Macs instead (the repo's `.github/workflows/addon_mac.yml`), put on some 20 s after the
  push.
- **Any add-on code change, or a new core wheel:** the smoke flight, real time so the core's decisions run (a
  frame-stepped flight takes the start path instead): `MODES=dive DIVE=8 BACK=4 tools/keeping_up.sh <out>
  ~/blender_tests/tile_object/tile_monkey.blend ~/blender_tests/tile_object/tile_monkey_penrose.blend
  ~/blender_tests/substitution_plane/plane_penrose_frames.blend` (a cells map, Penrose with frames, an endless plane;
  a few minutes). It passes if it flies, loops and selects with no Python errors or driver events; its
  missing-view numbers only flag a gross break. `CORE=<folder>` flies a core wheel unpacked there.
- **A change that shouldn't change behavior** (a cleanup, merged duplicates, moved code): `tools/same_flights.sh`.
  It flies the survey's flights (`~/blender_tests/flights_survey/list.txt`: a map and a plan for every engine)
  frame-stepped and seeded on a HEAD worktree and on the change, then `--compare`: the camera's path and the events
  must match exactly, the frames within the baseline's own noise (fly the baseline twice: plane_3x3_inferno differs
  from itself by up to 1.6% of a frame's pixels, sphere_arches 1.4%, the rest under 0.05%). About 45 minutes a run,
  two Blenders at a time (8 GB). For comment-only edits, compare the parsed code (`ast.dump`, docstrings blanked)
  with HEAD's instead.
- **Blender's own build or scheduling code, and once per core version the add-on takes:** the full `tools/keeping_up.sh
  <out>` (no maps named: one of every kind). It flies `tools/dive_back_plan.py` in every mode (dive, glide at 12
  degrees, turns: tracked, 30-degree roll sweeps), each with a full-throttle backward climb, `--realtime --addon working
  --probe tools/probes/missing_view.py`, then the dive's seams. Report the missing view (mean and worst), check the loop
  counts (a 0.0% run counts only with its loops checked), look at the worst live and settled pictures, and compare with
  the commit or core before (`git worktree add <scratch>/head HEAD`, running its own `blender/tools/`) before calling
  anything a regression. Fly a cells map and a Penrose map: one kind's speedup can starve another. Never beside a Godot
  test (they share the Mac's processor).
- **A core version, or the flight's own code (`flight.py`, `core_flight.py`, `physics.py`):** also
  `tools/core_flight_check.py <work> --baseline <a checkout of the commit before> [names]` (the core's flight, below):
  its scenarios, and the map dives when named (`darb_dive sphere_dive earth_dive gems_dive mandelbrot_dive
  mandelbrot_climb google_earth_dive`).
- **The solid fractals** (`copies.py`, `copies_look.py`: Sierpinski, the Cantor cubes), or a core that changes how
  they're drawn: `tools/checks/copies_drawn.py` (half a minute; on GitHub too, and on one of its Macs with the label
  `mac-addon`): what the shaders draw against the engine's own rays, down to 400 doublings; the light against
  Workbench's and EEVEE's of a mesh; an older file's map read, and the export against the map.
- **The design of maps made of copies of themselves** (`tools/copies_design.py`, its preview and its export):
  `tools/copies_check.py` (on GitHub too), no map needed. After a change to the rules' format, its `--record` for the
  engine's own test.
- **Loops, wraps, anchors or recenters:** the same flights' SEAM and POP events, then the frames themselves (a floor
  rebuild's POP is the harness's, not the map's). And a dive with `--timing --probe tools/probes/loop_frames.py`: the
  frames a map loops or recenters in, as they're drawn (the seams' pictures settle the maps first, which hid that each
  loop flown by the core showed the map a loop's size off for a frame).
- **What a surface map draws, where the drone is on it, its loops:** the engine's (`crates/surface` and
  `crates/engine`), and so are its tests; the add-on kept no second version of it to compare with. Here:
  `tools/checks/subdivision_check.py` (the engine's smooth surfaces against Blender's own), and for a change meant to
  draw the same, both versions' flights.
- **Draw handlers, timers or draw order:** the real operator in a UI Blender (below): frame stepping hides them.
- **Which views the HUD is in, or Add Drone:** `tools/checks/hud_view.py`, and for Add Drone on a map that has a drone
  `tools/checks/drone_again.py` (a few seconds each; in the CI too).
- **How a flight starts and ends, Record, Keep Drone at Origin, or anything undo touches while flying:**
  `tools/checks/recorded_flight.py` and `tools/checks/flight_life.py`, which ends one every way there is and compares
  what's left with before (5 s each; in the CI too).
- **How the drone stands at a flight's start, a flight mode, or Camera Tilt:** `tools/checks/same_start.py` (30 s; in the
  CI too): the game's maps flown in every flight mode, held to `vectors/starts/flights.json`, as the game's
  `tests/same_start.gd` is. When the flight is meant to change, `-- --write` writes the file anew.
- **Auto scale or the zoom control:** `tools/checks/zoom_release.py` (about a minute).
- **Tile Selected Object, or how a floor and its levels are placed:** `tools/checks/new_map_floor.py` (10 s; in the CI
  too).
- **How undo reads the file (`map_objects.before_undo()`), or a new version of Blender:** `tools/checks/undo_names.py`
  (5 s; in the CI too), and with `-- blender` the same by Blender's own undo: from 5.4 on that's to pass, and the add-on
  leaves undo to it.
- **What a map is made of (`map_objects.py`), or how the add-on finds, renames, removes or repairs it:**
  `tools/checks/map_life.py` (45 s; in the CI too).
- **Which maps a flight flies, draws or clicks:** `tools/checks/hidden_map.py` (25 s; in the CI too).
- **How a sphere map's, a copies map's or a Mandelbrot floor's world is found and kept:** `tools/checks/which_map.py`
  (a few seconds; in the CI too).
- **A sphere map's floor or the Mandelbrot floor, drawn, clicked or flown at:** `tools/checks/under_floor.py` (10 s; on
  GitHub too, and on one of its Macs with the label `mac-addon`): from under it as from over it.
- **When auto resolution (`auto_resolution.py`) lowers or raises a floor's:** `tools/checks/frame_pace.py` (a moment; in
  the CI too).
- **What the selected object's surface is, or how it's measured to:** `tools/checks/curve_surface.py` (5 s; in the
  CI too).
- **Lens Clip:** `tools/checks/lens_clip_end.py` (a few seconds).
- **Stop at surface, or what a flight does after Blender has evaluated a frame:** `tools/checks/moved_over.py` (a few
  seconds; in the CI too).
- **Drivers, or anything a build or edit script writes into maps' drivers:** `tools/checks/drivers_valid.py` on the
  maps, with the add-on and with `--factory-startup` (a driver that errors once is switched off for the session).
- **How Tile Selected Object lays a shape out (layout.py):** `tools/checks/tile_shapes.py` (about 45 s; in the CI too).
- **What a scene's export holds (`export_scene.py`):** `tools/checks/scene_export.py` (a few seconds; in the CI too).
- **What units an exported map is flown in, and from where (`export_map.py`):** `tools/checks/map_size.py` (a few
  seconds; in the CI too).
- **What an exported Earth map holds:** `tools/checks/earth_key.py` (a few seconds, asks nobody for tiles; in the CI
  too).
- **How a planet is made (`tools/make_planet.py`):** `tools/checks/planet_again.py` (a few seconds; in the CI too).
- **What a rebuild keeps of the user's (`tools/map_builds/user_settings.py`):** `tools/checks/rebuilt_map.py` (20 s; in
  the CI too).
- A Blender-only look or feel issue may wait until the user flies Blender; when one turns up, it's a test gap like
  any other.

## The flight harness

`tools/flight_sim.py` flies the add-on's real `ER_OT_Fly.tick()` every 0.01 s of simulated time and steps frames at
the scene's fps, so loop, wrap, auto scale, Keep Drone at Origin, the brake, clicking and the scaling configs are
the core's and the add-on's own code. It replaces only SDL (`controls.read_axes` returns a virtual controller from
a JSON plan of stick keyframes, through the file's own axis mapping and inverts), the clock, the viewport click (a
ray from the camera's center, or `start.click_select`) and the sound. Its docstring documents the plan's format.

`Blender -b <map.blend> --python tools/flight_sim.py -- <plan.json> [--out DIR] [--every N] [--addon working]
[--realtime] [--timing] [--probe tools/probes/<x>.py] [--video]`, or `-- --replay <recorded camera object>` for a
flight recorded with Record Camera. It writes frames, `log.csv` and `events.txt`:

- **POP:** each frame drawn again with the previous frame's map from the same camera; over 1.5% of the view means
  the map itself changed (fast flight hides pops from frame-to-frame differences).
- **SEAM:** every loop and recenter of a map drawn just before and after at the same instant. A loop or wrap the
  core makes itself (over plain objects, inside its frame) is only logged; if it isn't seamless, it's a JUMP.
  **JUMP:** a frame changing 2.5 times more than its neighbors. **INSIDE:** the camera inside a mesh. Also LOOP,
  WRAP, ORIGIN, SELECT, TURN, DRIVER, SIMRECENTER, TRACK.

Gotchas:

- **Always `--addon working`** for the repo's changes: the default flies the installed add-on. A change that adds a
  property: `tools/install_test.sh <profile>`, then `BLENDER_USER_RESOURCES=<profile> Blender -b <map> --python
  tools/flight_sim.py -- <plan> --addon installed`. Never the user's own install.
- Fly at the user's real settings: clip start 1 m at scale 1 and the 100,000 times clip end, loop factor 8.
- Clicking: the add-on clicks only on a press after it has seen the switch released (click 0, then 1); hold the
  click all flight to keep an object's config (Auto Deselect applies `default_config` again on release). Open maps:
  `start.click_select: "<object>"`, and check the SELECT event. In 3D flying mode the throttle pushes along the
  view: to climb, aim up (`start.click_at`, then turn).
- `start.track: true` is a perfect pilot on the line to `look_at`; keep the tracked point within `TRACK_LIMIT`
  (steering at a point millions of km away teleported the drone in float32). `end_at_top` ends a flight once a
  finite map tops out. Yaw at a 90-degree camera tilt only spins the view: turns use roll.
- `--realtime` turns the build workers on and paces to the wall clock (plain runs build everything in the tick, with
  no job latency): use it for anything about keeping up, and for the core's decisions. `--timing` measures the
  add-on's own tick (no seam renders).
- Surface and sphere maps: `snap()` settles the floor and parts before a loop's "after" render; a floor rebuild
  still shows as a POP (look at the frames). The harness copies the file's Solid shading. Spinning maps: set their
  spin to 0 in `object_properties`. Test maps hold only the map and the rig (a template object that doesn't loop
  makes fake seams); a one-face map starts as far out as the file's camera.
- The harness's frames are one frame stale (it ticks, then sets the frame): confirm a one-frame lag in a UI Blender
  with the real operator (`bpy.ops.er.fly`, faking only the controller: `controls.get_controller`,
  `gamepad.open_gamepad`, `sound.PropellerSound`); capture meshes there with `bpy.ops.screen.screenshot_area` (a
  draw handler's framebuffer read shows meshes black). That route once found about 10% of real frames with no floor.
- Probes use `functools.wraps` (an unwrapped probe once made settles run as flight starts) and may define
  `setup(m)`, called before the start.
- Frame-change handlers must be idempotent per frame (Blender runs them again when rendering).
- Long batches: `--every 4` with EEVEE, in the background. The harness leaves with `os._exit` (Blender's shutdown
  once deadlocked in `GPU_exit` for hours). Headless scripts `sys.stdout.flush()` before `os._exit(0)`, or their
  prints vanish. Check `pmset -g log` before trusting a slow flight's numbers (an overnight battery once flew through
  the Mac's sleep).
- A traceback is never "just one": a rare failed build once switched a map into a slow mode for the rest of the
  flight. Read what the failure switches.
- Limits: Workbench at 640x360, scripted sticks, no frame rate.
- Blender 5.2's `Region.active_panel_category` is read-only and unsupported headless: the sidebar's tab can't be
  switched by a script.
- A handler wrapped by a decorator with `*args` is handed the scene and the depsgraph (Blender hands a handler the
  scene alone only if its function takes one argument): an add-on handler once failed every frame that way, no
  stick reaching the drone, while the harness's own wrappers hid it. Fly something that runs the handlers unwrapped
  and look for "Error in bpy.app.handlers" in the output before calling a build ready.

## The core's flight

The core's flight (`crates/flight`, the same as Godot's) flies the drone through `eternal_return/core_flight.py`, once a
frame (not per tick: 100 Hz ticks against 60 Hz frames juddered). A map's loops and recenters are the add-on's own
decisions, the core's drone moved through `flight.rig_moved()`. It needs core 0.35.0 (`NEEDED`), which
turns the camera by Camera Tilt. The add-on had a flight of its own until December 2026; its last commit is `OWN_FLIGHT`
in `tools/core_flight_check.py`.

- `tools/core_flight_check.py` flies the core's recorded scenarios (with TILTED, LONGER, MOVED and MORE:
  recordings, parented drones, Ground, a moving target, the camera's limits, Wrap, altitude), its map dives (when
  named), those recorded (`darb_record sphere_record mandelbrot_record`), those with Wrap on (`sphere_wrapped
  plane_wrapped`, ranges no dive leaves: each as its dive without), those that end in orbit or zoom held (`plane_orbit
  plane_zoom sphere_orbit`: the height holds), `torus_orbit` (Tidal Lock on, not To Surface, orbit held some 50 levels
  down: the view's turn changes by under 2 degrees from one frame to the next, 19 when it jumped), and `plane_ride` (a
  drone at its Max Scale on a turning carrier: no loops). It checks the rig Blender draws against the core's pose. A
  recording must say `REPLAY exact` and its TIMELINE about 0. The `plane_` ones need `tools/make_test_maps.py`'s endless
  plane, and `sphere_orbit` its sphere (some 80 levels deep in 9 s). With `--baseline <repo>`, the flights of another
  checkout (its `blender` folder) must match exactly.
- With `--own <repo>` (the `blender` folder of a worktree of `OWN_FLIGHT`), it compares them with the add-on's own old
  flight: 0.3 to 1% apart (that one stepped its physics once a frame, not every 0.01 s). Known: `scale_up_moved_stale`
  about 9.75%; `lens_clip_bounded` 10.7% (the clip); `gems_dive` ends a loop apart; the core applies a clicked config's
  new scale limits one tick earlier; 3 m from a surface at 24 fps, a dive is 10% apart (the old auto scale was a frame
  late). Wrong in the old flight, not the core's: `ground` flew through Ground Height (it took the Drone's own Z for
  height, sideways on Add Drone's rig), a surface that moved over the drone went through it at full throttle
  (`target_moves` flies at half), a recording's TIMELINE was a frame off at each loop (`record_loops`, the maps'), and
  with Scale Camera off the camera shrank with a drone scaled up by hand past the camera's own Max Scale (the core's
  keeps its size). The Camera control stops up to a frame's step short of its limit by the core (0.4% at 144 fps, 5% at
  15).
- With no Mac, on Linux: `pip install bpy` (5.2, Python 3.13) and `pysdl2-dll`, a `blender` script that reads Blender's
  command line and runs it on the `bpy` module, and `BLENDER=<it> CORE_REPO=<this repo, its binding built into
  python/eternal_return_core> FEATURES_SCENE=<a cube named Target, as the engine's tools/record_reference_features.py
  has it> TEST_MAPS=<a folder tools/make_test_maps.py filled>`. All 46 scenarios fly in about a minute, split in four.
- The core was also flown in the shadow of the add-on's own flight, tick by tick, before it took over (the engine's
  `tools/core_shadow_probe.py` and `core_shadow_all.py`, gone since: `spec/vectors.md` says where such scripts are).

## Measuring Blender's frame time

- The Mac's display is 60 Hz: a draw interval's median of about 17 ms means "at the cap", not GPU-bound. Measure
  stutters by draw-timestamp differences (over 25 ms), not mean fps: the shortfall is frames taking two refreshes.
- A draw's cost: `wm.redraw_timer(type='DRAW')` in a UI Blender with a POST_PIXEL handler that reads back one pixel
  (forcing a GPU sync); `DRAW_WIN_SWAP` waits for vsync and is useless. About 8 ms is the region's fixed cost at
  2752x1582. Workbench: any change in the scene costs the next draw about 7 ms against an unchanged redraw, so a
  static `redraw_timer` measures a cheap blit unless something changes between draws.
- cProfile roughly doubles small Python calls and in Python 3.13 profiles every thread: use `perf_counter` wrappers
  for real costs. `tools/probes/tick_times.py` and `hitches.py` do that for the tick.
- Two depsgraph evaluations a frame (the frame step, and tagged after the tick) are about a third of the main thread.
- **An unexplained main-thread wait: check Python's garbage collector first** (`tools/probes/gc_times.py`). A full
  collection over millions of cached objects once froze a flight 1.3 s and cost 3.4 s of a start; the flight now
  freezes the heap after each collection (`background.hold_heap()`, from flight start to end), so full collections
  scan only what's new. `faulthandler.dump_traceback_later` and macOS's `sample <pid>` show where threads wait.

## The Earth's frame rate in Blender

The tiles are streamed, selected and measured by the core (`EarthTiles`, the engine's `crates/earth`, which has
the tuning); `eternal_return/tiles3d.py` draws them. What the tuning found (November 2026, on the fanless M1 Air, with
the loader and the selection in Python still):

- Free flight from place to place, not a dive, is the test: a dive streams little. Downtown Tokyo at 40 to 600 m
  among the towers is the hardest case.
- The frame was CPU-bound on the main thread right at the vsync line: a warm Mac, or another app busy beside it,
  pushed every frame over. Two idle-spinning processes alone cost 1.4 ms a frame; the loader's threads run at
  macOS's utility quality of service.
- Google's quota (200 tile requests a second) is the limit in a city: spend requests well rather than open more
  connections. Order: the ground first, then the coarsest on screen, then nearest the view's middle.
- Motion (`tiles_motion`, on by default): a tile crossing the screen fast refines only into children already loaded,
  the drone's own ground excepted. The one visible trade-off: detail fills in as the drone slows.
- Drawing costs about 5.5 microseconds a tile; a tile's upload 0.25 to 0.94 ms by its texture's size (Blender makes
  textures only from float buffers).
- Known: auto scale steps of 1.5 to 4 times in one draw some seconds into a dive, as finer tiles replace coarser
  ground under the drone (about 100 m higher or lower).
- Each test Blender that loads the Earth is a billed Google session: count them. A made-up Earth is free: the engine
  crate's `synthetic::write_globe()` writes one to a folder, and a sphere map's "tiles" setting takes its
  `tileset.json`'s path. Tiles stream only as a view draws them: with no window, a flight_sim probe that calls
  `sphere.Floor().draw_view(..., into=<a GPUOffScreen>)` each frame.

## Controllers

If a controller "isn't connecting", compare `hidutil list` with `SDL_NumJoysticks()` in a headless Blender first.
Since macOS 27.2.1, Apple's GameController framework claims the RadioMaster's HID gamepad, so SDL's IOKit driver
skipped it: `controls.py` sets `SDL_HINT_JOYSTICK_MFI` to 0 before SDL starts (the environment's
`SDL_JOYSTICK_MFI=0` reproduces it in a probe). A future SDL or macOS update may change this again.

## The harness's gaps

What the Blender harness missed, and the plug (one line each, from October to December 2026). Godot's are in
[the game's](../../docs/testing.md).

- 10-27 scripted-camera dives passed while real flights jumped -> `tools/flight_sim.py` flies the real tick.
- 10-29 tested at the agent's own clip settings -> plans use the user's real settings.
- 10-30 the tracked pilot steering at a far point teleported the drone -> `TRACK_LIMIT` and the TRACK event.
- 11-01 frame stepping hid that about 10% of real frames had no floor -> the real operator for draw and timer
  changes.
- 11-05 the harness's frames are a frame stale -> confirm one-frame lags with the real operator.
- 11-19 fps and coverage gains reported while arches were missing -> `tools/probes/missing_view.py` (live against
  settled), the worst pairs looked at.
- 11-21 renders before the settle made fake 80% seams -> `snap()` settles surface maps first.
- 11-22 Workbench frames in material gray hid the strapwork -> the harness copies the file's Solid shading.
- 11-23 headless builds ran in the tick with no worker latency -> `--realtime` for keeping up.
- 11-23 an afternoon of A/B runs flew the installed add-on -> always `--addon working`.
- 11-24 an unexplained main-thread wait was the garbage collector -> check it first.
- 11-25 the harness skipped the flight start's settle -> `start_flight` runs it.
- 11-25/26 only straight dives toward a point -> dive, glide and turns, each with a backward climb.
- 11-25 a template object that doesn't loop made fake seams -> test maps hold only the map and the rig.
- 11-26 the Penrose plane started 15% of its face out (a 482-loop plunge) -> one-face maps start as far out as the
  file's camera.
- 11-26 an unwrapped probe made settles run as flight starts -> probes use `functools.wraps`.
- 11-26 build processes broke every map with frames (a lock in a pickle) -> `keeping_up.sh` with no maps flies one
  map of every kind.
- 11-27 PNG files compared as files, and frame-stepped flights aren't pixel-deterministic -> `same_flights.sh
  --compare` against the baseline flown twice.
- 11-27 an overnight battery flew through the Mac's sleep -> runners hold the Mac awake; check `pmset -g log`.
- 11-27 a rare failed build switched a map into a slow mode -> a traceback is never "just one".
- 11-27 a settled view that's wrong passes both probes -> ask what the user sees; look at the frames.
- 11-29 `missing_view` rebuilt giant windows at each sample and said how much was missing, not what ->
  `MISSING_WHY`.
- 11-30 a floor level standing off the surface passed everything -> `tools/probes/slabs.py`.
- 11-30 the floor's decisions moved to the core with no Python left to compare -> the engine's
  `vectors/engine/settle.json`; realtime flights exercise the core's decisions, frame-stepped ones don't.
- 11-30 a single run's worst sample says nothing -> fly it several times.
- 12-01 a new helper took an existing function's name and compiled -> CI's `defined_twice` check.
- 12-01 tick-speed changes checked frame-stepped only let a realtime floor gap in -> realtime runs for tick changes.
- 12-10 Fly by the Core read a stale `matrix_world` at flight start -> `matrix_basis`; the MOVED scenario.
- 12-21 the fog's distance driver divided by Clip Start unguarded, which reads 0 without the add-on, its "Division
  by Zero in Driver" in every planning run of a surface map unexamined -> `tools/checks/drivers_valid.py`, both
  ways (an error message in a tool's output is read, not taken for noise).
- 12-22 the drone's size after a held zoom was never measured: wrong after flying at a surface, then, that mended, after
  a zoom alone close to one -> `tools/checks/zoom_release.py`.
- 12-23 a new map was only ever looked at in flight, where its floor had been placed again: drawn about the drone, away
  from the map, until then -> `tools/checks/new_map_floor.py`.
- 12-23 Lens Clip was never held with its object past the clip end: the clip start went past it and nothing was drawn ->
  `tools/checks/lens_clip_end.py`.
- 12-25 Add Drone was only ever pressed before a map was made: pressed again it deleted the camera the map's level
  drivers read, which Blender then didn't run, and the file was saved so (found by a code review) ->
  `tools/checks/drone_again.py`.
- 12-25 Tile Selected Object was only ever pressed with no flight before it, or right after one: with the flight undone,
  or another file opened, it took a camera that was gone and left half a map (found by a code review) ->
  `tools/checks/recorded_flight.py`.
- 12-25 no map was ever flown after an undo: with a flight by it taken back, Fly went on to draw in objects that were
  gone, and no flight started till a file was loaded (found by a code review) -> `tools/checks/recorded_flight.py`.
- 12-25 a recorded flight with Keep Drone at Origin on was only played back, never followed by another flight or by
  Reset Locations: it left keys on every object of the scene, which played on (found by a code review) ->
  `tools/checks/recorded_flight.py`.
- 12-25 a tiled map was only ever made and flown: renamed or appended, its old picture stood beside it for good;
  deleted, its frames stayed, unselectable; and a tiling that failed late hid the object and left half a map (found by
  a code review) -> `tools/checks/map_life.py`.
- 12-25 a map was deleted whole, never in part: with one of its own objects deleted in the Outliner no flight started
  till an undo (found by a code review) -> `tools/checks/map_life.py`.
- 12-25 nobody looked at what a file with a map in it weighs: 30 MB after a dive, nearly all of it what's drawn, which
  each flight's start draws again anyway (found by a code review) -> `tools/checks/map_life.py`.
- 12-25 every map flown past was one in view: a hidden one pulled the drone back to it every few meters (found by a
  code review) -> `tools/checks/hidden_map.py`.
- 12-25 a click in flight was only ever tried with one 3D view and one map: with two views it could be made in the other
  one, and of two spheres in a line it took the first in the file (found by a code review) ->
  `tools/checks/hud_view.py`, `tools/checks/hidden_map.py`.
- 12-25 each map was opened, flown and left: a sphere made again under its name in the open file went on as the old one,
  and a Mandelbrot floor was gone once its object was renamed (found by a code review) -> `tools/checks/which_map.py`.
- 12-29 a sphere's radius changed by hand was held to be flown round, not drawn, and no sphere map was ever scaled: the
  floor stayed as it was till the drone moved, and a map scaled small had levels missing far off (found by a code
  review) -> `tools/checks/sphere_edge.py`.
- 12-25 only shapes with no scale, or a plain one, were ever tiled: a mirrored object's map was inside out, its frames
  standing into the shape (found by a code review) -> `tools/checks/tile_shapes.py`.
- 12-29 no object with parts that meet in a corner alone was tiled by its own faces: smooth, it was refused in the engine's
  own words, with nothing on what to do (found by a code review) -> `tools/checks/tile_shapes.py`'s pinched().
- 12-25 Merge Parts was only ever tried on straight cubes and text: nearly any curved or turned shape was refused, and
  so was any object a few millimeters across (found by a code review) -> `tools/checks/tile_shapes.py`.
- 12-25 few tiles were only ever asked of the monkey: a cone in 50 or a torus in 100 triangles was refused, and a thin
  open strip always (found by a code review) -> `tools/checks/tile_shapes.py`.
- 12-29 thin rings were only tried in enough triangles for three round the tube: in fewer they were refused, though
  QuadriFlow lays them out (found by a code review) -> `tools/checks/tile_shapes.py`'s few().
- 12-25 the harness and the checks flew flights that start well and are landed: an error in a frame froze the drone
  without a word, and a start that failed left half a flight behind, no recording replaying after it (found by a code
  review) -> `tools/checks/flight_life.py`.
- 12-25 every object ever selected for a flight was in view: with one disabled in viewports (the Outliner's monitor) no
  flight started, or it stopped (found by a code review) -> `tools/checks/flight_life.py`.
- 12-25 every object ever measured to its surface was a mesh: a curve, a text or a metaball was measured to its origin,
  To Surface on or not, and Select Nearest passed over it (found as To Mesh was renamed) ->
  `tools/checks/curve_surface.py`.
- 12-26 each check selected its curve before the flight: one that Select Nearest or a click took in the air stopped it
  (found by random flights over texts, curves and metaballs) -> the same check takes one in flight.
- 12-25 `target_moves` measured the drone against where its object had been a frame before, as the core does: the object
  was drawn over the drone in every frame of its move -> `tools/checks/moved_over.py`, against the frame as it's drawn.
- 12-25 `export_scene.py` was only ever run on scenes of plain, selectable meshes: an unselectable object was solid but
  not drawn, and curves, text, copies and scattered objects were left out without a word (found by a code review) ->
  `tools/checks/scene_export.py`.
- 12-25 `export_map.py` was only ever run on maps whose objects aren't scaled: the drone was exported at its size in the
  scene, twice too big for a map made twice as big, and a stretched or mirrored map came out neither (found by a code
  review) -> `tools/checks/map_size.py`.
- 12-25 trees were only ever exported from files whose scene camera is the drone's, their pieces without modifiers of
  their own: with another camera the flight started from there, and a piece's Mirror, a curve's taper or its shape keys
  were left out without a word (found by a code review) -> `tools/checks/map_size.py`, `tools/copies_check.py`.
- 12-25 Earth maps were only ever exported with Google's tiles, whose key is kept apart: a tileset's address with a key
  in it went into the map's file whole (found by a code review) -> `tools/checks/earth_key.py`.
- 12-25 `make_planet.py` was only ever run once a folder: run again with an image's name mistyped, it emptied the planet
  that was there (found by a code review) -> `tools/checks/planet_again.py`.
- 12-25 a rebuild was only ever tried after a setting was changed or an object moved: a sculpted mesh, a recolored
  material, a modifier or a config the user had changed was lost without a word (found by a code review) ->
  `tools/checks/rebuilt_map.py`.
- 12-26 every map was flown at and drawn from over its floor: from under a sphere's or the Mandelbrot floor there was
  none, nor could a click there select it (found while the game's was mended, by the user's flight) ->
  `tools/checks/under_floor.py`.
- 12-27 undo was only ever tried a step back and forth: a number changed in Adjust Last Operation, of an object added
  before a recorded flight, has Blender drop the flight's step, and the recording was gone for good; and no recording was
  ever long, whose keys cost its flight 2 ms a frame after 3 minutes, 8 after 6 (found by a code review) ->
  `tools/checks/recorded_flight.py`.
- 12-27 Add Drone was only ever pressed with nothing recorded and in a file of one scene: the replaced drone's recording
  was gone at the next opening, and every scene was given the new drone (found by a code review) ->
  `tools/checks/recorded_flight.py`, `tools/checks/drone_again.py`.
- 12-27 a replay was only ever compared by where the camera was: its lens clip was the landing's on every frame, so a
  dive's replay started with nearly everything cut off, and so did the next flight (found by a code review) ->
  `tools/checks/recorded_flight.py`'s dive.
- 12-27 a map deleted by a Blender without the add-on was only opened with nothing of the user's on it: that was put at
  the world's origin, at scale 1, as Blender hasn't worked any place out as a file opens (found by a code review) ->
  `tools/checks/map_life.py`'s deleted_before() and out_of_view().
- 12-27 a map deleted by hand and taken back was only looked at in the view, with nothing tied to it: Blender's undo
  leaves alone what the add-on changed after the Delete's step on objects that no step differs in, so the user's object
  lost its parent, a constraint its target, and the hidden object was rendered inside the map (found by a code review's
  random edits) -> `tools/checks/map_life.py`'s deleted_and_undone().
- 12-27 a copy of a map was only deleted after a flight had drawn it: Blender frees one that nothing names at once, so
  nothing was left to tell what to show again, and the object it was made of stayed hidden (found by a code review's
  random edits) -> `tools/checks/map_life.py`'s freed().
- 12-27 a map's levels were only looked at as it's made, not turned or scaled by the user after: they stood beside its
  frames, or under its bare floor (found by a code review) -> `tools/checks/drone_again.py`'s turned map, and one with
  the drivers of an older file.
- 12-27 maps were only appended by Python's libraries.load(), not as File > Append does it, which puts collections that
  are in no scene of their file into this one's: 16 of the frames' pieces lay at the world's origin, in renders too, and
  stayed after Remove Map (found by a code review) -> `tools/checks/map_life.py`'s by_the_menu().
- 12-27 Keep Drone at Origin's moves of the world were only tried with the file's own objects: one linked from another
  file stood as far from them as they had been moved, after an undo and in a file saved after a flight (found by a code
  review) -> `tools/checks/recorded_flight.py`'s linked().
- 12-27 a click in flight was only tried on the file's own objects, all in view: Blender refuses to change the mode with
  a linked or disabled one active, and the flight ended with its error (found by a code review) ->
  `tools/checks/flight_life.py`'s clicked().
- 12-27 an unevenly scaled object was only measured alone and unchanging: with two in reach Select Nearest built both
  their trees at each look, and one animated by a modifier was measured by the shape it had first (found by a code
  review) -> `tools/checks/curve_surface.py`'s swelling ball and its twin.
- 12-27 Record Camera was only tried on a camera with no parent in XYZ rotation, and only by where it was: one in
  Quaternion or Axis Angle rotation kept its old angle, a parented one was keyed as if it had none, and a full circle
  between two keys played as a spin (found by a code review) -> `tools/checks/recorded_flight.py`'s by_record_camera().
- 12-27 Esc was only tried as an event with no value: its release, which goes on to the flight when something else took
  the press, landed the drone too (found by a code review) -> `tools/checks/flight_life.py`'s Esc let go.
- 12-29 the bridge's turn was only tried with another file opened that has a name of its own: with a new file after one
  that wasn't saved, it went on in that (found by a code review) -> `tools/bridge_check.py`.
- 12-27 auto resolution was only tried on a screen of 60 Hz with little else to draw: at 30 frames a second for any other
  reason than the floor it went to its least and stayed there, under ten it did nothing (found by a code review) ->
  `tools/checks/frame_pace.py`.
- 12-27 Bake Animation's undo was never tried: it had no step of its own, so Ctrl+Z on the next change took the baked
  camera away too (found by a code review) -> `tools/checks/recorded_flight.py`'s baked().
- 12-27 QuadriFlow now and then lays a shape out with no numbers for corners, by chance, and Tile Selected Object ended in
  an error (found by the random shapes, on their first evening) -> `tools/checks/tile_shapes.py`'s few().
- 12-30 undo was hardly tried in a file opened from disk, nor with objects that name others than a map's: there Blender's
  own mixes up what names a deleted object after some Ctrl+Z, or crashes. It showed as one crash in some 12,000 random
  edits (found by two nights of them) -> `tools/checks/undo_names.py`, and a third of the random edits begin in a file
  that's been opened. Its first mend took the 3D cursor and the tool settings back too, which make no step of their own;
  its second put them back in Edit Mode too, where a step has some of its own, and the selection was gone (found by its
  reviews) -> `undo_names.py` looks at both as well.
