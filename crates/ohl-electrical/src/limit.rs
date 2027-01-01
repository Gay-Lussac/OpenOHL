// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! A field's results against the limit given (2026-12-31): the one place
//! where the windows, the commands and what is saved have it from. No value
//! is computed here that the run did not compute.
//!
//! **What is compared:** the largest value of each profile, of each grid
//! from above, each given point, and each cut at the run's height above the
//! ground. A cut also holds the points beside the wires, where the field is
//! over any limit: its largest value says nothing about the ground. A volume
//! keeps its surfaces only: it is drawn, not compared.
//!
//! Over the limit is what is larger; exactly at it holds
//! ([`ohl_document::limit`]).
//!
//! **Said with it** ([`Limited::judge`], among the run's notes): what is over; that a
//! span is compared at the places computed only (NOT ON THE SAFE SIDE); and
//! where not every place asked could be compared (NOT ALL CHECKED).

use std::collections::BTreeMap;

use ohl_clearance::not_checked::{Found, verdict};
use ohl_document::Judgement;
use ohl_document::limit::{over, over_by, shown};

use crate::electric::ElectricField;
use crate::field_views::CutValues;
use crate::magnetic::{FieldCut, MagneticField};

/// How the note of what is over the limit begins.
const OVER: &str = "LIMIT EXCEEDED: ";
/// How the note of the places between those computed begins.
const PLACES: &str =
    "NOT ON THE SAFE SIDE: a span is compared with the limit only at the places computed";
/// How the note of what was not compared begins.
const OPEN: &str = "NOT ALL CHECKED: not every place asked was compared with the limit";
/// How the note of a run that compares nothing begins.
const NOTHING: &str = "NOT CHECKED: nothing was compared with the limit";

/// The most places named in the note of what is over.
const NAMED: usize = 10;

/// A kind of output.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Kind {
    /// A profile: its largest value.
    Profile,
    /// A cut: its largest value at the run's height above the ground.
    Cut,
    /// A grid from above: its largest value.
    Grid,
    /// A given point.
    Point,
}

/// A place compared with the limit.
#[derive(Debug, Clone, PartialEq)]
pub struct Place {
    /// Its name.
    pub name: String,
    /// The value compared.
    pub value: f64,
}

/// A run's places against its limit.
#[derive(Debug, Clone, PartialEq)]
pub struct Judged {
    /// The limit.
    pub limit: f64,
    /// Its unit.
    pub unit: &'static str,
    /// The run's height above the ground, m.
    pub height: f64,
    /// What was compared, by its kind and its index in the results.
    pub places: BTreeMap<(Kind, usize), Place>,
    /// The cuts without a known ground: not compared.
    pub no_ground: Vec<String>,
    /// How many volumes are drawn, not compared.
    pub volumes: usize,
    /// Why else not every place asked could be compared.
    pub open: Vec<String>,
    /// A check on a network (or on its offline file): one profile per span
    /// alone, its points so far apart, m. Its reader cannot ask for more
    /// places there.
    pub network_step: Option<f64>,
}

impl Judged {
    /// By how much a place is over the limit (none: it is not, or it was not
    /// compared).
    pub fn over(&self, kind: Kind, k: usize) -> Option<String> {
        let p = self.places.get(&(kind, k))?;
        over_by(p.value, self.limit, 3, self.unit)
    }

    /// The places over the limit, the worst first.
    pub fn all_over(&self) -> Vec<&Place> {
        let mut out: Vec<&Place> = (self.places.values())
            .filter(|p| over(p.value, self.limit))
            .collect();
        out.sort_by(|a, b| b.value.total_cmp(&a.value));
        out
    }

    /// A place with its value.
    fn with_value(&self, p: &Place) -> String {
        let v = shown(p.value, Some(self.limit), 3);
        format!("{} {v} {}", p.name, self.unit)
    }

    /// "1 of 6 places over the limit of 5 kV/m".
    pub fn counted(&self) -> String {
        let (n, of) = (self.all_over().len(), self.places.len());
        let (l, unit) = (self.limit, self.unit);
        match (n, of) {
            (_, 0) => format!("Nothing compared with the limit of {l} {unit}"),
            (0, 1) => format!("The 1 place compared is within the limit of {l} {unit}"),
            (0, _) => format!("All {of} places within the limit of {l} {unit}"),
            _ => format!("{n} of {of} places over the limit of {l} {unit}"),
        }
    }

