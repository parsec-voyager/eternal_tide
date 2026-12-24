//! A surface map loaded again from its file while it's flown (reload.gd), whatever changed in it: where the drone is
//! on the map as it was, found again on the map as it is now ([`drone::Reloaded::carried`]); and the file read on a
//! thread of its own before the map's node is made ([`read_ahead`]).

use super::*;
use eternal_return_engine::mesh::Key;
use eternal_return_engine::numbers::quotient;
use eternal_return_engine::smooth::Stop;
use serde_json::Value;

/// A level of more cells across than 2^this places the drone by its height alone, right over the lattice point nearest
/// its foot (half a cell off at the most, a billionth of a face): the floats a mesh's points are told in can't say
/// where in the cell it was
const PLACED_BITS: usize = 30;
/// A height the same to this share is the same: the drone is left where it is, to the last bit
const SAME_HEIGHT: f64 = 1e-9;

/// A map read ahead of its node: its path, and the thread that reads it
type Ahead = (String, std::thread::JoinHandle<Result<Map, String>>);
static AHEAD: std::sync::Mutex<Option<Ahead>> = std::sync::Mutex::new(None);

/// The map at path read on a thread of its own, for the next node made of it (taken_ahead()), the one read before let
/// go; "": none. (In the node's own frame the smooth Darb torus's 2.8 MB held it 25 to 33 ms.)
pub(crate) fn read_ahead(path: &str) {
    let ahead = (!path.is_empty()).then(|| {
        // (Godot's files are asked on its own thread: a millisecond of it)
        let (name, bytes) = (path.to_string(), crate::read_file(path));
        let reading = std::thread::Builder::new().name("er map".into()).spawn(move || Map::read(&name, bytes?));
        (path.to_string(), reading.expect("a thread to read a map"))
    });
    let before = std::mem::replace(&mut *AHEAD.lock().unwrap_or_else(|e| e.into_inner()), ahead);
    if let Some((_, reading)) = before {
        crate::threads::let_go(reading);
    }
}

/// Whether the map read ahead is still being read
pub(crate) fn reading_ahead() -> bool {
    AHEAD.lock().unwrap_or_else(|e| e.into_inner()).as_ref().is_some_and(|(_, reading)| !reading.is_finished())
}

/// The map at path if it was read ahead, once
pub(crate) fn taken_ahead(path: &str) -> Option<Result<Map, String>> {
    let (_, reading) = AHEAD.lock().unwrap_or_else(|e| e.into_inner()).take_if(|(of, _)| of == path)?;
    Some(reading.join().unwrap_or_else(|_| Err(format!("{path}: its reading failed"))).map(Map::framed_here))
}

/// What the drone is over: its foot's face and place in it (0 to 1), the surface's normal there, and its height along
/// that (map units, under 0 inside the body)
struct Over {
    face: usize,
    at: [f64; 2],
    normal: V3,
    height: f64,
}

fn over(map: &Map, world: &World, p: V3) -> Result<Over, Stop> {
    let chart = map.chart();
    let anchor = (world.face, world.u.clone(), world.v.clone());
    let found = map.asked(|| below(&map.mesh, &chart, &map.search, world, p, Some(anchor.clone())))?;
    let cell = quotient(&IBig::ONE, &world.n);
    let at = [(&found.base.0, found.d[0]), (&found.base.1, found.d[1])]
        .map(|(base, d)| (quotient(base, &world.n) + d * cell).clamp(0.0, 1.0));
    let (normal, height) = match found.normal {
        Some(normal) => (normal, found.height),
        // (by a border between quads and triangles its height is the distance alone: the chart's own normal says which
        // side, as the tick asks it)
        None => {
            let normal = map.asked(|| chart.normal(found.face, at[0], at[1]))?;
            let side: f64 = (0..3).map(|a| (p[a] / map.rho - found.foot[a]) * normal[a]).sum();
            (normal, found.height.abs().copysign(side))
        }
    };
    Ok(Over { face: found.face, at, normal, height: height * map.rho })
}

/// Whether two maps' surfaces are one and the same, to the last bit: the same mesh at the same size and split (a smooth
/// one's chart is made from the mesh alone)
fn same_shape(map: &Map, was: &Map) -> bool {
    (map.k, map.rho, map.smooth.is_some()) == (was.k, was.rho, was.smooth.is_some())
        && map.corners == was.corners
        && map.chart == was.chart
}

