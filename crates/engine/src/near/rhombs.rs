//! A rhomb mesh's corners and edges ([`Rhombs`]: Penrose's): a corner on a face's side told by whole-number work on
//! the ideal rhomb's sides, one corner whichever face it came from. Out of near.rs (the code review's split of 16
//! December 2026), moved as it was.

use super::*;

/// A face's sides at a level, for corners given from its root: for each side (corner s to s + 1, the loop being B,
/// A, C, A'), a corner `root + rel` is on it when `Im(zeta^a rel)` is the target (a: 0 or -k2); and how far along
/// such a corner is: `2 t = sign 2 Re(zeta^a rel) + base`.
struct FaceSides {
    bases: [(IBig, IBig); 4],
    /// The targets, and the bases again, in int64 (where they fit: valid, quick)
    targets_small: [[i64; 2]; 4],
    bases_small: [[i64; 2]; 4],
    /// Which sides' targets, and bases too, fit int64
    valid: [bool; 4],
    quick: [bool; 4],
}

const SIGNS: [i64; 4] = [1, 1, -1, -1];

fn face_sides(
    rule: &Rule,
    k2: i64,
    root: &Element,
    length: &Element,
    length2: &(IBig, IBig),
    quick: bool,
) -> FaceSides {
    let ring = &rule.ring;
    let zero: Element = [IBig::ZERO, IBig::ZERO, IBig::ZERO, IBig::ZERO];
    let turns = [0, -k2, 0, -k2];
    let constants = [zero.clone(), ring.rot(length, -k2), ring.rot(length, k2), zero];
    let targets = [0, 1, 2, 3].map(|s| {
        let (kp, kq) = ring_im(&constants[s]);
        let (rp, rq) = ring_im(&ring.rot(root, turns[s]));
        (kp - rp, kq - rq)
    });
    let r0 = ring_re2(root);
    let rk = ring_re2(&ring.rot(root, -k2));
    let far2 = ring_re2(&ring.add(length, &ring.rot(length, k2)));
    // Side 1 starts at A = L, which turned by zeta^-k2 is L zeta^-k2 (a side's start is where 2 t is 0)
    let a2 = ring_re2(&ring.rot(length, -k2));
    let bases = [
        r0.clone(),
        (&rk.0 - &a2.0, &rk.1 - &a2.1),
        (&far2.0 - &r0.0, &far2.1 - &r0.1),
        (&length2.0 - &rk.0, &length2.1 - &rk.1),
    ];
    let valid = [0, 1, 2, 3].map(|s| fits(&targets[s].0) && fits(&targets[s].1));
    let long = quick && fits(&length2.0) && fits(&length2.1);
    let quick = [0, 1, 2, 3].map(|s| valid[s] && long && fits(&bases[s].0) && fits(&bases[s].1));
    let targets_small = [0, 1, 2, 3].map(|s| [small(&targets[s].0), small(&targets[s].1)]);
    let bases_small = [0, 1, 2, 3].map(|s| [small(&bases[s].0), small(&bases[s].1)]);
    FaceSides { bases, targets_small, bases_small, valid, quick }
}

