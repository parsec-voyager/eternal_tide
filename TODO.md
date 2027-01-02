# Eternal Tide: the to-do list

One list for the engine, the Godot game and the Blender add-on (`blender/`), in priority order:
the top is worked on first. Nothing is parked, only lower down. The order follows what would be noticed most when
flying, and changes as interests do. Kept current as items move.

Last updated: 2027-01-01.

Every bug says where it came from, in its item's `Origin:` line: a regression from a commit (bisected), found by a
test or flight (there before anything saw it), or unknown, to bisect before it's worked (the user's rule, 20 December).

Marks: `[~]` under way, `[ ]` not started. A finished item is deleted (the user's rule, 6 December 2026: git's
history has what was done).

Every item is a heading, so the list's outline is its index: on GitHub the Outline button at the top of the file
opens it as a side panel that stays while scrolling (VS Code's Outline view shows the same).

## 1. Land what's in flight

Bugs first, in the order they're taken (what's noticed most in flight first), then what waits on the user or on
those. The user's order (21 December): every known bug, and any new bug or regression found on the way, before
anything that draws fewer triangles or otherwise changes the look (section 2, and those parts of the 72 frames a
second item): how well the engine can be designed first, its appearance after. Each item says where it stands and what's left; how it got there is in the commits.

### [~] Pops where builds land late (the slow dive's jumps)

