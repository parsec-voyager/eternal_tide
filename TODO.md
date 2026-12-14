# Eternal Tide: the to-do list

One list for the add-on (`eternal_tide_blender`) and the engine and Godot host (`eternal_tide`), in priority order:
the top is worked on first. Nothing is parked, only lower down. The order follows what would be noticed most when
flying, and changes as interests do. Kept current as items move.

Last updated: 2026-12-13.

Marks: `[~]` under way, `[ ]` not started. A finished item is deleted (the user's rule, 6 December 2026: git's
history has what was done).

Every item is a heading, so the list's outline is its index: on GitHub the Outline button at the top of the file
opens it as a side panel that stays while scrolling (VS Code's Outline view shows the same).

## 1. Land what's in flight

### [~] Build-free floor: cells maps

The floor in the user's fastest dives: a cells map's levels drawn with no builds (11 December, the Godot host:
`crates/engine/src/ground.rs`, `crates/godot/src/patches.rs`). Their knot flight of 10 December has dives of 16
levels a second while the drone goes 40 of its own heights a second over the floor; a level's build lands 0.2 to
0.3 s after it's asked, 8 to 12 heights on, so no fine level was ever where the drone was (the floor black or one
color for a frame or a few). Now each level is placed every frame by its lattice under the drone: the fine and
middle ones one shared mesh of the cells' motif (a patch), the coarse ones their bars cut to a box round the foot,
and the plain surface under them pushed back by its floats' error when it's levels old. Near a side of the drone's
face the faces across it (round a corner, all of them) are drawn the same way, each cut at its own sides, so a
dive down a mesh's edge needs no builds either (`torus_strapwork` starts its drone over one). Flown 14 s with only
the floor drawn, frames with under a fifth of the usual pattern, built and now: the knot at 16 levels a second 12
and 0, the triangles' plane 124 of 287 and 0 (31 and 42 to 54 frames a second), the smooth monkey 74 and 0; the
strapwork torus from its start 20 of 515 and 0; the user's own flight followed again, its fastest second 0.016 of
pattern and 0.079. Fewer triangles a frame than the builds (the plane 2.0 and 3.0 million with every pass
counted). `--built-floor` flies the old way.
Left:
- The headset, measured 11 December (30 s autopilot dives, the frames drawn too, built and now): at some 15
  levels a second the strapwork torus 65.5 and 67.5 frames a second (8 and 2 of 26 s under 65), `ico_triangles`
  63.3 and 67.2 (20 and 4 under 65); the knot at 8 levels a second 67.9 and 68.4; the user's knot flight followed
  again 70.4 as before. Fewer triangles a frame (the torus 0.92 and 1.01 million). At 35 levels a second, over
  twice the user's fastest, the torus is 42 to 45 either way: the tick is 11 ms there (decide 4.5, the frames 5).
  The patches cut at a face's sides cost nothing seen. Left for the eye: the user's own fast dives.