/// A rhomb mesh's corners and edges: each half's corners A, B, C and its legs AB and AC, the rhombs' edges (its base
/// BC is the rhomb's inside).
pub(super) fn rhombs_near(
    rule: &Rule,
    mesh: &Rhombs,
    level: &Level,
    ctx: &Ctx,
    params: &BTreeMap<i64, Placed>,
    rows: &[usize],
) -> Result<Near, Stop> {
    let tiles = level.tiles;
    let n = rule.ring.n as i64;
    let pose = |t: usize| (tiles.kind[t] as usize * n as usize + tiles.rot[t] as usize) * 2 + tiles.mirror[t] as usize;
    let coef = |t: usize| [tiles.coef[4 * t], tiles.coef[4 * t + 1], tiles.coef[4 * t + 2], tiles.coef[4 * t + 3]];
    let mut fu = Vec::with_capacity(3 * rows.len());
    let mut rel = Vec::with_capacity(3 * rows.len());
    for &t in rows {
        let (own, corners) =
            (coef(t), mesh.corners.get(pose(t)).ok_or_else(|| Stop::Bad("a tile the mesh's table hasn't".into()))?);
        for corner in corners {
            fu.push(tiles.face[t]);
            rel.push([0, 1, 2, 3].map(|j| own[j].wrapping_add(corner[j])));
        }
    }
    let copies = Copies::new(rule, level, ctx, params, fu, rel)?;
    let total = copies.face.len();
    // Which corners are on a face's side, exactly: Im(zeta^a rel) at the side's target
    let length = rule.power(level.d);
    if length.shift != 0 {
        return Err(Stop::Bad(format!("level {} has no whole power of the loop factor", level.d)));
    }
    let length2 = ring_re2(&length.c);
    let long = [small(&length2.0), small(&length2.1)];
    let mut sides: BTreeMap<i64, FaceSides> = BTreeMap::new();
    for &f in &copies.face {
        if let std::collections::btree_map::Entry::Vacant(e) = sides.entry(f) {
            let k2 = *mesh
                .k2
                .get(f as usize)
                .ok_or_else(|| Stop::Bad(format!("face {f} of the mesh's {}", mesh.k2.len())))?;
            let root = &level.roots.get(&f).ok_or_else(|| Stop::Bad(format!("no root for face {f}")))?.tau;
            e.insert(face_sides(rule, k2, root, &length.c, &length2, mesh.quick));
        }
    }
    let tables: BTreeMap<i64, [[i64; 4]; 4]> = [2i64, 4].iter().map(|&k2| (k2, turn_table(rule, -k2))).collect();
    let about = |c: usize, s: usize| -> [i64; 4] {
        // The copy's ring point turned as side s wants it
        if s.is_multiple_of(2) {
            copies.rel[c]
        } else {
            turned(&copies.rel[c], &tables[&mesh.k2[copies.face[c] as usize]])
        }
    };
    let mut side_of = vec![-1i64; total];
    for c in 0..total {
        let face = &sides[&copies.face[c]];
        let both = [about(c, 0), about(c, 1)];
        for s in 0..4 {
            let z = both[s % 2];
            if face.valid[s] && [z[1], z[2].wrapping_add(z[3])] == face.targets_small[s] {
                side_of[c] = s as i64;
                break;
            }
        }
    }
    // Corners inside their faces, by their face and ring coefficients; the ones on sides by their keys
    let inside: Vec<usize> = (0..total).filter(|&c| side_of[c] < 0).collect();
    let inside_keys: Vec<(i64, [i64; 4])> = inside.iter().map(|&c| (copies.face[c], copies.rel[c])).collect();
    let (number, first) = distinct(&inside_keys);
    let mut vertex_of = vec![-1i64; total];
    for (i, &c) in inside.iter().enumerate() {
        vertex_of[c] = number[i] as i64;
    }
    let mut first_copy: Vec<usize> = first.iter().map(|&i| inside[i]).collect();
    let mut homes: Vec<i64> = first_copy.iter().map(|&c| copies.face[c]).collect();
    let boundary: Vec<usize> = (0..total).filter(|&c| side_of[c] >= 0).collect();
    if !boundary.is_empty() {
        let home_of = |code: i64, id: i64| -> Result<i64, Stop> {
            let table = if code == EDGE { &mesh.edge_home } else { &mesh.vertex_home };
            table.get(id as usize).copied().ok_or_else(|| Stop::Bad(format!("no mesh edge or vertex {id}")))
        };
        // Along their sides in int64, where the numbers fit: 2 t = sign 2 Re(zeta^a rel) + base, from the side's
        // start, then from its mesh edge's smaller vertex
        let mut by_key: Map<(i64, i64, IBig, IBig), i64> = Map::default();
        let quick: Vec<usize> =
            boundary.iter().copied().filter(|&c| sides[&copies.face[c]].quick[side_of[c] as usize]).collect();
        let mut codes = Vec::with_capacity(quick.len());
        for &c in &quick {
            let (f, s) = (copies.face[c] as usize, side_of[c] as usize);
            let face = &sides[&copies.face[c]];
            let z = about(c, s);
            let re2 = [
                2i64.wrapping_mul(z[0]).wrapping_sub(z[2]).wrapping_add(z[3]),
                z[1].wrapping_add(z[2]).wrapping_sub(z[3]),
            ];
            let base = face.bases_small[s];
            let mut t = [
                SIGNS[s].wrapping_mul(re2[0]).wrapping_add(base[0]),
                SIGNS[s].wrapping_mul(re2[1]).wrapping_add(base[1]),
            ];
            let (e, forward) = (mesh.side_edge[f][s], mesh.side_forward[f][s]);
            if !forward {
                t = [long[0].wrapping_sub(t[0]), long[1].wrapping_sub(t[1])];
            }
            let ends = mesh.edges.get(e as usize).ok_or_else(|| Stop::Bad(format!("no mesh edge {e}")))?;
            codes.push(if t == [0, 0] {
                [VERTEX, ends[0], 0, 0]
            } else if t == long {
                [VERTEX, ends[1], 0, 0]
            } else {
                [EDGE, e, t[0], t[1]]
            });
        }
        let (number, first) = distinct(&codes);
        let base = first_copy.len() as i64;
        for &i in &first {
            let code = codes[i];
            by_key.insert((code[0], code[1], IBig::from(code[2]), IBig::from(code[3])), first_copy.len() as i64);
            first_copy.push(quick[i]);
            homes.push(home_of(code[0], code[1])?);
        }
        for (i, &c) in quick.iter().enumerate() {
            vertex_of[c] = base + number[i] as i64;
        }
        // The rest one at a time, in whole numbers of any size (a deep level's, near a mesh edge)
        for &c in &boundary {
            let (f, s) = (copies.face[c] as usize, side_of[c] as usize);
            let face = &sides[&copies.face[c]];
            if face.quick[s] {
                continue;
            }
            let turn = if s % 2 == 0 { 0 } else { -mesh.k2[f] };
            let (p, q) = ring_re2(&rule.ring.rot(&element_of(&copies.rel[c]), turn));
            let mut t = (IBig::from(SIGNS[s]) * p + &face.bases[s].0, IBig::from(SIGNS[s]) * q + &face.bases[s].1);
            let (e, forward) = (mesh.side_edge[f][s], mesh.side_forward[f][s]);
            if !forward {
                t = (&length2.0 - t.0, &length2.1 - t.1);
            }
            let ends = mesh.edges.get(e as usize).ok_or_else(|| Stop::Bad(format!("no mesh edge {e}")))?;
            let key = if t.0 == IBig::ZERO && t.1 == IBig::ZERO {
                (VERTEX, ends[0], IBig::ZERO, IBig::ZERO)
            } else if t == length2 {
                (VERTEX, ends[1], IBig::ZERO, IBig::ZERO)
            } else {
                (EDGE, e, t.0, t.1)
            };
            let row = match by_key.get(&key) {
                Some(&row) => row,
                None => {
                    let row = first_copy.len() as i64;
                    first_copy.push(c);
                    homes.push(home_of(key.0, key.1)?);
                    by_key.insert(key, row);
                    row
                }
            };
            vertex_of[c] = row;
        }
    }
    let mut out = Near {
        places: first_copy.iter().map(|&c| copies.place[c]).collect(),
        normals: Vec::new(),
        slopes: Vec::new(),
        copy_face: first_copy.iter().map(|&c| copies.face[c]).collect(),
        copy_rel: first_copy.iter().map(|&c| copies.rel[c]).collect(),
        home: homes,
        edges: Vec::new(),
        neighbors: Vec::new(),
        width: 1,
        placed: Vec::new(),
        cells: Vec::new(),
        within: f64::INFINITY,
    };
    // Edges: each half's legs AB and AC, with their directions in their tiles' faces
    let count = rows.len();
    let mut legs = Vec::with_capacity(2 * count);
    let mut directions = Vec::with_capacity(2 * count);
    let mut leg_faces = Vec::with_capacity(2 * count);
    let mut ends = Vec::with_capacity(2 * count);
    for leg in 0..2 {
        for (i, &t) in rows.iter().enumerate() {
            let end = [3 * i, 3 * i + 1 + leg];
            legs.push(end.map(|c| vertex_of[c]));
            ends.push(end);
            directions.push(mesh.legs[pose(t)][leg]);
            leg_faces.push(tiles.face[t]);
        }
    }
    out.cells = cells_round(&copies, &legs, &ends, &leg_faces, first_copy.len());
    finish(&mut out, n, &vertex_of, &copies, &legs, &directions, &leg_faces, None);
    Ok(out)
}
