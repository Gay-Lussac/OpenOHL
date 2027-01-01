// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! How a distance found is written beside the one required (2026-12-26):
//! one that fails never reads as the same number ("4.00 m" against
//! "4.00 m"). The one function for the windows, the commands, the reports'
//! tables and their drawings; and the cells of the CSV files (2027-01-01).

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

/// The cells of a CSV: the distance `found`, the one `required` and the
/// margin between them (both empty where nothing is required). Three digits;
/// where `found` is below `required` as many as show it ([`decimals`]), the
/// same number in all three: never `4.000,4.000,-0.000`.
pub fn cells(found: f64, required: Option<f64>) -> [String; 3] {
    let Some(r) = required else {
        return [format!("{found:.3}"), String::new(), String::new()];
    };
    let d = decimals(found, r, 3);
    [found, r, found - r].map(|v| format!("{v:.d$}"))
}

/// The `status` of a row of the CSV files of a check that may require
/// nothing, or leave something out (2027-01-01: galloping, the distance
/// between conductors): `fail` below the required distance, `pass` at it or
/// above it where the run compared everything (`all`), else
/// [`NOT_ALL_CHECKED`]; a number that is none is `not checked`; nothing
/// where nothing is required.
pub fn status(found: f64, required: Option<f64>, all: bool) -> &'static str {
    match required {
        None => "",
        Some(r) if found < r => "fail",
        Some(r) if found >= r && all => "pass",
        Some(r) if found >= r => NOT_ALL_CHECKED,
        Some(_) => NOT_CHECKED,
    }
}

/// The `status` of a row whose value may be at most `allowed` (a field, a
/// height, a distance beyond an edge), in the words of [`status`], which is
/// for a distance that has to be at least the required one: `fail` where it
/// is larger ([`ohl_document::limit::over`]; a value that is no number holds
/// nothing), `pass` at the limit or below it where the run compared
/// everything (`all`), else [`NOT_ALL_CHECKED`]; nothing where there is no
/// limit.
pub fn status_at_most(value: f64, allowed: Option<f64>, all: bool) -> &'static str {
    match allowed {
        None => "",
        Some(l) if l.is_nan() => NOT_CHECKED,
        Some(l) if ohl_document::limit::over(value, l) => "fail",
        Some(_) if all => "pass",
        Some(_) => NOT_ALL_CHECKED,
    }
}

/// The [`status`] of a row nothing was compared for.
pub const NOT_CHECKED: &str = "not checked";

/// The [`status`] of a row that keeps its distance in a run that left
/// something out: never a pass.
pub const NOT_ALL_CHECKED: &str = "not all checked";

/// The digits of the margins to 0 that stand in one row of a CSV, and of the
/// distances beside them whose required one the row does not give: three, and
/// where one of `margins` is below 0 as many as show it ([`decimals`]): never
/// `-0.000`.
pub fn margin_digits(margins: impl IntoIterator<Item = f64>) -> usize {
    (margins.into_iter().map(|m| decimals(m, 0.0, 3)))
        .max()
        .unwrap_or(3)
}

/// One margin to 0 alone in its cell, by [`margin_digits`] (none: empty).
pub fn margin_cell(margin: Option<f64>) -> String {
    margin.map_or(String::new(), |m| format!("{m:.*}", margin_digits([m])))
}

