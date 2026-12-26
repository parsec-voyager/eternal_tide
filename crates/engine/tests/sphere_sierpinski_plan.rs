//! sphere_sierpinski_plan.json: the plans of the sphere maps' Sierpinski motifs (the cube's binary carpet, the
//! icosahedron's Sierpinski globe) against the add-on's own (its sphere.py's Plan with sphere_sierpinski.py's CARPET
//! and GASKET, recorded by record_engine_sphere_sierpinski_plan.py, see spec/vectors.md): for cameras over worlds of
//! each layout, the plan (the levels drawn, the finest, the base color and its count of cut-outs, the Newton steps, the
//! extent, the walls) and the rows of the two buffers; and the add-on's views of the shader's fixtures for these motifs
//! (godot/tests), whose rows the plans must come to.

mod common;

use dashu::base::BitTest;
use dashu::integer::IBig;
use dashu::rational::RBig;
use eternal_return_engine::sphere_chart::V3;
use eternal_return_engine::sphere_ico::{self as ico, IcoPlan, IcoWorld};
use eternal_return_engine::sphere_plan::{self as plan, Frame, Motif, Plan};
use eternal_return_engine::sphere_sierpinski::{Carpet, Color, Gasket, LEVEL_ROWS, MOTIF, hole_srgb};
use eternal_return_engine::sphere_world::World;
use serde_json::Value;
use std::collections::BTreeMap;

/// Rounding only, as the stars' plans (tests/sphere_plan.rs): the chart's and the sphere's arithmetic is the same in
/// the same order but for the math libraries' last bits, and nothing cancels. A float is compared by its row's or
/// list's size as a whole.
const TOLERANCE: f64 = 1e-12;

fn float(v: &Value) -> f64 {
    f64::from_bits(v.as_u64().expect("a float's bits"))
}

fn floats(v: &Value) -> Vec<f64> {
    v.as_array().expect("floats").iter().map(float).collect()
}

fn v3(v: &Value) -> V3 {
    let f = floats(v);
    [f[0], f[1], f[2]]
}

fn whole(v: &Value) -> IBig {
    v.as_str().expect("a whole number in decimal").parse().expect("a whole number")
}

/// A string of float32s as 8 hex digits each.
fn hex32(v: &Value) -> Vec<f32> {
    let text = v.as_str().expect("float32s in hex");
    (0..text.len() / 8)
        .map(|i| f32::from_bits(u32::from_str_radix(&text[8 * i..8 * i + 8], 16).expect("hex")))
        .collect()
}

fn ints(v: &Value) -> Vec<i64> {
    v.as_array().expect("whole numbers").iter().map(|x| x.as_i64().expect("a whole number")).collect()
}

fn vectors() -> Value {
    let path = common::vectors("sphere_sierpinski_plan.json");
    serde_json::from_str(&std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))).unwrap()
}

fn cube_world(case: &Value) -> World {
    let a = &case["A"];
    World::new(case["n"].as_i64().unwrap(), [whole(&a[0]), whole(&a[1]), whole(&a[2])], float(&case["rho"]))
        .expect("a world")
}

fn ico_world(case: &Value) -> IcoWorld {
    let face = ints(&case["face"]);
    let w = &case["weights"];
    let anchor = ([face[0] as usize, face[1] as usize, face[2] as usize], [whole(&w[0]), whole(&w[1]), whole(&w[2])]);
    IcoWorld::new(case["n"].as_i64().unwrap(), &anchor, float(&case["rho"])).expect("a world")
}

/// The largest error of each kind of value met, and how many were compared.
#[derive(Default)]
struct Tally(BTreeMap<String, (usize, f64)>);

impl Tally {
    /// got against want, both flat lists of floats, by the list's size: within TOLERANCE of it. Infinities and NaN
    /// must be the same ones.
    fn close(&mut self, kind: &str, at: &str, got: &[f64], want: &[f64]) {
        assert_eq!(got.len(), want.len(), "{kind} at {at}: how many numbers");
        let entry = self.0.entry(kind.to_string()).or_insert((0, 0.0));
        entry.0 += 1;
        if want.iter().any(|x| !x.is_finite()) || got.iter().any(|x| !x.is_finite()) {
            for (g, w) in got.iter().zip(want) {
                assert!(g == w || (g.is_nan() && w.is_nan()), "{kind} at {at}: {got:?} where {want:?} is wanted");
            }
            return;
        }
        let size = want.iter().fold(0.0f64, |s, x| s.hypot(*x));
        let off = got.iter().zip(want).fold(0.0f64, |s, (g, w)| s.hypot(g - w));
        let error = if off == 0.0 { 0.0 } else { off / size };
        entry.1 = entry.1.max(error);
        assert!(error <= TOLERANCE, "{kind} at {at}: {got:?} where {want:?} is wanted ({error:e} of its size)");
    }

