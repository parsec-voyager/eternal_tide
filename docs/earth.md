# The Earth

Google's Photorealistic 3D Tiles, flown on the Mac, in the Quest 3 and in Blender. What's left for the Earth is in
[TODO.md](../TODO.md).

## Shape

- `crates/earth` (see [modules.md](modules.md)); `crates/earth/tests/stream.rs` streams a synthetic tileset.
- The Blender add-on streams, selects and measures with the same crate, through the binding (`EarthTiles`,
  `EarthGround`: `crates/python/src/py_earth.rs`). Its Earth is a sphere map, so the tiles are moved onto a
  sphere as they load (`geo::Globe::Sphere`: the same latitude, longitude and height), and each of its viewports
  is a view with its own selection, the ground measured in the drone's. Its `tiles3d.py` draws them.
- The loader asks for as many tiles at once as the line carries (`pace.rs`): 4 to begin with, up to 48 (24 in the
  headset) while they come quickly, half as many when one takes over 5 s, 2 at the least. A request is given up when
  nothing came for 20 s, not for taking long. On a line of 1 Mbit/s, tiles of 100 kB: 112 in 95 s; with 48 always at
  once it was 1. On lines of 25 Mbit/s and more it makes no difference.
- The Godot node `ErEarth` (`crates/godot/src/earth.rs`), with `godot/air.gdshaderinc` and `earth_sky.gdshader`;
  `main.gd` picks it for `*.earth.json` maps.
- The tileset runs on the frame's thread (selection well under 1 ms); the loader's threads only fetch and
  decode. In Godot, true ECEF meters in f64, no warp. The altitude readout is the nearest ground.
  `ErEarth.look_from(lat, lon, height, heading, pitch)` places the drone.
- The drone's size follows its distance to the nearest ground all the way to a meter over it, and a meter is as near as it
  comes, whatever its size (`flight.rs`: `LEAST`, the panel's Least Height, a map file's `earth.least`), over slopes and
  beside walls, where it glides along. A finer tile that comes in over it, its ground meters over the coarse one's in the
  mountains, lifts it before the frame is drawn (`ErEarth::stream()`; `tests/fast_approach.gd` says THROUGH of a frame
  drawn from under the ground). Until 25 December 2026 it stopped shrinking 10 m up and flew the rest at one size.
  Blender's drone is sized by its height over the valley, not by the nearest ground, so there the floor is the lens
  clip's reach still, and a meter at the least.
- The view reaches as far as any ground can be seen from where the drone is (`Globe::sight()`: over the horizon to the
  highest mountains, some 350 km from sea level), not as far as the drone's clip end, which goes with its size: a meter
  up that's 3.5 km, and the Earth's air doesn't shrink with the drone, so what's past it was cut off sharp in clear view.
  The Lens Clip control pulled in moves only the near end, the view goes on to the horizon.
  The camera's far plane stays where it was (Godot's culling fails with it ten million times as far as the near one, the
  headset's past some 500 km). Tiles past it are drawn all the same, only their depth is written differently
  (`godot/far.gdshaderinc`, `ErEarth::set_far()`). What it costs: near the ground up to a third more tiles in view, never
  more than there were from 100 m up.
- The panel's View > Earth: tile error, motion, valley, least height, base. The headset uses 2.5 times the tile error
  (`HEADSET_ERROR`); in the Quest at most 24 workers and 400 MB (on a computer 500), three times that on a shape and for
  made-up tiles. What a view needs is never dropped, so it can take more.

## Making the map

From `blender/`: `Blender -b ~/blender_tests/sphere/earth/google_earth.blend --python tools/export_earth.py --
<this repo>/godot/maps google_earth`. `godot/maps` is git-ignored: maps are exported locally and go into the next APK.
Another provider's address goes into the file without what can be a key (what follows its `?`, a name and password): if
its tiles don't load without that, start the game with `--tiles=<the whole address>` (its log has it without
that too).

## On other shapes

A map with a `"shape"` has the Earth wrapped onto it instead of its globe, keeping angles: bent and stretched from far
away, ordinary ground close in. Its tiles are Google's (`"tiles": "google"`: the user's wish for both monkeys, 24
December) or made up. The user's Google map has no shape and is drawn as ever.

