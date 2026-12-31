// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! A value against a largest one allowed: over it only when it is larger,
//! exactly at it holds, as in the other checks; judged as computed, never as
//! shown. Where the digits shown would hide that it is over ("5.000" with a
//! limit of 5), more are shown.

/// The most digits after the point that are shown.
const MOST: usize = 12;

/// Whether `value` is over `limit` (one that is no number holds nothing).
pub fn over(value: f64, limit: f64) -> bool {
    value.is_nan() || value > limit
}

/// `value` with `digits` after the point; one over its `limit` with as many
/// more as show it larger than the limit.
pub fn shown(value: f64, limit: Option<f64>, digits: usize) -> String {
    enough(value, digits, |v| limit.is_none_or(|l| value <= l || v > l))
}

/// The margin to `limit` (below zero: over it), with `digits` after the
/// point; one over its limit with as many more as keep it from reading 0.
pub fn margin(value: f64, limit: f64, digits: usize) -> String {
    let m = limit - value;
    enough(m, digits, |v| m >= 0.0 || v < 0.0)
}

/// By how much `value` is over `limit`: "over the limit by 2.363 kV/m"
/// (none: it is not).
pub fn over_by(value: f64, limit: f64, digits: usize, unit: &str) -> Option<String> {
    if value.is_nan() {
        return Some("no number: not within the limit".to_owned());
    }
    let by = value - limit;
    over(value, limit).then(|| {
        let by = enough(by, digits, |v| v > 0.0);
        format!("over the limit by {by} {unit}")
    })
}

/// `v` with the fewest digits from `digits` on whose rounded value `says`
/// what is to be read.
fn enough(v: f64, digits: usize, says: impl Fn(f64) -> bool) -> String {
    (digits..MOST)
        .map(|d| format!("{v:.d$}"))
        .find(|t| t.parse::<f64>().is_ok_and(&says))
        .unwrap_or_else(|| format!("{v:.MOST$}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exactly_at_the_limit_holds() {
        assert!(!over(5.0, 5.0) && !over(4.999_999, 5.0));
        assert!(over(5.000_000_1, 5.0) && over(f64::NAN, 5.0));
        assert_eq!(over_by(5.0, 5.0, 3, "kV/m"), None);
    }

    #[test]
    fn what_is_over_never_reads_as_the_limit() {
        assert_eq!(shown(5.0004, Some(5.0), 3), "5.0004");
        assert_eq!(shown(5.0006, Some(5.0), 3), "5.001");
        assert_eq!(shown(4.9996, Some(5.0), 3), "5.000");
        assert_eq!(shown(5.0004, None, 3), "5.000");
        assert_eq!(margin(5.0004, 5.0, 3), "-0.0004");
        assert_eq!(margin(7.363, 5.0, 3), "-2.363");
        assert_eq!(margin(4.0, 5.0, 3), "1.000");
        assert_eq!(
            over_by(5.000_04, 5.0, 3, "kV/m").unwrap(),
            "over the limit by 0.00004 kV/m"
        );
    }
}
