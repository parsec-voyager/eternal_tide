# Eternal Tide: the to-do list

One list for the add-on (`eternal_tide_blender`) and the engine and Godot host (`eternal_tide`), in priority order:
the top is worked on first. Nothing is parked, only lower down. The order follows what would be noticed most when
flying, and changes as interests do. Kept current as items move.

Last updated: 2026-12-19.

Marks: `[~]` under way, `[ ]` not started. A finished item is deleted (the user's rule, 6 December 2026: git's
history has what was done).

Every item is a heading, so the list's outline is its index: on GitHub the Outline button at the top of the file
opens it as a side panel that stays while scrolling (VS Code's Outline view shows the same).

## 1. Land what's in flight

Before A1, the user's: everything here mended or decided. Each item says where it stands and what's left; how it
got there is in the commits.

### [ ] The code reviews of 17 and 18 December: their findings (read-only reviewers; each to check before fixing)

Not reached, to review still: the engine's
`fractal.rs` in part; the bodies
of the tests no list runs; the Python tools' logic (`png_diff`, `gpu_segments`, `earth_rim`, `record_*`).

The second round, 18 December (one reviewer, read-only: the regress list's tests in full, the runners, `TODO.md`,
`README.md`, `spec/maps-and-hosts.md`), each to check before fixing.
Tests that can't fail at what they test:
- `xr_earth --near` (the quest list) has no failure but "not the Earth" (on the made-up tiles since 19 December:
  no request to Google at a quest regress); `xr_stereo` only reaches DONE (its picture is for `tools/stereo_pairs.gd`, which no runner
  calls), and its `level_shader()` now takes the depth-only shader.
- `xr_hud_stub` expects 0 redraws "at once" (a frame over 0.1 s
  fails it);
  `sphere_modes`, `sphere_tiles_check`, `sphere_frames_flight` near their time limits.
The tests no list runs, the reviewer's sorting: as verdict tests, to make: `xr_clip`, `xr_panel`; by hand, kept:
`dive_cost`, `earth_view` (billed), `hud_pictures` (the screen's HUD alone, to the byte: before and after a change of
its drawing), `inside_view` (the user's standard test), `mandelbrot_dive`, `mandelbrot_modes`,
`piece_sizes`, `spectator_cost`, `replay_fly`, `shots`, `xr_axes`, `xr_bind`, `xr_depth`, `xr_floor`,
`xr_input_mode`, `xr_specks` (the headset's left Y runs it), `xr_turn` (a frame's stretches at a held depth),
`xr_whole`.

Bugs, the core's flight features (the review of 19 December; its other findings mended that day, with tests):
- Bounded lens clip measures along auto scale's Split Axes (`features.rs`, `lens_clip()`), the add-on to the whole
  way (`flight.py`'s `lens_clip`): the spec has the core's. Which is meant?
- A map exported with the camera's sensor fit VERTICAL gets its field of view from the sensor's width
  (`scene.rs`, `field_of_view()`; the exporter writes only `sensor_width`). All 37 maps are AUTO.

Bugs, the scripts:
- Fixed 18 December, to check in the headset at the next unlock (Mac: `bindings_check.gd`, the regress tests): Head
  Moves Drone with a gamepad flying (`f66339b`: lean with a gamepad on, the drone moves), the Quest's orbit switch
  with the panel open (`426afc4`: click the right stick in the panel, orbit stays as it was), a gamepad's stale
  taps (`99ac199`): the user's hands on a gamepad and the controllers. (Seen in the headset 19 December: the auto
  resolution a step of 5% a second while the launch's frames are slow, 0.50 to 0.40, and back at 0.50 eight seconds
  on, 72 fps: the icosahedron Sierpinski sphere.)

Bugs, the sphere, planet and the other map classes (the first five re-read by the reviewer, the rest as reported):
- A planet's decoded tile with no free slot is dropped and decoded again (`planet.rs:320`). No view gets there:
  the planet test's 24 views want 6 to 42 tiles at once of the atlas's 324 (18 December). Left as it is.
- A Mandelbrot resolution under 20% is drawn at 20% (`mandelbrot.rs:1448` against `low_pass.rs:26`), as the add-on
  draws it (`auto_resolution.py:86`): the panel's slider starts at 5% (`ui_layout.json`). The slider from 20%, or
  the floor lower for a set resolution: THE USER'S to say.

Each frame's work that needn't be, the headset first (to measure before and after):
- The HUD's own costs are done (18 and 19 December: the headset's pictures and marks no longer drawn every frame,
  its text wrapped once, 9 ms a drawing; the screen's HUD in layers, 1.05 to 0.35 ms a frame). Left, small and not
  measured: the headset's HUD still puts its shapes and texts together and hashes them every frame to find them
  unchanged (`xr.gd`, `redraw_screen()`); Engine Stats' text is put together every frame it's shown though drawn
  ten times a second (`main.gd`, the readout); `Pads.connected()` some ten times a frame; the bindings' setting
  names built every frame (`bindings.gd`, `bound()` and `effects()`); `ui.app()` two dictionaries a call.
- The plain surfaces' 8 uniforms written every frame (`plain.rs:142`); a supertile level's two materials written
  every frame and the clipped one made though never used (`sub_patches.rs:983`); a rung's faces cloned a level a
  frame (`:979`); the rows texture through three copies (`:1183`); a clipped patch's two uniforms and a Vec
  (`patches.rs:519`); a level's material fetched from its node every frame (`lib.rs:1178`); the stats' note
  formatted every tick (`lib.rs:956`); some ten small Vecs and maps a tick.
- The giants' levels walked three times a tick, 2,000 and more deep down (`frames/giants.rs`); crossing the
  surface sets every chunk's mesh, which reads its instances back (`frames.rs:670`).

- A sphere map: a planet's whole update every frame, changed or not (`planet.rs:300-352`: some 5 hash operations a
  tile in view, both workers woken to an empty queue); the world's text formatted 3 to 5 times a frame
  (`sphere.rs:710`, `:738`, `:806`, `:882`); `follow_frames()` a frame for an offset of zero (`:735`); 9 to 11
  shader parameters a frame, the 4.6 KB rows among them unchanged (`:912-974`); the plan remade at a 0.6% change
  of height, not PLAN_MOVE's 5% (`:803`), perhaps; every auto resolution step one frame at full resolution
  (`sphere/passes.rs:206`).
- The Earth: each arriving tile copied whole twice on the frame's thread (`earth.rs:579`, `:537`: some 1.4 MB);
  `set_air()` twice a frame in the headset, six globals and three Vecs each (`:704`).
- The fractal and the scene maps: a nearest-point search every frame for a horizon that may be off
  (`fractal.rs:1289`, `scene.rs:755`); a selection's BVH rebuilt on the frame's thread at every change, Select
  Nearest's every 0.1 s (`scene.rs:564`). The Mandelbrot: some 20 shader writes a frame, 12 unchanged (`:1243`).

Left from the levels' depth pushes (the stencil orders them now), each a look to compare first:
- The built bars are still cut shorter on a bent face to stand within the push's room, and rebuilt as the drone
  sinks (`bars.rs`'s `push_room`, `cell_floor.rs:420`'s holds). Looked at 18 December: nothing to gain in the
  picture, no built level is drawn in the slow dives (`monkey_smooth`, `knot_smooth`: 0 built of 39 levels all
  through; the build-free floor draws them all). Only the workers' time on builds kept as a way back.
- `PATCH_FLAT` (a level drawn without a build while it strays under 0.05% of the reach) was sized to the push's
  step: looser, fewer levels wait on builds, so fewer pops where builds land late.
- A substitution floor's near cuts held to the point below (`sub_patches.rs:1217-1236`, a `BelowAt` a cut a tick,
  the engine's three roots kept): for a tilt of 0.1% of the height that can't come out in front now.
- `PATCH_PIECE` 4096 may go higher (it cuts only the 16 cells by a patch's point since 18 December: little left
  to gain). The substitution floor's `PIECE` sizes a supertile's parts by the height alone, as the patches' did:
  flat between their corners, they could be under a bent surface in a dive's first loops too (`sub_patches.rs:978`;
  not seen: the Penrose monkey's 5% jump at loop 19 is built levels landing). The levels' shader still has the plain surface's `push` (`lib.rs:161`);
  `sub_patches.rs:725-746` works out `room` and `tight` and drops them.

Tests and comments:
- `fog_match.gd` on `darb_torus_smooth_frames`: 28 pixels in 8 views show through the fog, the worst 206 off the
  sky (4 of them at the map's own fog; 207 a view allowed, so it passes): whose they are (a frame's edge, or the
  surface's depth pass's color where its lit pass lost the depth test) not looked at; `--out=` saves the pictures.
- `sphere_modes.gd` failed once in four runs of 17 and 18 December: `sphere_ico` at 2^20, 1280x720, the full
  picture after the lower resolution passes 897,257 pixels off the one before them (by up to 237 of 255), 0 in
  every other case and run. A plan remade or a tile landing between the two pictures? (`sphere.rs:803`'s plan
  remade at 0.6% of a height is the review's.) Not seen again on 19 December: that case alone 12 times, and the
  whole test in the day's regress.
- A scene map's mesh its map file doesn't name keeps its glTF material, unfogged (`scene.rs:497`). No map has
  one: the four scene maps' models and files name the same meshes, as the exporter writes them (18 December).
  Left as it is.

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
- A coarse level's patch handed to its near cut: the jumps of 4 to 10% of the picture at loops 17 to 26 (the smooth
  monkey's and knot's slow dives, one in four) were not the patch's reach past its cut's box (the box clip built
  18 December, on the user's go for "the coarse patch edges": the dives the same, taken out again; no look change
  made). A patch's parts were flat between their corners and thousands of heights long, their middles under the
  surface while it's still bent: mended (`patches.rs`, PATCH_PIECE's note), 0 jumps over 2% in 16 dives. Left: a
  patch's cells past the two by its point have parts halved once at most (PATCH_FAR_MOST: the triangles), so on a
  surface bent more than that their bars can still be under it (not seen in a test: far off, at loops 20 to 23).
