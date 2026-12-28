// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The line's values, the evaluation of the recipes and the load table.

use std::collections::{BTreeMap, BTreeSet};

use ohl_core::units::Force;
use ohl_structures::StructureType;
use ohl_structures::structures::{set_from_v1, v1_point_label};
use serde::{Deserialize, Serialize};

use crate::parts::{LineForces, OwnLoads, Part};
use crate::recipe::{Direction, LineQuantity, LoadCaseRecipe, LoadRecipe, MODEL_CASE, Pick, Side};

/// A point of the placed structure as the line sees it: the sets and
/// phases hanging there.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct LinePoint {
    /// The point's label (a point or wire point of the structure).
    pub label: String,
    /// The sets hanging there.
    #[serde(default)]
    pub sets: Vec<u32>,
    /// Their phase labels.
    #[serde(default)]
    pub phases: Vec<String>,
    /// The jumpers with a load there (2026-12-28): of each, the sets at this
    /// structure whose wires it joins (empty: not known, as where it ends on
    /// taps). A wire set not strung has no jumper either.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub jumpers: Vec<Vec<u32>>,
    /// Those of `sets` where only a jumper ends, no section's wire.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub jumper_ends: Vec<u32>,
}

/// One value the line gives: at a point, or for a set (summed over the
/// sets at a point when the point has none of its own) — or, with both
/// (line-values file version 7), one set's part of a point's value: the
/// spans' pulls of that set at a point holding several sets
/// ([`LineValues::get_set`]).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LineValue {
    /// The line's load case.
    pub case: String,
    /// At this point…
    #[serde(default)]
    pub point: Option<String>,
    /// …or for this set; with a point: this set's part of the point's
    /// value (version 7).
    #[serde(default)]
    pub set: Option<u32>,
    /// What it is.
    pub quantity: LineQuantity,
    /// Its value, N (structure axes, vertical down).
    pub value: f64,
}

/// The wind on the structure's own body in one of the line's cases, as
/// the line's structure checks take it (`ohl_loads::LoadCase::
/// structure_wind`: the case's `[case.structure]` values, else its weather
/// case's pressure and its transverse factor).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CaseWind {
    /// The line's load case.
    pub case: String,
    /// Pressure, Pa, unfactored.
    pub pressure: f64,
    /// The factor on it.
    pub factor: f64,
    /// Where it blows: `-x` (from the right of the line) or `x` — across
    /// the line; with [`CaseWind::from_deg`] the across part of it.
    pub towards: Direction,
    /// The angle it comes from, degrees (0 from the right, 90 from ahead;
    /// version 5, a load case's direction on the structures); none: across
    /// the line, as `towards` says.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from_deg: Option<f64>,
    /// Where the values come from when the case gives its own for the
    /// structures (empty: the weather case's pressure, the transverse
    /// factor).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub origin: String,
}

impl CaseWind {
    /// The pressure of `quantity` (unfactored, or times the factor).
    pub fn pressure_of(&self, quantity: LineQuantity) -> f64 {
        if quantity == LineQuantity::StructureWindFactored {
            self.pressure * self.factor
        } else {
            self.pressure
        }
    }
}

/// The values the line gives at one placed structure (plain input; empty
/// for a structure opened on its own).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct LineValues {
    /// The points, with their sets and phases.
    #[serde(default)]
    pub points: Vec<LinePoint>,
    /// The values.
    #[serde(default)]
    pub values: Vec<LineValue>,
    /// (Since line-values file version 6 the values include the spans'
    /// pulls, [`LineQuantity::PULL_BACK`] and [`LineQuantity::PULL_AHEAD`],
    /// per point; none in older files. Version 7: at a point holding
    /// several sets, also each set's part of them — rows with the point
    /// and the set.)
    ///
    /// The wind on the structure's own body per line case (line-values
    /// file version 4; none in older files).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub structure_wind: Vec<CaseWind>,
    /// The moments the line's loads put on points of the structure
    /// (line-values file version 8, 2026-11-14): a **fixed post
    /// insulator**'s, its loads acting at its top and middle, and a
    /// jumper's on its clamp. Only points with a moment; none in older
    /// files.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub moments: Vec<PointMoments>,
    /// Per line case and point, the part of its forces (and moments) that is
    /// no wire's (line-values file version 20, 2026-12-28): a share of the
    /// values above, not added to them. An entry for every point with values,
    /// 0 where nothing hangs, so that none is an older file (or a string whose
    /// weight is not known).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub strings_alone: Vec<StringsAlone>,
}

/// What hangs at a point without the wires, in one line case
/// ([`LineValues::strings_alone`]): its strings, counterweights and posts,
/// their weight and the wind on them.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StringsAlone {
    /// The line's case.
    pub case: String,
    /// The point.
    pub point: String,
    /// Transverse, longitudinal, vertical (down), N, unfactored.
    pub force: [f64; 3],
    /// The moment of a fixed post's.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub moment: Option<PointMoments>,
}

/// The moments at one point in one line case ([`LineValues::moments`]):
/// structure axes (right, ahead, up), N·m, unfactored, split by the force
/// component causing them, so that a case's factors apply exactly.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PointMoments {
    /// The line's case.
    pub case: String,
    /// The point.
    pub point: String,
    /// Of the transverse forces (factored by the transverse factor).
    pub from_transverse: [f64; 3],
    /// Of the longitudinal forces.
    pub from_longitudinal: [f64; 3],
    /// Of the vertical forces.
    pub from_vertical: [f64; 3],
    /// Moments of their own (a jumper's on a post's clamp; factored by the
    /// largest of the three factors, on the safe side).
    #[serde(default)]
    pub couple: [f64; 3],
}

impl PointMoments {
    /// The moment with factors `f` (transverse, longitudinal, vertical).
    pub fn factored(&self, f: [f64; 3]) -> [f64; 3] {
        let largest = f[0].max(f[1]).max(f[2]);
        [0, 1, 2].map(|k| {
            f[0] * self.from_transverse[k]
                + f[1] * self.from_longitudinal[k]
                + f[2] * self.from_vertical[k]
                + largest * self.couple[k]
        })
    }
}

impl LineValues {
    /// The moment at point `label` in line case `case` with factors `f`
    /// ([`PointMoments::factored`]); zero where the line gives none.
    pub fn moment(&self, case: &str, label: &str, f: [f64; 3]) -> [f64; 3] {
        self.moments
            .iter()
            .filter(|m| m.case == case && m.point == label)
            .fold([0.0; 3], |a, m| {
                let x = m.factored(f);
                [a[0] + x[0], a[1] + x[1], a[2] + x[2]]
            })
    }

