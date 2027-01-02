# Building on Eternal Tide

How to build the game, make a map of your own and fly it, report a bug, and send in a change. All of it is open source,
so you can also take it somewhere else entirely.

**What's been tried.** The game is made and flown on an Apple silicon Mac and a Quest 3. The steps below were followed
from a fresh copy on Linux on 23 December 2026, on a machine with no graphics card: they work, but nobody has flown the
game on a real Linux PC yet. Nobody has tried them on Windows, though GitHub builds the game and flies its tests there.
If you do either, [say how it went](https://github.com/parsec-voyager/eternal_tide/issues).

## Build the game

You need Git, [Rust](https://rustup.rs) (1.94 or later) and [Godot 4.7](https://godotengine.org/download) (the standard
one, not .NET). Below, `godot` is Godot's program: on a Mac, `/Applications/Godot.app/Contents/MacOS/Godot`.

```
git clone https://github.com/parsec-voyager/eternal_tide
cd eternal_tide
cargo build --release -p eternal_tide_godot
mkdir -p godot/bin godot/maps
cp target/release/libeternal_tide_godot.dylib godot/bin/
```

The first build takes about 5 minutes. The file to copy ends in `.so` on Linux, and on Windows it's
`eternal_tide_godot.dll`.

The big maps aren't in the repo, but some small ones are, among the tests' files. Copy them in, let Godot read the
project once, and fly:

```
cp vectors/maps/{plane,sphere,torus,knobs,sierpinski,mandelbrot,forest}*.json vectors/maps/*.march.json godot/maps/
godot --headless --path godot --import
godot --path godot -- --map=res://maps/plane_penrose_frames.json
```

- **Never flown a drone?** Leave out the map (`godot --path godot`): the game opens on its menu, asks what you'll fly
  with, and has you fly by the Easy controls, where the drone goes the way you push it.
- **A radio** flies the drone as soon as it's plugged in. **For a gamepad,** press Tab, open Controller and set Fly With
  to a gamepad.
- **With neither,** and a map named, you have a free camera: W, A, S and D move it, E goes up and Q down, and a click
  lets the mouse turn it. Add `--drone` at the end of the command to fly the drone from the keys instead: W and S are the
  throttle, A and D yaw, the arrows pitch and roll.
- **Tab** opens the settings, and **N** goes to the next map. The rest of the controls are in
  [docs/playing.txt](docs/playing.txt).

After you change the Rust code, build and copy again with Godot closed. On a Mac, delete the old file in `godot/bin/`
first: macOS can stop Godot from opening if it's copied over.

For the headset, see [docs/quest.md](docs/quest.md).

## Make a map and fly it

Maps are made in Blender with the [Eternal Tide add-on](blender/). You need Blender 5.2, Python 3.11 or later, and zsh
(a Mac has it). Install the add-on from its source: there's no download of it at the moment. From inside `eternal_tide`:

```
cd blender
eternal_tide/install.sh
```

That script is for a Mac. On Linux, run what it runs, where `blender` is Blender's program:

```
zsh tools/fetch_wheels.sh
blender -b --factory-startup --command extension build --source-dir eternal_tide --output-filepath eternal_tide.zip
blender -b --command extension install-file -r user_default --enable eternal_tide.zip
```

Then, in Blender:

1. Start a new General file and delete the cube.
2. Press N for the sidebar, open the Eternal Tide tab and click **Add Drone**. Then open the Item tab and move the drone
   to where you want to start: Location Y -30 m and Z 6 m. It faces along +Y.
3. Add a torus (Add > Mesh > Torus). Open Add Torus at the bottom left of the view, and set Major Radius to 10 m and
   Minor Radius to 4 m.
4. Back in the Eternal Tide tab, under Maps, click **Tile Selected Object**, then OK. It takes a few seconds.
5. Save the file as `my_torus.blend`, in the add-on's folder for now.

Export it into the game, then fly it:

```
/Applications/Blender.app/Contents/MacOS/Blender -b my_torus.blend --python tools/export_map.py -- \
  ../godot/maps/my_torus.json
cd ..
godot --path godot -- --map=res://maps/my_torus.json
```

Dive at it and it never ends. Leave the game open while you work on the map: export it again and it changes around you
as you fly. That one `.json` file is the whole map, so you can give it to anyone who has the game.

From here:
- Try your own shapes, and the button's other floors and tiles. The
  [add-on's README](blender/README.md#tile-selected-object) says what each option
  does.
- A shape with open edges, like a bowl or a flat sheet, takes a Penrose floor only with Smooth off.
- To fly an ordinary scene of objects as it is, export it with `tools/export_scene.py` in place of `export_map.py`. Its
  first lines say how.
- What's in a map file: [spec/maps-and-hosts.md](spec/maps-and-hosts.md). How bigger maps are built:
  [blender/docs/maps.md](blender/docs/maps.md).

## Report a bug or suggest an idea

[Open an issue](https://github.com/parsec-voyager/eternal_tide/issues/new/choose): there's a short form for each. For a
bug, it asks what you did, what you run it on and which version.

A security problem, such as a map file that runs code, goes in privately instead: [SECURITY.md](SECURITY.md) says how.

## Send in a change

**Before you start:** for a small fix, go ahead. For something bigger, or anything that changes how the game looks or
flies, [suggest it first](https://github.com/parsec-voyager/eternal_tide/issues/new/choose), so you don't build
something that won't fit. What's already decided about the look is in [docs/design.md](docs/design.md), and what's left
to do is in [TODO.md](TODO.md).

**Finding your way:** [docs/modules.md](docs/modules.md) has a line on every source file of the engine and the game (the
add-on's say in their own opening comments what they do), `spec/` has the math, and [docs/pitfalls.md](docs/pitfalls.md)
has the traps others fell into.

**Before you send it:**
1. Run `cargo fmt --all`, and the tests near your change, such as
   `cargo test --profile quick -p eternal_tide_engine --test below`. GitHub runs all of them on your pull request.
2. If it changes anything you can see or feel, fly it. Say which maps you flew, on what machine, and what you couldn't
   try. Pictures from before and after help a lot.
3. Leave out anything private, such as your own Google Maps key.

**Sending it:** fork the repo, make a branch, and open a pull request to `main` with one change in it. Speed matters
most here, so expect it to be flown on the Mac and in the headset before it's merged. It goes in as a single commit.

**Working with AI:** much of this project is written with AI agents, and yours are welcome. They'll find the working
rules in [AGENTS.md](AGENTS.md). The parts about the author's own Mac and headset, and about pushing to `main`, aren't
for you. Whatever wrote the code, you're the one who says it works.

**Licenses:** the add-on, `blender/`, is [GPL 3 or later](blender/LICENSE), and all the rest is [MIT](LICENSE). What you
send comes in under the license of the folder it's for.
- Don't copy code out of `blender/` into the rest unless you wrote it.
- Don't bring in code from DroneCam, the add-on that Eternal Tide's began as. The flight here was written
  [without it](README.md#how-it-was-written).
- For a picture, sound, model or map, say where it came from and what its license is.
- If you add or update a Rust crate, remake [THIRD_PARTY.txt](THIRD_PARTY.txt), the list of others' work in the game:
  `python3 -I tools/third_party.py --godot=<Godot's program>`.
