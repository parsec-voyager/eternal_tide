# Design rules

The user's rules for how the maps look and fly. The user owns the maps' design: a change to how something looks or
behaves needs their go ([AGENTS.md](../AGENTS.md)). When a look is at stake, restate it in words and, where readings
differ, render the candidates side by side before building: a look built on a misreading has been rejected four
times running. Show map changes as they happen, in small visible steps they can steer, rather than as big finished
rebuilds.

## The aim

Live psychedelic visuals for an audience: the drone flown as a VJ instrument at electronic music shows, with 3D space
as the medium and changes of scale as the movement. Favor saturated color, endless self-similar structure that can
be scaled into without a seam, and Islamic geometric architecture (pointed and horseshoe arches, striped voussoirs,
star-ribbed vaults, girih and 8-point star tilings, muqarnas). Slow continuous motion (spins, rotating rings) suits
it, as long as loops stay seamless. The maps are flown live, so frame rate always matters.

## Zooming in

- **Realism:** nothing morphs, stretches or slides as the drone gets closer; only finer and finer levels of detail
  appear. Any change of geometry with distance is a defect to avoid or report, not a tuning knob: depth pushes that
  reveal or hide by a share of the distance, surfaces whose approximation moves them as they refine, cuts that slide.
  What may change with distance: which levels of detail exist, fog, clipping. When a rendering trick needs an offset
  that grows with distance (the floor levels' depth order), keep it below what can be seen, and say so.
- **Nothing vanishes when flown into.** A piece stays drawn when the camera is close to it or inside it: seeing a
  solid's inside walls (or the near plane cutting it open) is right. Things go only past the clip end, into fog, or
  by the fine levels' sinking with distance. No view backface culling (it also hides the HUD).
- **The drone is a point where it bumps into things** (the user's, 25 December): however big it's been made, it goes
  through any gap and only what it flies into is in its way, with nothing beside it pushing it. The camera is drawn as
  small as its place takes instead (`Drone::fit_camera()`), so no wall is cut open. With Auto Scale on it's never
  stopped, however big it's been made: it gets smaller as it nears what it flies at (26 December, a dive in the sponge
  that stood still till the drone was shrunk). With Auto Scale off it keeps its size and stops there.
- **Every motif can be reached from every other by scale.** With finer levels drawn on top, a dive shows the finest
  level covering the point, so every motif (black too) must be part of every level's drawing with some area, not
  only a background left over.

## Floors

- **One visible floor** with the pattern on it, and 3D shapes standing on it if wanted. Never stacked floor layers,
  even where layers would make a loop seamless: say what the single floor costs (a filled-shape floor can't loop
  without a seam) and leave loop off, or let the user choose.
- **Static patterns:** levels don't fade in and out (a fade only brings back what can't be reached by changing the
  picture as you scale). Fade-in only over a pixel or so as a level becomes visible.