    /// What hangs at point `label` in line case `case` without the wires, as
    /// the values of that point; none: not sent.
    pub(crate) fn alone(&self, case: &str, label: &str) -> Option<Self> {
        let a = (self.strings_alone.iter()).find(|a| a.case == case && a.point == label)?;
        let quantities = [
            LineQuantity::Transverse,
            LineQuantity::Longitudinal,
            LineQuantity::Vertical,
        ];
        let value = |(quantity, value)| LineValue {
            case: a.case.clone(),
            point: Some(a.point.clone()),
            set: None,
            quantity,
            value,
        };
        Some(Self {
            values: quantities.into_iter().zip(a.force).map(value).collect(),
            moments: a.moment.iter().cloned().collect(),
            ..Self::default()
        })
    }

    /// The wind on the structure body in line case `case`, if the line
    /// gives it.
    pub fn structure_wind(&self, case: &str) -> Option<&CaseWind> {
        self.structure_wind.iter().find(|w| w.case == case)
    }

    /// Whether the values hold a set's part of a point's value (a row
    /// with a point and a set): what makes a line-values file version 7.
    pub fn has_set_parts(&self) -> bool {
        self.values
            .iter()
            .any(|v| v.point.is_some() && v.set.is_some())
    }

    /// The part of set `set` in the value of `quantity` in line case
    /// `case` at point `label` (line-values file version 7: the spans'
    /// pulls per set at a point holding several sets). None: not sent (an
    /// older file, or a point with one set — its value is the point's).
    pub fn get_set(
        &self,
        case: &str,
        label: &str,
        set: u32,
        quantity: LineQuantity,
    ) -> Option<f64> {
        self.values
            .iter()
            .find(|v| {
                v.case == case
                    && v.quantity == quantity
                    && v.point.as_deref() == Some(label)
                    && v.set == Some(set)
            })
            .map(|v| v.value)
    }

    /// The pull `quantity` of the wire of set `set` alone at point `label`:
    /// its part of the point's ([`LineValues::get_set`]); where the line
    /// has no other set at the point, the point's own. The structure can have
    /// more sets there than the line has wires: a strain type at the end of
    /// a line, wired to one side. None: not sent.
    pub fn pull_of_set(
        &self,
        case: &str,
        label: &str,
        set: u32,
        quantity: LineQuantity,
    ) -> Option<f64> {
        self.get_set(case, label, set, quantity).or_else(|| {
            (self.points.iter())
                .any(|p| p.label == label && p.sets == [set])
                .then(|| self.get(case, label, &[], quantity))?
        })
    }

    /// The value of `quantity` in line case `case` at point `label`
    /// carrying `sets`: the point's own (a row of the point without a
    /// set), else the sum over its sets (when every set has one).
    /// `tension_max` is also the larger of the back and ahead tensions.
    pub fn get(
        &self,
        case: &str,
        label: &str,
        sets: &[u32],
        quantity: LineQuantity,
    ) -> Option<f64> {
        let own = |q: LineQuantity| {
            self.values
                .iter()
                .find(|v| {
                    v.case == case
                        && v.quantity == q
                        && v.point.as_deref() == Some(label)
                        && v.set.is_none()
                })
                .map(|v| v.value)
                .or_else(|| {
                    if sets.is_empty() {
                        return None;
                    }
                    sets.iter()
                        .map(|s| {
                            self.values
                                .iter()
                                .find(|v| {
                                    v.case == case
                                        && v.quantity == q
                                        && v.point.is_none()
                                        && v.set == Some(*s)
                                })
                                .map(|v| v.value)
                        })
                        .sum::<Option<f64>>()
                })
        };
        own(quantity).or_else(|| {
            (quantity == LineQuantity::TensionMax).then(|| {
                [LineQuantity::TensionBack, LineQuantity::TensionAhead]
                    .into_iter()
                    .filter_map(own)
                    .map(f64::abs)
                    .reduce(f64::max)
            })?
        })
    }
}

/// A point of the structure that loads act at.
#[derive(Debug, Clone, PartialEq)]
pub struct Target {
    /// Label.
    pub label: String,
    /// The sets hanging there (through its strings).
    pub sets: Vec<u32>,
    /// The side its strain strings point to (none: suspension, or both).
    pub side: Option<Side>,
    /// The phases hanging there (from the line).
    pub phases: Vec<String>,
    /// The strings and wire points with a weight there (labels).
    pub bare: Vec<String>,
}

/// The points of `structure` loads act at: its points (version 2), wire
/// points no string ends at (a wire fixed to the structure) and version 1
/// attachment points; with the sets and phases `line` gives there.
pub fn targets(structure: &StructureType, line: &LineValues) -> Vec<Target> {
    let side_of = |a: f64, d: f64| {
        let c = d.to_radians().cos();
        (a > 45.0 && c.abs() > 1e-9).then_some(if c > 0.0 { Side::Ahead } else { Side::Back })
    };
    let mut out = Vec::new();
    for p in &structure.points {
        // The sets below it, through its strings.
        let mut sets = BTreeSet::new();
        let mut bare = Vec::new();
        let weighs = |w: Option<ohl_core::units::Force>| w.is_some_and(|w| w.si() > 0.0);
        let mut tops = vec![p.label.as_str()];
        let mut seen = BTreeSet::new();
        while let Some(top) = tops.pop() {
            if !seen.insert(top) {
                continue;
            }
            for s in structure.strings.iter().filter(|s| s.top == top) {
                if weighs(s.weight) {
                    bare.push(s.label.clone());
                }
                if let Some(w) = structure.wires.iter().find(|w| w.label == s.wire) {
                    if weighs(w.weight) && !bare.contains(&w.label) {
                        bare.push(w.label.clone());
                    }
                    sets.extend(w.set);
                    tops.push(&w.label);
                }
            }
        }
        let sides: BTreeSet<_> = structure
            .strings
            .iter()
            .filter(|s| s.top == p.label && s.strain)
            .filter_map(|s| {
                let (a, d) = s.angles();
                side_of(a, d)
            })
            .map(Side::as_str)
            .collect();
        let side = match sides.iter().next() {
            Some(&"ahead") if sides.len() == 1 => Some(Side::Ahead),
            Some(&"back") if sides.len() == 1 => Some(Side::Back),
            _ => None,
        };
        out.push(Target {
            label: p.label.clone(),
            sets: sets.into_iter().collect(),
            side,
            phases: Vec::new(),
            bare,
        });
    }
    for w in &structure.wires {
        if !structure.strings.iter().any(|s| s.wire == w.label) {
            out.push(Target {
                label: w.label.clone(),
                sets: w.set.into_iter().collect(),
                side: None,
                phases: Vec::new(),
                bare: (w.weight.is_some_and(|w| w.si() > 0.0))
                    .then(|| w.label.clone())
                    .into_iter()
                    .collect(),
            });
        }
    }
    for a in &structure.attachments {
        let side = a.side.map(|s| match s {
            ohl_structures::structures::Side::Ahead => Side::Ahead,
            ohl_structures::structures::Side::Back => Side::Back,
        });
        out.push(Target {
            label: v1_point_label(a),
            sets: vec![set_from_v1(a.set, a.phase)],
            side,
            phases: Vec::new(),
            bare: Vec::new(),
        });
    }
    for t in &mut out {
        for p in line.points.iter().filter(|p| p.label == t.label) {
            for s in &p.sets {
                if !t.sets.contains(s) {
                    t.sets.push(*s);
                }
            }
            for ph in &p.phases {
                if !t.phases.contains(ph) {
                    t.phases.push(ph.clone());
                }
            }
        }
        t.sets.sort_unstable();
    }
    out
}

