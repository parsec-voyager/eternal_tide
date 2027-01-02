# Where things live

One line per source file, from each file's own opening comment (checked against the tree on 21 December 2026). A
file's comment is the authority: when this list and the code disagree, the code is right and this list is updated.
Several big files were split by the code review of 16 December 2026 into child modules (`mod x; use x::*;` in the
parent, `use super::*` in the child, `pub(super)` on what crosses).

## crates/core (physics, rates, flight features)

- `physics.rs`: the drone's flight model as one pure `step(state, commands, params, dt)`
  ([spec/physics.md](../spec/physics.md)).
- `rates.rs`: sticks to commands, thrust and rotation rates ([spec/rates.md](../spec/rates.md)).
- `features.rs`: the flight features (brake, auto scale, scale and zoom, lens clip, stop at surface, tidal lock,
  gravity, orbit, wrap, loop, the HUD's readouts; [spec/features.md](../spec/features.md)). `ahead.rs`: auto scale's
  Ahead First, what's ahead of the drone and what a step makes of its size.

## crates/flight (the flight both hosts share)

- `scene.rs`: a scene's settings groups (the add-on's names) made into the flight the core flies.
- `drone.rs`: the drone as the core flies it for any host: its pose, the controller's raw axes, the features.

## crates/engine (the endless-map engine)

The floor's tick and decisions:
- `tick.rs`: the floor's tick measured (where the drone is in the floor's levels, up to the giant levels' edge).
- `settle.rs`: the tick's decisions in flight (which finished builds to write, which drawn levels to keep, which
  levels to build ahead of a dive, which builds to hold back for a new level).
- `records.rs`: each level drawn and each finished build still to write.
- `frames.rs`: the 3D frames' builds due in a tick (which levels, how many cells, round where, at what priority).
- `motion.rs`: the drone over its surface, smoothed, for building ahead of it.
- `cell_floor.rs`: a cells map's floor kept from tick to tick. `sub_tick.rs`: the same for a substitution map.
- `giants.rs`: a floor's giant levels (too big to draw), their edge and answers. `rule_giants.rs`: a substitution
  map's giant levels' answers. `inside.rs`: which of a level's bars a point is in (the giant levels' tint).