    /// float32 rows made of floats (the chart's, within rounding): each number within a float32 step of the add-on's,
    /// or within TOLERANCE of its row's size (as tests/sphere_plan.rs's close32()).
    fn close32(&mut self, kind: &str, at: &str, got: &[f32], want: &[f32]) {
        assert_eq!(got.len(), want.len(), "{kind} at {at}: how many numbers");
        let (mut count, mut worst, mut differing) = (0, 0.0f64, 0);
        for (r, (g_row, w_row)) in got.chunks(4).zip(want.chunks(4)).enumerate() {
            let size = w_row.iter().fold(0.0f64, |s, x| s.hypot(f64::from(*x)));
            for (i, (g, w)) in g_row.iter().zip(w_row).enumerate() {
                count += 1;
                let steps = if g.to_bits() == w.to_bits() || (*g == 0.0 && *w == 0.0) || (g.is_nan() && w.is_nan()) {
                    0.0
                } else if g.is_finite() && w.is_finite() && g.is_sign_negative() == w.is_sign_negative() {
                    (i64::from(g.to_bits()) - i64::from(w.to_bits())).abs() as f64
                } else if g.is_finite() && w.is_finite() {
                    f64::INFINITY
                } else {
                    f64::NAN
                };
                differing += usize::from(steps != 0.0);
                if steps > 1.0 || steps.is_nan() {
                    let off = (f64::from(*g) - f64::from(*w)).abs();
                    assert!(
                        off <= TOLERANCE * size,
                        "{kind} at {at}: row {r} number {i} is {g:e} where {w:e} is wanted"
                    );
                } else {
                    worst = worst.max(steps);
                }
            }
        }
        let entry = self.0.entry(format!("{kind} (float32 numbers, the worst a step off)")).or_insert((0, 0.0));
        entry.0 += count;
        entry.1 = entry.1.max(worst);
        self.0.entry(format!("{kind} (float32 numbers not bit-equal)")).or_insert((0, 0.0)).0 += differing;
    }

    fn report(&self) {
        for (kind, (count, worst)) in &self.0 {
            println!("{kind}: {count}, the worst off by {worst:.1e}");
        }
    }
}

/// What the checks read of a plan of either layout, and its sphere rows for a frame.
struct Got {
    finest: i64,
    fine_from: i64,
    first: i64,
    levels: Vec<usize>,
    biggest: usize,
    base: Color,
    base_cuts: i64,
    on_planet: bool,
    newton: (usize, usize),
    e_delta: [i64; 2],
    height: f64,
    extent: f64,
    walls: V3,
    m_corner: V3,
    /// The anchor's and the corner's reference rows.
    references: [Vec<f64>; 2],
    buffer: Vec<[f32; 4]>,
    fold: Vec<f32>,
    rows: Box<dyn Fn(&Frame) -> Vec<[f32; 4]>>,
}

/// The carpet's plan on a cube world, its levels' data checked to be the motif's own at its levels.
fn carpet_plan(world: &mut World, camera: V3, pixel_angle: f64, clip_end: f64) -> Option<Got> {
    let got = Plan::<Carpet>::with_motif(world, camera, pixel_angle, clip_end)?;
    let data: Vec<_> = got
        .levels
        .iter()
        .map(|l| <Carpet as Motif<World>>::level_data(world, *l, got.biggest.max(*l)).unwrap())
        .collect();
    assert_eq!(got.data, data, "the levels' data");
    let corner: Vec<_> = got.levels.iter().map(|l| <Carpet as Motif<World>>::corner_level_data(*l).unwrap()).collect();
    assert_eq!(got.corner_data, corner, "the levels' data from the corner");
    let flat = |rows: [[f64; 4]; 5]| rows.iter().flatten().copied().collect::<Vec<f64>>();
    Some(Got {
        finest: got.finest,
        fine_from: got.fine_from,
        first: got.first,
        levels: got.levels.clone(),
        biggest: got.biggest,
        base: got.base,
        base_cuts: got.base_cuts,
        on_planet: got.on_planet,
        newton: got.newton,
        e_delta: [got.charts.anchor.e_delta, got.charts.corner.e_delta],
        height: got.height,
        extent: got.extent,
        walls: got.walls,
        m_corner: got.charts.m_corner,
        references: [
            flat(plan::reference_rows(&got.charts.anchor, got.newton.0)),
            flat(plan::reference_rows(&got.charts.corner, got.newton.1)),
        ],
        buffer: plan::level_buffer(&got).expect("a level buffer"),
        fold: plan::fold_matrix(&got.fold).to_vec(),
        rows: Box::new(move |frame| plan::sphere_rows(&got, frame)),
    })
}

