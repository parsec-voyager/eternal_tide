//! A labeled mesh's faces as its substitution rule sees them ([`Faces`]), worked out from the labels: each face's frame
//! in the tiling's plane, its level 0 tiles there, how much its surface stretches them, and the ball round its corners.
//!
//! A mesh is labeled one of two ways ([`Label`]):
//! - A rhomb mesh (Penrose's): each quad is a rhomb of the rule, its loop (B, A, C, A') counterclockwise from outside,
//!   of a kind (0 thin, 1 thick). Its two halves (A, B, C) and (A', B, C) are its level 0 tiles, in the face's ideal
//!   rhomb: B at 0, A at 1, A' at 144 degrees for a thin one and 72 for a thick one. A half's leg AB is split and its
//!   leg AC turns into the next level's diagonals, so the faces' labels must agree at every edge (the matching rule):
//!   then each level's points on an edge are the same from both faces, and the tiling runs on across it at every depth.
//!   Corners whose ideal angles don't add up to 360 degrees are the surface's special points.
//! - Any rule's: each face is a piece of a tile, a triangle or a parallelogram in the tiling's plane, its corners
//!   labeled with their places there (ring points, in level 0 units) and the face with its tile. The tile is drawn cut
//!   to the face, so a tile split into faces any way is drawn whole, and two tiles' faces meet edge to edge. A Darb-i
//!   Imam decagon or hexagon is rhombs, a bowtie triangles; and any two girih tiles join seamlessly at a fold (each
//!   tile edge is a mirror line of everything drawn across it, at every depth: checked exactly to depth 3).

use dashu::integer::IBig;
use dashu::rational::RBig;
use eternal_return_engine::chart::V3;
use eternal_return_engine::faces::Faces;
use eternal_return_engine::keep::Frames;
use eternal_return_engine::numbers::{Element, Q5};
use eternal_return_engine::rule::{Rule, Tile};
use eternal_return_engine::sub_pieces::Labels;

/// A mesh's labels: a rhomb mesh's faces' kinds, or each face's corners' places in the tiling's plane and its tile
pub enum Label {
    Rhombs(Vec<i64>),
    Pieces { ideal: Vec<Vec<Element>>, tiles: Vec<Tile> },
}

/// How many of a face's points a side its stretch is measured at, and how much is allowed for between them
const STRETCH_GRID: usize = 5;
const STRETCH_SPARE: f64 = 0.1;

/// The points of a face ((u, v)) its stretch is measured at
pub fn stretch_points() -> (Vec<f64>, Vec<f64>) {
    let last = (STRETCH_GRID - 1) as f64;
    (0..STRETCH_GRID * STRETCH_GRID)
        .map(|p| ((p / STRETCH_GRID) as f64 / last, (p % STRETCH_GRID) as f64 / last))
        .unzip()
}

/// A face as labeled: its corners in its frame (the tiling's plane moved and turned so that its corner 0 is at 0 and
/// its first side along 1), its level 0 tiles there, and the frame's turn and corner 0 in the tiling's plane
struct Face {
    polygon: Vec<Element>,
    tiles: Vec<Tile>,
    turn: i64,
    first: Element,
}

/// The faces of a mesh labeled so. `stretch(f)`: the columns of face f's Jacobian at [`stretch_points`]; `corners(f)`:
/// its corners' points on the surface.
pub fn faces(
    rule: &Rule,
    label: &Label,
    stretch: impl Fn(usize) -> Result<(Vec<V3>, Vec<V3>), String>,
    corners: impl Fn(usize) -> Vec<V3>,
) -> Result<(Faces, Option<Labels>), String> {
    let clip = matches!(label, Label::Pieces { .. });
    let labeled: Vec<Face> = match label {
        Label::Rhombs(kinds) => kinds
            .iter()
            .enumerate()
            .map(|(f, &kind)| rhomb(rule, kind).ok_or_else(|| format!("face {f}: no rhomb of kind {kind}")))
            .collect::<Result<_, _>>()?,
        Label::Pieces { ideal, tiles } => ideal
            .iter()
            .zip(tiles)
            .enumerate()
            .map(|(f, (points, tile))| piece(rule, points, tile).map_err(|e| format!("face {f} {e}")))
            .collect::<Result<_, _>>()?,
    };
    let mut frames = Frames {
        clip,
        ev_x: Vec::new(),
        ev_y: Vec::new(),
        q_ev_x: Vec::new(),
        q_ev_y: Vec::new(),
        sigma: Vec::new(),
        sigma_hi: Vec::new(),
        polygon: Vec::new(),
        side_normals: Vec::new(),
        side_lengths: Vec::new(),
    };
    let mut labels = Labels { turn: Vec::new(), first: Vec::new() };
    let (mut tiles, mut middle, mut radius) = (Vec::new(), Vec::new(), Vec::new());
    for (f, face) in labeled.into_iter().enumerate() {
        let second = &face.polygon[face.polygon.len() - 1];
        let (ev_x, ev_y) = rule.ring.xy_float(second);
        if ev_y.is_nan() || ev_y <= 0.0 {
            return Err(format!("face {f} isn't counterclockwise in the tiling's plane"));
        }
        let (least, most) = stretched(stretch(f)?, ev_x, ev_y);
        frames.sigma.push((1.0 - STRETCH_SPARE) * least);
        frames.sigma_hi.push((1.0 + STRETCH_SPARE) * most);
        let ((xp, xq), (yp, yq)) = rule.ring.xy_parts(second);
        let quarter = |x: IBig| RBig::from(x) / RBig::from(4);
        frames.q_ev_x.push(Q5::new(quarter(xp), quarter(xq)));
        frames.q_ev_y.push(Q5::new(quarter(yp), quarter(yq)));
        frames.ev_x.push(ev_x);
        frames.ev_y.push(ev_y);
        if clip {
            let (normals, lengths) = sides(rule, &face.polygon);
            frames.side_normals.push(normals);
            frames.side_lengths.push(lengths);
            frames.polygon.push(face.polygon);
            labels.turn.push(face.turn);
            labels.first.push(face.first);
        }
        tiles.push(face.tiles);
        let points = corners(f);
        let sum = points.iter().fold([0.0; 3], |sum, p| [0, 1, 2].map(|a| sum[a] + p[a]));
        let mid = sum.map(|x| x / points.len() as f64);
        let far = |p: &V3| (0..3).map(|a| (p[a] - mid[a]).powi(2)).sum::<f64>().sqrt();
        radius.push(points.iter().map(far).fold(0.0, f64::max));
        middle.push(mid);
    }
    Ok((Faces { frames, tiles, middle, radius }, clip.then_some(labels)))
}