- `tools/wrap_shape.py` works the wrap out once, from any closed mesh without handles, into a file:
  a fine mesh whose every point knows where on the Earth it is, the way up and how many times its size the ground is
  (0.5 to 24 times on the smooth monkey, 0.45 to 32 on the one with flat faces, half of either within 0.97), and a
  field of distances for the air. `crates/earth/src/shape.rs` reads it and answers both ways: a place on the Earth to
  its point on the shape (`at()`), a point in space to the ground nearest it (`near()`).
- A shape needn't keep angles: the engine takes any, one scale for each of its points (heights, the air and the tiles'
  detail go by it). Two don't, both asked for by the user on 1 January 2027:
  - The flat Earth, "like the model that flat earthers believe in": `tools/flat_earth.py flat_earth.shape`. Their map is
    the azimuthal equidistant one, the north pole in the middle and Antarctica round the rim, as an ice wall 400 km high
    here so it's seen from space; over it, down the side and under the disk goes the last of Antarctica. The ground is
    stretched from east to west, the more the further south: 1.6 times at the equator, 2.6 at Sydney, so a town's streets
    there cross at other angles than on Earth.
  - The raptor, "just like the meme" (the Earth is shaped like one): `tools/raptor.py raptor.obj --fine 0.045` makes the
    mesh, our own, and this the shape, in three and a half minutes (`planet`: the folder of `tools/made_up_planet.py`):

    ```
    python3 tools/wrap_shape.py raptor.obj raptor.shape --front 1.1,-.45,.1 --turn 5,10,0 --even 0.2 --voxel 125 \
      --land planet --pull 3.15,0,1.2,3,78 --pull 1.15,.4,-1.82,-84,60 --pull .15,-.42,-1.92,-60,-63 \
      --pull 1.78,-.42,-1.1,-46,24 --pull=-2.7,0,1.05,42,-108
    ```

    Kept to its angles, its thin legs and tail would have next to nothing of the Earth on them, the ground there blown
    up 32 million times. So `--even` gives up some of the angles for the sizes. At first it did so everywhere alike: the
    ground stretched three times as far one way as the other in the middle case, and the user, down low: it looks warped.
    Since 2 January `--land` has the open sea give up the angles, where it doesn't show, and the land nearly keep them:
    1.1 times as far one way as the other in the middle case, 1.24 in the worst twentieth (Antarctica 1.19 and 1.34). Its
    sizes on land are 0.6 to 2.8 times those on Earth, 5.2 at most, and at sea up to 15 at the toes' tips. `--pull` draws
    the ends of the limbs to the sea for it (the snout to the Indian Ocean), North America onto the tail and Antarctica
    onto the right leg.
  - How many tiles they take, low over the same town at the headset's detail: 369 on the disk, which has no horizon to
    hide any, 290 on the raptor, 234 on the smooth monkey (counted in the cloud; not timed on a Mac or a headset yet).
- A shape can be inside out: its triangles and its ways up face in, and the drone flies in the hollow. The Earth itself
  turned so, the user's ask of 2 January 2027 ("an inverted earth ... where the tiles are on the inside of the sphere"):
  `tools/inverted_earth.py inverted_earth.shape`, a hollow ball of the Earth's size, every angle and size the Earth's own.
  The map: `tools/shape_map.py <exported map> google user://earth_shapes/inverted_earth.shape inverted_earth.earth.json
  --start=-3024,3604,1261 --toward=1420,5458,2607 --up=621,-740,-259 --height 1500`: 1,500 km over the Atlantic, looking
  along the ground to Africa and Europe and on up (`--height` or the drone starts as big as it's high).
  - Seen from inside, a globe's continents are the wrong way round, and its writing with them. So it's mirrored first, and
    from the hollow everything's as on a map: north up, east to the right.
  - There's no horizon: the ground curves up all round till it fades into the blue, and comes out of it again overhead,
    where there's the least air between: the Earth's other side, 12,742 km up. The air on the tiles has its own sum for it
    (`air_shape.gdshaderinc`, `INSIDE_OUT`), from both ends of the line of sight, each up to its middle; only such a
    shape's shader has it, the others' are what they were. The sky's never seen but where a tile isn't in yet.
  - Nothing hides anything (`Shape::inner_balls()` has none for it), but no more is drawn for it: low over the same town at
    the headset's detail 99 tiles, the globe's own number, for the flat Earth's 341 (640 x 360, in the cloud; not timed on
    a Mac or a headset yet).
  - A coarse tile's flat triangles cut across the hollow, so they're over the ground they stand for, by a thousandth of
    their size, where a globe's are under it. A drone put down somewhere before its tiles are in is lifted onto them.
  - The engine tells it by its triangles (`Shape::inside_out`), so any other shape's file could be inside out too. What the
    drone's over is told in this one by the way from its middle (`Shape::near()`): as the nearest of its triangles, as on
    every other shape, it took 4 ms a time near the middle, where they're all as near, and the game drew 7 frames a second
    there; and up turned in steps of 0.7 degrees high over them. Another hollow shape would still have both.
