# Eternal Tide

*Eternal Tide Drone Sim*, by Parsec Voyager

**Fly an FPV drone through space at infinite depth**

<img src="docs/media/sponge-dive.webp" width="100%" alt="From the drone's camera, crosshairs in its middle and a ring where the drone is heading: a blue cube full of square holes hangs in the sky. The drone flies up to it and into one of the holes, whose walls are full of smaller holes, and on into one of those.">

*Into the Menger sponge: a cube with holes cut through it, and smaller holes through all that's left, without end. The
author's own flight in a Quest 3, filmed again from its log.*

In Eternal Tide, size is one more direction to fly in. Dive at a surface and you shrink as you near it, so you never
reach the ground: the pattern below opens into a smaller one, and that into a smaller one again, for as long as you
keep diving. Climb and you grow, until the gates you were just weaving through are specks far below. The drone has
real momentum and handles the same at every size, whether you're as big as a mountain or as small as a grain of sand.

The worlds are made to be fallen into. There are spheres, rings, knots and planes covered in endless tilings, with
open frames of posts and beams standing on them, and some of the patterns, like Penrose's, never repeat. There
are fractals: a Menger sponge, a Sierpinski tetrahedron, Cantor cubes made of ever smaller gem-colored ones, and the
Mandelbrot set as a floor to skim over. And there's the Earth, from orbit down to the rooftops, in Google's
photorealistic 3D tiles.

<img src="docs/media/earth-dive.webp" width="100%" alt="From the drone's camera: the whole Earth among the stars grows until the Alps fill the view, and the drone comes in low toward the Matterhorn. Then it flips over the mountain's summit, upside down, and then it flies out along a high valley and dives toward a town in the wide green one it leads to. Google Maps' logo and the imagery's sources are at the bottom left.">

*From orbit down to the Matterhorn, then two moments of the author's own flight: over the summit, and down into the Rhône
valley. Imagery: Google Maps, its sources named in the picture. For promotional purposes only.*

Fly it on a computer, or standalone in a Meta Quest 3, with an RC radio, a gamepad or the Quest's own controllers. A
second screen can follow the headset's flight live, from the drone's own camera or chasing behind it, because Eternal
Tide is meant to be played for a crowd: live visuals for electronic music, with a drone as the instrument.

