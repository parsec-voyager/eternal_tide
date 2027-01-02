# The maps

Facts about particular maps: how they're made, what they're made of, and the lessons each taught. How maps are built in
Blender in general is in [blender/docs/maps.md](../blender/docs/maps.md); the design rules are in
[design.md](design.md). The Godot game's maps are exported from Blender into `godot/maps/` (git-ignored); on the Mac
`fly <map>` flies one. A map exported again while it's flown there is loaded again in place, the drone where it was
(`godot/reload.gd`; not in the headset, whose maps are packed in the app). One that can't be opened says so over the
view, with the reason (`godot/notice.gd`).

More than a dozen maps are listed in folders, in the settings' Maps tab and on the start menu's Worlds page alike (the
user's, 27 December 2026: "grouped in a few folders", a column of their own beside the settings' list of tabs):
Tilings, Fractals, Blender, Earth. A map's folder is told by its kind, which its file's name ends in
(`<name>.<kind>.json`), so one exported tomorrow is in its own with nothing to edit. `godot/worlds.json` has which kinds
are in which; a kind that's in none is in the first, so a new kind of map gets its folder there and its place in
`ui.gd`'s `KINDS`. A dozen or fewer are shown together with no folders, the download's nine among them.

The lens clip's Bounded is off on every map but `vr_drone_simple` and `zoom` (the user's, 26 December 2026), whatever a
map was exported with: the user's scenes all have it on. The two are named in `godot/ui_layout.json` (`own_on`); a map
where it was changed in the panel keeps that.

The HUD's horizon is off on every map (the user's, the same day: "off by default on all maps"), the same way: `own_on`
with no map named. 34 of the user's 41 maps have it on, in the settings they were made with and in those a click on the
map puts on, so what `own_on` holds at its default a click doesn't change either (`keep_setting()`). One saved as on for
every map, as the panel did until 7 December 2026, isn't read any more; a map's own is.

The HUD's crosshairs and velocity marker are on, on every map (the user's, 27 December 2026: "on by default on all
maps"), the same way. The crosshairs are off by the add-on's own default and in every map made with it, so their line in
`ui_layout.json` has the game's (`default`).

## Scene maps (a Blender scene of objects)

Exported by the add-on's `tools/export_scene.py` (the meshes as glTF, each object's place and color, the scene's
flight settings) and flown by `ErScene` (`crates/godot/src/scene.rs`). Godot makes levels of detail for every mesh of
a scene map as it loads (`scene/shapes.rs`, cached): on the user's vr_drone_simple map they took the headset from 38 to 72
fps at the start view.
- Objects alike share one mesh, whether they're linked copies in Blender or each has its own that comes out the same
  after its modifiers: the exporter tells by the corners, faces and normals. 198 copies of trees went from 117 MB to 1.
