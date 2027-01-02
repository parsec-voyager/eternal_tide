# Research

Background research done for the project: what exists like it, and studies of designs not built yet.

## Prior art (November 2026)

Nothing found combines it all (acro FPV physics with scale as a flight axis, auto scale, exact endless looping
worlds, live VJ use). The closest:

- **Fractal Flyers** (Air Addicts, Steam app 4636440, planned for 2027): FPV radio controls through raymarched
  fractals, to a drum and bass and breakcore soundtrack. No change of scale advertised.
- **Fractal Block World** (Dan Hathaway, 2021): fly, shrink and grow through fractal block worlds.
- **Everything** (David OReilly): tiers of scale loop from galaxies back to atoms.
- **Manifold Garden**: a 3D world that wraps, often drawing over 500 times its geometry.
- **Mandelbulber**: flight speed is a setting times the distance to the fractal's surface, auto scale's rule.

Research that names the same mechanisms:

- McCrae et al. 2009, "Multiscale 3D Navigation": a depth cubemap around the camera sets the travel speed.
- Kopper et al. 2006, and GiAnt (Argelaguet 2016): automatic scale and speed in multiscale virtual environments.
- Axelsson et al. 2017, "Dynamic Scene Graph" (OpenSpace): the nearest object becomes the origin, for precision.
- Gaia Sky (2025): speed scale = mix(closest, focus, a) over a smoothing radius: a lead for auto scale's distance
  swings.

