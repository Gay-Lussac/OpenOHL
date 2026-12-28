// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Where a rule file names weather cases (2026-12-24): one list of the keys
//! ([`KEYS`]) for everything that renames a case — duplicates merged, a
//! preset applied, a case renamed — and one note for a rule that names a
//! case the project does not have ([`not_in_project`]).
//!
//! A new key that names cases goes into [`KEYS`] and into its rule's
//! [`NamesCases`]; a test reads every key a rule file takes and fails for
//! one that is in neither list.

use crate::departure_limits::DepartureLimit;
use crate::ice_shedding::IceSheddingRule;
use crate::internal::InternalRule;
use crate::lightning::LightningRule;
use crate::not_checked::{NotChecked, Why};
use crate::rules::{CheckScope, Rule};
use crate::strings::StringRule;
use crate::tension::TensionRule;

/// The tables of a rule file that name weather cases, each with its keys: a
/// list of names or patterns, `case_pairs` a list of pairs, `bare` one name.
pub const KEYS: &[(&str, &[&str])] = &[
    ("rule", &["cases", "case_pairs"]),
    ("tension_rule", &["cases"]),
    ("string_rule", &["cases"]),
    ("internal_rule", &["cases"]),
    ("lightning_rule", &["cases", "shield_cases"]),
    ("ice_shedding_rule", &["cases", "bare"]),
    ("departure_limit", &["cases"]),
    ("vegetation", &["cases"]),
    ("check", &["cases", "wind_study_cases"]),
];

/// Whether `key` names weather cases in a table of a rule file.
pub fn is_key(key: &str) -> bool {
    KEYS.iter().any(|(_, keys)| keys.contains(&key))
}

/// What names weather cases: a rule, or the `[check]` of a rule file.
pub trait NamesCases {
    /// The rule's name (empty: not of one rule).
    fn rule(&self) -> &str;

    /// Its lists of names or patterns, a list per key. (Case pairs and an
    /// ice shedding rule's `bare` are asked for one by one by their checks,
    /// which say themselves when one is missing.)
    fn lists(&self) -> Vec<&[String]>;
}

macro_rules! rules_naming {
    ($($rule:ty: $($list:ident),+;)+) => {$(
        impl NamesCases for $rule {
            fn rule(&self) -> &str {
                &self.name
            }

            fn lists(&self) -> Vec<&[String]> {
                vec![$(&self.$list),+]
            }
        }
    )+};
}

rules_naming! {
    Rule: cases;
    TensionRule: cases;
    StringRule: cases;
    InternalRule: cases;
    LightningRule: cases, shield_cases;
    IceSheddingRule: cases;
    DepartureLimit: cases;
    crate::zone::ZoneRule: cases;
}

/// (Its `cases` are the ones ticked in a window, not the ones a rule is
/// for: a window that opens the file says what it does not find.)
impl NamesCases for CheckScope {
    fn rule(&self) -> &str {
        ""
    }

    fn lists(&self) -> Vec<&[String]> {
        vec![&self.wind_study_cases]
    }
}