- A flat-shaded object (Blender's default) has one corner a place in the file, and `"flat"` in the map's says so: the
  game works out each face's own way. With a corner for each face, as until 27 December 2026, Godot could make it no
  coarser levels, which move a corner only if it's the only one there. The coarser ones are shaded from corner to
  corner, and drawn only where the faces they shade over are under 2 pixels (`scene/flat.rs`, `scene/shapes.rs`). Its
  outlines, black whatever the shading, don't wait for that in a scene of over a million triangles: they're drawn by
  coarser levels from where those are half a pixel off (since 1 January 2027).
- In a scene of over a million triangles, a mesh of over 32,768 is also kept cut in parts of up to 8,192 near each other
  in space (`scene/parts.rs`), and drawn so from near by: a mesh's level of detail goes by the nearest point of its box,
  so a tunnel, or thousands of copies made by an Array, were drawn at their finest all round the camera, and what's
  behind it too. From farther off an object is drawn whole again, where its coarser levels make that fewer triangles: a
  net of wires has next to none, and stays in parts. Smaller scenes have the headset's cavity lines from their meshes'
  own sides (`edges.rs`), and aren't cut.
- What nobody can see of such a big scene isn't drawn (`scene/seen.rs`, since 27 December 2026). In the headset it goes
  by how many triangles in the view the graphics chip has to put in its bins, some 0.8 million at 72 fps: six scenes of
  0.9 to 2.4 million ran at 37 to 57.
  - And by how many are sent to the chip at all, some 2 ms for a million that it then finds to be off the picture or
    turned away: 60 to 80% of six scenes'. So a mesh of over 1,000 triangles that no more than three objects share is
    sent in groups, each of triangles near each other that look one way to within 20 degrees, and only the groups some
    eye may see (`scene/groups.rs`, `scene/sheet.rs`, since 2 January 2027). Its outlines are a surface of their own for
    that: they're the faces that look away. 15 to 60% fewer triangles are sent in most big scenes, for 0.3 to 0.9 ms of
    the cloud's processor in a fast dive.
  - An object out of both eyes' views. Godot leaves those out by one view that holds both eyes' and starts at the eyes,
    so in a scene of smaller and smaller copies all those right about the drone, nearer than what's drawn, were sent.
  - A closed object's far sides, from outside it: a third of all triangles, the outlines counted. The game finds out by
    itself which objects are closed (`scene/closed.rs`); a small hole, or a face turned over, does no harm, but a shape
    that's open, or has a loose piece turned inside out, is drawn from both sides (in Blender, Mesh > Normals >
    Recalculate Outside turns it back). In an object, or as the view's start cuts it, both sides are drawn too.
  - Whatever is wholly behind the biggest faces near by (`crates/engine/src/behind.rs`), a mesh or a part of one at a
    time. A wall of a few big faces hides best; one of thousands of small ones hides nothing.
  - Copies lying exactly on each other, of one color: one is drawn. (An object duplicated in Blender and never moved
    looks like one, and costs as much each time: a scene had one of 49,152 triangles 29 times.) `scene/doubles.rs`.
  - Where the faces of two objects lie in one plane and come out as near as each other to the last digit, the one drawn
    last is what's seen, so the objects are drawn in one order always (their materials' render_priority, and by which of
    a few alike shaders; past 2,040 objects some share a place in it, and can still trade theirs). By Godot's own
    order all those drawn from both sides come first, and a color came and went as the drone flew into an object and out.
    (A last digit apart, each is in front here and there, on some graphics chips more than on others. That's the scene's.)
- The corners are where Blender has them. Until 27 December 2026 Godot kept them on a grid of 65,536 steps across each
  mesh (its own way to spare memory): wires thinner than a few steps were bent, and small faces shaded wrongly.

**r6c_looper** and **r6c_configs** are no worlds to fly: small scenes for the tests `replay_smooth_scene` and
`follow_refused` (`r6c_configs`: three objects, each with scaling settings of its own). Since 24 December 2026 they're
in `godot/tests/maps/`, with their `.glb` and `.triangles`: the start menu and the panel list all of `godot/maps/`, and
the headset's app holds all of it. A map only tests fly goes there too (git-ignored as well: a new checkout needs both
folders' files), asked for by its path, `--map=res://tests/maps/<map>.json`.