/// A rhomb of a kind (0 thin, 1 thick): its corners B, A, C and A', and its two halves
fn rhomb(rule: &Rule, kind: i64) -> Option<Face> {
    let ring = &rule.ring;
    // (A' at 144 degrees for a thin one, 72 for a thick one)
    let far = ring.power(match kind {
        0 => 4,
        1 => 2,
        _ => return None,
    });
    let (b, a) = (ring.sub(&far, &far), ring.power(0));
    let c = ring.add(&a, &far);
    let tiles = vec![half(rule, kind as usize, &a, &b, &c)?, half(rule, kind as usize, &far, &b, &c)?];
    Some(Face { polygon: vec![b.clone(), a, c, far], tiles, turn: 0, first: b })
}

/// The half rhomb whose corners A, B, C are apex, b and c: mirrored if they go clockwise. Never with B and C swapped
/// instead: which corner is B matters, since the next cut lands on leg AB.
fn half(rule: &Rule, kind: usize, apex: &Element, b: &Element, c: &Element) -> Option<Tile> {
    let rot = rule.ring.unit_index(&rule.ring.sub(b, apex))? as u8;
    let third = rule.prototile.get(kind)?.get(2)?;
    [false, true]
        .map(|mirror| Tile { kind, rot, mirror, tau: apex.clone() })
        .into_iter()
        .find(|tile| rule.place(tile, third) == *c)
}

/// A piece of a tile, by its corners' places in the tiling's plane and its tile there: both turned so that its first
/// side is along 1, exactly (a turn by a power of zeta)
fn piece(rule: &Rule, points: &[Element], tile: &Tile) -> Result<Face, String> {
    let ring = &rule.ring;
    let first = points.first().ok_or("has no corners")?;
    let turn =
        points.get(1).and_then(|p| ring.unit_index(&ring.sub(p, first))).ok_or("has a first side no tile's edge is")?;
    let turn = i64::from(turn);
    let into = |p: &Element| ring.rot(&ring.sub(p, first), -turn);
    let polygon: Vec<Element> = points.iter().map(into).collect();
    if polygon.len() == 4 && ring.add(&polygon[1], &polygon[3]) != polygon[2] {
        return Err("isn't a parallelogram in the tiling's plane".into());
    }
    let rot = (i64::from(tile.rot) - turn).rem_euclid(i64::from(ring.n)) as u8;
    let tiles = vec![Tile { rot, tau: into(&tile.tau), ..tile.clone() }];
    Ok(Face { polygon, tiles, turn, first: first.clone() })
}

/// A polygon's sides' outward unit normals and lengths (a triangle's last twice)
fn sides(rule: &Rule, polygon: &[Element]) -> ([[f64; 2]; 4], [f64; 4]) {
    let (mut normals, mut lengths) = ([[0.0; 2]; 4], [0.0; 4]);
    let count = polygon.len().min(4);
    for i in 0..4 {
        let i_of = i.min(count - 1);
        let (x, y) = rule.ring.xy_float(&rule.ring.sub(&polygon[(i_of + 1) % count], &polygon[i_of]));
        lengths[i] = x.hypot(y);
        normals[i] = [y / lengths[i], -x / lengths[i]];
    }
    (normals, lengths)
}

/// How far a step in a face's frame moves its point at least and at most, over the points its Jacobian (its columns, a
/// step of u's and of v's) was taken at: the Jacobian's from the frame's own coordinates, (u, v)'s times the inverse of
/// (u, v) -> u + v ev
fn stretched((ju, jv): (Vec<V3>, Vec<V3>), ev_x: f64, ev_y: f64) -> (f64, f64) {
    let (mut least, mut most) = (f64::INFINITY, 0.0f64);
    let dot = |a: &V3, b: &V3| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
    for (du, dv) in ju.iter().zip(&jv) {
        let up = [0, 1, 2].map(|a| (dv[a] - ev_x * du[a]) / ev_y);
        let (a, b, c) = (dot(du, du), dot(du, &up), dot(&up, &up));
        let (mean, gap) = ((a + c) / 2.0, ((a - c) / 2.0).hypot(b));
        least = least.min((mean - gap).max(0.0).sqrt());
        most = most.max((mean + gap).sqrt());
    }
    (least, most)
}