/// The weather cases each of `rules` names that the project does not have
/// (`project`: the names of all of its cases, whichever are run). Only where
/// another of the same list is there: a rule without any is said not checked
/// by its check ([`Why::NoCase`]).
pub fn not_in_project<'a, R: NamesCases + 'a>(
    rules: impl IntoIterator<Item = &'a R>,
    project: impl IntoIterator<Item = &'a str>,
) -> NotChecked {
    let project: Vec<&str> = project.into_iter().collect();
    let there = |p: &String| project.iter().any(|c| ohl_core::pattern::matches(p, c));
    let mut out = NotChecked::default();
    for r in rules {
        let mut missing: Vec<String> = Vec::new();
        for list in r.lists() {
            if list.iter().any(there) {
                missing.extend(list.iter().filter(|p| !there(p)).cloned());
            }
        }
        if !missing.is_empty() {
            out.rule(r.rule(), Why::NotInProject(missing));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rules::RuleSet;

    /// The keys that do not name weather cases.
    const OTHERS: &[(&str, &[&str])] = &[
        (
            "rule",
            &[
                "name",
                "target",
                "classes",
                "roles",
                "include_same_phase",
                "vertical",
                "radial",
                "pair_voltage",
                "vertical_band",
                "screen",
                "to_ground",
                "search_margin",
                "calculation",
                "exclude_near_ends",
                "exclude_spans_at",
                "circuits",
                "voltages",
                "wires",
                "vertical_depth",
                "surface",
                "altitude",
            ],
        ),
        (
            "tension_rule",
            &[
                "name",
                "calculation",
                "factor",
                "catenary_constant",
                "tension",
                "measure",
                "targets",
            ],
        ),
        (
            "string_rule",
            &[
                "name",
                "calculation",
                "strings",
                "voltages",
                "load",
                "swing",
                "max_swing_deg",
                "max_swing_across_deg",
                "max_swing_along_deg",
                "uplift",
                "strength_factor",
            ],
        ),
        (
            "internal_rule",
            &[
                "name",
                "voltages",
                "insulation",
                "distance",
                "conductors",
                "jumpers",
                "string_ends",
                "reach",
                "shapes",
                "distance_wind",
                "altitude",
            ],
        ),
        (
            "lightning_rule",
            &[
                "name",
                "calculation",
                "shield_calculation",
                "method",
                "outer_angle",
                "inner_angle",
                "striking_distance",
                "stroke_current",
                "distance_a",
                "distance_b",
                "ground_factor",
                "step",
                "shields",
                "targets",
            ],
        ),
        (
            "ice_shedding_rule",
            &[
                "name",
                "calculation",
                "method",
                "shedding",
                "factor",
                "damping",
                "distance",
                "pair_voltage",
                "targets",
            ],
        ),
        (
            "vegetation",
            &[
                "classes",
                "clearance",
                "growth_per_year",
                "years",
                "buffer",
                "fall_in",
                "root_ball",
                "fall_through_ground",
                "fall_allowance",
                "min_tree_height",
                "max_tree_height",
                "max_base_ground_distance",
                "search_distance",
                "swing_arc",
            ],
        ),
        (
            "check",
            &[
                "circuits",
                "method",
                "search_distance",
                "local",
                "structure_override",
                "section_override",
                "routes",
                "alignments",
                "sections",
                "wind_study_min",
            ],
        ),
        (
            "wind",
            &[
                "steps",
                "step",
                "sides",
                "arc",
                "band_margin",
                "jumper_band_margin",
                "band_spacing",
                "band_levels",
            ],
        ),
        ("aviation", &["height_limit", "source"]),
        (
            "departure_limit",
            &[
                "name",
                "strings",
                "insulators",
                "wires",
                "max_down_deg",
                "max_up_deg",
                "max_horizontal_deg",
                "max_turned_deg",
                "source",
            ],
        ),
    ];

    /// The keys a rule file takes, as the reading itself names them for a key
    /// it does not know: at its top, or in `table`.
    fn taken(text: &str) -> Vec<String> {
        let e = RuleSet::parse(text).unwrap_err();
        let (_, list) = e.split_once("expected ").expect("it names the keys");
        list.split('`')
            .skip(1)
            .step_by(2)
            .map(str::to_owned)
            .collect()
    }

    /// Every key of every table of a rule file is known here: as one naming
    /// weather cases or as one that does not. A new key fails the test until
    /// it is put into one of the two lists.
    #[test]
    fn no_key_of_a_rule_file_is_forgotten() {
        let plain = ["format", "version", "name", "checks"];
        let tables = taken("no_such_key = 1\n");
        assert!(tables.len() > 10, "{tables:?}");
        for table in tables.iter().filter(|t| !plain.contains(&t.as_str())) {
            let of = |list: &'static [(&str, &[&str])]| -> &'static [&'static str] {
                list.iter()
                    .find(|(t, _)| t == table)
                    .map_or(&[], |(_, keys)| *keys)
            };
            let (naming, others) = (of(KEYS), of(OTHERS));
            let single = ["wind", "check", "vegetation", "aviation"].contains(&table.as_str());
            let head = if single {
                format!("[{table}]")
            } else {
                format!("[[{table}]]")
            };
            let keys = taken(&format!("{head}\nno_such_key = 1\n"));
            assert!(!keys.is_empty(), "{table}");
            for k in &keys {
                let k = k.as_str();
                assert!(
                    naming.contains(&k) || others.contains(&k),
                    "[{table}] {k}: does it name weather cases? Put it into KEYS or OTHERS"
                );
            }
            for k in naming.iter().chain(others) {
                assert!(keys.iter().any(|x| x == k), "[{table}] has no key {k}");
            }
        }
    }

    /// A rule naming three cases of which one was renamed runs in the two
    /// others: said, with the case and the rule. One naming none that is
    /// there is said by its check, one with all of them not at all.
    #[test]
    fn a_case_of_a_rule_that_is_not_in_the_project_is_said() {
        let set = RuleSet::parse(
            "[[rule]]\nname = \"Ground\"\ntarget = \"ground\"\nvertical = 7.0\n\
             cases = [\"80 °C\", \"Ice\", \"Wind*\"]\n\
             [[rule]]\nname = \"All there\"\ntarget = \"ground\"\nvertical = 7.0\n\
             cases = [\"80 °C\"]\n\
             [[tension_rule]]\nname = \"None there\"\ncases = [\"Frost\"]\nfactor = 0.4\n\
             [[lightning_rule]]\nname = \"Cover\"\nmethod = \"angle\"\nouter_angle = 30.0\n\
             cases = [\"80 °C\"]\nshield_cases = [\"80 °C\", \"Gone\"]\n",
        )
        .unwrap();
        let project = ["80 °C", "Ice 20 mm", "Wind 300 Pa"];
        let notes = not_in_project(&set.rules, project).notes();
        assert_eq!(notes.len(), 1, "{notes:#?}");
        assert!(notes[0].contains("rule \"Ground\": weather case \"Ice\" is not in the project"));
        assert_eq!(crate::not_checked::left_out(&notes), 1);
        let notes = not_in_project(&set.lightning_rules, project).notes();
        assert!(
            notes[0].contains("rule \"Cover\": weather case \"Gone\""),
            "{notes:?}"
        );
        assert!(not_in_project(&set.tension_rules, project).is_empty());
        let all = ["80 °C", "Ice", "Wind 300 Pa", "Gone"];
        assert!(not_in_project(&set.rules, all).is_empty());
        assert!(not_in_project(&set.lightning_rules, all).is_empty());
    }
}