/// The point (the mesh's own units) found on another mesh: the lattice point nearest its foot there, on the level of
/// this map whose cells are nearest `size` times the mesh's own units (its logarithm), as the world anchored at it, its
/// text and its levels; and the foot from that anchor and the normal there (map units)
fn found_again(map: &Map, point: V3, size: f64) -> Result<(String, i64, World, V3, V3), Stop> {
    let bad = |what: &str| Stop::Bad(what.into());
    let chart = map.chart();
    let corner = map.corners.first().and_then(|f| f.first()).ok_or_else(|| bad("a mesh of no faces"))?;
    let text = world_text(0, &Key::Vertex(*corner));
    let (_, whole) = World::from_text(&text, map.rho, map.k, &map.mesh).ok_or_else(|| bad("the mesh's own world"))?;
    let origin = map.asked(|| whole.origin(&chart))?;
    let p = [0, 1, 2].map(|a| origin[a] + map.rho * point[a]);
    let found = map.asked(|| below_anywhere(&map.mesh, &chart, &map.search, &whole, p))?;
    let levels = ((size - map.rho.ln()) / (map.k as f64).ln()).round().max(0.0) as i64;
    let m = IBig::from(map.k).pow(levels as usize);
    let (u, v) = cell_place(0, map.k, (&found.base.0, &found.base.1), found.d, levels).ok_or_else(|| bad("a foot"))?;
    let (i, j) = nearest_point_exact(map.mesh.sides(found.face), &u, &v, &m);
    let text = world_text(levels, &map.mesh.key(found.face, &i, &j, &m));
    let (levels, world) = World::from_text(&text, map.rho, map.k, &map.mesh).ok_or_else(|| bad("its world"))?;
    let mut foot = [0.0; 3];
    if m < (IBig::ONE << PLACED_BITS) {
        let cells = quotient(&m, &IBig::ONE);
        let here = map.asked(|| world.origin(&chart))?;
        foot = [0, 1, 2].map(|a| here[a] + cells * (map.rho * found.foot[a] - origin[a]));
    }
    let normal = match found.normal {
        Some(normal) => normal,
        None => map.asked(|| chart.normal(found.face, found.d[0].clamp(0.0, 1.0), found.d[1].clamp(0.0, 1.0)))?,
    };
    Ok((text, levels, world, foot, normal))
}

impl drone::Reloaded for ErSurfaceMap {
    fn is_loaded(&self) -> bool {
        self.map.is_some()
    }

    fn map_name(&self) -> &str {
        self.map.as_ref().map_or("", |map| &map.name)
    }

    /// The drone over the same place of the surface, as high over it as it was and on the same side, seeing it as big:
    /// on the same faces, moved, the same lattice point is its anchor still, however deep; on others (a mesh cut finer,
    /// another split a level) the surface's nearest point to where it was is.
    fn carried(&mut self, from: &Self, mut state: Value) -> Result<Value, String> {
        // (a dive as eased as it was: started over, it sped up till the frames were late again)
        self.pace.carry(&from.pace);
        let (Some(map), Some(was), Some(world)) = (self.map.as_ref(), from.map.as_ref(), from.world.as_ref()) else {
            return Err("no map loaded".into());
        };
        // (a color, a pattern, a frame changed: the drone where it is, nothing asked of either map. It's asked each frame
        // the flight's followed, and on a smooth map waited up to 25 ms for the builders at the chart)
        if same_shape(map, was) {
            return Ok(state);
        }
        let failed = |stop: Stop| format!("the drone's place on the map as it is now: {stop:?}");
        let p = from.drone.shown().position;
        let before = over(was, world, p).map_err(failed)?;
        let (text, new, mut p, larger) = if map.k == was.k && map.corners == was.corners {
            let larger = map.rho / was.rho;
            let (_, new) = World::from_text(&from.text, map.rho, map.k, &map.mesh)
                .ok_or_else(|| format!("a world {} unread", from.text))?;
            (from.text.clone(), new, p.map(|x| larger * x), larger)
        } else {
            let chart = was.chart();
            let (face, [u, v]) = ([before.face as i64], before.at);
            let foot = was.asked(|| chart.points(&face, &[u], &[v])).map_err(failed)?[0];
            let height = before.height / was.rho * quotient(&IBig::ONE, &world.n);
            let point = [0, 1, 2].map(|a| foot[a] + before.normal[a] * height);
            let size = was.rho.ln() + from.levels as f64 * (was.k as f64).ln();
            let (text, levels, new, foot, normal) = found_again(map, point, size).map_err(failed)?;
            let larger = (map.rho.ln() + levels as f64 * (map.k as f64).ln() - size).exp();
            (text, new, [0, 1, 2].map(|a| foot[a] + normal[a] * larger * before.height), larger)
        };
        let height = larger * before.height;
        let after = over(map, &new, p).map_err(failed)?;
        let off = height - after.height;
        if off.abs() > SAME_HEIGHT * height.abs() {
            p = [0, 1, 2].map(|a| p[a] + after.normal[a] * off);
        }
        state["world"] = text.into();
        let drone = &mut state["drone"];
        let clip = drone::floats::<2>(drone, "clip")?;
        let scale = drone::float(drone, "scale")?;
        drone["position"] = p.map(drone::exact).to_vec().into();
        drone["scale"] = drone::exact(larger * scale);
        drone["clip"] = clip.map(|x| drone::exact(larger * x)).to_vec().into();
        Ok(state)
    }
}
