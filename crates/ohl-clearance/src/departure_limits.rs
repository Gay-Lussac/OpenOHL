// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Limits of the departure angles (`[[departure_limit]]` of a rule file,
//! 2026-12-25, optional; file version 4, written only when the set has one):
//! what a suspension clamp, an armour rod or a string's fitting allows the
//! wire leaving it to do.
//!
//! ```toml
//! [[departure_limit]]
//! name = "Suspension clamp A"
//! strings = "suspension"        # all (default), suspension or strain
//! insulators = ["SU-*"]         # insulator types; none: any, also none
//! wires = ["AL1*"]              # wire types; none: every one
//! cases = ["everyday", "* ice"] # weather cases; none: every one
//! max_down_deg = 15.0           # below the horizontal
//! max_up_deg = 5.0              # above it (0: no uplift at all)
//! max_horizontal_deg = 10.0     # in plan, either side
//! max_turned_deg = 25.0         # turned in space
//! source = "the clamp's data sheet, page 2"
//! ```
//!
//! Every number is the user's or a design code's preset's; none is assumed.
//! An angle without a limit is not checked, and the report of the departure
//! angles, which compares them, says so.

use crate::strings::StringKind;

/// An angle of a wire leaving a wire point.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Angle {
    /// Below the horizontal.
    Down,
    /// Above the horizontal.
    Up,
    /// In plan, to either side of the structure's axis.
    Horizontal,
    /// Turned in space between the two sides.
    Turned,
}

impl Angle {
    /// Every one.
    pub const ALL: [Angle; 4] = [Self::Down, Self::Up, Self::Horizontal, Self::Turned];

    /// In words.
    pub fn words(self) -> &'static str {
        match self {
            Self::Down => "vertical, below the horizontal",
            Self::Up => "vertical, above the horizontal",
            Self::Horizontal => "horizontal",
            Self::Turned => "turned",
        }
    }
}

/// Limits of the departure angles (`[[departure_limit]]`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct DepartureLimit {
    /// Name, for the report.
    pub name: String,
    /// Weather cases (names, `*` `?`); empty: every case.
    pub cases: Vec<String>,
    /// The wire points by the kind of their strings.
    pub strings: StringKind,
    /// Only wire points held by a string of one of these insulator types
    /// (ids, `*` `?`); empty: any, also without a string.
    pub insulators: Vec<String>,
    /// Only these wire types (`*` `?`); empty: every one.
    pub wires: Vec<String>,
    /// The most below the horizontal, degrees (none: not checked).
    pub max_down_deg: Option<f64>,
    /// The most above the horizontal, degrees (none: not checked).
    pub max_up_deg: Option<f64>,
    /// The most in plan to either side, degrees (none: not checked).
    pub max_horizontal_deg: Option<f64>,
    /// The most turned in space, degrees (none: not checked).
    pub max_turned_deg: Option<f64>,
    /// Where the limits come from, as written (empty: not said).
    pub source: String,
}

impl DepartureLimit {
    /// The limit of `angle`, degrees (none: not checked).
    pub fn of(&self, angle: Angle) -> Option<f64> {
        match angle {
            Angle::Down => self.max_down_deg,
            Angle::Up => self.max_up_deg,
            Angle::Horizontal => self.max_horizontal_deg,
            Angle::Turned => self.max_turned_deg,
        }
    }

    /// Whether it applies to weather case `case`.
    pub fn applies(&self, case: &str) -> bool {
        ohl_core::pattern::matches_list(&self.cases, case)
    }

    /// Whether it takes a wire point: a dead end or not, held by strings of
    /// `insulators` (the types given; empty: no string, or none with a
    /// type), with a wire of type `wire`.
    pub fn takes(&self, dead_end: bool, insulators: &[&str], wire: &str) -> bool {
        self.strings.takes(dead_end)
            && (self.insulators.is_empty()
                || insulators
                    .iter()
                    .any(|i| ohl_core::pattern::matches_list(&self.insulators, i)))
            && ohl_core::pattern::matches_list(&self.wires, wire)
    }

    /// What is wrong with it (none: nothing).
    pub fn problem(&self) -> Option<String> {
        Angle::ALL
            .into_iter()
            .filter_map(|a| self.of(a))
            .any(|v| !(0.0..=180.0).contains(&v))
            .then(|| format!("\"{}\": a limit must be from 0 to 180 degrees", self.name))
    }

    /// As a `[[departure_limit]]` table.
    pub fn to_toml(&self) -> String {
        use std::fmt::Write;
        let q = |t: &str| toml::Value::String(t.to_owned()).to_string();
        let mut t = format!("\n[[departure_limit]]\nname = {}\n", q(&self.name));
        if self.strings != StringKind::All {
            let _ = writeln!(t, "strings = \"{}\"", self.strings.as_str());
        }
        for (k, v) in [
            ("insulators", &self.insulators),
            ("wires", &self.wires),
            ("cases", &self.cases),
        ] {
            if !v.is_empty() {
                let list: Vec<String> = v.iter().map(|x| q(x)).collect();
                let _ = writeln!(t, "{k} = [{}]", list.join(", "));
            }
        }
        for (k, v) in [
            ("max_down_deg", self.max_down_deg),
            ("max_up_deg", self.max_up_deg),
            ("max_horizontal_deg", self.max_horizontal_deg),
            ("max_turned_deg", self.max_turned_deg),
        ] {
            if let Some(v) = v {
                let _ = writeln!(t, "{k} = {v:?}");
            }
        }
        if !self.source.is_empty() {
            let _ = writeln!(t, "source = {}", q(&self.source));
        }
        t
    }
}