- A built level shown where it was last placed, for a frame, when its level goes from a patch back to its build
  (seen 18 December with a rule, not kept, that left a patch too bent to its build: level 10 drawn 14 levels' size
  out for a frame, 2 to 3% of the picture). No rule sends a level that way in a dive now; a climb might.
- The uploads of a map drawn by patches: the user's Inferno torus flight of 18 December, replayed, hands the
  renderer 290 MB of built levels in its first 30 s on the Mac (131 builds, 2 to 3 MB each; counted by level, 19
  December). Four fifths are the three coarsest levels (0 to 2, too bent at their cells' size for a patch), all
  drawn, each made again 1.3 to 2.2 times a second while the drone is within the first ten levels, as its height
  changes (a build's parts are cut by it); none at depth (n 16 to 19: 0 built). The other fifth (levels 3 and 4,
  37 builds, 60 MB) is never drawn: a level a patch draws without room to spare (`PATCH_ROOM`) keeps a build
  asked, for the tick the patch no longer fits, and each is made again as the drone moves. Uploading it only when
  it's to be written would leave the level undrawn for the upload's ticks; not done (0.3 to 1 ms of a tick a
  build, 2 a second). Fewer builds of the coarse levels is "Pops where builds land late"'s.
- A patch's meshes are many: 99 made in 16 s of that flight (a mesh for every radius, the two splits and the sides
  kept), some 100 MB. Kept to 32 MB since (`meshes.rs`, the ones longest unused let go: the GPU's memory for
  buffers grew a block at a time with them, 17 ms of a tick in the headset at the third). Fewer would do: a radius
  rounded up to a few sizes draws the same picture with the cells past the sight thrown away.
