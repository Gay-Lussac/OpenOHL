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

/// A usage (1: the limit) in per cent, without the sign, with `digits` after
/// the point; one over the limit with as many more as keep it from reading
/// 100.
pub fn percent(usage: f64, digits: usize) -> String {
    shown(100.0 * usage, Some(100.0), digits)
}

/// `value` and its `limit` beside each other in words ("600.3 m of 600.0
/// m"), each with `digits` after the point; where `value` is over the limit
/// both with as many more as show it.
pub fn pair(value: f64, limit: f64, digits: usize) -> [String; 2] {
    pair_by(value, limit, 1.0, digits)
}

/// [`pair`] of a value that may be `factor` times `limit` at most, the
/// factor standing beside them.
pub fn pair_by(value: f64, limit: f64, factor: f64, digits: usize) -> [String; 2] {
    let write = |d: usize| [value, limit].map(|v| format!("{v:.d$}"));
    let fails = value > factor * limit;
    if !fails {
        return write(digits);
    }
    let says = |t: &[String; 2]| {
        let [v, l] = t.each_ref().map(|t| t.parse::<f64>().unwrap_or(f64::NAN));
        v > factor * l
    };
    (digits..MOST)
        .map(write)
        .find(says)
        .unwrap_or_else(|| write(MOST))
}

/// [`pair`] of a value that has to be `least` at least: more digits where it
/// is below it.
pub fn pair_least(value: f64, least: f64, digits: usize) -> [String; 2] {
    let write = |d: usize| [value, least].map(|v| format!("{v:.d$}"));
    let fails = value < least;
    if !fails {
        return write(digits);
    }
    // (As numbers: "-0.0" is no less than "0.0".)
    let says = |t: &[String; 2]| {
        let [v, l] = t.each_ref().map(|t| t.parse::<f64>().unwrap_or(f64::NAN));
        v < l
    };
    (digits..MOST)
        .map(write)
        .find(says)
        .unwrap_or_else(|| write(MOST))
}

/// `value` that has to be `least` at least, alone, with `digits` after the
/// point; one below it with as many more as show it (a safety factor of
/// 0.9996 never reads 1.00).
pub fn shown_least(value: f64, least: f64, digits: usize) -> String {
    let [value, _] = pair_least(value, least, digits);
    value
}

/// The margin to `limit` (below zero: over it), with `digits` after the
/// point; one over its limit with as many more as keep it from reading 0.
pub fn margin(value: f64, limit: f64, digits: usize) -> String {
    let m = limit - value;
    enough(m, digits, |v| m >= 0.0 || v < 0.0)
}

/// The cells of a CSV: `value`, its `limit` and the margin between them
/// (both empty where there is no limit), each with its number of `digits`
/// after the point. Where `value` is over the limit each has as many more as
/// show it, in the value beside the limit and in the margin below 0: never
/// `5.00000,5.0000,-0.0000`.
pub fn cells(value: f64, limit: Option<f64>, digits: [usize; 3]) -> [String; 3] {
    let Some(l) = limit else {
        return [
            format!("{value:.*}", digits[0]),
            String::new(),
            String::new(),
        ];
    };
    let write = |more: usize| {
        let d = digits.map(|d| d + more);
        [
            format!("{value:.*}", d[0]),
            format!("{l:.*}", d[1]),
            format!("{:.*}", d[2], l - value),
        ]
    };
    let fails = value > l;
    if !fails {
        return write(0);
    }
    let says = |t: &[String; 3]| {
        let [v, l, m] = t.each_ref().map(|t| t.parse::<f64>().unwrap_or(f64::NAN));
        v > l && m < 0.0
    };
    (0..MOST)
        .map(write)
        .find(says)
        .unwrap_or_else(|| write(MOST))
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
    fn the_cells_of_a_csv_show_what_is_over() {
        for (value, limit, want) in [
            (7.363, 5.0, "7.36300,5.0000,-2.3630"),
            (5.0, 5.0, "5.00000,5.0000,0.0000"),
            (4.999_999, 5.0, "5.00000,5.0000,0.0000"),
            (5.000_03, 5.0, "5.000030,5.00000,-0.00003"),
            // A limit that rounds up past the value.
            (4.999_99, 4.999_96, "4.999990,4.99996,-0.00003"),
        ] {
            let cells = cells(value, Some(limit), [5, 4, 4]);
            assert_eq!(cells.join(","), want, "{value} {limit}");
        }
        assert_eq!(cells(5.0, None, [5, 4, 4]), ["5.00000", "", ""]);
        assert_eq!(cells(f64::NAN, Some(5.0), [3; 3])[0], "NaN");
        // Apart by the last bit only: still written.
        let next = f64::from_bits(5.0_f64.to_bits() + 1);
        assert_eq!(cells(next, Some(5.0), [3; 3])[1], "5.000000000000000");
    }

    /// A usage and a value beside its limit: at the limit as before, just
    /// over it with the digits that say so, infinite and no number as they
    /// were.
    #[test]
    fn a_usage_over_the_limit_never_reads_100() {
        for (usage, digits, want) in [
            (1.0, 1, "100.0"),
            (0.9996, 1, "100.0"),
            (1.0004, 1, "100.04"),
            (1.0004, 0, "100.04"),
            (1.3, 0, "130"),
            (f64::INFINITY, 1, "inf"),
            (f64::NAN, 1, "NaN"),
        ] {
            assert_eq!(percent(usage, digits), want, "{usage}");
        }
        assert_eq!(pair(600.0, 600.0, 0), ["600", "600"]);
        assert_eq!(pair(600.3, 600.0, 0), ["600.3", "600.0"]);
        assert_eq!(pair(640.2, 600.0, 0), ["640", "600"]);
        // A limit that rounds up past the value.
        assert_eq!(pair(600.61, 600.6, 0), ["600.61", "600.60"]);
        // 0.9 of 10.0 are 9.0.
        assert_eq!(pair_by(9.0, 10.0, 0.9, 1), ["9.0", "10.0"]);
        assert_eq!(pair_by(9.02, 10.0, 0.9, 1), ["9.02", "10.00"]);
        assert_eq!(pair_least(99.8, 100.0, 0), ["99.8", "100.0"]);
        assert_eq!(pair_least(100.0, 100.0, 0), ["100", "100"]);
        assert_eq!(pair_least(-0.02, 0.0, 1), ["-0.02", "0.00"]);
        // A safety factor of at least 1.
        for (factor, want) in [(1.0, "1.00"), (1.004, "1.00"), (0.9996, "0.9996")] {
            assert_eq!(shown_least(factor, 1.0, 2), want);
        }
        assert_eq!(shown_least(0.87, 1.0, 2), "0.87");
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
