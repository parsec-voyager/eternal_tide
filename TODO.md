# Eternal Tide: the to-do list

One list for the add-on (`eternal_tide_blender`) and the engine and Godot host (`eternal_tide`), in priority order:
the top is worked on first. Nothing is parked, only lower down. The order follows what would be noticed most when
flying, and changes as interests do. Kept current as items move.

Last updated: 2026-12-14.

Marks: `[~]` under way, `[ ]` not started. A finished item is deleted (the user's rule, 6 December 2026: git's
history has what was done).

Every item is a heading, so the list's outline is its index: on GitHub the Outline button at the top of the file
opens it as a side panel that stays while scrolling (VS Code's Outline view shows the same).

## 1. Land what's in flight

Before A1, the user's: everything here mended or decided. Each item says where it stands and what's left; how it
got there is in the commits.

### [~] Build-free floor: cells maps

A cells map's levels drawn with no builds (11 December, the Godot host: `crates/engine/src/ground.rs`,
`crates/godot/src/patches.rs`): the fine and middle levels one shared mesh of the cells' motif placed by the lattice
under the drone each frame (a patch), the coarse ones their bars cut to a box round the foot (a near cut), the faces
across a nearby side the same way, the plain surface pushed back by its floats' error. Fast dives no longer go
blank (the knot, the triangles' plane, the smooth monkey, the strapwork torus: 0 frames under a fifth of the
pattern), with fewer triangles than the builds; the backdrop flips mended (13 December: lit on the side the eye
sees, `looked_floor()`). `--built-floor` flies the old way. Godot's alone: Blender's floor is built.
Left:
- Still built: a level whose cells are too big for its face's bend (a torus of flat trapezoids' top dozen levels, a
  smooth map's first few), and where two corners or opposite sides of a face are in reach (the top of every map).
  These are now the slow dive's changes on the smooth cells maps (repeated dives, 14 December: 8 a map, the floor
  alone): the triangles monkey 7 of 8 runs with a change over 2% of the picture (up to 15%), the smooth monkey 6 of
  8 (7%), the knot 1 of 8 (9%), all at loops 14 to 29, where 17 levels are built and their re-builds land (a coarse
  level's mesh swapped for one built loops later in the change's frame, `--pop-stats`). Every level built
  (`--built-floor`): 43 to 56 changes a run, up to 12%, at half the frame rate; build-free 1 to 4. The substitution
  floor bends its patches to a curved face (`fitted()`) and the smooth Darb torus was clean in 8 of 8: the same for
  the cells' patches was tried (14 December evening, commit "A cells level's patches and near cuts bent"): built
  levels at the dive's start 17 to 10 or 11, none from loop 28, the frame rate up (120 against 105 in one view), the
  changes much as they were (8 dives each: the triangles monkey 7 to 6 runs over 2%, the smooth monkey 6 to 3, the
  knot 1 to 4, the strapwork torus 1; with the beside faces mended: 5, 6, 0 and 0 of 8, and the floor as the builds
  draw it at held moments, `tools/floor_truth.sh`: the smooth monkey 0.00% apart, the knot under 1%, the triangles
  monkey under 1.5%, what's left the patches' reach). The biggest left came with nothing built at all, two uploads landing in its
  frame: the plain surface's builds under the floor are the next suspect (`NEAR_SURFACE`, its push). Found (the stats
  line's "surfaces swapped", `--pop-stats`): 7 of 8 changes over 1% in 4 dives came in the frame the whole surface was
  swapped for a new build (about one frame in ten there), 5 of them with the near one too; in the largest (11.5%) the
  picture's ground went from the dark of a cell's inside to the gold of a bar across most of it. The tint is the
  tick's (`done.tint`), not the build's: what the swap changes in which of the plain surfaces, the near one or a
  coarse level shows is the next look. Ruled out the same evening: the whole surface's depth (pushed back by 5% of
  its distance, the changes as before) and its tint (none in every change: the plain surfaces were the floor's
  own dark all through, so the gold over most of the largest picture is a coarse level's bar). The whole surface is
  built again at every loop, which is when the changes come: a coarse level's near cut at a loop (cut again, its
  `cover`, the levels it hides) is the next suspect. And so (stats line, 8 dives): in every one of 4 runs the largest
  change (7.5 to 12.5%) came at loop 23 in the frame of the 10th near cut, the first cut again after the first nine
  were cut at once, its mesh 31,000 triangles more; the picture dark to a bar's gold over most of it. Likely the old
  cut's box (`NEAR_REACH` sights round the foot it was cut at) had its edge in view, the plain surface's dark past
  it, and the new one reaches past where the eye does: `sight` against what the view sees there is the look. Ruled out
  too (boxes three times as big, `NEAR_REACH` 4: those levels built instead, the changes as before, one of them with
  only a patch's mesh changed, 4,865 triangles more). Several things change at loops 17 to 29 and which picture is
  right, the dark or the gold, the logs can't say: the build-free floor's picture against the built one's at one held
  moment (the test gaps' item 5) is what will. Done (`tools/floor_truth.sh`): before the bend and after (its beside
  faces mended), held at loops 17 to 29, fresh or flown from the start to them, the build-free floor is the built
  one's to under 1.5%. So these are no wrong floor but the live dive's own: what lands late in a dive (builds, cuts)
  and is in by a held moment, "Pops where builds land late" (below) the item that has them.
- The slow dive on the Mac, the floor alone: 0 to 5 changes of over 1% of the picture a map, the most 4 to 6%, as
  many as the built floor's; some a cut level's outlined cells moving at a re-cut.
- The coarse levels cut again every few levels of a dive: 0.3 to 0.7 ms of a tick.
- The user's eye on their own fast dives.
- `knot_smooth`'s slow loops test (battery 29, 14 December), the drone grown to 1.3e11: the race of "A test drone not
  shrinking as it dives" (auto scale off all through), not the floor.

### [~] Build-free floor: substitution maps (option B)

A substitution map's (Penrose, Darb-i Imam) levels drawn with no builds (12 December, the user's go:
`crates/engine/src/sub_ground.rs`, `crates/godot/src/sub_patches.rs`): each level its rule's supertiles (meshes made
once) placed at the tiles j levels up near the foot (rungs), a level whose tiles are bigger than the sight cut near
the foot, curved faces placed by the shader from each face's tangents and curve (a flat chart's exactly, a smooth
chart's fitted where the floor is, `fitted()`), a node a level and mesh with each face's place a row of a texture.
The Mac's fast dives clean on every substitution map; in the headset the smooth Darb torus's fast dive passes. The
near cuts' rules: their own item, "The near cuts' rules made one" (after this list). Godot's alone: Blender's floor
is built.
Left:
- Where a map's tiles aren't cut to its faces (the smooth monkey) a whole face can be out at a coarse level, and no
  model of the face's own stands for the surface: its root's bend decides, and those levels are built.