- **The feature maps share one look**, so they read as one system: 2D strapwork floors with static levels and
  outlined bars (the outline in the floor's color), 3D parts as the torus's open frames.
- **A map is shown once its first picture is whole** (21 December 2026): a short wait at load, over black, rather
  than the sky showing where the map's own surface will be till it's built. On the Mac a smooth map waits about half
  a second, the others a fifth; at most 3 s (main.gd's `load_hold`), and in the headset up to a second more, till
  its frames come in time (`draw_unseen()`).

## Inside a surface

Flying inside a surface map's solid is part of the game: from under the surface one sees what of the 3D frames
reaches through it (sunk post feet, beam undersides, coarse levels' long beams cutting under a curve).
That look is kept; never hide frames from inside. Its rule: the cut on a frame never moves with distance (the floor
never moves relative to the frames, and smaller and smaller frames appear as you get closer). Built in the geometry,
not by a fragment discard (which cost the headset 2.3 ms a frame): each piece drawn up to its own ground from inside
(`frames/solids.rs`'s `under_ground()`, `cut_at_ground()`, `under_shader()`; `set_frames_cut(false)` to test without).
Nothing based on the floor's depth works: the drawn surface is off the true one by more than a far frame's foot is
deep. The inside look may be redesigned later (to show more of a frame from inside, sink the pieces deeper, a fixed
share of their size).

The user's standard test, for any change to the floor or frames: on a surface map, let go of the selection, fly
through the surface into the solid, select the map again from inside, and let auto scale dive toward the surface
from inside. Both hosts draw floor and frames right from there. (With Select Nearest on, a surface map can't be let
go of, so the test needs it off.)

The sphere maps and the Mandelbrot floor are flown into the same way, in both hosts: the floor is drawn from both its
sides, and selected again, it holds the drone on the side it's on. Till 26 December 2026 it was drawn from over it
alone, and in the game selecting it from under it put the drone back over it (the user's bug: "the floor disappears and
i just see the frames").

## Settings

- **Tidal lock** on only for smooth shapes measured as true surfaces (the Earth and sphere maps) or shapes with
  sharp angles (a cube); off for meshes that approximate a curve (a torus, the monkey), where turning toward the
  closest face swings at every edge and makes a bumpy ride along the surface.
- **Loop** (scale the drone by the loop factor about the selected object) stays in both hosts' settings for plain
  meshes, whose look it makes. The endless engines loop by their own relabeling, however works best.
- **The spectator view leaves the Mac's HUD alone:** the HUD settings say what the Mac shows; no switch over them.
- **Auto scale's cap** (Max Distance; From the Start, on by default): From the Start caps auto scale at the flight's
  first measured distance, which is what's selected when the flight starts (Blender files often start with nothing
  selected; Godot's exports select the map). [spec/features.md](../spec/features.md) has the rules.
- **Auto Scale's Ahead First** (off by default, the pilot's own on every map): what the drone flies straight at changes
  its size at once, what it flies past slowly. The user's, 1 January 2027: a steady Scale Speed looks best, and flown at
  the sun through the Sierpinski the drone shrank and grew for all it passed. Tried on that flight before it was built:
  the size eased in time falls behind in a dive and runs away; slow to shrink and quick to grow flies through things;
  distances weighted by direction alone swing more, since the drone grows back at once after each thing. What it costs:
  things go by nearer (1.5 of the drone's meters, not 8) and a slanted dive is up to twice as quick.

## The HUD and the panel

- Names everywhere: the HUD is the drone's displays (horizon, velocity, gimbals, readouts); the UI is Godot's
  translucent settings panel. In Blender the HUD and Drone subpanels are closed by default.
- A new feature's options in Blender's side panel go under their own toggle (`ui_features.feature_options()`:
  indented, greyed while off), never on the same row as other toggles. Auto Scale's options are never greyed.
- The horizon's "down": the selected object (its origin, or with the Horizon's own To Surface its closest surface
  point), else the physics' gravity; latitude circles every 15 degrees and a zenith dot.
- The velocity marker is on by default on every map; an X when flying backward.
- Gravity: the drone's own Gravity input is the only strength; negative pulls toward the selected object (its own
  To Surface).
- The HUD in renders: both, switchable.
- Orbit's and zoom's pivot on sphere and surface maps is the map's true center (the planet's core, the mesh's
  origin), not the crosshair's point. Where there's none to go about (an endless plane, or a map so deep that the center
  is past what the numbers hold the drone's height at), the point straight below.
- A click never picks the drone's own parts (Drone, Drone_Camera, the clip objects); nor does Select Nearest.
- A helper mesh the add-on adds to a scene is hidden or has no loose vertices (loose vertices drew as black squares).
- A flight starts where the last one left off: position, orientation and velocity.
- The Scale readout relabels at a loop only on maps whose loops go deeper (anchored, endless, Mandelbrot); a plain
  mesh's loop doesn't shrink it.

## Looks and engines decided

- Surfaces: open frames, not solid walls (coarser levels' walls loomed over a diving drone). Smaller shapes on top
  of larger; no crossfades between levels.
- Sphere maps: the Sierpinski globe (icosahedron) and the binary carpet (cube).
- Smooth shapes: generality over exact squares (conformal corners come free); triangles all the way down (Loop's
  scheme with Warren's weights, Catmull-Clark for quads, Stam-Loop for mixed meshes); the conformal layout solved
  once when the map is built; at extraordinary vertices exact, left to drift. Aperiodic designs stay Penrose and
  Darb-i Imam.
- Faces of five or more sides: a four-sided tile at each corner, the square pattern on all of them, and the mesh's
  other faces cut so too (the user, 23 December, over a triangle for each side): a smooth map is then the shape of
  Blender's Subdivision Surface, and any split works. A Penrose map has a rhomb at each corner, as on any face; a
  Darb-i Imam tile given as one face is drawn whole.
- The endless Inferno: round columns over square piers, random rather than steered, a random start.
- Lines on the screen: Blender's Solid view's cavity (every edge a thin light line), without its outlines, which took
  the color from the small far frames (17 to 19% darker; the cavity 5 to 12% lighter). Both are settings. Picked from
  pictures beside Blender's, 23 December 2026. In the headset the cavity alone too (25 December, from pictures), on by
  default there as well: 72 frames a second hold with it, and the user takes the Penrose plane drawn a tenth smaller
  each way for it.
- The Earth's haze: real air (clear-air Rayleigh scattering plus a haze layer).

## Color

Color is thought of as the RGB cube (sRGB, 0 to 255). The liked region: the plane at B = 127, and two warped square
pyramids sharing that plane's square as their base, one with its point at black (0, 0, 0), the other at white (255,
255, 255). Below the plane (b <= 127), r and g are at most 255 b / 127; above it, r and g are at least 255 (b - 127) /
128. Favorites: the colors along the B = 127 plane, a little desaturated (pulled in from the square's edge toward its
middle). Walking round that square's edge is a hue circle (blue (0, 0, 127), violet, magenta (255, 0, 127), salmon,
yellow (255, 255, 127), lime, spring green (0, 255, 127), teal), so a rainbow still works. These are display values:
convert to linear for materials and shader uniforms.

## The 3D frames

Vertical and horizontal bars alone, one design on every map (the add-on's `designs.frames_settings()`): an octagonal
ivory post on every corner and a beam along every edge, 0.35 of the edge up, each level's beams lapis, turquoise,
saffron or rose in turn. A horseshoe arch stood under every beam until 24 December 2026: "the design is a little busy
and its easy to colide into things with the drone" (the user, who took it out and kept everything else the same). The
older Inferno halls have arches of their own, and keep them.

## The headset

- **The goal:** the game standalone on the Quest 3 (built, since 2 December 2026) and on PC VR (Link or Steam Link
  from a Windows PC: not yet tried). 72 fps in the headset on every map counts as a bug fix
  ([AGENTS.md](../AGENTS.md)).
- **Perceived scale:** the Camera control scales the viewer relative to the drone; in the headset that's the
  viewer's size (the distance between the eyes and the head's motion), without changing the drone's size or speed.
  Scale about the eyes, not the floor's origin.
- **The Quest's budget:** one of its cores is about 3.9 times slower than an M1 performance core (all six together
  about one), and stereo frames are due every 11 to 14 ms, so builds keeping up is tighter there: the Quest needs a
  detail budget, and the engine's build efficiency is Quest work, not the Mac's alone.
- The HUD in the headset is fixed to the world (a cockpit), not to the face. The core stays free of any host's code,
  so every host flies the same.
- **Every setup the user might fly with:** radios by USB (the RadioMaster Pocket works on the Quest by USB-C),
  gamepads, the Quest's own controllers, all rebindable in the panel. The Quest controllers' thumbsticks are short
  and self-centering, with no accessory that makes them gimbal-like, so the Quest gets a throttle scheme of its own:
  the pointed throttle (`xr.gd`'s `quest_throttle()`).

## The start menu, the first lesson and the Easy controls

For someone who has never flown; the user's own way of flying is as it was.
- **The menu** is a short list over the last world flown, drifting by. The app opens on it when launched with nothing
  asked of it (`--menu` opens it with a map or a test named); Esc in a flight opens it with the flight paused, whatever
  flies, a radio that isn't there included (a click lets the mouse turn the free camera). The very first start asks
  what to fly with, answered by touching it, and so does the next one if it wasn't answered. In the headset it's in the
  settings panel's place. A Mac that follows a pilot opens on the pilot's picture, and Esc leaves that be.
- **What keeps the game from flying** is said over the view, with the way out, for as long as it's so (`notice.gd`): a
  map that can't be opened, and why; a map exported again that can't be (the one from before is flown on); a radio or
  gamepad to fly with that isn't connected.
- **The Easy controls** (Controls in the panel; a newcomer's from the first start, Pilot for any profile that was there
  before): the drone goes the way it's pushed, stops when let go, and the view keeps itself level over the ground
  below. A radio always flies as a pilot's.
- **The first lesson** teaches one thing at a time by doing it: look, fly through a gate (the way under a beam,
  between its posts), through a smaller one, a smaller one still, back out. Nothing in it flies the wearer of a
  headset: the view goes black for a moment instead. Its world is as its file has it, whatever a pilot has kept for
  that map (put aside till the lesson's over).
- **No numbers for newcomers:** the engine's lines at the top left are off on every world from a first start (F1 shows
  them on the one flown).

## The spectator view

For VJ shows: the Mac shows the headset's flight at 1920x1080 and 60 fps (50 where the mains are 50 Hz), the VJ norm,
while the headset stays at 72 Hz. Meta's own casting runs at half the headset's rate and costs its GPU, so it was
ruled out. Latency matters only to the audience (the pilot never watches the screen). The same app on the Mac with
`--spectator` follows the pilot's flight state and builds its own floor and frames at the Mac's detail; it doesn't
replay inputs in lockstep (the two machines' libm differ, builds land at different times, the Earth's tiles load
differently). The picture goes out by Syphon ("Eternal Tide") to VJ software. The user's plan for shows: a minimal
HUD on the Mac (crosshairs and the velocity marker, an anchor against nausea for the audience), the full HUD in the
headset. The mechanics are in `godot/link.gd` and `godot/spectator.gd`.

## The settings panel

Godot gets what Blender's side panel offers, not a copy of it.
- **Saved in layers:** the user's own settings for every map (controller profiles per device, rates, the view) and
  per-map overrides of the map's exported defaults (physics, scaling tools, feature factors, the HUD), with "reset to
  map defaults". Each device keeps its own `user://profile.json`, saved whole or not at all, with the one a session
  began with beside it (`profile.json.last`), which is read where the file turns out cut. Copies of the game open at once
  save to it one at a time, each its own changes only.
- Flying goes on with the panel open, edits applying live, as in Blender, with a pause toggle in it.
- The headset's own menu pauses the flight, as taking the headset off does, and shutting it leaves the flight paused
  with the panel open (with the Easy controls the game's own menu): any of the Quest controllers' A, B, X and Y shuts
  it and flies on.
- **Its look:** a translucent dark glass panel sliding in from the side (Tab, or a controller's menu button); its
  tabs a vertical list to the left of the open panel, each with an accent from the B = 127 palette; instruments over
  bare numbers (rate curves, live gimbals, "learn axis"). In the headset it's a panel in the world, worked by the
  pointer and by the sticks of whatever flies.
- **One schema drives every widget:** the add-on's `tools/export_settings_schema.py` reads Blender's properties
  (names, descriptions as tooltips, ranges, defaults, enums, groups) into `godot/settings_schema.json`;
  `godot/ui_layout.json` lays the panel out and adds Godot's own settings (tags show sections per device, and per
  kind of map: a setting shows where it does something). The panel edits the same settings the map's export wrote; a
  clicked object's scaling config still applies on top.

## Sound

The user's, 23 December 2026: "wind sounds are good, i dont want the annoying sound of drone props"; "i like the idea
of having a sound option that responds to the drone's throttle level etc. but only pleasant sounds. i want all sounds
to be off by default".
- Every sound is off till the pilot turns it on, and costs nothing till then.
- Never propellers or motors, the add-on's Drone Propellers among them.
- Only sounds the project may give away: its own (`tools/make_wind.py`, the add-on's `tools/make_sounds.py`), never a
  record's or a site's, an Amen break included. The game goes to stores and its repository is public.

## The two hosts

- **Godot matches Blender:** a feature ported to the engine or the Godot game behaves exactly as the add-on's, its
  pivots, directions, fallbacks and order included (read the add-on's code first). Where Blender's behavior can't
  carry over (float32 limits), use the add-on's own fallback and say so. An improvement is a proposal, not a change
  slipped into the port; a request that sounds like a change may mean "make it like Blender": ask when unsure.
- Blender and Godot get the same changes unless the user says otherwise or the change is the headset's alone; say
  when one is skipped.
- The user's saved maps keep what they saved for (the side panel shown, say), never a flight's spot: to see a spot
  from a screenshot, fly there again.