- Where it's still built: a level whose cells are too big for its face's bend (the top dozen levels of a torus
  of flat trapezoids, any smooth map's first few), and where two corners or opposite sides of a face are in
  reach at once (the top of every map).
- A backdrop that changes color in one frame: `plane_2x2_triangles`, the battery's 30 s floor dive (3 heights a
  second), 6.7 s in, 16% of the picture; `torus_strapwork`'s a few times every run, 5 to 12%. Found (13 December,
  evening): a coarse level's bars cut near the drone (and the patches) take their normal from the face's lattice,
  which on some faces runs the other way round, so it pointed into the body and the look lit them from behind: the
  same paint a fifth as bright (40, 0, 48 against 192, 32, 240) as the map's own surface draws it. The view behind
  the bars stepped as the near cut took a bar over the box and again as its level went giant and the surface took its
  color (the giant tint). Mended: the floor's materials lit on the side the eye sees (`looked_floor()`), whichever
  way a polygon's normal was made (the frames keep the winding's: a smooth piece's normals turn from the eye at its
  outline). Four strapwork dives: no change over 4% of the picture (2 to 6 a run before, 5 to 12%), 0 to 4 over 1%
  (4 to 6); three of the triangle plane's: none. Godot's alone (Blender's floor is built, no near cuts or patches).
- What's left in a slow dive on the Mac, 30 s with only the floor drawn: 0 to 5 changes of over 1% of the
  picture a map, the most 4 to 6% (the built floor's are as many there). Some are a cut level's outlined cells
  moving to where the drone is at a re-cut, all at once where a patch's move a cell at a time.
- The substitution maps (Penrose, Darb) have no lattice to place a patch by: their floors are built as before.
- The coarse levels are cut again every few levels of a dive (0.2 to 0.4 ms each, one a tick): 0.3 to 0.7 ms of
  a tick in all.
- Blender's floor is built as before (its frame rate is parked; the user flies in Godot).

### [~] Build-free floor: substitution maps (option B)

The build-free floor for substitution maps (Penrose, Darb-i Imam): option B, the user's go on 12 December.
What the cells maps got on 11 December, by the rule's own tiling (`crates/engine/src/sub_ground.rs`,
`crates/godot/src/sub_patches.rs`): what a tile becomes j levels down is the same for every tile of its kind and
mirroring, turned as the tile is (a supertile: tested for both rules, Darb-i Imam's decagons as drawn, their
outlines' strips cut otherwise); each level is its supertiles' meshes (made once) placed at the tiles j levels
up near the foot (a rung a level: the kept levels' own cut from the level above, roots moved near the foot, kept
while it covers), a node a level, face, kind, mirroring and outlined-or-not, its instances (and which are
outlined, by the drone's distance) written again only when the foot or the drone's height has moved on; a level
whose tiles are bigger than the sight cut near the foot (the cells' cut, `ground::Cutter`); a face whose sides
come in cut at them in the shader; a level's share shown eased over 4 frames. Each node's origin is the foot (at a
face's root, some millions of map units off, a coarse level came out over the camera: the floor all one color).
What a build draws by its window was first kept so each frame in the shader: the bars along the window's edge came
and went as the drone moved, some 150 pops in the battery's floor dive (built 2); written per supertile, 2.
Measured on the Mac (fast dive at 16 heights a second, the floor alone, frames under a fifth of the median
pattern, built and now): the Penrose plane 78 and 0 (0 at 32 too, built 102), the Penrose torus 84 and 0, the
Penrose sphere 76 and 0, the smooth Penrose monkey 0 and 0; the Darb-i Imam torus 4 and 4 (its pattern 0.032 and
0.034). At a moment of a dive held till its builds are in: the plane 1 to 1.9% of pixels apart (a fine level reaches
a little further than a build's window), the Darb torus 0.08 and 0.15% (two built runs: 0.09%). The tick's own share
some 2.3 ms on the Mac in that dive.
The headset (12 December, the build before the speed work below): order, level and hover pass on the plane, the
smooth monkey and the smooth Darb torus, and the frames keep up as never before (the plane's fast dive 0.3 s
behind, 30 s the day before); but the plane's fast dive at 36 frames a second (66 built), the monkey's 64 (70):
the main thread is the limit (97% of its core; the app has cores 3 to 5 of the six, the system and every other
app 0 to 2). Of the main thread our tick was 60% (placing the supertiles 18.5%, of it 12.8% MultiMesh counts set
anew; the rungs' and near cuts 13.8%; the frames 13.7%; powers of phi worked out in big numbers 7.6%) and
Godot's drawing 40%. The smooth Darb torus's fast dive with only the floor drawn failed there (37 of 740 frames
under a fifth of its pattern; 0 the day before), passing on the Mac: its curved faces are built, and builds lag
at the lower frame rate.
Since (the Mac's fast dive, the floor's share of the tick 3.8 to 1.8 ms): a node written again for the drone's
height only when a tile's outlined-or-not would change (a band of heights kept with it), MultiMeshes with spare
room (the count set only when it outgrows it: setting it makes the buffers anew; the frames' too), powers of phi
kept by exponent (worked out in numbers as many digits as the dive is deep, the frames asking every level's
twice a tick: part of the tick growing with depth), and a loop's last world kept placed. A rung cut from the rung
above by its own frames instead of exactly was tried and taken out: on curved maps it kept too few tiles, and the
levels cut from those fewer still, till the Penrose torus's fine levels had none (the battery's fast dives blank).
Left:
- The smooth Darb torus's fast dive with only the floor drawn, in the headset: 37 of 740 frames under a fifth of its
  pattern before the speed work, 3 of 744 and 6 of 774 after, 2 of 757 and 0 of 762 with the curved faces and the
  smooth surface (12 December, evening): passes. The Penrose torus's 0 of 508; the smooth monkey's fast dive 69
  frames a second (64 that morning), the Penrose plane's 50 to 54.
- A curved face drawn with no builds. Done for a flat chart's faces (12 December): its faces are bilinear, so the
  frame and the curve at the root (the chart's second derivatives: `sub_ground::face_model()`) are the surface to
  rounding (tested on a twisted quad out to 40 level units); the supertiles' corners are placed by the shader from
  each node's tangents and curve at its own origin (instance uniforms) and each instance's place on the face and turn
  (its custom data), the near cuts' corners and normals the same way, the faces cut at their sides by that place,
  and `from_root` steps onto the curved surface. The Penrose torus's 0 to 11 of 36 levels were built ("bent 1.29e3
  of 2.68e1"), late, a coarse level missing for frames meanwhile (half the picture changing when they landed); now
  none built, its floor dive 2 changes (one at the start) where it had 7 to 27. A smooth chart's faces (13
  December): their curve is taken too (it had been none: the smooth monkey's coarse supertile levels flat, 12% of a
  shallow moment's picture apart from the floor built, 1.3% now). Where the tiles are cut to the faces (the smooth Darb
  torus), a face's model is fitted where the floor is (`sub_ground::fitted()`: taken again at the face's point nearest
  the foot, its curve the best over two rings of the surface's points, its stray along the normal measured there),
  so its coarse levels are drawn where its root's bend had them built: a slow dive's built level-seconds 24 to 28,
  now 15. Where they aren't (the smooth monkey), a face's tiles run past its sides, a whole face out at a coarse
  level, where no model of the face's own stands for the surface (measured, it strayed by faces): its root's bend
  decides, as before.
- Blender's floor is built as before (its frame rate is parked, as for the cells maps).

### [~] The headset's main thread in fast dives

The headset's main thread in fast dives (12 December, the plane's fast dive at 16 heights a second, the build
before the speed work: 36 frames a second, the main thread 97% of its core). The app is given cores 3 to 5 of the
six (the system, the compositor, tracking, the browser and every other app run on 0 to 2, so nothing the app does
takes their CPU; only heat, the battery and memory's bandwidth are shared); in that dive cores 3 to 5 were 80 to 90%
busy (the main thread, two builders at 81 and 29%, the giant levels' thread 16%). The main thread: our tick 60%,
Godot's drawing and the driver 40%. Since the speed work (879a056): 45 to 52 frames a second, the main thread 91%, the
GPU 12 to 14 ms a frame (at its budget). Decided (the user, 12 December, my recommendation): no new threads now (the
app's three cores are 85 to 91% busy in that dive; a worker for the floor's cuts would take the frames' builders'
time, and Godot's render thread is experimental in 4.7). First the main thread's own work cut (the giant levels'
walk placing worlds, 6%; the giant levels' tick, 9%; meshes swapped as a level's split changes, 3.5%), then A1 for
the GPU; more cores looked at again only if fast dives are still bound by the CPU after that.
Done since (3b0f4ed, 15b3271): places no longer worked out again (the two caches let everything go at every loop:
13,000 a second in that dive, now some 9), the giant levels' builds placed once a tick, the run's arguments read
once. 49 to 54 frames a second (the main thread 90%, our tick 52% of it; the GPU 13 ms of its 13.9). Left on the
main thread: the floor's exact rung and near cuts (15%), placing its supertiles (10.6%, of it 3.6% MultiMesh counts
set anew as a level's split changes), the frames (12%), the giant levels' tint answers worked out exactly (3.75%);
and Godot's own drawing (some 45%): option B doubled the draw calls in that dive (282 a frame, 135 built), the
floor's supertile nodes a level, face, kind, mirroring and outlined-or-not each.
Done (13 December): a node a level and mesh on all the level's faces, each face's place, tangents and curve its row of
a texture sent each frame (`sub_patches.rs`). The user's Darb sphere at its shallow levels (12 December: the headset
drawing 18 to 48 ms a frame, 33 to 37 frames a second): 885 floor nodes for 101 supertiles, 1,003 draw calls; followed
again in the headset, 20 to 29 nodes, 28 to 54 draw calls, the drawing 0.3 to 4.5 ms, 64 to 72 frames a second. The
plane is one face a level: its 178 nodes stay (the same speed, old and new back to back, on the Mac and in the
headset). Tried and dropped: one node a mesh for every level at once (178 to 27 on the plane) sent three times the
floats in a fast dive (each face's refill wrote every level's instances of its mesh again) and drew it slower; the
levels' push, share and colors read from a texture too, 10% slower (they're the level's material's). The stats
line says the floor's nodes, supertiles and floats sent each tick.

### [ ] What the batteries found on 11 December

What the batteries found on 11 December (`tools/mac_battery.sh`, `tools/quest_battery.sh`: since that day
they fly every map at the pilot's fastest and twice it, and the pilot's own flights again at their speed and
twice it; all the user's to have mended before A1), most seen first:
- The frames behind in fast dives, in the headset: the smooth Darb torus 7.8 s of 28 (its finest level up to 8
  behind), `ico_triangles` in the user's own flight 6.9 s of 117, the torus and `ico_triangles` in the
  autopilot's dive all the time (below). The user's smooth Penrose monkey flight of 11 December (20 minutes,
  some 250 levels down): a frames level behind a second or more in 110 of its 139 seconds at 72 Hz (and nearly
  all at 90), the longest 28.6 s, up to 75 levels behind; the floor behind 33 s, up to 164 builds waiting.
  The headset battery of 13 December (its CPU and GPU held low all night, below): the floor behind 0 s in every
  dive and every flight followed; the frames in the dives at 16 and 32 heights a second behind 0 to 4.8 s of 30, a
  level at most two behind, 0.4 levels on average at most (the smooth Darb torus); the user's flights followed again,
  the smooth Darb torus's of 12 December 1.7 s of 120, `ico_triangles`' of 11 December 12.9 s of 120 (7.4 in its
  own log), `torus_strapwork`'s of 11 December 9.4 s of 120 (0.1 on 11 December): its fastest seconds, 160 levels in
  two, up to 10 frame levels unbuilt with no build waiting. Not the level pool's growing (followed again on the Mac
  with it as it is, not growing and growing for the levels wanted now alone: 4.7, 6.6 and 7.3 s behind): see
  "The frames behind a fast dive in the headset" below.
- The headset's tick in deep fast dives, still growing with the depth (profiled 12 December: simpleperf, the
  autopilot's dive at 32 heights a second). Mended that day: placing worlds (the giant levels keep a world a loop,
  all placed again at every loop; now kept with their exact points, and powers of two by shifts): the end of a
  30 s dive some 1400 levels down, the strapwork torus 58 to 61 frames a second, `ico_triangles` 55 (30 before,
  under the profiler). Since (12 December): the places kept through every change of today (none worked out again
  but the last today's), powers of phi kept, the giant levels' builds placed once a tick, the MultiMesh counts set
  only when outgrown; what's left of the main thread is in "The headset's main thread in fast dives" above. The
  Mac's decide at 1250 levels down 0.9 ms (4.4 before).
- The headset's refresh rate: in the user's flights of 11 and 12 December it went 72 -> 90 Hz by itself in
  stretches of 15 s and more (18 of a smooth monkey's 20 minutes), the app then at 45: the headset running hot. Its
  system log (12 December, 23:21): the CPU at 92 C, "thermal state 2", the mitigation "+fps2", the display to 90 and
  the app held to half; cooler 15 s later, back to 72 by itself. Every second at 90 in every flight was at about 45.
  Not the app's to set (asking for 72 again does nothing): running cooler is (A1's cuts). `flight_report.py` names
  it. On 13 December, charging on a table at 100%, the headset was at thermal state 1 within 6 s of a ride's start
  and in and out of it all ride (its CPU and GPU levels 3 and 2, the GPU at 456 MHz a third of the time, where the
  battery of 11 December ran at 4 and 5, 640 MHz): that night's frame rates in the headset are low by that much
  (the smooth monkey of triangles' fast dive 42 frames a second, 68 on the 11th).
- One-frame changes of a substitution map's floor in the slow dive (3 heights a second, the floor alone, the
  Mac): the smooth Darb torus 7, the most 30% of the picture; the smooth Penrose monkey 11, the most 13%; the
  Penrose plane's most 20%. With option B (battery 18): the plane 4, the most 2.3% (its own item above); the smooth
  Darb torus 20, the most 45%; the smooth monkey 9, the most 19% (their curved levels still built). Looked at on
  the smooth Darb torus (12 December): the 45 to 56% is its first fine level landing just past the test's first 3 s
  (the floor's plain blue under the pattern's dark tiles); the 9 to 15% at loops were the plain surface's shade: it
  was lit by its cells' facets, and rebuilt a level finer at a loop every facet turned (unlit, they were gone). Now
  it's lit by the surface's own normals (the chart's, at each corner: `World::face_about_shaded()`): over four runs
  each, 3 changes of over 5% where there were 6. Then (13 December) the 13 to 15% steps as a level went from drawn
  to giant: the map's own surface, tinted with that level's color, was drawn darker than the level (its color set
  as a Godot Color, which Godot takes as sRGB; the levels' are linear): now as bright, the most after the start
  2.6% over five such switches. Left:
  - A level's color over the view for a second or so, mid-dive, option B only (the built floor flown the same way
    has none): about one run in three of the slow dive, the color growing as the drone comes on, gone in a frame; in
    the headset too (1 of 6 slow floor dives, 13 December). The cause (found 13 December, evening): a coarse level
    drawn in front of the finer ones, its face's model off the surface under the drone by a fixed amount in the map,
    so twice as much of the drone's height each loop. A model taken at a face's root (where a level unit is under
    FIT_LEAST of its face: every level from 7 on this map, never fitted again) is the surface to its chart's
    derivatives' digits, some 1 in 10^8, times how far the root is: some hundred thousand heights for a coarse level
    deep in a dive. Measured each frame against the point below, a level 8's model was off there by 0.02% of the
    height, then 1.4% forty frames on, past the step the levels are pushed apart by (0.06% a level); a rung cut
    afresh no better (the same root: the "rung kept 13 loops" a recording had found was the error's age, not its
    cause). The near cuts the same, and by their tilt as well: pinned at their own foot and kept while the drone flew
    up to NEAR_COARSE heights on, off under it by a tilt of 1 to 7 in 10^5 times that. Mended: the face the drone is
    over held to the point below (`sub_ground::pin()`, from `fitted()` and `local()`: where its model is off there by
    more than a bar may stray under the drone, taken again about the foot's place, its point the point below's), and
    each near cut on it moved every frame by what it's off there. Flown in turn with and without (14 runs each, no
    logging: the rate swung from batch to batch, and per-frame logging hid it): mid-dive, 1 run of 14 (one change,
    16% of the picture, a coarse level showing near the horizon) against 3 of 14 (one of them twelve times over).
    Left: that far band now and then (a model's error grows with the distance's square that far off), and changes
    just past the start (frames 200 to 300, 3 runs of 14 either way: the first levels' landing, below), and the
    growing color now and then all the same: 20 dives recorded that evening, one with three (each gone as the coarsest
    level drawn went giant), not seen again following that flight (a follower ticks and recenters otherwise: as
    before, only live). The tint's switch as a level goes giant (the backdrop behind every bar changing color, the
    bars on top) is a backdrop flip, as the cells maps' above.
    Later that night: the growing color came back in one dive of three, and in those dives every 21 loops or so
    (7 levels: the dive point the same in the tiling again), for 3 loops (one level), each time gone as that level
    went from supertiles to a near cut. Two causes found and one mended. (1) The pin put the model right at the
    foot's place as the model itself had it (`from_root()`, the model's own inverse), so a model aside of the surface
    agreed with itself there and laid the level's bars that much aside; and each near cut was held along the
    surface's normal alone. Now the foot's place is the exact one, as the giant levels' answer has it
    (`sub_ground::below_at()`: the point below's (u, v) as its face's ideal point, times the level's size, less the
    root's), for the face's pin, the near cut's place and each near cut's hold, aside as well as up or down: 2 dives
    of 18 with it, fainter (15 to 42%, 2 or 3 times), against 2 of 6 (35 to 45%, up to 8 times). (2) The real
    cause (14 December): a level no longer drawn kept its supertiles. Its material was let go with it, but its
    nodes, the instances as last written, stayed: their rows were taken by other levels' faces as they came, so
    the old level (the first one drawn as supertiles, level 3, from some 130 frames into the dive) was drawn on
    whatever face had its rows, with its colors and its push frozen. Its red showed through a finer level's gaps
    (the level's own answer, a gap, was right), and went with that level's rows at its hand-over to a near cut;
    every 7 levels the rows came round to it again. Mended (`SubPatches::place()`: a level's nodes let go with its
    material). The slow dive, 8 runs each in turn: 26 to 33 small changes a dive (1 to 2% of the picture, in runs
    every 100 to 150 frames: the old pieces on the rows' new faces) against 0 to 7.
    Then the floor's whole backdrop another color for up to a second (27 to 44% of the picture), 2 dives of 36,
    near the start: a coarse level drawn as a near cut, the drone over its bar, went to nothing (its near cut ruled
    too bent, its build let go the moment it was drawn without one) till its build landed, 79 to 106 frames on.
    Too bent by the wrong model: a near cut is drawn by its own (`sub_ground::local()`, the surface at the foot to
    its second order), but was judged by the face's shared one, a fit best over the reach of the level a step finer
    drawn as supertiles, its stray scaled only by how far the foot had gone from where it was fitted. Mended: each
    cut judged by its own model, measured as it's cut (`sub_ground::local_stray()`) and kept with it; a level left
    unbuilt only while it strays under half what's allowed (`sub_patches::SPARE`, as the cells floor's patches keep
    their builds, PATCH_ROOM); one drawn so last frame kept so up to twice it (`HOLD`). 12 dives each: drops of a
    drawn level to nothing for 16 to 106 frames, 2 or 3 a dive, now none. The one-frame drops left (21 to 41 a dive
    on the smooth Penrose monkey, 14 December) were cuts kept while they served: a cut's stray is of the box it was
    cut for, what's allowed of the sight now, less every frame of a dive, so a kept cut came to twice it in some six
    frames and its level was ruled too bent and drawn by nothing for a frame (all the near levels together: their
    boxes are the same map units). Mended: a cut serves only while it strays within HOLD of what's allowed, and is
    cut again past it: 0 to 4 a dive (fresh cuts too bent, their levels to their builds). And each face of a level
    is measured before it's cut, the level's other faces neither measured nor cut once one is too bent: every face
    had been cut first, and the dive's start on the Penrose monkey (a few coarse levels of 25 faces each ruled too
    bent frame after frame) ran 29 to 35 ms a frame where it had been 18 to 21; now 19 to 21.
    Then the floor's backdrop another color for 5 to 20 frames, 8 to 17% of the picture, in 2 or 3 of 8 slow dives
    on the Penrose monkey, always at its 24th loop: the point below's exact place (`below_seen()`) was asked of the
    smooth chart with what it needed taken as no answer, so it had none till something else had asked the same, at
    that loop, and every near cut on the face below moved 5,000 to 11,000 of the drone's heights in a frame, from
    the model's place to the point's (the coarse level's bar under the drone, or its gap). Mended: what it needs is
    given and the tick made again, as for the rest of its questions (`SubPatches::tick()`). 8 dives: 7 with nothing
    over 0.7% of the picture, one with a one-frame flash of 6% at its 124th loop (left). Its cost, in the headset:
    where a dive first reached 2^36 cells across a face, the chart's trees made on the frame's thread, one frame of
    97 to 126 ms (the Penrose monkey's replays, headset battery 24). Then the point below's place worked out from
    the search's own lattice point and offset alone (`below_seen()`): `centers()` had worked out the world's exact
    anchor and the points across every side of the face too, and thrown them away. The same answer in every frame
    the old one had one (1,371 of a dive), and in the 210 it hadn't. But not the hitch's cause: headset battery 25
    has the same frame at n 36 (19.6 frames a second that second). Next suspect: with the exact place there from the
    start, the face's fit anchored again at it (`fitted()`, the chart's points at a new place on the frame's thread).
    Left: one change of 11% in 3 build-only dives (`--built-floor`: the floor color to a coarse level's red as the
    coarsest level was let go), a core's color under the drone to the floor's on `plane_2x2_triangles` (8% at its 40th
    loop, battery 26; a tile is drawn outlined within its outlines' reach of the drone and as its core further: a
    look to settle with the user if that's it); 2 changes of 31 and 32% in 24 dives: one at the start the light
    going 0.07 to 0.29 and back 25 frames on, one at a loop 23 s in (light 0.56).
  - The start pop on the smooth maps (16 to 48% of the picture in a frame, 2 to 3 s into a dive): not the first
    levels' landing but the map's own surface going stale. Near the start its whole body is in reach, every face cut
    to its cells (the smooth Darb torus's 1,980 faces, 60,000 to 77,000 cells: 0.4 to 1 s a build, all of it the
    chart's points, none of it waiting on the supplier; deeper, 30 to 70 faces, 2 to 20 ms), and in a dive of 3
    heights a second it landed some loops late, its cells sized for a drone that much higher: in a hollow they stood
    above the drone, the sky showed through the floor, more each frame (the picture 8% light to 37%), till the next
    build landed and it went dark in a frame. Mended (Godot's alone: Blender's own surface isn't built this way):
    a second surface near the drone (`NEAR_SURFACE`, 64 heights each way), built again at every loop on a thread of
    its own and drawn in front of the whole one. After the first 3 s of the dive, the most in a frame: the smooth
    Darb torus 2.4 to 2.6% (26 to 48% before), the triangle monkey 5 to 11% (17 to 20%), the smooth monkey 3 to
    6%. Tried and dropped: the faces shared among four threads (slower: 0.7 to 1.3 s). Left: the first build at a
    map's load, half a second in (27 to 31% on the smooth Darb torus, the drone still): the sky till it's in.
- A flight followed again isn't the flight: the user's torus and `ico_triangles` flights of 10 December ran 66.6
  and 59.3 frames a second in their own logs and 70 followed again. Their flights of 11 December on that day's
  build: at 72 Hz `ico_triangles` 64.1 (66.7 in its first 100 levels, 50 to 51 diving 100 to 800 down: the places
  above), the torus 65.4; at 90 Hz 45. Their next flights, at 72 Hz with the places mended, say what's left.

### [~] The panel holding the radio's controls, and lens clip pushed far out

The user's smooth knot flight of 12 December: at 108 s the map was let go (auto scale off) and the clip went from
0.8-40,000 to 460,000-23 billion units in 5 s, the drone's scale unchanged; the floor drew every level from the drone's
size to the sight, 36 of them, 57 million triangles a frame, 7.5 frames a second till the flight was ended. Two
causes, mended (12 December evening):
- The panel, while it has the radio, kept its raw sticks and read them anew each frame by the settings being changed,
  and a feature control held as it opened (lens clip) went on (the user: "i dont want the changed controls to apply
  until you exit the ui"). Now `Drone::hold_controls()`: the flight sticks' commands as they were, by the settings
  then, every feature control at rest, given back as the panel lets the radio go (fly.gd; each host's
  hold_controls(); `crates/flight/tests/hold_controls.rs`). Waits on the user's flight to confirm.
- The floor and the frames went by the drone's height with the clip start far beyond it: now by the nearest the view
  draws (tick::Settings::near, the host's `nearest`, the frames' `h`): the knot flight followed again on the Mac, 7.5
  to some 40 frames a second there, 57 to 5 million triangles (what's left: step 4b of A1).
The three maps the user flew that evening before the knot (the strapwork torus, the smooth Darb torus, the smooth
monkey) logged nothing: an axis not reported yet reads NaN, and fly.gd's touched() kept those NaNs as the sticks'
rest, so no move of them counted till the radio was found again (20:47:33; the knot's log began 4 s later). Now an
axis reporting since counts as moved.
The same flight logged that night (the smooth monkey, 22:41: lens clip shrunk to 4e-5 drone meters, the drone
grown some 10^5 times its height, flown at the floor): 268 s in, the drone stood still while its scale went from 10^5
to 10^42 in 1.5 s, then not a number, and nothing was drawn for the flight's last 30 s. The core measured a step
where it ended, and stop at surface then took the drone back (a sideways step across a fold of the surface, which
the approach share doesn't hold): auto scale grew the drone by how far the step's end was, the next step was longer
by as much, and so on, the drone held in place. Mended (12 December night): measured again from where it stopped
(the add-on's own flight did it in that order), and a step that leaves the numbers' range undone
(`crates/core/tests/features.rs`: the fold, the broken measure). A pilot's moment can be flown on from now:
fly.gd's `--replay-fly`, `tests/replay_fly.gd`. Left: their glitches before it (the world 384 to 386 and back each
tenth of a second at 266 to 268 s): the headset's coarse depth with the clip start that small, or the drone 10^5
times its height flying 0.4 of its meters a step over a curved surface; the next logged flight says.

### [ ] A test drone not shrinking as it dives (2 of 49 runs)

Seen 12 December in `tools/mac_battery.sh` (`plane_penrose_frames`' floor dive, `torus_penrose_frames`' faster
dive): from the first frame the drone's scale never followed its height, only doubled at each loop (0.8, 1.6, 3.2,
6.4), so the sight grew with it, the floor's plain level stood still while its finest went on (all of 0 to 613
drawn as supertiles, two billion triangles) and the Mac's GPU timed out. Not in 10 runs of the same tests since,
nor in the batteries before (some 100 runs); no window brought forward, no link. What it looks like: the map not
selected (auto scale measures to it) or auto scale off at the start, a race. The stats line says both now
("selected true, auto scale on"), so the next run it happens in explains itself.

### [ ] The Penrose plane's floor changing in the slow floor dive

`plane_penrose_frames`, `--autopilot=50 --dive=3 --only=floor`: 3 changes of over 1% of the picture, the most 9%,
when it was built (11 December). With option B (12 December, battery 18): 4, two at loops (2.3% and 2.0%), and two
just over 1% (1.14% and 1.00%) that are the finest level's speckle in the test's small still view and one coarse
bar's outlines switching off as the drone comes within their reach (by design, as builds do). Nothing to mend unless
the outlines' switch is to go (the user's call: shader outlines were offered on 11 December).

### [ ] A rare 0.3 s stall in `monkey_smooth`'s dive

A 0.3 to 0.4 s stall in `monkey_smooth`'s autopilot dive, some 21 to 25 s in: 2 of 18 runs on 10 December
morning, none in the 12 since that evening's fixes (the longest frame after the start 19 to 33 ms; each run's
flight log kept by second). Most likely the frames' lead, a walk of 100 to 460 ms in the tick on a far start,
which went to the builder's thread that day. Seen again, the flight's log says where the frame's time went.

### [ ] 72 frames a second in the headset on every map

72 frames a second in the headset on every map (the user's goal, 10 December: "60 on Mac, 72 on Quest for
everything"). Their two long flights of that evening, from their logs: `torus_strapwork` 11 minutes, a third of
its seconds under 65 frames a second (the least 44); `ico_triangles` 18 minutes, over half under 65 (the least 21).
No hitches (the longest frames 28 and 138 ms): the GPU. A second holds 72 where its frames' GPU time is 11 to 12
ms, 60 to 68 at 14, 45 to 60 at 17 to 19, and the pieces drawn are the same in every band (10,000 to 10,900): it
is what fills the view, not how many pieces. (The "app's work" of 40 to 55 ms in the headset's logs is the wait
for the compositor's next frame, not the CPU.)
Measured that night (`tests/xr_gpu.gd` at a moment of the user's own flight, `--replay-from`, `--replay-hold`;
`tools/gpu_segments.py`): at the 572nd second of the `ico_triangles` flight the lit materials took the GPU 23.9 ms
a frame (32 frames a second) and Blender's look, unshaded, 12.1 (63): Godot's lighting was half the frame. And the
app had never asked the headset for a performance level: it flew with the GPU at 456 MHz of its 640 and the CPU
under its top; it asks for the sustained high one now (`xr.gd` perform()). With both, `xr_yoyo.gd`: the smooth
knot's mean 55 to 67 frames a second (its least 37 to 48), the smooth monkey's 45 to 63 (22 to 36), the smooth Darb
torus's 67 to 70 (56 to 67, no second under 65). Left at that heavy moment, of 12.1 ms: the floor 2.6, the frames
3.2, the fog in the materials 1.3; foveation changes little now; the 3D scale costs (an upscale pass).
What's left is the triangles (11 December, the dive-and-climb test's log, which now says each second's most
triangles and draw calls): the headset's low seconds on the knot and the monkey, 36 to 56 frames a second, are
those with 2.5 to 2.8 million triangles in view, and its later rounds, which held 72, look at less (0.1 to 1.8
million: the test drifts off the body; "the first pass" was not the cause). Of the monkey's 2.45 million under
the headset's settings (`tests/draw_counts.gd`): the floor and the plain surface 0.96, the two levels of frames
kept whole 0.63, the other frames 1.03 (0.43 more without Plainer Far Arches). The view's culling by finer
chunks saves 3 to 5% (5 x 5 and 7 x 7 for 3 x 3, at two and three times the draw calls): not worth it. So
section 3's plan ("Only what's seen drawn"), in the order it has there.

### [ ] The frames behind a fast dive in the headset

The frames behind a fast dive in the headset (the user's flights of 10 December, from their logs: two to nine
levels a second down a smooth map): a level's build takes 1 to 4 s of the headset's CPU (the longest 3.9 s on the
smooth Darb torus), four under way at once, so the frames round the drone are those of some levels back. The hitches
of those flights are mended (the frames' lead found on the builder's thread, the chart asked ahead of the drone, a
far start searched not walked: 27 frames a second and 150 ms frames at a map's top, now 56 and 66); the builds' own
time is not. `tests/xr_yoyo.gd` flies it. Where the time goes (the user's flight followed again on the Mac, each
build over 0.3 s logged, "SLOW BUILD": 45 of them in 75 s, 0.3 to 2 s each on an M1 for 900 to 3,400 pieces, none
asking the chart again): in the slowest, `Levels::tiles()`, the level's tiles cut from the finest kept level over
the window with the levels between (0.9 to 1.7 s of a 0.9 to 2 s build; a cut another build is making is waited
for, the floor's builds cut the same levels), then `lay()`'s `near::pieces_near()` and `distinct()` (20 to 620 ms,
up to 0.2 ms a piece). Since (10 December, late): the host builds a dive's levels before they're wanted, as the
add-on does (its early levels, which the host had never had), led by how long a build takes to land, and its
builder takes the level the drone will be at first where it took the coarsest: the user's Darb flight followed
again on the Mac, the frames' finest level behind the drone 6 to 11 of 72 s where it was 19 to 20
(`flight_report.py`'s "the frames ... behind"). In the headset, the same flight followed: behind 15 of 72 s
where it was 25. Then (11 December) a frames build no longer waits for the floor's cut of its level
(`Levels::tiles_apart()`: it had stood idle a third of its time): flown six times in turn on the Mac, the frames'
finest level behind 14 to 19 of 75 s waiting and 7 to 8 cutting their own, the floor no further behind. A second
builder thread changed nothing (`--builders=2`). Then the chart's own work in a build (`Smooth::point()`,
`evaluate()`: most of what was left): a point of an irregular face walked down its face's tree to the first
regular piece, taking the trees' lock some ten times, six threads at it; each thread now keeps the last leaves its
walks ended on, and a point inside one is on it with no walk (the same leaf, the same numbers). The user's Darb
flight followed again on the Mac: builds over 0.3 s, 35 to 45 in 75 s and up to 2 s before, 12 to 14 and up to
0.8 s; the frames' finest level behind 1.6 and 2.4 of 75 s (7 to 8 before, 19 to 20 on 9 December), the floor
behind 1 s for 3 to 5. In the headset (13 December, the headset hot and unboosted most of each ride): that flight's
frames' finest level behind 3.6 of 76 s (25 at first, 15 with the early builds), 0.06 levels on average and 2 at
most, the floor 1 s; the user's Darb flight of 12 December 4.1 of 219 s (3.6 in its own log), the floor 0.
The headset's battery of 13 December afternoon (unthrottled: the fast dives at 65 to 72 frames a second, 37 to 56
the night before): every map passes, but the 32 heights a second dive's frames behind 14.1 of 30 s on
`torus_strapwork` and 10.8 on `ico_triangles` (4.4 and 3.0 the night before), their finest level 0.7 to 0.9 levels
behind on average, 2 at most. Not a change of theirs: the autopilot's dive goes as fast as the frame rate lets it
(no more than 0.35 heights a frame), and the unthrottled headset dove some 25% deeper in the 30 s.
On 14 December, two things found. (1) A flight followed (a replay, the spectator) forgot the drone's motion at
every state of a fast dive: a state more than DRONE_HEIGHT of the drone's meters from the last is a jump, and in the
user's torus flight of 11 December (75 loops a second) each state was some 8 levels down, the drone 250 times
smaller: so the frames followed had no dive to build ahead of (the dive's rate 0 in 142 of the frames behind), and
built the coarse levels again before the fine ones. Mended (`follow_state()`, the surface maps' and the Earth's: the
bigger of the two states' meters); followed again, the frames' finest level at most 1 behind, 0.08 on average (7 to
19 and 0.12 to 0.65 before). (2) In the headset, live, the battery's faster dive (some 70 levels a second, a level a
frame) had its two finest levels unbuilt through its whole fastest stretch, the same with a second builder thread
(11.4 and 11.8 s of 30). Tried: a dive's early levels aimed two ticks further than a build's time on (1.5 times its
mean), since a build is drawn at the first tick after it's done: worse, 15.2 to 16.2 s of 30 behind (0.96 to 0.99
levels on average) in three rides. Taken out. Then the headset's own log of the dive: a build there is under a
millisecond of the builder's, and lands at the next tick, 12 to 19 ms after it's asked, a level a tick at 65 levels a
second; the levels built early were the two soonest of those wanted 0.4 s on, 26 levels on, so the five between were
each asked only once wanted, and stood a tick late. Mended: the early levels are chosen from every level between the
finest wanted now and the finest wanted then, aimed at when a build lands from its ask (`Motion::wait()`), not the
build's time alone. Three rides: 0.2 to 0.6 s of 30 behind, 0.02 to 0.04 levels on average (11.6 the same day
without). Headset battery 25, the 32 heights a second dive's frames behind: the strapwork torus 12.1 s to 0.6,
`ico_triangles` 8.2 to 0.5, the Darb torus's frames 4.5 to 0.1, the Darb sphere 4.0 to 0.2; but the smooth Darb torus
4.7 to 6.6 (16 heights a second 3.8 to 5.1) and the Penrose monkey's 16 heights a second 1.3 to 2.5. Next: those
maps' builds are slow and queue, and the ask-to-landing wait counts the queue, so their early levels are aimed too far
on: a build's time and a tick instead. The add-on's `parts.py` changed the same way (its early levels the soonest
between), not yet flown in Blender: uncommitted there.

### [ ] The spectator view tried in the user's VJ software

The spectator view tried in Resolume or VDMX (the user's): spectator mode's picture goes out over Syphon
(`ErSyphon`, only while an app reads): pick Eternal Tide as a source, look at its colors and orientation, a
steady 60, the delay beside the music. Left after it: the Syphon framework signed for a distributed app.

### [~] A fast drone no longer flying through auto scale's target

A fast drone no longer flies through what auto scale measures to (the user's, 5 December; the gamepad's 100
newtons made it reachable): a step carries it at most half the way there (the core's `approach_share()`; an
ordinary flight the same to the bit), and a surface map's world keeps up with a dive that fast.
`tests/fast_approach.gd`: none through on the torus, the scenes or a sphere at 30 to 1000 newtons. Left, the
user's to say: the Earth at 20 frames a second and 1000 newtons, grown up to a slope, still slides under it
(closing it would cap skimming along a surface at 50 clearances a second); the add-on's own flight has the
same hold since add-on 4b6b172 (a recorded input, so replays stay exact).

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