The point below and the map's surface:
- `below.rs`: the point of a mesh's surface nearest a point; `below/places.rs` (where each world's map is in
  today's), `below/world_text.rs` (a world's text shared, and found by its hash), `below/surface_about.rs` (the map's own
  surface about a point as cells), `below/others.rs` (the near faces no walk from the point below comes to: other parts,
  and the same part by a way round; and the fold that's nearest of all). `seams.rs`: that surface's cells made to meet
  side to side, for drawing.
- `chart.rs`: charts (the shape a mesh's faces stand for); `patch.rs`: polynomial patches.
- `smooth.rs`: a smooth chart's points in floats (subdivision limit surfaces); `smooth/exact.rs` (exactly),
  `smooth/steps.rs` (a lattice's steps on it), `smooth/nearest.rs` (a face's nearest point).
- `subdivide.rs`: a few faces split by their scheme's rules, exactly. `supply.rs`, `supply_bounds.rs`: what a
  smooth chart's trees ask for, and its faces' bounds, answered from the mesh itself. `turns.rs`: the lock the frame
  and the builders ask it through, the frame's turn always next. `weights.rs`: its points as blends of others.
- `threads.rs`: the threads started here that nobody waits for, for a host to see them end.
- `numbers.rs`: exact numbers (for scales no float can hold) and their way back to floats.
- `closest.rs`: the nearest point of a set of triangles, the first a ray hits and all that it goes through, those in a
  box, and the ones that look biggest from a point. `behind.rs`: what's wholly behind such big ones, for an eye.
- `faces.rs`, `centers.rs`: a labeled mesh's faces and the point below as each face sees it.

Floors:
- `floor.rs`: a surface map's plain floor near the camera.
- `cells.rs`: a square or triangle map's cells near a point; `folds.rs`: a face's other folds near it, for that walk and
  the plain floor's. `ground.rs`: a cells map's levels with no build: where each
  is, on the surface by all of its polynomial at the foot, and how far that holds.
- `rule.rs`: substitution rules (the data in `crates/engine/rules/*.json`). `keep.rs`, `kept.rs`, `level.rs`,
  `levels.rs`: a substitution map's tiles near the drone and its levels kept between builds.
- `sub_ground.rs`: a substitution map's levels with no build; `sub_ground/face_model.rs`,
  `sub_ground/point_below.rs`, `sub_ground/supertiles.rs`. `sub_floor.rs`: a substitution floor level in one call.
- `bars.rs`: a level's bars as polygons; `motif.rs`: the floors' motifs; `tiling.rs`: convex polygons and their
  cuts.

3D frames:
- `near.rs`: a level's corners and edges near a point; `near/keys.rs`, `near/rhombs.rs` (Penrose),
  `near/girih.rs`.
- `mesh.rs`: a mesh's lattice near a point; `mesh_pieces.rs`, `mesh_giants.rs`: a surface map's frames levels and
  giant levels. `giant.rs`: a giant level's pieces on a mesh's lattice, exactly.
- `sub_pieces.rs`, `sub_giants.rs`: a substitution map's frames levels and giant levels.
- `layout.rs`: pieces laid out on lattice points; `solids.rs`: pieces as solids; `pieces.rs`: giant pieces cut to
  a window; `view.rs`: which pieces are shown.

Sphere maps:
- `sphere_chart.rs`: conformal charts of the sphere, exact at any depth. `sphere_exact.rs`: points of the cube on
  the sphere with as many digits as a depth needs.
- `sphere_world.rs`, `sphere_plan.rs`, `sphere_pieces.rs`, `sphere_giants.rs`: the cube sphere map's world, its
  shader's plan, its frames and giant frames. `sphere_ico.rs`, `sphere_ico_pieces.rs`, `sphere_ico_giants.rs`: the
  icosahedron's. `sphere_sierpinski.rs`: the Sierpinski motifs. `planet.rs`: a planet's image under the motif.

Every fractal map: `place.rs` (where the map is in a fractal, exactly, at any depth, and when its world is due to be
scaled), `surface.rs` (what a flight asks of its surface: how far the nearest is and which way, how far a line may go,
where a move or a ray meets it).
- Solid fractals: `march.rs` (what a view and a ray ask of one), `march/folds.rs` (the Menger sponge by folding),
  `march/bulb.rs` (the Mandelbulb), `march/curve.rs` (a number with its slopes and second-order curve, for any
  formula), `march/steps.rs` (any other, as a list of steps: the Mandelbox), `march/file.rs` (such a list read
  from a map's file), `march/arcs.rs` (long steps along a ray for those that fold at a box and a ball),
  `march/shader.rs` (such a list's shader, written from the same arithmetic), `march/buds.rs` (the Romanesco),
  `march/waves.rs` (the nested gyroid: a smooth wave's caves at every size), `march/cubes.rs` (Hilbert's tube, and any
  solid whose cubes are made of smaller ones by a table), `march/koch.rs` (the land of pyramids on pyramids),
  `march/land.rs` (mountains carved by water: an island's rivers, and how far a point or a ray is from the ground;
  `land/point.rs`: a point between four others, in whole numbers, which the graphics chip works out alike;
  `land/window.rs`: the points kept round the drone, each level twice as fine). `examples/island.rs` grows an island.
- Maps made of copies of themselves (trees, a forest): `copies.rs` (a flight in one), `copies/rules.rs` (a map's kinds
  of piece and their copies, read and checked), `copies/disk.rs` (a flat round piece as an eye sees it: the ground, a
  leaf), `copies/block.rs` (a box likewise), `copies/bend.rs` (a horn bent round a part of a circle), `copies/address.rs` (which piece, by the steps up and down from home),
  `copies/place.rs` (the place in a piece), `copies/near.rs` (the pieces near an eye), `copies/search.rs` (the nearest
  of them, the first a line meets), `copies/shown.rs` (which solids are drawn from an eye, and the numbers each is
  drawn from), `copies/ends.rs` (how far a solid's ends stand out of the others, and how much of a box's sides shows,
  so that what's inside isn't drawn), `copies/cells.rs` (kinds that are nothing but smaller copies on a lattice: the
  Cantor cubes, the Sierpinski tetrahedron), `copies/digits.rs` (those two's old map files read as copies).

Others: `rooms.rs` (endless rooms, flat or in curved space: which room the drone is in and where in it, the rooms round
it, the nearest beam; `rooms/beams.rs`: the beams' surface, measured and as triangles, and the first one a ray meets;
`rooms/sight.rs`: the rooms in view from a place; `rooms/marks.rs`: points kept as the drone flies on, for a click,
orbit and the way home), `mandelbrot.rs` (the Mandelbrot floor's exact numbers; `mandelbrot/drawing.rs`: the reference
orbit and skip-ahead tables a floor is drawn from, the next ones made on threads of their own), `hash.rs` (the engine's
fast hash).

## crates/surface (a surface map flown, whoever draws it)

Between the engine and its hosts: what a host needs to fly a map without knowing how it's made. Blender's binding flies
its maps whole by it; Godot reads its maps by it and has its own floor and frames, which draw by shaders and instances
on the GPU.

- A map's data (the Blender add-on's, or a map file's): `lib.rs` (`Surface`, a map read, checked and ready to ask),
  `complete.rs` (what the data leaves out worked out: a file for a host that reads files, a mesh fitted), `polygons.rs`
  (a mesh with faces of five or more sides cut into tiles the lattice has), `labeled.rs` (a substitution map's tiles by
  their labels), `shape.rs` (the 3D frames' solids), `constants.rs` (how a floor is drawn: the shares, slacks and
  margins both hosts build by).
- The flight over one: `flown.rs` (`Flown`: a tick of all it draws), `place.rs` (the point below, loops, recenters,
  crossings), `floor.rs` (which levels are drawn, built and kept: built on the workers in flight, all at once at a
  start), `plain.rs` (the map's own surface), `frames.rs` (the 3D frames' levels, instanced and giant) with
  `frames_ground.rs` and `sphere.rs` (what they stand on: a surface map, a sphere map), `laid.rs` (a build as the arrays
  a mesh is made of), `pool.rs` (the workers and their queue).
- `tests/` makes its maps itself (`common/mod.rs`), as the add-on hands them over.

## crates/earth (Google's 3D tiles)

`google.rs` (where Google's are, the player's key, why it's refused), `session.rs` (the request Google bills: when it's
made, how many were, and the most there may be), `tileset.rs` (the tileset streamed: its tree, tiles loaded, what a view
draws, the ground), `loader.rs` (fetching and decoding threads), `pace.rs` (how many requests at once the line carries), `records.rs` (a tileset's JSON flattened), `content.rs` (a tile's glTF decoded), `ground.rs`
(a tile's ground for rays and nearest points), `flight.rs` (what the flight asks of the tiles), `geo.rs` (the Earth's
shape, as an ellipsoid for Godot, a sphere for the add-on or any shape it's wrapped onto), `shape.rs` (that shape, read
from its file), `synthetic.rs` (a small made-up tileset for tests), `made_up.rs` (a whole made-up planet), `threads.rs`
(those nobody waits for, for a host to see them end). See [earth.md](earth.md).

## crates/godot (the Godot extension)

Surface maps (`ErSurfaceMap`):
- `lib.rs`: the node: the engine's floor, its tick, the builds' uploads. `util.rs`: shared helpers (including
  `placeable()`, `drawn_within()`, `linear_uniform()`). `readouts.rs`: the stats line, the trace, what tests ask.
- `reloaded.rs`: where the drone is, found again on the map loaded again from a changed file.
- `map.rs`: a map file as the add-on's `tools/export_map.py` writes it, loaded.
- `patches.rs`: a cells map's floor levels drawn with no builds, and every floor level's draw order, kept from frame to
  frame (`Ranks`). `sub_patches.rs`: a substitution map's.
  `rungs_ahead.rs`: the thread that cuts a dive's next levels' tiles for it, and a climb's near the top
  (`--rungs-ahead=0`: none).
- `built_levels.rs`: the floor's built levels, uploaded as they land. `floor_view.rs`: their pieces outside
  the view blanked (laid by `mesh_data.rs`'s `finish_pieces()` as they're built). `workers.rs`: the floor's build threads.
- `plain.rs`: the map's own surfaces under every floor level. `rays.rs`: rays against a surface's triangles.
- `frames.rs`: the 3D frames; `frames/builder.rs` (the build thread and queue), `frames/frames_map.rs` (the
  exported frames), `frames/layout.rs` (level objects, LODs), `frames/view.rs` (the pieces outside the view not
  sent to be drawn), `frames/inside.rs` (the beams' faces turned away left out, but not with an eye inside one),
  `frames/solids.rs`, `frames/giants.rs`, `frames/sphere_worlds.rs`.
- `mesh_data.rs`: meshes as Godot's renderer keeps them, made off the main thread and uploaded in chunks.
  `meshes.rs`: meshes made once and kept by key. `warmer.rs`: a smooth chart asked ahead of the drone.
- `threads.rs`: the threads let go to end by themselves, waited for as Godot closes: it takes the engine out of memory
  then, and one still at work crashes the app. Never drop a `JoinHandle`: join it, or hand it to `let_go()`.
- `pace.rs`: a dive's pace held to what the frames can take (Ease Fast Dives).
- `view_share.rs`: how many of its pixels a screen's view is drawn in, by what the graphics card keeps up with (any
  map's; `godot/resolution.gd` sets it).
- `first_draws.rs`: a surface map's shaders drawn once with its first picture, so no later frame waits for their
  pipelines.
- `edges.rs`: Blender's cavity and outlines in the headset: each mesh's corners know how deep they are under the faces
  past their flat face's sides and how those look, and the material draws the lines from that.
- `low_pass.rs`: a floor drawn through a lower-resolution pass (auto resolution). `march_low.rs`: the solid fractals'
  own, both of a headset's eyes in one picture, the coarser pass before it that its rays start from, and with the panel's
  Smooth Edges the one after it that smooths them;
  `march_share.rs`: how big that picture is in a headset, by what it keeps up with. `march_land.rs`, `land.glsl`: a
  land's ground, grown on the graphics chip round the drone and kept there as pictures of heights.
  `xr_region.rs`: the part of its pixels a headset draws the view in.

Other map kinds: `sphere.rs` (`ErSphere`; `sphere/globe.rs`, `sphere/passes.rs`), `planet.rs` (a sphere map's planet
tiles), `mandelbrot.rs` (`ErMandelbrot`), `march.rs` (`ErMarch`, the solid fractals), `rooms.rs` (`ErRooms`: endless
rooms; `rooms/look.rs`, its drawing, to move onto the tree engine's; `rooms/told.rs`: the walls crossed as a flight's
log has them), `copies.rs` (`ErCopies`, maps made of copies of themselves; `copies/batch.rs`: what's drawn, picked on a
thread of its own; `copies/view.rs`: what of that is outside the view and isn't drawn; `copies/cut.rs`: a solid's levels
of detail, and which it takes; `copies/mesh.rs`: their meshes; `copies/cells.rs`: the pieces a ray is followed into),
`solid.rs` (what the solid fractals and those have alike: selection, the height, a follower), `earth.rs` (`ErEarth`),
`google_key.rs` (`ErGoogleKey`: the player's key for it, found, tried and kept), `scene.rs` (`ErScene`: a Blender scene
of objects; `scene/shapes.rs`: its meshes made ready to draw, `scene/flat.rs`: a flat-shaded one's corners and faces,
`scene/parts.rs`: a big one cut in parts drawn by themselves, `scene/closed.rs`: whether it has an outside only,
`scene/seen.rs`: what nobody can see of a big scene left out, `scene/doubles.rs`: copies lying on what they're of).

The rest: `drone.rs` (the drone's Godot side; the flight functions every map class has), `syphon.rs` (Syphon out on
the Mac), `window.rs` (test windows kept behind), `process.rs` (the process's memory for the flight log),
`vr.rs` (whether a PC has a headset's program, for the start menu).

## blender (the add-on)

Its own README, AGENTS.md and docs say what's where; each module's opening comment is the authority.

## crates/python (the Blender add-on's binding)

`eternal_tide_core._native`: `lib.rs`, with `py_flight.rs` (physics and rates), `py_features.rs`, `py_drone.rs` (the
shared flight), `py_map.rs` (a surface map flown, `SurfaceMap`, and a sphere map's 3D frames, `SphereFrames`:
`crates/surface`'s), `py_copies.rs` (a solid fractal made of copies of itself, `CopiesMap`, and why the game wouldn't
open such a map, `copies_problem`), `py_mandelbrot.rs` (a Mandelbrot floor's place and reference orbit), `py_sphere.rs`
(sphere maps' worlds, floors and planets), `py_earth.rs` (their 3D tiles) and `py_convert.rs`. The add-on hands over what a map is made of and, each tick, where the drone is;
what comes back is what changed of what's drawn, as the arrays Blender keeps. It has none of the math of its own.

## godot/ (the game's scripts)

- `start.gd`: whether this computer can draw the game, looked at first: if so the scene's root becomes `main.gd`, else a
  plain message says what's missing.
- `main.gd`: the scene's root: loading maps (`ErSurfaceMap`, `ErScene`, `ErEarth`, ...), settings, the flight log,
  sky and fog.
- `fly.gd`: the camera's flight (the camera stays at the origin and the map is drawn about it), autopilot, replay.
- `xr.gd`: the headset (OpenXR): the rig, the controllers, the layered HUD and panel, performance levels, the
  pause under the headset's own menu. `xr_screen.gd`: the picture of its HUD's shapes and text, the text laid out a piece
  a frame.
- `ui.gd`: the settings panel, from `ui_layout.json`; profiles; the maps' folders. `hud.gd`: the screen's HUD.
- `gamepad.gd`, `bindings.gd`, `pads.gd`: controllers and their bindings. `helm.gd`: who has the controls: which device
  flies, what a flight goes on with while the panel or a menu has it, and whose a press is; whatever reads a controller
  asks it. `easy.gd`: the Easy controls, one hand
  pushing and the other looking, on every device (the engine's side: `look.rs` in crates/flight).
- `menu.gd`: the start menu and the pause menu, over a live world; `worlds.json` and `worlds/` name and picture the
  worlds it lists, and `worlds.json` says what folders they're in, here and in the panel. `lesson.gd`: the first lesson,
  through three of the knot's gates (`ErSurfaceMap.gates()`, `frames/gates.rs`).
- `earth_key.gd`: the player's own Google key for the Earth: which maps are locked without it, the menu's page for it, and
  what Google's no means; `key_by_wifi.gd`: that key from a phone to the headset. See [earth.md](earth.md).
- `notice.gd`: what keeps the game from flying, said over the view: a map that can't be opened, a radio or gamepad that
  isn't connected.
- `sound.gd`: the wind and the Drone Sound (the panel's Sound tab), there only while one is on; `sounds/`: their loops,
  the wind made by `tools/make_wind.py`, the drone's by the add-on's `tools/make_sounds.py`.
- `resolution.gd`: the view's resolution on a screen, lowered while the graphics card can't keep up (the panel's Auto
  Resolution), one way for every map.
- `reload.gd`: the open map's file watched, and the map loaded again in place when it changes.
- `link.gd`, `spectator.gd`: a pilot's flight sent to those watching (the spectator view).
- `args.gd`: the run's arguments (on the Quest also `user://launch_args`).
- `vr_controllers.tres`: a PC's headset's controllers' buttons, by OpenXR ([pc-vr.md](pc-vr.md)), made by
  `tools/vr_controllers.gd`; the Quest's app has Godot's own.
- Shaders: `fog.gdshaderinc` (the fog, the same formula in every material), `look.gdshaderinc` (the unlit look),
  `air.gdshaderinc`, `earth_sky.gdshader` and `stars.gdshaderinc` (the Earth), `air_shape.gdshaderinc` and
  `shape_sky.gdshader` (the Earth on another shape), `sky.gdshader`, `sphere*.gdshader*` (sphere maps),
  `march_*.gdshader*` (the solid fractals: a ray a pixel), `copies*.gdshader*` (trees: each solid's corners worked out
  from its 16 numbers; branches, disks, and what the eye may be inside of each have a material, and what's small
  beside how far off it is, nearly all of a tree, three short ones, `copies_twig`, `copies_line` and `copies_leaf`;
  boxes are `copies_block`, those a few pixels wide `copies_chip`; horns and arches, parts of rings, are `copies_bend`,
  those a few pixels wide `copies_bow`; `copies_cube`, `copies_tetra` and `copies_cells`: the Cantor cubes and the
  Sierpinski tetrahedron, a few triangles to find a piece and each pixel's ray followed on inside).
- `lines.gd`: Blender's outlines and cavity on the screen's picture, a compute shader on the camera's compositor.
  `edges.gdshaderinc`: the same in the headset, drawn by the solid things' own materials (`edges.rs`).
- `tests/`: about 190 test scripts; [testing.md](testing.md) says which to run when.