In the first 2 s of a slow dive on `monkey_triangles_smooth`, with the floor's builders slower than the Mac's (the
headset's, or a Mac busy with something else), a frame or two changed 1 to 2% of the picture at once. A level's first
build is a quick one, swapped for its lasting one (`build_ask_held()`) some 5 loops lower; by then its parts near the
drone lie half under the map's own surface, and the level was whole a frame later. Mended 31 December: a build over 2
halvings old goes piece by piece over 12 frames as the new one comes in (`floor_view.rs`, `HANDED_OVER`). In the cloud
in the frames' own time (below), 2 s at rest and then the dive, by turns with `--levels-at-once` (as before); changes
over 1% / over 2% a dive, and all over 0.5% added up:

| builders | dives a side | at once | piece by piece |
| --- | --- | --- | --- |
| 4 times slow | 4 | 7.3 / 0.5, 13.5% | 2.5 / 0, 8.6% |
| 2.3 times (the headset's) | 8 | 0.6 / 0, 6.0% | 0.3 / 0, 4.0% |

Main itself, 6 dives in another round: 1.5 / 0, 8.2% at the headset's speed (2.9 / 0, 9.5% on 26 December). None after
those 2 s, and none on the other maps (`monkey_smooth`, `knot_smooth`, `monkey_penrose_smooth`, `torus_strapwork`) at the
headset's speed on 26 December. It costs the headset nothing (1 January 2027, 77f4ed9, 47 degrees, the triangles monkey
and the Penrose one by turns with `--levels-at-once`): no long frame in 16 dives, with it or without, and the same GPU
time (11.4 to 11.5 ms, 5.4 to 6.1).

Left:
- At 4 times slow: the map's own surface made again, about once a dive, 1 to 2.4%, and level 7 handed from its build to
  its patch, 1 to 1.5% (0.7 to 1.2% at the headset's speed).

How to count: `tests/xr_loops.gd` on the Mac (`EXTRA="--from=0.3 --build-slow=4" tools/floor_repeat.sh`; without
`--from` it starts 3 s in and sees none of them), or the slow dive flown in the frames' own time: a scratch clock where
every frame is a 60th of a second and a build as long as its processor time, so slow drawing changes nothing of what
lands when. Compare the sum of all changes over 0.5%, by turns, 6 dives a side or more: the count over 2% goes by chance
when many are near it. `tests/hold_swaps.gd` holds a recorded dive still and tells each swap (docs/testing.md).

Tried on the builds themselves, none a gain (what's in is in the commits):
- Which build goes first: a build made to last as a level's first, or one made to last 4 or 8 times lower; the coarse
  levels built ahead for a dive straight down while the drone rests, or cut 16 times finer then; a build under way let go
  for one that would last longer; two or three old levels renewed at a time while a new one waits; the big levels renewed
  the finest first, or the most outdated first; a new level's build kept when a finer one comes; builds made to last 8, 32
  or 64 times lower, not 1,024, or renewed only at 2.5 times lower than now.
- Which levels are built: `PATCH_FLAT` looser; a cut near the drone over an old build, or a hole in the build there (the
  same jump as a newer build).
- What's drawn: every level with no outlines, or all with them; the levels not hidden by depth; the surface drawn far
  behind (it lets through bars from beyond the body's edge); every plain build measuring the parts that sag away too.
- One build split between the four builders; builds a tenth sooner (in for its own sake). A third less work a build
  would help.
Origin: the triangles monkey's jumps found by the repeated slow dives (`tools/floor_repeat.sh`), 14 December (the
built floor had more).
Last checked: 2026-12-31, main 90e3f53 and the mend on it, in the cloud, as in the table; 2027-01-01, its cost in the
headset, as above.

### [~] Floor bars missing after flying far aside of where a level was built

A level's bars are cut finer where the drone is when it's built, and far aside they are long straight pieces that can
lie under the map's own surface. Flown there, the level wasn't asked for again, and a wide bar stayed missing, while the
drone hovered too: 14.6% of the picture where a dive turned into level flight, on the triangles monkey. The builds
made to last a dive made it common; levels built as they were before had it too.
- Mended: a level is due again once the drone is under a fifth of the height its part under it is cut for, however far
  aside that is (`aside_follow`, `Levels::due()`): ten of the drone's heights aside, where a bar's 0.2% of its distance
  off the surface comes to the 2% the map's own is drawn behind. In the cloud, the recorded flight at 8 speeds of the
  builders: missing in 8 of 8 before, 0 of 8 after; a dive and a level flight from the head to an eye, 6 flights: over
  3% of the picture wrong in 4 before, 0 after, by the rule alone (both at a tenth).
- A tenth, 20 heights aside, only made it rare: the third hunt's flights on the smooth knot, a dive and 45 heights of
  level flight, lost a bar in 5 of 31 on main. Dives on the knot, the drone then put 18.5 heights aside, the floor
  alone: over 1% of the picture off at 6 of 144 places with a tenth, 3.4% the most; put 9.5 aside, with a fifth, at none.
- What it costs, in building time: slow dives nothing; flights that are mostly fast level flight (6 to 45 heights at 9 to
  16 a second), nine on the smooth knot, a tenth 10% more than none, a fifth 20%.
- The add-on's surface maps on the engine have the rule too (`crates/surface`, one figure for both hosts). Its own Python
  floor never had it.
- Left: the Mac's run of `level_off` and `level_off_knot`, and its slow dives; flown in Blender.
Origin: found by the second bug hunt's flights, 23 December; common since 16cffe5 (#39), there before it.
Last checked: 2026-12-24, this change on main 9776e87 in the cloud: `level_off` and `level_off_knot` 0 of 2 replays each
with a bar missing (0.1 and 0.6% of the picture off). Without the rule the knot's is missing in 2 of 2 (4.0 to 4.1%); the
monkey's was in 4 of 4 on f0184d6 and in 0 of 2 there, so the knot's flight is the one that tells.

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
  Held at loops 17 to 29, fresh or flown from the start to them, the build-free floor is the built one's to under
  1.5% (`tools/floor_truth.sh`), so the slow dive's changes on the smooth cells maps are no wrong floor but what
  lands late in a live dive (builds, cuts): "Pops where builds land late" (above) has them, the triangles monkey's
  alone.
- The coarse levels cut again every few levels of a dive: 0.3 to 0.7 ms of a tick.
- The first cuts of the levels too bent for a patch, since 25 December within the substitution floor's budget
  (`NEAR_RECUT_BUDGET`, 2 ms a tick), each level drawn as it was, by its build or its patch, till its cuts are all there
  (`Patches::decide()`): cut near from that day on, the knot's four coarsest came to it in one tick, on nine faces each,
  36 cuts, a frame of 58 ms in the Mac's slow dive and 55 in the headset's. In the cloud 66 and 72 ms to 17, the tick's
  most 7,800 polygons to 1,400, and no jump over 1% of the picture in five dives each way. And a cut takes half as long:
  a bar all past a side of its box or face is left out before it's cut (`Cutter::add()`). To do: the same dive on the
  Mac and in the headset.
- The user's eye on their own fast dives, the knot's among them (the pattern missing in some frames that the user saw
  on 9 December, on the floor built then; the headset's battery on `knot_smooth`, 20 December: 0 of 649 fast-dive
  frames with under half the pattern, held still 0 changes, every level drawn in order).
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
- The builds of a map drawn by patches: the user's Inferno torus flight of 18 December, replayed on the Mac, builds
  287 MB of levels in its first 30 s (130 builds, 2 to 3 MB each) and hands the renderer 235 MB of them (counted by
  level, 20 December). 87% are the three coarsest levels (0 to 2: 106 builds, 249 MB, too bent at their cells' size
  for a patch), nearly all drawn (97 of 106), each made again as the drone's height changes while it is within the
  first ten levels (a build's parts are cut by it); none at depth (n 16 to 19: 0 built). Levels 3 and 4 (24 builds,
  38 MB) are never drawn: a level a patch draws without room to spare (`PATCH_ROOM`) keeps a build asked, for the
  tick the patch no longer fits, and each is made again as the drone moves. Most of them are no longer handed to the
  renderer (uploaded and never drawn: 4 MB in 30 s, 60 MB on 19 December), but they're still built. Fewer builds of
  the coarse levels is "Pops where builds land late"'s.
- A patch's meshes are many: 99 made in 16 s of that flight (a mesh for every radius, the two splits and the sides
  kept), some 100 MB. Kept to 32 MB since (`meshes.rs`, the ones longest unused let go: the GPU's memory for
  buffers grew a block at a time with them, 17 ms of a tick in the headset at the third). Fewer would do: a radius
  rounded up to a few sizes draws the same picture with the cells past the sight thrown away.
- The renderer's staging for uploads is 16 MB a worker (`mesh_data.rs`, `STAGING`: up to a processor's count of
  workers, though only those the renderer has made, about five on the Mac). Smaller if the headset's memory is
  short: a frame's uploads are held to it either way.
Origin: the Inferno torus's never-drawn builds found by counting its uploads by level, 18 December; the patch's far
cells under a bent surface and a built level shown where it was last placed found 18 December (by reading the code,
and with a rule not kept), never seen in a test.
Last checked: 2026-12-21, 383010a: the suite's slow dives as above (6d8f79e; and in "Pops where builds land late");
the battery's fast dives on the cells maps pass on the Mac (383010a too) and in the headset (no frame under a fifth of
the pattern); the Inferno torus's builds as counted 20 December (no change to them since); the rest no test since, no
change to it.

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
Last checked: 2026-12-21, 383010a: the suite at 6d8f79e had two bugs, each mended in its own commit and dived again.
On the Mac, the Penrose monkey's twice-fastest dive had a giant level's windows fail ("a number that isn't one": a
smooth chart's corners need more bits than ring_level took; bba9322, 3 of 7 dives to 0 of 8). In the headset, the
smooth Darb torus's fast dives logged 109 to 200 of Godot's "!v.is_finite()" (frames levels placed past the floats'
range at the map's drawn scale; 383010a, 6 of 7 rides to 0 of 4; the guard there since 14 December, a regression from
64bf0f5 bisected: bbb9be6, ef68710 and e47d24a 0 in 3 rides each, their dives reaching loops 320 to 360, the builds
from 64bf0f5 on 394 to 404). The headset's battery on both maps since: no FAIL, the smooth Darb torus 71.0 and 70.4
frames a second, the Penrose monkey 65.1 and 64.6; its regress 16 of 16. The Mac's suite at 383010a: regress 46 of 46,
every fast dive passing, the pilots' flights none flagged; one long frame in each of the two smooth maps' yoyos (63
and 84 ms, over 60) was the Mac warming through the battery's 90 minutes: 12 yoyos by turns on a cool Mac, 6d8f79e's
build and this, all passing (the longest 19 to 42 ms either way).

### [~] The substitution floor's changes in a slow dive

The battery's slow floor dive (3 heights a second, the floor alone) on the substitution maps. Mended on 13 and 14
December, each its own commit: the plain surface lit by the chart's normals and its tint's color space; a coarse
level's model held to the point below (`pin()`, `below_at()`); a level no longer drawn letting go of its supertiles
(the slab: stale instances on other faces' rows); a near cut judged by its own model (`local_stray()`, SPARE, HOLD),
served while within HOLD and cut again past it; the point below's exact place there from the first frame (it had
come only at the Penrose monkey's 24th loop, every near cut jumping thousands of heights then); a cut serving by
how far the foot has gone since (the cuts round the face below were measured and cut again every frame: the
headset's 97 to 124 ms frame on the Penrose monkey, now 71). The Penrose monkey's slow dive: 7 of 8 runs with
nothing over 0.7% of the picture (2 or 3 of 8 with 8 to 17% before). 19 December: a level is drawn as supertiles
only while their flat pieces under the drone sag by no more than a quarter of the plain surface's room (`PIECE_SAG`),
past that by its build: the smooth Darb torus's coarsest strap under the drone at its 22nd loop sank from 1.9 to 2.5%
of the height under the surface and went, 98% of the picture for a third of a second (once in some 20 dives); the
held moments 0.1 to 0.2% apart from the build since, 0 of 8 dives over 2% (the suite 1 of 8), the Penrose monkey 0
of 8 (the suite 2 of 8). Godot's alone (the add-on has no build-free floor).
Left:
- The Penrose monkey's changes at loops 19 to 32 (the suite of 19 December: 2 of 8 dives, 3.7 to 10.3% of the
  picture; 20 December's 0 of 8; 21 December's 1 of 8, 15.0 and 16.2% at loops 27 and 30, the first after some 6
  frames of the sky alone where the body was, the second a coarse level's color going from navy to gold; then by
  turns 1 of 8 at bba9322, 4.1%, against 0 of 8 at ef68710; the Mac battery's floor dive at 383010a, 16.2 and 13.3%
  at loops 20 and 22, a coarse level's gold going to navy, none in its run at 6d8f79e), where the smooth monkey's whole
  faces out at a coarse level are built (below): the same family as the cells maps' built levels. 22 December, the
  cause read off those dives' logs and the same dive flown under Linux's software renderer: a coarse level's build
  (levels 0 to 3, built till loops 28 to 32) was cut to its box as the flat polygons through each bar's corners,
  and from the 26th loop a level 2 bar is some 300 boxes wide: where the surface bulges between its corners by more
  than the box the bar was cut away whole, the level drawn by nothing (level 2's build 1,527 to 1,616 polygons at
  loop 25, none at loops 26 and 27, its near cuts 90 triangles at loop 30), and where the drone stood in that bar
  the backdrop went from its gold to navy and back as the near cuts took over. A bar over 4 boxes wide is now cut
  down to the box by halves, its corners put back on the surface each time (`bars::cut_down`): the same dive's
  level 2 holds 1,768 to 2,954 polygons through loops 25 to 30 and its bar holds the view at loop 30. On the Mac
  under `--build-slow=4` (30475ca): 0 of 16 dives over 1%, the most 0.8%. Not in the add-on's Python.
- The headset's long frame where the Penrose monkey's dive first reaches 2^36 cells across a face: 83 ms at 16 heights
  a second and 48 at 32 in the headset's battery of 20 December (e8c615a; of the 83, the near cuts 14.8 ms and placing
  the supertiles 26.8); 88 ms on 15 December; 21 December (6d8f79e) the seconds through it at most 36 ms at 16 and 59
  at 32. flight_report's summary leaves the first 3 s out, where it is (`--all`
  shows it). On the Mac the same moment (15 December, n 37, the same dive with --autopilot): the tick 29.1 ms, the
  plain surface's part 21.5 of it (the ground 5.8): two of the tick's parts spike once as the dive first passes 2^36;
  what of them starts there is the look.
- Built only (`--built-floor`), 1 change of 11% in 3 dives: the floor color to a coarse level's red as the coarsest
  level was let go.
- Levels gone for a frame, mended 25 December (`floor_in_dives.gd`, 28 s of dives and a climb). A near cut that strayed
  too far, its new one put off by the tick's budget, was still counted against its level, and the whole level was let go,
  to be cut anew the next tick (found by a code review): 25 times on the Penrose monkey, 2 to 4 on the Penrose torus. None
  was to be seen, it turned out the same day: the cuts were from many loops back, all their bars 5 sights off and more by
  then (they're not counted now). One was, on the Penrose monkey, 1.5 s into a dive: a coarse level of 7,000 bars that lay
  flat as tiles till it was due to be cut near was too bent for that, and only then was built, drawn by nothing till its
  build was there. Its tiles stay till then: 0 in 18 flights, the builders kept busy; 1 in two flights of three without.
Origin: the Penrose monkey's changes found by the repeated slow dives, 14 December (on the build-free floor of 12
December; the built floor wasn't dived that way then); the 2^36 frame by the headset battery's dive, 14 December; the
built-only change by the dives' first seconds, 14 December.
Last checked: 2026-12-21, 383010a: the suite's slow dives (6d8f79e) and the headset's battery as above (the Penrose
monkey 1 of 8 over 2%, the smooth Darb torus 0 of 8), present; the Mac battery's Penrose floor dive at 383010a too.
Gone, taken out: the Penrose monkey's flash at its 124th loop (0 in 52 dives since 15 December) and the two changes of
31 and 32% (0 in 408 dives kept since 14 December; one of 43.6% on 19 December was `PIECE_SAG`'s, mended). The
built-only change not flown again (the old floor, `--built-floor` alone). 2026-12-22, the coarse builds' cut to the
box mended (above, f8ad6eb): bars.rs's test of a bar the surface bulges through fails before and passes after; the
Mac's 16 Penrose dives at 30475ca 0 over 1% (the most 0.8%), so the first of what's left above may be gone: to be
deleted once the suite's dives agree.

### [~] A map's load stops the app before it's held

`load_map()` runs whole on the main thread, before the hold over black starts (main.gd's `load_hold`): no frame is
drawn till it's done. In the headset (`tests/xr_load.gd`, 21 December, two loads each): `darb_torus_smooth_frames`
2,547 and 2,533 ms, `knot_smooth` 453 and 294, `monkey_penrose_smooth` 376 and 374, `plane_penrose_frames` 276 and
269, `darb_torus` 200 and 211; on the Mac the smooth Darb torus 1,245 and 1,198, the others 33 to 182. The hold after
it is 0.02 to 0.75 s.

Mended for the smooth Darb torus, 22 December: 97% of its load was its chart's float trees
(`Supplier::give_floats()`), now given on a thread of its own while the map is held over black, each level of shapes
on four threads; and the map before is let go on a thread too (0.16 s of a frame after the smooth Darb torus, in the
cloud). On the Mac, before and after: `load_map()` 1,150 to 1,199 ms to 60 to 89, the chart ready 0.51 to 0.63 s
after it, then held 0.32 to 0.38 s; the longest frame of the load 81 to 173 ms to 15 to 40. The other maps there as
they were (34 to 143 ms to 36 to 98).
The surface maps' shaders, made anew at every load, are kept from map to map too (`kept_shader()`; the first load of a
run still makes them). On the Mac, a mean of four loads, before and after: the smooth Darb torus 82 ms to 65,
`knot_smooth` 83 to 70, `monkey_penrose_smooth` 88 to 68, `plane_penrose_frames` 61 to 45, `darb_torus` 35 to 22; 12
pictures over six maps the same.
Left: `tests/xr_load.gd` in the headset (it fails now where `load_map()` stops the frames 600 ms or more), where the
other maps' 200 to 450 ms should be shorter too; and by eye there: the view follows the head over black while the
smooth Darb torus loads, maps look right in both eyes after several switches, and a map picked in the flight's pause
shows in it.
Origin: found by tests/xr_load.gd, 21 December.
Last checked: 2026-12-22, 70e74c0: on the Mac (xr_load.gd, paused_load.gd and thumbnail.gd pass; 60 s on the strapwork
torus with no pops); the headset still to come.

### [~] The headset's main thread in fast dives

The plane's fast dive in the headset (12 December) was bound by the main thread (97% of its core; the app has cores
3 to 5 of the six). Decided then (the user's): no new threads; the main thread's own work cut first, then the
GPU's, more cores looked at only if fast dives are still bound by the CPU after that. Done: places kept instead of
worked out again, the giant levels' builds placed once a tick, a floor node a level and mesh (the user's Darb sphere
1,003 draw calls to 28 to 54, 33 to 37 frames a second to 64 to 72). Since: 49 to 54 frames a second in that dive,
the main thread 90%, the GPU 13 of its 13.9 ms.
Still bound by it on 22 December, with the dives two to three times as fast (pull request 33): 10.3 ms of work a frame
on the smooth Penrose monkey, 12.0 on the Penrose plane, 39 to 47 frames a second. So one new thread, for this alone
(22 December, by our own recommendation: the user leaves the choices of optimization to us, and doesn't recall the
rule of 12 December): the rungs of the levels a dive comes to next are cut on it (rungs_ahead.rs), the tick taking them
where it would have cut the same. In the headset, 32 heights a second: 53 and 51 frames a second for 47 on the monkey,
41 and 42 for 38 on the plane, the tick 7.0 and 7.9 ms for 9.3, 10.7 and 10.5 for 12.5; but it fell behind there, the
frame still cutting 0.8 to 1.2 rungs a level itself: a cut takes the headset 4 to 5 times as long. Since: each rung
handed over as it's cut, and asked for as wide as the level comes in. With the thread slowed 4 times and the dive
eased, 0.04 of the frame's own a level for 0.7 on the plane, 0.12 for 0.7 on the monkey. 2,570 rungs taken in dives and
climbs held to the tick's own cut of the same level: no tile missing or extra in the window (before that last change).
In the headset since (23 December, with the easing under "A fast dive held at the last surface build", and the kept draw
orders in the same app): 27 levels a second for 18 on the plane and 25 for 17 on the monkey, at the same 58 and 68
frames a second, the frame cutting 100 to 130 rungs itself for 1,600 to 2,400. Memory at equal depth the same with it
and without (30 s dives in the cloud: 1,389 and 1,388 MB 1,612 loops down the plane, 945 and 951 at 717 on the monkey,
1,080 and 1,078 at 614 on the smooth Darb torus). By itself in the headset (24 December, two dives a side at 32 heights
a second, eased): 23.5 levels a second for 20.5 on the plane and 20.8 for 16.3 on the monkey, at the same 66 and 65
frames a second (the easing keeps the frame's work level, so what the thread takes off goes into the dive) and as many
missed frames; on the smooth Darb torus as fast, 2.0 frames missed a second for 3.9, 8 and 7 seconds of 25 with a
frame's scripts over 10 ms for 25 and 21. Memory at equal depth the same, 45 MB less on the monkey. In a shallow world
too (under 24 levels, `FLOAT_N`; 23 December), where a rung is cut from its parent's children: placed there and handed
over with it, rung 0 as well. The first level drawn as supertiles on the smooth Darb torus (n 1) had cost the tick
thousands of children placed at once. The longest tick of dives and climbs through the first 30 levels, of the thread's
own time in the cloud, with these and without: 6 and 17 ms there, 10 and 26 on the smooth Penrose monkey, 3 and 6 on the
Darb torus of frames. 132 rungs taken held to the tick's own cut: no tile missing or extra. A near cut's box may come
out another width with them, past the sight either way (stretch in tick() goes by the faces the kept rung has). On the
Mac (24 December, without these shallow ones), 32 heights a second, frames a second with the thread and without: 110,
109 and 96, 97 on the monkey, 119, 119 and 114, 113 on the smooth Darb torus, 102, 98 and 98, 84 on the plane; no pop in
16 slow dives. The ten-minute soak beside main's: SOAK FAIL both, 57 and 96 frames over 60 ms, memory level. Its longest
were rung cuts near the top (seven of its long frames, to 148 ms), which these mend: ten minutes in the cloud (with
pull request 49's mend on too), seconds with over 15 ms of them 59 to 1.
Two kinds were still the tick's own till 1 January 2027: level 0 as a dive first has it cut near the foot (ten halvings
down the smooth Darb torus, 906 faces in one tick: no coarser level tells what it will need), and a climb's near the
top. Cut ahead too: the slowest tick of that torus's dive 8 ms for 28 in the cloud, of its climb's last 24 levels 5 for
18, the flat one's 5 for 12 and 9 for 14, the smooth Penrose monkey's as before; the same pictures at 13 stops. On the
Mac (the same day) the smooth torus has no tick over 12 ms left, its dives 8 at most for 22 and its climbs 12 for 17;
the flat one's dives 5 for 17, its climbs 13 for 27, one tick.
And since the thread came in a drone that leveled out had its rungs cut far too wide: each holds the foot's way to
where it comes to at the next level, which sinking a thousandth of its height a second is a thousand heights on. Low
over the smooth Penrose monkey every tick took 6 ms for 0.5 from then on, and the next dive's 14 on average, 45 at most.
No further than 8 of the next level's units since (1 January, in the cloud: 0.5, and 3.6 and 20 in that dive; a fast
flight that sinks a little 7 at most for 57, the dives and climbs above as before). On the Mac 1.0 ms a tick after
leveling out at 5 or 3 for 3.0 to 6.8, and 2.7 in the next dive for 7.9.
Rung cuts near the top again from 24 December to the 25th (#131, not in 0.34.1): the slopes at a smooth map's corners
exact since, each face with its root at a corner had the first pieces of its exact tree worked out in the tick, and the
smooth Darb torus's coarsest level has 334. Its ten-minute soak in the headset: 121, 85 and 69 ms for 43 at most in
0.34.1, and 78 in the Mac's slow dive. For a step of a 64th of a face or longer they're floats' again, the same to a
ten-millionth (`Smooth::corner_frame()`). The soak's flight in the cloud, 100 s twice each on 43ca236: the longest
frame's rungs 132 and 149 ms without it, 18 and 19 with it, 18 before #131. To do: once more in the headset.
And a third time, on 26 December, 1.5 s into a dive at 16 heights a second over the smooth Penrose monkey, in the
headset (4c2be835): 39 ms of scripts in one frame, some 37 rungs cut by the tick in that second. As a dive's coarsest
levels come to be cut near, rungs 0, 1, 2 and on are each cut again, wider, a level or more a loop, and each was cut up
to 4 times as wide as the sight asks: a rung is cut by how far off in the map its tiles are, but was asked out to a box
told in a squeezed face's own units (`STRETCH_MOST`). Now it's asked by the way in the map (`supers_reach()`,
`box_reach()`), on a smooth map out to the sight and a quarter and no further, since its rungs keep every tile that
comes within their windows; and a near cut serves no further than its rung has tiles. In the cloud, of the tick's own
thread's time: that dive's longest tick 12 to 17 ms before and about 5 now; over 28 s of dives and a climb
(`floor_in_dives.gd`) 21 and 7 ms, 3.0 and 1.8 a tick on the average, 6.8 and 3.0 climbing, 3.6 million tiles cut and
300,000, at the most 24,000 to 30,000 in one tick and 2,400. On the smooth Darb torus the one tick of 159 ms near n 13
(rung 0 cut out to 8 units, 50 faces' charts asked at once) is gone. Maps with flat or regular faces are as they were.
The floor's picture the same: 72 held moments of dives and a climb on the smooth Penrose monkey and the smooth Darb
torus, and 40 on the Penrose torus and sphere and the Darb torus and sphere, no more different from before than two runs
of one build (up to 1% of the pixels, along the thinnest bars; no patch of 3 by 3). A headset's log now has how many
tiles its longest frame cut (`sub_rung_tiles`). In the headset that day (c8acd601, three dives of 4 s each, the version
before right before it): the longest scripts 21.5, 13.9 and 19.5 ms for 28.7, 26.0 and 22.7 on the monkey, 12.6, 10.0
and 6.2 for 11.6, 52.7 and 11.0 on the torus, 1,763 tiles at the most in one frame. One long tick is left there, 16.5 ms
with no tile cut, 0.83 s into a dive. In the cloud such ticks (8 to 17 ms by the clock) come in a dive's first second
alone, in any part of the tick, whose own thread works 5 ms of them at the most: the builders have the cores. (Builders
of a lower priority brought nothing in the headset: set aside, 23 December.)
And a fourth, the same day (#299, in no release): the headset's soak of that evening (ad34a651, 18 minutes, 133 dives on
the smooth Darb torus) SOAK FAIL: 3 frames over 60 ms in its first two dives, 69 at the longest (none on 21 December),
and four more of 42 to 56 in its first 4 minutes, each a rung cut in the tick with 27 to 53 ms of exact pieces. Tiles
are placed by a model of each face's shape where a tile starts, and by an uneven corner that shape is taken a step off
the corner since #299. A tile that starts at the corner itself was told as 2e-16 off it, a rounding error, so it had its
shape there worked out exactly, some 52 halvings down the face: half a millisecond each, the first time only, which is
why it stops after a few dives. Such a tile is at the corner now (`ON_CORNER`). In the cloud, 50 s of the same dives,
the first second's load left out: 3 frames over 60 ms (65 to 67) before, none now, the longest 36, which isn't a rung
cut. The floor as before: every level drawn from its tiles the same to the bit at some 3,300 random places on the smooth
Darb torus, the smooth Penrose monkey and a smooth Penrose cube, 0 to 30 halvings down. The headset's soak
again, 27 December (549b18a, 18 minutes): SOAK PASS, 72.0 frames a second, none over 60 ms after the first round.
Another part of it was never the map's: the headset's HUD text (25 December). A new profile has the Engine Stats on, as
these test dives do, and their some 30 lines were wrapped and drawn in one frame, ten times a second, and in every frame
a stick moved a gimbal's dot: in the logs of 24 December's dives the slow frames have 6 to 8 ms between the scripts' end
and the drawing's start, where that was done, for some 0.5 to 1 ms in five of the user's own flights. Now each line is
kept while it's the same, and the text laid out a piece a frame and shown whole (`xr_screen.gd`; nine to ten times a
second as before, though no longer oftener as a stick moves). In the cloud, with a Penrose dive's stats and the sticks
still: the most a frame spends on it 2.0 to 0.6 ms (the headset takes about 3 times as long); with a stick moving 2.0
ms every frame to 0.4, and 0.37 to 0.2 with the stats off. The picture the same to the pixel in 24 moments of a dive.
Not known: how many of the dives' missed frames (11 to 13 a second on the Penrose maps) were the text's. All the
figures above have it in them. To do in the headset, 4 minutes (old, new and no stats by turns in one dive):
`xr_text.gd` in the project's files, headset-text/.
And the tick looked each past world up by its whole text (26 December). A text is as long as the dive is deep, and a dive
leaves a world a level behind it, each read through every tick to be found: 30% of the Penrose plane's tick 450 levels
down, more the deeper. Now a text is kept with its hash and shared (`WorldText`). The plane's dive at 32 heights a second
without the easing, two flights a side in the cloud: 1,000 to 1,500 levels down a tick was 8.0 to 9.9 ms and is 5.6 to
6.4; 400 to 600 down 5.6 and 6.0, now 5.2 and 5.4.
The floor's levels keep their draw orders too (26 December). They were numbered 1 up from the finest each frame, so
every level's number moved with each level passed, and Godot sets up again everything drawn with a material whose
number changes: every node of the floor, every frame of a fast dive. Now a level is numbered as it comes in, all of
them anew once in some 70 levels, in the same order. The same dive in the cloud, the renderer's own work done but no
pixels, two flights a side: the main thread 7.7 and 8.2 ms a frame before, 7.1 and 7.9 now, the drawing's part of it
1.8 and 2.0, now 1.6 and 1.8.
And what a level left behind goes to the next one (26 December): its nodes, its materials and their buffers in the
GPU's memory, some ten nodes a level on the plane, were let go and made anew as each level passed. Now they're hidden
and taken up again, eight of a kind kept at most (`Spares` in `sub_patches.rs`). The same dive in the cloud, four
flights a side, two at once: clearing away 0.44 ms a frame before and 0.29 now, the drawing's part 1.16 and 1.08,
placing the supertiles 0.38 and 0.33; the main thread as a whole 5.17 and 5.08, other work having drifted the other way
by half as much. Nodes and video memory level from 900 to 2,100 levels down, as before.
In the headset with all of that (26 December, 4c2be835, four flights of penrose-dives/ in the project's files, 30 to 37
degrees, the cavity lines on): the Penrose plane at 32 heights a second 71.5 to 71.8 frames a second and 66 levels a
second, one to five late frames in 9 s; at 16, 71.6 to 71.9, none to four; at 8, 72.0 and none. On 24 December it was
65.5 frames and 23 levels a second. Scripts 6.6 ms a frame, drawing 4.0, the GPU 12.7, 226 draw calls and 537,000
triangles (535 and 980,000 on the 24th), drawn at 0.81 of the full size each way for 0.50.
What the last late frames are, by the system's own log of each second (165 s of those dives, 39 frames missed): 19 of
them fall in the 18 s when the system lowers the GPU's level (5 to 4) and with it the drawn size, to 0.54 to 0.77 for
some 4 s; the other 20 are spread over the other 147. And it lowers the level, by all of that day's flights, where the
processor is busy: 16 times in 208 s with the cores over half busy (88 to 98% in every fast dive), never in 357 s with
them at a fifth or less, the GPU as hard at work and the headset as warm. The two share the chip's power; that this is
why is a guess. So the work off the main thread counts too.
Over half of that work was the map's own surface, built again at every level by a thread for the whole and one for the
part near the drone: each cell's corners worked out exactly, numbers as long as the dive is deep. Now only the few cells
of about the reach's size are; the face is flat over them, or a smooth one's bend there is under a rounding of the
mesh's floats, and the cells under them are told from their corners (`cells_told()` in `below/surface_about.rs`). A
build of the plane's is 4.7 to 0.6 ms in the cloud, one of the smooth Darb torus's 20 to 24 to about 6, the same
polygons, off by 2 billionths of the reach at most. And a surface isn't asked for again within 40 ms (`SURFACE_REST`),
or the quick builds would have been 120 new meshes a second for the main thread to swap in. Processor cores busy in a
dive at 32 heights a second in the cloud, without the pixels: the plane 2.8 before and 1.5 now, the smooth knot 2.8 and
1.8, the smooth triangles monkey 2.9 and 1.7; the main thread the same. The floor's pictures of those dives, and of the
Penrose torus, the cells torus and the smooth monkey, the same to the pixel.
In the headset with it (26 December, c8acd601, two flights, 35 to 36 degrees): the processor 60% busy for 92, the GPU's
level never lowered in 83 s for 12 times in 165, drawn at 0.86 of the full size each way for 0.79, 14 frames missed for
39 in twice the time. At 32 heights a second 71.8 and 72.0 frames a second, two late and none in 9 s; at 16, 71.9 and
one late in both; at 8, 72.0 and none.
What's left, by each late frame's own times (17 in the two flights): 13 of them stand beside a frame that took the GPU
13.6 to 14.3 ms of the 13.9 there are, as some one in 20 does. The system draws a view as big as fills the GPU, 93 to
97% of it here, so there's no room for one that takes a little longer: the processor waits for it and the next frame is
late. Work saved on the GPU goes into a sharper picture, not into room. What would make room is a picture held a little
smaller than the system's choice, a change of the look for one late frame in some 550: not done. One of the 17 is the
test's own (its line of figures, printed once a second with an autopilot alone, took 10 ms of the scripts), and three
show no cause. So the plane's dives are done, unless a player sees them stutter.
Left on the main thread before that: the floor's exact rung and near cuts (15%), placing its supertiles (10.6%), the
frames (12%), the giant levels' tint answers worked out exactly (3.75%), Godot's own drawing (some 45%).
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
The misses (19 December): the soaks' long frames (50 to 480 ms in the headset, dives at n 10 to 16) were all a new
parent set's cut placing every child of it. Mended (`sub_ground::Children`): each parent tile's middle and reach
placed once (`keep::tile_reaches()`: 8 points round it at its radius and pad, the farthest 1.5 times), and only the
children of parents that can have one within the cut's window (keep_near()'s own test: a child's radius at its face's
greatest stretch) placed, each once, as the cuts need them; held per parent set across loops as before. A trim by a
reach of twice the window, placing again past it, was tried first: each miss cheaper, but 390 misses for 175, the
whole 3 times slower. The user's Darb torus climb replayed on the Mac: the rung cuts 1,249 to 663 ms, the misses' 935
to 359 (the longest 81 to 13 ms), cuts over 10 ms 22 to 5, over 20 ms 12 to 0; cut both ways in flight, the same
tiles and window 555 of 555 (and the engine's test, to the bit, the foot moved, empty, rebased there and back); the
battery's yoyo there 3 of 3 PASS each way (it failed in the day's two suites). Left: the headset's soak.
That night's soak, after the mend: two frames of 1.4 and 2.6 s, rung cuts from a big parent rung (level 4's 38,813
tiles at n 14): only the children near were placed, but all of them were still listed (3.7 million: 1 s of the
Mac's frame, the cut itself 4 ms). Older than the mend: the soak's flight replayed on the Mac at b5eb27d, a cut of
2.6 s. Mended: a parent's children listed only once it can have one within a cut's window (`level::each_child()`;
the whole listing's order kept, each child's place in it, a straddling one's the first of its parents'); a cut with
no child near lists them all, as before (an empty cut, off its parent's tiles). The soak's first 280 s replayed on
the Mac: the longest rung cut 1,315 to 32 ms, those in the seconds' longest frames 2,010 to 121 ms; the engine's
test the same to the bit. The headset's soak with it (20 December, 37 degrees at the start): SOAK FAIL still, but 9
frames over 60 ms after the first round (34 and 35 the day before), the longest 144 ms (2.6 s), 7 of 1,158 s under
65 (200); 6 of the 9 rung cuts at n 12 to 15 (50 to 140 ms), 3 the headset's own waits. That soak replayed on the
Mac: a frame's rung cuts 25 ms at most (the headset 4.4 times that), each the two halves of a new parent's cut: its
children made (`Children::of()`, every parent tile's middle and 8 points round it placed: 5 to 16 ms, some 35 us a
tile at that depth) and the cut placing the near parents' children (~20,000: 6 to 9 ms). Next: the parents' places
taken from the parent rung's own cut (no placing in `Children::of()`), or the rung cuts off the main thread (a rung
cut ahead of the slack running out, on a worker, as the meshes are).
Then (20 December, the next session; that soak replayed on the Mac, each part of the floor's tick timed): three
kinds of long frame. Each loop's top: level 1 cut from rung 0's ~490 tiles (10 to 17 ms on the Mac; its rings, a mesh
face each, are no quadratic, so every listed child is placed: ~20,000 to keep ~250). Each loop near n 13: rung 0 cut
again for the dive's coarse level drawn out to the sight (2 to 12 ms), its 300 to 540 faces then fitted to the surface
(4 to 16 ms, one face 20 ms where the chart's trees were cold): these are the headset's regular 19 to 26 ms ground
ticks. A dive's bottom (n 11 to 16): new parent sets of 6,000 and 18,000 tiles (levels 4 and 5, 22 to 50 ms), then level
5 cut again ten times a second at n 16 (the drone flies past the rung's slack each 0.1 s: 7 to 17 ms each). Correction:
the night before's "35 us a tile, per-face exact root placing" was wrong. Root placing is ~1 ms per 500 roots; the time
is the points (the smooth Darb torus is all border, so each point is a tree walk ending on a rough piece: 1 to 3 us a
point at levels 1 and 2, 0.15 us deeper). A cache of the last rough pieces was tried: no gain, a coarse level's points
each on a different piece. The headset took 1.7 to 3 times the Mac's time over the same cuts (85 and 109 ms at the
soak's dives where the Mac's replay of the same moments took 51 and 40).
Done (465529d): each parent's ring fitted as a quadratic (`keep::Ring`), a child placed only where its parent's ring
can't rule it out; a kept parent set known by being the same tiles before its exact identity, its children moved into
a new world in place. The n 16 recuts 177 to 59 ms in all over the replay's two dives, the longest 17.3 to 9.5 ms.
Done (bc7d2ce): parents' rings carried down from the rung above's (`Ring::carried()`: the parent's quadratic about the
child, off by what its guesses may be; a ring carried twice and too loose has its parent's placed again and carried
from), identity worked out only for a parent set of the same count. In the same moment, level 5's 18,233 rings 3.8 ms
carried against 22.5 placed, level 4's 6,084 1.0 against 9.8; in flight 55 of 55 cuts the same both ways. Replay of
110-230 s against 465529d: rung-cut ticks over 4 ms 24 to 19, 312 to 218 ms in all, the longest 51 to 27 ms (the
dives' level 5 cuts 36 and 47 to 19 and 22 ms).
Done (b97f548): a rung's faces take the fitted models of the same faces from the rungs before (`sub_ground::FaceModels`,
by level, face and root). The same replay with it on and off: face fits 192 to 78 ms in all, ticks with over 1.5 ms of
them 47 to 14, floor ticks over 2 ms 628 to 483 ms in all.
The headset's soak with these (20 December, 15 min of the yoyo on darb_torus_smooth_frames, tonight's build against
the night before's): seconds with a frame over 50 ms 10 to 3, over 80 ms 5 to 1 (the load), the rung cuts' most in a
worst frame 140 to 43 ms, seconds with over 20 ms of ground 82 to 52; SOAK PASS, the yoyo's longest 52 ms. Of the 314
seconds with a frame over 30 ms, 271 are the headset's pacing (scripts 2.3 ms, the GPU 6, then 26 ms waiting for the
display: one frame dropped; 296 the night before, the longest 78 to 43 ms; see "72 frames a second in the headset"),
40 the scripts (median 39 ms, most 51: the rung cuts as the dives change level, the items below).
The soak of 23 December (20 min, 135 rounds): in 2 of the 9 seconds with a tick over 18 ms, most of it wasn't the rung
cuts: 18 of 24 ms at 15 s, all 30 at 860 s. The same yoyo in the cloud has two causes for such, both mended (23
December) and not flown in the headset. Level 0's faces fitted to the surface, up to 260 in one tick near n 13, for a
level that strayed too far to be drawn from them anyway: now for half a millisecond a tick, the rest in the ticks after
(the most in a tick 17 to 45 ms a flight before, 1 ms after). And the smooth chart's old pieces, 60,000 nodes and
their leaves let go at once with its trees locked, in whichever thread came upon it: 33 to 63 ms, the frame's too in
one tick of some ten rounds; now freed on a thread of their own, under 0.2 ms.
The process's memory (20 December): Godot's count in the flight log never saw the engine's heap (b49d5b3: the whole
process's now, `process_mb`, the soak judged by its lows). Counted by where it's made (malloc_history, the Mac's
replays): 0.9 to 1.1 GB the engine's own. The smooth chart's shapes 360 MB, made in the first seconds (each child's
matrix was kept twice: d9550ff shares it, 299 to 172 MB); the supplier's exact trees growing 23 MB a minute without end
(d9550ff keeps two generations of 1,024: 225 MB to under 30 at 290 s, 8 ms of nodes worked out again in 300 s); the
chart's nodes and leaves 140 to 175 MB (their own cap). The swings are builds' working memory: four bar floors at once
(`level_bars`: 2.3 million corners as float64, 52 MB a build and half again while its vector grows), the near pieces
(165 to 300 MB), the rung cut's 57 MB, then held by the allocator (footprint 2.9 GB with 1.34 GB of it live). On the
Mac the swing (2.0 to 3.85 GB in seven seconds, 130 s into the soak's flight) comes with 53 to 98 ms frames in the
drawing (3.6 to 4 million triangles); the headset's peaks (2.0 GB) come with its rung-cut frames, no stalls of their
own.
Done (10bd246): a rung's children kept by their parents' rings too, not only by their faces' greatest stretch
(`Ring::child_reach()`: a child's reach from where its parent's trusted quadratic has it, by the quadratic's slope and
curve there; the parents cut by the most of it over their children). The faces' stretch had kept some 30 times the
tiles that reach a rung's window by their own rings (level 5 24,500 where ~50 reach, level 4 18,000, level 3 6,000),
every one a parent of the next cut. In the replay since: level 3 29 kept (25 reach), level 4 364, level 5 3,992 (315
parents, 15,000 children listed against 832 and 64,000; 2.7 ms); level 2 300 to 800 against 880 to 950; level 1 as
before. The soak's 110-230 s on the Mac against 30ba819: the worst frame's rung cuts 25 to 12 ms, a cut 1.54 to 0.90
ms on average, the worst scripts frame 39 to 25 ms. The engine's test (the smooth Darb torus's recorded asks, at the
flight's window of 1.5 child radii): never a tile cut_rung() doesn't keep, none left out whose own ring reaches the
window, from level 3 down 67 kept against 356 (51 reach; 356 against 356 with the bound off); the flat maps' cuts the
same to the bit. Pictures built against build-free at 8 moments in those levels (n 1 to 18): 0.01% apart at most;
16 dives each way, 0 over 2% (small pops 16 against 12, the same pops, 0 to 6 a dive either way). Tried and dropped:
a carried ring too loose to bound its children well (level 5's, carried twice: its children's reach 16 times their
own) placed again: 0.2 ms more a cut on average, and a 29 ms cut where there was none.
The headset's soak with it (20 December, 31 degrees at the start, against that morning's): the rung cuts' most in a
second's worst frame 43 to 31 ms, seconds with over 20 ms of them 51 to 50. SOAK FAIL by the yoyo's 8 frames over 60
ms, none of them rung cuts: 7 in one round at n 12 the GPU's (drawing 109 ms, the GPU 119; the frames' pieces 22,772
of 63,856 wanted, reach x0.39: no other soak drew more than 15,186), 1 the headset's wait for the display (scripts 1
ms). Two frames of 54 and 56 ms on the smooth chart's supplier (`below` in the map's tick): one waiting 37 ms for its
lock behind another thread's give ahead, one giving ahead 40 ms itself (`Map::asked()`).
That soak's flight replayed on the Mac, each part of a slow rung cut timed: over 300 s the cuts over 5 ms were level
1's (228 ms: 96 its new sets' rings, 132 placing children), level 2's (190: 125 rings), rung 0's (124), little else.
Level 1 is cut from rung 0's plain cut, so no rung above carries its rings, and level 2's rung above is level 0's,
whose rings are no quadratic: both placed every ring of each new set, and level 1 every child it listed. No new set
was a set seen before, but its tiles were: 0 to 3% in the set just before, 46 to 48% in the last four, 53 to 62% in
any. Tried and not it: cut_levels()' parent trim (to the window and 4 parent pads) for the children's cut too: the
parents listed 185 to 175, the trim itself 6 to 13 ms.
Done (e8c615a): a new set takes the rings of the tiles a held set at its level had, with their children's places,
moved into today's world (`Children::of()`'s `before`, tiles known by `Kept::identity_of()`), asked only where the
rung above carries fewer than half its rings; the host holds 4 sets a level, the last and those most of whose rings
weren't carried from the rung above. The same replay timed: level 1's slow cuts 228 to 43 ms in all (the longest 35
to 14), level 2's 190 to 39 (23 to 9). Untimed, against 10bd246: the worst frame's rung cuts 34 to 12 ms, a cut 0.82
to 0.65 ms on average, the worst scripts frame 38 to 27 ms. Checked: the engine's test (the flat maps and the smooth
Darb torus: in the same world the same rings and rung to the bit, no ring placed; from a set in another world, the
same tiles), and in flight both ways, the same tiles and window in 152 of 152 cuts (54 with children taken).
Pictures built against build-free at the same 16 moments as 10bd246's (n 1 to 18): 0.06% apart at most (0.04 then).
The slow dives (builds 4 times slow), 16 each way back to back: 0 over 2% either way; small pops (1.0 to 1.4% of the
picture in a frame) 24 in 11 dives against 19 in 8 for 10bd246 (30 and 16 in the runs before), more of them early in
the dive (loops 35 to 69), where these cuts change: the tiles cut are the same both ways in flight, so likely their
timing (the main thread's cuts shorter, the slow builds landing at other frames); to watch in the suite's dives.
The headset's soak with e8c615a (20 December, 38 degrees at the start, against 10bd246's that morning): seconds
whose worst frame had over 20 ms of rung cuts 50 to 8 (the most 31 to 30 ms), frames over 60 ms after the first
round 8 to 3, the longest 122 to 69 ms. SOAK FAIL still, by the yoyo's 3 (one round, 240 s): the GPU's 67 ms frame at
n 9 (drawing 65 ms, 1.6 million primitives; no pipeline compiled, video memory at no new high: neither of the stalls
in "Godot renderer stalls"), and the headset's own wait (44 ms, scripts 3 ms). Over 45 ms otherwise: a level's rung
cut at n 4 (28 ms) with the point below (11 ms), and at n 16 the floor's tick 44 ms of which the rung cuts 9 (the
patches' 214,944 near triangles drawn, 21,850 near cuts tried: to time on the Mac).
Rung 0's cut in a shallow world now takes level 0's tiles' places from those it placed before (held across loops,
moved into the new world: sub_ground::cut_zero()): the first 300 s of the 01:08 soak replayed on the Mac, flown
held, as before, as before, held, rung 0's 100 cuts 119, 192, 213 and 145 ms in all, the longest 9.3, 12.3, 15.6
and 9.8 ms; checked in flight against a cut from scratch on 5 maps, 280 cuts, the same tiles every time. What's left
of it is each face's own work (every face near the drone has one level-0 tile on the smooth Darb torus): its root
placed, its model and its sides (of 100 cuts' ~120 ms: 29, 25 and 14). Those could be held by face too, if rung 0
still shows in the headset. The headset's soak with it (20 December, 35 degrees at the start, against e8c615a's):
seconds whose worst frame had over 20 ms of rung cuts 8 to 7 (the most 29.8 to 27.6 ms), a cut 1.01 to 0.87 ms on
average: a little better, within a soak's spread. SOAK FAIL by 2 frames, neither the floor's: the GPU's 59 ms at n 10
(drawing 50 ms, 1.4 million primitives, as e8c615a's 67 ms at n 9) and the renderer's turn 58 ms at n 5 with the GPU
at 8.8 (no pipeline compiled, video memory 404 MB, under its high of 415: neither of the stalls in "Godot renderer
stalls" so far named; an upload's staging or a mesh read back are the suspects, or the GPU's own frame read a frame
late: "72 frames a second in the headset" has what's known of it). The floor's longest frame 56 ms at
n 5 (rung cuts 26, the point below 7).
The smooth chart's supplier (20 December, 749226d): the frame's questions now give only what they asked for, and a
build's give ahead lets go of the supplier between splits (the frame waits for one split's making at most). On the
Mac, c575d49's soak replayed at 1060 and 180 s, interleaved: the frame's giving 95 to 18-24 ms and 65-71 to 9-10, the
most of a tick 6-17 to 1.4-6.4 ms; the slow dives the same both ways. In the headset (the 1060 s replay, c575d49 and
749226d by turns, twice, 30 to 37 degrees): the frame's giving 155 and 172 ms to 39 and 28, the most of a tick 13.8
and 23.7 to 6.3 and 1.9 ms, its waits for the lock 8.6 and 8.6 to 5.6 and 0.2 ms.
Let go between splits it was taken straight back by the builder that had it, though (the code review of 22 December):
since 25 December the frame's turn is always the next (`turns.rs`). On the smooth Darb torus's deep build, a second
thread asking every 3 ms waited 40 ms at most with one builder and 46 with three, and 0.9 and 1.1 now (the cloud); the
builds as fast. And its old nodes are freed off the lock: 403 of them held it for 68 ms, about once in 80 s of dives and
climbs over that map (none in a straight dive of three minutes), 0.08 now.
The n 16 recuts (20 December, a replay's rung cuts by the world's level, 5a23181): the soak's 110 to 230 s on the Mac
(14 dives, the Mac's thermal state nominal), 121 ticks cut rungs at n 16, 17.9 ms in all, the longest 0.4 ms: the
rings' work above took them. The longest cuts there now: n 2 17 ms and n 1 10 (level 1 at the loops' top), n 7 10.
The builds' working memory (20 December, bbb9be6): the Mac's 40 to 95 ms renderer's turns at a dive's bottom (the
soak's 134 to 137 s) are the Mac's memory compressor, not the drawing (the 80 ms one drew 1.2 million triangles): with
some 60 MB free it compressed 120,000 to 170,000 pages a second (`vm_stat` beside the replay) as the process went 1.8
to 2.8 GB in a second. The swing is the engine's heap (vmmap: 1.3 GB live at its top, 0.66 at its low), mostly the
bars' builds: a level's 2 million corners put on the surface in one call (Job::place(), its arrays and the chart's
steps ~250 MB a build). Done: they're placed 65,536 at a time (`PLACE_BATCH`, the same points). The soak's 120 to 150 s
by turns with 749226d, twice: the process's most 3.0 to 2.6-2.7 GB, the compressor's work 8-9 to 4.6-5.0 GB, the
longest turns 27 and 77 to 14 and 26 ms; builds as fast; slow dives the same (Darb 0 of 8 both, the triangles monkey 4
of 8 against 3). The headset's long turns don't follow its kernel's reclaim ("72 frames a second in the headset").
Left, in the order worth doing: the rest of the swing (the largest second's change still 650 to 780 MB on the Mac,
its longest turns 14 and 26 ms now). Counted again by where it's made (bbb9be6): the footprint's swing is now more
the allocator's freed pages than live blocks (at a footprint of 1.9 GB 855 MB live, at 1.4 GB 986 MB: the freed
pages of the builds' many small blocks stay dirty till the system takes them back, and the compressor squeezes them
as if they were data). What churns them: each bar piece's corners and places in vectors of its own (half a million
small blocks from clip()), the near cut's tables (near::new 56 MB), the bars' corners as float64 grown as they come;
pieces kept inline or a worker's vectors kept for its next build would leave fewer. Seen
once: the 3D frames' part 83 ms in one replay (27 s in), not in the 22 others; the GPU's 7 frames at n 12 above.
The Mac's replays of the e8c615a soak's flight: its heaviest rung cuts come at the same 4 moments late in it (525,
543, 629 and 645 s, at n 3 to 5) in every build back to b5eb27d, and how long they take is the Mac's state more than
the code's. Its 480 to 660 s from a cool Mac (20 December, 19:25 to 19:44): c575d49 twice 10 and 16 ms at most,
d9550ff 22, b5eb27d 188 (before the rung cuts of 19 and 20 December); the whole flight from a cool Mac, c575d49: 44 ms
at 629 s, 3 frames over 20 (the Mac's thermal state, logged beside it, at "fair" from its third minute, never
"serious"); the same replays on 20 December's afternoon, after a day of builds and replays on this fanless Mac: 71 to
88 ms whole and 84 to 134 in the window, c575d49 and e8c615a alike. The headset flying it had none over 31 ms. Not a
late or a separate cost, then: the flight's heaviest rung cuts, which the work above is about. The soak's n 16 frame
of 44 ms didn't come again in it (scripts 17.9 ms at most there).
22 December, the worlds' places each tick: every world that anything drawn was built in is placed in today's at the
tick's start, a dive leaves one a loop, and a world's text is as long as the dive is deep. The tick copied every
text into a list first and `Places` found each in an ordered map, comparing it with a dozen others alike a long way
in: by a sampling profiler on the frame's thread in a 32 heights a second dive down the Penrose plane (without a
screen on a Linux machine held to three cores, at the headset's ceilings, with the surface builds from the last
build's cells so the dive doesn't stall), 0.26 ms a frame of copies and 0.08 of looking up 950 levels down, 0.99
and 0.92 at 2,540, of a tick of 3.0 and 6.0 ms of processor time. Now none copied (`sub_tick.rs`, `cell_floor.rs`)
and the places found by the text's hash (`below/places.rs`); the same places, in the same order. That dive after
its first 4 s, old and new by turns, two each: the tick 10.3 and 10.3 ms against 11.3 and 12.0 (the floor's engine
tick 2.6 and 2.7 against 3.6 and 3.9), 67.0 and 68.5 frames a second against 61.8 and 65.3; the Penrose monkey,
1,000 levels down, not told apart (61.2 and 63.3 against 61.7 and 62.1). Not yet flown on the Mac or in the
headset. Left there, by the same profile: a level's rungs cut whole in the frame it arrives in (`keep_rungs`: 0.9
to 1.8 ms a frame on the plane at one level a frame, 5 to 6 ms in the one frame on the Penrose monkey), and memory
asked for and given back, 1.1 to 2.5 ms a frame wherever it's done.
Origin: the main thread found bound by the headset's fast dive, 12 December (the rung cuts timed 15 December); the
supplier waits, the n 16 recuts and the builds' working memory by the soak's frame timing and memory count, 20
December; the Mac replay's late rung cuts by the Mac's long replay, 20 December (not a regression: the same moments
in every build back to b5eb27d, their length the Mac's state's).
Last checked: 2026-12-26, c8acd601 in the headset: the Penrose plane's dives as above. 2026-12-21,
64bf0f5: the headset's soak (15 minutes on the smooth Darb torus, 43 degrees at its start)
the scripts' longest 39 ms, the renderer's turn's 27, no frame over 60 ms after the first round; a dive's surface
builds half as long since (64bf0f5: a smooth chart keeps its exact points for every world, 401 to 198 ms for a 33-loop
dive's; e47d24a: each exact point worked out once, in lowest terms, 18% less). 2026-12-20, bbb9be6: the builds'
working memory and the n 16 recuts measured on the Mac as above, the supplier's change in the headset as above; rung 0
timed as above, the late replay cuts measured again from a cool Mac; the headset's soak of c575d49 as above (SOAK FAIL
by 2 frames, both the renderer's; the rung cuts' seconds over 20 ms 7).

