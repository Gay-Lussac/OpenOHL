// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Loads **typed by hand**, without a line (2026-12-21): what the wires do
//! at their attachment points worked out from a few numbers of the line
//! (wind span, weight span, tension, line angle: [`WireLoad`]), set numbers
//! typed as ranges ([`parse_sets`]), and which cases are typed by hand and
//! not from a line ([`typed_by_hand`]), said in the results and the
//! report.

use crate::{At, LoadCaseRecipe, LoadTable, Source};

/// How a case stored from the line begins its description: its forces are
/// a line's, though they are given values in the file.
pub const STORED_FROM_LINE: &str = "Stored from the line";

/// What is said of a case whose loads are typed.
pub const TYPED_BY_HAND: &str = "typed by hand, not from a line";

/// The cases of `table` whose forces at the points are typed by hand: they
/// have a force at a point, and none of them comes from a line (not from
/// line forces, nor stored from a line earlier).
pub fn typed_by_hand(table: &LoadTable, recipes: &[LoadCaseRecipe]) -> Vec<String> {
    table
        .cases()
        .into_iter()
        .filter(|name| {
            let stored = recipes
                .iter()
                .any(|r| r.name == **name && r.description.starts_with(STORED_FROM_LINE));
            let mut at_points = table
                .case(name)
                .filter(|r| r.at != At::Member && r.missing.is_none())
                .peekable();
            !stored
                && at_points.peek().is_some()
                && at_points
                    .all(|r| matches!(r.source, Source::Point | Source::Typed | Source::Recipe))
        })
        .map(str::to_owned)
        .collect()
}

/// Set numbers typed: `1; 2`, `1, 2`, a range `1-6` (empty: none).
pub fn parse_sets(typed: &str) -> Result<Vec<u32>, String> {
    let mut out = Vec::new();
    for s in typed.split([';', ',']).map(str::trim) {
        if s.is_empty() {
            continue;
        }
        let bad = || format!("\"{s}\" is not a set number, nor a range such as 1-6");
        let one = |x: &str| x.trim().parse::<u32>().map_err(|_| bad());
        match s.split_once(['-', '–']) {
            None => out.push(one(s)?),
            Some((a, b)) => {
                let (a, b) = (one(a)?, one(b)?);
                if a > b || b - a > 999 {
                    return Err(bad());
                }
                out.extend(a..=b);
            }
        }
    }
    Ok(out)
}

/// On which sides of the structure the wire pulls.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Pull {
    /// Back and ahead with the same tension: only the line's angle is left.
    #[default]
    Both,
    /// Ahead only (a dead end, or the wire back broken).
    Ahead,
    /// Back only.
    Back,
}

impl Pull {
    /// Every one.
    pub const ALL: [Self; 3] = [Self::Both, Self::Ahead, Self::Back];

    /// In words.
    pub fn words(self) -> &'static str {
        match self {
            Self::Both => "both sides",
            Self::Ahead => "ahead only",
            Self::Back => "back only",
        }
    }
}

/// One wire (a phase: its whole bundle) at one attachment point, by the
/// numbers of a line: SI units.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct WireLoad {
    /// Weight per metre, with its ice, N/m.
    pub weight: f64,
    /// Width the wind blows on, m (the diameter with its ice, times the
    /// wires of the bundle).
    pub width: f64,
    /// Wind span, m.
    pub wind_span: f64,
    /// Weight span, m (negative: uplift).
    pub weight_span: f64,
    /// Horizontal tension, N.
    pub tension: f64,
    /// Where it pulls.
    pub pull: Pull,
    /// Weight of the insulator string, N.
    pub string_weight: f64,
    /// Area of the string the wind blows on, m².
    pub string_area: f64,
}