#[cfg(test)]
mod tests {
    use super::{cells, decimals, margin_cell, margin_digits, status, status_at_most};
    use crate::ice_shedding::{IceSheddingReport, IceSheddingRow, IceSheddingRule};
    use crate::internal::{InternalReport, InternalRow, InternalRule, Part};
    use crate::work_sites::{Finding, site_points_csv, sites_csv, work_sites};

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
        // Of two margins the one that needs more, above 0 none.
        assert_eq!(margin_digits([-3.0, -0.0004, 0.000_01]), 4);
        assert_eq!(margin_digits([]), 3);
        assert_eq!(margin_cell(Some(-0.0004)), "-0.0004");
        assert_eq!(margin_cell(Some(0.0004)), "0.000");
        assert_eq!(margin_cell(None), "");
    }

    /// Never a pass where nothing is required, something was left out or a
    /// number is none; a failure stays one.
    #[test]
    fn a_status_passes_only_what_was_compared() {
        for (found, required, whole, part) in [
            (4.0, Some(4.0), "pass", "not all checked"),
            (4.1, Some(4.0), "pass", "not all checked"),
            (4.0 - 1e-9, Some(4.0), "fail", "fail"),
            (0.0, None, "", ""),
            (f64::NAN, Some(4.0), "not checked", "not checked"),
            (4.0, Some(f64::NAN), "not checked", "not checked"),
        ] {
            let said = [true, false].map(|all| status(found, required, all));
            assert_eq!(said, [whole, part], "{found} {required:?}");
        }
    }

    /// The other way round: what is larger fails, exactly at the limit holds.
    #[test]
    fn a_status_at_most_fails_what_is_larger() {
        for (value, allowed, whole, part) in [
            (5.0, Some(5.0), "pass", "not all checked"),
            (4.0, Some(5.0), "pass", "not all checked"),
            (5.0 + 1e-9, Some(5.0), "fail", "fail"),
            (f64::NAN, Some(5.0), "fail", "fail"),
            (4.0, Some(f64::NAN), "not checked", "not checked"),
            (4.0, None, "", ""),
        ] {
            let said = [true, false].map(|all| status_at_most(value, allowed, all));
            assert_eq!(said, [whole, part], "{value} {allowed:?}");
        }
    }

    /// The CSV files that write a distance beside the required one: 0.4 mm
    /// short shows it in every cell, exactly at the limit and above it each
    /// row is as it always was. (The commands' and the windows' own files:
    /// the same table in their programs' tests, `csv_limits`.)
    #[test]
    fn a_csv_never_writes_a_failure_as_the_limit() {
        assert_eq!(cells(4.25, None), ["4.250", "", ""]);
        let none = r#"{"name": "none", "structures": [], "sections": []}"#;
        let line = ohl_line::Line::from_json(none).unwrap();
        for (found, required, want, status) in [
            (3.9996, 4.0, "3.9996,4.0000,-0.0004", "fail"),
            (4.0, 4.0, "4.000,4.000,0.000", "pass"),
            (4.0004, 4.0, "4.000,4.000,0.000", "pass"),
            (3.2, 4.0, "3.200,4.000,-0.800", "fail"),
        ] {
            assert_eq!(cells(found, Some(required)).join(","), want);
            let internal = InternalReport {
                rows: vec![InternalRow {
                    rule: 0,
                    case: "c".into(),
                    structure: "T1".into(),
                    part: Part::Jumper("J1".into()),
                    member: None,
                    equipment: false,
                    grounded: None,
                    distance: found,
                    required,
                    to_surface: true,
                    at: [0.0; 3],
                    on_member: [0.0; 3],
                    under: None,
                }],
                ..InternalReport::default()
            };
            let text = internal.csv(&[InternalRule::blank("r")]);
            let said = format!(",{want},surface,{status},0.000,");
            assert!(text.contains(&said), "{text}");
            let ice = IceSheddingReport {
                rows: vec![IceSheddingRow {
                    rule: 0,
                    case: "ice".into(),
                    bare: "bare".into(),
                    calculation: None,
                    section: "S1".into(),
                    span: 0,
                    other: "S2".into(),
                    other_span: 0,
                    rise: 1.0,
                    jump: 2.0,
                    before: 5.0,
                    after: found,
                    required,
                    kv: None,
                    at: 0.5,
                    points: [[0.0; 3]; 2],
                    over_time: None,
                }],
                ..IceSheddingReport::default()
            };
            let text = ice.csv(&[IceSheddingRule::blank("r")], &line);
            let said = format!(",1.000,2.000,5.000,{want},{status},0.500,");
            assert!(text.contains(&said), "{text}");
            // The work sites of the trees, by their margins alone.
            let margin = want.rsplit(',').next().unwrap();
            let list = vec![Finding {
                point: [0.0; 3],
                class: 5,
                span: 0,
                grow: Some(found - required),
                fall: Some(-7.0),
            }];
            let sites = work_sites(&list, 10.0);
            let text = sites_csv(&sites, &list, &[]);
            assert!(text.contains(&format!(",{margin},-7.000,0.0,")), "{text}");
            let text = site_points_csv(&sites, &list, &[]);
            assert!(text.ends_with(&format!(",{margin},-7.000\n")), "{text}");
        }
    }
}
