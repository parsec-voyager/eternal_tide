//! Objects that lie exactly on another that looks like them, triangle on triangle: copies left where they were made. One
//! scene has an object of 49,152 triangles 29 times, and with it drawn once it looks as it did.

use eternal_return_engine::chart::V3;
use eternal_return_engine::closest::Triangles;
use std::collections::BTreeSet;

/// How far apart, in an object's size, a corner of it and its copy's may be
const OFF: f64 = 1e-6;

/// An object: its triangles among the scene's (from which on, and how many), its size and place, and how it looks
pub(super) struct Object<L> {
    pub start: usize,
    pub count: usize,
    pub size: f64,
    pub at: V3,
    pub look: L,
}

/// Those of these objects that lie on one before them
pub(super) fn doubles<L: PartialEq>(triangles: &Triangles, objects: &[Object<L>]) -> BTreeSet<usize> {
    // Each one's first corner, and how far that is along a way that no rows of objects are square to: those a copy may
    // be of come right before it then, and of a scene of thousands not every two are held against each other
    let mut order: Vec<(f64, V3, usize)> = (objects.iter().enumerate().filter(|(_, o)| o.count > 0))
        .map(|(i, o)| {
            let first = triangles.triangle(o.start)[0];
            (0.5257 * first[0] + 0.3114 * first[1] + 0.7917 * first[2], first, i)
        })
        .collect();
    let count = |i: usize| objects[i].count;
    order.sort_unstable_by(|a, b| count(a.2).cmp(&count(b.2)).then(a.0.total_cmp(&b.0)).then(a.2.cmp(&b.2)));
    let near = |a: V3, b: V3, off: f64| (0..3).all(|k| (a[k] - b[k]).abs() <= off);
    let alike = |a: &Object<L>, b: &Object<L>, off: f64| {
        (b.size - a.size).abs() <= off
            && near(a.at, b.at, off)
            && a.look == b.look
            && (0..a.count).all(|t| {
                let (p, q) = (triangles.triangle(a.start + t), triangles.triangle(b.start + t));
                (0..3).all(|k| near(p[k], q[k], off))
            })
    };
    let mut found = BTreeSet::new();
    for (n, &(along, first, b)) in order.iter().enumerate() {
        let off = OFF * objects[b].size;
        let before =
            order[..n].iter().rev().take_while(|(own, _, a)| count(*a) == count(b) && along - own <= 2.0 * off);
        for &(_, own, a) in before {
            if near(own, first, off) && !found.contains(&a) && alike(&objects[a], &objects[b], off) {
                found.insert(a.max(b));
                if a < b {
                    break;
                }
            }
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Objects of two triangles each: a place, a size and a look
    fn of(wanted: &[(V3, f64, u8)]) -> BTreeSet<usize> {
        let corners = |at: V3, size: f64| {
            let to = |x: f64, y: f64| [at[0] + size * x, at[1] + size * y, at[2]];
            [[to(0.0, 0.0), to(1.0, 0.0), to(1.0, 1.0)], [to(0.0, 0.0), to(1.0, 1.0), to(0.0, 1.0)]]
        };
        let triangles = Triangles::new(wanted.iter().flat_map(|&(at, size, _)| corners(at, size)).collect());
        let objects = wanted.iter().enumerate();
        let objects = objects.map(|(i, &(at, size, look))| Object { start: 2 * i, count: 2, size, at, look });
        doubles(&triangles, &objects.collect::<Vec<_>>())
    }

    #[test]
    fn the_first_of_copies_in_one_place_is_kept() {
        let at = [3.0, -2.0, 7.0];
        let aside = |by: f64| [at[0], at[1] + by, at[2]];
        assert_eq!(of(&[(at, 1.0, 0), (aside(1.0), 1.0, 0), (at, 1.0, 0), (at, 1.0, 0)]), [2, 3].into());
        assert_eq!(of(&[(at, 1.0, 0), (at, 1.0, 1), (at, 2.0, 0), (at, 1.0, 1)]), [3].into(), "of one look and size");
        // (off by the numbers' last digits, either way)
        assert_eq!(of(&[(at, 1.0, 0), (aside(1e-9), 1.0, 0), (aside(-1e-9), 1.0, 0)]), [1, 2].into());
        assert_eq!(of(&[(at, 1.0, 0), (aside(1e-3), 1.0, 0)]), [].into());
        assert_eq!(of(&[]), [].into());
    }

    #[test]
    fn thousands_of_alike_objects_take_no_time() {
        // (every two of them held against each other took 22 s for 20,000)
        let row = |along: usize| {
            let place = move |i: usize| std::array::from_fn(|k| if k == along { 2.0 * i as f64 } else { 0.0 });
            (0..20_000).map(move |i| (place(i / 2 * 2 + i % 2 * usize::from(i > 100)), 1.0, 0))
        };
        for along in 0..3 {
            let started = std::time::Instant::now();
            assert_eq!(of(&row(along).collect::<Vec<_>>()).len(), 50);
            assert!(started.elapsed().as_secs_f64() < 5.0, "{:?}", started.elapsed());
        }
    }
}
