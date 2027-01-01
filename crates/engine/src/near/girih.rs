//! A girih mesh's corners and edges ([`Girih`]: any rule whose tiles are cut to their faces): corners one by their
//! ring point in their group's frame. Out of near.rs (the code review's split of 16 December 2026), moved as it was.

use super::*;

/// A girih mesh's corners and edges: each tile's corners and sides, the tiles cut to their faces. A tile is listed by
/// every face it reaches into, each in its own frame, so a corner has copies: they're one corner by their ring point
/// in their group's frame, placed from the copy whose face holds it, and a corner past its group's edge is the next
/// group's, through the gluing (its own tiles have it too, if they're kept). A corner on a gluing is the lowest
/// group's.
pub(super) fn pieces_near(
    rule: &Rule,
    frames: &Frames,
    mesh: &Girih,
    level: &Level,
    ctx: &Ctx,
    params: &BTreeMap<i64, Placed>,
    rows: &[usize],
) -> Result<Near, Stop> {
    let tiles = level.tiles;
    let ring = &rule.ring;
    let n = ring.n as i64;
    let width = mesh.width;
    let pose = |t: usize| (tiles.kind[t] as usize * n as usize + tiles.rot[t] as usize) * 2 + tiles.mirror[t] as usize;
    let count_of = |t: usize| mesh.count.get(tiles.kind[t] as usize).copied().unwrap_or(0);
    let mut fu = Vec::with_capacity(width * rows.len());
    let mut rel = Vec::with_capacity(width * rows.len());
    let mut real = Vec::with_capacity(width * rows.len());
    for &t in rows {
        let corners = mesh
            .corners
            .get(pose(t))
            .filter(|c| c.len() == width)
            .ok_or_else(|| Stop::Bad("a tile the mesh's table hasn't".into()))?;
        for (i, corner) in corners.iter().enumerate() {
            fu.push(tiles.face[t]);
            rel.push([0, 1, 2, 3].map(|j| tiles.coef[4 * t + j].wrapping_add(corner[j])));
            real.push(i < count_of(t));
        }
    }
    let copies = Copies::new(rule, level, ctx, params, fu, rel)?;
    let total = copies.face.len();
    // How far each copy is past each of its face's sides (level units; a triangle's third side twice)
    let grow = rule.power(level.d);
    if grow.shift != 0 {
        return Err(Stop::Bad(format!("level {} has no whole power of the loop factor", level.d)));
    }
    let level_faces: Vec<i64> = {
        let mut found = copies.face.clone();
        found.sort_unstable();
        found.dedup();
        found
    };
    let mut offsets: BTreeMap<i64, [f64; 4]> = BTreeMap::new();
    // Each copy in its group's frame, from a point of that frame near the drone (the first face's root): level d's
    // point Z of face f's frame is zeta^turn Z + labels[0] LAMBDA^d there
    let mut frame_of: BTreeMap<i64, Element> = BTreeMap::new();
    let mut shifts: BTreeMap<i64, [i64; 4]> = BTreeMap::new();
    for &f in &level_faces {
        let fi = f as usize;
        if fi >= mesh.group.len() || fi >= frames.side_normals.len() {
            return Err(Stop::Bad(format!("face {f} of the mesh's {}", mesh.group.len())));
        }
        let root = &level.roots.get(&f).ok_or_else(|| Stop::Bad(format!("no root for face {f}")))?.tau;
        offsets.insert(f, sides_from(rule, frames, f, root, &grow.c)?);
        let z = ring.add(&ring.rot(root, mesh.turn[fi]), &ring.mul(&mesh.label[fi], &grow.c));
        let frame = frame_of.entry(mesh.group[fi]).or_insert_with(|| z.clone());
        let shift = ring.sub(&z, frame);
        if !shift.iter().all(fits) {
            return Err(Stop::Bad(format!(
                "parts_substitution: face {f}'s root is too far from its group's ({})",
                level.d
            )));
        }
        shifts.insert(f, shift.map(|c| small(&c)));
    }
    let mut past = Vec::with_capacity(total);
    let mut outside = Vec::with_capacity(total);
    for c in 0..total {
        let (normals, offset) = (&frames.side_normals[copies.face[c] as usize], offsets[&copies.face[c]]);
        let each =
            [0, 1, 2, 3].map(|s| normals[s][0] * copies.ideal[c][0] + normals[s][1] * copies.ideal[c][1] - offset[s]);
        outside.push(
            each.iter()
                .fold(f64::NEG_INFINITY, |most, &p| if p.is_nan() || most.is_nan() { f64::NAN } else { most.max(p) }),
        );
        past.push(each);
    }
    let tables: Vec<[[i64; 4]; 4]> = (0..n).map(|a| turn_table(rule, a)).collect();
    let keys: Vec<[i64; 4]> = (0..total)
        .map(|c| {
            let f = copies.face[c];
            let (z, shift) =
                (turned(&copies.rel[c], &tables[mesh.turn[f as usize].rem_euclid(n) as usize]), shifts[&f]);
            [0, 1, 2, 3].map(|l| z[l].wrapping_add(shift[l]))
        })
        .collect();
    let group = |c: usize| mesh.group[copies.face[c] as usize];
    let real_copies: Vec<usize> = (0..total).filter(|&c| real[c]).collect();
    let corner_keys: Vec<(i64, [i64; 4])> = real_copies.iter().map(|&c| (group(c), keys[c])).collect();
    let (number, first) = match packed_corners(&corner_keys) {
        Some(packed) => distinct(&packed),
        None => distinct(&corner_keys),
    };
    let mut count = first.len();
    let mut corner_of = vec![-1i64; total];
    let mut of_corner: Vec<Vec<usize>> = vec![Vec::new(); count];
    for (i, &c) in real_copies.iter().enumerate() {
        corner_of[c] = number[i] as i64;
        of_corner[number[i]].push(c);
    }
    // Each corner's best copy: the one most inside its face
    let best: Vec<usize> = of_corner
        .iter()
        .map(|list| *list.iter().min_by(|&&a, &&b| float_order(outside[a], outside[b]).then(a.cmp(&b))).unwrap())
        .collect();
    let mut target: Vec<usize> = (0..count).collect();
    let mut keep = vec![true; count];
    let beyond: Vec<bool> = best.iter().map(|&c| outside[c] > ON_SIDE).collect();
    if mesh.crossing.is_empty() {
        for i in 0..count {
            keep[i] = !beyond[i];
        }
    } else {
        // Corners past a gluing, or on one to a lower group, are the other group's (if it has them here): through the
        // gluing of a side any copy of theirs is on, or past (the nearest past first)
        let by_key: Map<(i64, [i64; 4]), usize> =
            best.iter().enumerate().map(|(i, &c)| ((group(c), keys[c]), i)).collect();
        for i in 0..count {
            let on_side = outside[best[i]].abs() <= ON_SIDE;
            let glued = of_corner[i].iter().any(|&c| mesh.glued[copies.face[c] as usize]);
            if beyond[i] && !glued {
                keep[i] = false;
            }
            if !((beyond[i] || on_side) && glued) {
                continue;
            }
            let own = group(best[i]);
            let mut candidates = Vec::new();
            for &c in &of_corner[i] {
                let f = copies.face[c];
                for s in 0..mesh.sides[f as usize].min(4) {
                    if let Some(found) = mesh.crossing.get(&(f, s)) {
                        let p = past[c][s];
                        if if beyond[i] { p > -ON_SIDE } else { p.abs() <= ON_SIDE } {
                            candidates.push((p, found));
                        }
                    }
                }
            }
            candidates.sort_by(|a, b| float_order(a.0, b.0));
            let mut moved = false;
            for (_p, (g, k, glue)) in candidates {
                let other_group = mesh.group[*g as usize];
                let Some(frame) = frame_of.get(&other_group) else { continue };
                if !beyond[i] && other_group > own {
                    continue;
                }
                // zeta^k (key + frame) + glue LAMBDA^d - the other frame
                let constant = ring.sub(&ring.add(&ring.rot(&frame_of[&own], *k), &ring.mul(glue, &grow.c)), frame);
                let other = ring.add(&ring.rot(&element_of(&keys[best[i]]), *k), &constant);
                if !other.iter().all(|c| i64::try_from(c).is_ok()) {
                    continue;
                }
                if let Some(&j) = by_key.get(&(other_group, other.map(|c| small(&c))))
                    && !beyond[j]
                {
                    target[i] = j;
                    moved = true;
                    break;
                }
            }
            if beyond[i] && !moved {
                keep[i] = false;
            }
        }
    }
    // Merged and dropped corners renumbered (a corner where three groups meet may be merged twice over)
    let mut last = target.clone();
    while (0..count).any(|i| last[last[i]] != last[i]) {
        last = (0..count).map(|i| last[last[i]]).collect();
    }
    let alive: Vec<bool> = (0..count).map(|i| keep[i] && last[i] == i).collect();
    let mut numbers = vec![-1i64; count];
    let mut kept = 0i64;
    for i in 0..count {
        if alive[i] {
            numbers[i] = kept;
            kept += 1;
        }
    }
    let vertex_of: Vec<i64> = (0..total)
        .map(|c| {
            if corner_of[c] >= 0 && alive[last[corner_of[c] as usize]] {
                numbers[last[corner_of[c] as usize]]
            } else {
                -1
            }
        })
        .collect();
    count = kept as usize;
    // Places from each corner's best copy over all its copies; homes: the lowest face holding it
    let mut first_copy: Vec<Option<usize>> = vec![None; count];
    let mut home = vec![i64::MAX; count];
    let holds: Vec<bool> = (0..total).map(|c| vertex_of[c] >= 0 && outside[c] <= ON_SIDE).collect();
    for c in 0..total {
        if vertex_of[c] < 0 {
            continue;
        }
        let v = vertex_of[c] as usize;
        // (how far outside in whole ON_SIDEs: a corner on a side two faces share is on it from both, to within
        // rounding of 0, which mustn't pick the copy it's placed from: the first of them)
        let steps = |c: usize| (outside[c] / ON_SIDE).round();
        if first_copy[v].is_none_or(|b| float_order(steps(c), steps(b)) == Ordering::Less) {
            first_copy[v] = Some(c);
        }
        if holds[c] {
            home[v] = home[v].min(copies.face[c]);
        }
    }
    let first_copy: Vec<usize> = first_copy.into_iter().map(|c| c.expect("a corner kept has a copy")).collect();
    let copy_face: Vec<i64> = first_copy.iter().map(|&c| copies.face[c]).collect();
    let mut out = Near {
        places: first_copy.iter().map(|&c| copies.place[c]).collect(),
        normals: Vec::new(),
        slopes: Vec::new(),
        copy_rel: first_copy.iter().map(|&c| copies.rel[c]).collect(),
        home: (0..count).map(|v| if home[v] == i64::MAX { copy_face[v] } else { home[v] }).collect(),
        copy_face,
        edges: Vec::new(),
        neighbors: Vec::new(),
        width: 1,
        placed: Vec::new(),
        cells: Vec::new(),
        within: f64::INFINITY,
    };
    // Edges: each tile's sides, corner i to i + 1, their directions in their group's frame
    let mut legs = Vec::new();
    let mut directions = Vec::new();
    let mut leg_faces = Vec::new();
    let mut ends = Vec::new();
    for (i, &t) in rows.iter().enumerate() {
        let (sides, own) = (count_of(t), &mesh.directions[pose(t)]);
        for corner in 0..sides {
            let end = [i * width + corner, i * width + (corner + 1) % sides];
            let leg = end.map(|c| vertex_of[c]);
            if leg[0] >= 0 && leg[1] >= 0 && own[corner] >= 0 {
                legs.push(leg);
                directions.push((own[corner] + mesh.turn[tiles.face[t] as usize]).rem_euclid(n));
                leg_faces.push(tiles.face[t]);
                ends.push(end);
            }
        }
    }
    let held: Vec<i64> = (0..total).map(|c| if holds[c] { vertex_of[c] } else { -1 }).collect();
    out.cells = cells_round(&copies, &legs, &ends, &leg_faces, count);
    finish(&mut out, n, &held, &copies, &legs, &directions, &leg_faces, Some(&mesh.group));
    Ok(out)
}
