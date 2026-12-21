//! A level's tiles near the drone, as arrays: for each tile its face, kind, turn, mirror and place (`coef`: its ring
//! coefficients from its face's root, small whole numbers, four a tile). The roots are the big exact numbers, one
//! a face; the tiles are whole-number arithmetic on these arrays.

use crate::hash::Set;
use crate::rule::Rule;

/// A level's tiles (see the module's notes). Every array has a row a tile; `coef` four numbers a row.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Tiles {
    pub face: Vec<i64>,
    pub kind: Vec<i8>,
    pub rot: Vec<i8>,
    pub mirror: Vec<bool>,
    pub coef: Vec<i64>,
}

/// Tiles whose arrays don't fit each other, or name a kind or turn the rule doesn't have.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BadTiles(pub String);

impl Tiles {
    pub fn len(&self) -> usize {
        self.face.len()
    }

    pub fn is_empty(&self) -> bool {
        self.face.is_empty()
    }

    pub fn validate(&self, rule: &Rule) -> Result<(), BadTiles> {
        let n = self.face.len();
        if self.kind.len() != n || self.rot.len() != n || self.mirror.len() != n || self.coef.len() != 4 * n {
            return Err(BadTiles(format!(
                "{n} faces, {} kinds, {} turns, {} mirrors, {} coefficients",
                self.kind.len(),
                self.rot.len(),
                self.mirror.len(),
                self.coef.len()
            )));
        }
        if let Some(bad) = self.kind.iter().find(|&&k| k < 0 || k as usize >= rule.kinds) {
            return Err(BadTiles(format!("kind {bad} of {}", rule.kinds)));
        }
        if let Some(bad) = self.rot.iter().find(|&&r| r < 0 || r as usize >= rule.n) {
            return Err(BadTiles(format!("turn {bad} of {}", rule.n)));
        }
        Ok(())
    }

    pub fn push(&mut self, face: i64, kind: i8, rot: i8, mirror: bool, coef: [i64; 4]) {
        self.face.push(face);
        self.kind.push(kind);
        self.rot.push(rot);
        self.mirror.push(mirror);
        self.coef.extend_from_slice(&coef);
    }

    /// The tiles `rows`, in that order
    pub fn rows(&self, rows: &[usize]) -> Tiles {
        Tiles {
            face: rows.iter().map(|&r| self.face[r]).collect(),
            kind: rows.iter().map(|&r| self.kind[r]).collect(),
            rot: rows.iter().map(|&r| self.rot[r]).collect(),
            mirror: rows.iter().map(|&r| self.mirror[r]).collect(),
            coef: rows.iter().flat_map(|&r| self.coef[4 * r..4 * r + 4].iter().copied()).collect(),
        }
    }

    /// `other`'s tiles after these
    pub fn append(&mut self, mut other: Tiles) {
        self.face.append(&mut other.face);
        self.kind.append(&mut other.kind);
        self.rot.append(&mut other.rot);
        self.mirror.append(&mut other.mirror);
        self.coef.append(&mut other.coef);
    }
}

/// A child as [`children_listed`] lists it: its face, kind, turn, mirroring and place (its ring coefficients from its
/// face's root)
pub type Child = (i64, i8, i8, bool, [i64; 4]);

/// The next level's tiles: every tile's children, each once. A child's place is LAMBDA times its parent's plus its
/// own in the parent (the next level's roots are LAMBDA times this one's: the same points).
///
/// In order of the parents' kinds, then the kind's slots, then the parents as they come. A rule whose children
/// straddle their parents' edges lists some under two parents, with the same face, kind, turn and place: the first
/// of each is kept.
pub fn children(rule: &Rule, parent: &Tiles) -> Result<Tiles, BadTiles> {
    children_listed(rule, parent).map(|(tiles, _)| tiles)
}

/// [`children`], and the parent row each child is listed under (a straddling child under the first of its parents)
pub fn children_listed(rule: &Rule, parent: &Tiles) -> Result<(Tiles, Vec<u32>), BadTiles> {
    let all: Vec<usize> = (0..parent.len()).collect();
    let (mut out, mut listed) = (Tiles::default(), Vec::new());
    let mut seen: Set<Child> = Set::default();
    each_child(rule, parent, &all, |t, _, child| {
        if rule.straddle && !seen.insert(child) {
            return;
        }
        let (face, kind, rot, mirror, place) = child;
        out.push(face, kind, rot, mirror, place);
        listed.push(t as u32);
    })?;
    Ok((out, listed))
}

