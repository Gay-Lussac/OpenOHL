// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Zeros of functions, by halving (always ends).

/// Halvings: enough for every bit of an `f64`.
const HALVINGS: usize = 200;

/// Where `f` changes sign between `a` and `b`; with no change of sign, the
/// end where it is nearer to zero.
pub fn between(a: f64, b: f64, f: impl Fn(f64) -> f64) -> f64 {
    within(0.0, a, b, f)
}

/// The same, to a share `near` of it.
fn within(near: f64, mut a: f64, mut b: f64, f: impl Fn(f64) -> f64) -> f64 {
    let (fa, fb) = (f(a), f(b));
    if (fa > 0.0) == (fb > 0.0) {
        return if fa.abs() < fb.abs() { a } else { b };
    }
    for _ in 0..HALVINGS {
        let mid = 0.5 * (a + b);
        if mid == a || mid == b || (b - a).abs() <= near * mid.abs() {
            break;
        }
        if (f(mid) > 0.0) == (fa > 0.0) {
            a = mid;
        } else {
            b = mid;
        }
    }
    0.5 * (a + b)
}

/// The k > 0 where `f`, rising and negative at 0, is zero; infinite when it
/// stays negative.
pub fn rising_from_zero(f: impl Fn(f64) -> f64) -> f64 {
    rising_from_zero_within(0.0, f)
}

/// The same, to a share `near` of it.
pub fn rising_from_zero_within(near: f64, f: impl Fn(f64) -> f64) -> f64 {
    let mut top = 1.0;
    while f(top) < 0.0 {
        top *= 2.0;
        if top > 1e30 {
            return f64::INFINITY;
        }
    }
    within(near, 0.0, top, f)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zeros() {
        assert!((between(0.0, 2.0, |x| x * x - 2.0) - 2f64.sqrt()).abs() < 1e-14);
        assert!((rising_from_zero(|x| x - 1e4) - 1e4).abs() < 1e-9);
        assert!((rising_from_zero_within(1e-3, |x| x - 3.0) - 3.0).abs() < 3e-3);
        assert_eq!(rising_from_zero(|_| -1.0), f64::INFINITY);
        assert_eq!(between(1.0, 2.0, |x| x), 1.0);
    }
}
