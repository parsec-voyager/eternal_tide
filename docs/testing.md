# Testing

What to run for a change, how the tests run, how to read a pilot's flight, and every gap the tests have had. The rules
for when the full suite runs (only when the user steps away) and what it holds are in [AGENTS.md](../AGENTS.md) ("Git");
the headset's own tools are in [quest.md](quest.md). The Blender add-on's lighter set is in
[blender/AGENTS.md](../blender/AGENTS.md); its checks and oracles are in `blender/tools/checks/`.

## Measure what the pilot sees

Frame rates and build times can improve while the picture stays broken (once fps went from 19 to 28 while arches
were missing in about 90% of a fast dive's ticks, plain in every test window). For any change to builds, scheduling,
layering or performance:

- Report the picture's numbers first (the floor and frames keeping up, pops, flat frames, missing levels), then fps.
- Fly dives and fast climbs and glides, at the pilot's real speeds: their dives reach 16 levels a second at 40
  heights a second over the floor. Read their flight logs (below) for the numbers.
- Look at the worst pictures yourself before claiming anything.
- When a bug is reported, reproduce it in the pilot's setup first: the headset, their profile, the real scale and
  place. It's fixed only once a test that failed before passes after. Timing-dependent counts (pops, late builds,
  long frames) are compared only under `--build-slow=4` (the builders' work flown 4 times as long, as slow as the
  headset's processor), since the Mac's load changes them.

## Quick tests

Testing is what everything waits for, the Mac most of all, so (24 December 2026):

- **The Mac compiles nothing that's pushed.** GitHub builds its extension and its Rust tests on Linux, main's after each
  merge that changes the Rust code, a branch's when it's asked to (`gh workflow run mac_builds.yml --ref <branch>`, 6
  minutes: ask when the branch is ready for the Mac). `tools/mac_builds.sh fetch` puts them in place in seconds,
  and `tools/mac_builds.sh test` runs the tests, those held to a Mac's math to the last bit too: every sine and
  logarithm is left to the Mac. Both sides of a speed comparison come from there, or neither.
- **Does it compile for Windows, the Quest and the Mac?** `tools/check_systems.sh`, on any machine, 2 minutes the first
  time and seconds after. GitHub runs it for each pull request that changes the Rust code; the builds themselves come
  after the merge.
- **The Rust tests** elsewhere: `cargo nextest run --cargo-profile quick` (cargo-nextest: `brew install cargo-nextest`),
  or `cargo test --profile quick` without it. The quick profile leaves out the link-time optimization, which was done
  over again for each test program (79 s to build 65 of them in place of 354, on 4 cores), and the tests run as fast;
  nextest runs all the files' tests side by side (2 minutes in place of 6). They're those of the workspace's
  `default-members` (Cargo.toml): a new crate with tests belongs there, and `test_tools.py` says so if it isn't.
  `.config/nextest.toml` has the two that hold an answer to a time, run alone. What ships is still built by the release
  profile, and main's Python tests run on that (a pull request's on a wheel of the quick one).
- **The game's tests side by side:** on the user's Mac `tools/regress.sh` flies those marked `@beside` in
  `tools/regress_tests.txt` three at once (`LANES=1` one after another), the others alone before them, while the Mac is
  cool. Most of their time is waiting for a map or flying it in real time. One that doesn't pass beside others is flown
  again alone, and its line says both. On the user's Mac that's some 40 minutes in place of 50 (24 December 2026, its 8
  GB no fuller for it); GitHub's fly them one after another: with 3 cores three at once saved 3 minutes of 25. What
  makes a test unfit is waiting for so many frames or seconds, not for what it's about to look at: `camera_scale`,
  `sphere_modes`, `sphere_tiles_check`, `frames_view` and `surface_under_design` each failed so there.
- **A made-up tileset is thousands of files** (`crates/earth/tests/stream.rs`), slow to write on Windows: no larger than
  what the test looks at. But hold a smaller one against the fault its test was written for: with every tile it waits
  for behind a tileset of its own, `a_still_view_beside_a_turning_one` passed with its bug put back.
- **Two pictures compared in GDScript** take half a second a pair at a headset's size: `tests/pictures.gd` finds where
  they differ first. Frame times nobody judges are taken with `--time` alone (`sphere_modes.gd`,
  `sphere_tiles_check.gd`), and pictures kept where a check failed, or with `--pictures`.
- **A test made quicker** is shown the fault it was written for once more, and fails on it.

## What to run for a change

