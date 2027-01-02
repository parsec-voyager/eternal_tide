//! A scene map's meshes made ready to draw: each with its coarser levels of detail, a big one also in parts (parts.rs),
//! a flat-shaded one with as few corners as its look allows (flat.rs). Making them takes a scene of millions of
//! triangles some seconds, so they're kept in a file (scene.rs's meshes()).

use super::flat::{self, Facets};
use super::groups::{self, Made};
use super::{closed, parts};
use eternal_tide_engine::hash::Map;
use eternal_tide_engine::supply::side_by_side;
use godot::classes::mesh::{ArrayType, PrimitiveType};
use godot::classes::{ArrayMesh, ImporterMesh, WorkerThreadPool};
use godot::prelude::*;

/// The angle (degrees) under which a mesh's corners at one place count as one for its levels of detail (Godot's
/// importer's own)
const LOD_MERGE_ANGLE: f32 = 60.0;

/// The most triangles of a part of a mesh drawn by itself (parts.rs), in a scene of more than LINED_MOST: enough that a
/// scene of millions is a few hundred draws, few enough that what's behind the camera or far off is told from what's near
const PART_MOST: usize = 8192;
/// A mesh of no more triangles than this isn't cut: some draws more, and the parts' edges at every level of detail, for
/// little that's left out
const WHOLE_MOST: usize = 4 * PART_MOST;

/// How much of its surface a flat-shaded mesh's coarser level has to keep. Godot measures how far a level's faces are
/// from the full mesh's, not whether they're still there: a net of wires thinner than a pixel lost most of them, and
/// its color, from afar
const KEPT: f64 = 0.9;

/// How far off the full mesh the finest level of a whole is, for each 1 it's away from the camera: most of a pixel of a
/// 5K screen, a third of one of the headset's
const WHOLE_OFF: f32 = 5e-4;

/// From how far off its middle a mesh is drawn whole, in what it reaches from there, at least; and at most, or it's in
/// parts from everywhere
const WHOLE_FROM: (f32, f32) = (2.0, 16.0);

/// How many times as far off as Godot has it a flat-shaded mesh's coarser level is taken to be, so it's drawn from as
/// many times as far away: it's shaded from corner to corner, and where a corner was a pixel off, so were highlights by
/// more, with creases in them
const CREASED: f32 = 2.0;

/// How big a flat-shaded mesh's faces may be where a coarser level shades over them (Facets::smoothed()), for each 1
/// that Godot takes a level to be off: it draws a level where that's a pixel
const SMOOTHED: f32 = 2.0;

/// From how many triangles a mesh's outlines are a surface of their own: of each, the triangles that look the wrong way
/// for it aren't sent (groups.rs); and a flat mesh is drawn by its places, only its outlines by its faces' own corners
const APART_LEAST: usize = 1000;
/// Of a mesh that so many objects share at the most: what one of them can't see, another can
const SHARED_MOST: usize = 3;
/// Of any other, a flat one's are where it has so many times the corners by its faces that it has by its places, or where
/// its outlines can have coarser levels from so many times nearer by than it can
const APART: f64 = 1.5;
const SOONER: f32 = 1.5;

/// A mesh as lists: its corners' places, the ways they look, its triangles; and its coarser levels, triangles over the
/// same corners, each with how far off the full one it is (the mesh's own units), finest first
#[derive(Clone, Default)]
struct Solid {
    places: Vec<Vector3>,
    ways: Vec<Vector3>,
    indices: Vec<i32>,
    coarser: Vec<(f32, Vec<i32>)>,
    /// Its outlines' own, where they're a surface of their own (Solid::surfaces()): a black line's shape doesn't wait
    /// for a shading that can't be told apart (faces_kept())
    rims: Vec<(f32, Vec<i32>)>,
    faces: Option<Faces>,
    /// Whether its outlines can be a surface of their own, and both be sent in groups
    apart: bool,
    grouped: bool,
}

/// A flat-shaded mesh's faces, which has one corner a place: the corners that they have (flat.rs), and its triangles
/// over those; how big those are that a coarser level shades over. `own`: the triangles are the faces themselves, not a
/// coarser level's of them
#[derive(Clone)]
struct Faces {
    facets: Facets,
    over: Vec<i32>,
    smoothed: f32,
    own: bool,
}