/// The gasket's plan on an icosahedron world (as carpet_plan()).
fn gasket_plan(world: &mut IcoWorld, camera: V3, pixel_angle: f64, clip_end: f64) -> Option<Got> {
    let got = IcoPlan::<Gasket>::with_motif(world, camera, pixel_angle, clip_end)?;
    let data: Vec<_> = got
        .levels
        .iter()
        .map(|l| <Gasket as Motif<IcoWorld>>::level_data(world, *l, got.biggest.max(*l)).unwrap())
        .collect();
    assert_eq!(got.data, data, "the levels' data");
    let corner: Vec<_> =
        got.levels.iter().map(|l| <Gasket as Motif<IcoWorld>>::corner_level_data(*l).unwrap()).collect();
    assert_eq!(got.corner_data, corner, "the levels' data from the corner");
    let flat = |rows: [[f64; 4]; 5]| rows.iter().flatten().copied().collect::<Vec<f64>>();
    Some(Got {
        finest: got.finest,
        fine_from: got.fine_from,
        first: got.first,
        levels: got.levels.clone(),
        biggest: got.biggest,
        base: got.base,
        base_cuts: got.base_cuts,
        on_planet: got.on_planet,
        newton: got.newton,
        e_delta: [got.charts.anchor.e_delta, got.charts.corner.e_delta],
        height: got.height,
        extent: got.extent,
        walls: got.walls,
        m_corner: got.charts.m_corner,
        references: [
            flat(ico::reference_rows(&got.charts.anchor, got.newton.0)),
            flat(ico::reference_rows(&got.charts.corner, got.newton.1)),
        ],
        buffer: ico::level_buffer(&got).expect("a level buffer"),
        fold: ico::fold_matrix(&got.fold).to_vec(),
        rows: Box::new(move |frame| ico::sphere_rows(&got, frame)),
    })
}

#[test]
fn constants() {
    let all = vectors();
    let c = &all["constants"];
    assert_eq!(LEVEL_ROWS as i64, c["LEVEL_ROWS"].as_i64().unwrap());
    assert_eq!(plan::MAX_LEVELS as i64, c["MAX_LEVELS"].as_i64().unwrap());
    // (the add-on's default motif: a map that doesn't say draws it)
    assert_eq!(MOTIF, c["default"].as_str().unwrap());
    let bits = |v: &Value| v.as_array().unwrap().iter().map(|x| x.as_u64().unwrap()).collect::<Vec<_>>();
    for (key, name, first, footprint, base) in [
        (
            "carpet",
            <Carpet as Motif<World>>::name(),
            <Carpet as Motif<World>>::first_level(),
            <Carpet as Motif<World>>::finest_footprint(),
            <Carpet as Motif<World>>::base(),
        ),
        (
            "gasket",
            <Gasket as Motif<IcoWorld>>::name(),
            <Gasket as Motif<IcoWorld>>::first_level(),
            <Gasket as Motif<IcoWorld>>::finest_footprint(),
            <Gasket as Motif<IcoWorld>>::base(),
        ),
    ] {
        let want = &c[key];
        assert_eq!(name, want["name"].as_str().unwrap(), "{key}: its name");
        assert_eq!(first, want["first_level"].as_i64().unwrap(), "{key}: its first level");
        assert_eq!(footprint.to_bits(), want["finest_footprint"].as_u64().unwrap(), "{key}: its finest footprint");
        assert_eq!(base.map(f64::to_bits).to_vec(), bits(&want["base"]), "{key}: its base");
    }
}