- **Anything the floor or frames draw:** `tools/mac_battery.sh <out>` (unpiped, in the background: 13 maps, about 4
  minutes each plus 2 a pilot flight). Its runs: order, level, hover, loops, floor (3 heights a second), `fast` (16
  heights a second, the pilot's fastest: flat frames under 1% pass), `faster` (32, twice the pilot's) and `pilot`
  (the pilot's two newest flights on the map replayed 120 s, reported beside the flight's own). `tools/flights.sh
  pull` first so new flights are in. A battery without the fast and pilot lines is not a pass. In the headset,
  `tools/quest_battery.sh` has the same three (fast and faster read the run's own flight log).
- **The floor or the frames changed:** `tools/floor_repeat.sh` (8 dives a map, `--build-slow=4` by default), always
  with `monkey_triangles_smooth`. Intermittent floor changes pass a single dive. A change to what's built, or when,
  with `EXTRA="--from=0.3"` too: a dive's first 3 seconds aren't counted without it, and most of its jumps are there.
- **What a patch or near cut draws:** held pictures can't see a pop. The floor test on the flat plane
  (`--map=res://maps/plane_2x2_triangles.json --test=res://tests/xr_loops.gd --autopilot=50 --dive=3 --span=30
  --quit-after --only=floor`) and the loops test on the triangles monkey, 3 or more runs each, alternating with the
  build before (pops are intermittent: one run proves nothing). A floor change is verified on all the substitution
  maps, not only the plane.
- **How much is drawn** (levels, pieces, what's left out of the view): `tools/draw_limits.py` counts the triangles, on
  Linux, and GitHub does for every change ("What the maps draw", below). It shows a slowdown before the headset does.
- **Refactors of Godot host code:** held pictures before and after (`tools/floor_truth.sh`: held moments of a
  recorded flight, compared by `tools/png_diff.py`; a cells map and a smooth one; the run-to-run noise is about
  0.02%) plus the loops test on a map: `tools/godot_test.sh <dir> --resolution 1280x720 --
  --map=res://maps/torus_strapwork.json --window --test=res://tests/xr_loops.gd --autopilot=70 --dive=0.3 --span=60
  --quit-after --profile=user://test_profile_macbattery.json` (about 90 s; 0 pops). A held moment never crosses a
  loop: a mechanical rename once let a closure's own parameter shadow an argument, every other world's build placed
  wrong, with held pictures identical and the loops test at 10 pops. Watch for name collisions in renames into
  closures.
- **Built against build-free floors:** `tools/floor_truth.sh`.
- **The panel's Cavity and Outlines, or a solid material:** `tests/blender_lines.gd` on a map with frames, a scene map
  and a fractal one, and on a solid fractal (which hands them its pixels' normals itself, `march_lined.gdshaderinc`):
  off, the picture is as without them; on, each line's strength is Blender's. It prints what they cost. With
  `--rendering-method mobile` it's the headset's way, the materials' own lines (`edges.rs`): on a map with frames, a
  sphere, the rooms and a scene map.
- **A land (`march/land.rs`, `march_land.rs`, `land.glsl`, `march_land*`):** `cargo test -p eternal_tide_engine --test
  land` (the same points whichever way they're flown to, 40 levels down; distances and rays against plain searches; jumps
  up from deep down, and places far off), and `tests/march_land.gd` with `--drone --resolution=1`: none of the graphics
  chip's points may differ from the processor's, nor a cell's highest from its points', and no ray may end in the air.
  Then the solid fractals' tests, next, on the same map: `march_check.gd` with `--past=0.2 --within=3` (the drone's
  ground is coarser far off than the one drawn), `march_still.gd` with `--drawn` (its places taken from the picture, as
  the engine's ray ends elsewhere on far ground).
- **The solid fractals (`march.rs`, `march_*.gdshader`):** the engine's test (`cargo test -p eternal_tide_engine
  --test march`: every distance against whole numbers, to 250 decades down, at corners, edges and creases too), and the
  picture against the engine by `tests/march_check.gd` with `--drone`, on a few maps `tools/march_map.py` starts deep
  (`--center`, `--unit`), at `--resolution=1` and `0.5`. That nothing on one moves, swells or changes color as the drone
  nears it: `tests/march_still.gd` with `--drone --resolution=1`, the same maps and those made of copies (not the
  dodecahedron's flake, the gasket nor the Jerusalem cube, whose every hole has a color of its own from the size
  it's first seen at: there FAIL by color alone is as it should be). To see it, for the user too: a straight dive
  kept a picture at a time, `tests/march_dive.gd`. That the panel's Smooth Edges brings the view nearer to one drawn
  in all its pixels, and switched off leaves it as it was: `tests/march_smooth.gd`. In a headset, with and without
  `--smooth-edges`:
  `tests/xr_march.gd` (each eye drawn at every resolution, its pixels along their own rays), first by
  `tools/stand_in_headset.sh` with `--size=3 --region=0.7 --bend=0.67`. What they cost a frame (the trees too:
  `--maps=fork.copies`): `tests/march_time.gd`, which tells the pixels each time was for. Automatic resolution in a
  headset (`march_share.rs`): its rule on a made-up
  headset (`cargo test -p eternal_tide_godot march_share`), the picture there in both eyes all along while the
  share changes (`tests/xr_march_auto.gd` on the stand-in), and the real one's rate by `march_time.gd --auto`. How one
  opens there, unseen till it's known how much of it fits: `tests/xr_open.gd` on the stand-in, and the real one's late
  frames by `march_time.gd --open=3`. The lens
  clip held out near them (the drone stays where it is), and over a sphere, the Mandelbrot floor and in the rooms:
  `tests/fractal_lens_clip.gd`. The drone grown 200 times too big for where it is, on the same maps: still while it
  grows, through a hole it's aimed along, flown on all the way at the wall it's pushed at with Auto Scale on and
  stopped there with it off, the near plane short of the surface all along: `tests/point_drone.gd`. Grown at full throttle all
  through a dive: `tests/grown_dive.gd`. That a click at the wall ahead selects it, and at the sky lets go: `tests/march_click.gd`. At the
  ground of a sphere, the Mandelbrot floor or the Earth, a hair under the horizon: `tests/click_horizon.gd`.
  A test that dives at random has to pass with other random numbers too: another system's last digits make it another
  dive.
- **Auto Scale's Ahead First (`crates/core/src/ahead.rs`):** the core's tests by name (`cargo test -p eternal_tide_core
  ahead_first`); the same flight through the Sierpinski with it off and on, how often the size swings and what a frame's
  steps cost, `tests/ahead_first.gd` (any fractal map); straight and slanted dives at any map's surface with it on,
  `tests/fast_approach.gd --ahead-first`.
- **The maps made of copies (`copies.rs`), and what's shared by every fractal (`place.rs`, `surface.rs`):** the
  engine's tests, `--test copies` (places against fractions and whole numbers, the search against every piece looked
  at, and that nothing drawn moves or changes on the way in) and `--test march`. The random ones run one seed; after a
  change to the numbers or the search run some hundred others (six minutes on 4 cores):
  `COPIES_SEEDS="100 on from 1" cargo test --profile quick -p eternal_tide_engine --test copies`. Of those hundred two
  ask too much of a map, on any version so far (26 December 2026): `a_place_is_kept_in_a_map_made_anew` of a place that
  has a shorter name in the changed map, `dust_drawn_stays_as_it_is_on_the_way_in` of a dust with 5 of 8 places kept,
  drawn coarser. In the game, on maps
  `tools/copies_map.py` starts deep, in a mirrored copy and inside a branch (for disks, its `forest`: from over it,
  among the trees, a hair off the island's rim, on and in the ground, deep in a crown): the picture against the engine
  by `tests/march_check.gd` with `--drone` (its boxes too: `pythagoras`, 90 cubes up it; a city of them: `city`, five windows
  in; its bends: `horned`, five links in, where most of a view is edges and `--past=` takes them, and inside a horn), a dive and the way
  back by `tests/copies_flight.gd` (no error, no jump, a view picked a way back the same as one picked anew), a dive
  that goes on past the smallest float by `tests/deep_dive.gd`, what's outside the view left out by
  `tests/copies_view.gd`
  (turned views the same to the pixel with everything drawn), and each eye's picture by `tests/xr_copies.gd`. A map
  without a top is climbed and come home in by `tests/copies_climb.gd` (a hundred branches up, then back to the start by
  the engine's numbers: the same view, the same distance), which leaves its states for `march_check.gd --state=`. Their
  design in Blender has a check of its own (the add-on's `tools/copies_check.py`), whose `--record vectors/engine`
  writes `copies_blender.json` anew: a design's rules, and where Blender's preview has each of its pieces.
  `tests/fast_approach.gd` is for a surface that fills the view: beside a thin tree it says THROUGH of a flight that
  went past; `tests/blender_lines.gd` finds too few lines beside one (what it judges must still be ok). The lens clip
  held out, as over the solid fractals: `tests/fractal_lens_clip.gd`.
  The kinds drawn whole (`copies/cells.rs`: the Cantor cubes, the Sierpinski tetrahedron) have the same tests on their
  own maps, and one of their own: selected again when the drone is many times bigger than it's far from the nearest
  speck (`tests/copies_selected.gd`). `march_check.gd` holds places against the engine
  and no colors: those are `copies_flight.gd`'s, in a window. At a small one its pixels are big and the pieces picked
  few pixels wide, which finds more (`--resolution 320x180`). The panel's lines leave them alone:
  `tests/blender_lines.gd --none`.
- **The point below, a level's cells or tiles, its 3D frames, or what of the floor is built:** two random tests over odd
  shapes, corners, seams, folds, open edges and faces turned inside out on purpose, each held to plain searches of its
  own. `crates/surface/tests/random_dives.rs`: short dives to 130 levels down, with a check after every frame (every
  tenth over Penrose or Darb tiles, every tenth over faces up to 100 times as long as others). `random_places.rs` beside it: single places, a third each the point below, a Penrose
  or Darb map's levels as the game draws them from its faces' models, and a level's 3D frames. Every run of the Rust
  tests makes the same 200 dives and 240 places, half a minute and ten seconds; after such a change make some thousands
  of others (3 to 5 minutes a thousand dives on 4 cores, one a thousand places):
  `DIVES="2000 on from 100000" cargo test --release -p eternal_tide_surface --test random_dives`, and `PLACES="..."`
  with `--test random_places`. One that fails says its seed, and `DIVES="1 on from <seed>"` makes it again.
  Each night GitHub makes 5,000 dives and 9,000 places no run made before, on main (`.github/workflows/dives.yml`), and
  the run's page lists what failed; a night that fails mails whoever last changed its hour, and no pull request waits
  for it. New ones by hand, before a release or for a branch: `gh workflow run dives.yml --ref <branch>`, with
  `-f dives="20000 on from 100000" -f places=0` for ones of your own.
  The Blender add-on has random tests of its own, made each night too (`random_blender.yml`; `blender/docs/testing.md`).
  The first twenty thousand dives found six faults no test or review had seen, among them heights up to half off and a
  floor squashed onto one line. A fault found gets a small test of its own beside its mend: a seed is another dive as
  soon as a shape or a check is added. What they let pass, places by what can be seen in flight, says so where it's let
  pass. They don't see jumps from frame to frame or colors, and use no builder threads.
- **Engine optimizations meant to keep results:** cut both ways in place over a pilot's flight replay and compare
  (tiles and window); the engine's tests for pure arithmetic.
- **The core, its Python binding or a vector:** the Rust tests ("Quick tests" above has the quickest way) and
  `tools/python_tests.sh` (CI's Python tests on a wheel built from the checkout: the binding's replays read the vectors
  their own way, a new setting too). How the vectors were recorded, and where the scripts and the Python that did it
  are now: `spec/vectors.md`.
- **`crates/surface` or the binding's maps:** its tests, `tools/python_tests.sh`, then the add-on's
  `tools/same_flights.sh` with the new wheel, over a cells map, a Penrose map and a sphere: a speedup of one kind of
  build can starve another. Subdivision: the add-on's `tools/checks/subdivision_check.py` (Blender's own modifier).
- **Threaded code:** run concurrency tests 24 copies at once on the Mac before pushing, and the branch on Windows on ARM
  too (`gh workflow run wheels.yml --ref <branch>`): a race once showed only on that slow machine, which runs for main
  and a release, not for a pull request.
- **What reads a keyboard, gamepad, radio or Quest controller (`helm.gd` says who flies), and the panel's own devices:**
  `tests/who_flies.gd` (devices plugged, pulled out and swapped, the panel opened and shut in between, a radio's
  channels as Android gives them, a controller announced again in flight), and `tests/xr_handover.gd` in a made-up
  headset. `tests/joypads.gd` makes up a radio or a gamepad for a test, down to the events Godot sends for a real one:
  none has to be plugged in, and one that is doesn't count.
- **The panel's numbers and what it shows:** `tests/ui_typed.gd` types them; `tests/loop_shown.gd` holds the Loop and
  Scale Limits shown on each kind of map against what they do there. A setting that does nothing on a kind of map isn't
  shown there (`"on"` in `ui_layout.json`).
- **The maps' folders, in the panel and on the menu's Worlds page:** `tests/ui_folders.gd`, over a made-up list of maps,
  by a controller's steps, the keyboard and the mouse, and in the headset's narrow view.
- **The menu, the lesson or the Easy controls:** `tests/menu_check.gd` (with `--menu`), `tests/lesson_check.gd` (a
  made-up beginner flies it with each device), `tests/lesson_lets_go.gd` (what the lesson turned stops with it, whatever
  flies), `tests/easy_controls.gd`, `tests/menu_watching.gd` (a Mac that follows a pilot: with `--menu --spectator`),
  `tests/follow_nobody.gd` (one that finds none) and `tests/flown_by_hand.gd` (every world from the menu, by keys and a
  made-up radio); all run without a window, but the lesson's words are looked for in the map's picture only in one. In a
  headset: `tests/xr_first_start.gd` (with `--menu` and a new profile), first by
  `tools/stand_in_headset.sh`.
- **What's drawn by a pixel's size, or the view's resolution (`resolution.gd`, `view_share.rs`):**
  `tests/auto_resolution.gd` (a made-up graphics card, so any computer will do), and the map held still at a
  `scaling_3d_scale` of 0.5 beside 1: the same picture, softer. What counts the view's pixels asks for its
  `scaling_3d_scale` too (`low_pass::lens()`). A test's or a movie's view is always drawn whole, without
  `--auto-resolution`.
- **What the game says where it can't run (`start.gd`):** `tools/start_check.sh <out>` (Linux): with no Vulkan, with the
  extension away, and drawn by the processor. `tests/pressed_as_it_loads.gd`: keys pressed before the first frame.
- **The headset's code, for a PC's headset too** (`xr.gd`, `menu.gd`, the settings' defaults, `vr_controllers.tres`):
  `tools/regress.sh <out> standin`, 14 minutes on any Linux machine, no headset and no graphics chip needed (what
  to install: `tools/stand_in_headset.sh`'s head). It flies the PC headset's test (`pc_headset`: its own defaults, every
  button of an Index's, the wearer's place, the first start, a flight, the end) and the headset's marked `@standin`, all
  but two: the panel, the menu, the first start, the hands, the throttle, the camera, the clips, the HUD in each eye,
  the Earth's sky, what two eyes see of the floor's levels, and each world opened. A frame there can take half a second
  and its head sways, so a test holds a stick or a button by the game's time, not by the clock, and compares with the
  head's place late in a frame (`xr_panel_list.gd`, `xr_air.gd`). [pc-vr.md](pc-vr.md) has what that can't tell; what's
  left for the headset itself before a release is in [quest.md](quest.md#before-a-release).
- **Anything at all:** `tools/regress.sh <out> mac` (the verdict tests the batteries don't fly; `quest` in the
  headset, `standin` in the made-up one). A test passes only if it says PASS and the game then closes by itself: a crash
  or a hang after it is a FAIL, and so is a name that isn't in the list.
  This repo's own maps (`vectors/maps/`, and the sphere maps made from them) are lent to `godot/maps/` for the run where
  it hasn't them, and taken back at its end, a stopped run's too: what was there stays. One run at a time in a checkout.
- **The runners themselves** (`regress.sh`, `regress_ci.sh`, `godot_test.sh`, `soak.sh`, `flights.sh replay` and
  `pull`): `tools/regress_verdicts.sh`, 15 seconds on Linux or a Mac: a made-up Godot that passes, fails, crashes, hangs
  or says nothing, and what each has to come out as; and a made-up headset with flights to copy. GitHub runs it before
  the game's tests. (Its crashes are kills on a Mac: each real one opened a window there, "Godot quit unexpectedly".)
- **What keeps the game from flying** (a map that can't be opened, a radio or gamepad that isn't there) and Esc:
  `tests/cant_fly.gd`, with no controller connected; `--shots=<folder>` for a picture of each line it says.
- **Orbit, zoom, or the pose drawn between two steps:** `tests/orbit_height.gd` on a sphere map: the height held as the
  drone orbits, from a few loops down to where the globe's center is past what its numbers hold, and in a movie of it.
  (Not on the Earth: its hills change the height.)
- **Loading a map, the panel's settings on it, or what a followed flight carries:** `tests/reload_map.gd` on a map of
  each kind (its file changed, broken, put back, changed with a setting and in a pause while it's flown, by an
  autopilot's dive and by the sticks; `--with=<file>` for another shape under the drone). A tree without a top fails its
  CLIMB with "another SIZE": the drone grows past its start there, as it's meant to. One run at a time: they share a
  folder.
- **How a flight starts, a flight mode, Camera Tilt, or what the drone's flight reads of a map's settings:**
  `tests/same_start.gd` (20 s, headless): the repo's maps flown in every flight mode by the sticks, the view, the speed
  and the readouts held to flights of the same maps in Blender (`vectors/starts/flights.json`, which the add-on's
  `tools/checks/same_start.py -- --write` writes). When the flight is meant to change, it changes in both, and the file
  is written anew. For maps of your own: the check with `--write <file> <maps>`, the test with
  `--flights=<file> --maps-in=<folder>`.
- **A new thread, a map let go, or a function of a script's handed to Godot to call later:** `tools/quit_check.sh <out>`:
  the app closed right after a load, in a dive and in a map's change, with the engine really taken out of memory as the
  headset does (Linux; a thread still at work then falls and is named), and as a map's picture is read and saved (Linux
  with xvfb-run, or a Mac: Godot crashes as it closes if it still holds a script's function then).
- **Over time:** `tools/soak.sh <out> <map> <minutes> [mac|quest]` (memory, video memory, nodes: FAIL where one
  grows, or where the flight ends before its minutes are up).
- **The spectator view and the link:** `tools/link_check.sh`, `tools/follow_compare.sh`, `tests/spectator_cost.gd`
  (`--no-link` for a plain follower). Measured: Wi-Fi lost 1 packet in 1751, the cable none; the Quest at 72 fps
  while sending; 30-minute soaks with the spectator alone at 60.0 fps every minute, pilot and spectator on one Mac 55
  to 59.

**Comparing runs:** `tools/battery_compare.py` holds two runs side by side: a pass that isn't one any more, for whatever
reason, and a test that the later run hasn't are flagged too. The headset battery copies the user's
profile, so their settings (antialiasing above all) change its frame rates: its summary's second line says the
settings and the comparison prints SETTINGS DIFFER. Compare pass and fail always, fps only between runs with the
same settings; CPU-side numbers (rung ms, stats) compare regardless. One run can't tell a fast dive's flat-frame
count apart: 4 or more runs a side. A "regression" from 6 dives a side isn't one until the baseline has run twice.

## Running the tests

- **Every test runs with a test profile** (`--profile=user://test_profile_<name>.json`), never the user's own
  `profile.json`: a test that changed a setting once wrote the user's real profile.
- **Godot only through `tools/godot_test.sh`** (`<out> [Godot options] -- --map=... --test=...`; it writes
  `<out>/log.txt` and adds `--out=`) or the tools built on it. Godot brings itself to the front as it starts,
  whatever the launch options (`open -g` isn't enough), so a `--test=` run hides the app from inside
  (`crates/godot/src/window.rs`) and keeps drawing hidden: frame rates hidden and shown are the same. `--show` among
  the flight's arguments leaves a test's window up. To check which app is in front: `lsappinfo info -only pid,name
  "$(lsappinfo front)"`. A window someone brings forward and maximizes skews its fps (pass and fail still hold).
- **A test script with a parse error leaves a hidden Godot running forever** (godot_test.sh waits on it): run
  `--check-only` on every new test script before flying it.
- **A leftover test Godot** (from a killed run) blocks the next launches: stop it (only test Godots, never the
  user's own) before a new batch. `godot_test.sh` traps TERM, INT and HUP and stops its Godot.
- **The Mac's extension:** `cp target/release/libeternal_tide_godot.dylib
  godot/bin/libeternal_tide_godot.dylib.new && mv -f godot/bin/libeternal_tide_godot.dylib.new
  godot/bin/libeternal_tide_godot.dylib`. Copied in place, macOS kills Godot as it loads it (it caches a binary's
  signature per file: `SIGKILL (Code Signature Invalid)`, intermittently). A batch whose runs all end within seconds
  with empty logs: look in `~/Library/Logs/DiagnosticReports/Godot-*.ips` first.
- **Godot's own errors in any test's log are a FAIL**, as are script errors (every test counts them into its
  verdict; read `errors.txt`). GDScript has no `%e` or `%g`: use `String.num_scientific()`.

## On GitHub's Macs

What's only pass or fail needn't wait for the user's Mac: `.github/workflows/mac.yml` runs it on one of GitHub's,
free for a public repo. It holds the engine's tests with those held to a Mac's math to the last bit (every other
platform skips them), the Python tests on the Mac's wheel, and `tools/regress.sh <out> public`: the game's verdict
tests, its window drawn by Metal, on this repo's own maps and those its tools make (the solid fractals, the trees:
`march_*` and `copies_*` in the list).

- Start it with the label `mac` on a pull request (off and on again for another run), or by hand: `gh workflow run
  mac.yml --ref <branch>`, with `-f what=engine` or `game` for half of it, `-f tests="ui_keys arch_pop"` for some of
  the game's, `-f script=tools/<name>.sh` for a script of the branch's own as well (`-f what=script`: that alone).
- **When a change needs one** (the user's word, 24 December 2026): only when it could go otherwise on a Mac, and once in
  full (`-f what=all`) on the commit of each release. Every other change merges on its own checks and its group's
  ("Finished changes in groups", below). Rather by hand, with no more than the change needs, than by the label, which
  flies everything, 40 minutes:
  - What the engine works out for a floor, a frame, a sphere's pieces or the Mandelbrot's search: `-f what=engine`, 7
    minutes. 15 of its tests go by a Mac's math to the last bit (`built.rs`, `sphere_pieces.rs`, `motif.rs` ...), and
    everywhere else they're skipped.
  - A shader, a material, the order things are drawn in, the renderer's settings, a new Godot: Metal draws them there. The
    picture tests of what's drawn so, say `frames_view frames_inside arch_pop still_view fog_match` for the floor and the
    frames, `march_menger march_bulb copies_fork copies_forest` for the fractals.
  - The window, full screen, the keys and their Mac defaults, sound (`window.rs`, `ui.gd`): `hud_clock ui_keys
    menu_check sound_check`.
  - Threads, closing the app, files, sockets, memory (`process.rs`): `link_switch spectator_switch paused_load
    reload_map`, whichever starts and ends what changed.
  - What only a Mac flies, when the change touches what it checks: `drone_shift` (the drone moved by the head's
    steps, orbit's mark), `sphere_modes` and `sphere_tiles_check` (the sphere maps' ways of drawing, their tiles),
    `sphere_frames_flight` and `xr_yoyo` (frames late or missing on the way), `replay_movie`.
  - Not for docs, tests, tools, Python, maps, the headset's own code, the panel's texts and layout, or rules in GDScript
    and Rust that Windows and Linux go through as well. That the Mac's own code compiles, `tools/check_systems.sh` says
    on a pull request, without a Mac.
- GitHub has few. Of the first 14 jobs (23 and 24 December 2026) 8 got one, after 3 seconds to 19 minutes, and 6 were
  cancelled after 15 to 24 with "not acquired by Runner". That's GitHub's capacity, not the code: run it again.
- The extension and the engine's tests are made on Linux first (`mac_builds.yml`, 6 minutes), or found, if they've been
  made for the same Rust code before. Only then does it ask for a Mac.
- What a pass there leaves out: the maps that aren't public. A made-up one is flown in the place of each (the runner's
  line names it): since 24 December 2026 curved ones, with corners of three to nine faces and seams
  (`tools/curved_maps.py`), where it was a flat floor before. They're small, with none of the author's own shapes, so a
  change to the floor, the frames or a smooth map still flies its own maps on the user's Mac before a release.
- Nothing timed: its graphics chip is an M1's shared with others. No frame rates, heat, batteries or pops.

## On GitHub's Windows and Linux machines

Every pull request that changes the game or the engine flies the game's tests there too (`.github/workflows/game.yml`,
"tests"): those marked `@pc` in `tools/regress_tests.txt`, by the same `tools/regress.sh <out> public`. So a break on a
PC, or one anywhere, shows before the merge and without a Mac.

- A push flies them on Linux, and only those its change can break: a change to the endless rooms alone flies no tree,
  one to `main.gd` flies all (`tools/tests_for.py`, which has the rules; `python3 tools/tests_for.py origin/main` names
  them for the checkout you're in). Up to three machines share them, some 8 minutes. A draft's push flies none.
- All of them, on Windows too, and the slow ones, fly for a group (below), on `main` after a merge that no group has
  tested, and when they're started by hand: `gh workflow run game.yml --ref <branch>`, or with `-f tests="ui_keys
  arch_pop"` only those named, on Linux and Windows.
- A new kind of map, or a part of the game split out of another: give it its line in `tools/tests_for.py`. Until then a
  change to it flies everything.
- Before the merge everything is flown once, for a group of finished changes together ("Finished changes in groups",
  below).
- What's made as it ships (the extension for Windows and for the Quest, the exported games, the Quest's app) is made
  with those: for a group, after a merge without one, by hand, and in a pull request that changes how it's made
  (`tools/what_to_run.py`). In every other one the code and its tests are only compiled for Windows and the Quest ("the
  game's Rust code").
- They have no graphics chip. The game is drawn by the processor (Vulkan by Mesa's lavapipe), 2 to 20 pictures a second:
  every shader is compiled and every picture is right, but nothing there is timed. (All but right: where two triangles
  meet, a picture drawn over the whole view has its diagonal, a block of 4 by 2 pixels whose first one is the other
  triangle's can lose a color of the sun's light, red specks a pixel or three big. lavapipe's fault, not the shader's.)
- `@pc=headless` flies a test without drawing at all, at 72 frames a second, for one that looks at no picture: it's
  steady and quick there. `@pc=beside` the same, four at once. Started by hand (`tools/godot_test.sh <out> --headless`)
  nothing holds the frames back, and 20 of them can go by within one step of the flight, 0.01 s: `--max-fps 72`, and a
  test waits for so much of the flight, not for so many frames (`frames()` in `who_flies.gd`).
- `@pc=slow` are the slow ones, the floor's and the frames' pictures above all: Linux machines of their own fly them
  (`SLOW=1`), two at once, Windows none. One that doesn't pass beside others is flown again alone, and its line says so.
- The headset's own code: a Linux machine of its own flies the tests that hold up in a made-up headset
  (`tools/regress.sh <out> standin`; marked `@standin` in the list), and then looks at what the game says where it can't
  run (`tools/start_check.sh`): on `main`, by hand, and for a change to what they go through. How fast it is and how it
  looks worn stays the headset's.
- `@pc=no` leaves a test out there: what goes by the frame rate, and `sphere_modes` and `sphere_tiles_check`, 25 and 20
  minutes there. The list's head has why, for each.
- A new test has one of these marks from its first day (`python/tests/test_tools.py`, which every pull request runs,
  asks for one), and the pull request that brings it flies it on Linux three times (`NEW` in `tools/regress_ci.sh`): the
  user gets an email for each run that fails, so one that passes now and then has to show there. (One that fails beside
  others and passes alone is red too, while it's new.) Try it on Windows as well before the merge: `gh workflow run
  game.yml --ref <branch> -f tests="<its name>"`. The same goes for an older test that gets a mark in place of `@pc=no`.
- The same on a Linux machine of one's own, or a cloud session's: `apt-get install zsh xvfb mesa-vulkan-drivers`, the
  extension in `godot/bin/`, then `GODOT=<Godot's program> tools/regress.sh /tmp/out public [names]`.

## What the maps draw: the speed alarm

A map that draws much more after a change is slow in the headset, and that used to show only when someone timed it there.
GitHub counts it for every change to the game or the engine (`.github/workflows/game.yml`, "what the maps draw", some 3
minutes): each public map is flown down the same dive, stopped at nine moments, and the triangles that are in the view
and face the eye are counted at each, and the draw calls. A map that draws a tenth more than `tools/draw_limits.txt` says,
or a tenth less, is a FAIL, and its line says what grew, from what to what. The list stays as it is till someone writes it
anew, so a map can't grow past it by small steps either.

- **It failed and that's meant** (more detail, or a gain): `tools/draw_limits.py --write <map>` writes its counts anew, and
  the pull request says why. A gain is written down too, or a later change could take it back unseen.
- **It failed and that's not meant:** `tools/draw_limits.py <map>` flies it where you are, a minute or less, and `--out=`
  keeps the log: `DRAWN` lines, one a moment, with the height. The words at the end of a map's line are its flight's own:
  with `--frames-whole` or `--floor-whole` there, in a copy of the list (`--list=`), what's left out of the view is drawn.
- **What a count is worth:** it tells how a map's own drawing changed: it's the same on every machine and from run to run
  but for 1 to 3% (what's built in the background lands in another order). One map against another it tells only roughly.
  Of 15 scenes timed in the headset (December 2026) the seven with under 0.55 million on average held 72 frames a second,
  six of the eight with more didn't: the chip draws in bins, so a big triangle that lies in many costs it more than a
  small one, and each is counted once here.
- **What it doesn't see:** a pixel's own cost (the solid fractals, the spheres and the endless rooms are few triangles and
  much shader), the builds' and the frame thread's time, and what's drawn because a build came late, as each moment waits
  till all are in. The headset's timing stays what counts.
- **How it counts:** Godot's own number has every triangle sent, those behind the eye and facing away too, which cost next
  to nothing. A layer between Godot and Vulkan (`tools/draw_count.c`) asks Mesa's driver how many are left. That driver
  counts before it leaves out the faces turned away, but for triangles drawn as outlines, so everything is drawn as
  outlines meanwhile: the pictures are of no use, and only this driver's counts are. A big scene's blanked groups (maps.md,
  "Scene maps") would be counted so too, so all of its groups are sent here: what's in view and faces the eye stays the same.
- **A new public map** gets a line of its name with nothing between the bars, then `--write`. A map whose dive ends in the
  bare surface gets a slower one (`--dive=<heights a second>` at the line's end).
- **Maps that aren't public** are held to a list of their own, kept off GitHub: `--maps=<their folder> --list=<the list>`
  ([quest.md](quest.md), "Building and installing").
- On a Linux machine of one's own, or a cloud session's: `apt-get install zsh xvfb mesa-vulkan-drivers libvulkan-dev gcc`,
  the extension in `godot/bin/`, the project imported once, then `GODOT=<Godot's program> tools/draw_limits.py`.

## Finished changes in groups

A pull request's own push runs what finds most faults, quickly. The rest, Windows, the slow tests, every test for every
change and the builds as they ship, is an hour and a half of machines, and it's run once for three to five finished pull
requests together (`.github/workflows/group.yml`), some 20 minutes. Main then doesn't run it again.

1. Their own checks green, `tools/group.sh start 131 129 138`: they're joined onto main in that order, each a commit, and
   everything runs on the join. A conflict between them shows within seconds, before anything is started: leave one out,
   or have it mended. One alone can go this way too, when it can't wait: `tools/group.sh start 131`.
2. When it has passed, each is merged by itself, squashed, in that order. Before each merge `tools/group.sh counts <run>
   <pull request>` says whether the result still holds for it: it does while neither the pull request nor one joined
   before it has changed since, and main has gained nothing that changes the same files. It names what else main has
   gained: see that it isn't something the change builds on.
3. When it has failed, the run names the tests. `tools/group.sh start -t "<those tests>" <half of them>`, and the other
   half beside it, then the half that fails halved again: a few minutes each. The half that passes is as good as a group
   that passed, since all else has passed on the whole. The one at fault is mended and goes with the next group.

A change to notes, or to nothing the game or the engine reads, needs none. One that changes a workflow can't go in a group
(GitHub lets no run push such a change): its own run tries the new workflow, and by hand on its branch the rest (`gh
workflow run game.yml --ref <branch>`, `wheels.yml` the same).

## The Mac's timings

The Mac is a fanless MacBook Air M1 with 8 GB. Its main-thread timings swing 2 to 10 times with heat, earlier load and
memory: the same replay's heaviest rung cuts took 84 to 134 ms on a warm afternoon and 10 to 16 ms that evening from a
cool Mac. A/B runs back to back on a hot Mac once read as a regression of their own. The battery warms the Mac by
itself: its smooth maps' climbs 30 to 45 minutes in have failed by a frame or two that passed by turns on a cool Mac
right after.

- Before a Mac timing A/B, check the thermal state is nominal (`ProcessInfo.thermalState`, from a small Swift
  sampler logged every 10 s beside the runs; `pmset -g therm` says nothing on this Mac).
- Fly the builds by turns (A B A B), not A A then B B.
- Rerun a "bad" result on a cool Mac before calling it a regression or bisecting it.
- No compiles or other heavy work beside a battery or a timing test.
- The headset's numbers count most.

## Lessons

- Ask what the pilot sees in a screenshot before analysing it (one was read for lines and warnings when it was about
  layering and missing frames).
- Any change to when things are built or tagged needs a test that follows the real tick's order.
- A pop check sees only changes from one settle to the next: slow drift needs a fresh build compared with the kept
  one.
- When a measurement says something is free, check that the thing measured is actually drawn.
- Never microbenchmark while A/B flights run; time a candidate's whole cost without probe wrappers inside it (they
  inflated a function called 70 times a frame).
- Never edit the code while flights are in the air (flights launched mid-edit fail).

## Suite lessons

- The headset's soak runs first, on a cool headset: after a 3-hour battery it's at 50 °C, held to half rate, with
  some 200 long frames whatever the build.
- A fresh APK's first fast dive on a map may hitch once (41 to 72 ms): rerun before calling it a regression.
- A flight soon after a headset battery isn't a fair frame-rate reading (once 4 minutes after one, the thermal guard
  put the display at 90 Hz and the app at 45 fps): let it cool, and say so.
- When the local commits pile up past what targeted runs can cover (big refactors, 15 or so floor or frames
  commits), say so rather than letting them wait for the next suite.

## The flight recorder

The game logs every flight to `user://flights/<when>_<map>.jsonl`, from the pilot's first touch of a control in it (a
map only looked at has none); the last 100 are kept, and no more than 1 GB of them: the oldest goes first. It records
the drone's state 10 times a second (what `--replay-state` follows) and, each second, fps, the longest frame and where
its time went (tick parts, the flight's step, process, render and GPU ms), the process's memory (`process_mb`),
triangles and draw calls, and the map's stats line. Since 28 December 2026 also the two sticks as the HUD's gimbals
show them, at each frame (up to 100 a second), whichever controller flies (Quest, gamepad or radio; the keyboard alone has none), the panel open or not: the `"k"` lines,
main.gd's `flight_log` says how they read. That's 42 to 62 MB an hour, some 7 of them the sticks'. Past 64 MB the states
and sticks come half as often, past 128 a quarter, so a game left running doesn't fill the disk. A log from before has no
sticks, and replays the same. In the endless rooms a state says only what's new of the walls crossed since the line before
(`crates/godot/src/rooms/told.rs`); fly.gd's replay reads it back whole.

- `tools/flights.sh pull` copies the headset's flights (it must be awake) to `flights/quest/` and the Mac's to
  `flights/mac/` (git-ignored), those that aren't there yet: nothing takes them away there. `tools/quest_hold.sh off`
  does it too (`pull quest`, the headset's alone), so the flights are copied each time the headset has been used for a test; `list`; `report [<flight>]`
  (`tools/flight_report.py`: `--all`, or `--around HH:MM:SS`, a screenshot's clock time, for the ten seconds either
  side); `replay <flight> mac|quest [out]` (one that isn't followed to its end says REPLAY FAIL, and why).
- Pictures at moments of a replay: `--test=res://tests/replay_shots.gd --at=<s,...> --shots=<folder>`.
- What the map swaps under a still view: `--window --spectator --no-link --replay-state=<a flight> --replay-from=0
  --replay-hold=<s> --test=res://tests/hold_swaps.gd --shots=<folder> --only=floor --build-slow=4` flies a recorded
  dive (`--record-state=<file>` on any flight) to that moment, holds it, and prints a `HOLD SWAP` line with the levels
  before and after for each frame the picture changes (its two pictures saved), till nothing has changed for
  `--settle` s. The same moment started at (`--replay-from` the same) is its builds made fresh, to hold against. A
  jump of a slow dive without the dive's luck; written in the cloud (software drawing), not run on the Mac yet.
  `--then=<s>` (with `--replay-from` and `--replay-hold` the same earlier moment, and `--build-slow=32` so the
  builds land one at a time): the floor built fresh at the first moment, then moved in one step to the second and
  held, so each level's swap is the same pair of builds every run. `--rank=<n>` draws one level alone, `--no-body`
  without the map's own surface.
- The frames' pieces outside the view aren't sent to be drawn (`frames/view.rs`; `--frames-whole` draws them all, as
  before 22 December 2026, for a before and after in one build). `tests/frames_view.gd` proves the picture the same:
  a still drone (or a replay held) seen from some 440 views, each drawn both ways, 0 pixels differing; with
  `--flight=<s>` it flies instead, no pictures, every frame's choosing checked a piece at a time. Both ways also
  check what's drawn against each eye's own view as the host gave it (the headset's two; off the headset
  `--flight=<s> --eyes=<apart>` gives two such eyes). In a headset its pictures are both eyes' (`eye_pictures.gd`),
  which compare only with the head held still: `--held-eyes` takes them from two cameras of its own, fixed where the
  eyes were when it began (a real headset's tracking drifts). The floor's built levels are checked by the same test
  (`floor_view.rs`: their pieces outside the view blanked): the same pictures, each eye's own view against the
  pieces' balls, and with `--floor-both` each view drawn with the levels' polygons in the order they were built in, as
  before they were laid in pieces (some pixels a view may differ, where polygons overlap: over `SEAMS` fails), and
  every triangle of theirs held against those (one missing or out of place fails: a lost piece can be fewer pixels
  than the overlaps are).
  `--floor-whole` flies any run with the levels so and everything drawn, to measure against. `--levels-at-once` has a
  level built again swapped in one frame, as till 31 December 2026, not brought in over twelve. Godot's own counts of
  triangles have the blanked ones in them. A flight
  proves the floor only if it draws built levels: a slow dive does, a fast one with `--built-floor`. Two flown runs
  can't be compared for this on a smooth map: their builds land at different frames (two runs of one version differ by
  hundreds of pixels, more with the machine busy).
- The frames' beams are drawn without their faces turned away, unless an eye is inside one (`frames/inside.rs`).
  `tests/frames_inside.gd` compares the picture with both sides drawn, at moments along a flight, those inside a beam
  first: `--window --spectator --no-link --replay-state=<flight> --replay-from=<s>` with the flight's map, over its
  surface there (it says how many of its pictures were from inside a beam; none: try another part of the flight).
  `tools/regress.sh` flies it on the newest flight of the smooth monkey.
  `--frames-both` draws both sides always, as before 23 December 2026, for a before and after in one build.
- A replay's own fps in the headset is lower than the pilot's: frame rates come from the pilot's log; replays are
  for behavior and for the Mac's view of the same flight.
- The frames' builder logs `SLOW BUILD` for a build over 0.3 s: look for it in a replay's log.
- The wearer's own headset screenshots cost 2 to 3 s at about 20 fps in the log (the system's capture, not the app).
- The log records the drone's pose, not the raw sticks: a stick's range can only be inferred from turn rates. The
  user's RadioMaster Pocket's roll gimbal at times reads only about -80 to 80 of -100 to 100 (a fault of the radio,
  not the code; about 297 degrees a second of roll at their settings instead of the full rate): when the user
  reports odd roll handling, ask which controller they flew first.
- `tools/flights.sh movie <flight> [<out.mp4>] [--from=<s>] [--to=<s>] [--size=1920x1080] [--fps=60]` makes a video
  of any logged flight, from the drone's camera, as smooth as it was flown (`tests/replay_movie.gd`; ffmpeg needed). It
  sets the flight's clock itself, a picture at a time, and each picture waits for all its builds (`settled()`, every
  map's; its last line says how many didn't get them in time), so a fast Mac and a busy one make the same video. No HUD
  and no text but a map's credit, or with `--hud` the crosshairs and the velocity marker too; edges multisampled 4x, as
  in the headset at its smoothest.
- The README's moving pictures (`docs/media/`) are such movies, with `--hud --fps=30`, made small and turned into WebP,
  which GitHub plays by itself where it won't play a video of the repo's: `ffmpeg -i <movie> -vf
  "scale=800:-2:flags=area" <folder>/%04d.png`, then `img2webp -loop 0 -kmin 0 -kmax 1 -d 33 -lossy -q 30 -m 6
  <folder>/*.png -o <out.webp>`. All the movie's pictures are kept (30 a second made 24 leaves out every fifth: a
  stutter), and each is whole (`-kmax 1`): ffmpeg's own WebP keeps what changed little since the picture before, and a sky
  had smudges of old ones for seconds. The sponge is the hardest there is to pack, 1 MB a second. Every version stays in
  the repo's history: add one only when it's final.
- How it's smooth: the log's 9 states a second are put on a curve (`drone.rs`'s `state_between()`, the maps'
  `flight_between()`; `--replay-smooth` on any replay), each first carried into the world of the nearest across any
  loops, recenters and wraps between them (each map's `placing()`; a new map kind needs one). On a map with a center
  the curve goes round it (`Moving::over()`, the class's `$center` in `flight_funcs!`), or an orbit would be drawn under
  a globe's ground: `tests/orbit_height.gd` holds its height. A scene's jumps aren't
  in its states but as a count, so they're worked out from the two states (`scene_jump()`). `tests/replay_smooth.gd`
  flies a map, keeps every frame and holds the curve against them: on most maps 99 in 100 are within a hundredth of
  the drone's size (16 hundredths at most, on a scene looping by 4 twice a second), and with every stick thrown from
  end to end the turn is within 2.2 degrees. So the states aren't logged every frame: the logs would be five times as
  big and the headset would write them as it flies, for a course the curve already has, and flights already logged
  would have stayed as they were. A dead stop is rounded off, and a knock and back within a tenth of a second isn't
  seen. Where the nearest thing changes many times between two states (the Cantor cubes, the Mandelbox) the drone's
  size there is a guess, up to a quarter off: as even to watch, but not quite the course flown.
- A plain replay (without `--replay-smooth`) still holds each state till the next, 9 a second: what the pilot's app was
  given is what the tests and batteries follow. The spectator's link blends two states at a time (`ErFlight.blend`), and
  across a loop shows the nearer.
- A pilot's report of low fps, lag or something odd: pull, report around their screenshot's time, replay on the
  Mac, then fix. Replay their flight with the pop detector: `--replay-state=<flight.jsonl>
  --test=res://tests/xr_loops.gd --only=floor`.

## Test gaps

A gap is anything the pilot sees that the tests passed, or a test that lied (passed broken, or failed on an artifact
of its own). When one is found:

- **Plug it:** build the test that would have caught it, in `tools/` or `godot/tests/` (not a scratch folder), and
  rerun the case that exposed it to prove the plug catches it. A gap found by a hand-run check goes into a battery
  the same day, with the pilot's real numbers as its parameters (from the flight logs) and a faster-than-pilot twin.
- **Record it:** one line below (date, what was missed, the plug).
- **Keep it plugged:** before reporting a change, run every plug that applies and say which ran. Never drop one
  silently: mark a moot one retired, with why.

The same kind of gap has come back again and again (arches missing in fast dives, backward climbs, glides and turns,
the pilot's real dive speed, Godot's own errors), each time plugged only for that case: plug the kind.

### The registry (Godot and the headset, from 2 December 2026)

- 12-02 the headset's fog showed silhouettes the desktop's hid -> `tests/fog_match.gd`.
- 12-02 the headset had no tests -> `tests/xr_*.gd` through `tools/quest_test.sh`.
- 12-03 no test pointed a controller at the panel -> `tests/xr_panel.gd`'s stand-in controller.
- 12-03 the Earth had no network-free test -> `--tiles=synthetic`, `tests/earth_synthetic.gd`, crates/earth's tests.
- 12-04 one picture is not two eyes (the Earth's orb at different angles per eye) -> look at both halves of the
  headset's `.full.png` for anything placed by where the eye is.
- 12-04 a controller's whole way in was never tested -> `tests/radio_panel.gd` moves a joystick's axes (since 12-25 a
  made-up one's, everywhere: it had run only by hand, a radio plugged in).
- 12-05 per-frame script errors hidden behind a PASS -> every test counts script errors into its verdict.
- 12-05 nothing compared the plain surface with the design -> `tests/surface_under_design.gd`.
- 12-06 one map, one aim -> `tests/click_what_you_see.gd` on all maps of a kind before saying a kind works.
- 12-06 only straight at the nearest point -> `tests/fast_at_what_you_see.gd`.
- 12-06 only at rest (the Earth's orb shows while the drone's size changes) -> `tests/xr_air.gd`; the orb a third
  time: test the pilot's own moment.
- 12-06 only from outside -> `surface_under_design.gd --inside`.
- 12-06 GDScript's missing `%e`/`%g` and a test went on to PASS -> `String.num_scientific()`; errors counted.
- 12-06 the headset's HUD (`xr.gd`) lacked features of the screen's (`hud.gd`) -> touching one HUD, diff the other.
- 12-07 a surface that isn't there passed `surface_under_design` -> it fails on no drawn surface; `nearest_part.gd`
  fails when over 10% of a dive has none (an excuse in a test is a bug report unread).
- 12-07 a shader change shipped unmeasured in the headset (2.3 ms of GPU) -> shader changes measured in the headset.
- 12-07 headset fps polluted by the display's own 72 to 90 Hz switch -> check the refresh rate before reading fps.
- 12-07 nothing grew the drone huge on the Mac (float32 clip planes past about 1e18) -> `tests/grown_view.gd`.
- 12-08 nothing pushed the headset's clip planes far (multiview culling fails past about 500 km) ->
  `tests/xr_lens_clip.gd`.
- 12-09 no test asserted the floor's finest level follows a dive on smooth and Darb maps -> `surface_level` in the
  headset battery.
- 12-10 float differences on Linux and Android that the Mac's libm hides (a runaway split ran CI and the Quest out
  of memory) -> the engine's test binaries also run on the Quest (`cargo ndk test --no-run`, `adb push`, run with
  `ERC_VECTORS`).
- 12-10 tests counted uploaded floor levels as empty -> ask `RenderingServer.mesh_get_surface_count(rid)`; uploaded
  meshes carry the meta "triangles".
- 12-10 `timeout N tools/godot_test.sh` never stopped Godot -> godot_test.sh traps TERM, INT and HUP.
- 12-10 nothing flew across a many-faced vertex deep down -> the engine's `darb_corner_ticks.rs`
  (`a_flight_across_a_vertex`).
- 12-10 Fly by the Core read a stale `matrix_world` at flight start -> `matrix_basis`; a moved-world scenario in the
  add-on's `core_flight_check.py`.
- 12-10 no test flew as the pilot does (autopilot 0.3 heights a second against their 2 to 40) -> fast, faster and
  pilot runs in both batteries.
- 12-10 pop-ins couldn't be told from the view's own motion -> `xr_loops.gd`'s still view.
- 12-10 sphere frames flown only 120 halvings deep -> `sphere_frames_flight` past 2^1041.
- 12-11 "72 fps on later passes" was fewer triangles drawn, not speed -> the flight log records each second's
  triangles and draw calls.
- 12-11 three fixes built on a guessed cause of pops -> switch features off in a copy first; when a switch removes a
  symptom, list everything else it changes.
- 12-11 the autopilot's pop test isn't the pilot's flying -> replay their flight with the detector.
- 12-11 a floor blank in every fast dive passed everything -> "XR LOOPS FLAT" (frames under half or a fifth of the
  median pattern) and the fast, faster and pilot runs. Still open: fast climbs at the pilot's speed, fast dives with
  fast sideways flight.
- 12-11 hours of theory on a flat frame -> print each drawn node's color beside the picture's pixel; difference
  pictures.
- 12-11 the stats line counted only built levels -> a new way of drawing goes into every instrument that counts.
- 12-11 Blender's n-gon fill breaks on a repeated corner -> dedupe corners after any cut.
- 12-12 an approximated keep_near cut blanked the smooth and Darb floors in fast dives while the flat plane passed
  -> never approximate keep_near; floor changes verified on all the substitution maps.
- 12-14 the batteries ignored Godot's own errors (41,151 lines in a PASS) -> Godot's errors in any test log FAIL.
- 12-14 intermittent floor changes passed a single dive -> `tools/floor_repeat.sh` in the suite.
- 12-14 the code review's gaps: 66 of 92 verdict tests never rerun -> `tools/regress.sh`; the app's own warnings
  uncounted -> counted; no climb in any battery -> `xr_yoyo` per map; nothing over 2 minutes -> `tools/soak.sh`.
- 12-14 a race only CI's slow Windows arm64 hit -> concurrency tests 24 copies at once on the Mac before a push.
- 12-14 one run can't tell a fast dive's flat-frame count apart -> 4 or more runs a side.
- 12-14 built and build-free floors never compared -> `tools/floor_truth.sh`.
- 12-15 a rename into a closure placed every other world's build wrong, held pictures identical -> the loops test
  beside held pictures for host refactors.
- 12-19 nothing free saw the Earth's sky against the globe in the headset -> `--tiles=synthetic-globe`, regress
  `xr_sky`.
- 12-19 late-build jumps depend on the Mac's load -> `--build-slow=<n>` (`floor_repeat.sh` defaults to 4).
- 12-22 a pop's cause was read from the last of `xr_loops`' three level lists and its `--pop-stats` lines (a surface
  swapped, a level's first frame), and it was the step before's (a build replaced): the picture a frame reads is the
  one drawn the frame before -> a pop's cause is in the first step of its three lists, the stats' are the frame after's.
- 12-22 `xr_loops`' still view, drawn as the camera was a frame ago, was lit as it is now, and without what the turned
  view leaves out: a frame where the autopilot's aim snapped counted as a pop with nothing changed in the map (2 to
  2.6% of the picture at 28 degrees near a dive's start, 2 to 9% deeper), and the pop's line gave the frame after's turn
  -> each view lit by its own camera and drawn whole, a line's turn and time its picture's; regress `still_view`.
- 12-20 the soak's memory check read only Godot's own count, blind to the Rust heap -> `process_mb` each second in
  the flight log (the Mac's footprint, the headset's VmRSS plus VmSwap), judged by each quarter's low.
- 12-21 nothing read pushes for private details: the cloud folder's full path, the user's account name in it, went
  into a script of each public repo on 2 December -> `tools/git-hooks/pre-push` refuses such added lines, in every
  pushed commit, for every agent (`tools/git-hooks/test.sh` after editing it).
- 12-21 a new features vector with Split Axes passed the Rust replay and failed CI's Python one on three platforms
  (test_engine.py builds its own settings and left them out) -> `tools/python_tests.sh`, CI's Python tests on the Mac.
- 12-22 the push check itself read no message, no merge commit's own lines and nothing of a push forced over a commit
  not fetched, took commits git couldn't read for clean, and ran in no fresh cloud checkout -> it reads them all or
  refuses, each in `tools/git-hooks/test.sh`; AGENTS.md ("Git") has cloud sessions switch it on.
- 12-22 `xr_bind.gd` and `piece_sizes.gd` counted the room each chunk's buffer keeps for more pieces, and `xr_bind`
  drew it (the Penrose monkey 541,000 triangles where the game draws 288,000, its "half the pieces" all of them): their
  shares of the headset's GPU from before aren't the game's -> both count what's shown (`piece_sizes`' sum the
  renderer's own to the triangle).
- 12-22 tests that passed with nothing measured (`dive_cost`, `xr_depth`, `xr_earth --near`), or had no verdict
  (`xr_clip`, `xr_panel`, `xr_stereo`) -> each FAILs on nothing, and the three are in `tools/regress.sh`'s quest list.
- 12-22 the tools that read the headset's logs and pictures were never tried on a wrong one -> made-up logs and
  pictures in `python/tests/test_tools.py`.
- 12-22 `fog_match.gd` counted a floor level's edge just past its surface's outline as showing through the fog (the
  smooth Darb torus: 28 pixels in 8 views, all fogged right), and allowed 207 pixels a view for it -> held against the
  surface's pixel beside it, a tenth allowed; a floor drawn without its fog still fails it.
- 12-22 nothing flew under a sphere's surface or the Mandelbrot floor, where the height is negative and the controls
  went dead -> regress `under_surface` and `under_sphere`.
- 12-22 zoom was tested held without flying, or flying without it -> `features.rs`'s
  `a_zoom_held_while_flying_leaves_the_drone_the_size_the_zoom_alone_does`.
- 12-22 auto scale's measure was switched in tests with a plain Max Distance only, and `follow_refused` flew no scene map
  -> `features.rs`'s `a_measure_switched_in_flight_takes_max_distance_from_the_start_with_it`; `follow_refused` on
  `r6c_configs`, with a selected object the follower hasn't got.
- 12-22 the held zoom's mend was tested flying, and still only down to half the starting lengths -> `features.rs`'s
  `a_zoom_without_flight_near_or_far_leaves_auto_scale_nothing_to_catch_up` goes to under a tenth of one length.
- 12-22 `xr_clip` judged the screen camera's clip planes, which the headset draws nothing with and which are a frame's
  scaling off while the drone scales: FAIL at 2.6% with the head's own planes still -> it judges the head's.
- 12-22 `xr_stereo`'s small quads stood right where the view starts (both 1 m) and weren't drawn, which looked like the
  big ones hiding them -> it sets the clip start to 0.1 m, and FAILs if the view starts past half the quads' distance.
- 12-22 `xr_stereo`'s quads stood upright in the world and its scaled pair about the drone's point: with the headset on
  its side, 2.8 m off, one eye had them level, a bent side's middle was read for a corner, and it FAILed at 11.3 px with
  the levels at one depth (0.7 with the lens taken out) -> they turn with the head, about its point.
- 12-22 `xr_stereo` hid the HUD's text alone: a stripe of the horizon's lay over a small quad's corner and the picture
  FAILed (9.6 px where 12 is the least) -> the test hides everything but its quads, and `stereo_pairs.py` refuses a quad
  with something over it (`test_tools.py`).
- 12-22 the point below by a corner was tested only from a cell of the vertex out, on faces with the vertex at their
  (0, 0) and from a foot near by: inside the first cell (thousands of units by a many-faced vertex), along a
  triangle's long side and from a foot far off it was wrong on a quarter of the ticks and more, past 2^32 cells across
  a face (about 23 halvings down the smooth Darb torus) -> the engine's `darb_first_cells.rs`. A list of places tried
  says little: the misses came out of a few thousand random ones, held against the surface's own exact points.
- 12-22 the point below by a corner was tried at a place at a time, never through a dive's loops in the time a flight
  has, nor by corners of three and four faces past 80 halvings: each loop by a many-faced corner stopped the frame for
  112 ms, and by the others 1 random point in 7 was wrong -> `darb_first_cells.rs`'s `diving_at_a_vertex_of_many_faces`
  and `by_vertices_of_few_faces`.
- 12-22 the solid fractals at under full resolution were drawn on flat screens only, and drew nothing in the headset
  (its timing run read an empty frame's times as fast ones) -> `xr_march.gd`, on `tools/stand_in_headset.sh` before the
  headset: it FAILs on an eye with nothing in it.
- 12-22 a smaller picture was proved to be drawn right, and never held against what the headset does to a heavy view by
  itself: half the pixels each way took it longer than all of them -> `march_time.gd` tells how many pixels each time
  was for, the view's own included.
- 12-22 a map loaded again in place was compared by its numbers, and drawn only on a plane: the Earth's air went off for a
  frame as the old node left -> `reload_map.gd`'s pictures with a hovering drone (`--sticks=0,0,0,0`), on a map of each
  kind.
- 12-23 nothing asked for the point below, or for a level's points, past 2^1024 cells across a face (1,015 halvings of
  the smooth Darb torus): 1 place in 3 inside its faces had neither, and by a corner the search crashed for its stack
  -> `darb_first_cells.rs`'s `inside_faces_past_a_floats_range` and `by_a_vertex_of_many_faces_past_a_floats_range`,
  `supply.rs`'s `a_node_far_under_the_kept_ones_takes_no_more_stack`. A fault of numbers shows at its own depth by each
  kind of corner: try 250, 720 and 1,100 halvings, not only the deepest.
- 12-23 a test of the drawn surface asked only that it come no nearer than the point below: with no surface at all it
  passed. The map's own surface never came in past 1,015 halvings; seen only by flying the game there (its stats'
  "surfaces swapped") -> `darb_surface_deep.rs`'s first test goes to 1,100 halvings and asks for both sides.
- 12-23 the cuts were held to the add-on's tile for tile, and never to what's in the window: by a corner of three faces
  they kept 22,000 tiles for 35, and past 38 halvings by one of fourteen none at all, the floor gone -> the engine's
  `near_cuts.rs`: every tile a cut leaves out is out of its window by its own points on the surface, at random places
  and by corners of 3 to 14 faces, and none of its levels is empty. Where two shapes cross (a monkey's eye in its head)
  the levels keep both: a cut that goes over the faces from side to side never gets from one to the other.
- 12-23 a map loaded again was flown on down, never back up: the drone couldn't grow past its size at the reload (Max
  Distance From the Start began anew), and the HUD's Scale and Altitude jumped by the loops made so far -> `reload_map.gd`
  climbs back out past the start (CLIMB) and reads the HUD's Scale; `features.rs`'s
  `a_flight_taken_over_deep_down_climbs_out_as_it_would_have`.
- 12-23 no test took the headset's controls away in flight, as its own menu does: the drone flew on under the menu ->
  `tests/xr_menu.gd`, which sends OpenXR's signals itself or, with `--real`, waits for somebody to open the menu.
- 12-24 no test shut the panel more than a few times, and `xr_menu.gd` once lost the headset's graphics device just after
  it did -> `tests/xr_shut.gd` (`--at-once` for how it was; `--by-menu` repeats the moment itself, a flight going on
  after the headset's menu paused it). A headset came through 300 of each, so that loss's cause is unknown.
- 12-24 `xr_throttle.gd` took the panel's first section hidden for something for the Throttle's, and #70 put another
  before it -> it looks for the Throttle's own.
- 12-23 slow dives and level flight were tested apart, and every dive's end was a dive's: a wide bar went missing for
  good where a dive turned into level flight, since the builds made to last a dive -> regress `level_off`, a recorded
  flight that does, its last view held against the place come to fresh.
- 12-23 nothing held a floor level's mesh against the record that places it: two builds of a level landing in one frame
  drew it beside its place, on the Penrose monkey in most flights -> `workers.rs`'s
  `a_level_finished_and_not_taken_in_yet_is_still_under_way` (a level never has two builds under way).
- 12-24 that mend was tried on flights that ended far past the distance it acts at, so a bar still missing just short of
  it was called gone -> regress `level_off_knot`, a dive and a stop 18.5 heights aside, where it was.
- 12-23 a reload was timed by its longest frame only, never by how long it waited: at rest on the smooth Darb torus every
  one took the whole 5 s it may, for a level built ahead that's never shown there -> `reload_map.gd`'s "in after"; and on a
  screen, the frame after the swap (a new sky's light was worked out in it).
- 12-24 a map was loaded again under an autopilot's dive only, which moves the drone itself: flown by the sticks the drone
  stood still for a step at every reload, and for up to 0.4 s at some on the smooth Darb torus, held at a surface built
  from far -> `reload_map.gd` flown with `--sticks=0.3,0.2,-0.1,0` too (STOOD STILL); `features.rs`'s
  `a_flight_taken_over_never_stands_still`.
- 12-24 an autopilot's dive was only flown with a test's own settings: with the keyboard under Fly With, or the Easy
  controls, saved in the app's it stood still, and `reload_map.gd` broke off with no verdict -> `reload_map.gd` says FAIL
  (never FLOWN) at once.
- 12-24 a reload's longest frame was told with no word of where in the reload it was: the Mac's 0.1 and 0.5 s ones were
  the new map's first tick, asking the smooth chart 40 to 100 numbers with the chart's warmer at the supplier too ->
  `reload_map.gd` names what the reload was at in it, the new map's tick, its length and its wait.
- 12-24 an Earth map was reloaded only over the synthetic tiles, all in at once: with tiles that come slowly the new map
  took over on the planet's coarsest, their ground a kilometer off under a low drone, which jumped with it ->
  `reload_map.gd` on an Earth wrapped onto a shape (`tools/shape_map.py`, made-up tiles), several at once so they're slow.
  Near the ground its PAUSED may still say another HEIGHT or JUMPED: a flight gone on after a pause has that step with no
  reload too, the ground having got finer meanwhile.
- 12-24 the start menu and the lesson were tested with a new profile only, answered at once, on the first map and on a
  machine that flies: a pilot's profile from before, the first question left unanswered, a second world, a flight begun
  from the menu on a map that starts looking down, a Mac that follows a pilot and a pilot's own settings for the
  lesson's map each went wrong -> `menu_check.gd` and `lesson_check.gd` go through them, `menu_watching.gd` is the
  follower's.
- 12-24 nothing answered the headset's first question as its page says to (a trigger, a stick), only by A ->
  `xr_first_start.gd`.
- 12-24 a test that quit within a second of a map's first flight crashed as it closed, 4 times in 19: the map's picture
  was still being saved, by a lambda the thread pool let go of after the scripts. The quits were tested on tests'
  profiles that save none -> `tools/quit_check.sh` closes the app with one being saved, and looks at how it ended. The
  same a few frames sooner, as the picture's read back from the graphics card (PR 121's pictures, some of whose runs
  aborted as they closed) -> it closes with one being read too, in a window.
- 12-24 `menu_check.gd` was run on computers without a headset's program alone: with one (Monado, for the made-up
  headset) the start menu's list ended on Fly in VR and it failed -> the list ends the same either way, and it's asked
  from the first item, not from wherever the last step left it. Run both ways: `XR_RUNTIME_JSON=/nonexistent.json`.
- 12-24 `spectator_eyes` allowed the watcher's camera 5% for what the drone shrinks between two frames: that was the
  camera placed by the last frame's size, 12% too near in a slow frame, 90% in a loop's -> it's read after a slow frame
  the test makes, to a thousandth.
- 12-24 the test of a deep build from a level of every face (`cold_chart.rs`) ran on the add-on's chart, not the game's
  (`vertex_fix`), whose cuts are others: there it took eight minutes, and only a climb in Blender showed it ->
  `a_level_of_every_face_is_trimmed_by_the_faces_near_alone` (near_cuts.rs) and, over faces far smaller than a tile,
  `a_coarse_level_0_builds_deep_over_faces_far_smaller_than_its_tiles`, on the game's.
- 12-24 nothing held the size a level is chosen by (`surface_tile()`) to the surface's own where the drone is: right by a
  corner of three faces it was a thousand times too much, and the game drew levels a thousand times too fine -> the
  engine's `pinched_tiles.rs`: beside the chart's own steps by every corner of 3 to 6 faces of two smooth maps.
- 12-24 the mend of that was never tried deep down: the way to a corner, a float, was held at 1e-300 of a side, so from
  1,000 halvings levels were too fine again, by three faces a thousand times at 1,022 -> the same file's
  `a_corner_pinches_as_much_a_halving_however_deep`, to 1,900 halvings. A size told by a power of 2 is worth a try at
  1,100, past a float's range.
- 12-24 nothing held a deep place's picture, or what's laid out there, to the same place's higher up: right by a corner
  of a smooth map (of other than four quads or six triangles) the floor's coarse levels stood up like a wall and its
  fine ones were gone from some 60 halvings, and its bars were bent and scattered from some 45 -> the engine's
  `smooth_corners.rs` (slopes from 2^-4 to 2^-300 of a side off corners of 3 to 14 faces, by exact points) and
  `near_cuts.rs`'s `closer_by_...` (every point of a window stepped to as a bar's corner is, 100 to 200 halvings). A
  corner's surface is the same picture smaller at each halving, so a place at 50 halvings is the check for its like at
  900: compare the two pictures. Try corners 1 to 3 of a face too, where u or v is 1: a float there tells nothing under
  2^-53.
- 12-25 the tests of a smooth map's corners held the slopes there to exact points and never looked at what they cost: made
  exact, a coarse level's cost each of hundreds of faces the first pieces of its exact tree in one tick, 121 ms in the
  headset (found by the release's soak) -> `a_level_of_few_cells_asks_for_no_exact_pieces_at_a_corner`
  (smooth_corners.rs) counts what's asked for.
- 12-24 no test, and no flight but one in Blender, had been both past 1,075 halvings and by a smooth map's corner of
  three to five faces: a step of the finest level there is under 2^-1074, 0 as a float, and the floor stopped with "a
  lattice with no step" -> `deep_by_corners.rs` (crates/surface): the floor by such corners at 1,100 halvings is the
  picture it is at 1,000.
- 12-24 the Mandelbrot floor was never tried at c = -2 deep down, where its orbit hovers at 2: a rounding past it counted
  as escaped, and from some 60 halvings the view was one flat color -> `mandelbrot.rs`'s
  `an_orbit_by_the_needles_tip_lasts`, to 900 halvings. At c = -2 (each 2 halvings) and c = i (each 20) the set is the
  same picture at any depth, once deep: a map's "center" there and "units" 2^-n are the check for a flight's end.
- 12-24 the 3D frames' pieces were held to the add-on's as 64-bit numbers, never as the 32-bit ones a host draws: right
  by a corner of three triangles past 230 halvings all were 0 and every frame gone -> `mesh_pieces.rs`'s
  `a_level_drawn_in_by_a_corner_is_held_by_32_bit_floats_in_the_same_place`.
- 12-24 the same of the 3D frames' levels: by a corner of three faces their cells were eight times and more smaller than
  the levels were chosen by, and a far-off one lacked half the beams in its window -> `frames_by_corners.rs`
  (crates/surface): each level's beams beside the cells it's said to have, by such a corner and off it.
- 12-24 the Earth's floor was tested against slopes and creases, never between two walls nearer together than itself:
  their planes meet far off, and a drone put under a town was moved there, 955 km in one frame -> `between_two_walls`
  (crates/earth/src/flight.rs).
- 12-24 `copies_fork_inside` had only been flown in small windows, the cloud's and GitHub's Mac's: at the Mac's whole
  screen (2752 by 1676) a branch's wall from inside was up to 2.4 pixels off, with a line of sky in it -> that wall in
  twice the strips and closed; a picture test is flown once at that size too (`--resolution 2752x1676`).
- 12-24 `copies_flight.gd` took its pictures on the way back two frames after a jump: with GitHub's Mac busy the thread
  that picks what's drawn was later than that, and main failed the same with its picking slowed -> it waits till the map
  is `settled()`.
- 12-24 a dive told by its height alone: `frames_view.gd --flight` said the drone didn't dive after 560 levels of flat
  Penrose at 20 frames a second (a level's jump there, 1.6 times, less a slow frame's way down, taken for a climb) -> it
  counts the levels of the world passed.
- 12-24 a control held for a number of frames where what it moves goes by time: `fog_lens_clip.gd` failed where frames
  came faster (at 240 a second the clip end moved 2.2 times, not the 3 it asks for) -> held for seconds of the flight.
- 12-24 a shader with more varyings than the device takes isn't made and its map is drawn wrong, and the cloud's software
  drawing takes more than any: the Cantor cubes' had 32 (a Mac takes 31), then 30 (the headset takes 28), and passed all
  but there -> `test_tools.py` counts every shader's, with Godot's own 15, and holds them to the headset's 28.
- 12-24 what a plain start of the game does to the pilot's own settings was tested by nothing: one after a test in the
  headset (`quest_test.sh` ends with it) wrote a map's renaming into their file, with nobody there -> `profile_kept.gd`
  starts the game in a home of its own, by a test with a profile, by one without and plain, and holds the file to the
  byte.
- 12-24 no map had been selected again with the drone far bigger than it was far off: on the Sierpinski and the Cantor
  cubes it was held off one speck of dust and so at the next, and grew by itself, at rest too (found by random controls)
  -> regress `cells_selected` and `cells_selected_tetra`.
- 12-25 nothing stopped the game in the middle of a save, or saved with the disk full: the pilot's file was emptied first
  and written then, so either lost every setting, silently (found by a code review) -> `profile_whole.gd` has the system
  stop both, by a shell that lets the game write no file past a size (`ulimit -f`), and starts it on a cut file.
- 12-25 no two copies of the game had been open at once on one settings' file: each saved all of them as it had found
  them, and so undid what had been changed in the other (found by a code review) -> `profile_two.gd` opens a second copy
  between two changes of its own.
- 12-25 a spectator had never stopped reading for as long as the cable's stream takes to fill, a minute or so: the
  pilot's game stood still till it read again (found by a code review) -> `link_stalled.gd` sends 20 MB to one that
  reads nothing.
- 12-25 a spectator was only ever sent what a pilot sends: a state with a world 100,000 levels down, or a packet said to
  be 4 GB, hung it or filled its memory, from anyone on the network (found by a code review) -> `follow_refused.gd`
  hands each kind of map worlds no flight comes to, `link_strangers.gd` the cable what isn't a pilot's.
- 12-29 a follower's jump was tried from a sphere's bottom halfway back up, never straight down or up over one spot: with
  the states between lost, 40 levels of such a dive or climb counted for flown, and for half a second the floor and the
  frames were built for a place the drone wasn't at (found by a code review) -> `follow_jump.gd` both ways, and
  crates/flight/tests/jumped.rs what's a jump and what's a fast dive.
- 12-25 no test grew the drone bigger than the hole it was in: kept off every wall by its size, it was thrown from one to
  the other and out of the sponge (found by the user) -> regress `point_sponge` and those beside it, and `features.rs`'s
  `a_drone_grown_between_two_walls_stays_where_it_is`.
- 12-24 `xr_shape_sky.gd` held every view to the display's rate at its start: the headset had the app at 90 Hz for its
  first half second, so four views at 72 were told slow (most likely: the rate it read was never said) -> it's read at
  each view, and said.
- 12-23 the free camera was never flown out for more than seconds: after some 90 s its move was past what a Vector3
  holds, and the drone lost -> regress `far_out` and `far_out_sphere`.
- 12-23 Lens Clip was tested only with its object nearer than the clip end: farther, the clip start went past the clip
  end and nothing was drawn -> `features.rs`'s `lens_clip_stops_short_of_the_clip_end`.
- 12-24 `replay_smooth` failed twice on GitHub's Mac with nothing wrong in what it tests: a slow frame is one long
  straight step of the autopilot's dive, so the flight the curve is held against was uneven itself (one frame of 120 ms
  in 500 is enough) -> regress flies it with every frame 1/72 s long (`@fps=72`).
- 12-24 levels were cut deep down only as far as 45 halvings in the engine's tests, and the flights past that read their
  frame rate and errors: past 55, by corners of three to five faces, levels came out empty, or with a few tiles and
  said they covered their windows, and half the floor's pieces were missing at 72 frames a second -> `near_cuts.rs`
  cuts at 60 and 120 too.
- 12-24 how often a floor's builds are made was held by nothing: a limit on a level's tiles, set by the smooth Darb
  torus, was under what a smooth cone's floor asks for, and its builds were made four times as often, right to look at
  -> `a_window_of_tens_of_thousands_of_tiles_is_covered_and_little_else` (near_cuts.rs).
- 12-24 no smooth map had been flown over a corner of more than 16 faces, nor how many pieces a level of frames has
  looked at by any: right on a smooth cylinder's end's middle, a corner of 32, six levels had half a million each ->
  `levels_by_a_corner_of_many_faces_are_no_larger_than_wanted` (crates/surface/tests/polygons.rs).
- 12-24 a giant level was built only from tiles cut for its window at that moment, never from ones the drone had moved on
  in since: up to 1 in 40 beams at the window's corners were missing then. A test with two threads met such a level by
  chance, 6 runs of 36, and looked unreliable ->
  `a_level_kept_for_little_more_than_its_window_builds_what_a_wide_one_does` (sub_giants.rs).
- 12-25 every flight by a smooth map's corner (of other than four quads or six triangles) went down there a level at a
  time, and none was opened straight over one: its floor, all cut at once by walks of hundreds of splits a tile, took
  minutes at 600 halvings -> `corner_rings.rs` (the engine): places by corners of 3 to 12 faces are the exact ones, and
  nothing past some 160 splits down is asked for however deep the drone is; `deep_by_corners.rs`: the floor right over
  a corner is the same 600 halvings down as 140. Points past a face's sides are to be among those a change to
  `Smooth::offsets()` is tried on.
- 12-25 the point below was held to exact points past 32 halvings only on closed maps of one kind of face: with an open
  edge anywhere, or quads beside triangles, there was none by a border nor by some corners of seven and eight triangles,
  and a dive onto one stood still from there, `monkey_triangles_smooth`'s too (found by a code review) ->
  `deep_by_borders.rs` (crates/surface). A check that rounds a place to a 2^-20th of a step sees errors of its own by an
  open edge's corner, where a step into the face is thousands along the edge: its places are kept in full.
- 12-25 no map had ever started exactly on its surface, where Blender's Add Drone and a plane added after it put the
  drone: the height was 0, the levels wanted a thousand deep, and Blender ran out of memory; in the game the drone's
  size and place weren't numbers -> `a_drone_on_the_surface_builds_no_more_than_one_a_hair_over_it`
  (crates/surface/tests/flown.rs) and regress `start_on_surface`.
- 12-25 every test of auto scale started the drone well off what it measures to: from exactly on a plain object, in
  Blender and the game alike, the drone was 33 million times its size a third of a second after taking off, or as small
  as it may be, flown along it -> `a_drone_taking_off_from_a_surface_keeps_its_size_till_least_start` and
  `max_distance_from_the_start_holds_a_drone_that_starts_on_a_surface` (crates/core/tests/features.rs).
- 12-25 the lesson was only flown by what writes a frame's moves anew (the Easy controls, a gamepad, the headset): with a
  radio its first turn went on in every map till the game was quit, and a pilot's drone stayed level after it ->
  `lesson_lets_go.gd`.
- 12-25 Follow a Pilot was only tried with a pilot there, or asked for by a test: left on from another day the game
  answered no control, in no map, without a word -> `follow_nobody.gd`.
- 12-25 a download was only flown by the autopilot, on a new profile: neither of those two showed -> `flown_by_hand.gd`, in
  the exported app too (`tools/game_release.sh`).
- 12-25 every test touched its first key with the game long up: a key, a mouse button or a trigger pressed as it loaded
  closed it in its first frame (the node that looks at the computer first, `start.gd`, was still there, and any key
  closes its message), in the headset 2 starts of 2 -> `pressed_as_it_loads.gd`, and a key at the start of
  `flown_by_hand.gd`, so in the exported app too.
- 12-25 the frames held for a shader's first pipeline (0.1 to 0.35 s in the user's flights of 22 December) passed in every
  test: the headset keeps the pipelines from one run to the next, and a flight's first round isn't judged. The mend
  passed the headset on 23 December and was then forgotten, and two new shaders (#201) put a frame of 60 ms into the
  knot's dives on the Mac, 25 to 31 before -> `late_pipelines.gd` counts every pipeline made after a surface map's first
  picture, however short its frame. It looked at surface maps only: on 27 December a scene map's second shader (#338)
  held a frame for 0.2 s as the first dive after an install began, in the headset -> `scene_seen` counts them too.
- 12-25 the app was only closed with a map loaded: closed while The Forest loaded, it stayed for good with no window, 5 of
  30 times on Linux. Godot 4.7.2 never ends if work of low priority (its shaders') is still queued as it begins to close
  -> `tools/quit_check.sh`'s `busy`, which hung every time.
- 12-25 no smooth map had been made with more than some hundred faces, or with a face of more than a few dozen sides:
  Blender's Tile Selected Object froze for 17 s on a cylinder of 128 sides, and for minutes past 20,000 faces (found by a
  code review) -> `round_and_dense_smooth_maps_take_seconds` (crates/surface/tests/flown.rs), a limit ten times what they
  take.
- 12-25 a flight that crashed or hung after its PASS was a pass, a test's name spelt wrong was dropped without a word, a
  soak was judged by the log of the one before, and two runs side by side said nothing of tests that crashed or were gone
  in the later one -> the runners go by how a flight ends too, tried by `tools/regress_verdicts.sh` before GitHub flies
  anything, and `test_battery_gone` and `test_named` (python/tests/test_tools.py).
- 12-25 no test opened a map that can't be opened, nor flew with the radio unplugged: an empty sky, or a view that stood
  still, and not a word of why; Esc only hid the mouse then -> `cant_fly.gd`. The exporters wrote such maps as well: a
  tree the engine refuses, a scene with no camera or nothing to draw -> `copies_problem()` asked first
  (test_engine.py's `test_copies_map`), blender/tools/copies_check.py, ci_register.py and scene_export.py.
- 12-25 no tree had been flown through whose copies lie in each other: with three branches at 0.75 the game stood still in
  the crown, its memory filling (found by a code review) -> `a_crown_of_copies_in_each_other_is_flown_through`
  (crates/engine/tests/copies.rs), all a frame asks at each place of a way through.
- 12-25 a level's cells by a smooth map's corner of three to five faces were held to nothing but one another: bars at the
  edge of what a level draws were missing there, now and then all of a face's (found by random dives) ->
  `every_cell_in_reach_by_a_corner_is_found` (crates/surface/tests/cells_by_corners.rs), every cell round such corners
  looked at one by one. The same for a triangle's long side, past which a level that only just came over it had no bars
  -> `every_cell_in_reach_over_a_long_side_is_found` (the same file).
- 12-25 the point below on flat maps was only asked over boxes, beside whose sides no other face is nearer: by a corner
  whose faces fold up and down, off an open mesh's rim and beside a room's wall the height was up to 2.7 times too much
  (found by a code review, and by random dives) -> `no_other_face_round_a_corner_is_nearer`
  (crates/surface/tests/nearest_on_flat_faces.rs), against every triangle round.
- 12-25 smooth maps with an open edge were asked for the point below only right by the edge, and by their other corners
  not between 2^24 and 2^32 cells across a face: out past the edge the height was up to 4 times too much, and 25 to 32
  levels down by a corner the point was cells away from where it was said to be (found by a code review, and by random
  dives) -> `off_an_open_edge_the_nearest_of_it_is_found`, `a_corner_off_the_border_is_told_exactly` and
  `the_point_below_is_no_further_than_where_the_world_begins` (crates/surface/tests/deep_by_borders.rs).
- 12-25 the point below was asked for beside a smooth map's corners, never straight over one of many faces: 27 to 31
  levels down, over eight quads or more, the height was up to half off (found by random dives) ->
  `straight_over_a_corner_of_many_faces_the_point_below_is_told_exactly` (the same file).
- 12-25 no floor past 40 levels was looked at over an open edge: past some 105, over one of triangles, it was all on one
  line half the time (found by random dives) -> `the_floor_over_an_open_edge_of_triangles_is_whole` (the same file), as
  much in bars 130 levels down as at 60.
- 12-25 every picture was taken with the ground under the drone in view: with the lens clip pushed out past it, the map's
  own surface went on under the ground's near edge, and past 2^34 cells to a smooth face lay up to 210 units off
  the ground, seen through the part that's cut -> `ground_near_edge.gd` (where the surface ends, against where the view
  begins), and `a_smooth_maps_own_surface_about_the_camera_however_deep` (cold_chart.rs) out to a thousand times the
  usual reach, over no corner of a cell: the corners are on the surface however coarse the cells are.
- 12-25 no test held a key down, looked at a map without flying it, nor flew for longer than some minutes: a second of N
  let go of all the flights kept, and an hour in the endless rooms logged half a gigabyte (found by a code review) ->
  regress `flights_kept` and `rooms_log`, which flies 20 minutes in 2 s: a flight's physics alone, stepped by the test,
  go that fast.
- 12-25 a watcher was tested with one pilot, on one map after another of the pilot's: with two it flipped between them,
  and with a map of its own it never came back (found by a code review) -> regress `pilots_followed`, whose pilots are
  made up, a packet a frame each.
- 12-25 the settings' file was tested whole, cut and empty, never with a value of another kind in it: one could stop the
  game at its start (found by a code review) -> regress `profile_kinds`.
- 12-25 the bulb's told distance was held to be no nearer than a step, never to be no further than a drone sized by it
  can use: halfway between two walls it was told thousands of times too far, and the drone stood still for good, 5 of 8
  dives between 50 and 117 decades down -> `a_drone_between_two_walls_can_move` (crates/engine/tests/march.rs). To see
  it flown, a dive has to go past 1e50 and look about when it gets no further: one that only goes the way it's told is
  caught between the estimate's own waves.
- 12-25 no test was where two of a mesh's parts meet, deep down: past 24 halvings (a substitution map; some 20, a cells
  map) the floor's pattern was on the part under the drone alone, and a monkey's head was bare beside its eye, or a
  Penrose monkey's 3D frames gone altogether -> `where_two_shapes_cross_both_stay_however_deep`
  (crates/engine/tests/near_cuts.rs) and `where_two_parts_cross_both_have_cells_however_deep` (cells.rs), down to 1,060
  and 1,100 halvings, and `crossing_parts.gd` in the game, which puts a second part through a map's face.
- 12-25 nothing asked in every tick whether each level of the floor is drawn by something: on a substitution map one
  whose cut near the drone was put off was let go for a frame (found by a code review), and one due to be cut near, too
  bent for that, was drawn by nothing till its build was there. And no test had a limit on what one tick may cut: 36 cuts
  at once on the knot, 58 ms of the Mac's frame (found by timing the lesson's world) -> the stats count both ("gone for a
  frame", "cuts so far of ... polygons") and `floor_in_dives.gd` holds them. Either is only seen on a map of the author's
  own, `knot_smooth` and `monkey_penrose_smooth`: the maps in git cut a fifth as much. The count's own first mistake: 25
  levels gone on that monkey, nearly all with no bar in sight any more. A level is only gone where something of it was to
  be seen.
- 12-25 the tests of `crates/surface` ran only where someone ran them by hand: `cargo nextest run`, GitHub's and the
  Mac's, takes the workspace's `default-members`, and that crate wasn't one -> it is, and `test_every_crates_tests_run`
  (python/tests/test_tools.py) holds every crate with tests to it.
- 12-25 what's built was never counted with the clip start pushed out: the game's floor has gone by it since 12 December,
  Blender's went on building the levels too fine to show from there on (found by a code review) ->
  `no_level_is_built_that_the_clip_start_hides` (crates/surface/tests/flown.rs) and `test_surface_map`
  (python/tests/test_engine.py).
- 12-25 no test flew a scene map of its own (their files aren't in git), and none anywhere had an object parented to
  another: each was drawn far from where it's hit (found by a code review) -> regress `scene_places`, which makes up its
  maps. Since 27 December `scene_parts` makes up one of over a million triangles, whose big objects are drawn in parts
  from near by: all of each, once, wherever the camera is; and it holds a flat-shaded object's faces and coarser levels
  in both sizes of scene, and that each corner is where the file has it. And `scene_seen` draws one as the game does,
  what nobody can see left out, and whole, from 70 places, and holds the two pictures against each other: behind a wall,
  in an object, through a hole, and where two objects' faces lie in one place. Since 2 January 2027 on eight ways flown
  past them too, a look a step, the eye turning up to 8 degrees a step: which groups of a mesh's triangles are sent is
  found out bit by bit, and holds only as far as the eyes have gone. The engine's side of it is
  `crates/engine/tests/behind.rs` and `closest.rs`.
- 12-27 no test looked at a scene's object that's mirrored by its scale (S X -1, Ctrl+M): smooth it was lit from the wrong
  side, and flat-shaded too from afar, or by a MatCap from near by (found by a code review) -> regress
  `scene_mirrored` (and `scene_mirrored_mobile`), each such ball's picture beside that of one with its scale applied.
- 12-29 no scene a test draws had a mesh modeled tiny and scaled up by its object: its faces' areas were under the least
  a float32 holds, and with the headset's own lines it wasn't drawn at all (found by a code review) -> `scene_tiny`, a
  box and three balls a trillionth of a unit big beside big ones, and unit tests of the same sides at any size
  (`edges.rs`, `scene/flat.rs`).
- 12-29 the headset's own lines were held against Blender's on the maps' pieces, never on an object that's bigger one way
  than another: there a face counted as wide as in its mesh, so a slab a pixel thin had a whole line (found by a code
  review) -> `scene_lines`, six such boxes beside the same with their scales applied, and `edges.rs`'s
  `a_stretched_objects_faces_are_as_wide_as_theyre_drawn`.
- 12-27 no test had the headset's lines on a flat face with thousands of sides: a plate with 10,000 studs held the game
  still for two minutes as it loaded (found by a code review) -> `cargo test -p eternal_tide_godot --lib edges`: such
  a plate takes no longer than its studs do each on a plate of its own, and the quicker search finds what going over
  everything does.
- 12-25 nothing ever changed Camera Tilt in the game, nor flew the same sticks in both programs: the setting turned
  nothing, or the drone instead of the camera, for as long as the game has had it (found by a code review) ->
  `crates/flight/tests/tilt.rs`, and `same_start.gd` with the add-on's `tools/checks/same_start.py`.
- 12-25 a game made for others went by the checkout's commit whatever extension lay in `godot/bin/`, which git doesn't
  track: one of last week's would have gone out as today's (a code review) -> the extension has the name of its Rust
  code in it (crates/godot/build.rs) and the build scripts refuse another's (`need_extension` in game_copy.sh);
  `test_builds_code` in python/tests/test_tools.py.
- 12-25 the push check read added text lines and messages alone: a .blend holding the folder it was saved in, a file
  named after somebody, a commit signed with a real address, a GitHub token or a keystore went through, and a pattern
  with a bracket left open switched the rest of the search off in silence (a code review) -> it reads those too, unpacks
  what's packed, and refuses what it can't read; `tools/git-hooks/test.sh` has each.
- 12-25 the Easy controls were flown and the pilot's were flown, never one after the other round a globe: Angle and
  Horizon then leveled the view upside down (found by a code review) -> `after_easy_level_is_the_view_its_handed_over_with`
  (crates/flight/tests/level.rs).
- 12-25 the tick of every Penrose and Darb-i Imam floor was held by no test a pull request runs: its three were held to
  a Mac's last bit and skipped everywhere else, and three of the things it does were held by none anywhere (found by a
  code review, 20 faults put in on purpose) -> `sub_tick.rs` (crates/engine/tests) to 1e-13 of a number's size, on every
  system, with a climb that must leave no finer levels behind, a giant level's edge come upon, and how far a level is
  kept against how far its build reaches. Another machine's last digit is no reason to skip a test: say how far off it
  may be.
- 12-25 the two tests that a fast drone doesn't fly through the map could not fail: one began ten of its meters off,
  where auto scale keeps it and a frame is three meters, the other flew where the ground is always far (the same review,
  with both guards taken out of the core) -> `fast_at_what_you_see.gd` begins a quarter of a meter off, and
  `fast_approach_surface` flies a surface map. Before a test of a guard is called done, take the guard out and see it
  fail.
- 12-25 no picture was taken straight over a corner of an open edge: right there pieces of bars were drawn dark, or lit
  from below, their normal told by their first three corners, which on a bar cut where it bends lie in a line (found in
  pictures for another mend) -> `a_corner_along_a_bars_side_leaves_its_normal` (crates/godot/src/util.rs).
- 12-25 the random dives turned away from a smooth map's corners on an open edge below 5 halvings, for nothing said how
  fast steps shrink there: levels were chosen up to thousands of times too fine, millions of points of them, and two
  faults in the point below lay hidden behind it -> they go down them at any depth, and `corner_powers.rs`
  (crates/surface/tests) holds the powers against the surface's own steps and the subdivision's, a floor's points
  against a bound, 80 halvings down, and the point below against the surface. A place a test turns away from is a place
  with a bug: say it in TODO.md, and take the way round out with the mend.
- 12-25 what a floor and the point below cost along a smooth map's borders was held by nothing: no piece there was ever
  regular, and each place was walked to down a tree of its own, up to a quarter of a second a floor along an open edge,
  and seconds deep down by a side between quads and triangles -> `a_piece_on_an_open_edge_is_its_polynomial`
  (crates/engine/tests/subdivide.rs): one is regular, exactly; and
  `a_side_between_quads_and_triangles_is_told_by_a_few_shapes` (crates/engine/src/supply.rs): its pieces come from
  their shapes' tables. Counts, not times: a test held to a time fails on a busy machine.
- 12-25 the point below by an uneven corner of an open edge was only asked for from a few cameras straight along the
  faces: past 32 halvings, from anywhere else, it was up to 25 times too far (found by random places, from a line in
  TODO.md that called it rare) -> `over_any_place_by_an_open_edges_corner_the_point_below_is_no_further`
  (crates/surface/tests/deep_by_borders.rs).
- 12-25 every test's mesh had its faces wound alike: a face turned inside out, as a mesh modeled by hand can have, was
  up to 5% of its side away from its neighbors on a smooth map (found by a code review) ->
  `turned_faces_leave_the_surface_the_same` (crates/surface/tests/turned_faces.rs) and two more beside it, every fifth
  of the random dives, and `turned()` in the add-on's `tools/checks/tile_shapes.py`.
- 12-25 every test asked of a level's bars only those wholly within its window, or held them to the old add-on's, which
  left out a bar whose middle was past it: by a tile as big as the window a bar ended a third to nine tenths of the way
  out, and where the surface goes round a bend within a coarse level's box a wide bar was missing whole (found by the
  random dives) -> they look for random points of every level's bars that come into the window, coarse levels' too
  (`bar_at()` in crates/surface/tests/random_dives.rs: 70 dives of 800 failed), and three tests in bars.rs.
- 12-25 only a mesh's other parts were ever looked for on their own: a face of the drone's own part near it, joined to
  the ground below only by a long way round, had no pattern (the far wall of a narrow gap; found by the random dives,
  which looked past it) -> every tenth of those is in a gap now, a wedge, a bottle or a closed case;
  `a_rules_tiles_are_on_the_far_wall_too` (crates/surface/tests/narrow_gaps.rs) for a rule's tiles, 9 to 130 levels
  down; and `crossing_parts.gd` flies between two walls of one part as well.
- 12-25 no test looked at the 3D frames where two parts of a mesh cross: on the triangles monkey and the smooth one they
  stood on the part under the drone alone, the other's floor bare of them (found by the pictures of the floor's own mend
  there) -> `both_parts_have_their_frames_at_the_crease` (crates/surface/tests/frames_on_far_walls.rs): two boxes through
  each other, flat and smooth, 12 to 1,060 halvings down: posts on both, and the same pieces whichever part's point is
  taken for the one below. The real monkey said what the boxes couldn't: an eye's cells are a third as big as the
  head's, and out to the head's reach it had up to 20 times the bars.
- 12-25 the random dives let the point below be further off than the nearest there is in a map's top levels: high over a
  bent map it was up to 4.5 times too far, between two walls the drone kept the size the first one gave it (found by
  those dives) -> no exceptions in `random_dives.rs`, and crates/surface/tests/nearest_fold.rs: no point of a fine grid
  over four bent maps is nearer, nor by a smooth sheet's corners, the nearer of two walls 8 to 100 levels down, and a
  step through a thin wall is told.
- 12-26 no test had three faces on one side of a mesh but the random dives: the third of them, which no face leads to,
  could be bare beside the drone's (found by those) -> `a_third_face_on_a_side_has_its_cells`
  (crates/engine/tests/cells.rs), from each of the three.
- 12-26 the point below by a smooth sheet's own corner was looked at to 13 halvings alone: past 60 it was the corner,
  five times too far (found by the random dives) -> `nothing_is_nearer_by_a_smooth_sheets_corner_deep_down`
  (crates/surface/tests/nearest_fold.rs), 30 to 100 halvings down.
- 12-25 no test's cells were more than a few times longer than wide: on ones over some 9 to 1 (a wall, a plank, a
  building's faces as they are) a level's posts and beams stopped short on two sides (found by a code review) ->
  `the_walk_goes_as_far_across_long_thin_cells` (crates/engine/tests/mesh.rs), from squares to 100 to 1.
- 12-25 nothing said how long a frame of the Mandelbrot's dive takes in Blender, nor what a dive's long work was past
  the game's own references: Blender iterated one all at once every 2 s, both hosts made the skip-ahead tables on the
  frame's thread, and on a PC the search met subnormal numbers from 1e152 to 1e165, 25 times as slow (all three found
  by timing whole dives) -> `a_dive_is_drawn_with_no_long_work` and `a_search_is_as_quick_where_squares_are_tiny`
  (crates/engine/tests/mandelbrot.rs), which count the work or hold one time against another, never a clock alone.
- 12-25 no test looked at a floor straight over a smooth map's corner of many faces deep down: its levels got coarser
  beside the drone with every halving, and by 40 over a corner of thirteen triangles the ground was bare (found by
  numbers taken beside the random dives) -> `a_floor_over_a_corner_of_many_faces_holds_as_much_at_any_depth`
  (crates/surface/tests/corner_powers.rs), which holds the floor's size from both sides and its build's time against
  one near the surface: the first try had 5 times the memory for its far levels, and floors of half a minute.
- 12-26 the powers by which steps shrink toward a smooth map's corners were held against the surface's, and by one
  quad's the surface's log was let through as a slow power: tiles there were taken for 6 times too small, and the
  ground had as many times fewer bars (found by a random dive, seed 150151) ->
  `tiles_by_every_corner_are_as_big_as_told` (crates/surface/tests/corner_powers.rs) holds the sizes themselves, a
  millionth of a side off every corner.
- 12-25 `xr_clip` held the drone's scaling for 3 to 5 s by the clock, and a flight goes on by 0.13 s a frame at most: on
  a slow machine of GitHub's, a frame a second while it scales, that was six frames and 2.9 times the scale where it
  asks for 3, twice in one evening -> it holds on till the scale has changed enough, 10 s longer at most. A test that
  waits for something to happen in a flight waits for that, not for a time.
- 12-25 no test put the cube carpet's or the round gasket's plans deep over a cut-out's own edge, and the recorded ones
  held the engine to the add-on's fault there: from 42 halvings under a corner one side lost its color (found by a code
  review), and from some 100 the whole ground was drawn in the outline's near black (found on the way) ->
  `a_carpets_edges_keep_their_colors_however_deep` and `an_edge_shows_however_deep`
  (crates/engine/tests/sphere_sierpinski_plan.rs), against the pattern worked out by its digits, to 1,100 halvings.
- 12-25 `sphere_modes.gd` waits a few frames after it changes the lower resolution, so it never saw a change's first
  frame, drawn with every pixel: a sharp flash, and the dearest frame there is, at every step Automatic Resolution takes
  because frames are late (found by a code review) -> `sphere_steps.gd` holds a step's first frame to the same view
  settled: 15 to 22% of its pixels were another color.
- 12-25 the largest face any test cut into tiles had 32 sides: past 72 every corner of a round one was taken for one in a
  straight side, a cylinder's end of 128 was cut to a hundred triangles and quads of all sizes, and a smooth one came
  out crumpled (found mending Blender's freeze on such cylinders) -> `round_faces_are_left_whole`
  (crates/surface/tests/polygons.rs), whose test of a level's frames by a corner of many faces has one of 128 now.
- 12-26 no test held a level's 3D frames near a smooth mesh's corner to all there are within its reach: on a plain box's
  1 level in 20 there lacked some, on the smooth monkeys 1 in 80, by up to half (found while the frames were put on a
  mesh's other parts) -> `a_level_by_a_corner_has_every_point_within_reach` (crates/surface/tests/whole_levels.rs): no
  point within reach lacks a neighbor, by every corner of four smooth shapes, so none is missing, whatever stopped it.
- 12-26 nothing looked at a sphere's floor or the Mandelbrot floor from under it, or selected it there
  (`under_surface` flies there and draws nothing): it wasn't drawn, and the drone was put over it (found by the user's
  flight) -> `under_floor.gd` on a sphere and the Mandelbrot floor: the floor's share of the picture from under it, the
  drone where it was as it's selected, and a dive there; `sphere_shader_check.gd`: each sphere shader's picture from
  inside the mirror image of the one from over it; `rays_from_inside` and `plans_from_inside`
  (crates/engine/tests/sphere_world.rs, sphere_sierpinski_plan.rs).
- 12-26 no test let go of a 3D fractal, flew into it and selected it again there, as a click at the sky and one back at
  it do: once a drone too big for its place was made a point, stopped by what it flies into alone, each move from inside
  met the surface where it began, and one from a crack of it its walls. With Auto Scale off the drone was held there for
  good in half the tries, with it on now and then (found by reading what else had changed with the rooms' fault below) ->
  `select_inside.gd`: 24 times let go of, into it, selected and on; and `a_drone_inside_a_solid_flies_free_till_it_is_out`
  (crates/core/tests/features.rs).
- 12-26 no test let go of orbit in a beam of the endless rooms, which its round goes on through: once a drone too big for
  its place was made a point, the drone put out of the beam was taken for one that had come through it, and was taken
  back in, held there for good (found by random flights, which count the frames spent inside) -> `orbit_into_beam.gd`:
  five times into a beam, and out again and on.
- 12-26 no test built a floor a cell off an open edge's corner of many faces, only straight over one, where cells are as
  long as wide: off it, 60 halvings down by one of seven triangles, they're 30,000 times longer, and a floor took 16 s
  (found by a random dive, seed 171120, that didn't end) ->
  `the_cells_by_an_open_edges_corner_of_many_faces_are_those_that_come_near`, their count, the time and that none lacks,
  and `the_bars_by_an_open_edges_corner_of_many_faces_are_where_the_surface_has_them`
  (crates/surface/tests/corner_powers.rs).
- 12-26 no test looked for a nearer point than the point below by an open edge's corner of many faces, 33 halvings down
  and more: where the mesh is folded there, two faces each had a nearest point, and the search stopped at the first, at
  17 of 4,320 random places up to 60% too far off and once 12 times (found by a random dive, seed 623392) ->
  `nothing_is_nearer_than_the_point_below_by_an_open_edges_corner_of_many_faces`
  (crates/surface/tests/corner_powers.rs), against a grid of the surface's own points. On a smooth bowl it passed without
  the mend: a test of a search needs a shape with more than one place to end.
- 12-26 a test that takes what a walk from face to face comes to for all there is can't see what it doesn't come to:
  `whole_levels.rs`, a day old, passed while a level by the smooth monkey's ears lacked up to three quarters of its posts
  and beams, those across a fold from the drone (told by holding its levels to every point as near in a straight line)
  -> `both_walls_of_a_narrow_gap_have_their_frames` and `both_sides_of_a_bent_face_have_their_frames`
  (crates/surface/tests/frames_on_far_walls.rs): the same frames whichever side the point below the drone is taken on.
- 12-26 `nothing_is_nearer_high_over_a_bent_map` holds the point below to a grid too coarse to show a search that ends
  just short: as high over a smooth map by an uneven corner as it curves, up to 0.35% too far (found by a random dive,
  seed 9202076) -> `the_search_ends_at_the_nearest_point_however_the_surface_curves`
  (crates/surface/tests/nearest_fold.rs) goes on from where the search ends. Two more dives failed by the test's own
  measure, not the game's: from a triangle's second or third corner on an open edge it took a tile for up to 15 times
  as wide as it is across (`across()` in `random_dives.rs`).
- 12-26 a smooth Penrose or Darb map's levels drawn from their faces' models were never held against the surface by the
  corners where three faces meet, or five and more: a level whose tiles start at such a corner had them off by nearly all
  their distance, at any depth, however far from the corner the drone was: bars in the sky beside a cube, sheared or
  missing on the monkey (found by a narrow gap's far wall, where only the pictures told, and by a random flight) ->
  `crates/surface/tests/tiles_by_corners.rs`: every level those models may draw has its tiles on the surface, at places
  chosen, and `random_places.rs` beside it at random ones. The first two mends passed at every chosen place and were wrong at 1 random one in 200, and
  the first left coarse levels to builds that needn't have been, which only the count of levels in sight in a dive told.
- 12-26 the tests of the point below by a sheet's own corner had square sheets alone, by whose corner the points about
  as near the drone lie down the face's middle, where the search looks: by a corner with one edge longer than the other
  every fourth came out too far from 67 halvings down, up to a thousand times (found by a random dive, seed 300554) ->
  `nothing_is_nearer_by_an_uneven_corner_of_one_face_deep_down` (crates/surface/tests/nearest_fold.rs). A made-up shape
  for a test is made uneven, unless it's the evenness that's tested.
- 12-26 nothing held that a smooth Penrose or Darb map opened part of the way down has ground at all: the random dives
  flew cells maps alone, and the tests that open a rule's map there look at the tiles a level has, not for the drone's
  own face among them. Under 24 halvings one place in a thousand was bare: the face bulged out of the ball round its
  corners, by which a level's faces are chosen (found by random dives over made-up Penrose maps, 3 of 3,000) ->
  `a_smooth_rule_map_opened_deep_has_its_ground` (crates/surface/tests/opened_deep.rs), on a box ten times as long as
  wide, whose ends a smooth surface draws in out of their balls.
- 12-26 by a smooth map's open edge every test's faces were about as long as wide: by a long thin one, whose two ways are
  nearly one, 1 place in 100 along the edge had the point below up to 6 times too far, more than 33 halvings down (found
  by a random dive, seed 9400984) -> `nothing_is_nearer_along_a_smooth_sheets_open_edge_deep_down`
  (crates/surface/tests/nearest_fold.rs).
- 12-25 no test's drone had come to lie exactly on a surface but at a flight's start: a free move longer than the drone's
  height, as the tests that look from inside make one, ended there in place of going through, and the world looped 35
  to 50 levels deeper in that frame. The third such move in a row had meshes too wide for a float, by the luck of a
  height's last digit, on GitHub's Mac (`late_pipelines.gd`) -> `free_through.gd`, and
  `a_polygon_past_a_floats_range_is_left_out` (crates/godot/src/mesh_data.rs).
- 12-26 no test said when the headset is asked for its refresh rate: a second into every flight, though it had that rate,
  and the frames right then were long in half the flights' logs (found in a fast dive's log, one frame of 47 ms) ->
  `xr_refresh.gd` counts what's asked of a made-up headset: once, before anything's seen.
- 12-26 nothing counted how wide a substitution floor's rungs are cut: up to 4 times what the sight asks where a smooth
  map's faces are squeezed, several levels in one tick as a dive's coarsest come near (found in a fast dive's log in the
  headset, 39 ms of one frame) -> `floor_in_dives.gd` holds the tiles cut in a tick (`sub_rung_tiles`), on the author's
  smooth Penrose monkey alone, and `a_rung_is_cut_no_wider_where_faces_are_squeezed` (crates/godot/src/sub_patches.rs)
  the two reaches.
- 12-26 no test said how a map's first pictures come in the headset: the first second of every flight's log there had 3
  to 66 frames for 72, a map quick to load in plain view (found in the logs of a round of dives) -> `unseen_start.gd`
  holds the map drawn unseen till its frames come in time (main.gd's `draw_unseen()`): black to the last pixel, drawn
  whole, not flown, its fog and picture after it the ones without. A test in the headset or the made-up one that reads
  the map's fog or its picture waits for `main.load_hold < 0.0` first (`xr_far.gd` didn't: 9 of 9 squares black).
- 12-26 the tests that grew the drone too big for its place grew it standing still, then held that what it was pushed at
  stopped it, as it was built to: grown in a dive with Auto Scale on, it stood still in the middle of the dive, at full
  throttle, till it was shrunk again (found by the user in the Menger sponge; their flight's log has it twice, 11 and 12
  s, and 295 of 320 dives from its places did it) -> `grown_dive.gd`, at the headset's clip start, `point_drone.gd`'s
  push with Auto Scale on, and `a_dive_goes_on_however_big_the_drone_is_made_in_it` (crates/core/tests/features.rs).
- 12-26 a dive into a solid was flown at one frame rate, 72, and at the headset's clip start alone in the hundreds: at
  the screen's a fast step is longer than the drone is off its nearest wall, and at 3 of 31 other frame rates one ended in
  the wall ahead, where there's nothing to measure to, and the drone flew on through the solid (found by `point_sponge`
  on GitHub's Windows, whose frames come unevenly) -> `point_sponge_94`, at a frame rate that did it, and
  `a_fast_drone_never_ends_up_in_the_wall_ahead` and `a_drone_flies_on_past_what_it_all_but_touches`
  (crates/core/tests/features.rs). A test of a dive is tried at some 30 frame rates before it's believed (`--fixed-fps`).
- 12-26 no test let go of the zoom in a dive with the drone too big for its place: it was shrunk by all it had flown once
  more, 10^41 times in a step (found by a random flight) -> `a_dive_with_the_zoom_held_leaves_nothing_owed`
  (crates/core/tests/features.rs).
- 12-26 no test asked where the drone is as the zoom is let go near a globe's ground: far under it, about whose center it
  was zoomed, and each step after ended there too, half as deep and the drone half as big (found by random flights: 1,153
  of 54,000 frames inside the globe) -> `zoomed_about_a_globes_center_the_drone_stays_over_the_ground`
  (crates/core/tests/features.rs). A rare fault is looked for by where the drone may never be, a frame at a time, in
  flights with every control held at random.
- 12-26 the trees were held to whole numbers 243 decades down and no further, and a dive in the game to some 10: past
  the smallest float every distance was endless, for good (found by a random flight), and by a leaf's edge the way to it
  was lost at 160 decades (found by the download's check, in one of its dives of 36 s) ->
  `a_wall_is_where_it_is_however_deep` and `deep_down_and_far_up_the_nearest_is_what_whole_numbers_say`, 900 generations
  either way (crates/engine/tests/copies.rs), and `deep_dive.gd` in the game, over the forest and the fork.
- 12-26 `march_check.gd` had trees looked at from beside a branch's side and from in it, never from right by its round
  end or a disk's edge: the wall was drawn askew there from some 10 decades down, and then not at all, the sky in its
  place (found by the test above, which holds what's drawn to whole numbers too) -> `copies_fork_end`.
- 12-27 a map's card was looked at with short names alone, two to a row as wide as the panel: a name of three lines was
  drawn over its picture's foot (Godot's Button wraps a name only as it's drawn, and has laid the picture out before) ->
  `draw_twice()` in `ui.gd`. No test sees it: look at the panel's and the menu's cards with the longest names there are,
  in the headset's 861x1500 too.
- 12-26 the freeze of a drone grown in a dive was looked for on the maps whose way of holding it off was new, not on
  those with the older one (the steps taken back at what they'd go through): in the Cantor Cubes, the Sierpinski and the
  Gem Galaxy it stood still the same, 1.1 to 1.7 s of a 4 s dive at each of 7 frame rates (found by random flights in a
  code review that asked each frame "does it move at full throttle?") -> `grown_dive_cells`, `grown_dive_tetra`, and
  `a_drone_grown_too_big_flies_on_at_what_it_would_fly_through` (crates/core/tests/features.rs). A freeze mended on one
  kind of map is tried on every kind: `grown_dive.gd` flies any. On the smooth maps it stands while their floor isn't
  ready in the first seconds, grown or not: let them load first.
- 12-27 the tests of a movie's curve held the drone's place, turn and size on it, not its velocity, and no movie had a
  HUD: the velocity marker held still from one of the log's states to the next, nine jumps a second (the user's, in the
  README's video) -> `the_velocity_goes_on_evenly` (crates/flight/tests/flight_curve.rs).
- 12-27 `earth_synthetic` had the mountain past the clip end show with the lens clip untouched only: pulled in, it
  brought the Earth's far end in by the same share, as it was meant to, and the mountains round a valley were cut off
  sharp a few kilometers away (the user's, in the README's video of their own flight, the lens clip at 1/86) ->
  `earth_synthetic` pulls it in to a hundredth and looks again.
- 12-27 a radio had been flown in the headset in debug builds alone, and no test had Android's side of one: in the
  download, a release build, its seventh channel was read from 0 to 1 and Lens Clip went one way ("the axis are
  unidirectional": the user's), as in every build till 4 December (docs/pitfalls.md, "A Java object's methods") ->
  `who_flies.gd` flies a made-up radio with made-up Android devices, whose list answers as a release build's.
- 12-27 what a follower takes from a pilot had been held to limits by one number on each kind of map (the entry of 25
  December), and the tests tried numbers past all sense: a place within them, 4,000 halvings down in the Sierpinski,
  still crashed a follower, one off the space hung it in the endless rooms, and the solid fractals had no case (found by
  a code review that changed one number of a real state at a time, on every kind) -> `follow_refused` has the rooms and
  places far off their piece, `a_strangers_place_neither_crashes_nor_hangs` (crates/engine/tests/copies.rs) a builder
  thread's small stack, `a_place_that_isnt_one_is_told` (rooms.rs) flights held to the same rule.
- 12-27 the Mandelbrot floor was dived at along the big set's border and at its tip, never at a small copy of the set:
  past a zoom of about 1e38 the floor was all land there, one flat color, in the game and in Blender (found by a code
  review that held the shader, in float32 on the processor, against exact numbers by 24 such copies) ->
  `mandelbrot_copies` and `blender/tools/checks/small_copy.py`: one 1e-47.6 the set's size from near by and from afar.
- 12-27 `select_inside` flew one seed on one solid fractal, at the machine's own pace: whether one of its 24 drones was
  held by a wall went by the machine, and over 5,000 of them, on three fractals, 16 were held or flown no more (a code
  review's) -> it flies the same every time now, on the Mandelbulb and by a seed that found both in the Mandelbox
  (`select_inside_box`), and `a_drone_shut_in_a_room_too_small_for_it_gets_out` (crates/core/tests/features.rs).
- 12-29 clicks were tried at the middle of a map and at the sky, never by the horizon: under some 2.3 degrees one at the
  Mandelbrot floor, a globe or the Earth let go of the map (found by a code review) -> `click_horizon`, from 0.02
  degrees on either side of it.
- 12-27 whom a spectator follows was tried with two honest pilots alone: a packet from any machine that said the
  followed pilot's run, with a count past all others, stopped the following for good, every state of the pilot's late
  from then on (found by a code review) -> `link_strangers` has one from another address, and a pilot that's quiet.
- 12-27 the spheres' floors were held to exact places on the engine's side alone, never the shaders' own arithmetic by
  an old edge: past some 22 levels the far side of a cut-out's edge had its bright and dim colors swapped, in the game
  and in Blender (found by a code review) -> `sphere_edge` and `blender/tools/checks/sphere_edge.py`: one view, the
  place it's worked out from on either side of an edge.
- 12-27 `lifted_out_of_the_ground` was run on a shape alone, where it was mended: on the globe itself 7 of its 2,000
  drones were left under the ground by a tile's wall or skirt, and stayed there (found by a code review that ran it
  there) -> it's run on both globes too.
- 12-27 `google_key` looked for Google's key in all that's printed, but no test looked for another provider's, which is in
  the tiles' address the docs say to give the game: it was written whole to the log files (found by a code review) -> a
  key is looked for wherever the docs tell a player to put one.
- 12-29 `google_key` read the page before it left it: left while its lock was being made, a second or so of the
  headset's, the page held the picture still till it was done (found by a code review) -> it's left at once too, and
  the next one is held to have that lock.
- 12-27 no test had given the game a file made to hurt it, only broken ones: a Mandelbox of scale 1.000001 and an Earth
  tile of 752 bytes that claims 300 million points both asked for more memory than there is, which ends the game with
  nothing to catch it (found by a code review) -> `a_list_too_slow_to_follow_is_refused`,
  `a_map_file_held_to_what_can_be_drawn` and `a_tile_that_claims_too_much`.
- 12-27 three bugs of one review were of when Google's billed request is made, whose rules lay in three places -> they're in
  session.rs, `as_many_as_there_may_be` tries its count over days and two games at once, and `google_key` holds the game's
  count against what its server was asked for.
- 12-26 every test of a map's big tiles by an uneven corner held where they are, none what the tick works out exactly to
  place them: a tile that starts right at such a corner was taken to be a rounding error off it, and its shape there
  worked out some 50 halvings down the face, 46 to 53 ms of a frame the first times the smooth Darb torus was dived at
  (found by the headset's soak) -> `a_tile_that_starts_at_a_corner_asks_for_no_exact_pieces`
  (crates/surface/tests/tiles_by_corners.rs): a count, 0, on faces that start so.
- 12-29 the height off a smooth map's open edge was held against plain searches to a depth where floats still hold the
  whole face: past 1,023 halvings it was up to 30 times off (found by a code review) ->
  `off_an_open_edge_the_height_is_the_same_past_a_floats_range` and `by_an_open_edges_corners_...`
  (crates/surface/tests/deep_by_borders.rs).
- 12-26 the runners' own test wrote a made-up flight's log by hand, its seconds first in each line; the game writes a
  line's names in the order of the alphabet. So `soak.sh` found no second in any real log, and every headset soak, which
  its minutes stop before its own verdict, "ended by itself, after 0 s" and failed (found by the soak of that evening) ->
  the made-up line is one the game writes, and a soak that ends unsaid is tried, its minute flown and not
  (`tools/regress_verdicts.sh`).
- 12-27 nine of the headset's 23 tests were flown in no made-up headset, so before a release somebody had to unlock the
  real one for them: they went by the clock (a command held for one of its slow frames), read a head that sways a frame
  late, or were judged by a capture of the Quest's -> seven of them hold up there now (`@standin`), `xr_stereo` and
  `xr_sky` reading the eyes themselves; two were seen to fail with their old faults put back (`xr_air` with
  `--air-in-tick`, `xr_sky` with `--sky-from-screen`: a rim of 0 and 57 px, 0 and 56 in the headset on the 19th).
- 12-27 `xr_stereo` failed on GitHub, beside others and alone, on a commit whose game was fine: it hid the map 6 s after
  its start, and on a slow machine the map's own hold ended after that and showed it again, its lines' colors among the
  test's quads -> it waits for the hold's end (`load_hold` under 0) first, as a test that hides the map has to.
- 12-27 that each world opens in the headset and holds its frame rate was looked at by hand, with a list of maps typed
  in anew each time -> `xr_worlds.gd` (the start menu's worlds, a dive each, a verdict).
- 12-27 the tools' own tests (`python/tests/test_tools.py`) ran with the wheels' alone, which a change to the shell
  scripts doesn't start: a pull request could have taken out the guard on what a game for others is built round, its
  checks green (found by a code review, which did) -> `checks.yml` runs them first, for every pull request.
- 12-29 the map tools' --look was only tried level or aslant: straight down or up two of them ended in an error (found
  by a code review) -> `test_look` (python/tests/test_tools.py).
- 12-27 four guards could be taken out and every test still passed (a code review took them out one at a time): a refused
  key's root, a billed request, asked for again after 2 s in place of 2 minutes; a full quota taken for a session run out,
  another billed root; Blender's Select Nearest on a hidden map, which ends the flight with an error; and the radio's click
  in the open panel, which selects on the map too -> `a_key_of_ones_own` counts the roots, `a_full_quota_is_no_session_run_out`
  (crates/earth/tests/stream.rs), `hidden_map.py` flies each map with Select Nearest too, `who_flies.gd` clicks in the panel.
- 12-27 a pull request changing `xr.gd` or the radio's code flew 37 of the game's tests, and left out the one made for the
  headset's refresh rate and the one that works the settings by a radio's own events: neither was in `tools/tests_for.py`,
  which chooses them (found by a code review) -> a test that names a script of the game's (`"res://xr.gd"`) is flown for a
  change to it with nothing to list, and `test_tests_for` misses a listed test that's been renamed.
- 12-27 the list of others' work (`THIRD_PARTY.txt`) was held to `Cargo.lock` by the names in it, so a crate that's in the
  game and not in the list went unseen (found by a code review; none was missing) -> `test_third_party` asks cargo what's
  linked into the game and into the wheel, and wants just those (python/tests/test_tools.py).
- 12-27 the push check looked at what a zip holds, not at the names of the files in it: a zip of a folder named after
  somebody went through (found by a code review) -> it reads those too, and the name gzip keeps; `tools/git-hooks/test.sh`
  has both, and a keystore in a zip.
- 12-27 of the 38 game tests new since the code review before, 17 were flown on GitHub only when somebody started the Mac's
  run: a new test began without a mark, to get one once it had passed several times, and nobody came back to do it (found
  by a code review; what they guard was mended that week) -> no test is without a mark now (`test_flown_on_github`), a new
  one is flown three times by its own pull request, and the older ones have theirs, six of them `@pc=no`.
- 12-27 every map with a Penrose or Darb floor that a test flies has faces 1 to 30 across, and its levels' sizes were
  taken as on faces 1 across: on something 20 cm big, its faces a hundredth of that, a tick took 0.5 to 1.5 s (found by
  a code review, with maps made in Blender from its own shapes at other sizes) -> `floor_in_dives.gd --small`, the
  Penrose torus at a thousandth of its size.
- 12-28 no map a test flies had a sharp smooth tip, by which a floor level bends too much for what draws it from one
  tick to the next: on a smooth cone 5 levels went for up to 0.3 s each in a dive (found by the same review) ->
  `floor_by_a_tip` (`floor_in_dives.gd` on two cones).
- 12-28 the giant 3D frames were only held to an older way of working them out, which took a beam that's longer than its
  posts are big, or leans over in a sharp hollow, to be further off than it is: beams a cell off weren't drawn, at a
  flight's start above a smooth map's own faces at up to half the places, nor those of a wall that lean over the floor
  before it (found by the same review) ->
  `crates/surface/tests/giants_in_view.rs`: random points on every piece in the window, each looked for on a face.
- 12-28 nothing counted the points a walk over a level goes through for those it wants: over a finely cut patch in a big
  face it was 6.6 million for 613, and new 3D frames came seconds late there (found by the same review) ->
  `crates/surface/tests/unlike_faces.rs` `a_walk_over_small_faces_goes_through_few_points_more_than_it_wants`.
- 12-28 the plain surface Blender draws under a floor's bars was only looked at on the part of the mesh the drone is
  over: from some 21 halvings down a wall standing in a ground had its bars alone, with nothing behind them (found by the
  same review) -> `crates/surface/tests/narrow_gaps.rs` `the_plain_surface_is_on_other_parts_too`.
- 12-29 the random places held a Penrose or Darb level's 3D frames to a cell as big as the game itself took it for, so
  frames that ended at a third of their way beside much smaller faces passed; and nobody looked straight down on a smooth
  corner of five faces or more deep down, where there were none at all -> held to the size of the cells by the drone, and
  `crates/surface/tests/frames_by_small_faces.rs`: one big face, beside its like and beside small ones, and such corners.
  Its first mend passed all that and drew up to 60 times the pieces (found by its review) -> it counts them too.
- 12-28 the random tests' shapes had faces of about one size: what goes wrong by small faces beside big ones (Blender
  out of memory, frames seconds late, 2 frames a second) was all found by hand (the same review's change T) -> every
  tenth dive of `random_dives.rs` is over such a shape (`unlike_shape()`), and
  `a_level_has_no_more_cells_or_points_than_so_many` in `unlike_faces.rs` holds a level's size, however it's asked for.
- 12-29 the random places passed a floor's big tiles up to 15% off along the surface, and left out Darb triangles' corners
  under 45 degrees, where the worst were (off by half their distance): a known fault excused in the test. And they
  looked at levels with a reach the game never gives them, far too wide, so most by such a corner counted as too bent to
  draw and weren't looked at (found by the mend's review) -> each level is looked at as far out and held to as much as
  the game does, 8% everywhere, and `crates/surface/tests/tiles_by_corners.rs`
  `a_thin_triangles_big_tiles_are_on_it_by_its_corners`.
- 12-31 three faults the random tests came on only by the ten thousand, none ever looked for: a whole smooth face of a
  Darb map without floor, from a level whose big tiles lie over several faces, their middles far off it; the finest
  level never right down by a corner of a map with an open edge past 130 levels; and the ground told up to 12% too far
  under a long bent face, where two parts of it are about as near -> `a_big_tiles_far_off_middle_leaves_no_face_bare`
  (crates/surface/tests/opened_deep.rs), `a_faces_own_point_is_found_right_within_reach` (deep_by_borders.rs) and
  `nothing_is_nearer_where_a_long_face_bends_round` (nearest_fold.rs), each at some hundreds to thousands of such places.
  And past 620 halvings no faces round a corner of five or more were found at all, the floor bare: the random dives go to
  130 (found by the mend's review) -> `the_faces_round_a_corner_of_many_are_found_past_620_halvings`, to 1,200.
- 12-31 a smooth patch folded over its own corner had the floor's bars on one of its two sheets, and where it crossed
  itself the ground was told on the farther one: the random dives' faces of unlike sizes began at 3 to 1, and it's
  patches nearer 1 to 1 that fold so -> they begin at 1 to 1, and `dives_over_bumps_and_folds` (random_dives.rs),
  `a_faces_other_fold_has_its_cells` and `a_faces_other_fold_has_its_floor` (crates/engine/tests).
- 12-31 the sky showed through a bent floor, a pixel here and there (91 in the 36 pictures of one flight): the
  surface's finer cells don't lie along a coarser one's straight side, and nothing counted the sides that don't meet ->
  crates/surface/tests/no_seams.rs does, on smooth and flat-faced maps at four depths.
- 1-1 a climb over the Darb torus with frames stood still for 55 ms 33 halvings down, where its coarsest level came into
  view: each of its 1,980 faces was placed exactly, in one tick. It came with the mend of small maps' level sizes (28
  December), which took that level to be wanted there, and only the Mac's `sub_floor_flight` flies that map, before a
  release -> `a_coarse_rung_is_cut_deep_by_floats` (crates/engine/tests/rung_cuts.rs): no face is placed exactly for such
  a cut, from 24 to 300 halvings down, and it lacks no tile the exact cut has. The smooth Darb torus with frames, which no
  test of these flies, had the same, twice as long -> `a_smooth_maps_coarse_rung_is_cut_by_floats` (the same file): no
  point of the surface in the window is bare.
- 1-1 near the top of a climb over the Darb torus with frames three ticks in a row took 18 to 29 ms on the Mac: a rung cut
  wider brought hundreds of faces more, and each had its bars cut in that tick, all of them past the sight. Nothing told
  which faces are in sight -> `every_face_within_reach_is_told` (crates/engine/tests/rung_cuts.rs) holds the list they're
  left out by: no face with a point within reach is missing. How long a tick takes, only `sub_floor_flight` says.
- 1-1 a dive on the Mandelbox had half its frame rate on the Mac from 25 December on: its faster steps were timed in
  the headset alone, by views close to its walls, and no test says what a fractal's frame costs a GPU ->
  `a_view_takes_the_cheaper_steps` (crates/engine/tests/march.rs) holds a close view to long steps and an open one of a
  dive to short ones, and march_box_dense the long steps' picture to the engine's numbers. The time itself only the Mac
  and the headset tell (`march_time.gd`).
- 1-1 that mend left the dive a fifth short of what it had been: one shader held both sorts of steps, and a GPU works at
  fewer pixels at once the more numbers the dearest part of a shader holds. Steps were counted in the cloud, not those
  -> `a_list_writes_its_own_shader` (crates/engine/tests/march.rs): each sort's shader has nothing of the other's. What
  registers a shader takes, the Mac's GPU's compiler tells in the cloud ([quest.md](quest.md)); no test asks it.
- 1-1 a Mandelbox of a scale under 0 lost parts of its edges, seen from outside (found in a review; no map has one): the
  cube that its distance is told by moves against the point there, and the tests compared that distance to a slower
  working out of the same rule -> `a_mandelbox_is_told_no_further_than_it_is_from_outside`
  (crates/engine/tests/march.rs).
- 1-1 by a face far longer than it's wide a near cut's bars ended before the sight the narrow way, and it was cut four
  times the sight the other: the tests held where a cut's tiles are, never how far out it goes in the map ->
  `a_near_cuts_square_is_as_wide_in_the_map_both_ways` (crates/engine/src/ground.rs). Its first version came out empty
  where a face's sides meet at under 5 degrees, which no test's map has (a review's find) ->
  `a_near_cut_by_a_sharp_corner_has_all_its_bars` (the same file) holds the cut to its whole area from 0 to 180 degrees.
- 1-1 on folded shapes a level's bars near the drone were cut 11 to 76 map units aside on a face beside the drone's, at 1
  of 1,000 random places: the check that found it looked only at levels whose tiles are under a millionth of a face, the
  others being left as known -> it looks at all of them, and `places_where_a_cut_was_aside_on_a_folded_face`
  (crates/surface/tests/random_places.rs) keeps three.
- 1-1 by a face far longer than it's wide a cells map's patches ended at a tenth of the sight, bare floor beyond: told
  only by pictures beside the built floor's (`--built-floor`) -> `a_stretched_patch_is_as_wide_both_ways`
  (crates/godot/src/patches.rs) holds a patch's shape. What no test holds: its first version left the widest bars'
  outlines out further off, which again only such pictures told, and lost a coarse level for a frame as a strip's far
  side came in reach, which the stats' "gone for a frame" told in dives from other places than the map's start.
- 1-1 each dive over the smooth Darb torus with frames dropped a frame ten halvings down: its coarsest level was cut on
  906 faces in the one tick that first asked for it near the drone, where every finer one is cut ahead. Only the slowest
  tick of a flight shows it, and `sub_floor_flight` lets a tick take 50 ms ->
  `level_0_is_cut_ahead_as_wide_as_the_dive_will_ask` (crates/godot/src/sub_patches.rs) holds what's cut ahead to what
  the ticks on the way ask.
- 1-1 each tick took 6 ms for half a one after a drone had leveled out low over the smooth Penrose monkey: the tiles
  cut ahead of it reached a thousand heights. Every test flight dives or climbs all the way, and none levels out ->
  `a_drone_that_levels_out_has_its_rungs_cut_for_no_more_than_the_ways_start` (crates/godot/src/rungs_ahead.rs).
- 1-1 the first frame of every solid fractal opened in the headset had every pixel of both eyes marched, 80 to 315 ms of
  the Mandelbox, then half a second at up to five times the pixels that fit: in the logs it was taken for the headset's
  own doing, and the tests looked at pictures of a view long open -> `xr_open.gd` holds the GPU's time of each frame from
  the load on, and that it's all unseen; `a_view_opens_at_what_fits` (crates/godot/src/march_share.rs) the pixels it
  opens at.
- 1-1 a map's first frame seen faced the world's own way, not the flight's: the camera flies nothing that's held, and was
  turned only in the frame after (found in a review; every held map's since 21 December) -> `xr_open.gd` holds the way
  it faces from its first frame drawn unseen on. It also looks at the map the app itself opens on, which is loaded before
  there's a headset's node: each test had loaded its own.
- 1-1 an object selected with the radio's switch held on was deselected by itself, some 7 times in the user's flights of 28
  December to 1 January: Android had announced the radio again, its axes at 0 till its next event. The tests pulled a radio
  out and plugged it in at rest, never with its click or throttle on -> `who_flies.gd` has one announced again in flight
  (`Joypads.announce()`).
- 1-1 a run of `tools/regress.sh` left the repo's maps in `godot/maps/`, so an old Sierpinski the user had taken out
  would have been in their list again, and without it six tests had no map to fly -> lent for the run and taken back, a
  stopped run's too (`tools/regress_verdicts.sh`, whose first try of it passed with the maps left there: it looked for
  words that were there either way).
- 1-1 climbing out past the top of the smooth Darb torus fell to 54 frames a second in the headset: from high over a map
  the search for the point below looked at nearly all of its faces, for a week. The climb test ends where it began,
  low over the map, where few faces are near -> `few_faces_are_looked_at_from_high_over_a_torus`
  (crates/surface/tests/nearest_fold.rs) counts them out to 2.5 times a torus's size.
- 1-1 the map was gone from the view for two seconds in the user's flight of 28 December: in a fast climb with the drone
  grown by hand to some 15 times what its height makes it, the world came up a level a frame at the most and was left
  behind, the drone's height 10^60 of its units and more (a dive takes as many levels as it needs). The tests' climbs go
  at a set pace, the scale stick at rest, and the review of 26 December had taken it for a thing of drones thousands of
  times too big -> `deep_climb.gd`, and `a_climb_takes_the_world_up_as_far_as_the_height_asks` (crates/godot/src/lib.rs).
- 1-1 more solids than a host draws were drawn half as coarse again, all at once, so the finest of them would come and
  go as the drone flew between two such places. Found by counting, in the thick of a tree of cubes, where half the
  places at the Mac's window had too many: a few views picked by hand had shown none, and no test flew through one ->
  `a_map_too_dense_to_draw_is_drawn_coarser` (crates/engine/tests/copies.rs) holds how fine it is from one place to the
  next.
- 1-1 even so some of the small cubes ahead went away again in a dive into the thick of the Pythagoras tree, in a big
  window, up to one in nine at a step 6% nearer: the widest of too many are others as the drone flies on. Found by
  counting what goes, which no picture had shown -> the tree's `finest`, and
  `what_is_ahead_in_the_thick_of_the_tree_stays` (crates/engine/tests/copies.rs).
- 1-1 with that `finest` cubes up to five and a half pixels wide were drawn flat in a big window, as how finely a solid
  is made went by the finest drawn, not by the view's pixel. Found by a second fresh reader; in the small windows the
  tests draw in the two are the same, and a big picture of the thick of the tree was a hair under what `march_check.gd`
  asks, which had been taken for the cubes of two and three pixels ->
  `a_map_that_says_how_fine_it_gets_is_made_as_finely_as_any_other` (crates/godot/src/copies/batch.rs).
- 1-1 a cube near the drone could lack a side for a moment in a fast flight, its inside to be seen: a side was left out
  if the eye wouldn't come to face it before the next pick, and a pick can be later than that. Found by a fresh reader
  of the change before it merged; the flight tests take their pictures from a drone that's held still ->
  `a_box_is_drawn_by_the_sides_that_show` (crates/godot/src/copies/cut.rs): a box over 20 pixels wide has every side but
  those in other solids.
- 1-1 a flight over the pole of a smooth sphere of squares stood still twice, for 57 and 97 ms: each level down toward a
  corner where 24 faces meet is a mesh of all of them, 2 to 4 ms to work out, and a frame asked for 14 at once on the way
  down and another for 22 on the way up, let go since; right over the pole for 47, 250 ms. On a mesh of squares and
  triangles nothing gave them ahead. Of the test maps none joins more than nine faces but two cones, and
  `floor_by_a_tip` looks at the floor's holes, not at the frames' time -> `by_a_pole.gd` and
  `what_a_dive_by_a_pole_asks_for_is_worked_out_ahead` (crates/surface/tests/by_a_pole.rs, right over it too) count what
  the frames work out themselves, and
  `nodes_toward_a_crowded_vertex_are_worked_out_ahead_and_kept_while_asked_for` (crates/engine/src/supply.rs) what's
  kept. The mend's first try worked 857 levels ahead where the frames needed 11, 900 MB, and missed the 47: found by its
  review, flown at other places by the pole than the user's. So was the second's: leaving the pole sideways, a foot a
  hair off the corner is in a piece 40 halvings further down (`a_drone_coming_right_over_a_pole_has_its_levels_ready`).
- 2-1 right over the pole of a smooth sphere the drone stood still for 14 s, 24 levels down, and again some levels on: it
  waits there for the map's own surface, whose points jump a little by the pole, in floats. A face with the pole at its
  second or third corner was cut along the jump into 75,000 cells, its neighbor into 2,000. Nobody had flown right over
  a corner of many faces: a hair off it there's no jump in the cells, and the tests with such corners made them of faces
  that begin there -> `a_surface_over_a_pole_is_cut_alike_from_each_corner` (crates/surface/tests/by_a_pole.rs).
  The mend's first try stopped the cutting of a long thin box's end too, which bulges between corners close together:
  one polygon, 250 units off. Found by its review -> `a_bulging_end_of_a_thin_box_is_cut_all_the_way` (there too).