/// What's drawn of a mesh: its corners' places, the ways they look, its triangles and coarser levels; and from which
/// corner on a flat-shaded object is shaded by its corners, not each triangle by its own way (scene.rs's flat_faces)
#[derive(Clone)]
struct Surface {
    places: Vec<Vector3>,
    ways: Vec<Vector3>,
    indices: Vec<i32>,
    coarser: Vec<(f32, Vec<i32>)>,
    smooth_from: usize,
    /// Its triangles in groups (groups.rs), in that order then, if it's one of a mesh whose outlines are another
    groups: Option<Made>,
}

/// Which parts of a mesh are of a closed one (Shape::closed), and its holes (Shape::hole)
#[derive(Default)]
struct Closed {
    parts: Vec<bool>,
    hole: Option<(Vector3, f32)>,
}

/// A mesh ready to draw: whole, and in the parts it's drawn in from near by (none: always whole). No whole: in parts
/// from everywhere, for one whose whole would save nothing
#[derive(Default)]
pub(super) struct Shape {
    pub whole: Option<Gd<ArrayMesh>>,
    pub parts: Vec<Gd<ArrayMesh>>,
    /// From how far off its middle it's whole, for each 1 it reaches from there
    pub from: f32,
    /// Whether the whole, and each part, is of a closed mesh (closed.rs), with no hole of it in it; and the middle of
    /// its holes, and how far they reach from there. Only told in a scene that's cut
    pub closed: (bool, Vec<bool>),
    pub hole: Option<(Vector3, f32)>,
}

/// A mesh to make ready: whether its faces are flat (each looks one way, whatever its corners' normals say)
pub(super) struct Wanted {
    pub mesh: Gd<ArrayMesh>,
    pub flat: bool,
    /// How many objects draw it
    pub users: usize,
}