### [~] The headset's main thread in fast dives

The plane's fast dive in the headset (12 December) was bound by the main thread (97% of its core; the app has cores
3 to 5 of the six). Decided then (the user's): no new threads; the main thread's own work cut first, then A1 for the
GPU, more cores looked at only if fast dives are still bound by the CPU after that. Done: places kept instead of
worked out again, the giant levels' builds placed once a tick, a floor node a level and mesh (the user's Darb sphere
1,003 draw calls to 28 to 54, 33 to 37 frames a second to 64 to 72). Since: 49 to 54 frames a second in that dive,
the main thread 90%, the GPU 13 of its 13.9 ms.
Left on the main thread: the floor's exact rung and near cuts (15%), placing its supertiles (10.6%), the frames
(12%), the giant levels' tint answers worked out exactly (3.75%), Godot's own drawing (some 45%).

### [~] The substitution floor's changes in a slow dive

The battery's slow floor dive (3 heights a second, the floor alone) on the substitution maps. Mended on 13 and 14
December, each its own commit: the plain surface lit by the chart's normals and its tint's color space; a coarse
level's model held to the point below (`pin()`, `below_at()`); a level no longer drawn letting go of its supertiles
(the slab: stale instances on other faces' rows); a near cut judged by its own model (`local_stray()`, SPARE, HOLD),
served while within HOLD and cut again past it; the point below's exact place there from the first frame (it had
come only at the Penrose monkey's 24th loop, every near cut jumping thousands of heights then); a cut serving by
how far the foot has gone since (the cuts round the face below were measured and cut again every frame: the
headset's 97 to 124 ms frame on the Penrose monkey, now 71). The Penrose monkey's slow dive: 7 of 8 runs with
nothing over 0.7% of the picture (2 or 3 of 8 with 8 to 17% before).
Left:
- A one-frame flash of 6% of the picture at the 124th loop, 1 of 8 Penrose monkey dives: likely a fresh cut too bent,
  its level dropped (0 to 4 times a dive) with no build ready. Repeated again (14 December evening): 6 of 8 clean, 2
  with changes of 11 to 16% at loops 19 to 21, where the smooth monkey's whole faces out at a coarse level are built
  (below): the same family as the cells maps' built levels.
- Two changes of 31 and 32% in 24 dives (14 December, before the fixes above): one at the start, the light 0.07 to
  0.29 and back 25 frames on; one at a loop 23 s in. Not seen since; the repeated dives (`tools/floor_repeat.sh`)
  say whether they're gone.
- The headset's 71 ms frame where the Penrose monkey's dive first reaches 2^36 cells across a face: the map's tick 13
  ms of it, the app's work 26, some 30 outside it. Again 15 December (16 heights a second, 37c3b55): 88 ms at n 36,
  the app's work 50 ms (the tick 14.8: the ground 12.5, the flight's calls 9.0); flight_report's summary leaves the
  first 3 s out, where it is (`--all` shows it). On the Mac the same moment (n 37, the same dive with --autopilot):
  the tick 29.1 ms, the plain surface's part 21.5 of it (the ground 5.8): two of the tick's parts spike once as the
  dive first passes 2^36; what of them starts there is the look.
- The start of a smooth map: the map's own surface whole near the start is 0.4 to 1 s a build (every face in reach),
  so a second surface near the drone (`NEAR_SURFACE`) covers the dive; left, the first build at a map's load, half a
  second in (27 to 31% of the picture on the smooth Darb torus, the sky till it's in): waits on the user's choice of
  a short wait at load or a rough first surface.
- Built only (`--built-floor`), 1 change of 11% in 3 dives: the floor color to a coarse level's red as the coarsest
  level was let go.

### [ ] A test drone not shrinking as it dives (2 of 49 runs)

Seen 12 December in `tools/mac_battery.sh` (`plane_penrose_frames`' floor dive, `torus_penrose_frames`' faster
dive): from the first frame the drone's scale never followed its height, only doubled at each loop (0.8, 1.6, 3.2,
6.4), so the sight grew with it, the floor's plain level stood still while its finest went on (all of 0 to 613
drawn as supertiles, two billion triangles) and the Mac's GPU timed out. Not in 10 runs of the same tests since,
nor in the batteries before (some 100 runs); no window brought forward, no link. What it looks like: the map not
selected (auto scale measures to it) or auto scale off at the start, a race. The stats line says both now
("selected true, auto scale on"), so the next run it happens in explains itself. It did (battery 31, 14 December:
`darb_torus`' floor dive; and battery 29's `knot_smooth` loops, the "drone grown to 1.3e11" below): "selected false,
auto scale off" from the first frame to the last, the drone 13.6 to 8e55 till Godot's camera planes failed (728
errors, which now fail the battery). Both say the scene's flight (`scene.rs`'s `flight`) was an error all through:
the stats line's auto scale is off when it isn't Ok, and fly_frame() selects nothing and flies nothing then. So the
map's settings never made a flight: `derive()`'s "none exported" (no settings given) or `flight_of()` refusing
them. The run's tests before and after on the same map started fine. Next: say the flight's error on the stats line
and in the log once, and where the settings come in at a map's start (main.gd giving the profile's settings to the
map) against the map's own start.