/// What a row of the load table is at.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum At {
    /// A point or wire point of the structure.
    Point,
    /// A member (a surface load, its total).
    Member,
    /// A joint (`[[load]]` of the model case).
    Joint,
}

impl At {
    /// The name in files.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Point => "point",
            Self::Member => "member",
            Self::Joint => "joint",
        }
    }

    /// From its name in files.
    pub fn parse(s: &str) -> Option<Self> {
        [Self::Point, Self::Member, Self::Joint]
            .into_iter()
            .find(|a| a.as_str() == s)
    }
}

/// Where a row's value comes from: the part of the case that made it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Source {
    /// A value or pressure given in an older load of the recipe.
    Recipe,
    /// A value of the line: an older load taking one, or the case's line
    /// forces.
    Line,
    /// The wind on the body (`[[load_case.structure.wind]]`).
    Wind,
    /// Ice or another weight on members (`[[load_case.structure.ice]]`).
    Ice,
    /// A point load (`[[load_case.structure.point]]`).
    Point,
    /// Snow on members (`[[load_case.structure.snow]]`).
    Snow,
    /// Typed (over an evaluated value, or a row of its own; `[[load]]`).
    Typed,
}

impl Source {
    /// Every source.
    pub const ALL: [Self; 7] = [
        Self::Recipe,
        Self::Line,
        Self::Wind,
        Self::Ice,
        Self::Point,
        Self::Snow,
        Self::Typed,
    ];

    /// The name in files.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Recipe => "recipe",
            Self::Line => "line",
            Self::Wind => "wind",
            Self::Ice => "ice",
            Self::Point => "point",
            Self::Snow => "snow",
            Self::Typed => "typed",
        }
    }

    /// From its name in files.
    pub fn parse(s: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|a| a.as_str() == s)
    }
}

/// One row of the load table: one load of a case at one point (or member,
/// or joint).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LoadRow {
    /// The load case.
    pub case: String,
    /// The recipe's load, from 1 (none: a typed row of its own): an older
    /// load 1 to 999, a part's item from its block (line forces 1001…,
    /// wind 2001…, ice 3001…, point loads 4001…: [`Part`]).
    pub load: Option<usize>,
    /// What it is at.
    pub at: At,
    /// The point's label, member's or joint's id (empty: the load selects
    /// nothing).
    pub label: String,
    /// Transverse (right), longitudinal (ahead), vertical (down), N.
    pub force: [f64; 3],
    /// Where the value comes from.
    pub source: Source,
    /// Typed over an evaluated value: the evaluated one.
    pub evaluated: Option<[f64; 3]>,
    /// Why there is no value ("no line value", "no area", …); the force
    /// is then 0.
    pub missing: Option<String>,
    /// A note.
    pub note: String,
    /// A surface load: the member's area it acted on, m².
    #[serde(default)]
    pub area: Option<f64>,
    /// A moment at the point, structure axes (right, ahead, up), N·m
    /// (2026-11-14: a fixed post insulator's, sent by the line,
    /// [`LineValues::moments`]); not typed over.
    #[serde(default, skip_serializing_if = "is_zero3")]
    pub moment: [f64; 3],
}

fn is_zero3(m: &[f64; 3]) -> bool {
    *m == [0.0; 3]
}

impl LoadRow {
    pub(crate) fn new(case: &str, load: Option<usize>, at: At, label: &str) -> Self {
        Self {
            case: case.to_owned(),
            load,
            at,
            label: label.to_owned(),
            force: [0.0; 3],
            source: Source::Recipe,
            evaluated: None,
            missing: None,
            note: String::new(),
            area: None,
            moment: [0.0; 3],
        }
    }

    pub(crate) fn missing(mut self, why: String) -> Self {
        self.missing = Some(why);
        self
    }
}

/// A value typed over the table: replaces the row of the same case, load
/// and place, or is a row of its own.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Override {
    /// The load case.
    pub case: String,
    /// The recipe's load, from 1 (none: a row of its own).
    pub load: Option<usize>,
    /// What it is at.
    pub at: At,
    /// Label or id.
    pub label: String,
    /// Transverse, longitudinal, vertical (down), N.
    pub force: [f64; 3],
}

impl Override {
    /// The override of a row: its place and force.
    pub fn of(r: &LoadRow) -> Self {
        Self {
            case: r.case.clone(),
            load: r.load,
            at: r.at,
            label: r.label.clone(),
            force: r.force,
        }
    }

    /// Whether it is typed over `r` (same case, load and place).
    pub fn is_over(&self, r: &LoadRow) -> bool {
        self.case == r.case && self.load == r.load && self.at == r.at && self.label == r.label
    }

    /// The overrides as a table of typed rows (to keep them as CSV).
    pub fn table(overrides: &[Override]) -> LoadTable {
        let mut t = LoadTable::default();
        t.apply(overrides);
        t
    }
}

/// The loads of a structure: per case, per point (or member, or joint).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct LoadTable {
    /// Rows, by case and load.
    pub rows: Vec<LoadRow>,
}