/// These meshes ready to draw (one that isn't of triangles: as it is). `cut`, for a scene of many triangles: the big
/// ones in parts too, and a flat one's outlines a surface of their own where that spares corners (outlined()); a small
/// scene's have lines at their edges instead, which take each face's own corners (edges.rs)
pub(super) fn shapes(wanted: &[Wanted], cut: bool) -> Vec<Shape> {
    let read: Vec<(Option<Solid>, bool, usize)> = wanted.iter().map(|w| (solid(&w.mesh), w.flat, w.users)).collect();
    // Each mesh, and its parts' triangles over its corners, or all of them
    let meshes = side_by_side(&read, |(solid, flat, users)| {
        let solid = solid.as_ref()?;
        let mut solid = if *flat { solid.by_places() } else { solid.clone() };
        (solid.apart, solid.grouped) = (cut, cut && *users <= SHARED_MOST);
        let whole = !cut || solid.indices.len() <= 3 * WHOLE_MOST;
        let mut parts = parts::parts(&solid.places, &solid.indices, if whole { usize::MAX } else { PART_MOST });
        // (none, of a flat one squashed to a line or a point)
        parts.retain(|part| !part.is_empty());
        let open = if !cut {
            None
        } else if *flat {
            // (it has one corner a place)
            let at: Vec<i32> = (0..solid.places.len() as i32).collect();
            closed::open(&solid.places, &at, &solid.indices)
        } else {
            let (at, places) = flat::one_place(&solid.places);
            closed::open(&places, &at, &solid.indices)
        };
        let whole = |of: &[i32]| open.as_ref().is_some_and(|open| of.iter().all(|&i| !open.corners[i as usize]));
        let closed = parts.iter().map(|part| whole(part)).collect();
        Some((solid, parts, Closed { parts: closed, hole: open.and_then(|open| open.hole) }))
    });
    let flat: Vec<bool> = read.into_iter().map(|(_, flat, _)| flat).collect();
    let as_is: Vec<bool> = meshes.iter().map(Option::is_none).collect();
    let counts: Vec<usize> = meshes.iter().map(|mesh| mesh.as_ref().map_or(0, |(_, parts, _)| parts.len())).collect();
    let each: Vec<(&Solid, bool, &Vec<i32>)> = (meshes.iter().zip(&flat))
        .filter_map(|(mesh, &flat)| Some((mesh.as_ref()?, flat)))
        .flat_map(|((solid, parts, _), flat)| parts.iter().map(move |part| (solid, flat, part)))
        .collect();
    let parts = side_by_side(&each, |(solid, flat, triangles)| {
        let mut part = solid.part(triangles);
        if *flat {
            let (facets, over) = Facets::of(&part.places, &part.indices);
            let smoothed = facets.smoothed(&part.places, &over);
            part.faces = Some(Faces { facets, over, smoothed, own: true });
        }
        part
    });
    let closed: Vec<Closed> =
        meshes.into_iter().map(|mesh| mesh.map_or(Closed::default(), |(.., told)| told)).collect();
    let mut parts = leveled(parts);
    parts.iter_mut().for_each(Solid::faces_kept);
    // The wholes, made of their parts
    let mut spans = Vec::with_capacity(counts.len());
    let mut from = 0;
    for count in counts {
        spans.push(from..from + count);
        from += count;
    }
    let of = |span: &std::ops::Range<usize>| &parts[span.clone()];
    let froms: Vec<f32> = spans.iter().map(|span| whole_from(of(span))).collect();
    let numbered: Vec<usize> = (0..spans.len()).collect();
    let wholes = side_by_side(&numbered, |&i| {
        let cut = spans[i].len() > 1 && froms[i] <= WHOLE_FROM.1;
        if cut { whole(of(&spans[i]), froms[i]) } else { None }
    });
    let whole_of: Vec<Option<usize>> = wholes
        .iter()
        .scan(0, |n, whole| {
            *n += usize::from(whole.is_some());
            Some(whole.is_some().then(|| *n - 1))
        })
        .collect();
    let wholes = leveled(wholes.into_iter().flatten().collect());
    let drawn = side_by_side(&parts, Solid::surfaces);
    let mut drawn = drawn.into_iter().map(|surfaces| mesh_of(&surfaces));
    let mut out = Vec::with_capacity(wanted.len());
    let told = whole_of.into_iter().zip(froms).zip(closed);
    for (((span, wanted), as_is), ((whole_at, from), closed)) in spans.iter().zip(wanted).zip(as_is).zip(told) {
        let mut own: Vec<Gd<ArrayMesh>> = drawn.by_ref().take(span.len()).collect();
        out.push(match own.len() {
            0 => Shape { whole: as_is.then(|| wanted.mesh.clone()), ..Shape::default() },
            1 => Shape { whole: own.pop(), closed: (closed.parts[0], vec![]), hole: closed.hole, ..Shape::default() },
            _ => {
                let off = whole_off(of(span), from);
                let whole = whole_at.map(|i| &wholes[i]).filter(|whole| worth(whole, of(span)));
                let whole = whole.map(|whole| {
                    let mut whole = whole.clone();
                    whole.coarser.iter_mut().for_each(|(own, _)| *own += off);
                    mesh_of(&whole.surfaces())
                });
                let Closed { parts, hole } = closed;
                Shape { whole, parts: own, from, closed: (parts.iter().all(|&c| c), parts), hole }
            }
        });
    }
    out
}

/// Whether a mesh's second surface is its outlines' (Solid::surfaces())
pub(super) fn outlined(mesh: &Gd<ArrayMesh>) -> bool {
    mesh.get_surface_count() == 2
}

/// A mesh's triangles as lists, those of all its surfaces: None if it has any other kind, or none
fn solid(mesh: &Gd<ArrayMesh>) -> Option<Solid> {
    let mut all = Solid::default();
    for s in 0..mesh.get_surface_count() {
        if mesh.surface_get_primitive_type(s) != PrimitiveType::TRIANGLES {
            return None;
        }
        let arrays = mesh.surface_get_arrays(s);
        let list = |kind: ArrayType| arrays.at(kind.ord() as usize);
        let places: PackedVector3Array = list(ArrayType::VERTEX).try_to().ok()?;
        let ways: PackedVector3Array = list(ArrayType::NORMAL).try_to().ok()?;
        let first = all.places.len() as i32;
        match list(ArrayType::INDEX).try_to::<PackedInt32Array>() {
            Ok(indices) if !indices.is_empty() => all.indices.extend(indices.as_slice().iter().map(|i| first + i)),
            _ => all.indices.extend(first..first + places.len() as i32),
        }
        all.places.extend_from_slice(places.as_slice());
        all.ways.extend_from_slice(ways.as_slice());
    }
    (!all.indices.is_empty() && all.ways.len() == all.places.len()).then_some(all)
}