impl WireLoad {
    /// The force at the point: to the right, ahead, down, N. `pressure`:
    /// the wind on the wires, Pa, **to the right when positive**; `angle`:
    /// the line's angle there, radians, positive when it turns to the
    /// right (its pull then acts to the right too).
    ///
    /// Down: weight × weight span + the string. Across: pressure × (width ×
    /// wind span + the string's area), the wind taken square on both spans
    /// (on the safe side at an angle), and tension × sin(angle/2) for each
    /// side pulling. Along: tension × cos(angle/2) with one side only. The
    /// wind span is not made smaller when one side is gone (on the safe
    /// side).
    pub fn force(&self, pressure: f64, angle: f64) -> [f64; 3] {
        let (sin, cos) = (angle / 2.0).sin_cos();
        let (sides, along) = match self.pull {
            Pull::Both => (2.0, 0.0),
            Pull::Ahead => (1.0, 1.0),
            Pull::Back => (1.0, -1.0),
        };
        [
            pressure * (self.width * self.wind_span + self.string_area)
                + sides * self.tension * sin,
            along * self.tension * cos,
            self.weight * self.weight_span + self.string_weight,
        ]
    }

    /// The numbers it is worked out from, in words (a load's note).
    pub fn words(&self, pressure: f64, angle: f64) -> String {
        format!(
            "{:.2} N/m × weight span {:.0} m + string {:.2} kN; wind {:.0} Pa × ({:.1} mm × wind \
             span {:.0} m + {:.2} m²); tension {:.1} kN {}, line angle {:.1}°",
            self.weight,
            self.weight_span,
            self.string_weight / 1000.0,
            pressure,
            self.width * 1000.0,
            self.wind_span,
            self.string_area,
            self.tension / 1000.0,
            self.pull.words(),
            angle.to_degrees(),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::LoadRow;

    #[test]
    fn sets_are_typed_as_ranges_too() {
        assert_eq!(parse_sets("1-3; 7, 9").unwrap(), [1, 2, 3, 7, 9]);
        assert_eq!(parse_sets(" 4 – 5 ").unwrap(), [4, 5]);
        assert!(parse_sets("").unwrap().is_empty());
        for bad in ["a", "3-1", "1-", "-2", "1-5000"] {
            let e = parse_sets(bad).unwrap_err();
            assert!(e.contains("range"), "{e}");
        }
    }

    /// By hand: 12 N/m × 400 m + 1.5 kN = 6.3 kN down; 800 Pa × (0.03 m ×
    /// 350 m + 0.5 m²) = 8.8 kN across; 2 × 30 kN × sin 5° = 5.229 kN more
    /// at an angle of 10°; broken: 30 kN × sin 5° and × cos 5°.
    #[test]
    fn a_wire_by_its_spans() {
        let mut w = WireLoad {
            weight: 12.0,
            width: 0.03,
            wind_span: 350.0,
            weight_span: 400.0,
            tension: 30_000.0,
            pull: Pull::Both,
            string_weight: 1_500.0,
            string_area: 0.5,
        };
        let near = |a: [f64; 3], b: [f64; 3]| {
            assert!(
                a.iter().zip(b).all(|(x, y)| (x - y).abs() < 0.5),
                "{a:?} {b:?}"
            );
        };
        near(w.force(800.0, 0.0), [8_800.0, 0.0, 6_300.0]);
        let ten = 10f64.to_radians();
        near(w.force(800.0, ten), [14_029.3, 0.0, 6_300.0]);
        near(w.force(-800.0, ten), [-3_570.7, 0.0, 6_300.0]);
        w.pull = Pull::Back;
        near(w.force(0.0, ten), [2_614.7, -29_885.8, 6_300.0]);
        assert!(w.words(0.0, ten).contains("back only, line angle 10.0°"));
    }

    #[test]
    fn a_case_with_a_line_s_forces_is_not_by_hand() {
        let row = |case: &str, source| LoadRow {
            source,
            ..LoadRow::new(case, Some(4001), At::Point, "A1")
        };
        let table = LoadTable {
            rows: vec![
                row("typed", Source::Point),
                row("mixed", Source::Point),
                row("mixed", Source::Line),
                row("stored", Source::Recipe),
            ],
        };
        let mut stored = LoadCaseRecipe::new("stored");
        stored.description = format!("{STORED_FROM_LINE} X");
        assert_eq!(typed_by_hand(&table, &[stored]), ["typed"]);
    }
}
