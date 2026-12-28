// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! What hangs on the placed structures without the wires, per case the line
//! sends ([`ohl_loads::strings_alone`], 2026-12-28): the own weight of the
//! strings, counterweights and posts at each point and the wind on them. A
//! load case that names none of the wires of a point (a circuit not strung yet
//! at a building stage) takes this part alone.
//!
//! It depends on a case's weather, wind side and direction, its local
//! conditions and its spans' own weather only: kept once for the cases that
//! share these.
//!
//! A structure on routes whose library sets hold several versions of its type
//! has the strings of one version in the case under each set
//! (`<case>, under <words>`): a stage is checked with every version. (A wire's
//! own load keeps the version its section is solved with.)

use std::collections::{BTreeMap, BTreeSet, HashMap};

use ohl_line::Line;
use ohl_loads::{CaseLoads, LoadCase};
use ohl_structure_loads::{LineValues, StringsAlone};

/// Whether what hangs without the wires is the same in both cases.
fn alike(a: &LoadCase, b: &LoadCase) -> bool {
    a.weather == b.weather
        && a.wind_from == b.wind_from
        && a.wind_direction == b.wind_direction
        && a.use_local == b.use_local
        && a.spans == b.spans
}

/// The strings alone in the cases alike with one.
#[derive(Debug, Clone)]
struct OfCase {
    case: LoadCase,
    /// The set of its routes' parameters the line was taken with, in words;
    /// none: each section under its first route's.
    under: Option<String>,
    /// Per structure, by point (the case not named in them).
    at: BTreeMap<String, Vec<StringsAlone>>,
    /// The structures with a string whose weight is not known.
    unknown: BTreeSet<String>,
}

impl OfCase {
    /// Those at `structure`.
    fn points(&self, structure: &str) -> &[StringsAlone] {
        self.at.get(structure).map_or(&[], Vec::as_slice)
    }
}

/// What hangs on a line's structures without its wires, in the cases it sends.
#[derive(Debug, Clone, Default)]
pub struct Strings(Vec<OfCase>);

impl Strings {
    /// Adds those of `line` in `cases`; `under`: with the routes' parameters in
    /// words, at these structures only.
    pub(crate) fn add(
        &mut self,
        line: &Line,
        library: &ohl_cables::Library,
        weather: &[ohl_weather::WeatherCase],
        cases: &[LoadCase],
        under: Option<(&str, &BTreeSet<String>)>,
    ) {
        let mut each: Vec<LoadCase> = Vec::new();
        for c in cases {
            if !each.iter().any(|e| alike(e, c)) {
                each.push(c.clone());
            }
        }
        let alone = ohl_loads::strings_alone(line, library, weather, &each);
        for (case, alone) in each.into_iter().zip(alone) {
            let Some(alone) = alone else {
                continue;
            };
            let mut at: BTreeMap<String, Vec<StringsAlone>> = BTreeMap::new();
            for l in &alone.loads {
                if under.is_some_and(|(_, here)| !here.contains(&l.structure)) {
                    continue;
                }
                let points = at.entry(l.structure.clone()).or_default();
                let k = (points.iter().position(|p| p.point == l.point)).unwrap_or_else(|| {
                    points.push(StringsAlone {
                        point: l.point.clone(),
                        ..StringsAlone::default()
                    });
                    points.len() - 1
                });
                for (sum, x) in points[k].force.iter_mut().zip(l.local) {
                    *sum += x;
                }
                let mut moment: Vec<_> = points[k].moment.take().into_iter().collect();
                crate::add_moment(&mut moment, "", l);
                points[k].moment = moment.pop();
            }
            self.0.push(OfCase {
                case,
                under: under.map(|(words, _)| words.to_owned()),
                at,
                unknown: alone.unknown,
            });
        }
    }

    /// Those at `structure` alone.
    pub(crate) fn of(&self, structure: &str) -> Self {
        let one = |c: &OfCase| OfCase {
            case: c.case.clone(),
            under: c.under.clone(),
            at: (c.at.get_key_value(structure).into_iter())
                .map(|(s, p)| (s.clone(), p.clone()))
                .collect(),
            unknown: c.unknown.get(structure).into_iter().cloned().collect(),
        };
        Self(self.0.iter().map(one).collect())
    }

    /// Those of `case` at `structure`; none: not known, or a case under
    /// several sets of parameters which do not agree on them.
    fn in_case(&self, case: &LoadCase, structure: &str) -> Option<&[StringsAlone]> {
        let here: Vec<&OfCase> = (self.0.iter()).filter(|c| alike(&c.case, case)).collect();
        if here.iter().any(|c| c.unknown.contains(structure)) {
            return None;
        }
        // (`<case>, under <words>`, a break or a level after it in brackets.)
        let named = |c: &&&OfCase| {
            c.under.as_ref().is_some_and(|words| {
                (case.name.split_once(", under "))
                    .and_then(|(_, rest)| rest.strip_prefix(words.as_str()))
                    .is_some_and(|rest| rest.is_empty() || rest.starts_with(" ("))
            })
        };
        let own = here.iter().find(|c| c.under.is_none());
        let found = if case.of_set.is_none() || !case.name.contains(", under ") {
            own
        } else {
            // (A set this structure is not under has nothing of it.)
            let one = |own: &&&OfCase| {
                (here.iter())
                    .filter(|c| c.at.contains_key(structure))
                    .all(|c| c.points(structure) == own.points(structure))
            };
            here.iter().find(named).or(own.filter(one))
        };
        found.map(|c| c.points(structure))
    }

    /// Puts those at `structure` in `values`, of the cases `loads`: at every
    /// point with values, 0 where nothing hangs.
    pub(crate) fn put(&self, values: &mut LineValues, loads: &[CaseLoads], structure: &str) {
        // The points with values, by case.
        let mut sent: HashMap<&str, Vec<&str>> = HashMap::new();
        for v in &values.values {
            if let Some(p) = v.point.as_deref() {
                let points = sent.entry(&v.case).or_default();
                if !points.contains(&p) {
                    points.push(p);
                }
            }
        }
        let mut out = Vec::new();
        for c in loads {
            let Some(here) = self.in_case(&c.case, structure) else {
                continue;
            };
            let points = sent.remove(c.case.name.as_str()).unwrap_or_default();
            for point in points {
                let mut one =
                    (here.iter().find(|s| s.point == point).cloned()).unwrap_or_else(|| {
                        StringsAlone {
                            point: point.to_owned(),
                            ..StringsAlone::default()
                        }
                    });
                one.case.clone_from(&c.case.name);
                if let Some(m) = &mut one.moment {
                    m.case.clone_from(&c.case.name);
                }
                out.push(one);
            }
        }
        values.strings_alone = out;
    }
}