**[Download the first test version](https://github.com/parsec-voyager/eternal_tide/releases/tag/game-v0.1.0)** for
Windows, the Mac (Apple silicon), Linux or the Quest 3, with nine worlds in it. One of them is the Earth, which also needs
[a Google key of your own](docs/google-key.md). It's early: it's been flown so far on one Mac and one Quest 3, and never yet
on a real Windows or Linux PC. If something goes wrong,
[tell us](https://github.com/parsec-voyager/eternal_tide/issues/new/choose). (The other files under Releases, those with
a plain version number, are only the game's engine, packaged for the Blender add-on.)

To make worlds of your own, or to build the game yourself, start with the [Eternal Tide add-on](blender/) for Blender and
[the guide](CONTRIBUTING.md), which goes through both and how to send in a change.

## What's in this repo

The engine, the Godot game and the Blender add-on (`blender/`). The engine is the math that doesn't
depend on Blender or any game engine, written once and used by both. Blender loads it as a Python wheel (from the
add-on); Godot loads it as a GDExtension (`crates/godot`, the project in `godot/`), where the maps the
add-on exports are flown.

- **Physics:** the drone's flight model as one pure `step(state, commands, params, dt)`, in float64 ([spec/physics.md](spec/physics.md)).
- **Rates:** raw stick positions to thrust and rotation rates ([spec/rates.md](spec/rates.md)).
- **Flight features:** the add-on's per-tick features on one float64 pose: scale, zoom, auto scale, lens clip, brake,
  orbit, tidal lock, gravity, loop and wrap ([spec/features.md](spec/features.md)).
- **Maps and hosts:** the map files a host loads, and what a host gives the core and gets back
  ([spec/maps-and-hosts.md](spec/maps-and-hosts.md)).

The endless-map engine is here too (`crates/engine`): what a map shows at the drone's scale (its floors and frames at
every level), worked out as flat arrays for the host to draw. In it:
- **Tiling:** convex polygons cut by half planes (`tiling::clip_half_planes`), and cut near the camera for depth
  precision (`tiling::split_near`, padded; `tiling::split_near_flat`, each polygon's corners in a row).
- **Charts:** the shape a mesh's faces stand for, in floats and exactly (`chart::Bilinear`: flat and twisted faces).
- **Patches:** the polynomial pieces of a smooth chart's faces: values, steps from a point, nearest points (`patch`).
- **Rules:** substitution rules as data (`crates/engine/rules/`: Penrose's rhombs, Darb-i Imam's girih tiles) and the
  tables and exact tests the engine makes of them (`rule::Rule`).
- **Levels:** a level's tiles near the drone as arrays: the next level's from them (`level`), and which of them are
  near the point below, by their map places shallow and exactly, a face at a time, deep (`keep`).
- **Floor bars:** a floor level's bars as polygons on the surface, on flat and smooth charts (`bars::level_bars`):
  its tiles drawn whole where they can be, each one's place and frame times its prototile's bars; the rest cut
  into pieces short enough for their distance from the camera; a coarse level's cut to a box round the view.
- **Frames' lattice:** a level's corners and edges near a point, each corner once however many tiles and faces have
  it, on rhomb meshes and on meshes whose tiles are cut to their faces (`near`).
- **A mesh's lattice:** a level's points near a point on a mesh of quads and triangles (each face split M x M), found
  face by face, with their keys, places, normals, slopes, neighbors and edges: what a surface map's frames stand on
  (`mesh`).
- **Frames' pieces:** posts and beams laid out on a lattice's points, their sizes, frames and places, a beam's ends
  standing on its posts (`layout`).
- **The point below:** the point of a mesh's surface nearest a point, walked to over its faces from the anchor (or
  from the search of every face), with its face, lattice point, normal and height (`below`).
- **Cells:** a square or triangle map's cells near a point at one of its levels, face by face from the one below it,
  each face's root placed exactly from the anchor (`cells`).
- **Giant frames:** a giant level's 3D pieces, too big to be instances, worked out for the camera in floats or
  exactly and cut to a window round it (`pieces::giant_pieces`), and a wide window's faces split at cubes round the
  camera so the parts near it have their corners near (`pieces::split_shells`); on a mesh's lattice, what each piece
  stands on worked out exactly from its keys, then the pieces, all in one (`giant`); on a substitution map's, from its
  corners' exact points in Q(sqrt 5) (`giant::ring_level`).
- **Smooth charts:** a subdivision surface's points and derivatives in floats: regular faces' patches, irregular
  faces' trees walked down to the piece that holds a point, and points past a face's sides (`smooth`).
- **Numbers:** exact numbers and their way back to floats (`numbers`): the tilings' rings Z[zeta8] and Z[zeta10],
  Q(sqrt 5) and the golden ratio's powers, exact points, and correctly rounded quotients of whole numbers of any size.

- **The floor in flight:** a map's floor from tick to tick: the levels the drone's height wants and what to build,
  recolor and let go (`tick`, `settle`, `records`, `cell_floor`, `sub_tick`), a level's build in one call
  (`cell_floor::build`, `sub_floor::build`), the levels kept between them (`kept`, `levels`), and the levels drawn
  with no build at all: a cells map's patches and near cuts (`ground`), a substitution map's supertiles and rungs
  (`sub_ground`).
- **Sphere maps:** the cube's and the icosahedron's charts, worlds, plans, frames' pieces and giant levels
  (`sphere_*`), and a planet's tiles (`planet`).
- **Fractals:** the Mandelbrot floor (`mandelbrot`), the solid ones drawn a ray a pixel (`march`: the Menger sponge, the
  Mandelbulb and the Mandelbox, a first trial), and shapes made of copies of themselves (`copies`: trees whose branches
  end in trees, the Sierpinski tetrahedron, the Cantor cubes).

In the game all of these fly. The Blender add-on flies the surface maps, the spheres and their planets, the Earth, the
Mandelbrot floor, the Sierpinski tetrahedron, the Cantor cubes and whole scenes by the same engine. The solid fractals
and the other shapes made of copies fly in the game alone; the add-on is where a tree is designed and exported.

## Layout

- `spec/`: what the core does, as math. The code is written from this.
- `docs/`: how the project is built, tested and measured (where things live, the tests, the headset, Godot's
  pitfalls, the Earth).
- `vectors/`: golden test vectors recorded from the add-on while its flight and maps were Python of its own
  ([spec/vectors.md](spec/vectors.md)); `vectors/engine/` holds the engine's, which must match to the bit.
- `crates/core`: physics, rates and flight features. `crates/engine`: the endless-map engine. `crates/surface`:
  a surface map flown by it, for any host. `crates/flight`: the flight's front end the hosts share. `crates/earth`: the
  Earth map's tiles. None knows of any host.
  `crates/python`: the binding Blender loads (`eternal_return_core._native`). `crates/godot`: the Godot extension
  (the maps' nodes, the drone, the HUD's data, the settings panel's settings).
- `godot/`: the Godot project (main scene, fly script, HUD, fog, settings panel, its tests; maps exported into
  `godot/maps/` by the add-on's tools).
- `blender/`: the Blender add-on, where the maps are built and exported ([its README](blender/README.md)).
- `python/`: the package Blender imports the binding as (`eternal_return_core`), and the tests of it against the
  vectors.
- `tools/`: the Godot game's test runners (`regress.sh`, the batteries, the headset's), the scripts that write its made-up
  maps, and the builds' and releases'.

## The Godot game

Godot 4.7, the project in `godot/`. Its extension is built and copied in, and its maps are exported into
`godot/maps/` by the add-on's tools (neither is kept in git):

```
cargo build --release -p eternal_return_godot
cp target/release/libeternal_return_godot.dylib godot/bin/      (.so on Linux, eternal_return_godot.dll on Windows; Godot closed)
```

Opened by itself the game starts on its menu: a first lesson, the worlds, the settings. With a map named
(`-- --map=res://maps/<map>.json`) it goes straight to the flight.

For the Quest 3 (Android, arm64), `tools/fetch_godot_addons.sh` once (the OpenXR Vendors plugin: without it the
headset shows the game as a flat window), then:

```
cargo ndk -t arm64-v8a -P 29 build --release -p eternal_return_godot
cp target/aarch64-linux-android/release/libeternal_return_godot.so godot/bin/android/arm64/
cp THIRD_PARTY.txt godot/
godot --headless --path godot --export-debug "Quest" build/eternal_return_quest.apk      (it lands in godot/build/)
```

For someone else's computer (Windows, Linux or a Mac), a zip to unpack and play, with only the maps named:

```
tools/desktop_build.sh windows <out folder> plane_penrose_frames      (or linux, or mac)
```

GitHub builds the extension for Windows and Linux and starts the game on each
([.github/workflows/game.yml](.github/workflows/game.yml)), for several finished pull requests together or, if they
weren't tried so, after the merge; the script's head says how to use its extensions. The Mac's it builds too, on Linux
(`tools/mac_builds.sh fetch` puts it in place). How to start and fly it, for whoever gets it:
[docs/playing.txt](docs/playing.txt).

For the Quest as Meta's store takes it, a release build checked against the store's rules for an upload
([docs/quest-store.md](docs/quest-store.md)); GitHub makes and checks one whenever it builds the others:

```
tools/quest_build.sh <out folder> plane_penrose_frames
```

## Tests

```
cargo test --profile quick
python3 -I python/tests/test_vectors.py
python3 -I python/tests/test_engine.py      (needs the compiled module)
tools/regress.sh <out folder> mac           (the game's verdict tests, in windows kept out of the way; quest: the headset's;
                                            public: on a Mac with this repo's maps alone)
tools/mac_battery.sh <out folder>           (the flight tests on thirteen maps; tools/quest_battery.sh: in the headset)
```

## Wheels

GitHub Actions ([.github/workflows/wheels.yml](.github/workflows/wheels.yml)) builds and tests an abi3 wheel on
Blender 5.2's platforms windows-x64, windows-arm64 and linux-x64 (manylinux_2_28). Each run keeps the wheels as
artifacts, and a `v*` tag publishes them as a release. The Mac's wheel (macos-arm64) is built and tested on a Mac by
`tools/mac_wheel.sh`, which attaches it to that release.

The game's own workflow ([game.yml](.github/workflows/game.yml)) builds the Godot extension for the Quest
(android-arm64) with the other systems', and in a pull request checks that the code and the tests compile for it, so a
break that's Android's alone shows there before it does in the headset; the Quest app flown every day is built on the
Mac.

## License

MIT, see [LICENSE](LICENSE), but for the Blender add-on: `blender/` is under the GNU GPL, version 3 or later, see
[blender/LICENSE](blender/LICENSE). It runs on Blender's Python API, which is under Blender's own GPL, and it began as a
fork of a GPL add-on, DroneCam. What the builds carry of others' work (Godot, the Rust crates, the headset's plugin),
with the licenses it comes under, is in [THIRD_PARTY.txt](THIRD_PARTY.txt), which goes with every build given to anyone.
`tools/third_party.py` makes it: run it again when a dependency or Godot changes. No GPL code is in the game, and none
goes in: Meta's and Steam's SDKs can't be shipped with it. So the add-on's code (GPL-3) stays out of the game.

The game's sounds (`godot/sounds/`) are the project's own, synthesized from nothing: the wind by `tools/make_wind.py`,
the drone's by the add-on's `tools/make_sounds.py`.

## How it was written

The physics and rates are a clean-room rewrite. The behavior was measured from the outside (`tools/`) and written up
in `spec/`; the code was written from `spec/` and `vectors/` alone, without access to the original add-on's code.

The flight features and the engine are ports of the Eternal Tide add-on's own Python (its author's code, none of
it from the DroneCam add-on it was forked from), MIT licensed here: the features held to flights recorded through the
add-on (`vectors/features/`), each engine build to what the Python gave for inputs recorded in flight
(`vectors/engine/`). The Godot extension and project are written for Godot, their flight held to the add-on's.