impl LoadTable {
    /// The rows of one case.
    pub fn case<'a>(&'a self, name: &'a str) -> impl Iterator<Item = &'a LoadRow> + 'a {
        self.rows.iter().filter(move |r| r.case == name)
    }

    /// The cases, in table order.
    pub fn cases(&self) -> Vec<&str> {
        let mut out: Vec<&str> = Vec::new();
        for r in &self.rows {
            if !out.contains(&r.case.as_str()) {
                out.push(&r.case);
            }
        }
        out
    }

    /// Rows without a value.
    pub fn missing(&self) -> impl Iterator<Item = &LoadRow> {
        self.rows.iter().filter(|r| r.missing.is_some())
    }

    /// The sum per case and place: (case, at, label) → force.
    pub fn totals(&self) -> BTreeMap<(String, At, String), [f64; 3]> {
        let mut out: BTreeMap<(String, At, String), [f64; 3]> = BTreeMap::new();
        for r in self.rows.iter().filter(|r| r.missing.is_none()) {
            let e = out
                .entry((r.case.clone(), r.at, r.label.clone()))
                .or_default();
            for (sum, f) in e.iter_mut().zip(r.force) {
                *sum += f;
            }
        }
        out
    }

    /// Types values over the table: each replaces its row (the evaluated
    /// value kept, the row marked typed), or is added as a row of its own.
    pub fn apply(&mut self, overrides: &[Override]) {
        for o in overrides {
            let found = self.rows.iter_mut().find(|r| {
                r.case == o.case && r.load == o.load && r.at == o.at && r.label == o.label
            });
            match found {
                Some(r) => {
                    if r.source != Source::Typed && r.missing.is_none() {
                        r.evaluated = Some(r.force);
                    }
                    r.force = o.force;
                    r.source = Source::Typed;
                    r.missing = None;
                }
                None => {
                    let mut r = LoadRow::new(&o.case, o.load, o.at, &o.label);
                    r.force = o.force;
                    r.source = Source::Typed;
                    self.rows.push(r);
                }
            }
        }
    }

    /// [`LoadTable::apply`] of the overrides that land (2026-11-14): those
    /// typed over a row of this table, and those of a case of
    /// `typed_cases` (cases made to hold typed values: a load case with no
    /// load of its own). The others — typed over a row no longer there, a
    /// case renamed or gone since — are not applied and are returned, in
    /// their order: shown apart, to be moved to the case they belonged to,
    /// never run as a case of their own (before, such a value became a
    /// case holding that one row while the real case ran without it: not
    /// on the safe side).
    pub fn apply_landing(&mut self, overrides: &[Override], typed_cases: &[&str]) -> Vec<Override> {
        let (land, stray): (Vec<Override>, Vec<Override>) =
            overrides.iter().cloned().partition(|o| {
                typed_cases.contains(&o.case.as_str()) || self.rows.iter().any(|r| o.is_over(r))
            });
        self.apply(&land);
        stray
    }

    /// What this table (read back, e.g. from CSV) types over `evaluated`:
    /// its rows with a value that `evaluated` has not (another value, a
    /// row it lacks, a value where it has none, or a row typed there and
    /// not here). `evaluated.apply` of them gives this table again.
    pub fn overrides_over(&self, evaluated: &LoadTable) -> Vec<Override> {
        let same = |a: [f64; 3], b: [f64; 3]| {
            a.iter()
                .zip(b)
                .all(|(x, y)| (x - y).abs() <= 1e-9 * x.abs().max(y.abs()).max(1.0))
        };
        self.rows
            .iter()
            .filter(|r| r.missing.is_none())
            .filter(|r| {
                let e = evaluated.rows.iter().find(|e| {
                    e.case == r.case && e.load == r.load && e.at == r.at && e.label == r.label
                });
                !e.is_some_and(|e| {
                    e.missing.is_none()
                        && same(e.force, r.force)
                        && (r.source != Source::Typed || e.source == Source::Typed)
                })
            })
            .map(Override::of)
            .collect()
    }

    /// The typed rows, as overrides (to keep with the placed structure).
    pub fn overrides(&self) -> Vec<Override> {
        self.rows
            .iter()
            .filter(|r| r.source == Source::Typed && r.case != MODEL_CASE)
            .map(Override::of)
            .collect()
    }
}

/// The members of the structure as the loads on them need them (from the
/// section library and the structure's finite-element model:
/// `ohl-structure-link`): the area a pressure meets, the member wind of
/// the wind on the body, a member's outline and length for its ice. What
/// is not known gives the row's "missing" (why).
pub trait MemberAreas {
    /// The area of member `id`, if known.
    fn area(&self, id: &str) -> Option<f64>;

    /// The area of member `id` a pressure acting in `direction` meets, or
    /// why there is none (the row's "missing", starting "no area"). By
    /// default [`MemberAreas::area`], whatever the direction.
    fn area_along(&self, id: &str, direction: Direction) -> Result<f64, String> {
        let _ = direction;
        self.area(id).ok_or_else(|| "no area".to_owned())
    }

    /// The members' ids (none: not known here, the structure's own
    /// members are taken).
    fn member_ids(&self) -> Option<Vec<String>> {
        None
    }

    /// The wind of `pressure` (Pa, factored) blowing towards `towards`
    /// (a unit vector, table axes: vertical down) on every member: the
    /// member wind of the line's own structure checks (faces, solidity,
    /// shielding with the section library's wind factors), each member
    /// `widened(id)` m wider (iced). Per member its force (table axes) or
    /// why it has none, and what was applied in words.
    fn member_wind(
        &self,
        pressure: f64,
        towards: [f64; 3],
        widened: &dyn Fn(&str) -> f64,
    ) -> Result<BodyWind, String> {
        let _ = (pressure, towards, widened);
        Err(
            "no member wind: the structure's model and cross-section library are not known here"
                .into(),
        )
    }

    /// The wind of a pressure that includes the body's shape
    /// ([`ShapeWind`]): on every member its pressure × the area the member
    /// (`widened(id)` m wider, iced) shows to the wind, along the wind.
    fn shape_wind(
        &self,
        wind: &ShapeWind,
        widened: &dyn Fn(&str) -> f64,
    ) -> Result<BodyWind, String> {
        let _ = (wind, widened);
        Err(
            "no member wind: the structure's model and cross-section library are not known here"
                .into(),
        )
    }

    /// The perimeter of member `id`'s outline (the profile's outer edge,
    /// an angle's inside faces too), m, or why it is not known.
    fn perimeter(&self, id: &str) -> Result<f64, String> {
        let _ = id;
        Err("no outline: the cross-section library is not known here".into())
    }

    /// The length of member `id`, m, or why it is not known.
    fn length(&self, id: &str) -> Result<f64, String> {
        let _ = id;
        Err("no length: the structure's model is not known here".into())
    }

    /// The plan of member `id`, m²: its width seen from above times its
    /// length projected on the ground (a vertical member 0), or why it is
    /// not known — what snow lies on.
    fn plan_area(&self, id: &str) -> Result<f64, String> {
        let _ = id;
        Err("no plan: the structure's model is not known here".into())
    }
}

/// A wind on the body whose pressure includes the body's shape
/// ([`crate::BodyWindLoad::includes_shape`]), its pressures times its
/// factor.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ShapeWind {
    /// The pressure, Pa.
    pub pressure: f64,
    /// Where it blows: a unit vector, table axes (vertical down).
    pub towards: [f64; 3],
    /// The factor on a wall in the lee of another.
    pub lee: f64,
    /// Above this height over the structure's place, m, this pressure, Pa.
    pub above: Option<(f64, f64)>,
}

impl ShapeWind {
    /// Wind `w` of pressure `pressure` (unfactored, Pa).
    pub fn of(w: &crate::BodyWindLoad, pressure: f64) -> Self {
        Self {
            pressure: pressure * w.factor,
            towards: w.from.towards(),
            lee: w.lee,
            above: w.above.map(|a| (a.height, a.pressure * w.factor)),
        }
    }
}

/// The wind on the body's members ([`MemberAreas::member_wind`]).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct BodyWind {
    /// Per member (id): its force (transverse, longitudinal, vertical
    /// down), N, or why it has none.
    pub members: Vec<(String, Result<[f64; 3], String>)>,
    /// Per joint (id) loads not on a member: the gusset plates' wind
    /// (transverse, longitudinal, vertical down), N.
    pub joints: Vec<(String, [f64; 3])>,
    /// What was applied (drag factors, shielding), in words.
    pub notes: Vec<String>,
}

/// No areas known: surface loads give rows marked "no area".
pub struct NoAreas;

