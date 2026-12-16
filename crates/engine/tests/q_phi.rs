//! q_phi() (phi^d from the Lucas and Fibonacci numbers) against phi multiplied out in Q(sqrt 5), its way till 15
//! December 2026: the same numbers, every d from -600 to 600.

use eternal_return_engine::numbers::{Q5, q_phi};

fn squared_out(d: i64) -> Q5 {
    let mut factor = if d >= 0 { Q5::phi() } else { Q5::phi_inverse() };
    let (mut result, mut left) = (Q5::one(), d.unsigned_abs());
    while left > 0 {
        if left & 1 == 1 {
            result = result.mul(&factor);
        }
        factor = factor.mul(&factor);
        left >>= 1;
    }
    result
}

#[test]
fn phi_powers_are_the_squared_out_ones() {
    for d in -600..=600 {
        assert_eq!(q_phi(d), squared_out(d), "phi^{d}");
    }
}