/// Each child of the parent tiles `rows` (in their order: ascending, for [`children_listed`]'s), as `each(row, slot,
/// child)`: in order of the parents' kinds, then the kind's slots, then the parents as they come. A straddling child
/// comes under each of its parents.
pub fn each_child(
    rule: &Rule,
    parent: &Tiles,
    rows: &[usize],
    mut each: impl FnMut(usize, usize, Child),
) -> Result<(), BadTiles> {
    parent.validate(rule)?;
    let n = parent.len();
    if let Some(bad) = rows.iter().find(|&&t| t >= n) {
        return Err(BadTiles(format!("tile {bad} of {n}")));
    }
    // LAMBDA times each parent's place: coef @ lambda_matrix^T
    let grown: Vec<[i64; 4]> = rows
        .iter()
        .map(|&t| {
            let c = &parent.coef[4 * t..4 * t + 4];
            std::array::from_fn(|i| {
                let m = &rule.lambda_matrix[i];
                (0..4).fold(0i64, |sum, j| sum.wrapping_add(c[j].wrapping_mul(m[j])))
            })
        })
        .collect();
    for kind in 0..rule.kinds {
        let of_kind: Vec<usize> = (0..rows.len()).filter(|&i| parent.kind[rows[i]] as usize == kind).collect();
        if of_kind.is_empty() {
            continue;
        }
        for slot in 0..rule.child_kind[kind].len() {
            let child_kind = rule.child_kind[kind][slot] as i8;
            for &i in &of_kind {
                let t = rows[i];
                let pose = &rule.poses[kind][slot][parent.rot[t] as usize][parent.mirror[t] as usize];
                let place = [0, 1, 2, 3].map(|k| grown[i][k].wrapping_add(pose.place[k]));
                each(t, slot, (parent.face[t], child_kind, pose.rot as i8, pose.mirror, place));
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_thick_half_has_three_children_and_a_thin_one_two() {
        let rule = Rule::penrose();
        let parent = Tiles {
            face: vec![7, 7],
            kind: vec![0, 1],
            rot: vec![0, 3],
            mirror: vec![false, true],
            coef: vec![0, 0, 0, 0, 2, -1, 0, 1],
        };
        let level = children(&rule, &parent).unwrap();
        assert_eq!(level.len(), 5);
        assert_eq!(level.face, vec![7; 5]);
        // The thin one's children come first (kinds in order), each child where the rule's own exact function puts it
        let tile = |t: usize| crate::rule::Tile {
            kind: parent.kind[t] as usize,
            rot: parent.rot[t] as u8,
            mirror: parent.mirror[t],
            tau: [0, 1, 2, 3].map(|i| dashu::integer::IBig::from(parent.coef[4 * t + i])),
        };
        let mut wanted = Vec::new();
        for t in 0..2 {
            for (_slot, child) in rule.children_near(&tile(t), 1e9, [0.0, 0.0]) {
                wanted.push(child);
            }
        }
        for (row, child) in wanted.iter().enumerate() {
            assert_eq!(level.kind[row] as usize, child.kind);
            assert_eq!(level.rot[row] as u8, child.rot);
            assert_eq!(level.mirror[row], child.mirror);
            for i in 0..4 {
                assert_eq!(dashu::integer::IBig::from(level.coef[4 * row + i]), child.tau[i]);
            }
        }
    }

    #[test]
    fn a_straddling_rules_children_come_once() {
        let rule = Rule::darb_imam();
        // Two decagons side by side share children across their edge
        let one = Tiles { face: vec![0], kind: vec![0], rot: vec![0], mirror: vec![false], coef: vec![0, 0, 0, 0] };
        let alone = children(&rule, &one).unwrap();
        let twice =
            Tiles { face: vec![0, 0], kind: vec![0, 0], rot: vec![0, 0], mirror: vec![false, false], coef: vec![0; 8] };
        assert_eq!(children(&rule, &twice).unwrap(), alone);
    }

    #[test]
    fn bad_tiles_are_refused() {
        let rule = Rule::penrose();
        let bad = Tiles { face: vec![0], kind: vec![5], rot: vec![0], mirror: vec![false], coef: vec![0; 4] };
        assert!(children(&rule, &bad).is_err());
        let short = Tiles { face: vec![0], kind: vec![0], rot: vec![0], mirror: vec![false], coef: vec![0; 3] };
        assert!(children(&rule, &short).is_err());
    }
}