### [ ] A rare 0.3 s stall in `monkey_smooth`'s dive

A 0.3 to 0.4 s stall in `monkey_smooth`'s autopilot dive, some 21 to 25 s in: 2 of 18 runs on 10 December
morning, none in the 12 since that evening's fixes (the longest frame after the start 19 to 33 ms; each run's
flight log kept by second). Most likely the frames' lead, a walk of 100 to 460 ms in the tick on a far start,
which went to the builder's thread that day. Seen again, the flight's log says where the frame's time went.

### [ ] 72 frames a second in the headset on every map

The user's goal (10 December: "60 on Mac, 72 on Quest for everything"). Their long flights are bound by the GPU,
not hitches: a second holds 72 where its frames' GPU time is 11 to 12 ms, 45 to 60 at 17 to 19, the pieces drawn
the same in every band (it's what fills the view). Done: the app asks the headset for its sustained high performance
level (`xr.gd` perform(): it had flown with the GPU at 456 MHz of 640), and Godot's lighting, half the frame at a
heavy moment, is measured (`tests/xr_gpu.gd`, `tools/gpu_segments.py`). What's left is the triangles: the smooth
monkey's 2.45 million under the headset's settings (`tests/draw_counts.gd`) are the floor and the plain surface 0.96,
the two levels of frames kept whole 0.63, the other frames 1.03. Finer culling chunks save 3 to 5% (not worth it):
section 3's plan, A1.
The headset's thermal guard: run hot, it puts the display at 90 Hz and holds the app to 45 till it cools ("thermal
state 2", "+fps2"; asking for 72 again does nothing; `flight_report.py` names it). The user's Penrose monkey flight
of 14 December spent 343 of 562 s so, flown minutes after a 2.5 h headset battery: let it cool after a battery
before handing it back. Running cooler is A1's.

### [~] The frames behind a fast dive in the headset

A level of frames standing a few levels behind the drone in a fast dive. Done (10 to 14 December): the host builds a
dive's levels before they're wanted (early levels), a frames build cuts its own tiles (`Levels::tiles_apart()`), a
chart point keeps its last leaves, a flight followed again keeps the drone's motion (`follow_state()`), and the early
levels are chosen from every level between the finest wanted now and the finest wanted at the horizon, aimed a
build's own time and a tick on. The headset's 32 heights a second dive, frames behind of 30 s: the strapwork torus 0.6
(12.1 before), `ico_triangles` 0.5 (8.2), the Darb torus's frames 0.1 (4.5), the Darb sphere 0.2 (4.0); the smooth Darb
torus 4.1 to 4.9 and the Penrose monkey 2.1 to 3.4, whose builds are slow (0.3 to 2 s on an M1: the level's tiles cut,
`lay()`).
Left:
- The smooth maps' slow builds, the frames' finest level a few seconds behind in their fastest dives. Measured 15
  December in the headset (30 s dives): the smooth Darb torus 4.3 s behind at 16 heights a second and 4.9 at 32
  (0.32 of a level on average, at most 1), the knot 0.9 and 1.5 to 1.9, the smooth monkey 1.4 and 2.2 to 2.7, all at
  71 to 72 frames a second; the Mac's Darb torus 0.6 to 1.3 s. The Darb torus's doesn't grow with speed: its frames'
  builds on a smooth chart against the headset's CPU, the cost of one build the look. Profiled (15 December, macOS
  `sample` through the Mac's fast dive): the frames' level builder 91% busy, nearly all of it laying pieces
  (`sub_pieces::lay`: `near::pieces_near`, `near::finish`, `near::distinct`, the chart's points); the plain surfaces'
  two builders were 97% busy each besides, in exact corners' GCDs, now without them (Relaxed fractions: their builds
  some 40% quicker) but as busy (a fast dive outdates each as it lands). Their asks spaced a second apart
  (`--surface-every=1`) took the headset's lag from 3.8 to 4.3 s to 2.7 to 3.1: the laying is the cost to cut.
- The add-on's the same way (its early levels the soonest between: add-on 939f1b3); its dive on the Darb torus with
  frames at 36 heights a second the same as before (it never outruns the range there).

### [ ] The spectator view tried in the user's VJ software

The spectator view tried in Resolume or VDMX (the user's): spectator mode's picture goes out over Syphon
(`ErSyphon`, only while an app reads): pick Eternal Tide as a source, look at its colors and orientation, a
steady 60, the delay beside the music. Left after it: the Syphon framework signed for a distributed app.

### [~] A fast drone no longer flying through auto scale's target

A fast drone no longer flies through what auto scale measures to (the user's, 5 December; the gamepad's 100
newtons made it reachable): a step carries it at most half the way there (the core's `approach_share()`), and a step
through the surface is taken back (`stop_at_surface()`, by the host's crossing check). `tests/fast_approach.gd`: none
through on the torus, the scenes or a sphere at 30 to 1000 newtons; the add-on's own flight has the same hold since
add-on 4b6b172. The Earth's crossing check traces each step itself along the tiles (`Tileset::step_meets_ground()`, 14
December), the floor on or off, skipped where the step can't reach the ground (`Ground::clear_of()`): a fast drone flown
level into the Matterhorn's face stops at it, at some 2.5 ms a second in the headset's busiest second. The Earth's
lens clip made longer no longer lifts the drone (the floor by the lens at most at its rest). `fast_approach.gd`'s
`--tilt`, `--tilt-after` and `--dive-for` fly along the ground, and a drone the ground rose over (a finer tile come in,
meters higher in the mountains) is counted through only if kept under it.
The add-on's Earth the same (add-on 939f1b3: `Tileset.step_meets_ground()`, `sphere.rest_clip_reach()`), checked
headless and by the same tile test; left, flown there with streamed tiles.

### [ ] The Earth's scaling beyond the nearest surface

The Earth's scaling, beyond the nearest surface. Two wishes: in a city, sized by altitude, so skimming along
buildings' edges and diving up and down them doesn't shrink the drone; in the Alps, sized by altitude to an extent,
but with the mountains' scale felt when skipping off their tops. Ideas, none built:
- Only what's the drone's size counts: the distance to the ground as smoothed at the drone's own scale (the
  tiles' coarser levels), so a building or a summit passed is too small to count, and what's flown at and stayed
  on resolves as the drone shrinks onto it. One setting: how many drone sizes across a feature must be to count
  (0: the nearest surface). About a day; could serve every map.
- Slow to shrink, quick to grow: the nearest surface, with the drone's shrinking limited in its own time, so a
  pass by a wall or over a summit is too brief to shrink it. About an hour, on every map; skimming one long wall
  would still shrink it in the end. A cheap first try of the idea above.
- Sideways counts less: the nearest surface with level distances stretched, so walls beside the drone look
  further than the ground below. Fixes the city, not a summit.

### [ ] The test gaps of 14 December plugged

The user's go (14 December), before A1, in this order:
1. The verdict tests rerun: 66 of the 92 test scripts print PASS or FAIL, and the batteries run 4 of them
   (floor_order, hover_flicker, surface_level, xr_loops). A regression runner (`tools/regress.sh`) flies every verdict
   test with its own arguments and compares with the last run: the Mac's in the daily suite, the headset's (xr_*) in
   the overnight one. Would have caught the spectator's errors following a pilot onto `ico_triangles`.
2. Done (14 December): the batteries fail on the app's warnings that say a part failed; the first catch, the giant
   levels' windows asking for a level let go (mended the same night).
3. Done on the Mac (14 December): `tools/mac_battery.sh`'s yoyo, `xr_yoyo` on each map (three dives and climbs back,
   YOYO PASS/FAIL), its flight log moved into its folder; the headset battery's the same (15 December).
4. Done (14 December): every flight log keeps the app's memory, video memory, nodes and objects each second, and
   `tools/flight_report.py` says their first quarter's median against their last's (GROWING past a fifth);
   `tools/soak.sh <out> <map> <minutes> [mac|quest]` flies dives and climbs that long, SOAK PASS or FAIL; a
   15-minute one in the overnight suite (the headset's first, 15 December: PASS, nothing grown, no long frames).
5. Right, not only steady: a floor drawn wrong but steadily passes every change test (the near cuts 10,000 heights
   off till loop 24). The build-free floor's pictures against the built floor's (`--built-floor`) at held moments of
   the user's flights (`--replay-hold`), the share of pixels apart.
6. The add-on in the daily suite on days it changes: `tools/keeping_up.sh`'s dive on 2 or 3 maps.
Item 1 done (`tools/regress.sh`, 14 December): the Mac's 44 tests all pass or are the runner's own to mend, the
headset's 14 pass but two, to look at with the headset: `xr_follow` (orbit's pivot mark in the headset's HUD 13.4
degrees off the map's center) and `xr_hands` (the hand's dot never on the panel, (-1, -1): the user used the panel
that day, so likely the test's hand against the panel's place since 5 December). Item 5 done: `tools/floor_truth.sh` (a recorded flight's moments held and drawn build-free and built, the share of
8 x 8 blocks apart, `tools/png_diff.py --block=8`). Its first catch, the same evening: the bend's faces beside the
drone's bent about the foot, their curve taken on their rim (4 to 5% of the picture wrong at the triangles monkey's
loop 23, 0.03% before the bend; mended, 0.2 to 1.5%: what's left is the patches' reach, finer levels' speckle at the
surface's limb drawn by the builds only).
The maps the batteries miss: the next item.

### [ ] The daily suite flying the maps it misses

The batteries fly 13 of the 37 maps: none of the Earth, the spheres, the fractals, the scene maps or the
Mandelbrot, two of which the user flew on 14 December (`sphere_penrose_frames` at 68.6 frames a second, 52 of 270 s
under 65; the Earth's lens clip lift), and the Earth's fixes that day were tried by hand. A short set for each kind
(hover, one fast dive, the user's newest flights followed again), some 30 minutes more a day; and the battery's
summaries compared each day (`tools/battery_compare.py`: hitches flagged, a frame over 50 ms half again as long).

### [ ] Clippy at none

Some 120 warnings across the crates (the engine 64, Godot's 36, the Earth's 12, the flight's 2, the bindings' 6),
most of them style, so a new real one is lost among them: the cheap ones mended, the deliberate ones allowed where
they stand with why, and none from then on.

## 2. Spectator view: the flight at 1080p60 on the Mac, for VJ output

The Mac runs the app as a follower (`--spectator`). The pilot (the headset, or a second window for tests) sends its
flight's state every frame: the map, the world's exact text, the drone's pose, size and clip, what's selected, the
head's turn. The Mac's map follows it and builds at the Mac's own detail. It never flies the drone itself, so the two
can't drift apart (their math libraries, their builds' timing and the Earth's tile loads all differ).

### [~] Spectator mode

Spectator mode (`spectator.gd`; the panel's Spectators section, or `--spectator`): 1920 x 1080 at 60 frames
a second (50 a setting) whatever the window, full screen on a display chosen, no HUD, out over Syphon while an
app reads. Smoothed by showing the flight one update and the packets' unevenness behind, between the states
either side of each frame's moment (not predicting): a pilot at 72 a second turning steadily, four fifths of the
spectator's frames within 0.2% of its rate (32% spread as they came). Four views: the drone's camera, the
pilot's head, chase, head orbit (keys 1 to 4 and C, the panel, or a Quest button: Spectators' View, unassigned
till the user picks one), a dart standing in for the drone. Frame times at 1080p on the M1 Air (recorded
flights followed): a steady 60 on the torus, a scene, a fractal and the Mandelbrot at half resolution; a sphere
with frames 1.7% of its frames over 25 ms. Thirty minutes of the torus's flight followed, the Mac doing nothing
else: 60.0 frames a second every minute, no frame over 17 ms after the first, no thermal warning (flying the
pilot's deep dive as well on the same Mac, it followed at 51 to 59). The panel's switches checked
(`tests/spectator_switch.gd`). Left: the views tuned by the user's eye
(how far behind, how fast the chase turns); tried in Resolume or VDMX; holding a view from the Quest button.

### [~] Syphon out to VJ software

Syphon out to Resolume or VDMX, written in the extension. The spike works (4 December): Godot's own Metal
texture handed to a Syphon server each frame with no copy through the CPU, 1920x1080, about 0.2 ms of a 10.6 ms
frame on the M1; a Syphon client received the app's picture, the right way up and colours (`ErSyphon`,
`tools/fetch_syphon.sh` builds Syphon without Xcode, `tests/syphon_out.gd`). Left: wired into spectator mode
(published only while an app is reading), tried in Resolume or VDMX itself, the framework signed for a
distributed app. Spout or NDI later for the Framework Desktop (no Syphon on Windows or Linux).

### [~] The headset sending its flight to spectators

In the headset: the Quest sends its state and the head's turn (Send to Spectators in its panel): done, at
no cost to its frame rate (72 on the torus and a sphere with frames while sending). Left: flown by the user with
the Mac beside it, the delay judged by eye (the two clocks differ, so it can't be read off the packets), the
views tuned.

### [ ] The Mac's long frames in repeated dives and climbs

The first 15-minute soak (`tools/soak.sh`, 14 December, the smooth monkey on the Mac, 135 rounds of a dive 16
levels down and the climb back): nothing the app holds grew (memory 99 MB, 2,750 nodes all through), but frames
over 60 ms came again and again after the first round: 57 before the bend (65 frames a second on average, 412 of
926 s under 54, the floor behind 7 s), 25 with it (72; 273 of 829; 2 s), the longest 134 and 137 ms. The 3-round
`xr_yoyo` passes on most runs: it takes the long flight to see. They're the Mac's: the same 15 minutes in the
headset (15 December) had none after the first round, the longest 53 ms, nothing grown (memory 105 MB, 3,060 nodes),
66 frames a second on average (316 of 914 s under 65: "72 frames a second in the headset" above). On the Mac they
come at the map's top after a climb (n 0, 1.2 to 2.4 million triangles in view), the app's work 17 to 26 ms of 72 to
133: the rest the Mac's drawing, which its flight log can't time (its GPU reads 0). Matters for the Mac's spectator
view at 60; Godot's own frame timing (RenderingServer's GPU time on Metal) is the next look. Moved here 15 December: the headset has none, so it's the spectator view's (60 on the Mac), not the
pilot's.

### [ ] The drone's body for the chase views, chosen once spectator mode works

## 3. Cheaper frames far away and small on screen

Frames maps are bound by the GPU in the headset (Detail at 70% there to hold 72 frames a second).

### [~] The floor's levels a tenth as far apart in depth

The floor's levels a tenth as far apart in depth (7 December, the user's trial: "ill see how i like it"): a
frame's sunk foot shows through the floor less (the plain surface 2% of its distance back, where it was 0.6% for
every level drawn). Waiting on the user's flights: do they like it, and do far lines flicker in the headset
(levels 0.06% apart are told apart to some 600 drone meters there)? If the feet still show: frames drawn from
their ground up from outside too, which is exact; a floor of one layer (the design painted in the surface's
shader) is the experiment offered beyond that.

### [ ] The near cuts' rules made one

The user's go (14 December), after the pre-A1 list. A substitution level's near cuts are kept, made again or let go
by rules that grew one bug at a time: SPARE (left unbuilt only well inside what's allowed), HOLD (a level drawn so
kept so up to twice it), the serving test (the sight within the cut's reach, the foot within its fineness, the stray
within HOLD), the cut's own stray (local_stray()), the exact place of the point below, outlined or cores by the
drone's height; 13 tunables in sub_patches.rs. Every one of 14 December's floor bugs was in how two of them met. One
rule for a cut's life (when it's made, kept, made again, let go, and what stands in for it then), written once as a
small state diagram at the top of sub_patches.rs, the same pictures and numbers in the battery and the repeated
floor dives (tools/floor_repeat.sh) after.

### [ ] A1: Only what's seen drawn

Waits on the user's word. The rule (the user, 12 December): no frames outside the view drawn, wherever not drawing
them makes it faster. In order, each measured in the headset before the next (the steps below).

Background. The user's plan of 10 December: "all frames load that are in view in front of the fog, facing me, and I
facing them", lower detail as they get further and go into the fog, at 72 frames a second in the headset and 60 at
1080p for the spectator's picture; nothing seen may change, only what couldn't be seen stops being drawn. Where it
stands: a level's pieces are in 3 x 3 chunks the view culls whole; a level kept whole stands all over the shape, the
far side of the body too, hidden only by depth; pieces a little way off have half their triangles in the headset
(Plainer Far Arches); the headset draws 20,000 to 22,700 pieces on the smooth knot and monkey from 15 levels down and
up, at 37 to 55 frames a second (the GPU: 31 to 41 ms a frame in the flights' logs), under Detail 70% and Most Pieces 24.
The view's culling stays by 3 x 3 chunks: finer chunks were measured on 11 December (3 to 5% fewer pieces for two
to three times the draw calls) and are not done. Where the triangles are (11 December, the monkey under the headset's
settings, 2.45 million): the floor and the plain surface 0.96, the two levels kept whole 0.63, the other frames 1.03.
A1 is the GPU's side; fast dives in the headset are bound by its CPU (section 1). A cooler headset too: run hot (the
user's long flights), it holds the app to 45 frames a second at 90 Hz till it has cooled, 18 minutes of a 20-minute
flight on 11 December (section 1's refresh rate note).

#### [ ] 0. The surface map's tick in parts

The user's go (14 December), first of A1. `ErSurfaceMap::tick()` is 741 lines over a node of 60 fields and 94
functions, `Frames::tick()` 655: every regression of 14 December lived in pieces of them meeting (the near cuts, the
exact place, the frames' early levels), and A1 adds to the same paths. Each part its own state and tick: the plain
surface (whole and near), the floor (the cells' patches, the substitution's supertiles and near cuts), the frames,
the flight and its following. No change to what's drawn or flown: the battery the same to the bit before and after.

#### [ ] 1. Nothing behind the body or past the fog drawn, at any level

A frames piece not drawn where the map's own surface hides it (the far side of the body, on any shape: about half of
every level kept whole now) or past where the fog hides it (where it leaves under a 255th of its color, so the
picture can't change), for every level. Written for every level and not for the levels kept whole alone (the user,
12 December: step 4 retires those, and its rule is built on these two tests).

#### [ ] 2. The farthest pieces as boxes

The farthest pieces as boxes (some 85 triangles a piece now, 12 then), held to the same picture by
comparing the two.

#### [ ] 3. The floor's far levels cheaper

The floor's far levels cheaper: a substitution map's supertiles (option B) can take a plainer mesh where
they're far, chosen per supertile as outlined or not is now.

#### [ ] 4. One rule for every level

One rule for every level (the user, 12 December): a piece drawn where it's in view, not behind the body,
short of where the fog hides it, and over about a pixel across; its detail by its size on the screen. A level's
pieces are then drawn out to a distance in proportion to their size, about as many pieces for every level, so the
cost goes with the levels in view and not the map's size; looking straight down, only the levels that can be seen.
Levels kept whole go (a special case for the user's frames vanishing far off, 7 December: under the rule a coarse
level's pieces stand till they're a pixel or in the fog), and with them the split between the instanced levels and
the giant ones, and the settings Whole Frame Levels, Most Pieces and Detail, one setting in their place (the size
on the screen under which a piece is a box or not drawn). Then that setting as fine as 72 frames a second allows.

#### [ ] 4b. The floor's patches cut finer only near the foot

A patch level's bars are cut into parts by the nearest the view draws (the drone's height, or the clip start pushed
out), every cell alike: the cells far from the foot cut as finely as the one under it. The user's smooth knot flight
of 12 December with lens clip pushed out (clip start 460,000 units): even with the parts going by the clip start, the
coarse patches (cells of a million to 170 million units, 12 cells out) were cut up to 256 ways, 5 million triangles
(the map's usual 0.3 to 0.5). Each cell's parts by its own distance from the eye, as the near cuts already are: the
floor's side of step 4's detail by size on the screen.

#### [ ] 5. Antialiasing in the headset

Antialiasing in the headset, a setting of its own: none on the 3D view now (each eye is drawn at 2064 x
2208, some 25 pixels a degree; far thin lines stair-step and shimmer, which reads as grain); 2x or 4x, its cost
measured.

### [ ] View Reach's slow ticks on smooth maps

View Reach on a smooth map: its slow ticks. Found (10 December, `tests/dive_cost.gd` on `monkey_smooth`, the
autopilot's dive, 1280x720 on the M1): with View Reach the frame rate falls to 22 a second and stays (61 to 121
without), the GPU drawing the bigger levels; 24 to 67 ticks a dive over 20 ms (worst 46), each a renderer call
waiting a frame for the saturated render thread, not the upload's size (126k corners take it 0.8 ms without View
Reach; capping uploads at two surfaces a tick changed nothing). So the fix is the GPU's cost: the item above
(cheaper far frames).

### [ ] View Reach on by default; the icosahedron Sierpinski sphere at 72

Then: View Reach on by default if it fits, the icosahedron Sierpinski sphere from 67 to 72 frames a second
(Detail's way back toward 100% is A1's step 4).

## 4. Plane maps' slow start in the headset

Nothing open. (10 December, the headset: the plane of triangles, the 2 x 2 strapwork plane, the 3 x 3 Inferno plane
and the Penrose plane each hold 72 frames a second from their third second, the first two the app's own start, and
through a 30 s dive: the longest frame 15 to 19 ms.)

## 5. Pointed throttle on the Quest controllers

### [ ] The squeezed grip's hand points the throttle

The hand whose grip is squeezed points the throttle; grip pressure is the amount, the triggers add more.

## 6. The look

### [ ] Pops where builds land late

Pops where builds land late (10 December, the Mac's battery run with other work loading the Mac):
`darb_torus_frames` 5 pops in 60 s, the most 7% of the picture, where a quiet run has none (the most 0.4%); and
`surface_level.gd` on `monkey_triangles_smooth` failing 1 run in 4 quiet ones (7 frames 25 to 35% off early in the
dive, a surface build of 1.3 to 1.7 s at the start). Both are late builds: what the headset's slower CPU sees more
of.

### [ ] A fine frames level changing as its build lands

A fine level of frames seen changing as its build lands (10 December, `xr_loops`' still view: each frame drawn
again from the frame before's camera, so only what the map changed shows): one pop in a 60 s dive on
`monkey_triangles_smooth`, 1.1% of the picture, the finest lattice in view thinner after a build; none on
`monkey_smooth` or the smooth Darb torus, and loops and recenters change under 0.5% of the picture. The lone jumps
`xr_loops` counted before were the camera passing through a piece (the still view's change there: 0). Goes with
section 3's plan (what's drawn at a level's rim).

### [ ] Outlines and Solid view's cavity against Blender's

Outlines against Blender's, and a Solid view's cavity (the user's scenes have it on: ridges lighter, valleys
darker, worked out on the screen). (Lit as Blender since 10 December: the frames' pieces, the floors and the
fractal maps' cells by the Rendered look, `look.gdshaderinc`; a scene map's objects by its own file's view, the
MatCap of its Solid view, the map's "look".)

### [ ] Should the frames count as ground for auto scale?

## 7. New combinations and engines

### [ ] Frames on the Earth maps (standing on the tiles' ground)

### [ ] Google's 3D tiles on a sphere map

### [ ] A general fractal engine, copies of copies, in place of the digit fractals

The user, 13 December: "i want the generality and dont want to limit myself, a forest of trees was just one
example ... i ultimately want this to replace the existing fractal engine". A fractal as a set of copies of itself
(an iterated function system): each copy its parent turned, scaled and moved, any number of them, each with its own
ratio, overlapping or not. Written once in the engine and drawn by both hosts. Today's digit fractals
(`crates/engine/src/fractal.rs`, the add-on's `fractal.py`: the Sierpinski tetrahedron and the gem galaxy) are the
special case of copies on a cube lattice, never turned, scaled by a whole factor (2 or 3). So this replaces them:
those two maps rebuilt on it and flown against the old ones till they look and measure the same, then the digit
fractals deleted from the engine, both hosts and the map export.

What it keeps from the digit fractals: endless both ways (a dive goes down into a copy; a climb makes up the bigger
piece the current one is a copy of, by a seed, as the made-up digits do now), pieces opening up by their distance in
their own size, the closest point on what's drawn (auto scale's mesh mode), stop at surface, loops anywhere. What's
new: loops that turn as well as scale (a copy can lean), so the drone's place is a path of copies plus a place in
the last copy's own frame (float64 there; exact where the copies allow it, as the lattice is now, or not: decided
when it starts); pieces with a thickness to measure to (a branch a tube, not a line).

The general form: a map has kinds of piece, each with its own copies of the other kinds (a graph-directed iterated
function system): a forest whose copies are trees, a trunk whose copies are branches, trees picked from several by a
seed so no two are alike. A map's top can be a place with an edge (a forest; auto scale's From the Start already
keeps the drone from outgrowing its start) or endless upward like the digit fractals. Copies turn, mirror and scale
evenly and never stretch: the drone loops by one even scale, and nothing may stretch as it nears (zoom realism).

Made in Blender the way the user's `tree_fractals.blend` does it (in the Proton blender folder: a geometry nodes
setup from a tutorial on the `curve` object, each branch a line from the root to an empty, the 9 branches put at
every tip at 0.4 the size, 5 generations, about 1,000 variations baked as meshes): each copy an empty (where it
is, its turn, its scale), each kind's look a mesh. Two things in that file the engine won't copy: Align Rotation to
Vector points a child up its branch but drops the parent's twist, so only the trunk's own chain is an exact copy;
and every copy takes the same 0.4, a short branch carrying as big a tree as a long one.

First maps: that tree (its empties `branch` to `branch.008`, 0.4); a forest of varied trees to fly into, any tree
endless, the fog scaling with the drone as it does now; the Sierpinski and the gem galaxy. Open for the tree maps
(the user's call): branches only at the tips (endless detail at the canopy's edges, trunks plain tubes at every
zoom) or along each branch too, so a dive anywhere finds finer branches.

## 8. Smaller port pieces

Nothing open. (Exact places for a sphere map's instanced levels: none needed. Both layouts flown 1200 halvings deep at
twice the usual rate, 10 December: no built level ever without a place, which `sphere_frames_flight.gd` now fails on.)

## 9. Blender on the Rust engine

Godot already calls the engine; this makes Blender call it too, so each feature is written once.

### [ ] Blender's tick as one call into the engine (the scheduler and worker threads in Rust)

### [~] The add-on's flight features as a thin caller over the core

The add-on's flight features as a thin caller over the core (R6's Blender half: flight.py's FlightFeatures, 2,000
lines that read and write the drone directly, becomes a caller of the same flight Godot's host flies). In so far
(10 December): `_native.Features` (the core's features.rs) flies the 13 recorded add-on flights (vectors/features)
within the core's tolerances; the Godot host's flight front end is its own crate, `eternal_return_flight` (the
scene's settings made into a flight, scaling configs, the selection's rules, the drone flown by raw axes), and the
binding has it as `_native.Scene` and `_native.Drone` (test_engine.py's test_drone). Then, each checked first:

#### [~] b. The shadow run in the add-on

b. The shadow run in the add-on: tools/core_shadow_probe.py (a flight_sim probe; tools/core_shadow_all.py flies
every recorded scenario and the maps' flights) flies a `Drone` beside the add-on's own flight, each tick from the
add-on's pose at its start (Drone.follow()), by the raw axes it read and a `Scene` of the scene's settings as the
exporter writes them, the selection measured as the add-on measures it (an object's origin and mesh, a sphere's or
surface map's center and point below, an endless fractal's shapes), the host's own moves given to it as relabels
(a map's loops and recenters, an endless anchor's, Keep Drone at Origin's world moves), the flight sticks at rest
but while orbiting (the add-on's physics moves the drone between ticks), gravity's pull compared by starting each
tick with the velocity the add-on's pull takes away in a step (what's left is how far apart the pulls are), the
physics' frame the Drone object's turn, a click's config in the settings the Scene is made from (the scale's limits
a tick later, as the add-on reads them before its click), each config also applied by the core
(Scene.apply_config(), as stage c will) and its settings checked against the add-on's. Agreeing tick by tick (10
December, to float32's rounding), all in tools/core_shadow_all.py: the 13 recorded scenarios, wrap, dives at the
flat Darb torus's vertex (loops, recenters, full throttle: stop at surface's crossing), the cube sphere (a loop),
the gem galaxy (28 loops, recenters, the world moved), gravity (toward the selection, to its mesh with auto scale
and tidal lock, let go down the drone's own Z; on the Habitat along its turned Split Axes; on the Earth to the
ground below), scaling configs (the Gyre's and the Habitat's clicked, one whose scale range loops the drone into
it, a let go's default_config), Mandelbrot (a dive of 82 loops, a climb of 29) and the Earth planet (loops by 8,
recenters). Left: the Earth of 3D tiles streams no tiles headless (no window draws), so its flight there measures
to the valley level it starts with, not the ground: its valley levels (sphere.follow_base()) want a flight with
tiles, in a window.

#### [~] c. The switch: Fly by the Core

c. The switch: the add-on's Extras has "Fly by the Core (Experimental)" (flight_options.core_flight, off by
default; add-on df2f1fe, core 0.22.0 shipped): on, the drone is flown by a `Drone` once a frame (fly_core_frame():
the 0.01 s ticks beat against the 1/60 s frames, a judder; once a frame, even), its pose written to the rig and
get_camera_matrix(); the add-on keeps picking, the selection and its configs, the HUD (readouts from the core's
state()), Record Camera, Keep Drone at Origin (Drone.rescale()), the sound, and the maps' own moves (add-on 92f5884:
sphere, surface and endless maps' loops and recenters decided by the add-on's own code, their drone part given to the
core's drone as relabels, as the shadow does; the core's flight never held at the limits on a map whose world
loops, as Godot's). Checked (tools/core_flight_check.py, against the add-on's own flight): the 13 recorded
scenarios 0.3 to 1% apart (the per-frame against per-tick physics); the Darb torus, the cube sphere, the Blue
Marble Earth and the gem galaxy dives the same loops and recenters, heights 0.2 to 3.5% apart, no jumps; off, frame
for frame the same as before. Then (add-on 3b53b84) a Mandelbrot floor (the add-on's loops and mandelbrot.loop(), the
core's drone relabeled about the point below: the dive 82/84 loops, no jump) and an Earth of 3D tiles
(sphere.floor_move() as the core's floor(), follow_base() a tick at a time; untested with tiles, which don't stream
headless), and the add-on's scale limits kept on a scene without a loop (the core kept none there: a minute of
scaling down took Blender's float32 drone to scale 0). Falls back only with Record (inputs) on or a parented
Drone. The scale's limits without a loop, the core's side: the flight crate's Live::set_hold_limits(), the binding's
`Scene(..., hold_limits=True)` (the scene's limits held where it doesn't loop, never on a surface map; the core's
features hold any finite limits, and now fit them with nothing selected too, as fit_scale_range()). The add-on
flies by it since core 0.23.0 (add-on fb68596: its held_limits() keeps its own clamps, the loop by 1 retired).
A review's four
findings fixed (add-on 6765045..23470b5: the tilt at rest, the HUD's readouts in the add-on's meters, the scale
held where a map's host can't loop, Reset Scale and Reset Locations mid-flight). Left: those two fallbacks, a world
moved off its first coordinates before a flight (the core's drone drifts toward the target, the add-on's flies
straight: the same on main before the fixes, tools/probes/reset_mid_flight.py shows it), the maps' loops in the frame-change handler in a windowed Blender, and the
user's flight with the sticks (the Earth's tiles and a Mandelbrot floor among them).

#### [ ] d. flight.py's own pose math deleted

d. flight.py's own pose math deleted (scale(), _loop_scale(), auto_scale(), tidal_lock(), orbit(),
gravity_pull(), stop_at_surface(), the odometer, controls.convert()), and the features vectors recorded from the
core's side from then on.

### [ ] The giant functions redesigned

The giant functions redesigned (`parts.settle`, `surface_substitution.settle`, `level_bars`, `Tileset.walked`,
`build_level`).

### [ ] Each Python module deleted once its Rust version has flown

Each Python module deleted once its Rust version has flown in Blender; `build_process.py` and
`background.py` removed.

## 10. Housekeeping

### [ ] The add-on into this repo, and the internal names

Once section 9 is done: the add-on moved into this repo as `blender/`, its history kept and its own GPL-3
license beside the MIT of the rest; `eternal_tide_blender` archived. With it, the internal names: the extension
id `eternal_return` (a new id is a new extension: its preferences start fresh), the operator prefix `er`, the
crates and the Python module `eternal_return_core`, and `eternal_return.gdextension`. (The Android package went
ahead on 12 December, the user's choice: `org.eternaltide.flight`, the old app's files carried over and it removed.)

### [ ] The point below a camera far to the side of a many-faced vertex

The point below a camera far to the side of a vertex of many faces, still inside its first cell, deep down: from
2^150 cells a cell by face 594's vertex of the smooth Darb torus is 1e13 units, and a camera 1e9 units to the side
of the vertex gets the vertex for its foot (the search's rungs from a vertex start a cell out; none inside one).
Tested on 10 December: right to 1e6 units to the side at every depth to 2^300, and right at any depth to 2^100.
Not reached by flying: a dive would have to be aimed at the vertex to one part in 2^129, or fly 3e8 heights
sideways from it. Rungs inside a cell (3^-k) would mend it.

### [ ] A 72 to 90 Hz budget as a formal target

### [ ] PC VR confirmed

### [ ] Old agent worktrees cleared out

## 11. Later ideas

### [ ] Faces of five or more sides taken as they are (today a build script cuts them into triangles)

### [ ] Cosmetics, if seen

Cosmetics, if seen: beam ends on uneven meshes, pinholes on bent quads' floors, speckled crossings far away,
strapwork bends on arbitrary meshes.

### [ ] A hyperbolic map, as a separate place to fly

## Waiting on a verdict

- Detail at 70% in the headset; half-resolution sphere maps.
- The Penrose and Darb-i Imam maps' look in Godot against Blender's.
- The sphere frames' departures from the add-on (motion measured from the point below, the first level at least 1,
  the corner guard).
- The deep trim on smooth maps (a coarse floor level deep down is cut to what's near the drone, where the add-on
  would not).
- The outline switch under the drone (a tile outlined within its outlines' reach of the drone, its core further: the
  Penrose plane's coarse bars, `plane_2x2_triangles`' 8% in one frame): left as it is, the user's call of 14
  December, unless they see it again (shader outlines and a fade offered). It's most of what's left of the smooth
  maps' slow-dive changes (15 December, `--pop-stats`): the Penrose monkey's 10.9% came in the frame level 14 went
  from fine to coarse (drawn by its supertiles, then cut near the drone), the picture's ground dark to the teal of
  that level's tile; the triangles monkey's in the frames the wanted levels moved on by one.