impl MemberAreas for NoAreas {
    fn area(&self, _: &str) -> Option<f64> {
        None
    }
}

impl<F: Fn(&str) -> Option<f64>> MemberAreas for F {
    fn area(&self, id: &str) -> Option<f64> {
        self(id)
    }
}

/// The load table of `structure` from its recipes and the line's values
/// (no member areas: surface loads are marked "no area"). The structure's
/// `[[load]]` tables come last, as case `model`.
pub fn evaluate(
    recipes: &[LoadCaseRecipe],
    structure: &StructureType,
    line: &LineValues,
) -> LoadTable {
    evaluate_with_areas(recipes, structure, line, &NoAreas)
}

/// [`evaluate`] with the members' areas.
pub fn evaluate_with_areas(
    recipes: &[LoadCaseRecipe],
    structure: &StructureType,
    line: &LineValues,
    areas: &dyn MemberAreas,
) -> LoadTable {
    let targets = targets(structure, line);
    let mut rows = Vec::new();
    for case in recipes {
        for (k, load) in case.loads.iter().enumerate() {
            let number = Some(k + 1);
            if let Some(members) = &load.members {
                rows.extend(surface_rows(
                    case, number, load, members, structure, line, areas,
                ));
            } else {
                rows.extend(point_rows(case, number, load, &targets, line));
            }
        }
        rows.extend(part_rows(case, structure, &targets, line, areas));
    }
    if !structure.loads.is_empty() && !recipes.iter().any(|c| c.name == MODEL_CASE) {
        match model_rows(structure) {
            Ok(r) => rows.extend(r),
            Err(e) => rows.push(LoadRow::new(MODEL_CASE, None, At::Joint, "").missing(e)),
        }
    }
    LoadTable { rows }
}

/// The pressure a load of `case` takes from the line (`structure_wind`,
/// `structure_wind_factored`): the line case's ([`CaseWind`]) and its
/// direction (the load's own, else the wind's). None: the load takes no
/// pressure from the line; Err: the line gives none (why, as a row's
/// "missing").
pub fn line_pressure(
    case: &LoadCaseRecipe,
    load: &LoadRecipe,
    line: &LineValues,
) -> Option<Result<(f64, Direction, String), String>> {
    let q = load.what.filter(|q| q.is_pressure())?;
    let Some(lc) = load.line_case.as_ref().or(case.line_case.as_ref()) else {
        return Some(Err(format!(
            "no line value: {} (no line case named)",
            q.as_str()
        )));
    };
    Some(match line.structure_wind(lc) {
        Some(w) => Ok((
            w.pressure_of(q),
            load.direction.unwrap_or(w.towards),
            w.origin.clone(),
        )),
        None => Err(format!("no line value: {} in \"{lc}\"", q.as_str())),
    })
}

/// `recipes` with every pressure the line gives (`structure_wind`,
/// `structure_wind_factored`, [`line_pressure`]) written as the load's
/// own `pressure` and `direction`, and every body wind's `pressure_of` as
/// its `pressure` (the line result's weather case's, unfactored), for
/// what reads pressures from the recipes (the run on an extension, the
/// pole's wind); a load the line gives no value for is left as it is (no
/// pressure).
pub fn resolve_line_pressures(
    recipes: &[LoadCaseRecipe],
    line: &LineValues,
) -> Vec<LoadCaseRecipe> {
    recipes
        .iter()
        .map(|c| {
            let mut c = c.clone();
            let loads = c
                .loads
                .iter()
                .map(|l| match line_pressure(&c, l, line) {
                    Some(Ok((p, d, _))) => LoadRecipe {
                        what: None,
                        pressure: Some(p),
                        direction: Some(d),
                        ..l.clone()
                    },
                    _ => l.clone(),
                })
                .collect();
            c.loads = loads;
            if let Some(s) = &mut c.structure {
                for w in &mut s.wind {
                    if let Some(r) = &w.pressure_of
                        && let Some(cw) = line.structure_wind(r)
                    {
                        w.pressure = Some(cw.pressure);
                        w.pressure_of = None;
                    }
                }
            }
            c
        })
        .collect()
}

