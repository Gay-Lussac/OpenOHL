// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! How a distance found is written beside the one required (2026-12-26):
//! one that fails never reads as the same number ("4.00 m" against
//! "4.00 m"). The one function for the windows, the commands, the reports'
//! tables and their drawings.

/// The decimals of `found`, `required` and the margin between them: `least`,
/// and where `found` is below `required` as many as it takes to see it (3.996
/// against 4.000, at most six).
pub fn decimals(found: f64, required: f64, least: usize) -> usize {
    let below = found < required;
    let seen = |d: &usize| {
        let d = *d;
        format!("{found:.d$}") != format!("{required:.d$}")
            && format!("{:.d$}", required - found) != format!("{:.d$}", 0.0)
    };
    if below {
        (least..6).find(seen).unwrap_or(6)
    } else {
        least
    }
}

#[cfg(test)]
mod tests {
    use super::decimals;

    /// By hand: a millimetre and less below, exactly at it, above it, a
    /// margin alone (against 0), and two that round apart while the margin
    /// between them rounds to nothing.
    #[test]
    fn a_failure_never_reads_as_the_same_number() {
        for (found, required, want) in [
            (3.2, 4.0, 2),
            (3.9963, 4.0, 3),
            (3.99996, 4.0, 5),
            (4.0, 4.0, 2),
            (4.001, 4.0, 2),
            (-0.004, 0.0, 3),
            (3.9949, 3.9951, 4),
            (f64::NAN, 4.0, 2),
            (4.0 - 1e-12, 4.0, 6),
        ] {
            assert_eq!(decimals(found, required, 2), want, "{found} {required}");
        }
        assert_eq!(decimals(1.4998, 1.5, 3), 4);
    }
}
