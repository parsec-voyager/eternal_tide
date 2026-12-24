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
- Depth: K. I. Martin's perturbation of the Mandelbrot set (2013), one exact orbit and its neighbors' offsets from it.
- Longer steps: B. Keinert and others, "Enhanced Sphere Tracing" (2014).

What was found: the sponge is as sharp and as fast at any depth, each cube of it the whole again (a turn and a scaling,
nothing bent). The Mandelbulb is rich to some 6 to 12 decades down, then drawn out into smooth sheets: z^8 + c in three
dimensions stretches one way more than another at every step, so the deeper, the longer and thinner its forms. That's
the shape itself, not lost digits (whole numbers have the same). A fractal made only of folds, turns and scalings (the
Mandelbox, the other kaleidoscopic ones) keeps its forms at any depth, as the sponge does.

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