/// The rows of case `case`'s parts, after its older loads: its line
/// forces, the wind on its body, its ice, its point loads, each numbered
/// in its part's block ([`Part`]). The self weight has no rows: the solve
/// puts it on the members (each member's weight × its dead-load factor ×
/// [`LoadCaseRecipe::self_weight_factor`]), as before.
fn part_rows(
    case: &LoadCaseRecipe,
    structure: &StructureType,
    targets: &[Target],
    line: &LineValues,
    areas: &dyn MemberAreas,
) -> Vec<LoadRow> {
    let mut rows = Vec::new();
    for (k, l) in case.line.iter().enumerate() {
        rows.extend(line_force_rows(
            case,
            Part::Line.number(k),
            l,
            targets,
            line,
        ));
    }
    rows.extend(crate::bare_points::rows(case, targets, line));
    crate::bare_points::mark_shared(case, &mut rows, targets, line);
    let Some(own) = &case.structure else {
        return rows;
    };
    let ids: Vec<String> = areas
        .member_ids()
        .unwrap_or_else(|| structure.members.iter().map(|m| m.id.clone()).collect());
    // A pole without members: its wind and ice are on its shaft.
    let pole_only = ids.is_empty() && structure.pole.is_some();
    for (k, w) in own.wind.iter().enumerate() {
        let number = Some(Part::Wind.number(k));
        let text = crate::parts::wind_text(w);
        let missing = |why: String| {
            let mut r = LoadRow::new(&case.name, number, At::Member, "").missing(why);
            r.source = Source::Wind;
            r.note.clone_from(&text);
            r
        };
        let pressure = match (w.pressure, &w.pressure_of) {
            (Some(p), _) => p,
            (None, Some(r)) => match line.structure_wind(r) {
                Some(cw) => cw.pressure,
                None => {
                    rows.push(missing(format!(
                        "no line value: the wind pressure of \"{r}\""
                    )));
                    continue;
                }
            },
            (None, None) => continue,
        };
        if pole_only {
            rows.push(on_the_pole(case, number, Source::Wind, &text));
            continue;
        }
        let widened = |id: &str| own.widening(id);
        let body = if w.includes_shape {
            areas.shape_wind(&ShapeWind::of(w, pressure), &widened)
        } else {
            areas.member_wind(pressure * w.factor, w.from.towards(), &widened)
        };
        match body {
            Err(why) => rows.push(missing(why)),
            Ok(body) => {
                for (n, (id, f)) in body.members.into_iter().enumerate() {
                    let mut note = text.clone();
                    let wider = own.widening(&id);
                    if wider > 0.0 {
                        note.push_str(&format!(
                            "; iced: {:.0} mm wider for the wind",
                            wider * 1000.0
                        ));
                    }
                    if n == 0 && !body.notes.is_empty() {
                        note.push_str("; ");
                        note.push_str(&body.notes.join("; "));
                    }
                    let row = LoadRow {
                        source: Source::Wind,
                        note,
                        ..LoadRow::new(&case.name, number, At::Member, &id)
                    };
                    rows.push(match f {
                        Ok(f) => LoadRow { force: f, ..row },
                        Err(why) => row.missing(why),
                    });
                }
                for (id, f) in body.joints {
                    rows.push(LoadRow {
                        source: Source::Wind,
                        note: format!("{text}; gusset plates"),
                        force: f,
                        ..LoadRow::new(&case.name, number, At::Joint, &id)
                    });
                }
            }
        }
    }
    for (k, ice) in own.ice.iter().enumerate() {
        let number = Some(Part::Ice.number(k));
        let mut text = crate::parts::ice_text(ice);
        if let Some(why) = ice.density_warning() {
            text.push_str("; ");
            text.push_str(&why);
        }
        if pole_only {
            rows.push(on_the_pole(case, number, Source::Ice, &text));
            continue;
        }
        let chosen: Vec<&str> = match &ice.members {
            Pick::All => ids.iter().map(String::as_str).collect(),
            Pick::These(v) => v.iter().map(String::as_str).collect(),
        };
        if chosen.is_empty() {
            let mut r = LoadRow::new(&case.name, number, At::Member, "")
                .missing("selects no member".into());
            r.source = Source::Ice;
            rows.push(r);
        }
        for id in chosen {
            let row = LoadRow {
                source: Source::Ice,
                note: text.clone(),
                ..LoadRow::new(&case.name, number, At::Member, id)
            };
            if !ids.iter().any(|m| m == id) {
                rows.push(row.missing(format!("no member \"{id}\"")));
                continue;
            }
            let perimeter = if ice.thickness.is_some() {
                match areas.perimeter(id) {
                    Ok(p) => Some(p),
                    Err(why) => {
                        rows.push(row.missing(why));
                        continue;
                    }
                }
            } else {
                None
            };
            let weight = match (ice.weight_per_metre(perimeter), areas.length(id)) {
                (Ok(w), Ok(len)) => w * len * ice.factor,
                (Err(why), _) | (_, Err(why)) => {
                    rows.push(row.missing(why));
                    continue;
                }
            };
            rows.push(LoadRow {
                force: [0.0, 0.0, weight],
                ..row
            });
        }
    }
    for (k, snow) in own.snow.iter().enumerate() {
        let number = Some(Part::Snow.number(k));
        // On each member's plan only (2026-11-08: said not on the safe
        // side).
        let text = format!(
            "{}; NOT ON THE SAFE SIDE: {}",
            crate::parts::snow_text(snow),
            ohl_structures::SNOW_BRIDGING
        );
        for id in ids.iter().filter(|id| snow.on(id)) {
            let row = LoadRow {
                source: Source::Snow,
                note: text.clone(),
                ..LoadRow::new(&case.name, number, At::Member, id)
            };
            match areas.plan_area(id) {
                Ok(a) => rows.push(LoadRow {
                    force: [0.0, 0.0, snow.load * a * snow.factor],
                    ..row
                }),
                Err(why) => rows.push(row.missing(why)),
            }
        }
    }
    for (k, p) in own.point.iter().enumerate() {
        let number = Some(Part::Point.number(k));
        for mut r in point_rows(case, number, &p.as_load(), targets, line) {
            r.source = Source::Point;
            if r.note.is_empty() {
                r.note = crate::parts::point_text(p);
            }
            rows.push(r);
        }
    }
    rows
}

/// The rows of one line forces table (`number`: its row number): per
/// point carrying a wire (a set) or given a value by the line in its
/// result (only those of its sets when it names some), the line's
/// transverse, longitudinal and vertical forces, each × its factor —
/// with `back` or `ahead` given, less the part of the spans' pull not
/// taken ([`span_share_off`]), noted as a load assumption not on the safe
/// side; a
/// point turned off (`off`) keeps its row with no force, noted "off" (a
/// value typed over it stays on the same row whether it is off or on).
fn line_force_rows(
    case: &LoadCaseRecipe,
    number: usize,
    l: &LineForces,
    targets: &[Target],
    line: &LineValues,
) -> Vec<LoadRow> {
    let number = Some(number);
    let text = crate::parts::line_forces_text(l);
    let given_at = |label: &str| {
        line.values
            .iter()
            .any(|v| v.case == l.result && v.point.as_deref() == Some(label))
    };
    let chosen: Vec<&Target> = targets
        .iter()
        .filter(|t| !t.sets.is_empty() || given_at(&t.label))
        .filter(|t| l.sets.is_empty() || t.sets.iter().any(|s| l.sets.contains(s)))
        .collect();
    let mut rows = Vec::new();
    for o in &l.off {
        if !targets.iter().any(|t| &t.label == o) {
            let mut r = LoadRow::new(&case.name, number, At::Point, o)
                .missing(format!("off: no point \"{o}\" in the structure"));
            r.source = Source::Line;
            rows.push(r);
        }
    }
    // (On the first line forces' rows only: said once.)
    if number == Some(Part::Line.number(0)) {
        for why in crate::pulls::not_there(&case.pulls, &case.line, targets, line) {
            let mut r = LoadRow::new(&case.name, number, At::Point, "").missing(why);
            r.source = Source::Line;
            rows.push(r);
        }
    }
    // A wire of the placed structure's own that its type does not have: the
    // line loads it, nothing here takes the load.
    for p in &line.points {
        if targets.iter().any(|t| t.label == p.label)
            || !(l.sets.is_empty() || p.sets.iter().any(|s| l.sets.contains(s)))
        {
            continue;
        }
        let loaded = [
            LineQuantity::Transverse,
            LineQuantity::Longitudinal,
            LineQuantity::Vertical,
        ]
        .into_iter()
        .any(|q| (line.get(&l.result, &p.label, &p.sets, q)).is_some_and(|v| v != 0.0));
        if loaded {
            let why = if p.sets.is_empty() {
                crate::bare_points::not_in_the_structure(&p.label)
            } else {
                format!(
                    "the line has a wire at {} (set {}), the structure file no such point: its \
                     forces are left out; give the structure type the point",
                    p.label,
                    set_list(p.sets.iter().copied())
                )
            };
            let mut r = LoadRow::new(&case.name, number, At::Point, &p.label).missing(why);
            r.source = Source::Line;
            rows.push(r);
        }
    }
    if chosen.is_empty() {
        let mut r =
            LoadRow::new(&case.name, number, At::Point, "").missing("selects no point".into());
        r.source = Source::Line;
        rows.push(r);
    }
    for t in chosen {
        rows.push(line_force_row(case, number, l, &text, t, targets, line));
    }
    rows
}