    /// What was found and in what words, for the verdict's line.
    pub fn found(&self) -> (Found, String) {
        let over = self.all_over();
        let counted = self.counted();
        if let Some(p) = over.first() {
            let by = over_by(p.value, self.limit, 3, self.unit).unwrap_or_default();
            let text = format!("✖ {counted} — the most: {}, {by}", self.with_value(p));
            return (Found::Failing, text);
        }
        match (self.places.values()).max_by(|a, b| a.value.total_cmp(&b.value)) {
            Some(p) => (
                Found::Holds,
                format!("✔ {counted} — the largest: {}", self.with_value(p)),
            ),
            None => (Found::Nothing, counted),
        }
    }

    /// The verdict's line with `notes` below it, and how it is judged: as in
    /// every other check ([`ohl_clearance::not_checked::verdict`]).
    pub fn verdict<S: AsRef<str>>(&self, notes: &[S]) -> (Judgement, String) {
        let (found, text) = self.found();
        verdict(found, &text, notes)
    }

    /// What is said of the comparison; `notes`: the run's own.
    pub fn notes(&self, notes: &[String]) -> Vec<String> {
        let (l, unit, h) = (self.limit, self.unit, self.height);
        let mut out = Vec::new();
        let over = self.all_over();
        if !over.is_empty() {
            let named: Vec<String> = (over.iter().take(NAMED))
                .map(|p| {
                    let by = over_by(p.value, l, 3, unit).unwrap_or_default();
                    format!("{} ({by})", self.with_value(p))
                })
                .collect();
            let more = match over.len().saturating_sub(NAMED) {
                0 => String::new(),
                n => format!("; and {n} more, red in the results"),
            };
            out.push(format!(
                "{OVER}{}: {}{more}",
                self.counted(),
                named.join("; ")
            ));
        }
        if self.places.is_empty() {
            let why = match self.volumes {
                0 => "no value of the results has a height above the ground known",
                _ => {
                    "a volume keeps the surfaces of its levels only, not the values at a height \
                     above the ground"
                }
            };
            out.push(format!(
                "{NOTHING} of {l} {unit}: {why}. The field at the ground can be over it. Compared \
                 are the 2D profiles, the 2D cuts (with a ground) and given points"
            ));
        }
        let mut open = self.open.clone();
        if notes.iter().any(|n| crate::unsolved::is(n)) {
            open.push("wires are missing from the field, so it can be larger there".to_owned());
        }
        if notes.iter().any(|n| n.starts_with("NOT COMPUTED")) {
            open.push("outputs asked were not computed".to_owned());
        }
        if !self.no_ground.is_empty() && !self.places.is_empty() {
            open.push(format!(
                "no ground known under {}",
                self.no_ground.join(", ")
            ));
        }
        if !open.is_empty() {
            out.push(format!("{OPEN} of {l} {unit}: {}", open.join("; ")));
        }
        if self.places.keys().any(|(k, _)| *k != Kind::Point) {
            let (at, safe) = match self.network_step {
                None => (
                    "one station per profile or cut, the points of a grid from above".to_owned(),
                    "",
                ),
                Some(step) => (
                    format!("one station per span, a point every {step} m across the line"),
                    "in the field windows or with `ohl electrical`, ",
                ),
            };
            out.push(format!(
                "{PLACES}: {at}, {h} m above the ground. Left out: the rest of the span and what \
                 lies between the points; where the ground rises towards the wires, beside another \
                 line or higher above the ground (a balcony, a roof, a vehicle) the field can be \
                 larger than the largest shown. Safe: {safe}profiles, cuts and points at those \
                 places too, a smaller step, and a margin on the limit"
            ));
        }
        out
    }
}

/// A field that can be compared with a limit.
pub trait Limited {
    /// Its places against its limit (none: no limit given).
    fn judged(&self) -> Option<Judged>;

    /// Its notes.
    fn notes_mut(&mut self) -> &mut Vec<String>;

    /// Puts what is said of the comparison first among its notes, in the
    /// place of what an earlier call said. After the run and whatever else
    /// changes its values.
    fn judge(&mut self) {
        let judged = self.judged();
        let notes = self.notes_mut();
        notes.retain(|n| {
            ![OVER, PLACES, OPEN, NOTHING]
                .iter()
                .any(|own| n.starts_with(own))
        });
        if let Some(j) = judged {
            let said = j.notes(notes);
            notes.splice(0..0, said);
        }
    }
}

impl Limited for ElectricField {
    fn judged(&self) -> Option<Judged> {
        let mut out = begin(
            self.limit_kv_m?,
            "kV/m",
            self.height,
            &self.cuts,
            self.volumes.len(),
        );
        for (k, p) in self.profiles.iter().enumerate() {
            out.profile(k, &p.from, &p.to, p.at, p.max_kv_m);
        }
        for (k, p) in self.points.iter().enumerate() {
            out.point(k, &p.name, p.e_kv_m);
        }
        Some(out)
    }

