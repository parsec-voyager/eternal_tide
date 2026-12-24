# In a PC's headset

The same Windows and Linux game that's played on a screen can be flown in a headset connected to the computer, by
OpenXR: SteamVR, Meta's own program (a Quest by its cable or over the air), Windows Mixed Reality. The Quest's own app,
which needs no computer, is another build ([quest.md](quest.md)); both are flown by the same code (`godot/xr.gd`).

**Nobody has flown it in a real PC headset yet** (24 December 2026). What a made-up one showed and couldn't is below.

## How it starts

By itself the game starts on the screen, and never looks for a headset: OpenXR isn't loaded, so nothing waits, SteamVR
isn't woken and the picture is drawn as it always was. In VR it starts

- from the start menu's **Fly in VR**, at the bottom right of the screen, which closes the game and opens it again in the
  headset. It's there only on a computer with a headset's program on it (`ErVr.runtime_there()`, `crates/godot/src/vr.rs`,
  reads where Windows and Linux keep that down; nothing is started to find out);
- on Steam, from a second launch option of the app's, of the type "Launch in VR" (Steamworks asks for one in a game marked
  as VR), with these arguments:

  ```
  --xr-mode on --rendering-method mobile -- --vr
  ```

The first two are Godot's own, read before any of the game's scripts: they turn OpenXR and the two eyes' shaders on, and
pick the renderer the Quest's app has too, the one the headset's picture was made and looked at with. `--vr` tells the
game that a headset was asked for. If there's none then, the game says so on the screen, with **Try again** and **Fly on
the screen**.

The other way would be to look for a headset at every start and use it if it's there. Then every start on the screen
would wait for SteamVR to come up, or bring it up, on each computer that has it.

## What differs from the Quest's app

`Args.pc()` (`godot/args.gd`) tells them apart.

- The controllers' buttons, by a map of our own, `godot/vr_controllers.tres`, made by `tools/vr_controllers.gd`: Godot's
  has Touch and Pico controllers alone. All of them fly as [the Quest's](quest.md) do; where a controller lacks a button,
  or its name:

  | Controller | A, B | X, Y | Menu | Grip |
  |---|---|---|---|---|
  | Quest and Rift (Touch), Pico, Vive Focus 3 | A, B | X, Y | left menu button | how far |
  | Valve Index | right A, B | left A, none | left B, or the left pad pressed | how hard: half the most it feels is all |
  | Steam Frame | A, B | left arrow pad's down, up | either menu button | how far |
  | HP Reverb G2 | A, B | X, Y | either menu button | how far |
  | Vive Cosmos | A, B | X, Y | left menu button | on or off |
  | Vive (the wands) | right pad pressed, right menu button | left pad pressed, none | left menu button | on or off |
  | Windows Mixed Reality, Odyssey | right pad pressed, right menu button | left pad pressed, none | left menu button | on or off |

  The Vive's wands have no stick: a finger on the pad is one, and nothing is its press (Orbit, till it's bound to another).
  A make that isn't here is flown by OpenXR's names for any controller, or is taken for one of these by its own program.
- Where the wearer is and looks is where the drone is and looks, set as the game starts, again as a flight begins from the
  start menu, and whenever they ask their headset's program to center the view. The Quest does the first by itself.
- As much of a map is drawn as on the screen, not the Quest's share of it (Floor Detail 100%, no Plainer Far Arches, the
  screen's ceiling of pieces), with 4x antialiasing and no foveation: each a default, in the panel. Ease Fast Dives is on,
  as in the Quest.
- The headset's own rate (90 Hz, 120, 144) is left as it is.
- Its settings are kept in a file of their own, `profile_vr.json`, which begins as the screen's but for what's flown with
  and how much is drawn.
- The start menu has a Quit, and the game ends when SteamVR does, or when it's quit from there.
- The HUD's readouts and horizon are drawn by the headset's program, as the Quest's are, if it can (OpenXR's
  `XR_KHR_composition_layer_equirect2`); else they stand in the world, a little less sharp.

The game's window shows what the left eye sees, without the HUD and the panel, which are the headset's.

## Trying it without a headset

`tools/stand_in_headset.sh` with `--vr` among the game's arguments (Linux, no graphics chip needed) plays a PC's headset by
Monado, OpenXR's open runtime. With `HANDS=1` a test moves its head and two Valve Index controllers
(`godot/tests/remote_hands.gd`), which reach the game as real ones do. `tests/pc_headset.gd` goes through all of the
above that way: every button, the first start, a flight, the menu, the end. What it can't tell: how fast anything is, what
SteamVR, Meta's program and Windows do with it, how the other makes' controllers feel, and whether it's comfortable.

## What to try in a real one

On Windows, with SteamVR or Meta's own program running first; the user's Quest 3 on a friend's PC by Link is one way.

1. Start the game as ever: it comes up on the screen at once, and SteamVR stays shut if it was.
2. **Fly in VR**, at the bottom right of its menu: it comes back in the headset, the menu straight ahead at arm's length,
   the world whole in both eyes. Close one eye, then the other: the same things in both.
3. Pull a trigger, take the First lesson: its words can be read, a grip flies where the hand points.
4. Each button of the table above does what [the Quest's](quest.md) does; the grips' push grows with the squeeze.
5. Fly fast down into a map: does it stay smooth? SteamVR's own frame graph, or the FPS in the view, says how fast.
6. The readouts and the horizon: there, whole, level, and sharp enough to read.
7. Open the headset's own menu in flight: the drone stops, and waits till a button's pressed after.
8. Turn aside in the chair, center the view by the headset's menu: the drone's ahead of you again.
9. Quit from SteamVR's menu, then once from the game's: it closes, and starts again afterwards.
10. Start it by Fly in VR with the headset unplugged: a page on the screen says none was found.