- `geo::Globe::Shape` puts the tiles on it as they load, each vertex by its latitude, longitude and height. Heights,
  the tiles' errors and the valley level are times the ground's scale there, so a hill keeps its look and the detail is
  chosen as on the ground's own size. A big tile's triangles are cut to follow the shape's bends (`content.rs`), at a
  sharp edge along it.
- The body hides more than half of the tiles in a view, as the horizon does on the globe. They're left out by balls
  inside the shape, each the largest that touches the ground from below at one of some 1,500 points of it: what's
  behind a ball, seen from anywhere the camera gets to before the tiles are next chosen, isn't loaded or drawn
  (`Shape::shadows()`). 34 to 50% fewer tiles drawn in the headset's four views. The balls take a few tenths of a second
  on a thread as the map loads; till then nothing is left out.
- The air follows the ground (`air_shape.gdshaderinc` on the tiles, `shape_sky.gdshader` round the outline, by a few
  steps through the field, 5 to 6 a pixel): thicker where the ground is stretched, the user's choice (23 December), or
  the same all over with the map's `air.even`. On the tiles it's worked out at the triangles' corners, in two parts, one
  of them divided by how level the ray is in each pixel: the whole of it, taken as straight between the corners, drew a
  bluer patch beside a flat-faced shape's edges.