    fn notes_mut(&mut self) -> &mut Vec<String> {
        &mut self.notes
    }
}

impl Limited for MagneticField {
    fn judged(&self) -> Option<Judged> {
        let mut out = begin(
            self.limit_ut?,
            "µT",
            self.height,
            &self.cuts,
            self.volumes.len(),
        );
        for (k, p) in self.profiles.iter().enumerate() {
            out.profile(k, &p.from, &p.to, p.at, p.max_ut);
        }
        for (k, p) in self.points.iter().enumerate() {
            out.point(k, &p.name, p.b_ut);
        }
        for (k, g) in self.grids.iter().enumerate() {
            let value = largest(g.points.iter().map(|p| p.b_ut)).unwrap_or(0.0);
            let name = format!("from above {}–{}", g.from, g.to);
            out.places.insert((Kind::Grid, k), Place { name, value });
        }
        Some(out)
    }

    fn notes_mut(&mut self) -> &mut Vec<String> {
        &mut self.notes
    }
}

/// The comparison with the cuts in it.
fn begin(limit: f64, unit: &'static str, height: f64, cuts: &[FieldCut], volumes: usize) -> Judged {
    let mut out = Judged {
        limit,
        unit,
        height,
        places: BTreeMap::new(),
        no_ground: Vec::new(),
        volumes,
        open: Vec::new(),
        network_step: None,
    };
    for (k, c) in cuts.iter().enumerate() {
        let label = c.label.as_ref().map_or(String::new(), |l| format!(" {l}"));
        let name = format!("cut{label} {}–{} at {:.0} m", c.from, c.to, c.at);
        match at_height(&c.values, height) {
            Some(value) => {
                out.places.insert((Kind::Cut, k), Place { name, value });
            }
            None => out.no_ground.push(name),
        }
    }
    out
}

impl Judged {
    fn profile(&mut self, k: usize, from: &str, to: &str, at: f64, value: f64) {
        let name = format!("{from}–{to} at {at:.0} m");
        self.places
            .insert((Kind::Profile, k), Place { name, value });
    }

    fn point(&mut self, k: usize, name: &str, value: f64) {
        let name = format!("point {name}");
        self.places.insert((Kind::Point, k), Place { name, value });
    }
}

/// The largest of `values`; one that is no number is larger than any.
fn largest(values: impl Iterator<Item = f64>) -> Option<f64> {
    values.reduce(|a, b| if a.is_nan() || a > b { a } else { b })
}

/// The columns of a cut over a known ground: for each the values from the
/// ground up, as (height above the ground, value). A point under the ground
/// is none of the field's.
fn columns(v: &CutValues) -> impl Iterator<Item = Vec<(f64, f64)>> + '_ {
    let nc = v.offsets.len();
    (v.ground.iter().enumerate()).filter_map(move |(k, g)| {
        let g = (*g)?;
        let all = v.elevations.iter().enumerate();
        let all = all.map(|(r, z)| (z - g, v.values[r * nc + k]));
        Some(all.filter(|(h, _)| *h >= 0.0).collect())
    })
}

/// The largest value of a cut at `height` above the ground: on the straight
/// line between the points under and over it, which for a field that grows
/// faster and faster upwards lies above it; under the lowest point that
/// point's value. None: no ground known.
pub fn at_height(v: &CutValues, height: f64) -> Option<f64> {
    largest(columns(v).filter_map(|c| {
        let k = c.iter().position(|(h, _)| *h >= height)?;
        let (h1, v1) = c[k];
        let Some((h0, v0)) = k.checked_sub(1).map(|k| c[k]) else {
            return Some(v1);
        };
        Some(v0 + (v1 - v0) * (height - h0) / (h1 - h0))
    }))
}

/// The lowest height above the ground from which on a cut is over `limit`,
/// on the same straight lines; 0 where its lowest point is (none: nowhere in
/// it, or no ground known).
pub fn over_from(v: &CutValues, limit: f64) -> Option<f64> {
    columns(v)
        .filter_map(|c| {
            let k = c.iter().position(|(_, x)| over(*x, limit))?;
            let (h1, v1) = c[k];
            let Some((h0, v0)) = k.checked_sub(1).map(|k| c[k]) else {
                return Some(0.0);
            };
            match v1.is_finite() {
                true => Some(h0 + (h1 - h0) * (limit - v0) / (v1 - v0)),
                false => Some(h0),
            }
        })
        .min_by(f64::total_cmp)
}

#[cfg(test)]
mod tests;