- The renderer's staging for uploads is 16 MB a worker (`mesh_data.rs`, `STAGING`: up to a processor's count of
  workers, though only those the renderer has made, about five on the Mac). Smaller if the headset's memory is
  short: a frame's uploads are held to it either way.

### [~] Build-free floor: substitution maps (option B)

A substitution map's (Penrose, Darb-i Imam) levels drawn with no builds (12 December, the user's go:
`crates/engine/src/sub_ground.rs`, `crates/godot/src/sub_patches.rs`): each level its rule's supertiles (meshes made
once) placed at the tiles j levels up near the foot (rungs), a level whose tiles are bigger than the sight cut near
the foot, curved faces placed by the shader from each face's tangents and curve (a flat chart's exactly, a smooth
chart's fitted where the floor is, `fitted()`), a node a level and mesh with each face's place a row of a texture.
The Mac's fast dives clean on every substitution map; in the headset the smooth Darb torus's fast dive passes. The
near cuts' rules: one rule for both floors, written at the top of `sub_patches.rs`. Godot's alone: Blender's floor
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
The user's Darb torus flight of 15 December (smooth, frames; 64 frames a second, the least 27, the longest 146 ms):
its slow seconds the floor's rung cuts, 30 to 40 a second at 5 to 10 ms each on the main thread (the ground 23 to 49
ms of a tick), climbing to the top (n 5 to 1) and diving through n 18 to 20; the near cuts' "new" count there (5,000
a second) is attempts, most of them levels ruled too bent to cut near, some 2 ms a second in all.
Where a rung cut's time goes (measured 15 December, the user's climb replayed on the Mac, timed in place): all
of it in cut_levels' keep_near, placing every child of the parent's tiles near the foot exactly on the smooth chart
(map_points, ~1.5 us a tile here, several times that in the headset): a level-1 cut placed 7,500 tiles to keep 330,
a level-2 15,000 to keep 70 (rung_of and the rest under 0.3 ms). Recut because the window outgrew the cut climbing
(coarse levels, 1.3 to 1.6 times a loop) or the foot moved (fine ones); 65 of 96 just after a loop. Tried and not
it: the parent trimmed at 1.5 times the reach instead of overbuilt's 4 (no change: the reach is the window plus
4 parent pads, the candidates are the few parents under the foot, up to 211 children each); a wider RUNG_SLACK
(with a window growing exponentially and the cost going as its area, 1.5 is near the cheapest, ~1.65). The way: a
cheap test of each child before it's placed exactly, as the deep worlds' branch has (the foot in each face's ideal
units, centers()), made sound for shallow worlds' big curved faces (a bound on the chart's bend over the face, so
nothing near the foot across a fold is dropped), the kept tiles the same as now (engine tests, pictures held).
Then (same evening): the parent rung is already narrower than cut_levels' reach (its window 1.7e7 against a reach of
2.5e7 for level 2), so the candidates are every child of its ~72 tiles (~83 each), ~1% kept; a bound sound on every
face is no use here: the faces near the foot stretch a level unit from 0.175 to 33 map units per unit (sigma, sigma_hi),
so the parent cut by its faces' sigma_hi reached ~20 times further than PAD_STRETCH's rule of thumb (4 parent pads
at the stretch under the drone). Checked: cut both ways, the kept tiles the same 163 of 163 (the trim never fired).
What's left to try: each parent tile's own stretch where it is (the chart's derivatives at its place, a few dozen a
cut), its children kept only if its place less its pads at that stretch is within the window, with a margin for the
stretch changing across a tile; checked by cutting both ways over the user's flights (the same tiles every cut).
Then (20:45): the expensive cuts are level 1's from the whole of level 0 (~250 parents, all of level 1's ~28,000
tiles placed to keep ~300, 7 to 18 ms on the Mac, 5 to 7 a second climbing near the top); the mid levels' are under
a millisecond. A parent trim by each tile's radius widened by its pad and a child (keep_near()'s own test, sigma_hi)
kept every cut the same (331 of 331) and cut the mid levels' parents 2 to 3 times, but none of level 0's (sigma_hi
up to 33): no gain in all, reverted. Smooth charts' points without an allocation each (af0886e) took ~13% off.
The way now: level 1's places (any level's) kept for the world they're placed in and carried across loops by the
loop's offset and scale (a level's tiles are the same tiles after a loop: Kept::rebased()), so a recut climbing
places only tiles not placed before; or a local stretch for each parent (its chart's derivatives) in the trim.
Design (21:10): level 0 is whole, so level 1's candidates (all its ~28,000 tiles) are the same tiles every cut;
Kept::rebased() keeps a level's tiles (Arc-shared, same_tiles()) across a loop, its places moved by the loop's offset
and scale. Keep, per world and rebased across loops, level d's full candidate set with each tile's map place (a
Kept that carries places: take() keeps them in order, rebased() moves them, set_tiles() drops them, keep_near()'s
shallow branch fills them and uses them when there): a recut is then a distance test over stored places. Held in
SubPatches beside the rungs (keyed by d, valid while the parent is the same tiles).
But (21:15): climbing near the top rung 0 is cut again too, from the faces, every loop: level 1's parent is never
the same tiles across those recuts, so a cache keyed on the parent misses just there. What would hold: a Kept that
carries its tiles' map places (set by keep_near()'s shallow branch, kept by take() and clone, moved by rebased(),
used by keep_near() in place of map_points when there), so trimming a big level costs no placing, and the coarsest
rungs (whole levels at the top) cut whole once and held across loops: then level 1's cuts are a trim of a placed
whole. A redesign of the rungs (how whole rungs weigh on placing supertiles, 10.6% of the main thread): a session.
The plan (21:40), rungs kept to their windows (a rung's tiles are what its supertiles draw: a whole rung draws them
all): where rung d-1 holds all of its level (at the top, rung 0 is level 0's ~270 tiles), its children are all of
level d, the same tiles in every world. SubPatches holds that whole child level once placed: the Kept of all of
them, each tile's map place, the world and levels they're placed in. A cut of level d with a whole parent filters it
(Kept::rebased() to today's world, the places moved by placed_in()'s offset and scale) by the window, keep_near()'s
own test, with no placing. Engine: keep::keep_near_placing() (the shallow branch's places given or handed back, per
tile, NaN for those it didn't place), Kept::keep_near_placing(); sub_ground::cut_rung() takes the whole child
level and its places when it has them. Checked by cutting both ways over the user's climb (the same rows and window
every cut), then the main thread's rung ms on the replay and in the headset.
Done (23:10, b7fed0c), keyed better than planned: rung 0 isn't all of level 0 (270 of its 1,980 tiles) but the same
270 every loop, so the children are kept by the parent's tiles as they are in any world (Kept::identity()): level
1's cuts there 25 of 31 from the same tiles, 1.8 ms on the Mac against 7.8; the replay's rung cuts 390 to 257 ms
climbing, 777 to 331 diving; checked both ways, the same tiles and window 188 of 188. Left: the misses (a new parent
set, 6 of 31 at level 1, and most of the finer levels'), the hit's own 1.8 ms (rebasing 29,000 tiles, moving their
places, keep_near's side offsets), and the headset's figures (the night's battery).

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
  its level dropped (0 to 4 times a dive) with no build ready. Not seen in 20 dives since the near cuts' storm mend
  (15 December): every change over 2% since at loops 19 to 28, the outline switch's (below). Repeated again (14 December evening): 6 of 8 clean, 2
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
- The smooth Darb torus (17 December, the suite's floor dives): a coarse level's strap under the drone fills the view
  (as drawn, half the dives some loops, battery 31 on), and once in some 20 dives it went and came back in a frame
  (red to the floor's dark and back two loops on, 43% of the picture): a coarse level let go and taken back while it
  filled the view. Supertiles and near cuts now hand over with a margin (PATCH_BACK): see if it's still there.

### [ ] A rare 0.3 s stall in `monkey_smooth`'s dive

A 0.3 to 0.4 s stall in `monkey_smooth`'s autopilot dive, some 21 to 25 s in: 2 of 18 runs on 10 December
morning, none in the 12 since that evening's fixes (the longest frame after the start 19 to 33 ms; each run's
flight log kept by second). Most likely the frames' lead, a walk of 100 to 460 ms in the tick on a far start,
which went to the builder's thread that day. Seen again, the flight's log says where the frame's time went.

### [ ] 72 frames a second in the headset on every map

A 15-minute soak after a battery is a hot headset's (18 December: `darb_torus_smooth_frames`, 50 degrees, its
system holding the app to half rate 489 of 1,185 s, the display flipping 72 to 90 Hz and back every 15 s: 210
frames over 60 ms after the first round, 186 in the suite of 17 December, the longest 147 ms both; `tools/soak.sh`
said PASS with no yoyo verdict both times, and now judges its rounds). Nothing held grew. To tell the app's long
frames from the heat's: the soak first in a suite, the headset cool.
The first soak on a cool headset (19 December, 38 degrees at its start, 135 rounds): SOAK FAIL by its rounds, 46
frames over 60 ms after the first round, in 22 of its 1,164 seconds, every one a dive's (n 12 to 16) and every one
the substitution floor's rung cuts in the map's tick (`ground`, `sub_rungs`: 90 to 357 ms a frame; the rungs'
redesign under "The headset's main thread in fast dives"); 16 s held to half rate by the heat near the end.
Nothing held grew (memory 100 MB, video 392 MB, nodes and objects as they began). The battery's three rounds on
the map pass: a rung cut that long comes about one dive in six.

A1 closed (16 December, the user: their own flights the finish line, not the 16x test dive; the returns small now).
Their six recent flights' busiest 120 s replayed in the headset at 2x: Earth 72.0, the smooth knot 71.8, the
strapwork torus 71.6, ico triangles 71.2, the smooth Darb torus 70.9 (1 second or none under 65 each); the Penrose
monkey 62.3 to 68.6 (18 of 117 under 65) by 72b406b and 5849da8. Their flights of 16 December evening (2b34ad4, the
headset hot from a suite): the strapwork torus 71.2 (12 of 297 under 65), the smooth Darb torus 71.6 (1 of 100), the
smooth monkey 69.1 at 72 Hz (124 of 699 under 65; 203 s at 90 Hz, the thermal guard). Taken up only where the user's
flights show them, in this order:
- The cells floor's levels drawn from the nearest out, as the substitution floor's are (5849da8: the Penrose
  monkey's held slow moment 12.4 to 10.8 ms of GPU): the smooth monkey first, measured held as that was
  (`tests/xr_gpu.gd` at a replayed moment, `--replay-hold`).
- The stencil floor's price at the Penrose monkey's slow seconds (17 December, the user's choice, kept: their other
  flights' frame rates the same): 11.5 ms of GPU a frame against 10.8 with the levels pushed apart in depth, 68
  frames a second against 71 at the held moment, 65.9 against 67.8 over the flight's busiest minute (a level that
  reads and writes the stencil is filled in and refused pixel by pixel, where the GPU's coarse depth test dropped a
  hidden level's parts whole). Not yet tried: the levels' fog worked out at their corners (the fog is 0.6 ms there);
  the surface's depth pass drawn first of the solid things, not last (`surface_node()`'s 127), so frames behind the
  floor are dropped before they're lit.
- The Penrose monkey's GPU at its slow seconds, 13 to 15 ms: its near cuts 1.6 ms; the floor's look (matcap) a
  corner, not a fragment, ~1 ms before 72b406b (changes the shading a little: the user's eye first); Piece Size
  coarser in the headset (the user's call).
- The frames' level nodes moved through the RenderingServer, not as Godot's nodes: moving them each frame is ~2 ms of
  the headset's main thread where a dive is CPU-bound (frozen for a test: the Penrose plane's 16x dive 47 to 52-60
  frames a second; ~270 chunks moved a frame there, 135 on the smooth Darb torus). Godot's separate render thread
  doesn't run on the Quest (Godot 4.7).
Tools: `tests/xr_gpu.gd` (held segments: floor, frames, plain surfaces, supertiles, near cuts hidden),
`ovrgpuprofiler` traces, flight logs' per-second GPU means, `tests/xr_loops.gd --light --probe/--only/--hud-off`
(memory quest-gpu-findings).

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

Long frames that aren't the scripts' (looked into 19 December). The flight log now cuts every frame in four: its
scripts, from them to the drawing (Godot's own work after the nodes: a canvas redrawn, nodes freed), the renderer's
turn, and the wait for the next frame, with each second's longest of each, its longest frame's clock time and the
pipelines compiled (`flight_report.py`; `tests/xr_turn.gd` cuts the renderer's turn about the viewport, by hand).
What the 30 to 57 ms frames were:
- The Engine Stats' text (mended): wrapping its 200 words measured every line again at each word, 9 ms of the frame
  at each drawing, ten a second, and a frame slipped. The tests fly with the stats shown (a new profile's); the
  user's are off. The Darb torus's dive and climb after: every second's longest frame 15 to 19 ms (30 to 37 before).
- The GPU's: where a view takes it over 13.9 ms the renderer's turn waits for it (the turn 23 to 31 ms, the GPU's
  time; at a light view the turn is 2 to 3 ms with the GPU's 11 beside it, the two overlapping: 2 frames in the
  renderer's queue). The triangles monkey's first levels are so, 35 to 45 frames a second at n 1 to 12 with 1.3 to
  1.9 million triangles: the item above's, not a hitch.
- The headset's pacing: a frame whose scripts and renderer's turn are 2 to 4 ms waits 28 ms for its start (the
  compositor counts 2 to 4 stale frames that second, with "early" frames before): seen where the load swings from
  heavy to light in a second, the test's own doing; none in a steady flight (the Darb torus's second run: 0). The
  user's flights of 17 and 18 December: a second at full rate has its longest frame under 20 ms in 95 to 100% of
  seconds.
- The app's first seconds: one wait of 23 to 57 ms at second 3 (the user's Inferno torus flight's 90 ms was there
  too), half a second after the headset's shell ends its own launch transition (its pictures remade, its
  performance levels set: the headset's log). Once a launch, the headset's.
- A pipeline compiled at a draw: 1 at the first patches (n 8) and 1 at ~12 s on the triangles monkey, in seconds
  bound by the GPU anyway; 6 in the first second (the load). Not seen to hold a frame; the log counts them now.
With the user's HUD (the stats off) the Darb torus's dive and climb is 0.5 ms from the scripts to the drawing and
every second's longest frame 14.5 to 16 ms after the launch's; with the stats shown 3 to 4 ms (their 20 lines drawn
again ten times a second). The Mac's HUD (`hud.gd`) was drawn whole every frame, 1.05 ms of the main thread (28
lines and fills, an antialiased line three GPU buffers made there): in layers since 19 December, each drawn again
only when what it shows changes, the velocity marker and the gimbals' dots moved, a horizon circle one striped line,
a layer's fills one drawing: 0.35 ms a frame in the triangles monkey's dive and climb, the horizon's own (its 300
points worked out in the script: in Rust if it's to go lower). The pictures the same but where two stripes of the
horizon meet (a cut where two rounded ends overlapped).


The headset's dynamic resolution (found 19 December, behind the Earth's sky standing beside the globe): the vendors
plugin's `xr/openxr/extensions/meta/dynamic_resolution` is on by default, and the headset's system has each eye drawn
into a part of its 1680 x 1760 picture, as small as it asks for by the GPU's load: 88% each way at the Earth's light
start on a cool headset (78% of the pixels), how small on a heavy map not measured (no call gives it: measured by a
shader's color, `SCREEN_UV` over the quad's own place). Every frame rate measured in the headset so far rode on it.
With it off (a test build, the same hour, 45 degrees): the fast dive 50.1 to 33.0 frames a second on
`plane_penrose_frames`, 61.1 to 42.9 on `monkey_triangles_smooth`. So it stays on; what's open: how small the
picture gets on the heavy maps (their sharpness is the system's choice, and a GPU saving shows as a sharper picture
before it shows as frames), and a panel switch for it if the user wants the full picture on light maps. Under it
Godot 4.7's `SCREEN_UV` and `VIEWPORT_SIZE` still count across the whole picture: nothing is placed by them any more
(the sky was the one); the sphere maps' pixel size (`er_view()`) and the scene maps' line widths are a pixel of the
whole picture's, so some 12% finer than drawn.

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
- 16 December: the laying 2x quicker (f203d3b the normals' derivatives in one pass, 736f3f3 finish()'s buckets,
  61f5b01 the corners' keys packed): the smooth Darb torus's fast dive in the headset 3.5 to 2.7 s behind, the
  user's dive replayed 4.9 to 6.1 s (cool headset; hot, 13 s). Left in the laying: the chart's points
  (`Smooth::point`, half of it `relocated()`: 7.6 million calls in a 20 s dive, past a face's sides).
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
Open (19 December): `deselect_through.gd`'s Earth (the made-up tiles), selected, a step of 1.5 times the ground's
distance: stopped 5 to 7 m over the ground in 28 of 32 runs of 18 and 19 December, and 70 to 180 m past where it was
measured in 4 (928, 974, 996 and 1041 m down, the ground 858 m away: the last over the test's 1.2 times, its one
FAIL in 32; the three before from 18 December, passing). Which ground stopped it there (a coarser tile's, a finer
one landing between the measure and the step?) not looked at.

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

### [ ] The floor's parts by their distance from the eye (A1's 4b: a pushed lens's millions of triangles)

A patch level's bars are cut into parts by the nearest the view draws (the drone's height, or the clip start pushed
out), every cell alike: the cells far from the foot cut as finely as the one under it. The user's smooth knot flight
of 12 December with lens clip pushed out (clip start 460,000 units): the coarse patches (cells of a million to 170
million units, 12 cells out) were cut up to 256 ways, 5 million triangles (the map's usual 0.3 to 0.5). Each cell's
parts by its own distance from the eye, as the near cuts already are.
Open again since 17 December: the floor's levels are ordered by the stencil now, not pushed apart in depth (the
user's choice; `util.rs`'s `stenciled()`), so a part's sag off a curved surface (curve x part^2 / 8) no longer has to
stay within a level's push: only within the plain surface's 2% of the distance behind, and what the eye sees of a
chord. Both earlier tries (below) were reverted for what that sag did in depth; the parts are 4 times as far across
already (`PATCH_PIECE` 4096). Test any next try with the floor test on the flat plane and the loops test on the
triangles monkey, several runs each, before anything else.
Also seen: a dive down near a corner of faces (9 faces near, 1 run in 10) flashed at loops 17 to 25 where its
levels didn't change at all (the coarse levels' builds swapped, same size): look again once the above is done.


16 December, 5b46d66 again on the day's code (Mac, plane_2x2_triangles' floor test, 9 runs; the triangles monkey's
loops test, 3): the floor pops 1.0 to 1.4% in 7 runs (as before it), but 15.3% in one; the monkey 3 to 6 pops (at
most 2.8%) where battery 39 had 1. The 15% pop's pictures (tools/godot_test.sh gives the test its own folder as
--out: pop01_before/after.png there): the cyan tile cores of one level gone gold, the bars' lines unchanged on top:
the coarsest level (1004) let go the frame before, as levels are, and where it had covered, the plain surface's tint
(the giant level's gold) shows, not the next finer level. So the next finer level's whole cells (past the cells cut near)
lose to the plain surface pushed behind everything: a depth question (whole cells' depth against the plain surface's,
not the bend: the plane is flat). Start there: the next level's whole cells and the plain surface in one held frame.

Then 5b46d66 (by distance and bend; the pushed-lens knot 6.7 to 1.0 million patch triangles), reverted: Mac battery
37's floor test on the flat plane_2x2_triangles 9.5% of the picture in a frame (before: 0.8 to 1.3%); A/B 3 runs
each, 6.6/1.0/3.7% against 1.1/1.1/1.3%. Flat, so not the bend: cells drawn whole past 2 change what's drawn some
other way (their depth against the near cuts' or the coarser levels'?). Test any next try with the floor test on
the plane and the loops test on the triangles monkey, several runs each, before anything else.

Tried 15 December (b33089a, reverted): every cell past 2 cells from the lattice point drawn whole: the pushed-lens
knot's patch triangles 6.7 to 1.0 million, the held pictures the same, but the loops test on the triangles monkey
showed a coarse level's gold bar over the whole view for a frame (one run in three): the parts also carry the bend
(the shader bends at their corners; a whole bar over a coarse cell is the chord, off the curved surface by curve x
cell^2 / 8, past the layers' push). The rule wants each cell's parts by its distance from the eye AND by the bend:
part^2 x |curve| / 8 under the push between layers at that distance (the patch's curve_xx/xy/yy, in its units).
### [ ] View Reach on by default; the icosahedron Sierpinski sphere at 72

View Reach on by default if it fits, the icosahedron Sierpinski sphere from 67 to 72 frames a second
(Detail's way back toward 100% is A1's step 4). Its slow ticks on a smooth map are gone on the Mac (19 December,
`tests/dive_cost.gd` on `monkey_smooth`, the autopilot's dive at 1280x720: 85 frames a second with it and without,
no tick over 20 ms, the worst 4.6; 22 a second and 24 to 67 such ticks a dive on 10 December, before the frames'
budget and the uploads' staging). In the headset its cost isn't measured; the default is the user's call.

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
16 December (the Mac after a long run of tests): `monkey_smooth`'s floor test 0 to 5 pops a run, up to 12% of the
picture in a frame, in 8 runs each at 1c9fa03 (the push before), b01bbbb and 2b34ad4 alike. Found 17 December: not
late builds but a level handed between its patch, its near cut and its build (79f7190 and the near cuts' rules,
17 December; the rest under "The floor's parts by their distance from the eye").
19 December (the suite): the same jumps, 2 to 7% at loops 17 and 21 to 23, in 9 of 40 dives at 1d74033 and 2 of 12
at a14cd76 (the evening before's code, flown in turn with it: 2 of 12 beside it): the night's flight and HUD
changes are none of it.
19 December, noon: the Mac's load decides them. Quiet, 0 of 16 dives (and the headset's slow dive none that
morning); right after a compile, 1 of 2 (7.8% and 5.7% at loops 21 and 23). `--build-slow=<n>` shows them on demand
(the builders' work n times as long, as on the headset's processor: `workers.rs` `slowed()`, the floor's builds and
pieces, the surface's and the frames'; `EXTRA="--build-slow=4 --pop-stats" tools/floor_repeat.sh`): at 4, 4 of 19
dives with a jump of 4.8 to 5.8%, loops 16 to 23. Each of the 8 jumps read came in a frame an upload ended or began
(the stats' uploading corners): a coarse level's build swapped for a newer one. Not the patches' meshes: a dive wants
64 of them (radius 3 to 12, split 0 to 5), each stood in for by its neighbor a frame or two even slowed, by a finer
one after the first loops. So what's left is the levels built at loops 14 to 28: the coarse ones still seen far
off across the body (the stats' reason is a patch's, "10: 347 cells to a side for 12, bent 2.76e1 of 1.24e1": a
patch of the whole reach, 12 cells out, strays from a surface that curves away that far, in its third order), each
build's parts sized for the height it was asked at and seconds old when it's drawn; what jumps is such a level's
bar near the drone, big in the picture, where the old build's parts are too long for the bend. Next, to try with
`--build-slow=4`: such a level drawn near the foot by a near cut (exact there, cut on the CPU, no build) with its
build kept for the far part alone, where an old one is right, the build's own bars inside the cut's box not drawn
(the one rule for which of the two draws a place: no coplanar pair).
18 December (the suite; the Mac quiet): `monkey_triangles_smooth`'s slow floor dive jumps 2 to 9% of the picture in
about half its dives, loops 17 to 26, at the last push (b79b94c: 0 of 6 dives then 4 of 6) and at every commit
since alike (3 to 6 of 6 at five of them, and with the near cuts' rules each put back: not theirs). Its faces'
coarse levels (0 to 10) are builds there, 5 to 13 loops old (12 to 16 meshes uploading, 2 to 3 million corners):
a jump is one swapped for a newer build (level 0 from 11 loops old to 5: 9%), or levels 0 to 8 handed from those
builds to their near cuts in one tick at loop 23 (2 to 9%). Held still at those moments the floor is right both
ways (`tools/floor_truth.sh`, 0.0001 apart). The smooth monkey's last jump at a dive's start (1 dive in 8, a wide
fill gone from a band for five frames after a loop, no level changing: the near surface's build after a loop?) is
the same hour of the dive. Next: why a build many loops old draws so far from a new one (its flat parts sized for
a drone that many times higher), and levels of cells many sights wide drawn with no build at all. The suite's
repeated dives now fly this map too.
Measured and half mended, 18 December: its builds ran 0 to 130 ms and then waited 200 to 580 ms to upload, one of
21 corners behind ones of 400,000. A third of what waited was the next finer level built ahead at every loop
(400,000 corners, never drawn: that level is a patch), uploaded first as "not in the picture yet". No longer asked
while the finest level wanted is drawn with no build and room to spare (`lib.rs`, the tick's `Action::Ask`), and
uploads of a surface or less go first (`built_levels.rs`): a coarse build in 17 ms of its asking where it was
230, a tenth more frames in the dive, and 2 dives of 18 with a jump over 2% (3.7% and 4.1%) where it was half of
them. A substitution map's floor drew through the same hidden builds, a dozen levels of 5,400 bars each: none
now, its picture the built floor's (`tools/floor_truth.sh` on `darb_torus_frames`, 0.0000 to 0.0007 apart).
Left: levels 5 to 10 there are builds of 66,000 to 135,000 bars each, 270,000 to 630,000 corners (plain levels
whose patch is too bent to draw: "bent 3.5 of 1.5"), made again at every loop of a dive of 7 to 9 loops a second,
3 million corners waiting all through (8 ms of every tick; 18 December: much of that the renderer's staging
outgrown, a frame's wait each time, `mesh_data.rs`'s `STAGING`, grown ahead since) and each shown 4 to 10 loops
old, one swapped for a newer one a jump. 19 December: 0 of 16 dives with a jump over 2% (the most 1.5%, at loop
21); the uploads four times as fast (`UPLOAD_TICKS` 4) jump no less and cost a fifth of the dive's frame rate. So either those levels' patches drawn however bent (parts split further where the bend asks:
PATCH_SPLIT_MOST's cap, under "Build-free floor: cells maps"), or a build drawn right however old (its pieces are
flat for the height it was made at), or made again less often than every loop.
The suite's other small flag: the Mac's dive at twice the pilot's fastest on `darb_torus_smooth_frames`, frames
with under half the usual pattern 0, 27 and 33 of some 900 (1 under a fifth) against 0, 4 and 0 of some 600 at the
last push (half again as many frames a second now; a pass both ways; the Darb torus itself as good or better).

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

## 11. Later ideas

### [ ] Faces of five or more sides taken as they are (today a build script cuts them into triangles)

### [ ] The floor's levels with no surface under them have no depth

The levels write no depth since 17 December (the stencil orders them); the map's own surface's depth pass is all
that hides a hill's far side or a body's back. Where neither surface is drawn (`plain.rs`: a smooth map's first 0.4 to
1 s, before the first whole build; a dive faster than its builds, scaled past a float's range), the far bars are
drawn among the near ones by level, not by distance. Not seen in a flight or a test yet (the review of 17 December
read it from the code): look at a smooth map's first second, and if it shows, hold the levels till a surface is.

### [ ] A fractal map's pieces black where the fog has taken all their light

`tests/fog_match.gd` on `sierpinski.fractal` (17 December): with the fog brought in 100 times or more, the pieces
whose own light is all gone are drawn black, not the sky's color (the Mac's renderer and the headset's alike; the
surface and sphere maps pass). Not in flight: a fractal draws nothing past the fog's reach, where 0.2% of a piece's
light is left, and at the map's own fog the picture is the screen fog's to 0.01 a channel. Its shader's alone
(`fractal.rs`): the cause not found yet (a color or normal not a number where the tint is 0?).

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