#[test]
fn plans_and_buffers() {
    let all = vectors();
    let colors = &all["colors"];
    let mut tally = Tally::default();
    let (mut plans, mut nones, mut frames, mut covered, mut counted, mut full) = (0, 0, 0, 0, 0, 0);
    for layout in ["cube", "ico"] {
        for case in all[layout].as_array().unwrap() {
            let at = format!("the {layout} world 2^{} at {}, rho {}", case["n"], case["text"], float(&case["rho"]));
            let (mut cube, mut icosahedron) =
                if layout == "cube" { (Some(cube_world(case)), None) } else { (None, Some(ico_world(case))) };
            for want in case["plans"].as_array().unwrap() {
                let at = format!("{at}, camera {:?}", v3(&want["camera"]));
                let (camera, pixel_angle, clip_end) =
                    (v3(&want["camera"]), float(&want["pixel_angle"]), float(&want["clip_end"]));
                let got = match (cube.as_mut(), icosahedron.as_mut()) {
                    (Some(world), _) => carpet_plan(world, camera, pixel_angle, clip_end),
                    (_, Some(world)) => gasket_plan(world, camera, pixel_angle, clip_end),
                    _ => unreachable!(),
                };
                if want.get("none").is_some() {
                    assert!(got.is_none(), "{at}: the add-on raises");
                    nones += 1;
                    continue;
                }
                let got = got.unwrap_or_else(|| panic!("{at}: no plan"));
                // (from inside the sphere the add-on saw no floor: plans_from_inside() has those)
                if float(&want["height"]) < 0.0 {
                    continue;
                }
                plans += 1;
                // Whole numbers, flags and the levels drawn: exactly
                assert_eq!(got.finest, want["finest"].as_i64().unwrap(), "{at}: the finest level");
                assert_eq!(got.fine_from, want["fine_from"].as_i64().unwrap(), "{at}: the first fine level");
                assert_eq!(got.first, want["first"].as_i64().unwrap(), "{at}: the first level");
                // (where more levels than a pixel walks had an edge in the view, the add-on left out the coarsest and the
                // color of an edge's one side: a_carpets_edges_keep_their_colors_however_deep() has those)
                let levels = ints(&want["levels"]);
                let whole = levels.len() < plan::MAX_LEVELS;
                if whole {
                    assert_eq!(got.levels.iter().map(|l| *l as i64).collect::<Vec<_>>(), levels, "{at}: the levels");
                    assert_eq!(got.base_cuts, want["base_cuts"].as_i64().unwrap(), "{at}: the base's cuts");
                } else {
                    full += 1;
                }
                assert_eq!(got.on_planet, want["on_planet"].as_bool().unwrap(), "{at}: on the planet");
                assert_eq!(
                    vec![got.newton.0 as i64, got.newton.1 as i64],
                    ints(&want["newton"]),
                    "{at}: the Newton steps"
                );
                assert_eq!(got.e_delta.to_vec(), ints(&want["e_delta"]), "{at}: the references' views");
                // (the base is the motif's or a cut-out's color, to the last bit)
                let base: Vec<u64> = want["base"].as_array().unwrap().iter().map(|x| x.as_u64().unwrap()).collect();
                assert!(!whole || got.base.map(f64::to_bits).to_vec() == base, "{at}: the base color");
                covered += usize::from(got.base != Carpet::BASE);
                counted += usize::from(got.base_cuts != 0);
                // Floats, from the chart's and the sphere's arithmetic
                tally.close("height", &at, &[got.height], &[float(&want["height"])]);
                tally.close("extent", &at, &[got.extent], &[float(&want["extent"])]);
                tally.close("walls", &at, &got.walls, &floats(&want["walls"]));
                tally.close("corner offset", &at, &got.m_corner, &floats(&want["m_corner"]));
                for (k, name) in ["reference_anchor", "reference_corner"].iter().enumerate() {
                    let Some(wanted) = want.get(*name) else { continue };
                    // (a row's own size: its parts are different powers of the view's size, which a flat norm would swamp)
                    for (r, (g, w)) in got.references[k].chunks(4).zip(floats(wanted).chunks(4)).enumerate() {
                        tally.close(name, &format!("{at}, row {r}"), g, w);
                    }
                }
                // The level buffer, every row to the bit: the first of each level the plan's, the next three the world's
                // (the anchor's place in the level's cells), the last two the level's colors
                assert_eq!(got.buffer.len(), got.levels.len() * LEVEL_ROWS, "{at}: the level buffer's rows");
                let heads = hex32(&want["level_heads"]);
                for (i, level) in got.levels.iter().enumerate() {
                    let Some(recorded) = levels.iter().position(|l| *l == *level as i64) else { continue };
                    let rows: Vec<f32> =
                        got.buffer[i * LEVEL_ROWS..(i + 1) * LEVEL_ROWS].iter().flatten().copied().collect();
                    let bits = |values: &[f32]| values.iter().map(|x| x.to_bits()).collect::<Vec<_>>();
                    // (a level far coarser than the finest has its steps a pixel in the add-on's rows, nothing in float32: it's
                    // drawn on smaller cells, and an_edge_shows_however_deep() has those)
                    if *level >= got.biggest {
                        assert_eq!(
                            bits(&rows[0..4]),
                            bits(&heads[4 * recorded..4 * recorded + 4]),
                            "{at}: level {level}'s first row"
                        );
                        assert_eq!(
                            bits(&rows[4..16]),
                            bits(&hex32(&case["level_rows"][level.to_string()])),
                            "{at}: level {level}'s place"
                        );
                    }
                    let index = if layout == "cube" { *level as i64 - 1 } else { *level as i64 };
                    assert_eq!(
                        bits(&rows[16..24]),
                        bits(&hex32(&colors[index.to_string()])),
                        "{at}: level {level}'s colors"
                    );
                }
                // The sphere buffer's rows for the frames recorded
                for frame in want["frames"].as_array().unwrap() {
                    let fog = floats(&frame["fog"]);
                    let tiles = floats(&frame["tiles"]);
                    let size = floats(&frame["pixel_size"]);
                    let input = Frame {
                        camera,
                        pixel_size: [size[0], size[1]],
                        fog: [0, 1, 2, 3, 4].map(|r| [fog[4 * r], fog[4 * r + 1], fog[4 * r + 2], fog[4 * r + 3]]),
                        sun_direction: v3(&frame["sun"]),
                        tiles: [tiles[0], tiles[1], tiles[2], tiles[3]],
                        behind: frame["behind"].as_bool().unwrap(),
                    };
                    let rows = (got.rows)(&input);
                    assert_eq!(rows.len(), plan::SPHERE_ROWS.len());
                    let mut flat: Vec<f32> = rows.iter().flatten().copied().collect();
                    let wanted = hex32(&frame["rows"]);
                    for name in ["uBase", "uMotif"].iter().filter(|_| !whole) {
                        let row = 4 * plan::SPHERE_ROWS.iter().position(|x| x == name).unwrap();
                        flat[row..row + 4].copy_from_slice(&wanted[row..row + 4]);
                    }
                    tally.close32("sphere rows", &at, &flat, &wanted);
                    frames += 1;
                }
            }
        }
    }
    println!(
        "{plans} plans ({covered} under a coarser level's cut-out, {counted} of them counted odd), {nones} the add-on raises for, {full} with levels left out, {frames} frames' rows"
    );
    tally.report();
    // (the vectors have views under cut-outs of both counts, and plans that the add-on raises for)
    assert!(plans > 150 && frames > 60 && covered > 40 && counted > 10 && nones >= 8);
}