/// Adds `from` to `kept`, one of the same name replaced in its place: a
/// preset's limits taken into a window's rule file.
pub fn merge(kept: &mut Vec<DepartureLimit>, from: &[DepartureLimit]) {
    for l in from {
        match kept.iter_mut().find(|x| x.name == l.name) {
            Some(x) => *x = l.clone(),
            None => kept.push(l.clone()),
        }
    }
}

/// A `[[departure_limit]]` table as read.
#[derive(Debug, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct RawDepartureLimit {
    name: String,
    #[serde(default)]
    cases: Vec<String>,
    #[serde(default)]
    strings: Option<String>,
    #[serde(default)]
    insulators: Vec<String>,
    #[serde(default)]
    wires: Vec<String>,
    #[serde(default)]
    max_down_deg: Option<f64>,
    #[serde(default)]
    max_up_deg: Option<f64>,
    #[serde(default)]
    max_horizontal_deg: Option<f64>,
    #[serde(default)]
    max_turned_deg: Option<f64>,
    #[serde(default)]
    source: String,
}

impl RawDepartureLimit {
    pub(crate) fn resolve(self) -> Result<DepartureLimit, String> {
        let limit = DepartureLimit {
            strings: self
                .strings
                .as_deref()
                .map_or(Ok(StringKind::All), StringKind::parse)
                .map_err(|e| format!("departure limit \"{}\": {e}", self.name))?,
            name: self.name,
            cases: self.cases,
            insulators: self.insulators,
            wires: self.wires,
            max_down_deg: self.max_down_deg,
            max_up_deg: self.max_up_deg,
            max_horizontal_deg: self.max_horizontal_deg,
            max_turned_deg: self.max_turned_deg,
            source: self.source,
        };
        match limit.problem() {
            Some(e) => Err(format!("departure limit {e}")),
            None => Ok(limit),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::RuleSet;

    /// The table is optional: a file without it is written as before, with
    /// it version 4, read back the same; a table without a number is kept
    /// and gives no limit; a number out of range or a key not known is an
    /// error.
    #[test]
    fn the_table_is_optional_and_raises_the_version_only_when_given() {
        let head = "format = \"ohl-clearance-rules\"\nversion = 4\nname = \"x\"\n";
        let none = RuleSet::parse(&format!("{head}[aviation]\nheight_limit = \"60 m\"\n")).unwrap();
        assert_eq!(
            (none.written_version(), none.departure_limits.len()),
            (3, 0)
        );
        assert!(!none.to_toml().contains("departure_limit"));
        let text = "[[departure_limit]]\nname = \"clamp A\"\nstrings = \"suspension\"\n\
                    insulators = [\"SU-*\"]\nwires = [\"AL1*\"]\ncases = [\"* ice\"]\n\
                    max_down_deg = 15.0\nmax_up_deg = 0.0\nmax_horizontal_deg = 10.5\n\
                    max_turned_deg = 25.0\nsource = \"a data sheet, page 2\"\n\
                    [[departure_limit]]\nname = \"empty\"\n";
        let set = RuleSet::parse(&format!("{head}{text}")).unwrap();
        assert_eq!(set.written_version(), 4);
        let l = &set.departure_limits[0];
        assert_eq!(
            Angle::ALL.map(|a| l.of(a)),
            [Some(15.0), Some(0.0), Some(10.5), Some(25.0)]
        );
        assert_eq!(l.source, "a data sheet, page 2");
        assert_eq!(Angle::ALL.map(|a| set.departure_limits[1].of(a)), [None; 4]);
        let written = set.to_toml();
        assert!(written.contains("version = 4\n"));
        assert_eq!(RuleSet::parse(&written).unwrap(), set);
        for (key, words) in [
            ("max_up_deg = -1.0", "from 0 to 180"),
            ("max_up_deg = nan", "from 0 to 180"),
            ("strings = \"post\"", "strings \"post\""),
            ("max_angle = 3.0", "unknown field"),
        ] {
            let text = format!("{head}[[departure_limit]]\nname = \"a\"\n{key}\n");
            let e = RuleSet::parse(&text).unwrap_err();
            assert!(e.contains(words), "{e}");
        }
    }

    /// Which wire points and weather cases it takes.
    #[test]
    fn it_takes_what_it_names() {
        let mut l = DepartureLimit::default();
        assert!(l.takes(true, &[], "x") && l.takes(false, &["SU-1"], "y") && l.applies("any"));
        l.strings = StringKind::Suspension;
        l.insulators = vec!["SU-*".into()];
        l.wires = vec!["AL1*".into()];
        l.cases = vec!["* ice".into()];
        assert!(l.takes(false, &["TE-1", "SU-1"], "AL1/ST1A"));
        assert!(!l.takes(true, &["SU-1"], "AL1/ST1A"));
        assert!(!l.takes(false, &[], "AL1/ST1A") && !l.takes(false, &["TE-1"], "AL1/ST1A"));
        assert!(!l.takes(false, &["SU-1"], "steel"));
        assert!(l.applies("glaze ice") && !l.applies("everyday"));
    }

    /// A preset's limits: one of the same name replaced, the others added.
    #[test]
    fn a_presets_limits_are_merged_by_name() {
        let of = |name: &str, down: f64| DepartureLimit {
            name: name.into(),
            max_down_deg: Some(down),
            ..Default::default()
        };
        let mut kept = vec![of("a", 1.0), of("b", 2.0)];
        merge(&mut kept, &[of("b", 3.0), of("c", 4.0)]);
        assert_eq!(kept, [of("a", 1.0), of("b", 3.0), of("c", 4.0)]);
        merge(&mut kept, &[]);
        assert_eq!(kept.len(), 3);
    }
}