Leads for designs: substitution tilings with loop factors that aren't whole numbers (Ammann-Beenker, 8-fold, factor
1 + sqrt 2; Penrose and girih, phi; the Bielefeld Tilings Encyclopedia catalogs them); Lu and Steinhardt 2007, the
self-similar subdivided girih at the Darb-i Imam shrine. VJ references: Johnathan Singer (Tipper's VJ), Datagrama,
Panoramical, Minter's VLM, Electric Sheep, Synesthesia, FragTool (TouchDesigner).

## Solid fractals by marching rays (22 December 2026)

What `march.rs` was written from: published math only. Mandelbulber's source, like most viewers', is under the GPL,
which this project's MIT license can't take in, so none was read.

- J. C. Hart, D. J. Sandin, L. H. Kauffman, "Ray tracing deterministic 3-D fractals" (SIGGRAPH 1989): a ray stepped by a
  bound on the distance to the fractal.
- The Mandelbulb: D. White and P. Nylander, 2009 (Wikipedia, "Mandelbulb"). Its distance estimate: V. da Silva and
  others, "Real-time rendering of complex fractals" (arXiv 2102.01747).
- Folding: M. H. Christensen, "Distance Estimated 3D Fractals III: Folding Space" (2011), after Knighty's kaleidoscopic
  iterated function systems (2010).
- The Mandelbox: Tom Lowe, 2010 (Wikipedia, "Mandelbox"; G. Helt, "Extending Mandelbox Fractals with Shape Inversions",
  arXiv 1809.01720). Its distance estimate: Christensen, "Distance Estimated 3D Fractals VI: The Mandelbox" (2011).
- Depth: K. I. Martin's perturbation of the Mandelbrot set (2013), one exact orbit and its neighbors' offsets from it.
- Longer steps: B. Keinert and others, "Enhanced Sphere Tracing" (2014).

What was found: the sponge is as sharp and as fast at any depth, each cube of it the whole again (a turn and a scaling,
nothing bent). The Mandelbulb is rich to some 6 to 12 decades down, then drawn out into smooth sheets: z^8 + c in three
dimensions stretches one way more than another at every step, so the deeper, the longer and thinner its forms. That's
the shape itself, not lost digits (whole numbers have the same). A fractal made only of folds, turns and scalings (the
Mandelbox, the other kaleidoscopic ones) keeps its forms at any depth, as the sponge does.

The flakes, the gasket and the halls (1 January 2027; docs/maps.md says what they look like), from published math too:
- Flakes: copies of a solid in its corners (Wikipedia, "N-flake"). A dodecahedron's just touch at 1 / (2 + phi). Folded
  (Christensen's III, above): mirrors into one part of the solid's symmetry, a scaling about its corner. Against the
  shape found by looking through the copies themselves, the distance told was 0.96 to 0.98 of it in the middle, never
  more.
- The Jerusalem cube: E. Baird, "The Jerusalem Cube" (2011; Wikipedia, "Menger sponge", "Variations"). Its pieces are of
  two sizes, s = sqrt(2) - 1 of the whole and s^2, which one scaling a round can't tell (here, 2 January 2027): a piece of
  the second size, mirrored, is exactly a piece of a piece of the first. So a point of one is mirrored onto that, and for
  the round it takes to get there it's "asleep": not folded as the rest are. Told by the piece it's likely nearest to
  alone, which is the wrong one of two that are about as near at 1 place in 130: up to 1.35 of how far it is there.
- The gasket in three dimensions: M. Borkovec, W. de Paris, R. Peikert, "The fractal dimension of the Apollonian sphere
  packing" (Fractals 2, 1994), by turning balls inside out. The halls: the same kind of thing with a cube's walls. K.
  Nakamura, "A New Algorithm for Rendering Kissing Schottky Groups" (Bridges 2016), and K. Nakamura and K. Ahara,
  "Sphairahedra and Three-Dimensional Fractals" (Bridges 2018), draw such groups by bringing a point back into the
  region between the balls, over and over, till it stays.
- How far off such a fractal is (worked out here): no orbit leaves, as one does with a scaling. It comes to rest in the
  region between the balls and walls, which the fractal only reaches the edges of. So how far it is from there is
  measured once, by some 16 to 24 points of the fractal (the marks: `settled_by()` in tools/march_shapes.py picks those
  that tell any place within 5%), and half of that over the stretch is a distance no ray passes the fractal by: 0.81
  of it at most at 566 places, 0.52 to 0.56 in the middle. Half, as the way back bends: what's near there may be up to
  twice as near here.
- Which way the nearest wall is, and how far exactly: what mirrors and turned balls do, however many, is one turn, one
  scaling and one turned ball. The turn and the scaling are the orbit's first derivative, the ball how the stretch
  changes, which is the second. With both, each mark is brought back to where it really is, and the nearest is the
  answer, a point of the fractal itself. By the first derivative alone the way told was off by more than a right angle
  at half of the places in the halls, and a drone that flew at the wall went round and round in its room.

The Romanesco (`march/buds.rs`, 2 January 2027): buds round a cone by golden turns, each the next one's size times 1.047.
- H. Vogel, "A better way to construct the sunflower head" (1979): the golden turn. R. V. Jean, "Phyllotaxis" (1994): the
  buds are a lattice on the cone rolled flat, by the logarithm of how far from the tip and the way round. Cells of 5
  buds one way and 8 the other are near to squares there, so the nearest is one of four about a point, told in closed
  form (near a whole's foot, where the spirals end, two of the four are others). Wrong for 1 point in 1,000 in a bud, for
  1 in 8,000 by more than a hundredth of its size; out in the open for some 1 in 30.
- No cone is flat, and a bud ends where the next one's cone is nearer. A step goes to there at most: as far as half of how
  much further the next one's cone is, and no less far than the cones are that either bud lies in. By the first alone a
  ray crept along such borders out in the open, where nothing is, till it ran out of steps (a dark patch in the sky near
  the foot). So the soonest border's other bud is followed down as well: two at once, 8.5 steps a ray for 11.5.
- A flight looks the nearest wall up bud by bud, nearest cones first, among the next so many as long as those may be
  nearer. With none in its ball it asks a ball 64 times as large, and so on.
- At 40 degrees, buds as wide as 0.28 of their distance and sunk by 0.35 left holes with the sky in them at the lattice's
  cells' middles (a ray in 1,000 from outside passed through); at 38, 0.31 and 0.45 none of 200,000.

A fractal as a list of steps (`march/steps.rs`), the Mandelbox the first: each step is written once as arithmetic, and
its exact form, the form for small offsets, its derivative and its shader are made from that by rule.
- The ratio of the Mandelbox's most stretch to its least stays the same with depth (1.4 at scale 2, 2.1 at -1.5), so it
  never melts. Scale 2 has something to see all over; at -1.5 a dive into a solid part of it ends at smooth walls.
- A dive aimed right at a crease has the fold in view at every depth, and one straight start for a ball of the view is
  wrong on one side of it: the ball is cut in two there. With none cut, a pixel's rounds grew in number with the depth.
- How far it is, told sooner (25 December 2026, worked out here): an orbit that never leaves has every number of it within
  2 |s| / (|s| - 1) of c / (1 + s) for a scale s and a box of side 1 (4 at scale 2). One that's further out by x is so by
  |s| x or more a round later, as much as the round stretched, so x over the stretch is a distance at once, where the
  ball about the whole wants the orbit followed 4 or 5 rounds more, and it's closer. The nearest points of 1,188 places
  were 0.90 of it away at the least, so 0.9 of it is gone. The light still goes by the ball: the cube's flat sides show.
- A ray's way in one step (25 December 2026, worked out here): stepping by the ball that's clear about its point, a ray
  along a wall creeps, one in seven of a close view's for over 64 steps. But a box fold mirrors, a ball fold leaves a
  point, scales it or turns the ball inside out, and all of these take a circle's arc to an arc, a line's one too. So up
  to the first crease its orbit crosses, what a round makes of the whole ray is an arc, told by a few numbers a round
  makes of the last one's, and where it comes too near the cube its orbits stay in is a square root away. It needs 0.9
  steps for 9.3 close up. The point itself, added each round, bends the arcs a little: that counts in a view as wide as the
  whole alone, where a step is kept short enough. How far a point surely is stays another matter: what a round stretches
  holds up to its creases, so stepping by the whole told distance let 1 ray in 2,000 past an edge; by the smaller ball a
  bound gives, 1 in 30,000 (1 in 5,000 before). `march/arcs.rs` has the arithmetic. It's for the lists that fold at a box
  and a ball with a scale over 1; the sponge has no need of it, the Mandelbulb's powers bend a line into no arc.
- Long steps or short ones (1 January 2027): a step by arcs is dear. By the compilers for the Mac's and the headset's
  GPUs (docs/quest.md) a round of it takes 5 times what one of a step by the ball does, and a GPU's rays wait for the
  slowest of their group. Close to the fractal it takes a third of the steps or fewer and wins; looking far along or
  past it a ray crosses a crease every little way, and half the steps cost twice the time: the Mac drew a dive at half
  its frame rate. No count of short steps before the long ones was good at both. Which of the two is cheaper is much
  the same all over a view, though (choosing for each group of pixels would save 10 to 20% more), so one ray a frame is
  tried both ways, and the last 64 tell: over 63 views, 46 of them from random dives, that came to 1 to 2% over the
  best choice each time by either compiler, and on the Mac itself it was the faster one at 18 views of 18. Each ends a
  little differently short of the surface, so as a view goes over from one to the other its light changes by as much as
  from moving an eighth of a pixel.
- A shader for each (the same day): a GPU gives every pixel the registers that the dearest part of its shader needs,
  whether the pixel comes there or not, and works at as many pixels at once as it has room for. By the Mac's compiler
  the short steps take 103 and leave room for 1,024, the long ones 161 and 576; with both in one shader the short ones'
  views paid for the long ones too, a fifth of the dive's frame rate. A uniform that says which to take doesn't help,
  nor a constant: the other's code has to be out of the text.
- Coloring that shifts little as the drone nears: a quarter of the palette for each round a point spends in the ball
  fold's inner radius. Seen from 4 times nearer, colors move by 0.7 of what they vary by over a view; by where the orbit
  is round an axis, 1.3.
- Moving the sponge and the Mandelbulb onto lists costs too much: `march.rs` has the figures.
- An equation typed in could be read into the same arithmetic, and dive as deep. It wouldn't come with the tight bound
  on its stretch that each known step has, only its derivative's: more work a round, or shorter steps. Nor with how far
  the fractal reaches, or where an orbit counts as gone. Not tried.

Three more with a code of their own (1 January 2027; the user's picks, and their wish that nothing morphs or fades on the
way in, only more detail comes out). Each is one fixed set of points with every size of detail in it from the first, and
each keeps its forms at any depth: every size is the one before, made smaller and turned, nothing bent.
- The nested gyroid (`march/waves.rs`): A. Schoen's surface (1970) by its usual stand-in, sin x cos y + sin y cos z +
  sin z cos x, its walls hollowed by the same wave six times smaller, and so on. Adding the small waves to the big one's
  value would move the big walls as detail comes in; taking away from them doesn't. The sine is a cubic for each half of a
  turn: whole numbers make it exactly, so a wall keeps its place however deep. Rims are round by I. Quilez's quadratic
  smooth maximum.
- Hilbert's curve of space as a solid (`march/cubes.rs`; D. Hilbert, 1891, a dimension up): thickened as it is, a finer
  order of the curve fills the whole cube and nothing's left to see. Here two orders at a time make a tube with narrow
  gaps between its folds, and the tube is again folded from a thinner one that comes in and leaves where its neighbors'
  do. Some hundred states say what's in each of a piece's cells, so a ray goes from open cell to open cell.
- Koch's curve as a land (`march/koch.rs`; H. von Koch, 1904, a dimension up): on the middle of every triangle a cube's
  corner stands, whose half squares and squares have pyramids of their own, each sort of face tiled by smaller ones of the
  three sorts.
- A ray's way in one step where all that stands on a face is under a low pyramid: it goes to where it enters the next one,
  12 to 16 steps a ray at any depth. At a thin edge a step from a hair past one pyramid can land behind the face itself
  with nothing of it overhead, and the ray was let by (up to 4% of a view's pixels near edges). So a step also asks
  whether it has just gone behind a face. And how far a step starts past where it goes over matters: a twentieth of a pixel
  let rays by at edges that a hundredth doesn't.
- Which of a face's own a point has to do with is asked one line at a time, never by two sums that share a line: a
  rounding had a point right on one in neither, all along a ray, and the ray went through the land. And a plane tiled
  without end is told from the tile under the camera, so a float32 holds it however far along it the drone is; from
  300,000 tiles up its tiles are taken bigger, as none shows from there.
- Koch's shader looked for the last face from the top at every step; kept from one step to the next, and folded by the
  faces' own symmetry for the search through a table, a pixel's work fell to a third.

## Mountains carved by water (1 January 2027)

What `march/land.rs` was written from: published ideas, no code read or taken. Where a source's code is under the MPL or
the GPL, only its description was used.

- Rivers first: a grid is flooded up from the sea, each point draining to the one it was reached from, and the land is
  raised against what the water carries off (the stream power law: rain gathered upstream, to a power, times the slope),
  solved upstream from the sea: J. Braun and S. D. Willett, "A very efficient O(n), implicit and parallel method to solve
  the stream power equation" (2013). It knows the whole land at once, so it can't go on without end: it makes the
  island, `examples/island.rs`, and the map's file holds that.
- Gullies from there on, a formula at any place: waves cut along the slopes of the land before, each level's along the
  last one's too (R. Skovbo Johansen, "Fast and Gorgeous Erosion Filter", 2026). A wave out of many small ones' sum and
  angle, so that it stays as deep where they meet (T. Tricard and others, "Procedural Phasor Noise", 2019).
- Rays over heights: pyramids of highest points (A. Tevs and others, "Maximum Mipmaps", 2008), here over squares round
  the drone that are each twice as fine as the last.

Worked out here:
- A height that's a sum of ever finer waves can't be had at a place directly a billion times in: each level leans on the
  slopes of all the ones before. So levels are kept round the drone and each is made from the one before, in whole
  numbers: floats differ in their last digit between a processor and a graphics chip, and each level doubles that, so
  some twelve levels down the drone would fly over other ground than is drawn.
- A new level moves the ground by up to half a step of the one before. Drawn as triangles some pixels wide, that's seen
  as the land swelling while you near it; with a step about a pixel it isn't, and the next levels' gullies, too fine for
  the ground itself yet, are put into the light alone. That many triangles would be too many for the headset.
- Slopes add up level by level, as a walk by chance does, so the ground gets steeper with the depth: of random dives'
  views, cliffs fill 3% at 250 times nearer, 25% at a million and half at a billion. Layers of rock that keep less of
  their slope (`hold`) make canyons and get there three times as fast. Gullies cut in space, into the cliffs too, were
  noisy and torn.

## Penrose on a torus (November 2026, research only)

A seamless Penrose torus: take the level-0 Robinson wheel (a decagon), remove the central regular decagon of radius
1/phi^2 (or 1/phi^4, 1/phi^6: the convexified central coronas of D^3, D^5, D^7, turned as the outer decagon), and
glue the ring to its mirror image along both rims. Cone points only at the rims' corners: 10 of 288 degrees (4 thick
rhombs) on the outer equator, 10 of 432 degrees (6 thick rhombs) on the inner. Mirror gluing keeps the substitution
consistent at every depth: every seam vertex at depths 1 to 3 is one of the 8 legal P3 vertex stars (a half-turn
gluing fails everywhere, which shows the checker works).

The conformal shape: the decagonal annulus's modulus (by finite elements) is M = 0.9575 for k = 1, so the torus's
q = r / sqrt(R^2 - r^2) = M / pi = 0.3048 and r/R = 0.2915 (the torus map's q is 0.3125, 2.5% off); k = 2 gives q =
0.611, r/R = 0.52. The map: a harmonic u between the rims and an angle per 36-degree sector (the corner rays are the
shape's mirror lines), then the torus's closed-form tube angle. Tile size: 90% within 0.83 to 1.10 of the median;
near the cones the scale goes as distance^0.2 (like a cube sphere's corners). The working files are in
`~/blender_tests/penrose_torus/` (needs numpy, scipy and matplotlib).