/// A fixture's views (the ones godot/tests/sphere_shader_check.gd draws, for a motif) against the plans: the levels,
/// the finest and the Newton steps, and every row of both buffers.
fn fixture_views(file: &str) {
    let path = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../godot/tests").join(file);
    let fixture: Value =
        serde_json::from_str(&std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display())))
            .unwrap();
    let mut tally = Tally::default();
    for view in fixture["views"].as_array().unwrap() {
        let name = view["name"].as_str().unwrap();
        let p = &view["plan"];
        assert_eq!(p["motif"].as_str(), Some(MOTIF), "{name}: the motif");
        let weights = [whole(&p["anchor"][0]), whole(&p["anchor"][1]), whole(&p["anchor"][2])];
        let (n, rho) = (p["n"].as_i64().unwrap(), p["rho"].as_f64().unwrap());
        let camera: Vec<f64> = view["camera"].as_array().unwrap().iter().map(|x| x.as_f64().unwrap()).collect();
        let camera = [camera[0], camera[1], camera[2]];
        let height = view["height"].as_f64().unwrap();
        let pixel_angle = 2.0 * (view["fov"].as_f64().unwrap().to_radians() / 2.0).tan() / height;
        let far = view["far"].as_f64().unwrap();
        let got = if p["layout"].as_str() == Some(ico::LAYOUT) {
            let face = ints(&p["face"]);
            let anchor = ([face[0] as usize, face[1] as usize, face[2] as usize], weights);
            gasket_plan(&mut IcoWorld::new(n, &anchor, rho).expect("a world"), camera, pixel_angle, far)
        } else {
            carpet_plan(&mut World::new(n, weights, rho).expect("a world"), camera, pixel_angle, far)
        }
        .expect("a plan");
        let levels: Vec<usize> = p["levels"].as_array().unwrap().iter().map(|x| x.as_u64().unwrap() as usize).collect();
        assert_eq!(got.levels, levels, "{name}: the levels");
        assert_eq!(got.finest, p["finest"].as_i64().unwrap(), "{name}: the finest level");
        assert_eq!(vec![got.newton.0 as i64, got.newton.1 as i64], ints(&p["newton"]), "{name}: the Newton steps");
        // The fixture's rows: its camera, a sun, the picture's pixels and no tile pass, no fog
        let (width, tall) = ((height as i64 * 16 / 9) as f64, height);
        let sun = [0.35f64, -0.45, 0.82];
        let length = (sun[0] * sun[0] + sun[1] * sun[1] + sun[2] * sun[2]).sqrt();
        let input = Frame {
            camera,
            pixel_size: [2.0 / width, 2.0 / tall],
            fog: [[0.0; 4]; 5],
            sun_direction: sun.map(|x| x / length),
            tiles: [width, tall, 0.0, 0.0],
            behind: false,
        };
        let rows: Vec<f32> = (got.rows)(&input).iter().flatten().copied().collect();
        let wanted = |rows: &Value| -> Vec<f32> {
            rows.as_array()
                .unwrap()
                .iter()
                .flat_map(|r| r.as_array().unwrap().iter().map(|x| x.as_f64().unwrap() as f32))
                .collect()
        };
        tally.close32(&format!("{name}: sphere rows"), name, &rows, &wanted(&view["rows"]));
        let buffer: Vec<f32> = got.buffer.iter().flatten().copied().collect();
        let want_levels = wanted(&view["levels"]);
        assert_eq!(buffer.len(), want_levels.len(), "{name}: the levels' rows");
        assert_eq!(buffer, want_levels, "{name}: the levels' rows");
        // The fold by rows as the shader's mat4 by columns (the icosahedron's in floats, the port's and the add-on's
        // each their own roundings of it)
        let fold: Vec<f64> = view["fold"].as_array().unwrap().iter().map(|x| x.as_f64().unwrap()).collect();
        let mut want_fold = [0.0f32; 16];
        want_fold[15] = 1.0;
        for r in 0..3 {
            for c in 0..3 {
                want_fold[4 * c + r] = fold[3 * r + c] as f32;
            }
        }
        tally.close32(&format!("{name}: the fold"), name, &got.fold, &want_fold);
    }
    tally.report();
}