**zoom** (the user's own `zoom.blend`): loops by 64 about Cube.051's origin, C = (-384, -192, -256). Four families
nested on C, each repeating exactly every 64 times: `spiral` (pairs of cubes per sqrt 2 step, turning 15 degrees
about a diagonal axis each step: 180 degrees per 64 times, a symmetry of the cube), `chain` (twisted tori), `cone`,
`icospheres`; other nests 500 to 770 units off. Each object has its own mesh with its size baked in. Exported with
`--start -634,-150,-176 --look -384,-192,-256 --drone-scale 10 --auto-scale`.
- The seamless center: linked copies of each family member scaled by 1/64^k about C fill the center down to 1e-8
  (`~/blender_scripts/zoom_seamless_loop.py`, idempotent), every object colored by its octave (six colors round the
  B = 127 plane). The small originals were off by about 1e-7 to 8e-7 world units (float32 at about 384 when made: up
  to 15% of a small link), and copies placed with `mathutils` (float32) sat about 3e-5 off: every member below a
  reference band is rebuilt from its band twin's mesh and turn, placed in float64. Check such geometry in float64,
  never with `mathutils` matrix math. Measured: frames one loop apart 71.5 dB alike (20.8 before).

**vr_drone_simple** (the user's own `vr_drone_simple.blend`, about 205 MB): loops by 8, auto scale about the
origin, 376 meshes. Families: Sphere (304: rings of small low-poly UV spheres, a main nest of sizes 2^(1/6) apart),
sphere_zoom (27 perforated lattice shells, 70 thousand triangles each), TwistedTorus (24, nested), Spiral,
HoneyComb, Cone, Cylinder, Suzanne; 4.27 million triangles in all. Colored by `round(3 log2 size) mod 9`, nine
colors walking the inset B = 127 square once per 8 times loop (`~/blender_scripts/vr_drone_simple_colors.py`).
Decimation was tried and dropped: it fills the lattices' holes and coarsens near spheres visibly; the LODs do the
job. Loops are seamless when diving into TwistedTorus.002's nest by zoom; shrinking in place off-center flings the
drone outward each loop (loops relabel about the nest's center), as in Blender.

## The forest

`forest` (The Forest in the game's list): plants on a round island, one of a kind, each made of smaller ones of its kind
on and on. Until 24 December 2026 it was 44 trees of four kinds; the user had those that were near copies of each other
taken out, to make room for real species, one after the other. The four left are a pine, an oak, a poplar and a maple
(the first tree drawn for this), any twig of which is flown into as a tree.

In the middle stands the first real species, a Queen Anne's lace (*Daucus carota*), for the spirals within spirals the
user loves in it. A head is an umbel: 55 rays from one place, each a golden angle (137.5 degrees) round from the last
and farther out, which is what makes the spirals; on each ray a small umbel of 34 florets, set the same way. As in the
plant, the outer florets' outer petals are the biggest, one floret in the middle of the head is dark red, and a ring of
thin, divided bracts is under it. Where the plant ends, this one goes on: every floret holds a whole head, 1/100 to
1/170 the size of the one it's in. The lace is taller than the trees, which it isn't outdoors.

Two more since then. A monkey puzzle tree (*Araucaria araucana*): a straight trunk with the scars of the branches it
lost, branches round it in fives, 55 stiff leaves along each in spirals by the golden angle, and three round cones whose
scales are set the same way; every leaf's tip holds a branch again, every scale's a cone. And a dragon tree (*Dracaena
draco*): a stout trunk that forks where it flowered, and each branch again, into an umbrella of 34 tufts of sword
leaves; in the heart of each tuft, where it would flower and fork next, stands a whole tree.

Made by a script, not in Blender:
`tools/copies_map.py vectors/maps/plane_2x2_strapwork.json forest vectors/maps/forest.copies.json` (the first map's sky
and settings are taken), and kept there; copied into `godot/maps/` like any other. How it's drawn and what it takes:
[TODO.md](../TODO.md), "A general fractal engine".

## The flakes, the gasket and the halls

Solid fractals drawn a ray a pixel, as the Menger sponge is, their looks the user's pick of 1 January 2027
(`vectors/maps/`, made by `tools/march_map.py vectors/maps/plane_2x2_strapwork.json <name>
vectors/maps/<name>.march.json`; each shape's numbers and why in `tools/march_shapes.py`, where they come from in
[research.md](research.md)):

- `truncated_octahedron`: 24 copies, one in each corner, each a third of the whole. At a quarter, where they just touch,
  it's a net too thin to fly at; at a third they overlap, its faces are walls with star-shaped holes, and there's a
  room in the middle.
- `dodecahedron_flake`: 20 copies, one in each corner, which just touch: open, with a big way in through each face.
- `apollonian_gasket`: balls packed till nothing's left between them. In the true one every ball touches its neighbors
  in a point and is closed, with nothing to fly through. So here each two that would touch cross at pi / 7 instead: a
  round window between them, at every size. Less and the windows are slits, more and little is left of the balls.
- `kleinian_halls`: rooms without end, each corner's ball turning space inside out: vaults with round windows, each
  into a smaller hall. It has no outside, and no sky but the fog's.

- `jerusalem_cube`: a cube with a cross cut through it from each side, and again through each of the 20 smaller cubes that
  leaves: 8 in its corners, each 0.414 of the whole, and 12 between them, 0.414 as big again. So the cross-shaped tunnels
  come in every size, each a way straight through. (2 January 2027)

Nothing on them fades in or moves as the drone nears. They keep their forms at any depth.

`romanesco`, the Romanesco broccoli, has a code of its own (`march/buds.rs`, which says how it's built): a cone of buds,
each a whole Romanesco, a golden turn round from the last and 1.047 times as small, in 5 spirals one way and 8 the
other. It's hollow and open at its foot: a drone can fly up inside, where the buds poke through the walls. Its colors
go from a bud's crease to its tip and back, by how high up each of the buds a point is in lies, so that what's seen
already keeps its color on the way in.

## The Pythagoras tree

`pythagoras`: the Pythagoras tree in three dimensions, cubes for its squares. On every cube stand two smaller ones, as the
squares on a right triangle's two short sides do: one 0.87 its size, leaning 30 degrees one way, and one half its size,
leaning 60 the other. The bigger ones, each on the last, curl into a spiral, twelve to a turn. In the plane that's all
there is to it; here the smaller cube is turned a quarter round too, to one side and at the next step to the other, so
every arm curls its own way out of the last one's plane. A cube goes on down into the one it's on, which fills the
triangle between the three. Its color is by its size, one of 20 round the wheel, each as light to the eye as the next, so
a spiral flown into goes through all of them. The first cube is the biggest: the tree stands alone in the sky.

It has as much detail at every size as there's room for, so in the thick of it there'd be more cubes in view than can be
drawn, and the smallest ahead would go away again on the way in. So its file says how fine it gets (`finest`, 0.0024
radians: 1.8 pixels of the Mac's full window and 1.1 of the headset's, where any other map is drawn down to one; in a
small window a pixel is more than that, and nothing's different), the same everywhere, and a dive only ever brings more.

Made by `tools/copies_map.py vectors/maps/plane_2x2_strapwork.json pythagoras vectors/maps/pythagoras.copies.json`.

## The Horned Sphere

`horned_sphere`: the Alexander horned sphere, a ball with two horns that reach for each other. Either one splits in two
before they meet, and the two pairs of prongs go through each other like a chain's links; in the gap between each pair's
tips the same goes on at 0.36 of the size, and so on for ever. No two horns ever touch, yet no string tied round one of
the ball's horns could be slipped off over all the smaller ones: that's what J. W. Alexander made it for, in 1924. Each
size has the next of four colors, its two horns two apart, and a horn gets thinner by the same share of every length, so
that it runs on without a seam however far it's followed. The horns themselves are smooth: what's new comes where they
end.

Made by `tools/copies_map.py vectors/maps/plane_2x2_strapwork.json horned vectors/maps/horned_sphere.copies.json --name
horned_sphere` (`tools/horned_sphere.py`).

## The Fractal City

`fractal_city`: nine squares of streets and towers on a plate in the sky. Every window of a tower is a small tower that
stands out of its wall, every roof holds a city a sixth as big, and so do the streets, and so on for ever, so wherever
it's flown into there's another city with streets wide enough to fly through. It's all boxes of whole cells, six to a
square. A wall's windows have the next of six colors (cream, gold, brick, plum, glass, aqua, and cream again), and a
window's windows the one after, so a tower is all of a piece from far off and has another color in it from nearer. Nothing
in it morphs or fades on the way in: each box comes once it's big enough to be seen, and stays.

It's as full as the game can draw: some 100,000 boxes all round the drone in most places, up to 200,000 in the thick of it
and 240,000 in a corner among walls of all sizes (a map of boxes alone may have twice as many solids as others, as each is
two triangles or so). For that its file says how fine it gets (`finest`, 0.004 radians: 4.6 pixels of the headset's); with
more, what's ahead would go away again on the way in.

Made by `tools/copies_map.py vectors/maps/plane_2x2_strapwork.json city vectors/maps/fractal_city.copies.json --name
fractal_city` (`tools/fractal_city.py`).

## The ice crystal

`crystal` (The Ice Crystal in the game's list): a snowflake in three dimensions. A flake is six arms round a plate; an
arm is a flat blade with a six-sided bar in it, three pairs of smaller arms at 60 degrees, as in a real one, a smaller
flake at its tip, and two spikes straight out of the plane with a flake on each. Through the middle goes a longer spike,
up and down, with three flakes on each half. So there's always a wide way between two arms, in any direction. Nothing
morphs or fades as it's flown to, it only opens into more detail: it's all boxes, each drawn just as it is from when it's
big enough to be seen.

How much there is to see goes by the sum of the copies' sizes, each to the power D, that makes 1: D is 1.56 here. At
1.77, with arms a third more and bigger, there were twice as many pieces a pixel wide as the game draws at once (120,000,
in the headset 80,000), and it left out those under 1.5 pixels or more. By the count (200 places, down to five copies
deep, all round the drone, at pixels of 1/1146, half as big again in the Mac's full window): 59,000 solids in a typical
place, more than 74,000 in one of ten and 88,000 at most.

Made by a script: `tools/copies_map.py vectors/maps/plane_2x2_strapwork.json crystal vectors/maps/crystal.copies.json`
(its shape is in `tools/ice_crystal.py`).

## The mountains

`mountains`: an island of mountains carved by water, in the sea, its look the user's pick of 1 January 2027. Its big
valleys are rivers grown first: the land rises everywhere, each river wears its bed down the faster the more land
drains into it, and mountains are what's left between them. From there on a formula takes over at any depth: each
level has gullies cut down the slopes of the one before, half as wide, and smaller ones into their sides in the next,
with the rock in layers, grass where it's gentle and snow up high. Nothing moves, swells or fades as the drone nears:
new gullies come in where they're a pixel or two wide. It gets steeper the deeper the drone goes: cliffs fill one view
in thirty at 250 times nearer and one in four at a million times. There are no caves or overhangs. The water is flat:
nothing opens up in it.

Made by `cargo run --release -p eternal_tide_engine --example island -- 1 256 > island.json` (the island: a seed, and
its points a side) and `tools/march_map.py vectors/maps/plane_2x2_strapwork.json land
vectors/maps/mountains.march.json --island island.json --unit 0.01 --name mountains`. Another seed is another island.
Where it comes from: [research.md](research.md), "Mountains carved by water".

## The cathedral

`cathedral` (The Cathedral in the game's list): a Gothic cathedral of bars and arches, open to the sky. Its parts are
whole buildings: a chapel's end is a window of two lights, each of them a chapel again, one in the evening sun's color and
one in the shade's, with a rose over them and a door under, which is a chapel too. A rose window is a ring of smaller
ones, and so are those; its middle is set back and holds the next, so it's a funnel of roses to dive down. Every bar of a
window's head, every pinnacle and every stage of a spire goes on in the same way.

Each side of a pointed arch is a part of a circle about the other side's foot, one solid (the engine's bend), and so are
ribs and rings. Two flat sides of different colors in one plane flicker where that's seen: a floor goes on under its
walls, its tiles end short of its edges, and posts go down into it.

What it draws goes by how wide its thinnest bars are more than by how many there are: a ring five pixels wide or less is a
flat band, two triangles a piece (`copies_bow`), which more than halved it. In views of the headset's size, by the count:
30,000 to 60,000 solids all round the drone and 180,000 to 450,000 triangles in the view, most at the portal (the forest:
190,000 to 250,000, and 330,000 over the lace's flower). How big the windows are (`WINDOW`, `DOOR`, `REACH`) is what sets
it: with bigger ones there was more than the game draws at once.

Made by a script: `tools/copies_map.py vectors/maps/plane_2x2_strapwork.json cathedral vectors/maps/cathedral.copies.json`
(its shape is in `tools/cathedral.py`).

## The small curved maps

`torus_cells`, `torus_penrose`, `knobs` and `knobs_triangles` (`vectors/maps/`) are for the tests, on machines that
haven't the user's own maps, which aren't public: a torus in flat faces with the strapwork, a smooth one with the
Penrose pattern, and a smooth body with three arms, in four-sided faces and in triangles, whose corners join three to
nine faces. `tools/curved_maps.py` makes them with the Blender add-on's own "Tile Selected Object"; its head says how.
It makes `godot/tests/tip_strapwork.json` and `tip_penrose.json` too, a smooth cone with its sharp tip, which one test
alone flies (`floor_by_a_tip`), and `pole_strapwork.json`, a smooth sphere in squares with 24 triangles round each pole,
for another (`by_a_pole`).

## The digit fractals

`sierpinski` (the Sierpinski tetrahedron: factor 2, the even-parity corners kept, the middle octahedron left out) and
the Cantor cubes (factor 3, 8 corners, a cross of 3 slabs left out), drawn as solid faces colored by direction (gems: +x
magenta, -x violet, +y gold, -y orange, +z cyan, -z blue), the corners shading the value. In the game they've been maps
made of copies of themselves since 25 December 2026 (`ErCopies`, `crates/engine/src/copies/cells.rs`); before that an
engine of their own drew them, cells on a cube lattice told by their digits, which opened up as they were neared
(`ErFractal`, the engine's `fractal.rs`, deleted that day: `git log --diff-filter=D -- crates/godot/src/fractal.rs`
finds them). Auto scale to the surface on all three axes, loop by the factor.

The Blender add-on has had them on the same engine since 24 December 2026, and they look there as they do in the game: its
`copies.py` and `copies_look.py`, by the binding's `CopiesMap`. A `.blend` from before opens as one. The add-on's
`tools/map_builds/build_fractal.py -- <out> --shape sierpinski|gems` builds one, and its `tools/export_map.py` writes it
as a `*.copies.json` (until that day, a `*.fractal.json`).

The Cantor cubes were the gem galaxy until 23 December 2026. Files made before keep `gem_galaxy` in their names (the
map, its recording, its flights), and the game shows such a map under its new name, with the settings and the picture
kept under the old one (`ui.gd`'s `RENAMED`).

Both should feel like zooming into a real object, not one that transforms as you get closer: "just one consistent shape
frozen in time" (the user, 23 December). On their own engine they opened up; made of copies nothing moves: a cube is
whole while it's under 6 pixels wide (the file's `endless.fractal.pixels`; the user's pick of the look, "Fine specks", 24
December), and what opens it is only its gaps, coming in where they are. The same `.fractal.json` files are read. A
flight recorded on the old engine doesn't replay on the new one: its states tell their place in the old one's digits.

Lessons that hold for any endless fractal:

- Measure auto scale to the closest point on the shapes drawn (a branch and bound over them: continuous, and the
  same across a loop).
- The mirror-image seam: above an anchor's digits every digit is 0 (or factor - 1), and in Cantor dust both are
  kept, so the all-0 and all-2 cells meet at the lattice's origin planes at every scale. Background digits are kept
  in the lattice's own digits (`keep_background`), checked below the top period in either phase, so the phase never
  flips.
- Pick the finest level by the larger of the surface's distance and the camera's clip start in map units, and cap
  the range at the pool (growing the drone near the fractal had asked for 24 levels down to 15 micrometers).
- Within clip start times scale of the surface, auto scale shrinks the drone (to 0.99 of distance over bound), never
  holds still: holding, with stop at surface, deadlocked the drone.

## The Earth

See [earth.md](earth.md).
