//! patch::first_derivatives() against patch::value()'s (1, 0) and (0, 1): the same floats, bit for bit, for random
//! patches of every order the charts use and points inside and past them.

use eternal_return_engine::patch::{first_derivatives, value};

#[test]
fn first_derivatives_are_values() {
    let mut seed = 99u64;
    let mut next = || {
        seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        ((seed >> 11) as f64 / (1u64 << 53) as f64) * 4.0 - 2.0
    };
    for n in 1..=10usize {
        for _ in 0..200 {
            let patch: Vec<f64> = (0..n * n * 3).map(|_| next()).collect();
            let (u, v) = (next(), next());
            let (du, dv) = first_derivatives(&patch, n, u, v);
            let (want_u, want_v) = (value(&patch, n, u, v, 1, 0), value(&patch, n, u, v, 0, 1));
            for k in 0..3 {
                assert_eq!(du[k].to_bits(), want_u[k].to_bits(), "order {n}: d/du");
                assert_eq!(dv[k].to_bits(), want_v[k].to_bits(), "order {n}: d/dv");
            }
        }
    }
}