#[test]
fn the_carpet_fixtures_views() {
    fixture_views("sphere_carpet_shader_fixture.json");
}

#[test]
fn the_gasket_fixtures_views() {
    fixture_views("sphere_gasket_shader_fixture.json");
}

/// Dives over the carpet's edges and corners, from 20 to 1,100 halvings down, at each of the edge's own levels: points
/// all over the view have the color and the count of the finest cut-out they're in, of all the levels there are down to
/// the finest drawn, as the shader works them out from the plan's. By an edge every finer level has an edge too, more than
/// a pixel walks: the coarsest were left out, and from some 42 halvings below the corner's own level the ground on one
/// side of it was the color of what's never cut out (found by the review of 25 December 2026, bug 35).
#[test]
fn a_carpets_edges_keep_their_colors_however_deep() {
    // (which of the levels a level's cut-out is over a point at, a coordinate in 2^-FINE of a unit: the cut-out half of
    // its cell has that bit unset)
    const FINE: i64 = 40;
    let cut = |n: i64, [x, y]: &[IBig; 2], level: i64| {
        let bit = (n - level + FINE) as usize;
        !x.bit(bit) && !y.bit(bit)
    };
    let mut full = 0;
    for n in [20i64, 40, 42, 43, 48, 60, 100, 300, 1100] {
        let side = IBig::ONE << n as usize;
        // A coordinate on an edge of level s's own, the ones above it by turns; a third of the way over; the middle line;
        // the cube's edge
        let on = |s: i64| {
            let half = (n - s) as usize;
            ((&side / IBig::from(3)) >> (half + 1) << (half + 1)) + (IBig::ONE << half)
        };
        let places = [on(1), on(2), on(7), on(n / 2), on(n - 3), &side / IBig::from(3), IBig::ZERO, side.clone()];
        for (a, b) in places.iter().flat_map(|a| places.iter().map(move |b| (a, b))) {
            if *a == side && *b == side || a > b {
                continue;
            }
            let mut world = World::new(n, [a.clone(), b.clone(), side.clone()], 1.0).unwrap();
            // (a world's anchor is folded: its own a and b)
            let [a, b] = [1, 2].map(|k| world.folded[k].clone());
            let normal = world.normal();
            let height = 3.0;
            let plan = Plan::<Carpet>::with_motif(&mut world, normal.map(|x| height * x), 1.0 / 900.0, 1e5).unwrap();
            let said = format!("{n} halvings, a {a:x} b {b:x}");
            assert!(plan.levels.len() <= plan::MAX_LEVELS, "{said}: {} levels", plan.levels.len());
            full += usize::from(plan.levels.len() > 40);
            let units = (plan.extent * 2f64.powi(FINE as i32)) as i64;
            for (i, j) in (-3..=3).flat_map(|i| (-3..=3).map(move |j| (i, j))) {
                let last = (&side << FINE as usize) - IBig::ONE;
                // (sevenths, none of them on an edge; mirrored across the middle line and the cube's edge)
                let point = [(&a, 2 * i + 1), (&b, 2 * j + 1)].map(|(c, i)| {
                    let x = (c << FINE as usize) + IBig::from(units / 7 * i + 1);
                    let x = if x < IBig::ZERO { -x } else { x };
                    if x > last { &last + &last - x } else { x }
                });
                let count = |levels: &mut dyn Iterator<Item = i64>, from: (Color, i64)| {
                    levels
                        .filter(|&level| cut(n, &point, level))
                        .fold(from, |(_, cuts), level| (hole_srgb(level - 1, (cuts + 1) % 2 == 1), cuts + 1))
                };
                let want = count(&mut (1..=plan.finest), (Carpet::BASE, 0));
                let got = count(&mut plan.levels.iter().map(|&level| level as i64), (plan.base, plan.base_cuts));
                assert_eq!((got.0, got.1 % 2), (want.0, want.1 % 2), "{said}: at {i} {j} (levels {:?})", plan.levels);
            }
        }
    }
    eprintln!("{full} plans of more than 40 levels");
}