### [~] The far-off frames' builder can't keep up with a fast dive

A level of the frames grown past the pieces' reach is handed to the far-off frames, one mesh a level, built on
their own thread, a build at a time; until its first window lands it stays drawn as pieces, outside their budget
(`Frames::tick()`'s sinking). With the surface builds' fix a fast dive passes 40 levels a second on the smooth
triangles monkey, and the builder had no time left (three cores without a screen, the headset's ceilings: 77% of a
core, 11 builds a second, each of some 9 levels): a new level waited 0.16 s for its window, 6.5 of them at any
time, and the frames drew 27 levels for main's 20, 14,800 pieces for a ceiling of 11,800. In the headset the same
map drew 25.7 levels for 20.7 and ran 64.9 frames a second for 69.2, the difference its GPU's; on the Mac 26 to 34
levels for 20 to 23, under 59 frames a second 10 to 27 s of a 30 s dive.
Asking for the windows sooner doesn't help, tried three ways and taken out again (asked ahead of the dive: 17 to 32
levels waiting for 6.5, the wait feeding its own lead; the new levels on a thread of their own: 6.5 for 7.0; both:
10.5 for 7.3): the builder is what's short.
Two fifths of its time were greatest common divisors: every sum, product and quotient of its exact fractions
brought to lowest terms, numbers a thousand digits long (an exact point's last division, `giant_piece()`'s exact
camera, the camera's offset from a piece). They are now fractions never brought to lowest terms (dashu's Relaxed,
as the plain surface's corners already were): only floats rounded once from them and comparisons come out, the
same for the same value. And the gap between two points of a level, whose denominators are then the same but for
their halves, is taken over the larger alone (`scaled_gap()`: three products of numbers that long were three
tenths of what was left). Nothing drawn changes: the old code kept beside the new in a build of its own and every
level's faces compared bit for bit, two 30 s dives on the smooth triangles monkey and the smooth knot (3,500
levels, 44.6 million numbers, none differing; a level worked out in 3.7 ms for 10.4 and 2.6 for 8.5). By turns on
the surface builds' fix, two dives a side: the triangles monkey draws 22.2 and 22.6 of the frames' levels for 26.6
and 26.5 (12,400 and 12,600 pieces for 14,900 and 14,800), the knot 21.3 and 21.3 for 23.4 and 23.6 (10,800 for
11,900); the builder makes 27 to 34 builds a second for 11 to 15, in 39 to 59% of a core for 73 to 78%. The
tick's own time is 0.3 ms more on both (3.3 for 3.05 ms, 2.6 for 2.3: more builds land a second), and the
process's memory at the dive's end 5 to 7% more (904 and 928 MB for 852 and 878; 688 and 742 for 668 and 671; not
explained, the dives 2% deeper). The two Penrose maps and the smooth Darb torus, whose far-off pieces are nearly
all worked out in floats: the same within a dive's spread.
A smooth chart's kept exact points (`Smooth::exact_point_kept()`, 16,384 of them, one lock for all threads) were
all freed with the store locked when it was full, 32 ms deep down, and the frame's own search of the point below
waited behind it: 0.3 ms of work in steps of 12 to 34 ms, on main too. They're now freed on a thread of their own.
Both against bc378bd by turns, four dives a side (three cores, no screen), seconds with a frame over 25 ms: the knot
24 to 1 of 106, the triangles monkey 23 to 1; on two cores, two dives a side, 11 to 2 and 10 to 6 of 53. Memory at
equal depth: the monkey 1 to 5% more, the knot 4 to 10%, 1 to 3% with the allocator held to one pool (to 700 levels).
On the Mac (24 December, three dives a side, c8455cb against this with the points freed two at a time) nothing shows
but the knot's longest frame, 19 to 26 ms for 19 to 30: 116.8 frames a second for 116.0 on the monkey, and memory up
to 27% more on the knot at 1,000 levels: that store stayed three quarters full on average for half. Freeing them at
once, as main did, isn't flown there.
On 31 December greatest common divisors were a fifth of all processor time again, on the smooth Penrose monkey: the
offsets of the builds' corners (`offset_of()`), of the levels' roots and of a face's corners were still brought to lowest
terms at each step. Now they aren't, and a shared power of two is told by its last digits. Dives of 20 s at 32 heights a
second there, three cores, by turns: under *The frames behind a fast dive*.
Still open: the triangles monkey draws 22 levels where a dive at main's speed draws 20.4. What's left of the
builder's time is spread: the pieces cut exactly (28%), a level's keys near the camera (24%), the exact points
(17%), the vertices' sizes (15%). And whether a limit on the dive's speed is wanted at all is the user's.
Origin: found 22 December 2026, by the headset's and the Mac's dives of the surface builds' fix (pull request 33)
and a sampling profile of the far-off frames' thread.
Last checked: 2026-12-22, 77b3169: the comparison and the dives above, without a screen on a Linux machine, on
77b3169 with the surface builds' fix (f9fcee9) merged in; 2026-12-24, bc378bd: the long
frames' dives above, in the cloud; 2026-12-31, 90e3f53 with the change above. Not flown in the headset.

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
the map pass: a rung cut that long comes about one dive in six. Again that evening (46 degrees at the start): SOAK
FAIL, 34 frames over 60 ms after the first round, the longest 150 ms, all rung cuts; the misses' mend since (above).
Again that night, after it (47 degrees at the start): SOAK FAIL, 35 frames over 60 ms, two of 1.4 and 2.6 s (rung
cuts listing a big parent's every child: mended since, above), the display at 90 Hz and half rate 178 s (the heat).
The soak again in the headset says.

The GPU's work closed (16 December, the user: their own flights the finish line, not the 16x test dive; the returns
small now). Their six recent flights' busiest 120 s replayed in the headset at 2x: Earth 72.0, the smooth knot 71.8, the
strapwork torus 71.6, ico triangles 71.2, the smooth Darb torus 70.9 (1 second or none under 65 each); the Penrose
monkey 62.3 to 68.6 (18 of 117 under 65) by 72b406b and 5849da8. Their flights of 16 December evening (2b34ad4, the
headset hot from a suite): the strapwork torus 71.2 (12 of 297 under 65), the smooth Darb torus 71.6 (1 of 100), the
smooth monkey 69.1 at 72 Hz (124 of 699 under 65; 203 s at 90 Hz, the thermal guard). Taken up only where the user's
flights show them, in this order (those that draw less or change the look only after every bug, the user's order of 21
December):
- The stencil floor's price at the Penrose monkey's slow seconds (17 December, the user's choice, kept: their other
  flights' frame rates the same): 11.5 ms of GPU a frame against 10.8 with the levels pushed apart in depth, 68
  frames a second against 71 at the held moment, 65.9 against 67.8 over the flight's busiest minute (a level that
  reads and writes the stencil is filled in and refused pixel by pixel, where the GPU's coarse depth test dropped a
  hidden level's parts whole). Not yet tried: the levels' fog worked out at their corners (the fog is 0.6 ms there);
  the surface's depth pass drawn first of the solid things, not last (`surface_node()`'s 127), so frames behind the
  floor are dropped before they're lit: little to gain on the smooth monkey (24 December, in the cloud: 24 views at the
  73 and 36 s moments of the user's flight, the same picture to the pixel, and the surface covers frames in 0 to 8% of
  it), so only a segment of `tests/xr_gpu.gd` ("surface first") for when it next runs in the headset. The levels
  themselves are drawn nearest first on every map since 17 December (b4459a6a; `tests/floor_order.gd` on the smooth
  monkey: 600 frames, none out of order).