/// The row of line forces `l` (in words `text`) at point `t`.
pub(crate) fn line_force_row(
    case: &LoadCaseRecipe,
    number: Option<usize>,
    l: &LineForces,
    text: &str,
    t: &Target,
    targets: &[Target],
    line: &LineValues,
) -> LoadRow {
    let quantities = [
        LineQuantity::Transverse,
        LineQuantity::Longitudinal,
        LineQuantity::Vertical,
    ];
    let mut row = LoadRow {
        source: Source::Line,
        note: text.to_owned(),
        ..LoadRow::new(&case.name, number, At::Point, &t.label)
    };
    if l.off.contains(&t.label) {
        row.note = format!("off: {}'s line forces left out", t.label);
        return row;
    }
    let values = quantities.map(|q| line.get(&l.result, &t.label, &t.sets, q));
    if values.iter().any(Option::is_none) {
        let lacking: Vec<&str> = quantities
            .iter()
            .zip(values)
            .filter(|(_, v)| v.is_none())
            .map(|(q, _)| q.as_str())
            .collect();
        return row.missing(format!(
            "no line value: {} in \"{}\"",
            lacking.join(", "),
            l.result
        ));
    }
    let mut sent = values.map(Option::unwrap_or_default);
    if l.scales_span_pull() {
        // Said on every row of such a table (2026-11-10).
        row.note = format!(
            "{text}; NOT ON THE SAFE SIDE: {}",
            crate::parts::SPAN_SHARE_ASSUMPTION
        );
        // Some sets of the point only (2026-11-11): named.
        if let Some(scaled) = scaled_sets(l, t) {
            row.note.push_str(&format!(
                "; only the pulls of set(s) {} scaled (the point also holds set(s) {}, \
                 taken as solved)",
                set_list(scaled.iter().copied()),
                set_list(t.sets.iter().copied().filter(|s| !scaled.contains(s)))
            ));
        }
        match span_share_off(l, t, line) {
            Ok(off) => {
                sent[0] -= off[0];
                sent[1] -= off[1];
            }
            Err(why) => return row.missing(why),
        }
    }
    // The wires' own pulls (`[[load_case.pull]]`, 2026-12-22).
    let changed = crate::pulls::change_at(&case.pulls, l, t, targets, line);
    let pulls_changed = matches!(&changed, Some(Ok((_, note))) if !note.is_empty());
    match changed {
        None => {}
        Some(Ok((add, note))) => {
            sent[0] += add[0];
            sent[1] += add[1];
            if !note.is_empty() {
                row.note.push_str("; ");
                row.note.push_str(&note);
            }
        }
        Some(Err(why)) => return row.missing(why),
    }
    let f = l.factors();
    row.force = [0, 1, 2].map(|k| sent[k] * f[k]);
    // A fixed post's moment (2026-11-14), its components factored
    // like the forces causing them; a share of the spans' pull does
    // not scale it (from the whole pulls).
    row.moment = line.moment(&l.result, &t.label, f);
    if row.moment != [0.0; 3] {
        let m = row.moment.map(|x| x / 1000.0);
        row.note.push_str(&format!(
            "; a post insulator's moment ({:.2}, {:.2}, {:.2}) kN m",
            m[0], m[1], m[2]
        ));
    }
    if row.moment != [0.0; 3] && (l.scales_span_pull() || pulls_changed) {
        row.note.push_str(
            "; the post's moment from the whole pulls (not scaled: on the safe side only \
             for back and ahead of 100 % or less)",
        );
    }
    row
}

/// Sets as a note lists them: `1, 2`.
fn set_list(sets: impl Iterator<Item = u32>) -> String {
    sets.map(|s| s.to_string()).collect::<Vec<_>>().join(", ")
}

/// The sets of point `t` whose pulls line forces `l` scale, when they
/// are **some of its sets only**: `l.sets` given and the point holding
/// sets outside them. None: every set of the point (no `sets`, or `sets`
/// covering the point's) — the point's own pulls are scaled.
fn scaled_sets(l: &LineForces, t: &Target) -> Option<Vec<u32>> {
    if l.sets.is_empty() || t.sets.iter().all(|s| l.sets.contains(s)) {
        return None;
    }
    Some(
        t.sets
            .iter()
            .copied()
            .filter(|s| l.sets.contains(s))
            .collect(),
    )
}

/// What line forces `l` take off the force sent at point `t` (transverse,
/// longitudinal; N, before the factors): (1 − back/100) of the back
/// spans' pull and (1 − ahead/100) of the ahead spans' — the line's
/// values there ([`LineQuantity::PULL_BACK`], [`LineQuantity::PULL_AHEAD`];
/// the point's own, else the sum over its sets). A side at 100 % (or not
/// given) takes nothing off and needs no pull.
///
/// A point holding sets outside `l.sets` (2026-11-11; [`scaled_sets`]):
/// only the pulls of the sets named are scaled — the sum over them of
/// each set's part ([`LineValues::pull_of_set`], line values of version 7);
/// the other sets' pulls stay as solved.
///
/// Err: the line did not send the pulls needed (older line values, a
/// structure opened on its own) — the row's "missing", never the unscaled
/// force, and never the whole point's pull in place of some sets'.
fn span_share_off(l: &LineForces, t: &Target, line: &LineValues) -> Result<[f64; 2], String> {
    let some_sets = scaled_sets(l, t);
    let pull = |q: LineQuantity| -> Option<f64> {
        match &some_sets {
            None => line.get(&l.result, &t.label, &t.sets, q),
            Some(sets) => sets
                .iter()
                .map(|s| line.pull_of_set(&l.result, &t.label, *s, q))
                .sum(),
        }
    };
    let mut off = [0.0; 2];
    let mut lacking: Vec<&str> = Vec::new();
    let sides = [LineQuantity::PULL_BACK, LineQuantity::PULL_AHEAD];
    for (share, quantities) in l.span_reductions().into_iter().zip(sides) {
        if share == 0.0 {
            continue;
        }
        for (k, q) in quantities.into_iter().enumerate() {
            match pull(q) {
                Some(pull) => off[k] += share * pull,
                None => lacking.push(q.as_str()),
            }
        }
    }
    if lacking.is_empty() {
        return Ok(off);
    }
    Err(match &some_sets {
        None => format!(
            "no line value: {} in \"{}\" (the line did not send the spans' pulls the back/ahead \
             shares need: line values of version 6, from OHL-Design)",
            lacking.join(", "),
            l.result
        ),
        Some(sets) => format!(
            "no line value: {} of set(s) {} in \"{}\" (the point holds other sets too: scaling \
             some sets' pulls needs the pulls per set — line values of version 7, from \
             OHL-Design)",
            lacking.join(", "),
            set_list(sets.iter().copied()),
            l.result
        ),
    })
}

/// Whether case `case`'s loads on the structure itself include any (a
/// body wind, ice), for what builds the members' model only when needed.
pub fn needs_members(case: &LoadCaseRecipe) -> bool {
    case.loads.iter().any(|l| l.members.is_some())
        || case.structure.as_ref().is_some_and(|s: &OwnLoads| {
            !s.wind.is_empty() || !s.ice.is_empty() || !s.snow.is_empty()
        })
}