/// The floor seen from inside the sphere, on the vectors' worlds of both layouts: as fine as from as high over it, and
/// planned out as far, its coarsest levels too. (The add-on planned no floor
/// there but the point below, and drew none.)
#[test]
fn plans_from_inside() {
    let all = vectors();
    let mut plans = 0;
    for layout in ["cube", "ico"] {
        for case in all[layout].as_array().unwrap() {
            let (mut cube, mut icosahedron) = (None, None);
            let (normal, n, rho) = if layout == "cube" {
                let world = cube.insert(cube_world(case));
                (world.normal(), world.n, world.rho)
            } else {
                let world = icosahedron.insert(ico_world(case));
                (world.normal(), world.n, world.rho)
            };
            let radius = if n < 1000 { rho * 2f64.powi(n as i32) } else { f64::INFINITY };
            for depth in [0.9 * radius, 0.1 * radius, 1e3, 1.0, 1e-3].into_iter().filter(|d| *d <= 0.9 * radius) {
                if !(depth < 1e12) {
                    continue;
                }
                let at =
                    format!("{}, {depth} deep", case["text"].as_str().unwrap().chars().take(40).collect::<String>());
                let mut from = |height: f64| {
                    let camera = normal.map(|x| height * x);
                    let got = match (cube.as_mut(), icosahedron.as_mut()) {
                        (Some(world), _) => carpet_plan(world, camera, 1.0 / 900.0, 1e4 * depth),
                        (_, Some(world)) => gasket_plan(world, camera, 1.0 / 900.0, 1e4 * depth),
                        _ => unreachable!(),
                    };
                    got.unwrap_or_else(|| panic!("{at}: no plan from {height}"))
                };
                let (over, inside) = (from(depth), from(-depth));
                assert!((inside.height + depth).abs() <= 1e-9 * depth, "{at}: {} high", inside.height);
                assert!((over.finest - inside.finest).abs() <= 1, "{at}: {} and {}", over.finest, inside.finest);
                // (a few points of the view tell its extent, on a sphere seen whole now some part of the way to its end)
                assert!(inside.extent >= 0.5 * over.extent, "{at}: {} and {}", over.extent, inside.extent);
                let coarsest = |got: &Got| got.levels.iter().min().copied();
                assert!(coarsest(&inside) <= coarsest(&over), "{at}: {:?} and {:?}", over.levels, inside.levels);
                plans += 1;
            }
        }
    }
    assert!(plans > 60, "{plans} plans from inside");
}