- `tools/shape_map.py` writes the map (`--start`: where it begins). The clip's end must reach the whole shape, and at
  most a million times its start (Godot's culling fails past that).
- A made-up planet to fly with no network and no Google: tiles `"made-up:<folder>"`, the folder made by
  `tools/made_up_planet.py`. Real coasts, colors and mountains from space (public domain), the rest noise made as it's
  asked for (`made_up.rs`), down to towns with streets and buildings. It works on the plain globe too (`shape_map.py`'s
  shape `none`).
- Which way is up can turn at once there, over an edge or an ear's rim: the Easy controls ease the view round
  (`Look`), and the HUD's horizon is drawn eased too (`Eased`, both in `crates/flight/src/look.rs`).
- `tools/quest_shape.sh <folder> <map> <out>` times each part in the headset (`tests/xr_shape_sky.gd`: four views of each
  shape and of the plain globe, as they are, without the ground's air, the sky or the ground, with the hidden tiles, and
  with another shader for the ground or the sky).
- `tests/shape_views.gd` takes pictures from given places, `tests/shape_dive.gd` a dive's, each waiting for its
  tiles.
- Google's tiles are bent as they're drawn, never saved bent, and their credits stay flat on the screen. Google's terms
  (read 23 and 24 December 2026) say nothing of bending them: ask Google before a store version has it.
  - Google's coarsest tiles are rough: corners up to 200 km under the sea and 40 km over it, boxes thousands of
    kilometers deep. On ground scaled 32 times that would come out of the shape's other side, so heights are held to
    what ground there can be (`geo::heights()`).
  - A view takes in more ground than on the globe: 615 and 570 tiles low over a town on the two monkeys, 463 on the
    globe, 1,150 and 1,060 MB for 730. With the globe's memory, looking back loaded 400 tiles again.
  - Bending a dense tile (19,000 points) takes 9 ms: a point's triangle is looked for in the last point's first, and an
    edge inside one isn't tested for a bend. It was 30.
  - Tested against a stand-in on the same machine, made-up ground served as Google serves its tiles: no session of
    Google's was started for it.

## The API key

Whoever flies there brings their own ([google-key.md](google-key.md), the player's guide). Never in the repo, a build, a log
or a picture.

- The game reads the environment's `GOOGLE_MAPS_API_KEY`, else the key it was given (`user://google_maps_key`), else
  `~/.config/eternal_tide/google_maps_key` (`crates/godot/src/google_key.rs`). Scripts only learn where it's from and its
  last four characters.
- Without one a map of Google's tiles is shown locked, and picked, it opens the page that asks for the key
  (`godot/earth_key.gd`). N and the controllers' next map pass over Google's maps, and the app doesn't open on one: a
  session is only ever started by picking such a map (or following a pilot who did, on a machine that has a key).
- A key is tried by asking for a tile that isn't there (`google::check()`): Google looks at the key first, and says what's
  wrong with it, or that there's no such tile. No session, so no bill. Google's reasons, in words for the player:
  `google::refusal()`, `earth_key.gd`'s `WORDS`. (Seen of Google itself, 25 December 2026: its answers to no key and to one
  that isn't a key. What a good key is told is still to be seen.)
- If Google refuses the map's first request after all, the map is left for the one before and the page says why.
- In the headset the page has an address for a phone on the same Wi-Fi (`godot/key_by_wifi.gd`, `menu/key_page.html`): a
  server only while that page is open, and the key locked for the headset with an RSA key made for that once, as the page
  can't be https. Or it's pasted from the headset's own browser.
- A test asks Google for its tiles only with `--tiles=google` among its arguments. Without it (or a stand-in, as
  `tests/google_key.gd` has: a server of its own on the same machine) it has no key.
- The daily headset app's key goes there by hand:
  `adb shell "run-as org.eternaltide.flight sh -c 'cat > files/google_maps_key'" < ~/.config/eternal_tide/google_maps_key`.
  `tools/quest_earth.sh <out> <s>` installs, pushes the key and runs `tests/xr_earth.gd` (orbit, Matterhorn, Zermatt
  and Tokyo holds; `--dive=<s>`) in one command.
- The Earth's picture in the menu (`godot/worlds/earth.jpg`) is of the made-up planet, whose colors are NASA's Blue Marble:
  Google's terms don't let its pictures be kept, so none is taken of its maps by itself.

## Google's facts

- Tiles come without Draco compression (uint8 or uint16 indices, 256x256 baseline JPEG), so nothing else is read.
  Another tileset's Draco, PNG, WebP or KTX2 tiles aren't shown, and the view's attribution line says so
  (`Tileset::trouble()`).
- A city tile is about 0.9 MB as RGBA with mipmaps (Tokyo at 400 m: 224 tiles, about 520 MB).
- The quota is 12,000 tile requests a minute (200 a second).
- The README's video of the Earth goes by Google's rules for promotional videos (its
  [Map Tiles policies](https://developers.google.com/maps/documentation/tile/policies), read 27 December 2026): at most 30
  seconds, about what the game does, marked "For promotional purposes only", the logo and the credits in sight. They say
  nothing of still pictures, so there are none. It was filmed with no HUD in one session; the crosshairs and the velocity
  marker, drawn from the same flight log, were laid over it.
- Every run that flies Google's tiles, a test's too, starts a billed Google session (a "root request"): count them, and
  prefer the free tests. All that decides when one is started is in `crates/earth/src/session.rs`: the run's maps of them
  share it until it runs out, and one that needs the root while another's request for it is under way waits for that.
- Those started are counted there (in `user://google_starts`, a time each), and no more than the player allows are started
  in 24 hours, 30 at first (`earth_starts` among the profile's app settings, `earth_key.gd`): past it Google isn't asked,
  the map is left and the key's page says why. A root Google refused, or that never got to it, isn't counted; one whose
  answer was cut short is. The page and the Engine Stats show how many.
- A session lasts about three hours. Refused after that, the tiles are asked for in a new one (a billed root request, at
  most one in half an hour), and those loaded stay meanwhile (`InSession`, `crates/earth/src/tileset.rs`). Whether
  Google serves a link in another session than the one it came in isn't known: if not, the planet is loaded again from
  the new session's root, without another request for it.
- A map's file changed while it's flown (`godot/reload.gd`) keeps the tiles as they're loaded, and no request is made,
  unless it names other tiles or another shape (`ErEarth.take_tiles()`).

## Free tests (no network, no billing)

- `--tiles=synthetic` (`tests/earth_synthetic.gd`, windowed: ground at 2000 m; the panel's tile error changes the
  tile count; a full-throttle dive, in step all the way down to 1 m).
- `--tiles=synthetic-globe`: the Earth's sky against the globe in the headset (`tools/regress.sh <out> quest
  xr_sky`).
- `tests/xr_air.gd`: the air against the eyes while the drone grows.
- The Earth's "blue orb" was reported three times because each fix was checked by a test that didn't see what the
  pilot saw: test the pilot's own moment, in both eyes.