/// The row of a load of case `case` that is on the shaft of a structure
/// that is a pole without members (its wind, its ice; 2026-12-21): it says
/// so and has no force of its own here, the pole check works it out at
/// every height — before, a row without a value ("selects no member").
fn on_the_pole(
    case: &LoadCaseRecipe,
    number: Option<usize>,
    source: Source,
    what: &str,
) -> LoadRow {
    LoadRow {
        source,
        note: format!("{what}; on the pole's shaft: worked out by the pole check, no value here"),
        ..LoadRow::new(&case.name, number, At::Member, "")
    }
}

fn surface_rows(
    case: &LoadCaseRecipe,
    number: Option<usize>,
    load: &LoadRecipe,
    members: &Pick,
    structure: &StructureType,
    line: &LineValues,
    areas: &dyn MemberAreas,
) -> Vec<LoadRow> {
    let ids: Vec<&str> = match members {
        Pick::All => structure.members.iter().map(|m| m.id.as_str()).collect(),
        Pick::These(v) => v.iter().map(String::as_str).collect(),
    };
    if ids.is_empty() && structure.pole.is_some() && load.pressure.is_some() {
        return vec![on_the_pole(case, number, Source::Recipe, "wind pressure")];
    }
    if ids.is_empty() {
        return vec![
            LoadRow::new(&case.name, number, At::Member, "").missing("selects no member".into()),
        ];
    }
    let (p, direction, source, note) = match line_pressure(case, load, line) {
        None => (
            load.pressure.unwrap_or_default(),
            load.direction.unwrap_or(Direction::Right),
            Source::Recipe,
            String::new(),
        ),
        // The line's wind pressure on the bare area: no drag factor
        // (1), said not on the safe side (2026-11-08); the wind on the
        // body takes the drag factors.
        Some(Ok((p, d, origin))) => (
            p,
            d,
            Source::Line,
            format!(
                "{origin}; NOT ON THE SAFE SIDE: the pressure on the member's area without a \
                 drag factor (1) — a profile's drag factor is often larger, so this wind can be \
                 too low; the wind on the body ([[load_case.structure.wind]]) takes the \
                 profiles' drag factors"
            ),
        ),
        Some(Err(why)) => {
            return ids
                .into_iter()
                .map(|id| LoadRow::new(&case.name, number, At::Member, id).missing(why.clone()))
                .collect();
        }
    };
    let dir = direction.table_vector();
    ids.into_iter()
        .map(|id| {
            let row = LoadRow {
                source,
                note: note.clone(),
                ..LoadRow::new(&case.name, number, At::Member, id)
            };
            if !structure.members.iter().any(|m| m.id == id) {
                return row.missing(format!("no member \"{id}\""));
            }
            match areas.area_along(id, direction) {
                Err(why) => row.missing(why),
                Ok(a) => LoadRow {
                    force: dir.map(|d| d * p * a * load.scale()),
                    area: Some(a),
                    ..row
                },
            }
        })
        .collect()
}

fn point_rows(
    case: &LoadCaseRecipe,
    number: Option<usize>,
    load: &LoadRecipe,
    targets: &[Target],
    line: &LineValues,
) -> Vec<LoadRow> {
    let mut rows = Vec::new();
    let mut chosen: Vec<&Target> = match &load.points {
        Some(Pick::These(labels)) => {
            let mut v = Vec::new();
            for l in labels {
                match targets.iter().find(|t| &t.label == l) {
                    Some(t) => v.push(t),
                    None => rows.push(
                        LoadRow::new(&case.name, number, At::Point, l)
                            .missing(format!("no point \"{l}\" in the structure")),
                    ),
                }
            }
            v
        }
        _ => targets.iter().collect(),
    };
    chosen.retain(|t| {
        (load.sets.is_empty() || t.sets.iter().any(|s| load.sets.contains(s)))
            && (load.phases.is_empty() || t.phases.iter().any(|p| load.phases.contains(p)))
            && load
                .side
                .is_none_or(|side| t.side.is_none_or(|s| s == side))
    });
    if chosen.is_empty() && rows.is_empty() {
        let why = if load.phases.is_empty() {
            "selects no point".into()
        } else {
            "selects no point (phases come from the line)".into()
        };
        rows.push(LoadRow::new(&case.name, number, At::Point, "").missing(why));
    }
    for t in chosen {
        let mut row = LoadRow::new(&case.name, number, At::Point, &t.label);
        let value = match (load.what, load.value) {
            (_, Some(v)) => v,
            (Some(q), None) => {
                let Some(lc) = load.line_case.as_ref().or(case.line_case.as_ref()) else {
                    rows.push(row.missing(format!(
                        "no line value: {} (no line case named)",
                        q.as_str()
                    )));
                    continue;
                };
                match line.get(lc, &t.label, &t.sets, q) {
                    Some(v) => {
                        row.source = Source::Line;
                        v
                    }
                    None => {
                        rows.push(
                            row.missing(format!("no line value: {} in \"{lc}\"", q.as_str())),
                        );
                        continue;
                    }
                }
            }
            (None, None) => continue,
        };
        let s = load.scale();
        row.force = match (load.what, load.direction) {
            // A value of the case: signed, along its direction.
            (None, Some(d)) => d.table_vector().map(|x| x * value * s),
            (Some(q), d) if q.is_tension() => {
                let d = d.or(load.side.map(Side::direction)).unwrap_or(
                    if q == LineQuantity::TensionBack {
                        Direction::Back
                    } else {
                        Direction::Ahead
                    },
                );
                d.table_vector().map(|x| x * value.abs() * s)
            }
            // A line value along a direction: its size.
            (Some(_), Some(d)) => d.table_vector().map(|x| x * value.abs() * s),
            (Some(q), None) => {
                let mut f = [0.0; 3];
                f[q.axis()] = value * s;
                f
            }
            (None, None) => [0.0; 3],
        };
        rows.push(row);
    }
    rows
}

/// The note of a row whose `[[load]]` gives a moment as well.
pub const MOMENT_NOT_IN_TABLE: &str = "moment in [[load]], not in the table";

/// The structure's `[[load]]` tables (nodal forces, structure axes, z up)
/// as the rows of case `model`, at their joints (moments are not in the
/// table; the finite-element check reads them from `[[load]]`).
pub fn model_rows(structure: &StructureType) -> Result<Vec<LoadRow>, String> {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct NodeLoad {
        node: String,
        #[serde(default)]
        force: [Force; 3],
        #[serde(default)]
        moment: Option<toml::Value>,
    }
    structure
        .loads
        .iter()
        .enumerate()
        .map(|(k, t)| {
            let l: NodeLoad = toml::Value::Table(t.clone())
                .try_into()
                .map_err(|e| format!("load {}: {}", k + 1, e.to_string().trim()))?;
            let f = l.force.map(|x| x.si());
            let mut row = LoadRow::new(MODEL_CASE, Some(k + 1), At::Joint, &l.node);
            row.force = [f[0], f[1], -f[2]];
            row.source = Source::Typed;
            if l.moment.is_some() {
                row.note = MOMENT_NOT_IN_TABLE.into();
            }
            Ok(row)
        })
        .collect()
}