/// Dives over a cut-out's edge and its corners on both layouts, 90 to 1,100 halvings below it: its level is drawn on cells
/// the shader's float32s can tell a pixel's steps in, and each point of the view is cut out there or not as it is on the
/// level's own, however near the edge. (Some 100 halvings below it the steps were nothing: the whole view was on the
/// edge, and drawn in its outline's near black; found on the way to bug 35's mend, 25 December 2026.)
#[test]
fn an_edge_shows_however_deep() {
    let exact = |x: f64| RBig::try_from(x).unwrap();
    let frac = |x: &RBig| x - RBig::from(x.floor());
    let half = RBig::from(IBig::ONE) / RBig::from(IBig::from(2));
    let units = |k: i64| RBig::from(IBig::ONE << k as usize);
    let sum = |words: &[f32]| words.iter().fold(RBig::ZERO, |s, w| s + exact(f64::from(*w)));
    let mut far = [0; 2];
    for n in [90i64, 130, 300, 1100] {
        let side = IBig::ONE << n as usize;
        let on = |shift: usize, off: i64| (&side >> shift) + IBig::from(off);
        let places = [on(1, 0), on(1, 3), on(2, 0), on(2, -3), on(4, 0), &side / IBig::from(6), &side / IBig::from(5)];
        for (a, b) in places.iter().flat_map(|a| places.iter().map(move |b| (a, b))) {
            // (two of a triangle's weights, its third none below 0)
            let layouts = if a + b > side { 1 } else { 2 };
            for (layout, count) in far.iter_mut().enumerate().take(layouts) {
                let camera = |normal: [f64; 3]| normal.map(|x| 3.0 * x);
                let folded;
                let got = if layout == 0 {
                    let mut world = World::new(n, [a.clone(), b.clone(), side.clone()], 1.0).unwrap();
                    folded = [1, 2].map(|k| world.folded[k].clone());
                    let camera = camera(world.normal());
                    carpet_plan(&mut world, camera, 1.0 / 900.0, 1e5)
                } else {
                    let rest = &side - a - b;
                    let mut world = IcoWorld::new(n, &([0, 1, 2], [rest, a.clone(), b.clone()]), 1.0).unwrap();
                    folded = [1, 2].map(|k| world.folded[k].clone());
                    let camera = camera(world.normal());
                    gasket_plan(&mut world, camera, 1.0 / 900.0, 1e5)
                }
                .unwrap();
                // A cut-out's own test, as the shader has it, of a point's place in cells along both axes
                let cut = |[x, y]: [RBig; 2]| {
                    if layout == 0 {
                        return frac(&x) < half && frac(&y) < half;
                    }
                    let z = &x + &y;
                    let up = z.floor() == x.floor() + y.floor();
                    let [x, y, z] = [x, y, z].map(|x| frac(&x) < half);
                    if up { x && y && !z } else { !x && !y && z }
                };
                // (and some of the levels with no edge in the view, which aren't drawn: they're what the rest is)
                let first = got.first as usize;
                for level in (first..got.biggest).filter(|l| got.levels.contains(l) || l % 41 == 3) {
                    let said =
                        format!("{n} halvings, a {a:x} b {b:x}, layout {layout}, level {level} on {}", got.biggest);
                    let [x, y] = [&folded[0], &folded[1]];
                    let (own, on) = (level as i64, got.biggest as i64);
                    let words = if layout == 0 {
                        Carpet::level_data(n, x, y, own, on).unwrap().words.to_vec()
                    } else {
                        Gasket::level_data(n, x, y, own, on).unwrap().words[..6].to_vec()
                    };
                    if let Some(i) = got.levels.iter().position(|l| *l == level) {
                        *count += 1;
                        let rows = &got.buffer[i * LEVEL_ROWS..(i + 1) * LEVEL_ROWS];
                        assert!(rows[0][0].abs() > 1e-20, "{said}: a step of {:e}", rows[0][0]);
                        assert_eq!([&rows[1][..], &rows[2][..2]].concat(), words, "{said}: its place in the buffer");
                    }
                    // (a unit in cells: the cube's level 1 has cells of N units, the icosahedron's level 0)
                    let cell = |level: usize| units(n - level as i64 + i64::from(layout == 0));
                    let (own, drawn) = (cell(level), cell(got.biggest));
                    assert!(drawn > exact(16.0 * got.extent), "{said}: cells no bigger than the view");
                    let place = [&words[..3], &words[3..]].map(sum);
                    let e = got.extent * 0.7;
                    let near = 2f64.powi(-20);
                    for (x, y) in [-e, -3.0 - near, -3.0 + near, -near, near, 3.0 - near, 3.0 + near, e]
                        .iter()
                        .flat_map(|x| [-e, -3.1, -near, near, 3.1, e].map(|y| (*x, y)))
                    {
                        let off = [exact(x), exact(y)];
                        let want = cut([0, 1].map(|k| (RBig::from(folded[k].clone()) + &off[k]) / &own));
                        let shown = cut([0, 1].map(|k| &place[k] + &off[k] / &drawn));
                        assert_eq!(shown, want, "{said}: {x} {y} off");
                    }
                }
            }
        }
    }
    assert!(far[0] > 40 && far[1] > 40, "{far:?} levels drawn on smaller cells");
}
