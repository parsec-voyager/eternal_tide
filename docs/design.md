# Design rules

The user's rules for how the maps look and fly. The user owns the maps' design: a change to how something looks or
behaves needs their go ([AGENTS.md](../AGENTS.md)). When a look is at stake, restate it in words and, where readings
differ, render the candidates side by side before building: a look built on a misreading has been rejected four
times running.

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

## Inside a surface

Flying inside a surface map's solid is part of the game: from under the surface one sees what of the 3D frames
reaches through it (sunk post feet, arch sills, beam undersides, coarse levels' long beams cutting under a curve).
That look is kept; never hide frames from inside. Its rule: the cut on a frame never moves with distance (the floor
never moves relative to the frames, and smaller and smaller frames appear as you get closer). Built in the geometry,
not by a fragment discard (which cost the headset 2.3 ms a frame): each piece drawn up to its own ground from inside
(`frames/solids.rs`'s `under_mesh()`, `cut_at_ground()`, `under_shader()`; `set_frames_cut(false)` to test without).
Nothing based on the floor's depth works: the drawn surface is off the true one by more than a far frame's foot is
deep. The inside look may be redesigned later (to show more of a frame from inside, sink the pieces deeper, a fixed
share of their size).

The user's standard test, for any change to the floor or frames: on a surface map, let go of the selection, fly
through the surface into the solid, select the map again from inside, and let auto scale dive toward the surface
from inside. Both hosts draw floor and frames right from there.

## Settings

- **Tidal lock** on only for smooth shapes measured as true surfaces (the Earth and sphere maps) or shapes with
  sharp angles (a cube); off for meshes that approximate a curve (a torus, the monkey), where turning toward the
  closest face swings at every edge and makes a bumpy ride along the surface.
- **Loop** (scale the drone by the loop factor about the selected object) stays in both hosts' settings for plain
  meshes, whose look it makes. The endless engines loop by their own relabeling, however works best.
- **The spectator view leaves the Mac's HUD alone:** the HUD settings say what the Mac shows; no switch over them.

## Color

Color is thought of as the RGB cube (sRGB, 0 to 255). The liked region: the plane at B = 127, and two warped square
pyramids sharing that plane's square as their base, one with its point at black (0, 0, 0), the other at white (255,
255, 255). Below the plane (b <= 127), r and g are at most 255 b / 127; above it, r and g are at least 255 (b - 127) /
128. Favorites: the colors along the B = 127 plane, a little desaturated (pulled in from the square's edge toward its
middle). Walking round that square's edge is a hue circle (blue (0, 0, 127), violet, magenta (255, 0, 127), salmon,
yellow (255, 255, 127), lime, spring green (0, 255, 127), teal), so a rainbow still works. These are display values:
convert to linear for materials and shader uniforms.

## Arches

Arches default to horseshoe arches between octagonal pillars: a spandrel wall above a horseshoe arc (jamb 0.06,
springing 0.32, radius 0.46), reaching into octagonal ivory pillars, each level's arches lapis, turquoise, saffron or
rose in turn (the sphere maps' `parts_settings()`), rather than the older Inferno maps' arches.

## The two hosts

- **Godot matches Blender:** a feature ported to the engine or the Godot game behaves exactly as the add-on's, its
  pivots, directions, fallbacks and order included (read the add-on's code first). Where Blender's behavior can't
  carry over (float32 limits), use the add-on's own fallback and say so. An improvement is a proposal, not a change
  slipped into the port; a request that sounds like a change may mean "make it like Blender": ask when unsure.
- Blender and Godot get the same changes unless the user says otherwise or the change is the headset's alone; say
  when one is skipped.
- The user's saved maps keep what they saved for (the side panel shown, say), never a flight's spot: to see a spot
  from a screenshot, fly there again.