/// How far a mesh's parts reach from its middle
fn reach(parts: &[Solid]) -> f32 {
    let places = || parts.iter().flat_map(|p| p.places.iter().copied());
    let Some(first) = places().next() else { return 0.0 };
    let (low, high) = places().fold((first, first), |(l, h), p| (l.coord_min(p), h.coord_max(p)));
    0.5 * (high - low).length()
}

/// From how far off a mesh may be drawn whole (Shape::from): where all its parts have a level that shades over their
/// faces, if they need one. Never, if its parts have hardly any coarser levels: a net of wires, which has none as a
/// whole either (and looking for them takes most of the time that opening such a map does)
fn whole_from(parts: &[Solid]) -> f32 {
    let (coarsest, all) = parts.iter().fold((0, 0), |(c, a), p| (c + p.coarsest(), a + p.indices.len()));
    if 4 * coarsest > all {
        return f32::INFINITY;
    }
    let faces = parts.iter().filter_map(|p| p.faces.as_ref()).map(|f| f.smoothed).fold(0.0, f32::max);
    let reach = reach(parts);
    if reach > 0.0 { (1.0 + 1.01 * faces / SMOOTHED / WHOLE_OFF / reach).max(WHOLE_FROM.0) } else { f32::INFINITY }
}

/// How far off the full mesh its whole may be, drawn from no nearer than that (the nearest of it is one reach nearer
/// than its middle)
fn whole_off(parts: &[Solid], from: f32) -> f32 {
    WHOLE_OFF * (from - 1.0) * reach(parts)
}

/// A mesh made of its parts' coarser levels, where they meet one mesh again: all it's drawn by from afar needs no more
/// than that, and its own levels take a fraction of the time that the full mesh's would
fn whole(parts: &[Solid], from: f32) -> Option<Solid> {
    let off = whole_off(parts, from);
    let mut made = Solid::default();
    let mut facets: Option<Facets> = None;
    // (a corner is one with another of its place that looks the same way, as where the mesh was cut)
    let mut seen: Map<[u32; 6], i32> = Map::default();
    for part in parts {
        let level = part.coarser.iter().rev().find(|(own, _)| *own <= off).map_or(&part.indices, |(_, level)| level);
        // (this part's corners' numbers in it; -1: not yet looked for)
        let mut numbers = vec![-1; part.places.len()];
        for &i in level {
            let number = &mut numbers[i as usize];
            if *number < 0 {
                let (place, way) = (part.places[i as usize], part.ways[i as usize]);
                let key = [place.x, place.y, place.z, way.x, way.y, way.z].map(|x| (x + 0.0).to_bits());
                *number = *seen.entry(key).or_insert_with(|| {
                    made.places.push(place);
                    made.ways.push(way);
                    made.places.len() as i32 - 1
                });
                if let Some(faces) = &part.faces {
                    facets.get_or_insert_default().join(*number, &faces.facets, i);
                }
            }
            made.indices.push(*number);
        }
    }
    made.faces = facets.map(|facets| {
        let over = facets.nearest(&made.places, &made.indices);
        Faces { facets, over, smoothed: 0.0, own: false }
    });
    (!made.indices.is_empty()).then_some(made)
}

/// Whether a whole is worth its memory: from afar it draws less than half of what its parts would
fn worth(whole: &Solid, parts: &[Solid]) -> bool {
    2 * whole.coarsest() < parts.iter().map(Solid::coarsest).sum()
}

