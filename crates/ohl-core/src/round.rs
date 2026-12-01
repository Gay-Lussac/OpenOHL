// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Rounding of values that are written or compared: never a negative
//! zero (`-0` would print as a different text from `0`).

/// `x` rounded to a multiple of `step` (half away from zero), without a
/// negative zero; a `step` of zero or less: `x` unchanged.
pub fn round_to(x: f64, step: f64) -> f64 {
    if step > 0.0 {
        let r = (x / step).round() * step;
        if r == 0.0 { 0.0 } else { r }
    } else {
        x
    }
}

/// `x` rounded to `digits` decimals (half away from zero), without a
/// negative zero.
pub fn round_dp(x: f64, digits: i32) -> f64 {
    let k = 10f64.powi(digits);
    let r = (x * k).round() / k;
    if r == 0.0 { 0.0 } else { r }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rounding_without_negative_zero() {
        assert_eq!(round_to(0.0237, 0.01), 0.02);
        assert_eq!(round_to(1.23456, 1e-4), (1.23456_f64 / 1e-4).round() * 1e-4);
        assert!(round_to(-0.0001, 0.01).is_sign_positive());
        assert_eq!(round_to(-1.5, 0.0), -1.5);
        assert_eq!(round_to(-1.5, -1.0), -1.5);
        assert_eq!(round_dp(1.23456, 3), 1.235);
        assert_eq!(round_dp(-2.0004, 3), -2.0);
        assert!(round_dp(-0.0004, 3).is_sign_positive());
        assert_eq!(round_dp(0.125, 2), 0.13);
        // The same bits as the written-out forms for two and three digits.
        for v in [0.0005_f64, -0.0015, 123.4565, 1e-7, -7.0e3, 0.615, -1.005] {
            let three = (v * 1000.0).round() / 1000.0 + 0.0;
            let two = (v * 100.0).round() / 100.0 + 0.0;
            assert_eq!(round_dp(v, 3).to_bits(), three.to_bits());
            assert_eq!(round_dp(v, 2).to_bits(), two.to_bits());
        }
    }
}