- The Penrose monkey's GPU at its slow seconds, 13 to 15 ms: its near cuts 1.6 ms; the floor's look (matcap) a
  corner, not a fragment, ~1 ms before 72b406b (changes the shading a little: the user's eye first); Piece Size
  coarser in the headset (the user's call).
- The frames' level nodes moved through the RenderingServer, not as Godot's nodes: set aside (25 December). It was ~2 ms
  of the headset's main thread where a dive is CPU-bound (frozen for a test: the Penrose plane's 16x dive 47 to 52-60
  frames a second), with ~270 chunks moved a frame there and 135 on the smooth Darb torus. With one group of pieces a
  kind and level (`--frames-grid=1`) 30 and 16 are: in the cloud 0.35 ms a frame of placing and moving them to 0.07 on
  the plane, 0.19 to 0.05 on the torus, so 0.3 ms at the most is left in the headset. Godot's separate render thread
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
section 2's work.
The headset's thermal guard: run hot, it puts the display at 90 Hz and holds the app to 45 till it cools ("thermal
state 2", "+fps2"; asking for 72 again does nothing; `flight_report.py` names it). The user's Penrose monkey flight
of 14 December spent 343 of 562 s so, flown minutes after a 2.5 h headset battery: let it cool after a battery
before handing it back.

Long frames that aren't the scripts' (looked into 19 December). The flight log now cuts every frame in four: its
scripts, from them to the drawing (Godot's own work after the nodes: a canvas redrawn, nodes freed), the renderer's
turn, and the wait for the next frame, with each second's longest of each, its longest frame's clock time and the
pipelines compiled (`flight_report.py`; `tests/xr_turn.gd` cuts the renderer's turn about the viewport, by hand).
What the 30 to 57 ms frames were:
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
- A pipeline compiled at a draw: a long frame the first times after an install (0.1 to 0.35 s; `docs/pitfalls.md`),
  mended for the surface maps (`first_draws.rs`).

The headset's dynamic resolution (found 19 December, behind the Earth's sky standing beside the globe): the vendors
plugin's `xr/openxr/extensions/meta/dynamic_resolution` is on by default, and the headset's system has each eye drawn
into a part of its 1680 x 1760 picture, as small as it asks for by the GPU's load: 88% each way at the Earth's light
start on a cool headset (78% of the pixels), how small on a heavy map not measured (no call gives it: measured by a
shader's color, `SCREEN_UV` over the quad's own place). Every frame rate measured in the headset so far rode on it.
With it off (a test build, the same hour, 45 degrees): the fast dive 50.1 to 33.0 frames a second on
`plane_penrose_frames`, 61.1 to 42.9 on `monkey_triangles_smooth`. So it stays on; what's open: how small the
picture gets on the heavy maps (their sharpness is the system's choice, and a GPU saving shows as a sharper picture
before it shows as frames); no panel switch for it, left to the system (the user's call, 21 December). Under it
Godot 4.7's `SCREEN_UV` and `VIEWPORT_SIZE` still count across the whole picture: nothing is placed by them any more
(the sky was the one); the sphere maps' pixel size (`er_view()`) and the scene maps' line widths are a pixel of the
whole picture's, so some 12% finer than drawn.
Origin: the soak's long frames found by the soak, 17 December; the GPU's frames deep in a dive by the soak, 20
December; the renderer's turn of 58 ms at n 5 found by c575d49's soak, 20 December, and there before it (below: the
day before's e8c615a has it as often; not bisected further back, as the log before 3d76fb4 can't tell it from the
GPU's) (first seen in c575d49's soak, in none of the 7 soaks since 19 December, when the log first split a frame into its parts; in
1 of 6 replays of that soak's 545 to 605 s in the headset, 49 ms beside a GPU of 14 at n 15, on the log before
3d76fb4). A frame's GPU time reaches the log frames late, so the log now keeps the readings of the 5 frames after the
second's longest (3d76fb4). In 6 replays of that stretch with them (c575d49's build, 20 December 23:09 to 23:19, 40
to 43 degrees), 3 had a turn of 47 to 56 ms with every reading 12 to 17 ms (the frame's and the 5 after), all 28 to 30
s in (n 12 to 16: the soak's 573 to 575 s, where its 58 ms came): the renderer's own, then. Not a pipeline compiled,
no floor upload that second (2 near surfaces swapped, as in the rides without it); the headset's memory reclaimed hard
in one of the 3 (kswapd 93,000 pages a second, 680 MB free) and harder in a ride with none (direct reclaim, swapping
out): not memory pressure alone. The other long turns there (45 to 60 ms at n 6 and 7, 26 s in, every ride) have the
GPU as long. The same stretch by turns, 6 rides each (21 December 01:46 to 02:03, 32 to 45 degrees): e8c615a's build
2 of 6 (66.6 and 64.5 ms, the GPU's 11 to 17, 32 s in), c575d49's 1 of 6 (46.9 ms, the GPU's 11 to 14): not a
regression of 20 December's work.) The fast dives under 65 found by the battery's fast dives, 11 December.
Last checked: 2027-01-01, 77f4ed9, in the headset at 47 degrees: 30 s dives at 16 and 32 heights a second, 71.9 and 71.6
frames a second on the Penrose monkey, 71.9 and 71.7 on the Penrose plane, the longest frame 29 ms. Before it
2026-12-21, 64bf0f5: the headset's soak in the suite (43 degrees at its start, 46 at the pilots' end):
SOAK PASS, YOYO PASS, no frame over 60 ms after the first round, the longest 51 ms, 71.3 frames a second on average,
11 of 1,163 s under 65 (the first to pass since the soak judges its rounds). The battery's fast dives (16 and 32
heights a second): 72 on the flat Darb maps, 70.1 to 71.5 on the knot, the smooth monkey, the smooth Darb torus and
`plane_2x2_strapwork` (the strapwork torus 71.4 and 68.8); under 65 for most of the dive on the Penrose plane (58.0
and 56.8), `ico_triangles` (64.0 and 62.1), the triangles monkey (64.2 and 62.8), `plane_2x2_triangles` (62.2 both;
62.5 and 63.4 at e8c615a) and the Penrose monkey (62.9 and 63.6, 12 and 16 of 27 s; 65.6 and 65.2 at e8c615a; 65.1 and
64.6 at 383010a, the smooth Darb torus 71.0 and 70.4 there). The 12 headset replays by turns as in the Origin line
(e8c615a 2 of 6, c575d49 1 of 6); 2026-12-20: the 6 headset replays with the GPU's late readings as in the Origin line
(c575d49's build), and 6 before them on the log before 3d76fb4 (40 to 45 degrees); before them, c575d49: the headset's
soak (35 degrees at its start, 46 at its end) SOAK FAIL by 2 frames over 60 ms after the first round, both the
renderer's (the GPU's 59 ms at n 10; the renderer's turn 58 ms at n 5: under "The headset's main thread in fast
dives"); e8c615a's that morning by 3 (the GPU's 67 ms at n 9, a display wait of 44 ms, a floor tick of 44 ms):
present. Its frames a second 71.5 on average, 5 of 1,150 s under 65. The battery's fast dives (e8c615a; 16 and 32
heights a second): 72 on the Darb maps, 69 to 72 on the knot, the smooth monkey and the strapwork torus; under 65 for
most of the dive on the Penrose plane (53.8 to 53.9), `ico_triangles` (61.9 to 63.7), the triangles monkey (63.6 to
64.2) and the Penrose monkey (65.2 to 65.6, 8 and 10 of 27 s).

### [~] Three scene maps under 72 frames a second in the headset

Six were: flown there on 27 December 2026 at 549b18a, each one's second dive on average, 37, 41, 43, 54, 57 and 57
frames a second, where ten others hold 71.5 to 72. By the triangles in the view that the graphics chip puts in its bins,
worked out in the cloud over six moments of the same dive: 0.93 to 2.35 million in the six, up to 0.81 in those that
hold 72. Mended for all scenes of over a million triangles (`crates/godot/src/scene/seen.rs`: far sides, what's behind
walls, copies lying in one place): 0.35 to 0.80 now. Left:
- Flown there again with it on 27 December (78fda3d), in the same order: 67, 71, 60, 63, 72 and 71 frames a second. The
  three at 60 to 67 are over the graphics chip's time only at the dive's end: 12.6 to 15.1 ms of some 11.5.
- What costs it there is triangles (1 January 2027, 77f4ed9, 45 degrees, `tests/xr_scene_gpu.gd`: held 5 s into the
  dive, one thing changed at a time; GPU ms a frame, in the order 67, 63 and 60 above): 14.4, 16.3 and 18.2 as flown;
  13.4, 12.3 and 15.2 with no outlines; 14.1, 14.7 and 16.6 in plain colors; 14.2, 14.4 and 16.2 with no smoothed
  edges. The order they're drawn in, by size or nearness, changes nothing, so a patch for that is dropped.
- The one at 63: its outlines now have coarser levels of their own (a flat shape's own wait till its shading may go
  smooth, which a black line doesn't need): 1.51 million triangles sent for 2.08 and 0.56 in the bins for 0.80, 125
  pixels of 22 million changed, 86 MB more of graphics memory. In 12 other big scenes 0 to 11% fewer triangles, at most
  590 pixels of 15 million changed. Flown in the headset with it (1 January, 6efb29d, 36 to 41 degrees), the test's dive
  went another way and was held where there's twice as much to draw: 52 to 54 frames a second, 18.3 to 19.0 ms, and 72
  with far coarser levels. By the cloud, at both places and looking any way round, the mend sends 30 to 36% fewer
  triangles where there are many (1.65 million for 2.35 where it was held before, 2.95 for some 4.4 there), so without
  it that place would be slower yet. Coarser ones from nearer by show. The test dives the same way each time now.
- The other two are fine lattices (36 of 49,152 faces, a net of 983,040) that lose a third to a half of their area at the
  first coarser level: fewer triangles would change how they look from afar, the user's to say.
- Since 2 January 2027 only the groups of a big mesh's triangles that some eye may see are sent (`scene/groups.rs`). A
  second or two into the dive, millions sent for one eye, in the order 67, 63 and 60 above: 1.72 to 0.65, 1.78 to 1.25
  and 2.66 to 1.65. Those in the bins are as many as before, and the picture's the same. **To do:** the headset: what it
  saves there, by the logs of 1 January some 2 ms for a million, and whether the writes cost a frame in a quick flip
  (up to 3 MB in the first one, in the cloud's count).
Origin: there since the maps are (found by the first headset flights of them, 27 December 2026).
Last checked: 2027-01-01, 6efb29d in the headset (the one at 63), 77f4ed9 (the other two), as above.

### [~] What's outside the view not drawn: the frames and the floor's built levels done, to look at in the headset

Godot drops what's outside the view an object at a time, and the frames' chunks and the floor's levels all surround
the drone: on the smooth monkey (the user's flight of 16 December, replayed held in the cloud) 47 to 77% of the
frames' triangles drawn and 68 to 70% of the floor's are wholly outside a view as wide as both of the headset's eyes.
In the headset (22 December, a test script that left them out of a held view, `/mnt/project-files/hidden-count/`):
the 36 s moment 51.0 frames a second as flown, 57.4 with the frames outside left out, 60.0 with the floor's, 69.3
with both; the 73 s moment 54.9, 57.5, 71.2, 72.0 (a copy of the floor drawn whole, the control: 50.9 and 55.0).
- The frames, built (`frames/view.rs`): each chunk sends Godot only the pieces in the view, with a margin (4 degrees,
  more as the view turns, and what the choosing allows itself before it's made again); the host says where the eyes
  are last in each frame (`main.gd` `frames_look()`, both eyes' in the headset: `xr.gd` `eyes()`), and
  `--frames-whole` draws everything as before. The picture is the same: `tests/frames_view.gd`, 439 views of a still
  drone each drawn both ways, 0 pixels differing, at the 36, 73 and 182 s moments and at three maps' starts; flown
  dives checked a piece at a time every frame (`--flight=`), nothing in a view not drawn. Facing the way the drone
  flew, 252,000 of the 36 s moment's 1.98 million triangles aren't drawn, 83,000 of the 73 s moment's 1.70, 124,000
  of the 182 s moment's 1.12 (about half of what an exact choice would leave out: the margins and the pieces' balls
  cost the rest; to tune against the headset's numbers). The choosing: 0.26 to 0.31 ms a frame in the cloud with the
  view turned every frame, 0.27 to 0.36 in flown dives with the camera looking about (a sudden turn about once a
  second), where 30 to 38 chunks a frame are sent to Godot against the 25 the dive's own writes send. **To do:** the headset (its two eyes' view comes from OpenXR and nothing in the cloud runs it: first
  that `frames_view_stats()` shows pieces left out there, then the 36 and 73 s moments with and without
  `--frames-whole`: frames a second, GPU time, and the scripts' time, where the chunks sent again show); the Mac's
  run of the two tests and a flight each way.
- The floor's built levels, built (`floor_view.rs`, `mesh_data.rs`'s `finish_pieces()`): the builder's thread lays a
  level's polygons in pieces of up to 512 triangles near each other, each one run of its surface's indices, and each
  frame the runs of the pieces outside the view (the frames' margin and lead, and eyes) are written over with one
  corner, so the GPU drops their triangles. The level stays one object. Blanked against everything drawn: 0 pixels
  differ in 439 views in a window and 30 in the stand-in headset's two eyes (`tests/frames_view.gd`), and nothing in
  an eye's own view is left out in five dives. Against the polygons in the order they were built in, as before
  (`--floor-both`), 1 pixel a view differs on average, 9 of 195,000 at the most: polygons overlap at a few places, and
  the first drawn wins the pixel (42 of 3.1 million in a large window). With the pattern on the monkey's eyes too, whose
  bars lie over the head's close behind them, up to 111 of 779,000 differ, more than most missing pieces would make (70
  in the middle of 97): since then the test holds the triangles themselves against each other, and fails a picture over
  300 in a million, 40 before. (On the Mac it failed at d57b819, the floor's shade off in 304 views: the test took a
  view's first picture with the light of the view before. With one floor drawn both times it found the same
  differences; mended 24 December.)
- In the headset (23 December, a trial of it, held; GPU ms a frame at 545 MHz, at 73 and 36 s): everything drawn 13.5
  and 14.0 (58 and 54 frames a second), blanked 11.2 and 12.5 (70 and 60), the view turned all round 11.2 and 12.5
  where everything drawn is 13.8 and 14.4; no floor at all 8.5 and 9.6. A blanked triangle costs nothing to be seen at
  73 s, 0.7 ms for 0.89 million at 36 s; writing 50 kB of indices a frame nothing, 150 kB up to 0.3 ms, 400 kB 0.6 to
  0.8. Cutting each level into some 25 objects shown or not, tried first, left it at 13.1 and 13.6: a draw call costs
  3 to 4 us there. This version there (dd6cdb0, at 73 s, by turns): 68.9 frames a second
  both times against 57.0 and 56.2 with `--floor-whole`, 11.4 ms against 13.9; no piece in an eye's view left out in a
  30 s dive. Its held pictures differed with the user's settings and not with the app's own: with Head Moves Drone on,
  the head's drift moved the drone and the test's cameras with it. In the stand-in headset 0.1 mm of drift does it, as
  much with everything drawn both times; the test now holds the drone, and 20 of 20 views are the same with that drift.
  **To do:** somebody watching for flicker in the headset, and the head turned in a pause (the frames were missing where
  it turned to, 22 to 23 December; `tests/paused_view.gd`). The Mac's run is clean (85d930d: `frames_view` and its
  floor, flight and slow ones, `paused_view`), and dives there on six maps are no quicker and no slower.
  Not laid in pieces: the map's own surface (62,000 triangles), the patches, a supertile map's floor.
  A substitution map's built levels are, and haven't been flown. The indices are kept in memory too, 7.5 MB at 73 s.
- The frames' choosing in dives: 0.57 to 0.72 ms a frame in the headset with the test's own check in it and its view
  spun about up to 120 degrees a second. In the cloud, 16 heights a second: 0.40 ms so, 0.30 without the check (now
  left out of the count), 0.09 with the view as the dive has it (`--steady`).

Origin: found by the count of 22 December (the pieces hidden by the body turned out few: 0 to 9%; those outside the
view many).
Last checked: 2026-12-24, 85d930d on the Mac, 3098127 on GitHub's (55 of 55 of the game's tests, on flat maps), and
with main's 067d5da in the cloud: 60 views, a dive, a pause; the headset at dd6cdb0, the
figures at 36 s a trial's (at most 512 kB blanked a frame there, 256 now).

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
- The smooth maps' slow builds, the frames' finest level a few seconds behind in their fastest dives. In the headset
  (30 s dives, the battery of 20 December at e8c615a): the smooth Darb torus 2.3 s behind at 16 heights a second and
  2.6 at 32 (0.26 of a level on average, at most 1), the Penrose monkey 1.7 and 2.4, the smooth monkey 1.0 and 1.3,
  the knot 1.0 and 1.1 (15 December: the Darb torus 4.3 and 4.9, the smooth monkey 1.4 and 2.2 to 2.7, the knot 0.9
  and 1.5 to 1.9); the Mac's Darb torus 0.6 to 1.3 s. The Darb torus's doesn't grow with speed: its frames'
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
- 19 December, the Mac's 32 heights a second dive on the smooth Darb torus (frames 0.9 s behind, 0.11 of a level on
  average; at 16, 0.9 and 0.08): the frames' level builder busy 96%, the laying 77% of it, nearly all
  `pieces_near` (girih.rs). Its parts summed through the dive (12 s in 1,300 calls): the copies' places and normals
  from the chart 41% (`Copies::new`: the normals' derivatives, `map_points`, the copies told apart), `finish()` 16%,
  the corners told apart (`distinct`) 13%, the rest 1 to 5% each; `relocated()` no longer counts (1%). Each level is
  laid about once in a fast dive, so keeping corners from one build to the next would save little: what's left is a
  second frames builder (two levels at once; the headset's cores shared with the plain surfaces' two) or many small
  cuts, either to be measured in the headset.
- 22 December, the game flown without a screen on a Linux machine held to three cores, at the headset's ceilings
  (its 32 heights a second dive there: 1.7 to 2.8 s behind, 263 to 278 loops down at 10 s and 406 to 423 at 30, as
  the headset's): the frames' builder is busy 24 to 35% there, not short of time. The lag is two things. The first
  3.5 s after the map appears, 1.0 to 2.0 s: the whole first level 0.66 to 0.69 s (14,680 corners placed on a chart
  nothing has visited), the next 0.12 to 0.40 s, one after another on the one builder, the early levels 5 to 7 built
  before levels 2 and 3 were. And 21 to 29 lapses of 3 to 58 ms through the rest, 0.5 to 0.85 s: the dive waits on
  the plain surface's builds (27 to 39 ms each at 50 loops, 685 to 780 ms at 400: exact corners from the map's top,
  `World::offset_at()`; 25 to 28 of them every 50 loops, their two builders 1.6 to 1.7 of the three cores), the
  drone stopped between two of them, and a stopped drone had no early levels: those built ahead were let go at each
  stop and wanted at the next step down. Now kept (`held()`: 4 s past a level's last tick among the early ones,
  unless the drone climbs). Dives by turns there, behind after the first 4 s: the smooth Darb torus 0.7 to 1.0 s
  before and 0.00 after (3 dives each; under `--build-slow=4`, 4.0 and 4.5 s before, 0.8 and 0.8 after), the
  Penrose monkey 1.8 and 0.1, the knot 1.0 and 0.0; the Darb torus's frames and the Penrose plane 0.0 to 0.1
  either way, the smooth Darb torus's slow dive 0.00 either way; the process's memory the same (within 40 MB of 1
  GB, run to run). On the Mac (22 December, merged with the reach's small steps): the smooth Darb torus 0.5 to 0.6 s
  behind after the first 4 s against 0.9 to 1.8, the longest frame after them 17 to 18 ms against 13 to 16, the
  frame rate the same. Not yet flown in the headset. Left: the start, tried two ways there. The levels
  with nothing built before any built again (the second level was built again, 0.32 s, before the third and fourth
  were built at all): no gain, 1.1 s behind in a 6 s dive either way (7 dives each), not in. A second frames
  builder (`--builders=2`): the smooth Darb torus's 6 s dive 0.6 to 1.2 s behind, 1.0 on average, against 0.9 to
  2.0 and 1.5 (10 dives each), the Penrose monkey 0.2 to 0.3 against 0.2 to 0.4, the knot, the Darb torus's frames
  and the Penrose plane the same, the 30 s dives as deep and nothing behind after the start either way; but the
  smooth Darb torus's longest frame after the first 4 s was 30 to 50 ms (3 dives) against 22 to 37 (6; three cores,
  nothing drawn), one second of 78 at 64 frames; and on the Mac the first 4 s were worse with it, 1.7 s behind
  against 1.3: `BUILDERS` stays 1.
  Also left: the plain surface's builds at depth, which pace the dive.
- 31 December, in the cloud on three cores, 20 s dives at 32 heights a second by turns, frames behind before and after
  the exact arithmetic of that day: the smooth Penrose monkey 5.5, 4.9 and 4.7 s and 2.4, 1.8 and 2.2 (0.67 and 0.25 of
  a level on average, the longest frame 34 to 35 ms and 19 to 29, 1,104 loops down and 1,267); the smooth Darb torus 1.0
  and 0.9 either way; the knot 0.1 either way, 1,194 to 1,241 loops down and 1,292 to 1,347. In 24 s dives after it the
  smooth monkey is 5.3 s behind, by 0.25 of a level on average and 1 at most, past 1,500 loops down.
- 1 January 2027, near a map's top (the user's flight of that day, climbing out and turning back in): a build of the
  second level looked for corners as far as its face's greatest stretch has them go, which a smooth Darb torus's face has
  at a point and is 5 times what it has elsewhere. It placed up to 25,000 corners, most of the torus, for 250 kept, 0.6 to
  1 s each in the headset, and the drone was past where each was for before it landed. Now a frames build on a smooth map
  looks as far as the sides round the drone go, and further if those found are longer (`sub_pieces::lay()`); the far-off
  levels look as they did, their windows having to be covered. And the count ("behind") now takes a level whose pieces
  are all out of the drone's reach as not built: figures before this day leave those out (1.1 s of some 5 in that flight).
  In the cloud on three cores by the new count, before and after: that flight's 35 s near the top 7.1 and 2.7 s, five
  turns back in of 1.5 s each 4 and 1 (`frames_turning_in.gd`), a 20 s dive at 32 heights a second 9.7 and 6.4.
  In the headset (2 January 2027, a946bf0, with the next line's change in, 38 °C): those turns 1.9 s of 7.5, and a 30 s
  dive at 32 heights a second 12.0 s of 30 by the new count (2.3 to 2.6 in December by the old one, which doesn't
  compare), 70 to 73 frames a second in both but for their first two seconds.
  Left: the cuts of levels 1 to 3 near the top, 40 to 95 ms each where the point below jumps across the torus.
- 2 January 2027, what was left of that in a slanting dive, on every map with frames: a level built before it's wanted was
  built round where the drone would be a build's time from then, not where it would be when the level's wanted, which
  `due()` tells and the game didn't read (the add-on does): a thousand of its cells off at 32 heights a second, so each
  was built again once wanted, a frame or more late. A sphere's levels weren't led at all. Now it's built there, and once
  more just before, should that have moved on by more than "margin". By the new count, in the cloud on three cores, 8 s of
  a slanting, turning dive at 16 heights a second (`frames_in_time.gd`, which dived straight down till then, where none of
  it shows): the Penrose plane 5.1 s behind and now 0.3, the cube sphere 4.0 and 0.0; slanting alone, the smooth Darb torus
  2.7 and 0.1. Some 11% more builds at 32 heights a second, 1% at 4.
- The add-on's the same way (its early levels the soonest between: add-on 939f1b3); its dive on the Darb torus with
  frames at 36 heights a second the same as before (it never outruns the range there).
Origin: found by the headset's fast dives, 10 December.
Last checked: 2026-12-21, 383010a: the headset battery's fast dives at 16 and 32 heights a second: the smooth Darb
torus 2.1 and 2.5 s behind (1.8 and 1.8 in the rerun at 383010a), the Penrose monkey 1.5 and 2.3 (the same then), the
smooth monkey 0.9 and 1.2, the knot 0.9 and 1.1: present, as 20 December's. 2026-12-31, 90e3f53 and that day's change on
it, in the cloud: as above. 2027-01-01, 77f4ed9 in the headset, a 30 s dive each: the Penrose monkey 0.5 and 1.2 s behind,
the Penrose plane 0.2 both, 71.6 to 71.9 frames a second, no second under 69.5. 2027-01-01, b40f201 and that day's change,
in the cloud: as above. 2027-01-02, 3690d9c and that day's change, in the cloud: as above; a946bf0 with both changes, in
the headset: as above.

### [~] Stutter at the top of the smooth Darb torus with frames, climbing out and turning back in

The user's headset flight of 1 January 2027 (15:06, 6efb29d, 42 degrees): climbing out past the map's top, 54 and then 66
frames a second for 72, the longest frame 53 ms, 46 of them the flight's own steps, which asked for the point below 10
times. Mended the same day: each asking looked at every face within 1.7 times the height, 1,800 of the map's 1,980,
where 70 come near enough to matter. Over that flight's own path on the Mac an asking took 1.03 ms and 5.4 at most, now
0.27 and 1.2 (`few_faces_are_looked_at_from_high_over_a_torus`).
Left: to be seen in the headset (the next joined session: that climb again, by hand or by a test). There were 23 to 30 ms
rung cuts at the top too ("The headset's main thread in fast dives"). The frames 1 s behind turning back in, their builds
640 and 1,030 ms, are mended ("The frames behind a fast dive in the headset"). No test flies it there: `xr_yoyo.gd` climbs back
to the height it started from and fails only frames over 60 ms, and nothing reads the headset's count of late pictures
(`VrApi`'s `Stale` in its log).
Origin: regression from b5a4a28 (25 December 2026), which has the point below look at the map's other folds.
Last checked: 2027-01-01, on the Mac: as above. In the headset 6efb29d, before it was mended.

### [ ] Two long frames on the smooth UV sphere with strapwork, the chart's points worked out in the frame

The same day's flight (15:17, 6efb29d, a headset at 56 degrees, its power saving on): frames of 57 ms (n 34, diving) and
97 ms (n 23, climbing), 50 and 77 ms of them the chart's exact points worked out for the frame itself (`give`, in the
floor's tick and the point below's), which was 1.9 to 6.3 ms at most in the replays of 20 December ("The headset's main
thread in fast dives", the smooth chart's supplier).
Origin: found by the user's flight, 1 January 2027.
Last checked: 2027-01-01, 6efb29d, in the headset: as above.

### [~] A fast dive held at the last surface build, deep down

A step of flight stops short of the map's own surface as it's drawn, by `SURFACE_OFF` (0.5%) of its distance from
where that surface was built (`crossing()`), so one build lets the drone down 200 times at most: at 16 heights a
second a build has to land every 0.33 s, at 32 every 0.17. A build walked each face from its top down to the drone
(`World::face_about()`: 95 cells looked at for every loop of depth, each corner an exact point of as many digits;
on the smooth Darb torus 400 loops down 38,000 cells and 0.7 to 0.9 s for some 500 polygons), so from about 200
loops down the dive came in steps, the drone held between two builds (14 to 19 of every 19 steps of flight stopped
by the drawn surface), and a 30 s dive at 32 heights a second went no deeper than one at 16. The flat maps' too,
further down (the Penrose plane 1,400 loops down: 15 to 20 loops a second of the 66 asked for).
- 22 December: a build starts from the cells the builder's last build reached (`World::face_about_from()`,
  `plain.rs`'s `Reached`), when that build's cube holds its own (a dive; a climb, a glide or a jump walks from the
  top as before, and so do a smooth chart's first 50 loops, in its float points). The same polygons in the same
  order (the engine's tests: a flat chart 36 levels down, the smooth Darb torus at 15 depths). The game flown
  without a screen on a Linux machine held to three cores, at the headset's ceilings, by turns with the build
  before, 30 s dives at 32 and at 16 heights a second:
  - The smooth Darb torus's builds: every one past the first 50 loops from the last one's cells, 41 to 63 ms at 300
    to 500 loops (the median; at most 150) and 122 to 152 at 900 to 1,050 (at most 300).
  - Loops down: the smooth Darb torus 1,022 to 1,048 (3 dives) and 913 to 917 against 417 to 420 and 428 to 437,
    the knot 1,093 and 902 against 374 and 373, the Penrose monkey 948 and 903 against 381 and 381, the Darb
    torus's frames 2,035 against 1,299 (at 32), the Penrose plane 2,327 and 1,802 against 1,405 and 1,354.
  - Frames behind after the first 4 s: 0.0 to 0.2 s either way, but for the 32 heights a second dives of the
    Penrose monkey, 1.3 s (0.1 before), and the Penrose plane, 0.8 (0.0); under `--build-slow=4` the smooth Darb
    torus 2.1 s, 563 loops down, against 1.9, 264 down.
  - Frames a second (nothing is drawn there: the frame's thread and the builders only). Down to the depth the
    build before reached: at 16 the same on every map (71.1 to 72.0 against 70.8 to 72.0), at 32 too (70.4 to
    72.0) but for the Penrose monkey, 64.3 through its 4 s there against 71.1. Deeper: the knot 71.7 and 71.8, the
    Darb torus's frames 72.0, the smooth Darb torus 70.0 to 71.0 at 16 and 68.8 to 69.5 at 32 (1 or 2 seconds of 19
    under 65, the longest frames 55 to 65 ms against 22 to 44), the Penrose plane 69.9 at 16 and 61.4 at 32 (12
    seconds of 19 under 65), the Penrose monkey 63.9 and 60.2 (7 of 19 and 17 of 21).
  - The process's memory at equal depth: the same (84 MB under to 42 over); at the dive's end 0.6 to 1.7 GB against
    0.5 to 1.0, by the depth.
  - Dives and climbs back (`xr_yoyo`, 300 loops down at 0.2 of the height a frame, 3 rounds, 4 runs each): the Darb
    torus's frames no frame over 26 ms either way (1 run each); the smooth Darb torus's frames over 60 ms after
    the first round 4, 0, 1 and 1 (the longest 137 ms) against 0, 0, 1 and 1 (81): not told apart there.
  - With the frame's turn at the supplier's lock as well (two commits not in main yet): the same. The smooth Darb
    torus 1,053 and 1,056 loops down at 32, 68.9 and 69.1 frames a second below today's depth, and 970 at 16,
    71.5; the Penrose monkey at 16, 65.4 below it; the dives and climbs 0, 1, 1 and 0 frames over 60 ms (74).
- Left, as measured then: a dive this fast asks more of the frame's thread, whose work for each loop
  grows with depth (11 to 13 ms of it a loop 200 to 350 loops down the Penrose monkey, 22 to 26 at 500 to 900: "The
  headset's main thread in fast dives"; the tick's time over the loops a second), and the process's memory grows with
  depth as it did (0.5 to 1.2 MB a loop), a dive now reaching in 30 s what took minutes. A walk from the top some
  1,050 loops down a smooth map (a jump there, a climb's first build) would pass `CELLS_MOST` by the count above and
  stop splitting, as before: not flown.
- 22 December: held no more, a full dive goes two to three times as fast as main's, and in the headset the two Penrose
  maps draw it at 38 to 53 frames a second (54 to 65 on main, whose dive stands still 44 to 66% of the time on the
  curved maps). At one pace the frames are as many as main's: the tick costs by the levels passed. So the dive eases
  off (`pace.rs`, the panel's Ease Fast Dives, on in the headset, off on the screen; `--pace=<ms>` for a test): the
  levels passed a second follow the tick's time, averaged, held to 5 ms. In the cloud with frames made as long as the
  headset's: 57 frames a second on both for 45 and 49, 27 levels a second for 36 on the Penrose monkey and 26 for 47
  on the flat map, no stand; the triangles monkey, the knot and the smooth Darb torus as fast as without; a dive at 8
  heights a second untouched.
- 23 December, the easing in the headset (32 heights a second, 30 s, two rounds by turns; a test's app that also held
  the floor's cut-ahead thread and the kept draw orders, 448b135): flat Penrose 59.5 and 58.5 frames a second, its
  least second 53, for 52.7 and 52.0 with the thread and no easing; the Penrose monkey 67.9 and 67.7, least 63, for
  61.0 and 61.2. No stand of a quarter second on any side. The easing by
  itself (6a185f3) drew the same, 58.0 and 58.3, 67.6 and 67.7, at 18 and 17 levels a second for the 27 and 25 with
  those two, the frame cutting 1,600 to 2,400 rungs itself. On the Mac against 3d3d576: 1.9 to 2.9 times as deep on
  five maps, 77 to 119 frames a second, no second under 59.
Origin: found by the timed dives on a Linux machine, 22 December (as old as the surface's cells; the headset's 16
and 32 heights a second dives both ended 401 to 406 loops down).
Last checked: 2026-12-23, 448b135 in the headset: the easing as above; 22 December, c8fc8fa with this change: the
dives above: present without it, gone with it down to some 1,000 loops (the smooth maps) there; the Mac as above.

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
meters higher in the mountains) is lifted before the frame is drawn (25 December: until then it was counted through
only if kept under it).
The drone is a point on every map that kept it off its surface by its size (the user's, 25 December: grown big in the
Menger sponge, it bounced from wall to wall): the solid fractals, the trees, the rooms, the sphere maps and the
Mandelbrot floor. Nearer than a near plane its own size would cut (0.23 of its meters, 2.3 in the headset), it keeps its
size and nothing beside its way holds it, and the camera is drawn smaller to fit (`Drone::fit_camera()`, over the
Earth too). `tests/point_drone.gd`. With Auto Scale on, what it flies at makes it smaller as it nears it, and never
stops it (the core's `near()`, 26 December: grown too big in a dive, it stood still till it was shrunk; the user's, in
the sponge; `tests/grown_dive.gd`). With it off it's stopped there (`bump()`): straighter on than 45 degrees it stops at
a wall, else it slides on; it doesn't stop in a hole over a hundred times too narrow (random pushes in the sponge found
ever smaller ones). Surface maps, the scenes, Blender and the dust (the Cantor Cubes, the Sierpinski, the Gem Galaxy)
never kept it off by its size, but a step through the surface put a drone grown too big back where it began, still in
midair till it was shrunk: there it goes on too, smaller as it nears what's ahead (`stop_at_surface()`, 26 December; the
add-on with the core's next release). To see in the
headset: a wall from nearer than 2.3 m, where the world now stays the size it was as the drone grows.
The add-on's Earth the same (add-on 939f1b3: `Tileset.step_meets_ground()`, `sphere.rest_clip_reach()`), checked
headless and by the same tile test; left, flown there with streamed tiles.
Mended (19 December): `deselect_through.gd`'s Earth (the made-up tiles), selected, a step of 1.5 times the
ground's distance, was told 70 to 180 m past the ground in 4 of 32 runs (one over the test's 1.2 times, its one FAIL),
though the drone stopped 5 m over it every time: the flight state's pose is the one shown, between the last two steps,
and the step had started where the test's own move put the drone, 432 m under the ground, before the floor took it
back out; it showed whenever the move's own frame was too short for a step. The first step after the host moves the
drone itself (`Features::hold()`: free flight, a jump) is now shown where it ended (the core's `held`; the add-on never
moves the core's drone so, nothing changes there). The regress line (sphere, Mandelbrot, Earth) 24 times since:
24 PASS, the Earth's stop 851 to 860 m down with the ground 857 to 865 away, none past.
Origin: found by the user's flight, 5 December (there before: no step was held short of auto scale's target; the
gamepad's 100 newtons made it reachable); the Earth's told-past step by `deselect_through.gd`, 19 December.
Last checked: 2026-12-21, 383010a: the Mac's regress `fast_approach` and `deselect_through` PASS (46 of 46, at 6d8f79e
too); left as above (the add-on's Earth flown with streamed tiles).

### [ ] Past 100 halvings, right by a corner on a smooth map's open edge, of a single face or of many

A sheet's own corner, say, of a single face. Toward it the ways along the edge and off it come together to one, so that
a step off the edge is 2^-50 of one along it 100 halvings down, and floats have no digits left to tell them apart: the
point below is a unit or more off the surface from some 110 on, and a floor takes 6 s to build at 120 and a minute at
130 (0.6 at 100). By a corner with one edge longer than the other the search ends at another point now and then, too
far off: 1 in 1,200 at 85, 20 at 90, 105 at 100 (none down to 80; every fourth from 67 on till 26 December 2026).
Where the mesh's points round such a corner lie so that the surface comes to a cusp there (one made-up mesh in the
random dives did) a floor takes seconds from 50 on.
A millionth of a side off a sheet's corner, tiles are as many times longer along the edge than across, and a floor takes
2 s from 47 on and 15 at 54 (the random dives' seed 150151, minutes long): bars bend along the edge, and each is cut
to the view in many steps (`cut_to_box()`), each worked out exactly.
By a corner of four triangles or three quads and more steps grow off the edge alone, and cells get longer than wide
without end (30,000 times by seven triangles 60 halvings down, 10 billion at 130). Right by one, a cell off, a floor
from nothing takes 1 to 4 s at 60 to 80 halvings, 3 to 9 at 100 and 7 to 36 at 130 (16 to 45 at 60 to 80 till 26
December 2026), nearly all of it points worked out exactly. Past 100 the point below may be a hundredth or more too far
off, too.
A way: the points and the search in steps along the edge and off it, instead of the face's two ways. Hardly worth it:
only a dive onto that very corner comes there. The random dives begin no deeper than 60 halvings on a face with either.
Origin: there since smooth maps with borders are; found by the random dives, 25 December 2026.
Last checked: 2026-12-26, main 1661b71 and that change on it, in the cloud, in the engine only.

### [ ] Past 840 halvings, right over a smooth corner of five faces or more, a floor is there in part

A floor right over such a corner has only a third of its tiles from some 840 halvings down (five quads; by nine quads or
seven triangles it's whole at 900), and past 1,500 there's none by nine quads, where a cell by the corner is longer than a
float holds. The height and the faces found are right to 1,500. A floor from nothing takes 2 to 10 s there, as at 600.
A way, for the first: look for what goes by a face's float parameters there (a level's cells are 2^-965 of the face
where it begins). Hardly worth it: some hours' dive straight onto such a corner.
Origin: there since smooth maps are; found while mending the bare floors past 620 halvings there, 31 December 2026 (a
review's find).
Last checked: 2026-12-31, main 90e3f53b with that mend on it, in the cloud, in the engine only.

### [ ] Faces of very unlike sizes in one mesh: what's left

Each face's tiles are seen as far off as their own size says, in Blender's floors and 3D frames (`OwnReach`) and in the
game's (the third review's bugs 97, 101, 116 and 117), and a level has no more pieces than so many in either
(`MOST_CELLS` and `MOST_POINTS` in the engine, `budget_cut()` in the game). Left, small:
- The game's floor on a rule's maps, over a face some 4 times as long as it's wide or more: the levels of many tiles in
  sight, drawn as supertiles, go as many of the level's own units out both ways, so their bars end sooner the narrow way.
  Tried 1 January 2027 and left: as far both ways on the map, as a cells map's patches go now (`stretch()` in
  patches.rs), was 2 to 8 times the triangles for a picture no nearer the whole floor's (made with `--built-floor`; 3.6%
  of it other for 3.5 over faces 10 to 1, 27 for 30 over a bevel's strips, 60 to 1).
Origin: there since maps are made from any mesh; found by the third whole review and its mends, 28 December 2026.
Last checked: 2027-01-01, main 89a7ded with the near cuts' and the patches' mends, pictures of made-up maps in the
cloud.

### [ ] The code reviews of 17 and 18 December: their findings (read-only reviewers; each to check before fixing)

Reviewed through d8b1ae8 (24 December). The next review comes due after 100 code commits since then, once these
findings are worked: the files changed since, one reviewer.

The sixth round, 24 December (Claude, in the cloud, with a hunt in very deep dives: the files changed from 3d3d576 to
d8b1ae8, 93 code commits, and the add-on's pull requests 16 to 27). One fault: the sizes levels are chosen by stopped
following the surface past 1,000 halvings by corners of few faces (pull requests 101 and 140), mended in 131 with four
older ones the flights found. Not read: spectator.gd, reload.gd, most of lesson.gd, the tests and tools. What was flown,
and how to see each: the project's files, `bug-hunt/deep-24-dec/`.

The fifth round, 23 December (Claude, read-only, in the cloud: the files changed from 885a59a to 3d3d576, 36 commits,
and pull request 43, the Earth's engine half, at 93030d7). It's the review before engine 0.33.0 too: none of these
needs to hold that release. How to see each again, and what was looked into and dropped: the project's files,
`code-review-23-dec/`.

The fourth round, 22 December (Claude, read-only, in the cloud: the files changed from 52a26f8 to 885a59a, 113 code
commits). Each was seen to happen in a small test or run unless it says otherwise; none tried on the Mac or in the
headset. How to see each again, and what was looked into and dropped: the project's files, `code-review-22-dec/`.
- Read only, can't happen on today's maps: a supertile mesh still drawn can be let go of the cache and made again
  (`crates/godot/src/meshes.rs:76` goes by when it was last asked for, and `sub_patches.rs` asks only when a batch is
  written again). It takes over 32 MB of them; the most seen was 5 MB. Origin: 4dadf6a.

The line numbers below are as of 17 to 19 December: nearly every file they name has changed since (looked at 20
December), so each finding is found again in the code before it's checked.

The second round, 18 December (one reviewer, read-only: the regress list's tests in full, the runners, `TODO.md`,
`README.md`, `spec/maps-and-hosts.md`), each to check before fixing.
The tests no list runs, the reviewer's sorting: by hand, kept:
`dive_cost`, `earth_view` (billed), `hud_pictures` (the screen's HUD alone, to the byte: before and after a change of
its drawing), `inside_view` (the user's standard test), `mandelbrot_dive`, `mandelbrot_modes`,
`piece_sizes`, `spectator_cost`, `replay_fly`, `shots`, `xr_axes`, `xr_bind`, `xr_depth`, `xr_floor`,
`xr_input_mode`, `xr_specks` (the headset's left Y runs it), `xr_turn` (a frame's stretches at a held depth),
`xr_whole`.

Bugs, the scripts:
- Fixed 18 December, to check in the headset at the next unlock (Mac: `bindings_check.gd`, the regress tests): Head
  Moves Drone with a gamepad flying (`f66339b`: lean with a gamepad on, the drone moves), the Quest's orbit switch
  with the panel open (`426afc4`: click the right stick in the panel, orbit stays as it was), a gamepad's stale
  taps (`99ac199`): the user's hands on a gamepad and the controllers. (Seen in the headset 19 December: the auto
  resolution a step of 5% a second while the launch's frames are slow, 0.50 to 0.40, and back at 0.50 eight seconds
  on, 72 fps: the icosahedron Sierpinski sphere.)

Bugs, the sphere, planet and the other map classes (the first five re-read by the reviewer, the rest as reported):
- A planet's decoded tile with no free slot is dropped and decoded again. Views within 3 degrees of a pole did get
  there, for good (up to 596 tiles of the atlas's 324): since 25 December they ask for what fits (`planet::fitting()`),
  and no view of `a_pole_is_seen_as_the_rest` leaves a tile without a slot.

Each frame's work that needn't be, the headset first (to measure before and after):
- Done 25 December, the headset's figures to come (the cloud, a slow dive's map's tick, µs a tick on the frame's thread):
  the stats' note put in words only when it's asked for (14 to 36); a supertile level's materials made and set only as
  they change (18 to 125); the rows texture through one copy, not three (32 to 35); a patch's and a near cut's material
  no longer fetched from its node, nor a clipped patch's sides sent again (28; 14 to 25, 1,190 with 992 near cuts);
  a tick's small lists and maps (30 to 60); the giants' levels no longer walked three times (540 to 130 at 1,750
  levels). And one not listed: a coarse level's cuts on the faces with none of its tiles near, measured, cut and placed
  each frame all the same, 1,355 of 1,362 on the smooth Penrose monkey, 14 ms of a 20 ms frame two seconds into each
  dive (`sub_ground::tiles_near()`). By turns, the tick once a dive has settled: the smooth Penrose monkey 2.60 to 2.28
  ms, the Penrose torus 2.63 to 2.32, `torus_cells` 1.77 to 1.56, The Knot 1.38 to 1.22, the smooth Darb torus 1.47 to
  1.39, the smooth triangles' monkey 1.71 to 1.63, the Penrose plane with its frames 3.57 to 3.02; the first of them's
  slowest second 14.6 to 5.3 ms a tick.
- Left there: a built level's material is still fetched from its node (2.5 µs each, three nodes at most, only while
  builds are drawn).
- The headset's figures for what's done of these (22 December: the sphere, planet, Earth, fractal, scene and
  Mandelbrot maps, the controllers' list; timed in a cloud container alone, the pictures the same): the frame's CPU
  before and after on `sphere_ico_sierpinski_planet` and `sierpinski`.
- The Earth's tiles, measured 25 December and left as they are: one as heavy as a photo of the ground (700 made-up ones
  of 1,217 corners and 350 KB of pixels, in a cloud container) takes 0.37 ms of the frame's thread, most of it Godot's
  own uploads. Its pixels' copy into Godot's array (`earth.rs`'s `make()`) is 0.085 of that, 0.1 ms a frame at 100
  tiles a second, and its corners' and triangles' copy for the ground (`tileset.rs`'s `take_tile()`) 0.008. An array
  of Godot's made on another thread would save the first, which the Rust binding isn't made for: not worth it.

Left from the levels' depth pushes (the stencil orders them now), looked through again 25 December: none costs anything
to speak of, and what would change the look needs a reason first.
- The built bars are no longer cut to the push's room, nor built again for it (`map.rs` gives the engine a push of 0).
- `PATCH_FLAT` (a level drawn without a build while it strays under 0.05% of the reach) was sized to the push's
  step: looser, fewer levels wait on builds, so fewer pops where builds land late. A look.
- A substitution floor's near cuts are held to the point below (`sub_patches.rs`'s `place()`, by `BelowAt`): for a tilt of
  0.1% of the height that can't come out in front now. Under 20 µs a tick with 30 levels cut near; without it their bars
  would lie that much aside. A look.
- `PATCH_PIECE` 4096 may go higher (it cuts only the 16 cells by a patch's point since 18 December, and the
  supertiles by the foot since 24 December: little left to gain, 1 to 2% of the floor's triangles at the usual clip,
  10 to 20% with the lens clip pushed far out).
- The levels' shader still has the plain surface's `push`, at 0: one division a corner of the levels drawn by builds, and
  the plain surfaces' shaders are made from it (`plain.rs`'s `floats_pushed()`).

Tests and comments:
- `sphere_modes.gd` failed once in four runs of 17 and 18 December: `sphere_ico` at 2^20, 1280x720, the full
  picture after the lower resolution passes 897,257 pixels off the one before them (by up to 237 of 255), 0 in
  every other case and run. A plan remade or a tile landing between the two pictures? (`sphere.rs:803`'s plan
  remade at 0.6% of a height is the review's.) Not seen again on 19 December: that case alone 12 times, and the
  whole test in the day's regress.
- A scene map's mesh its map file doesn't name keeps its glTF material, unfogged (`scene.rs`'s `load()`). No map has
  one: the four scene maps' models and files name the same meshes, as the exporter writes them (18 December).
  Left as it is.

### [ ] Cosmetics, if seen

- Speckles far away where thin bars cross: levels finer than a pixel. What would mend it changes the look, the user's to
  say. In the cloud's pictures, which have no anti-aliasing, and not judged in the headset.
  Origin: on this list since before 20 December, no more told.
Last checked: 2026-12-31, main 4979dca with that day's mends, in the cloud. Beams' ends on uneven meshes and strapwork's
bends on arbitrary ones, on this list till then, look right on a monkey's flat faces with both (8 pictures): taken off.

### [~] The shaders' guards against dividing by 0: their cost in the headset

Last checked: 22 December. Godot compiled the `1e-30` of 25 guards to 0 (the sphere floors', the planet's, the Earth's
sky's and the Mandelbrot floor's): they hold now (`godot/tiny.gdshaderinc`), and a Rust test finds a new one. The one
place seen to divide by 0: a pixel right on a corner of the cube or the icosahedron. The pictures before and after are
the same in the cloud's renderer. Left: the GPU's time in the headset, as after any shader change (no more work a pixel
is expected: each guard was a `max` already).
Origin: found mending the fog's, 22 December; there since each shader was written.

### [ ] The Earth from a meter up, in the headset

The Earth's drone goes on shrinking to a meter over the ground, and the view reaches the horizon whatever its size
(docs/earth.md; 25 December). Made and tried in the cloud, over made-up ground, both eyes in a made-up headset. Left, in
the joined session before a release: Google's Earth in the real one near the ground, that it holds 72 fps (by the count
of tiles it should: up to a third more than before there, never more than there were from 100 m up) and that far ranges
don't shimmer against each other.

### [~] Ahead First: a steadier size in a crowd

Auto Scale's Ahead First (1 January 2027, the user's wish and pick; off by default): what the drone flies straight at
changes its size at once, what it flies past slowly (spec/features.md, step 9). Left: the user's verdict, flown on the
Sierpinski at the sun, over the Earth and on a torus; then whether it's on by default, and what Side Smoothing is best
(12: 2 swings of the size where there were 14 in the same 16 s; 40: none). Google's own tiles and the headset's
frames with it on haven't been timed: a look ahead is a measure more or two a step, 0.05 to 0.15 ms a frame in the cloud.

### [ ] The Earth's scaling beyond the nearest surface

The Earth's scaling, beyond the nearest surface. Two wishes: in a city, sized by altitude, so skimming along
buildings' edges and diving up and down them doesn't shrink the drone; in the Alps, sized by altitude to an extent,
but with the mountains' scale felt when skipping off their tops. Ideas, none built:
- Only what's the drone's size counts: the distance to the ground as smoothed at the drone's own scale (the
  tiles' coarser levels), so a building or a summit passed is too small to count, and what's flown at and stayed
  on resolves as the drone shrinks onto it. One setting: how many drone sizes across a feature must be to count
  (0: the nearest surface). About a day; could serve every map.
- Ahead First (above) may be enough: in a made-up city and over made-up mountains the swings were gone. (Slow to shrink
  and quick to grow, the idea here before it, flew through things and came to a wall far too big.)
- Sideways counts less: the nearest surface with level distances stretched, so walls beside the drone look
  further than the ground below. Fixes the city, not a summit.

### [ ] The spectator view tried in the user's VJ software

The spectator view tried in Resolume or VDMX (the user's): spectator mode's picture goes out over Syphon
(`ErSyphon`, only while an app reads): pick Eternal Tide as a source, look at its colors and orientation, a
steady 60, the delay beside the music. Left after it: the Syphon framework signed for a distributed app.

### [ ] The drone's body for the chase views, chosen once spectator mode works

## 2. Cheaper frames far away and small on screen

After every bug and regression of section 1 (the user's order, 21 December).

Frames maps are bound by the GPU in the headset (Detail at 70% there to hold 72 frames a second).

### [~] The 3D frames cheaper to draw, the picture the same

Counted 23 December in the cloud, the user's flights held at their slow moments with the headset's settings (what's
outside the view already left out): the frames are 0.90 of the 1.31 million triangles drawn on `ico_triangles`
(1,057 s), 0.70 of 1.74 on `monkey_smooth` (36 s), 0.42 of 0.86 on `plane_2x2_triangles` (103 s), in 155, 215 and 135
draw calls. About half of those triangles face away from the eye. At `monkey_smooth`'s 73 and 182 s and the Penrose
monkey's 937 s the drone is under the surface, few frames are drawn and the floor is the cost. A million triangles
is some 4 ms of the headset's GPU and a draw call 3 to 4 microseconds.
- Built: beams cut in two only where the floor bends (a smooth map's, a sphere's: on flat faces every beam's bend is
  0), and a mesh's corners shared (`frames/solids.rs` `packed()`). At the same moments the frames' triangles are 24%
  fewer on `ico_triangles` (all drawn: 1.31 to 1.09 million) and 18% fewer on the plane, and the corners the GPU
  works out are 57, 47 (the monkey) and 53% fewer. The picture is the same: at a held moment on five maps, 12 views
  each drawn with the old meshes and the new in one process, the edge pixels that differ are a fifth or less of those
  that turning the view a thousandth of a degree changes (on the Mac a thirtieth).
- Built: the beams' faces turned away from the eye left out by the GPU (`frames/inside.rs`), 0.5 ms of 15.4 in the
  headset on 4 December. Both sides are still drawn where one sees the inside: from under the surface (pieces cut at
  the ground), of a level with an eye inside one of its beams (0 levels at the held moments, 2 a frame in a 16x dive
  on `plane_penrose_frames`), of posts (open at the bottom, seen past a body's edge) and of the giant levels. The
  picture is the same (`tests/frames_inside.gd`): along four of the user's flights, ahead, behind and to both sides,
  a third of the pictures from inside a beam, what differs is edge pixels; the Mac's run is clean. `--frames-both` for
  the before.
- Both in the headset (24 December, 3935470, held still at 72 frames a second): 10.9 ms of GPU for 11.8 on
  `ico_triangles` and 10.0 for 10.8 on `monkey_smooth`, while drawing 0.59 to 0.62 of full resolution for 0.50 and 0.53
  to 0.54 for 0.50.
- Built: a level's pieces of a kind and detail in one chunk, not 3 x 3 (`GRID` in `frames.rs`): since only the pieces
  in the view are sent (`frames/view.rs`), the nine no longer saved triangles. In the headset (25 December, b8289ac,
  held still at 72 frames a second, three measures each, `ico_triangles` then `monkey_smooth`): 55 draw calls for 215
  and 52 for 290, the drawing's processor time 0.39 ms for 0.67 and 0.42 for 0.63, drawn at 1.00 of full resolution
  for 0.93 and 0.87 for 0.79. The picture is the same to the pixel (four maps held, 24 views each). It sends more, in
  the cloud: 290 kB a frame for 241 in a dive at 16x on `plane_penrose_frames`, some 100 for 35 with the view turning
  100 degrees a second (one frame in twenty 350 to 430 for 90 to 150), by the headset's figures for the floor's
  indices 0.1 ms on the mean and half a ms in those few, for the 0.6 to 0.8 ms of its GPU (the draw calls') and 0.2 to
  0.3 of its processor saved in every frame. **To do:** a dive and a turn timed in the headset, with `--frames-grid=3`
  for the before; then the grid itself can go (`instances()`, `Bins`, the switch).
- Built 25 December, in the cloud: a beam cut in two is 20 triangles for 28 (each side cut as the quad it is, not as
  its two triangles: the same planes), and one whose bend shows nowhere the drone may come, half a pixel of a
  headset's eye, is drawn uncut, 12 (`STRAIGHT` in `frames/layout.rs`): deep down every level's. In the view on
  `knot_smooth`, 12 halvings of the drone's height down, 144,000 triangles of frames for 217,000, on `monkey_smooth`
  about as much less; the pictures differ in 0.05% of their pixels or less, as two runs of one build do. And a level's
  MultiMesh holds a quarter more than it's sent, not twice what's written, so a send is a third of the data: 40 to 50
  kB a frame for 100 with the view turning 100 degrees a second, and the pieces are held against the view in 2.4 ns
  each for 10. **To do:** timed in the headset.
- Designed, not built: far beams from a mesh without the sides that can't face the eye, the instance mirrored so the
  eye is always on the drawn side. Some 0.4 to 0.6 ms more, and only 50 to 60% of the beams qualify; less once the GPU
  drops the faces turned away.
- Settled, don't retry: leaving out pieces hidden by the body (0 to 9% of them), smaller chunks.

Origin: the cut in two since c6b5832 (8 December, the beams' bend), on every map; found by the count above.
Last checked: 2026-12-25, on b07295b, in the cloud (software drawing: counts and pictures, no frame rates).

## 4. The look

### [ ] The finest frames let go by a smooth map's corner

A cells map's levels are sized by the cells right under the drone, up to 5 times smaller by a corner of other than six
triangles or four squares than those round it: the finest levels are let go there and come back late (0.6% of the
picture as they go, frame 14 of a dive on `monkey_triangles_smooth`; they come back by steps since 22 December). Sized
by the cells round the drone (63edc45) they stay, 0.3% at most, but the map's opening draws three times the pieces, 73
frames a second on the Mac for 113, and looks clearly denser: the user's call, if ever wanted.
Origin: the frames' lay-out's own (the add-on's), found by `xr_loops`, 10 December 2026.

### [~] What the cavity costs in the headset, and outlines on the floor's bars

On the screen both lines are built (the panel's View tab, Lines; Cavity on, Outlines off: the user's pick, 23 December
2026). In the headset the pieces' own materials draw them (`edges.rs`), on the 3D frames, the rooms and the scene maps,
with the same defaults (the user, 25 December).

- Timed there three times, 25 and 26 December: 72 frames a second and no late frame on all three maps, but Automatic
  Resolution draws the picture smaller for the cavity. Each way, as first built (#262), with the lines worked out at the
  pieces' corners (#278) and with one comparison a pixel for the texture unit in place of eight (#289):
  `plane_penrose_frames` 9%, 10% and 10%; `ico_triangles` 6 to 7%, 4% and 6 to 7%; `monkey_smooth` nothing.
- So neither a pixel's steps nor the texture unit was what cost most. The corners are what's left: likely, not shown. #289
  works out more at each (338 steps for #278's 290) and may be a little the slower of the two: one flight each says so.
- No more work on its speed for now. If it's taken up again: #278's way against #289's by turns in one app, and fewer
  numbers a corner (28 bytes in five attributes). No lines on small pieces isn't worth it: at the distances the headset
  draws, hardly any piece is under 10 pixels wide.
- Left: a minute worn, by the user: do the far thin lines shimmer more with the cavity than without?
- Not built there: lines on the trees and the solid fractals, an outline's outer half (it's on what's behind the piece)
  and outlines where one piece goes through another.
- Not built, not asked for: the floor's bars have no outlines where one level lies over another, as Blender's have: the
  levels are drawn over one another by the stencil, after the solid things. Theirs would darken the fine levels most.

### [ ] A first dive over the smooth Penrose monkey is late near the surface in the headset

A surface map's first pictures are drawn unseen in the headset, in black, till they come in time (`draw_unseen()` in
main.gd). Flown on 26 December (7d8c9c5e, 36 to 40 °C; dives at 16 heights a second begun as the map is seen, 4 s each,
with it and with `--seen-at-once`), the first dive's long frames and the longest: the Penrose plane 2 and 27.5 ms, 15
and 134.7 without it; the monkey, two runs each, 13 and 15, 32.3 and 29.1 ms, without it 26 and 15, 50.9 and 47.6. The
dives after, on the map loaded again, are the same with it and without (0 to 8 long). It costs 0.27 s of black on the
monkey, 1 s, the most it may, on the plane, and 0.15 to 0.18 s on a map loaded again.
What's left is the monkey's: 12 of its first dive's long frames, 21 to 29 ms, lie 0.22 to 0.76 s in, in both runs, as
the dive nears the surface. The drawing takes 10 to 23 ms of them and the graphics chip 16 to 23 in most: too much for
it at the size the view is drawn, which the system makes smaller only after (to 0.55 and 0.79 each way in that second).
In the dives after, that half second has 29 to 32 frames of 36 too, with the mend and without. In the cloud (31
December, the same dive), the triangles facing the eye are 62,000 at 0.2 s, 181,000 and 243,000 in the next two tenths,
217,000 at 0.5 and 149,000 to 70,000 from then on; and the pixels shaded are 5.2 times a view's at 0.2 s, 4.6 at 0.4
and 4.2 at 0.8 (3.0 with nothing drawn). So for half a second there's 2 to 3 times what the rest of the dive has of the
one and up to twice of the other, on the two other smooth monkeys too.
It's the triangles (1 January 2027, 77f4ed9, 47 degrees, `tests/xr_first_why.gd`: the GPU's middle frame 0.2 to 0.8 s in):
14.1 ms as flown, 10.6 without the frames, 10.6 without the floor; 13.4 with the edges coarser, 13.2 with no smoothed
edges, 13.8 in plain colors. So a smaller view would gain little; fewer bars for that half second would, and that shows.
Dived into a second after it opened it has none to three long frames, as the dives after: only who dives as the map
appears meets it. Left as it is, 26 December, the user's choice.
Origin: unknown; found in the headset's rounds of 26 December.
Last checked: 2027-01-01, 77f4ed9, in the headset: as above (9 long frames in the first dive, 22 to 28 ms).

### [ ] Should the frames count as ground for auto scale?

## 5. New combinations and engines

### [~] The Earth wrapped onto other shapes

The user, 23 December: "im interested in applying earth tiles to non sphere shapes", conformally, "that way things can
look distorted from high up, but flatten out and look normal when you dive in", with the monkey as the test, "both smooth
and mesh"; the fog should "match the shape of the object recieving the earth tiles" (they picked it thicker where the
ground is stretched). It takes the place of Google's tiles on a sphere map (dropped the same day), and their own Google
map stays as it is. How it works and how a map is made: docs/earth.md, "On other shapes".

The user, 1 January 2027: "i want more shapes to tile with earth tiles": a flat Earth, a disk "like the model that flat
earthers believe in", and "a raptor shape for earth tiles, just like the meme". On 2 January: "add an inverted earth as
well, where the tiles are on the inside of the sphere".

Origin: a new map, no bug.

Done, 2 January: the inverted Earth, a hollow ball with the ground on its inside, mirrored so that maps and writing read the
right way round from there (`tools/inverted_earth.py`; the air has its own sum for it, and so has the ground nearest the
drone: as on the other shapes it took the game to 7 frames a second near the middle). With a made-up planet, in the cloud:
ten views from space down to a town without errors; 12 of `fast_approach`'s dives (30 to 1,000 newtons, straight down and
40 degrees off), none through the ground, all at rest on it but those of 30 newtons, one of which was 24 m up after 8 s;
and a flight from one side through the middle landed on the other, its size in step but for two jumps close to the ground
(1.25 and 6.6 times in a frame; fast dives in simulation had such on a globe too, by tiles that come in late). Two
views with Google's tiles as the stand-in for its server packs them are as with the made-up ground directly.

Done, 1 January: the flat Earth and the raptor, with a made-up planet, in the cloud: drawn from outside the whole shape
down to a town's streets without errors, and 32 of `fast_approach`'s dives (30 to 1,000 newtons, 20 and 60 frames a
second, from far and near) all stopped on the ground. Four views of each too with that
ground served as Google serves its tiles, its rough coarse tiles as well: nothing missing, no errors. Neither keeps
angles, the disk as its map doesn't, the raptor as its limbs are too thin for it.

The user, 2 January, after flying the raptor: "is there a way to make ground level not look warped? this isnt a problem
for the monkey earth maps". Done: its land nearly keeps its angles now, the open sea gives them up instead, and its limbs
are a little thicker (`wrap_shape.py --land`, docs/earth.md has the numbers).
16 of `fast_approach`'s dives all stopped on its ground.

Done before: both monkeys drawn with a made-up planet, from outside the whole shape down to a town's streets, the fog and
the glow following the shape (pictures and a filmed dive, in the cloud). Flown there too, auto scale on: 14 dives straight
down from 30,000 km at 20 to 1,000 newtons, 6 on the smooth monkey and 8 on the flat-faced one, all come to rest on the
ground, 12 drone lengths off. The first ones on the flat-faced monkey didn't always: the search for the ground took down
as toward the planet's middle (how far down to look, the tiles about the drone, the holes' footprints), so from under a
finer tile come in over it the drone took the shape's far side for its ground. Mended, and the streaming test has a shape.
Flown from the head over an ear's rim and on (six flights, 300 and 40 km up, the pilot's and the Easy controls): never
under the ground. Two more slips of the shape's found and mended there and in more dives, each with a test: while a tile
was loading, a thin part's far side was taken for the ground (over the smooth ear's tip the drone's size swung seven
times over; now 1.18 times in a frame at most), and under a finer tile come in over it, by the tile's edge, the drone was
moved into the ground beside it, half a second long (now lifted straight up: 4 frames under at most in 12 dives at 1,000
newtons). And the boxes round a few of the big tiles (levels 3 to 6) were up to 37% too small for what's in them, so such
a tile could go missing at the edge of the view: they hold the shape's own points now, with a test.
And one of every Earth map's, the globe's too (found by a test that puts the drone under the made-up town again and again,
24 December): the floor, between two walls nearer together than itself, a hair off facing each other, moved the drone to
where their planes meet, 955 km off in one frame. A step of it is ten times what's missing at most now, with a test.

Left:
- Which way is up turns at once where the nearest ground passes from one part of the shape to another: up to 34 degrees in
  a frame round the smooth ear, 94 where flat faces meet. The picture doesn't jump (three such places compared, on the
  smooth monkey), the Easy controls ease it (the view at most 3 degrees a frame), and so does the HUD's horizon on a shape
  (at most 2.5 a frame; on other flat-faced maps it still jumps). How it feels is a pilot's to say.
- A pilot's own flight, on the Mac and then worn.
- On the Quest both monkeys hold 72 fps now, in all four views of `tools/quest_shape.sh` at the full picture size (24
  December, 2e8f771, nothing worn, 40 to 43 degrees; 44 to 64 before that day's speed-up): 6.6 to 7.1 ms of the GPU a
  frame as if at 680 MHz for the smooth one, 6.8 to 7.5 for the flat-faced one, where 13.9 is the most. The sky is 0.6
  to 2.6 ms of it. With the ground's air in the pixels as before it's 7.0 to 10.1 ms for a picture of 0.60 to 0.89 of
  the size each way; with the hidden tiles drawn too, up to 8.7 high up and 10.0 low down. No ground missing in the
  eight pictures. Left: a long dive's memory there, and how it flies (the pilot's flight above).
- The monkeys' own meshes joined into one closed surface (head and eyes) by scripts that aren't in the repo.
- Google's tiles on both monkeys, the user's wish of 24 December ("i wanted them to use google earth tiles via the
  api"): ready, flown only with made-up ground served as Google serves its tiles (its rough coarse tiles too). The first
  flight with Google's own is the user's (a billed session). Their terms are silent on bending: ask Google before a
  store version has it.
- The flat Earth and the raptor: flown by a pilot, Google's tiles on them, and timed on the Mac and worn: none of it yet.
  The disk's the one to watch, as it takes the most tiles (369 low over a town for the smooth monkey's 234).
- The inverted Earth: the same, none of it yet. Past the hollow's middle up is the other way at once, as the nearest ground
  is then the other side's: how that feels is a pilot's to say.

Last checked: 2027-01-02, b9f1c58 and the inverted Earth, in the cloud: as above. 2027-01-01, 72b0a72 and the flat Earth
and the raptor, in the cloud: as above.
The monkeys, 2026-12-24: Google's tiles, by a stand-in for its server on the same machine: four views of each monkey as
with the made-up ground directly (over 24 levels of 255 apart in at most 0.02% of the pixels), and with coarse tiles as
rough as Google's (0.19%, 0.28 before their heights were held); nothing standing in, nothing missing; `reload_map` with
the autopilot's dive and climb on both, PASS; round and back over a town, 2 s for 13. Before that, the same day: the
flights above, in the cloud with software drawing; the Earth as it was, five views nine times over against main's (the same to the last pixel but in two runs, 1 to 3 pixels of
230,400, why isn't known; main's own runs were all the same; made before the last two mends, which change nothing on a
globe), `earth_synthetic` and `fast_approach` (16 dives) PASS. The cheaper sky and the eased horizon, the same day: old and
new pictures from six views of each monkey (the same to the eye but on the flat-faced one from 200 km up, where the far
edge's rim is a little thicker; both ways are as near the light round the true triangles), both eyes in the stand-in headset
(PR 25's) from three places, a giant drone's among them, and three flights over the ears' rims. The tiles left out and the
air at the corners, the same day: 42 views from anywhere about both monkeys with the hidden tiles and without (6,226 tiles
and 4,259), no ground missing; eight flights the same way at 15 to 2,000 km, at most 3 odd pixels in a picture; the air
against the pixels' own, six flights of each monkey: over 8 levels of 255 apart in at most 0.05% of the pixels, all on
outlines; both eyes in the stand-in headset; `earth_synthetic` PASS. On the Mac with all of it, the autopilot's dive onto
each from about 22,000 km (1280x720): on the ground after 20 and 18 s, 120 frames a second on the way down, 101 to 120 and
89 to 120 there while tiles came in, 580 and 773 MB of tiles at the end, one long frame aside from the start's and the
pictures' (55 ms, the smooth one); `fast_approach` on both, 0 of 16 through the ground.

### [~] A general fractal engine, copies of copies, in place of the digit fractals

The user, 13 December: "i want the generality and dont want to limit myself, a forest of trees was just one example ...
i ultimately want this to replace the existing fractal engine". A fractal as a set of copies of itself (an iterated
function system): each copy its parent turned, scaled and moved, any number of them, each with its own ratio,
overlapping or not. Written once in the engine and drawn by both hosts. The digit fractals of before (the Sierpinski
tetrahedron and the Cantor cubes, on an engine of their own) are the special case of copies on a cube lattice, never
turned, scaled by a whole factor (2 or 3). Those two maps are on it since 24 and 25 December, in the add-on and the
game, and nothing in them opens up any more ("Nothing morphs", below); their own engine is deleted from both hosts and
the map export.

What it kept from the digit fractals: endless both ways (a dive goes down into a copy; a climb makes up the bigger piece
the current one is a copy of, by a seed, as the made-up digits did), more detail the nearer a piece is in its own size,
the closest point on what's drawn (auto scale's mesh mode), stop at surface, loops anywhere. What's new: copies that
lean, so the drone's place is a path of copies plus a place by the last one, in float64 (enough for the drone at any
angle, simulated 22 December; the pieces around it are worked out from the copy they share, with as many digits as the
depth takes). A loop changes the size and the origin only, never a direction. Pieces have a thickness to measure to (a
branch a tube, not a line).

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

First maps: a plain three-way fork; that tree (its empties `branch` to `branch.008`); a forest of varied trees to fly
into, any tree endless, the fog scaling with the drone as it does now; the Sierpinski and the Cantor cubes.

Decided (the user, 22 December):
- Branches only at the tips, as trees grow: trunks plain tubes at every zoom, endless detail at the canopy's edges.
  The rest of the tree, its bark, tiled as the surface maps are (21 December), last and with a plan of its own.
- Each branch shrinks by its own length, 0.4 down to 0.2, not all by the file's 0.4: in a simulation of made-up trees
  (22 December, not the file, not the headset) a typical view has 3.8 million triangles with all nine at 0.4, and
  200,000 with 0.4 down to 0.2. The headset's own flights want under 800,000.
- A single tree climbs without end, each tree a twig of a bigger one; a forest has an edge.
- The climb is the same every time, by a seed saved in the map.
- Nothing morphs, in any map of this engine (23 December, in place of the two old maps opening up as now while they move
  over). Of those two: "i dont want the objects to visibly morph as you get closer. i want the appearance to be truer to
  reality, where it is just one consistent shape frozen in time". And of the engine as a whole: "like the way frames
  appear on a flat surface as you get closer, but nothing visibly moves". So new detail appears in its place, at its
  full size, and what's drawn already never moves, grows or changes shape: a tree's twig comes in at a pixel's width,
  and a cube is either whole or its 8 corners, with no shape between.

One system with the solid fractals (the Mandelbulb and the Menger sponge, drawn a pixel at a time by marching rays:
`march.rs`), two ways of drawing (the user, 22 December):
- Shared: the drone's place (a center in whole numbers, a unit with its own exponent, scaled by a power of two about
  the drone), auto scale, stop at surface, clicks, the HUD's height and horizon, the spectator's state, the map file's
  outer keys. Each fractal answers the same questions: how far the nearest surface is and which way, how far a line may
  go without passing it, where a line meets it. The flight's half of it (`Surroundings`) every map has already.
- The trees bring an address beside the place, an exact search, and triangles. The solid fractals bring a
  distance that's never too far (the sponge's exact, the bulb's 1.04 to 4.3 times too short), and a shader that meets
  the same surface as the engine (99.9 to 100% of the rays that end, in ten views; up to 4%, along a wall's horizon,
  run out of steps short of it).
- The order below stays. The shared part is taken out of `march.rs` in the first step, with the sponge and the bulb
  flying as before; its node code in the second. Both in one map (trees on a sponge) comes later, if wanted: the shader
  has to write its depth first, which it doesn't yet.
- The headset's timing of the sponge and the bulb needs nothing of the trees and can come first. Fast enough: nothing
  changes. Only at a lower resolution: the map's `resolution` setting, a softer picture. Too slow even so: no bulb in
  the headset, and the sponge perhaps in triangles, after the nine-branch tree. By the trees' own count (simulated, 22
  December) a sponge whose cubes stay whole under 1/20 of their distance has 1.3 million triangles in a typical view,
  at 1/40 about 10 million; under 800,000 it loses every hole narrower than a little over 1 degree.

The order, each step flown before the next: the numbers and the closest point, tested with no picture; the fork; the
endless climb; the export from Blender; the nine-branch tree, measured in the headset; a small forest; the two old
maps beside their old versions; Blender's drawing, and the digit fractals deleted; bark. The first step was started
ahead of section 1's bugs (the user, 23 December: "yes do both").

The first step is written (`place.rs`, `surface.rs`, `copies.rs`), tested with no picture; the second, the fork, drawn
and flown (`ErCopies`, `.copies.json`, `tools/copies_map.py`); the third, the endless climb; the fourth, trees designed
in Blender and exported (the add-on's `tools/copies_design.py`, `tools/export_map.py`); the fifth, the nine-branch tree;
and the sixth, a small forest (`tools/copies_map.py`'s `forest`). The user asked for all of it up to the forest straight
through (23 December), knowing some may be redone. The seventh, the two old maps, took their old versions' place on 25
December, with the look the user picked, and the old code is out. Bark is left.
Last checked: 24 December.
- The sponge and the bulb on the shared part flew the same as before, every frame's state alike over 24,000 frames,
  and drew the same pictures to the byte.
- A question (how far, whether a move meets it) takes 3 to 17 us on a cloud core for trees of nine and four copies.
  Each time the flight comes some 30 times nearer or leaves the neighborhood last looked at, the pieces near it are
  found again: under 1 ms 40 generations down, but 2 to 4 ms at 400 (some 160 decades), as every generation above is
  gone through. If deep dives hitch on it in the headset: keep how far off each generation above is, and go only
  through those that may have come near.
- An endless map is looked at so far above the drone that a limb left out is one in a million: 26 generations for nine
  copies at 0.4, 16 for 0.4 down to 0.2 (not the 11 first worked out, which counted only limbs of the drone's own size
  and not a bigger one's side).
- A limb's wall is a surface from inside as from outside. Where branches grow through others, the drone is deep in
  some giant's limb every few hundred generations up (in made-up maps: 1 in 200 a generation), its wall as far off as
  the limb is big; counted as "inside a solid" from the generation it was found at, it would have stopped auto scale
  there for good (the code review's find, 23 December).
- The fork (three copies: straight, leaning, and mirrored at a quarter): each solid is one instance of a mesh whose
  corners the shader works out from 16 numbers told from the eye, so nothing is built or cut, and a trunk a million
  times the view is as true as a twig. The picture agrees with the engine's own rays within a pixel at the start, 603
  pieces and 243 decades down, in a mirrored copy, by a wall and from inside a branch (there at the Mac's whole screen
  too since 24 December, its wall then cut twice as fine and a line of sky in it closed); flown through 100 loops and
  back up by its states, every view was the one it was on the way down. A view has up to 1,750 solids and 52,000
  triangles and takes 0.3 to 1 ms to pick on a cloud core, on a thread of its own.
- The climb: from beside the first branch a hundred bigger ones up (some 36 decades), round whatever's in the way, and
  home by another way, on twelve maps (the fork and one of two kinds at odd angles, six seeds each): back to within a
  billionth of the distance to the surface, the view the same to the pixel. High up the picture agrees with the
  engine's rays as it does at the start. The way up was found to hold two traps: auto scale's From the Start stops the
  drone growing past its start's distance (such maps have it off), and on the way back the drone's place was left to a
  branch a hundred forks too big, whose ball it had come through (each search went the long way round, slower the
  farther it was). What's thinner than a pixel isn't drawn. A twig comes in at a pixel's width, which on a still
  picture isn't seen; whether far twigs shimmer in the headset is to be looked at there.
- However deep a dive goes, it goes on (26 December, dived to 530 decades): past the smallest float a tree or the forest
  had told every distance as endless (309 decades down, the drone's meter 1.5 times its height), and by a disk's edge the
  way to it was lost at 160. A solid some 10^12 times rounder than what's looked at is told as a flat wall now, by how far
  it is and which way, all in whole numbers; its size needn't be a float any more. In the picture a wall right by a
  branch's round end stood askew from some 10 decades down (the sky in its place from 11), and by a disk's edge from 17:
  there the wall is told by the end's ball alone, or flat from 10^6 times the view's reach.
- From Blender: a kind of piece is a collection, each copy an empty, moved, turned, mirrored and sized as any object,
  with a preview of a few generations. The rules the export writes put every piece where the preview shows it, to 3
  parts in 100,000 of its size, on 100 made-up designs (4,208 pieces), by the export and by the engine both. The
  user's own tree (its nine empties, read from the file, which isn't changed) looks the same in Blender and in the
  game, before and after two of its branches are moved.
- The nine-branch tree is light enough by the count (1,200 places on the way in, the headset's pixels): 260,000
  triangles in a typical view and 320,000 at most, all round the drone, in 19,000 to 32,000 solids picked in 2 to 7 ms
  on a thread of a cloud core. The Cantor Cubes, at 72 fps in the headset, have 411,000 and 579,000. So the clumps of
  twigs weren't built: a level for what's 1.5 to 3 pixels thick and one for 6 to 15 took a third off, and a solid
  outside the view is dropped before its corners are worked out. There's room for a fuller tree: the four shortest
  branches at 0.3 instead of 0.19 have 540,000 and 750,000; all nine at the file's 0.4 have 2.6 and 4 million, too
  many still. If the headset's timing says otherwise: solids sorted by which way they are, so that those behind aren't
  sent at all.
- The first forest: 44 pines, oaks, poplars and maples (the nine-branch tree), the seed picking each one's kind and
  place, on a round island 16 units across. The ground, the rock under it and the leaves are a second kind of solid, a
  flat disk with a round edge; one is drawn from two pixels across, or the smallest leaves would be most of a view. By
  the count (900 places, the headset's pixels, all round the drone): 600,000 triangles in a typical view among the
  trees, 930,000 in one of ten and 1.2 million at most (110,000 from outside), in 62,000 to 118,000 solids picked in 12
  to 54 ms on a thread of a cloud core. With one copy fewer at each end of an oak and the smallest leaves a fifth
  smaller it's 430,000, 660,000 and 780,000, and looks much the same: not needed so far (the next line).
- Timed 24 December, held still, `tests/march_time.gd`: in the headset 72 fps in eight views of the nine-branch tree and
  the forest, 7.2 to 11.7 ms of the GPU's 13.9; on the user's Mac 120 a second in six, up to 918,000 triangles. Both
  eyes against the engine (`tests/xr_copies.gd`) are still to be run in the headset.
- The forest is in the game's list as "The Forest" (`vectors/maps/forest.copies.json`; the user, 24 December, of its
  film: "the forest looks good!"). Blender's design has no disks yet, so its ground and leaves come from the script alone.
- Real species (the user, 24 December: "i want to explore some actual tree species. remove the trees from this map that
  are basically copies of each other so we can clear some space. start by adding a queen annes lace flower. the spirals
  within spirals is a visual feature ive always loved about this plant"): one tree of each kind is left, with the lace in
  the middle ([docs/maps.md](docs/maps.md), "The forest"). Then a monkey puzzle tree and a dragon tree ("do both the
  monkey puzzle tree and dragon tree"). Next: more species, as the user picks them. By the count before those two (1,000
  places, as above): by and in the lace 420,000 to 460,000 triangles in a typical view, 590,000 to 680,000 in one of ten
  and 1.1 million at most; among the trees 270,000 and 540,000 at most. With them (300 places): by the monkey puzzle
  890,000 to 1.05 million typically and 2.1 million at most, by the dragon tree 850,000 to 980,000 and 1.6 million, by
  the lace 720,000 and 1.15 million, among the trees 540,000 and 1.1 million. The game itself drew
  1.88 million at most.
- Timed in the headset with the two new trees, held still. On 24 December five views of eight held 72 frames a second;
  in the dragon tree's crown it was 42 at first and 56 once the headset's system had the view drawn at half the size
  each way (docs/quest.md, "Dynamic resolution"), and between two of the monkey puzzle's cones 58. Both hold 72 since 26
  December (4c2be835, not worn, 27 to 30 degrees, the GPU at 640 MHz), with no frame over 20 ms: the crown drawn at 54%
  of the size each way, the cones at 88 to 91%.
- What brought them there: a short shader for what's small beside how far off it is, which helped the cones alone, and
  fewer triangles, which is what a tree costs a headset: what's outside the view isn't drawn (`copies/view.rs`), a solid
  has as many strips as its size asks for, the shading worked out at each pixel for the round one it stands for
  (`copies/cut.rs`), and no end that's inside another solid (the engine's `copies/ends.rs`). In the headset the crown
  has 0.39 million of its 1.63 million left and the cones 0.47 million of 2.01, and the picture is nearer to the same
  view cut very finely than it was. A pointed twig as one triangle in place of two would spare 3 in 100 more, but twice
  as many pixels then see past an edge.
- Left there: flown into from an empty view, the crown takes 19.4 ms a frame for the first half second, 9 of 26 over 20
  ms, and holds 72 frames a second from 2 s on, once the system has the view drawn smaller. Between the cones it's one
  frame of 22 ms. If more is ever wanted, it's in the thinnest twigs and leaves: without them the crown is drawn at 75%
  in place of 54%, while with a single color for every pixel it's 55%. That would be fewer leaves, 34 a branch in place
  of 55, 27 in a tuft in place of 34 and smaller trees in the tufts, which changes the look.
- The Pythagoras tree (1 January 2027, the user's yes to three new maps and, of pictures and a film, to its look: "one
  whole tree", over one that climbs forever): cubes that branch in pairs, curling into spirals
  ([docs/maps.md](docs/maps.md), "The Pythagoras tree"). In the game's list (`vectors/maps/pythagoras.copies.json`). A
  third kind of solid for it, a box: as the engine has it `copies/block.rs`; drawn with the sides alone that face the
  eye, or up to three pixels wide as two triangles square to it, which took the triangles to under half. Its sides that
  lie in other solids aren't drawn.
- It has as much detail at every size as there's room for in a view, so in the thick of it there's more than is drawn
  (120,000 solids all round the drone). Such a view has the widest of them (`Ask::most` in `copies/shown.rs`; before, in
  any map of copies, it was drawn half as coarse again). But what's widest changes as the drone flies on, and some of
  the small cubes ahead went away again: in a dive, one or two in a hundred each time it came 6% nearer, one in nine at
  the worst. So the tree's file says how fine it gets at the finest (`finest`, 0.0024 radians), which leaves 117,000 in
  the densest place found, and nothing ahead goes away. From outside it's less lacy for it in the Mac's full window, the
  smallest cubes 1.8 times as wide as they'd be; in the headset it's 1.1 times.
- All round the drone the tree is 410,000 triangles at the most in the headset, where the forest has 420,000 by the same
  count and holds 72 frames a second, and 600,000 in the Mac's full window, where the forest has 830,000. In the headset
  (2 January 2027, a946bf0) 72 held still, 4.4 ms of the GPU's 13.9 where it starts, and 71.9 in a dive of 8 s at 2
  heights a second (`xr_worlds.gd`), its longest frame 28 ms. Left: timed on the Mac.
- The forest too has more than is drawn in some places of a big window (one in seven of those tried), where a few of its
  thinnest twigs ahead may go away again. It has no `finest`: 0.0017 would do.
- Nothing in a tree moves or changes shape as the drone comes nearer, only new twigs come in: flown at made-up trees
  step by step, everything drawn before is still there, where it was.
- The two old maps, Cantor Cubes and Sierpinski, are on it too (`copies/cells.rs`, `copies_cells.gdshaderinc`; the same
  map files: [docs/maps.md](docs/maps.md)). They have no solid at any size, only finer dust, so a cube is whole while
  it's under 6 pixels wide, and then its gaps come in where they are. All cubes that small would be 3 million triangles;
  drawn is a piece 1/20 as big as it's far, and each pixel's ray goes on through the lattice inside it. All round the
  drone, over 1,000 places at the headset's pixels: 71,000 triangles typically and 95,000 at most for the cubes (411,000
  and 579,000 before), 83,000 and 106,000 for the Sierpinski. The picture and the engine's rays agree for 99.98% of the
  pixels or more, at the start, a hundred pieces up and in each eye of the stand-in headset, and a view 1e65 times
  closer is the same however it was reached. The user's pick from films, 24 December: specks of 6 pixels (blocks of 20
  with the old bold cubes were the other). The panel's Outlines and Cavity do nothing on them: a line is as wide as the
  specks, and each gap just coming in was a black dot.
- What they cost is the pixels' work. On the user's M1 at 2752x1676, 24 December, where the old maps take 8.3 ms a frame
  or less, the cubes took 20.7 and the Sierpinski 10.9. Brought down, the picture the same: each pixel worked out once
  (Godot's screen renderer draws all that's solid twice, its depth first; these are drawn as what may be seen through
  is), a ray crossing the widest gap it's in in one step (10.5 with both), the cubes' gaps looked up as the bits of one
  number and the panel's lines, which find nothing to draw there, no longer looked for (8.6), and the fog worked out at
  the pieces' corners. With all of it the cubes take 8.38 and the Sierpinski 8.34, the old ones 8.33 and 8.34, and a
  view with nothing in it 8.33 (what the screen holds a frame at). In the headset (25 December, b8289ac, held still)
  both are right in each eye and hold 72 frames a second, the GPU at 10.4 ms of the 13.9 for the cubes (10.3 the old
  map, 8.0 with blocks of 20 pixels) and 6.3 for the Sierpinski (6.9 and 5.4).
- They took the old maps' place on 25 December (the user: "Replace them"): a `.fractal.json` is flown as a copies map,
  and the start menu's The Pyramid and Cantor Cubes are these. Dived into in the headset at 2 heights a second
  (7a8e516f), both hold 72 frames a second. Then `ErFractal` and the engine's `fractal.rs` were deleted, with their
  vectors and the script that recorded them. Left: the same dives at 8 heights a second.
- Selected again when the drone was some nine times bigger than it was far from the nearest speck, it was held off that
  one by its floor and was at the next at once, its size jumping, or growing by itself at rest (random controls, 24
  December). Dust has no floor now, as the old maps had none (`tests/copies_selected.gd`).
- A start picked at random beside the home branch was inside another tree's branch in 1 of 20 to 1 of 75 endless trees
  tried. Its distance doesn't tell (a wall's is the same from both sides, and stop at surface then holds the drone
  in), so the engine is asked whether it's inside (`Flown::inside()`), and the map's loading warns of it.
- "The Ice Crystal" (the user, 1 January 2027, of a six-sided snowflake in three dimensions: "do 2 and 3", and of its
  pictures: "the other maps look good"): a fractal of boxes alone ([docs/maps.md](docs/maps.md), "The ice crystal").
  In the headset (2 January, a946bf0) 72 held still, 5.7 ms of the GPU's 13.9 where it starts, and 71.9 in an 8 s dive,
  the longest frame 24 ms. By the count 50,000 to 78,000 triangles in a view of the headset's size against the forest's
  190,000 to 250,000.
- "The Horned Sphere" (the user, 1 January 2027, of the Alexander horned sphere: "do all 3 of these too", and of its
  pictures and a film of a straight dive: "Yes, this look"; [docs/maps.md](docs/maps.md), "The Horned Sphere"). A fourth
  kind of solid for it, a bend: a horn round a part of a circle, thinner evenly, or a ring (`copies/bend.rs`,
  `copies_bend.gdshader`). In the headset (2 January, a946bf0) 72 held still, 5.1 ms of the GPU's 13.9 where it starts,
  and 71.9 in an 8 s dive, the longest frame 23 ms. The fullest views tried in the cloud, deep among its horns, have
  250,000 triangles all round the drone at the headset's pixels, under the 550,000 in one view that hold there.
- "The Fractal City" (the user, 1 January 2027, of the same three: "start all 3", and of its pictures and a film of a
  straight dive: "Yes, this look"; [docs/maps.md](docs/maps.md), "The Fractal City"): boxes alone, as many as can be
  drawn at once. In the headset (2 January, a946bf0) 72 held still, 4.1 ms of the GPU's 13.9 where it starts, and 72.2 in
  an 8 s dive at 2 heights a second, the longest frame 34 ms; it opens in 1.5 s. What's drawn is picked in 9 ms there
  where it starts; deep in it, 16 to 50 on a cloud core, three to eight times the forest's: in the fastest dives the
  small windows ahead may come a moment late (not tried there).
- "The Cathedral" (the same day, of a Gothic cathedral: "do 2 and 3"; its look approved with the crystal's): halls whose
  windows are halls and roses made of roses, its arches truly round ([docs/maps.md](docs/maps.md), "The cathedral").
  In the headset (2 January, a946bf0) it holds 72, with little left: 11.9 ms of the GPU's 13.9 where it starts
  (168,000 triangles), and before its front, the fullest view found by counting, 12.8 (377,000), its system drawing the
  view at some 80% of the size each way for it. What's drawn there is picked in 62 ms. It opens in 2.8 s, and an 8 s
  dive runs at 71.7, its longest frame 32 ms.

### [~] Solid fractals drawn a ray a pixel: the Menger sponge, the Mandelbulb and the Mandelbox (`march.rs`)

A first trial, 22 December, written from the published math (docs/research.md): a map kind of its own, `.march.json`
(`tools/march_map.py`), nothing else changed. All fly with auto scale, stop at surface, clicks and the spectator
view. The sponge is sharp at any depth (flown headless to 1e-340, eight minutes at full throttle and never through a
wall, drawn and checked at 1e-102, its numbers at 1e-250, at corners and edges too). The Mandelbulb is rich to some 6
to 12 decades down, then drawn out into smooth sheets, its own shape. The Mandelbox (the user's wish) is the first made
from a list of steps, the way for any new shape; it keeps its forms at any depth (flown headless to 1e-277, drawn and
checked at 1e-100, its numbers at 1e-300, on creases too). The user likes the look of all three (22 December, from
pictures).
Last checked: 22 December.
- In the headset (22 December, `tests/march_time.gd`; 13.9 ms is a frame's room, 2.1 of it taken with nothing drawn), the
  GPU's ms at 1.0, 0.7 and 0.5: the sponge 11.2, 11.2 and 6.2, deep down 19.7, 12.4 and 11.7, at an edge 23.1, 12.0 and
  11.3; the Mandelbulb from outside 11.4, 11.3 and 10.7, close to it 88, 31 and 18.6, deep down 94, 33 and 19.4. Maps open
  at 0.5: 72 fps but for close to the bulb and deep down it, 52 and 48.
- Nothing on a fractal visibly moves as you near it, detail only appears (the user's rule, 23 December: "like the way
  frames appear on a flat surface as you get closer"). The sponge and the Mandelbox held to it already; the bulb's bumps
  swelled out of smooth walls and its patches changed color. Its rays now stop at half the distance off, and a step of
  its orbit colors only its own small spots (24 December, the user's pick from a film): 4 times nearer, 7 to 8 of 10
  points have the color they had (4 to 6 before). It takes 2% more steps a ray from outside, 17 to 22% more close up and
  deep down.
- Then the bulb was made faster with the same picture (24 December, `LONGER` and `CURVED` in `march/bulb.rs`): close up
  and deep down a frame takes some half the time or less in software drawing. In the headset (24 December), GPU ms at 1.0,
  0.7 and 0.5, before both changes, with the first, with both: from outside 11.2, 11.6 and 10.6; 12.9, 11.6 and 11.4;
  12.8, 11.4 and 11.4. Close to it 88, 32 and 19.4; 108, 41 and 23.1; 61, 27 and 15.2. Deep down 94, 35 and 20.7; 116, 44
  and 27.5; 62, 27 and 14.2. So at 0.5 it was 1.3 ms over a frame's room close up.
- On the Mac (24 December, 8.3 to 9.3 ms a frame with nothing drawn, one run each), ms a frame at 1.0, 0.7 and 0.5, before
  both changes and with them: close to the bulb 307, 165 and 86; 203, 108 and 58. Deep down 374, 211 and 109; 218, 129 and
  72. From far away it's slower: 17.9, 14.1 and 10.5; 23.2, 16.0 and 12.1. The sponge at 1.0 and 0.5: 24
  and 9.4, at an edge 72 and 28. The Mandelbox: whole 53 and 19, close to it 433 and 138, where it's densest 475 and 156,
  deep down 290 and 99: too slow for the headset close up as it is, where it hasn't been timed.
- A first pass goes before the picture (24 December, `march_first.gdshaderinc`): a ray for every 4 by 4 pixels, as far as
  all of theirs are clear, and theirs start there. In software drawing at 0.5, what a frame takes over one with nothing
  drawn: close to the bulb 139 ms to 92, deep down it 157 to 100, from far away 39 to 19, the sponge at an edge 88 to 53,
  close to the Mandelbox 413 to 227. The picture is the same but for pixels along edges, and shakes no more as the view
  turns. A view along a wall gains least: 0.95 of the work left in the worst of 63 on dives.
  On the Mac (24 December, 2752 by 1676 pixels, 8.3 to 9.4 ms with nothing drawn), whole frames at 1.0, 0.7 and 0.5,
  without it and with it: close to the bulb 167, 79 and 42; 107, 53 and 31. Deep down 201, 94 and 49; 126, 62 and 35. From
  far away 22, 13 and 9; 12, 8 and 8. The sponge at an edge 74, 38 and 22; 40, 23 and 15. The Mandelbox at 0.7 and 0.5: whole
  25 and 15, 14 and 10; close to it 195 and 103, 102 and 62; where it's densest 223 and 115, 127 and 70; deep down 134 and
  71, 71 and 41. At 1.0 it gained nothing then: without the panel's lines a fractal was marched over the view itself there,
  with no first pass. Now it's drawn into a picture first on a screen at any share (in software drawing 581 ms to 318 close
  to it).
  In the headset (24 December, which marches over the view itself at 1.0 still), GPU ms at 1.0, 0.7 and 0.5: the bulb from
  outside 12.7, 12.2 and 10.4, close to it 52.7, 20.3 and 12.9, deep down 53.6, 19.7 and 11.7; the sponge 12.9, 6.1 and
  4.2, at an edge 18.9, 12.9 and 12.8; the Mandelbox 20.3, 12.9 and 12.7, close to it 103.7, 55.2 and 31.4, deep down 89.4,
  34.8 and 22.9. (Times of some 12.8 are the headset's own doing: it draws as much of its view as that takes.) So at 0.5
  only the Mandelbox misses 72 fps, close up and deep down.
  Left to try: a pass at 16 by 16 before it (some 5%, simulated).
- Automatic resolution in the headset (24 December, the user's pick over a faster Mandelbox beside it; `march_share.rs`):
  the share starts at the map's and follows what the headset can keep up with. The headset resizes its view by itself
  till the GPU is 93% busy, so the share only holds that size over 0.8 of the whole: the fractal's as sharp as the rate
  allows, the panel and the drone sharper than before. In the headset (`march_time.gd --auto`), held still, 72 fps in all
  six views, the share the same from wherever it starts: the sponge whole 1.0, at an edge 0.5, the Mandelbox whole 0.5,
  close to the bulb 0.3, close to the Mandelbox and deep down it 0.2, the least: 140 pixels across an eye close up (306
  at a held 0.5, at 32 fps), visibly blocky, its small holes gone. In 25 s dives into each (`--fly`) no second under 69
  fps. A flight that began in a heavy view was slow for its first two seconds; the rule then waited for the headset's own
  resizing, and doesn't since (not timed in the headset again).
- The Mandelbox's drawing made faster, its look the same (25 December, the user's pick over fewer frames a second or
  leaving it as coarse). A round of a point costs some half of what it did, a point's rounds are its own as soon as a float
  holds them, and how far the fractal is is told closer and sooner, by the cube its orbits stay in (docs/research.md):
  a ray takes 9 steps for 11 close up. A view's numbers now fit the memory the headset's GPU reads fastest
  (docs/quest.md). In software drawing at 480 by 270, whole frames, some 14 ms of them with nothing drawn: close up 83 ms
  to 40, deep down 51 to 25, where it's densest 83 to 33.
  In the headset (25 December) it gained less: whole frames at a held 0.5, before and with it, close up 31.4 ms to 22.9,
  deep down 22.9 to 14.2. By automatic resolution, 72 fps in all three views, pixels across an eye: whole 540 to 744,
  close up 140 to 176, deep down 200 to 268. Close up it still ends at the least share, 0.2, its small holes smeared.
  The fewer the pixels the more each costs there: 94 ns at 428 across, 108 at 306, 172 at 176 (perhaps as rays side by
  side then differ more, and the GPU waits for the longest of a group: not looked into).
- Then its rays stopped feeling their way along the walls (25 December, `march/arcs.rs`, docs/research.md; the user's yes
  to one more speedup): a ray goes in one step to where it first comes too near, 0.9 steps close up for 9.3, 2.7 deep down
  for 5.9 and 1.3 where it's densest for 16. And a point met and the four about it that its light is told by share the
  rounds that fold them alike. The same forms, colors and light; a wall's far edge against the sky is a line now, where
  rays that ran out of steps drew a haze. In software drawing at 480 by 270, its marching alone: close up 30 ms to 11,
  deep down 19 to 14, where it's densest 26 to 11, whole 33 to 30.
  In the headset (25 December; warmer than the last time, 46 to 47 °C, and its system updated in between), by
  automatic resolution at 72 fps, pixels across an eye: close up 176 to some 345, off the least share at last; whole
  744 to 718 and 758; deep down 268 to 245, 9% fewer. Whole frames at a held 0.5: close up 22.9 ms to 13.9, with more
  pixels; deep down 14.2 to 15.7. Held at 1.0, which has no first pass there and which automatic resolution leaves
  within a second, deep down took 45 ms and takes 88. A dive of 25 s: its first second at 66 fps, begun at 318 pixels for
  276 before, the rest at 69 or more.
- On the Mac that halved the frame rate of a fast dive (found 31 December): steps by arcs are dear, and far from a wall
  they save too few. Now each view takes the sort of steps that's the cheaper there, told by a ray a frame tried both
  ways (1 January 2027, `march::arcs::Tried`, docs/research.md), and each sort has a shader of its own: one that held
  both had a GPU work at fewer pixels at once. The dive on the Mac, frames a second: 103 before the arcs, 51 with them,
  83 with both sorts in one shader, 102 now, its longest frame 16 ms for 44. Held still at 1.0, close up 9.7 ms a frame
  as with the arcs alone, deep down 12.6 for 16.8, whole as before. At 18 views, 13 of them on that dive, the sort a
  view took was the faster each time. In the headset (the same day, 38 to 41 °C, cooler than the last time), by automatic
  resolution at 72 fps, pixels across an eye: close up 380 for 345, whole 788 to 800 for 718 to 758, deep down 268 to
  280 for 245.
- Four more, lists of steps in their maps' files (1 January 2027; docs/maps.md, "The flakes, the gasket and the halls"):
  the truncated octahedron's and the dodecahedron's flakes, the Apollonian gasket with windows, and the Kleinian halls,
  which are in the start menu. The picture against the engine, clicks, a drone far too big, and dives 40 to 120 decades
  down are tested in the cloud. Timed in the headset (below), not on the Mac.
- The Jerusalem cube (2 January 2027; a list of steps too, with "sleep" and "awake", docs/research.md). Tested as they
  are. Timed in the headset (below), not on the Mac.
- The Romanesco broccoli (2 January 2027, `march/buds.rs`; docs/maps.md): the first whose copies overlap and go on
  without end round a tip, so it's no list of steps. Tested as those are, and against bud-by-bud whole numbers 250
  decades down. Timed in the headset (below), not on the Mac.
- The newer ones in the headset (2 January 2027, a946bf0, 36 to 38 °C, `march_time.gd --fly=15 --dive=2` after 1.5 s
  held still): frames a second in the whole dive and in its worst second, and pixels across an eye after the first two
  seconds (the Mandelbox has 240 to 300 deep down).

  | Map | Mean | Worst second | Pixels across an eye |
  | --- | --- | --- | --- |
  | `mountains` | 71.4 | 70.2 | 462 to 658 |
  | `hilbert` | 71.3 | 68.8 | 716 to 878 |
  | `gyroid` | 70.9 | 67.7 | 370 to 466 |
  | `koch` | 71.5 | 69.9 | 408 to 500 |
  | `truncated_octahedron` | 71.4 | 70.1 | 402 to 586 |
  | `dodecahedron_flake` | 71.5 | 69.1 | 274 to 364 |
  | `jerusalem_cube` | 71.0 | 65.0, the first | 262 to 324 |
  | `kleinian_halls` | 70.2 | 66.2 | 156 to 210 |
  | `romanesco` | 70.4 | 55.8, the first | 156 to 178 |
  | `apollonian_gasket` | 68.0 | 59.3 | 122 to 136 |

  By the headset's compiler (Turnip) and the steps their rays take, held against the Mandelbox's timed views, they were
  to have, deep down: the octahedron 460 to 520, the dodecahedron 440 to 500, the gasket 390 to 445, the halls 330 to
  370, the Jerusalem cube 270 to 310, the Romanesco 150 to 200. So that told the octahedron, the cube and the Romanesco
  well, but the dodecahedron and the halls 1.5 to 2 times too fine and the gasket three times (why: not looked into;
  perhaps as a dive comes close to a wall, which the views weren't).
  Left: the gasket, at the least share (0.2) from its fourth second and still too slow, then the halls and the
  Romanesco, at the least share too: to be drawn cheaper, or coarse as they are.
- A solid fractal opens in the headset without a stutter (1 January 2027, `march_share.rs`, `march_low.rs`, `tests/xr_open.gd`).
  Its first frame had every pixel of both eyes marched, as its smaller picture wasn't drawn yet (the Mandelbox: 80 ms
  whole, 168 close up, 315 deep down), and it then began at the map's own share, 611 pixels across an eye where 270 to
  380 fit, for the half second till that was told. Now it's held unseen, as the surface maps are, while it's felt for how
  many pixels fit, under half a second, and its first frame has nothing of it. Seen whole it starts
  sharper than it did, close up softer, near what it comes to. In the headset (2 January, `march_time.gd --open=3
  --maps=mandelbox,mandelbox_near,mandelbox_deep,menger`) it's held 0.3 to 0.9 s, 1.8 with its shaders to be made, and
  then 1 to 3 frames in the first 1.5 s are late, the longest 23 to 34 ms, where 20 to 23 were missed in a row close up
  and deep down. Deep down it began at 130 to 222 pixels across an eye, and had 234 to 266 a second and a half later:
  what fits was taken as if all of the view were drawn, while the system had half of it drawn yet. Now it's what fits
  from its first frame seen, and no more while the system's part comes up. Timed there again the same way (2 January,
  a946bf0): deep down 242 to 296 across from the start, 2 or 3 frames late, the longest 26 ms; close up 338 to 362, 3 at
  most, 29 ms; whole, and where the newer ones start, 1,200 or more from the second opening on with one frame late
  (Koch's land 712, the halls 328). Held 0.3 to 0.6 s, and most of them 0.9 to 2.0 the first time after an install,
  while their shaders are made.
- The sponge's big walls no longer turn gray for a frame (25 December, seen by the user in the headset with a large
  drone). A wall's color is that of the level that cut the space before it, and for a space bigger than the view that was
  told by where the point lies across a cube some 100,000 drone units wide, where a float32 can't tell a point half a
  pixel before a wall 3 units off from one behind it. Now it's told by how far the cube's faces are from the camera. In a
  logged flight at 3.5 drone units from the walls, 27 of 120 frames had 2% or more of the picture gray, up to 25%, and
  at 6 to 13 units none; with it none at all, every other pixel as before.
- With the panel's Cavity or Outlines on (the screen's), the fractal's own picture keeps each pixel's normal beside its
  light, and that's laid over the view as a solid thing: no ray is marched twice. In the cloud (23 December) that adds
  some 4 ms of software drawing at 640 by 360 whatever the fractal, 5% or so of a near Mandelbulb's frame. The picture
  shakes 25 to 47% more with the lines as the view turns, still under half as much as `sierpinski`'s or
  `torus_strapwork`'s. On the Mac it adds about 1 ms. The Mandelbox has none (the user's pick from pictures): rough down
  to the pixel, it got grain from them.
- The sponge and the bulb stay on their own code: as lists they look the same and go as deep, but cost about 2 to 3 times
  the frame (`march.rs`). An equation typed in could come later, on the same arithmetic (docs/research.md).
- The sponge's and the bulb's edges smoothed, by the panel's Smooth Edges (the user's pick from pictures, 1 January
  2027; `march_corners.gdshaderinc`): one ray more at each corner between four pixels where the picture has an edge, and
  the lines of the panel's Cavity laid over the view without steps. As the view turns slowly it crawls 14 to 29% less in
  four views (what's off a picture of 16 rays a pixel and changes from frame to frame). Timed on 2 January: on the Mac
  40 to 50% more time a frame (at 0.5, close to the bulb 31 ms to 43, deep down it 34 to 48, at the sponge's edge 14 to
  20, deep in it 10 to 15); in the headset 72 fps either way, with 10% fewer pixels across an eye on the sponge (572 to
  514) and 20% fewer on the bulb (328 to 264), whose picture is softer for it. So by itself it's on for the sponge alone
  (the user's pick from the headset's pictures); the switch has off, sponge and both. Off, its passes and shaders aren't
  there. Seen whole from afar, the sponge's holes of a pixel or two take on some of the wall's color beside them, and
  get all their own from nearer. Worse: a filter over the finished picture, which leaves the crawling; each ray blended
  by how near it passes an edge, ragged on the bulb; the same work in more pixels, which takes 3 to 7% of the crawling
  away.
- Three versions of the Mandelbox, the user's picks from a sheet of twelve (1 January 2027): `painted_canyons`,
  `skyscrapers` and `slate_cliffs` (`tools/march_map.py`), lists of steps with no code of their own. In the cloud the
  picture agrees with the engine from outside, close up and 30 decades down, by both sorts of steps, and nothing moves or
  changes color as the drone nears. In software drawing at 640 by 360, close up, a frame takes some twice the Mandelbox's
  45 ms: 87, 83 and 107. To do: their times in the headset and on the Mac. If Slate Cliffs is too coarse there, the turn
  taught to the Mandelbox's own faster ways (`steps.rs`'s `Cube`), which know a box, a ball, a scale and nothing else.
- Three more with a code of their own (1 January 2027, the user's picks; they like the look of each, from the game's
  pictures): `gyroid` (caves in the walls of caves), `hilbert` (Hilbert's curve of space as a tube) and `koch` (a land of
  pyramids on pyramids), all by `tools/march_map.py`. In the cloud the picture agrees with the engine from outside, 6 and
  60 decades down, nothing moves or changes color as the drone nears, both eyes are right in the made-up headset, and the
  numbers hold at 1e-250. The panel's Cavity isn't on the land of pyramids (my choice): its edges go down to the pixel, as
  the Mandelbox's do. Timed in the headset (the table above), not on the Mac. By the headset's own shader compiler in
  the cloud (docs/quest.md) times the steps a ray takes, a pixel 6 decades down costs 4,600, 4,000 and 10,500 cycles,
  where the sponge at an edge costs 9,600, and that held 72 fps at 0.5.
- Mountains carved by water (the user's wish; their yes to the look from trial pictures and a clip, 1 January 2027): a
  land, `march/land.rs`. An island's big rivers are grown once and kept in the map's file, and each level between its
  points is twice as fine, its gullies running down the slope they're on, without end. The points are whole numbers, so
  the drone's ground on the processor and the one drawn, grown on the graphics chip round the drone, are the same: of
  262,144 held against each other at nine depths none differs. As on the other fractals nothing moves, sharpens or fades
  as the drone nears: a new level's detail comes in at a pixel. In software drawing at 1280 by 720 and 0.5, a frame takes
  what a near Mandelbox's does, 51 to 57 ms for 56. Known: such a ground gets steeper the deeper you go (cliffs fill a
  quarter of a dive's views at a million times nearer), and there are no caves or overhangs. In the headset it holds 72
  (the table above) and opens in a second; to do: its times on the Mac.
- To do if it goes on: its depth written, for anything drawn among it. In some places deep down the bulb is told over 100
  times nearer than what's seen of it (the estimate's own waves, 25 December), so auto scale makes the drone small there
  and it's slow to get on.

### [~] A hyperbolic map, as a separate place to fly: endless rooms in curved space

Endless twelve-sided rooms with pentagon windows (the right-angled regular dodecahedron, four round each beam), flown
from inside, light going straight as it does there. Flying forward does what a dive does on the other maps: each window
straight on looks some five times smaller than the last, so new detail keeps coming with the drone's size as it is.
Shrinking still works: at a beam the space looks flat, and auto scale flies as elsewhere.

How it fits (calculated in the cloud, 22 December; nothing tried in Godot or the headset):
- The rooms round any room are the same, so what to draw is listed once at load and nothing is built in flight.
- The drone's place is a room and a float64 pose in it; the room's address is exact, in whole numbers a + b phi. Each
  room is its neighbor's mirror image, so what they share agrees, and four colors go round the walls with no two that
  meet alike: every endless wall has one color.
- A 4 x 4 matrix a room, one more step for each corner in the shader (its place over its fourth number: straight lines
  stay straight), a ball about the head that serves both eyes. The nearest beam is always one of the drone's own
  room's 30. The core's flight is as it is, orbit too (below).
- The fog's end sets the load: with rooms 20 m across and made-up windows, a typical view has 434,000 triangles with the
  fog ending at 49 m and 825,000 at 56 m. The headset's own flights want under 800,000.
- The general form: any room whose walls all meet at right angles, flat boxes too; the map's file lists the walls.

Decided (the user, 22 December):
- Endless rooms, not one endless floor under open sky, nor a disc seen from outside (Escher's Circle Limit).
- Rooms 20 m across for a drone at its full size; 40 m tried beside it in the headset, then settled.
- A beam or wall is plain at first. Endless tiling on them comes last, with a plan of its own: the same problem as the
  fractal trees' bark, solved once for both.
- One color all along each endless wall, and an arrow on the HUD back to the room the flight started in.
- Rooms all alike but for the walls' colors; a few designs picked by a seed can come later.
- Its drawing was to start after the general fractal engine's nine-branch tree, whose parts it uses: a new kind of map
  in the game, mirrored copies, the drawing in batches, the export from Blender. The numbers need none of that and came
  first; then the bare beams too, with a simple drawing of their own to be moved onto the trees' later (the user, 23
  December).

The numbers are in (`crates/engine/src/rooms.rs`, 23 December): any room whose walls meet only at
right angles, curved or a flat box, checked as it's made; which room the drone is in and where in it; the nearest beam;
the rooms round a room. Tested with no picture on the dodecahedron, a room with two six-sided walls and a flat box:
1,000 windows out and back end in the same room and place, against the same way worked out exactly; circling a beam
turns the drone by 106.26 degrees; no beam is nearer than the room's own; how far the nearest one is never jumps. In the
cloud a step takes 0.3 microseconds, the nearest beam 0.2, and the 13,157 rooms that matter with the fog ending at 49 m
are listed in 24 ms, once a map. Left for its own step: an address and pose in a replay.

The bare beams fly in the game (23 December, tested on the Mac; not in the headset yet). The map is `rooms.rooms.json`,
made by `tools/rooms_map.py`: 20 m rooms, beams 1.2 m thick, drawn as far as 54 m in fog that ends at 80 m, the room the
flight started in orange. Auto scale and stop at surface work off the nearest beam.
- `rooms_flight.gd` flies through the window straight ahead, once round a beam (four rooms, back in the first), at a beam
  at full throttle (it stops, a thousandth of its size), and by the sticks. The picture was compared with sight lines
  followed exactly through the rooms: the same but at 0.3% of the pixels, all beside an edge.
- A typical view has 650 rooms and 300,000 triangles. Choosing them takes 1 ms a frame in the cloud. The fog at 60 m and
  the reach at 100 m would show more, for 670,000 triangles.
- Far rooms do swell as they near, and nothing bends: a beam stays straight and a pentagon a pentagon. A window straight
  ahead looks five times wider for each room flown (1.4 degrees from its middle to its edge at two and a half rooms, 7
  at one and a half, 37 at half a room), where in flat boxes as big it's about twice (16, 25, 55). It looks like a zoom,
  most of it in the last room.

Finding your way in them (24 December, tested in the cloud; not in the headset yet, so some of it may change):
- A click selects the beam it points at, as far as they're drawn (54 m), and keeps the point: orbit, zoom and tidal lock
  go about it till the drone is farther from it than that. Zoom ends at the beam's surface, or at one in the way. With no
  beam there the click lets go, as at the sky on other maps. With no point kept, orbit goes round the nearest beam, the
  point that was nearest as it was switched on.
- Orbit follows the curved space with the core's flight as it is: the core is told the point where it's drawn, 12 m off
  at the most, and a flat turn about there is exactly the curved one about the point itself, as far from it all the way
  and looking at it. The sticks turn the drone as fast as ever, so a far thing takes longer to go round, as the way
  round is longer: at 33 m, seven turns of the drone for one round, through some 40 rooms. A round goes on through the
  beams in its way.
- The arrow home stands round the HUD's ring and points the way to turn; within its circle it's a little house on the
  place itself. None in the first room. The way is exact after thousands of rooms.
- `rooms_flight.gd` clicks 40 ways against the picture, orbits a beam 33 m off once round, zooms in to it from both
  sides and checks the mark from 21 places; `xr_rooms.gd` checks the mark in the headset.

The order from here, each step flown before the next: all of this in the headset (both eyes, the fog, the rooms'
size, whether the swelling and orbit are comfortable, where the arrow stands); the
room's look, designed in Blender and exported, its drawing on the trees' own; Blender's drawing; the endless walls. To
watch for: in the headset the farthest room looks only 12 m away with 20 m rooms, which may feel cramped.

## 7. Housekeeping

### [ ] The headset's hold: its own endings, on the headset itself

`tools/quest_hold.sh`'s hold ends by itself (24 December): 30 minutes after the last test, without power, too hot, or
with its watch gone, as it's asked for 3 minutes at a time (`prox_close --ei duration`, from Meta's own command line
tool) and renewed by the watch once a minute. All of it seen only against a stand-in. To look at once on the headset:
- A hold left on for 5 minutes stays on: that a renewal does put the end off is taken from the tool's words alone. If it
  doesn't, the headset sleeps and locks after 3 minutes.
- The cable out for 2 minutes, lying down: held no longer, the app stopped, and `status` says "no power" once it's back.
  That's also whether the watch outlives the cable.
- The same on a face: the flight goes on. The app is stopped only if the sensor's last event says nobody wears it,
  which read right lying down.
- Whether the battery read every 30 seconds costs a timed test a frame.

Origin: the hold's first version, whose only own end was the 8 hours.
Last checked: 2026-12-24, on 2ccf9c8: 29 cases against the stand-in, with two shells.

### [ ] A 72 to 90 Hz budget as a formal target

### [~] PC VR confirmed

Origin: asked for by the user (24 December), for Steam. Last checked: 24 December, in a made-up headset alone.

Built: the Windows and Linux game flown in a PC's headset, by "Fly in VR" in its start menu or a launch option's words
(`docs/pc-vr.md`: how it starts and why not by itself, the controllers, what differs from the Quest's app). Left: a real
headset, by its "What to try in a real one", on SteamVR and on Meta's own program (the user's Quest 3 by Link on a
friend's PC is one way); then frame rates, and Steam's second launch option once the game has a page there.

### [~] The game as a download, for Windows, the Mac, Linux and the Quest

Origin: planned with the user (22 December 2026), asked for by them on the 24th. Last checked: 1 January 2027, on b40f2018.

How a version is made, from its number to its draft on GitHub, is in `docs/game-release.md`; what goes with it is in
`docs/game-release-notes.md` and `docs/playing.txt`. 0.1.0, an early test version (a pre-release), is out since 27 December
2026, 0.1.1 since the 28th and 0.1.2 since 1 January 2027: the same nine worlds, each with the bugs mended that were found
since the one before. Left:
- The next version's README link: it names the version (a pre-release has no "latest" page of its own).
- What no build has met yet: a PC's graphics card, a PC's headset, another Mac than the user's, a Quest 3S. The Mac's is
  signed but not notarized (which takes a paid Apple account: decided against, 23 December), so macOS blocks it till it's
  allowed once in System Settings.
- The Quest's app in Meta's store: `docs/quest-store.md`.

### [~] Slower PCs: the view in fewer pixels, and a plain word where the game can't run

Origin: the user's question, 2026-12-24 (the game to run alike on every platform).
Last checked: 2026-12-24, on f37ef43: works in the cloud, the processor drawing; no PC's graphics card has drawn it yet.

A screen's view is drawn in fewer pixels while the graphics card can't keep up, the same way on every map
(`view_share.rs`, `resolution.gd`; the panel's View, Performance, Auto Resolution: on for Windows and Linux, off on a
Mac), and a PC with no Vulkan or Direct3D 12, or without the game's extension, gets a message in place of a black window
(`start.gd`). What only a real PC can show, from any flight's log there (`resolution`, `pixels`, `hz` and the GPU's time
each second):
- Whether its driver tells the GPU's time. Where it doesn't (as on the Mac) the rule goes by trying, and takes seconds
  in place of one.
- How a laptop's chip that slows its own clock at light load, or warms up, moves the resolution about.
- That the frames really come quicker: on an old chip a dive's triangles may hold it, not its pixels, and fewer pixels
  don't help there. Next would be the pieces' own size lowered by the same rule.
- Direct3D 12 in place of Vulkan on Windows: never tried.

## 8. Later ideas

### [ ] More controls than the radio's switches

The radio's switches now limit how many features the user can use at once (auto scale, tidal lock, ...). Offered,
not decided (12 December): presets (one switch, one bundle of feature settings); more decided by context, like a
clicked object's scaling config; every feature a bindable action, with several devices at once (MIDI, foot pedals);
tap and hold; voice. Claude's pick: presets first (any controller, no new hardware; the panel's layers can store
them). The user will bring it up when the work gets there (21 December).

## Waiting on a verdict

The user's to say or to try (each written out in its item above):
- Auto Scale's Ahead First, flown at the sun in the Sierpinski and on other maps: on by default or not, and its slider.
- The smooth Darb torus's dives flown in the headset: the rung cuts' frames, 140 ms at worst the night before, 43 at
  most in the soak (465529d, bc7d2ce, b97f548; the headset's main thread item).
- The smooth Darb torus flown in a slow dive: the strap piece under the drone no longer gone at some 40 s (32188f0,
  the substitution floor's slow-dive item).
- By hand in the headset: Head Moves Drone with a gamepad flying, the orbit switch with the panel open, a gamepad's
  stale taps (the reviews' item); the Earth's sky from its start (the orb under the globe, the stars still); a smooth
  map's load, a short wait over black till it's whole (the smooth map's start item); a very first start (a new
  profile), its question answered by a trigger or a stick (`tests/xr_first_start.gd` passes in the stand-in headset).
- By hand in the headset: its own menu opened and shut in flight, then the headset taken off and put on again (the
  flight paused, the panel open after, a button flies on: `docs/design.md`, the settings panel).
- A map exported again while it's flown (desktop): loaded again in place, the drone where it was (`godot/reload.gd`).
  Tests pass on the Mac, an export from Blender 5.2.2 over the map being flown too; not yet flown by hand. The longest
  frame as it loads was 58 to 114 ms there; on 24 December 30 to 41 ms by a dive, and by the sticks on the smooth Darb
  torus 37 to 70, outside the maps' ticks and with no second map being made ready (`tests/reload_map.gd` says so; not
  looked into). A map changed in the first seconds of a flight there can still hold the drone a second or two, while its
  first surfaces are built. The Penrose plane's new map has a first tick of 0.1 to 0.17 s in the cloud: its giant levels
  all cut in it (`decide` and `finish` in `tick_cost()`). An Earth map keeps the tiles it has, unless
  the file names others or another shape (`take_tiles()`).
- An agent's map changes seen as they're made in the open Blender (the live bridge, on the add-on's main since 24
  December: `docs/bridge.md` there), and its Design panel's sliders. Tests pass on a Mac of GitHub's; not yet tried in
  the user's own Blender, on a copy of a map first. Its switch is off each time Blender starts, unless they'd rather
  have it stay on.
- The spectator view in Resolume or VDMX; the tree maps' branches at the tips or along each branch (section 5).

Older, unchanged:
- Detail at 70% in the headset; half-resolution sphere maps.
- The Penrose and Darb-i Imam maps' look in Godot against Blender's (pictures of both from one place, 23 December).