/// Each with its coarser levels, as Godot's importer makes them (the glTF read at run time has none): the one drawn is
/// chosen by how many pixels its error would be on the screen, so the same at every scale; a far object a few triangles.
/// Each mesh's are made by themselves, on Godot's threads.
fn leveled(mut solids: Vec<Solid>) -> Vec<Solid> {
    let mut pool = WorkerThreadPool::singleton();
    let making: Vec<(Gd<ImporterMesh>, i64)> = solids
        .iter()
        .map(|solid| {
            let mut importer = ImporterMesh::new_gd();
            importer.add_surface(PrimitiveType::TRIANGLES, &arrays(&solid.places, &solid.ways, &solid.indices));
            let made = Callable::from_object_method(&importer, "generate_lods");
            let task = pool.add_task(&made.bind(vslice![LOD_MERGE_ANGLE, 0.0, VarArray::new()]));
            (importer, task)
        })
        .collect();
    let levels: Vec<Vec<(f32, Vec<i32>)>> = making
        .into_iter()
        .map(|(importer, task)| {
            pool.wait_for_task_completion(task);
            (0..importer.get_surface_lod_count(0))
                .map(|k| (importer.get_surface_lod_size(0, k), importer.get_surface_lod_indices(0, k).to_vec()))
                .collect()
        })
        .collect();
    for (solid, mut levels) in solids.iter_mut().zip(levels) {
        if solid.faces.is_some() {
            let full = area(&solid.places, &solid.indices);
            let kept = levels.iter().take_while(|(_, level)| area(&solid.places, level) >= KEPT * full).count();
            levels.truncate(kept);
            levels.iter_mut().for_each(|(off, _)| *off *= CREASED);
            solid.rims.clone_from(&levels);
        }
        solid.coarser = levels;
    }
    solids
}

/// What these triangles' areas are together
fn area(places: &[Vector3], indices: &[i32]) -> f64 {
    let twice = |t: &[i32; 3]| flat::twice_area(t.map(|i| places[i as usize]));
    0.5 * indices.as_chunks::<3>().0.iter().map(twice).sum::<f64>()
}

impl Solid {
    /// A flat-shaded one by its places alone
    fn by_places(&self) -> Solid {
        let (places, ways, indices) = flat::welded(&self.places, &self.indices);
        Solid { places, ways, indices, ..Solid::default() }
    }

    /// How many corners its coarsest level's triangles have
    fn coarsest(&self) -> usize {
        self.coarser.last().map_or(self.indices.len(), |(_, level)| level.len())
    }

    /// The part of it that these triangles over its corners are, with corners of its own
    fn part(&self, triangles: &[i32]) -> Solid {
        let (corners, indices) = parts::own_corners(triangles);
        Solid {
            places: corners.iter().map(|&c| self.places[c]).collect(),
            ways: corners.iter().map(|&c| self.ways[c]).collect(),
            indices,
            apart: self.apart,
            grouped: self.grouped,
            ..Solid::default()
        }
    }

    /// A flat-shaded one's faces drawn as they are until they're too small to be told apart: its coarser levels, which
    /// shade over them, aren't taken before that. Of those that would have been, the coarsest is then the first.
    fn faces_kept(&mut self) {
        let Some(faces) = &self.faces else { return };
        let least = faces.smoothed / SMOOTHED;
        let before = self.coarser.iter().take_while(|(off, _)| *off <= least).count();
        if before > 0 {
            self.coarser.drain(..before - 1);
            self.coarser[0].0 = least;
        }
    }

    /// What's drawn of it: itself, and its outlines, the same again, by a surface of their own if it has triangles
    /// enough and they're to be sent in groups (groups.rs). A flat-shaded one by its faces' corners, its coarser levels
    /// by copies of those, as they're shaded from corner to corner; with outlines of their own it's drawn by its places,
    /// far fewer, and only they go by the way a face looks.
    fn surfaces(&self) -> Vec<Surface> {
        let apart = self.apart && self.indices.len() >= 3 * APART_LEAST;
        let put = |surfaces: [Surface; 2]| match self.grouped {
            true => surfaces.into_iter().zip(0..).map(|(surface, k)| surface.grouped(k)).collect(),
            false => surfaces.to_vec(),
        };
        let itself = Surface {
            places: self.places.clone(),
            ways: self.ways.clone(),
            indices: self.indices.clone(),
            coarser: self.coarser.clone(),
            smooth_from: self.places.len(),
            groups: None,
        };
        let Some(faces) = &self.faces else {
            return if apart && self.grouped { put([itself.clone(), itself]) } else { vec![itself] };
        };
        let (places, ways) = faces.facets.corners(&self.places);
        let near = |(off, level): &(f32, Vec<i32>)| (*off, faces.facets.nearest(&self.places, level));
        let coarser: Vec<(f32, Vec<i32>)> = self.coarser.iter().map(near).collect();
        let by_faces = Surface { places, ways, indices: faces.over.clone(), coarser, smooth_from: 0, groups: None };
        if !faces.own {
            return vec![by_faces];
        }
        let many = by_faces.places.len() as f64 > APART * self.places.len() as f64;
        let sooner = self.rims.iter().zip(&self.coarser).next().is_some_and(|(rim, own)| SOONER * rim.0 < own.0);
        if apart && (self.grouped || many || sooner) {
            let own = Surface { coarser: by_faces.coarser.clone(), ..itself };
            // (the outlines aren't shaded)
            let coarser = self.rims.iter().map(near).collect();
            let outlines = Surface { smooth_from: by_faces.places.len(), coarser, ..by_faces.clone() };
            put([own.with_smooth(&by_faces), outlines])
        } else {
            vec![by_faces.clone().with_smooth(&by_faces)]
        }
    }
}

impl Surface {
    /// Its triangles in groups: the surface `surface` of its mesh
    fn grouped(mut self, surface: u32) -> Surface {
        self.groups = Some(Made::new(&self.places, &self.indices, surface));
        self
    }

    /// Its coarser levels, which are over the corners of another, given corners of their own after its
    fn with_smooth(mut self, of: &Surface) -> Surface {
        self.smooth_from = self.places.len();
        let mut numbers = vec![-1; of.places.len()];
        for i in self.coarser.iter_mut().flat_map(|(_, level)| level) {
            let number = &mut numbers[*i as usize];
            if *number < 0 {
                *number = self.places.len() as i32;
                self.places.push(of.places[*i as usize]);
                self.ways.push(of.ways[*i as usize]);
            }
            *i = *number;
        }
        self
    }
}

fn mesh_of(surfaces: &[Surface]) -> Gd<ArrayMesh> {
    let mut mesh = ArrayMesh::new_gd();
    for surface in surfaces {
        let mut coarser = VarDictionary::new();
        for (off, level) in &surface.coarser {
            coarser.set(*off, &PackedInt32Array::from(level.as_slice()));
        }
        let indices = surface.groups.as_ref().map_or(&surface.indices, |made| &made.indices);
        let mut arrays = arrays(&surface.places, &surface.ways, indices);
        if surface.smooth_from < surface.places.len() {
            // (the material's COLOR, white where a mesh has none)
            let color = |i| if i < surface.smooth_from { Color::WHITE } else { Color::BLACK };
            let colors: PackedColorArray = (0..surface.places.len()).map(color).collect();
            arrays.set(ArrayType::COLOR.ord() as usize, &colors.to_variant());
        }
        mesh.add_surface_from_arrays_ex(PrimitiveType::TRIANGLES, &arrays).lods(&coarser).done();
    }
    let made: Vec<_> = surfaces.iter().filter_map(|s| Some((s.groups.as_ref()?, s.places.len()))).collect();
    if !made.is_empty() {
        groups::keep(&mut mesh, &made);
    }
    mesh
}

fn arrays(places: &[Vector3], ways: &[Vector3], indices: &[i32]) -> VarArray {
    let mut arrays = VarArray::new();
    arrays.resize(ArrayType::MAX.ord() as usize, &Variant::nil());
    arrays.set(ArrayType::VERTEX.ord() as usize, &PackedVector3Array::from(places).to_variant());
    arrays.set(ArrayType::NORMAL.ord() as usize, &PackedVector3Array::from(ways).to_variant());
    arrays.set(ArrayType::INDEX.ord() as usize, &PackedInt32Array::from(indices).to_variant());
    arrays
}
