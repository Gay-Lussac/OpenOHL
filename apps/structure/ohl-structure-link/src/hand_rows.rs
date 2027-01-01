// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! **The joint checks' rows at ends left for a hand detail** (O44 L34,
//! question 72). Built, in active development, not approved yet.
//!
//! **Decision (2026-12-09):** "Unless it's very critical go ahead with
//! recommendations" — question 72 as recommended: the plate checks say a
//! row is at an end left for a hand detail and count such rows apart, the
//! way the joints not detailed are counted; the row keeps its result
//! (never hidden), its status says "left for a hand detail".
//!
//! An end the joint layout left for a hand detail (the layout record's
//! `hand` rows, [`crate::LayoutRecord::hand`]) is left exactly as it was:
//! the joint checks read its default drawing, which nobody made. A row is
//! at such an end ([`at_hand_end`]) where
//! 1. its own member is one (a member's bolts in a plate, its end bolts,
//!    its own steel there, the bolts onto it),
//! 2. the ends laid onto its member's end name one,
//! 3. it does not fit, and every misfit it names lies at one, or
//! 4. the bolt that governs it carries one.
//!
//! The marks change no usage, no misfit and no order: a row failing still
//! fails, the joint's usage and colour are as before. The results, the
//! joint checks, the report and the command line's summary count such rows
//! apart ([`hand_count`]). A check change in the structure app only: the
//! rows of a code plugin's joint check are marked the same way, no plugin
//! rule changes.

use std::collections::{BTreeMap, BTreeSet};

use ohl_structures::StructureType;

use crate::plate_checks::{PlatePart, PlateUsage};

/// A row's status at an end left for a hand detail, in words.
pub const LEFT_FOR_HAND: &str = "left for a hand detail";

/// The members the layout record of `t` keeps as left for a hand detail,
/// per joint (its `hand` rows split per member,
/// [`crate::left_reasons::split_row`]; words naming no member of the joint
/// — a clash or a plate held by nothing found after writing — name no
/// end and are left out). Empty: no layout record, or nothing left.
pub fn hand_members(t: &StructureType) -> BTreeMap<String, BTreeSet<String>> {
    let record = crate::LayoutRecord::of(t);
    if record.hand.is_empty() {
        return BTreeMap::new();
    }
    let mut at: BTreeMap<&str, BTreeSet<&str>> = BTreeMap::new();
    for m in &t.members {
        for n in &m.nodes {
            if record.hand.contains_key(n) {
                at.entry(n.as_str()).or_default().insert(m.id.as_str());
            }
        }
    }
    record
        .hand
        .iter()
        .filter_map(|(j, row)| {
            let members = at.get(j.as_str())?;
            let left: BTreeSet<String> = crate::left_reasons::split_row(row, members)
                .iter()
                .filter_map(|w| w.split_once(": ").map(|(m, _)| m))
                .filter(|m| members.contains(m))
                .map(str::to_owned)
                .collect();
            (!left.is_empty()).then(|| (j.clone(), left))
        })
        .collect()
}

/// The names in `words`: runs of letters, digits, `.`, `_` and `-`
/// (a member's "D1's" reads D1); a plain number is no name.
fn names(words: &str) -> impl Iterator<Item = &str> {
    words
        .split(|c: char| !(c.is_alphanumeric() || matches!(c, '.' | '_' | '-')))
        .filter(|w| !w.is_empty() && w.parse::<f64>().is_err())
}

/// The members of `left` named in `words`.
fn named<'a>(words: &str, left: &'a BTreeSet<String>) -> BTreeSet<&'a str> {
    names(words)
        .filter_map(|n| left.get(n).map(String::as_str))
        .collect()
}

/// What the bolt governing a row carries, from its words ("bolt 1 of 2
/// (carries D1 at its second end, P1 laid onto it; at …)"); none: no
/// bolt named.
fn carried(governs: &str) -> Option<&str> {
    let (_, rest) = governs.split_once("(carries ")?;
    let end = rest.find([';', ')']).unwrap_or(rest.len());
    Some(&rest[..end])
}

/// The members of `left` (those left for a hand detail at the row's joint)
/// at whose ends row `p` is (the rules in this module's words), in order;
/// empty: none.
pub fn at_hand_end(p: &PlateUsage, left: &BTreeSet<String>) -> Vec<String> {
    if left.is_empty() {
        return Vec::new();
    }
    let mut out: BTreeSet<&str> = BTreeSet::new();
    if let Some(m) = &p.does_not_fit {
        // 3. Every misfit at an end left: the row's misfit is theirs.
        let each: Vec<BTreeSet<&str>> = m.split("; ").map(|x| named(x, left)).collect();
        if each.iter().all(|s| !s.is_empty()) {
            out.extend(each.into_iter().flatten());
        }
    } else {
        // 1. Its own member: the bolts onto it, its end bolts, its steel.
        if let Some(m) = left.get(&p.plate) {
            out.insert(m);
        }
        match &p.part {
            PlatePart::Member(m) | PlatePart::Holding(m) => {
                if let Some(m) = left.get(m) {
                    out.insert(m);
                }
            }
            // 2. The ends laid onto its end.
            PlatePart::EndBolts(w) | PlatePart::EndSteel(w) => out.extend(named(w, left)),
            PlatePart::Weld(_)
            | PlatePart::Bearing
            | PlatePart::Bend
            | PlatePart::NotChecked(_) => {}
        }
        // 4. The bolt that governs carries one.
        if let Some(c) = carried(&p.governs) {
            out.extend(named(c, left));
        }
    }
    out.into_iter().map(str::to_owned).collect()
}

/// Marks the rows of `plates` at ends left for a hand detail by `left`
/// ([`hand_members`]): each row's [`PlateUsage::hand`]. Nothing else
/// changes.
pub fn mark(plates: &mut [PlateUsage], left: &BTreeMap<String, BTreeSet<String>>) {
    if left.is_empty() {
        return;
    }
    for p in plates {
        if let Some(l) = left.get(&p.joint) {
            p.hand = at_hand_end(p, l);
        }
    }
}

/// A row failing: it does not fit, or its usage is above 1 (a usage that
/// is not a number too).
pub fn failing(p: &PlateUsage) -> bool {
    p.does_not_fit.is_some()
        || p.usage.is_some_and(|u| {
            ohl_structures_fe::check::classify_usage(u)
                == ohl_structures_fe::check::UsageClass::Over
        })
}

/// The rows at ends left for a hand detail, counted apart over a run's
/// cases (the same rows in every case, in the same order).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct HandCount {
    /// The rows at such ends.
    pub rows: usize,
    /// Of them failing in some case.
    pub failing: usize,
    /// The joints with such rows.
    pub joints: BTreeSet<String>,
    /// The joints with such a row failing.
    pub joints_failing: BTreeSet<String>,
    /// The largest usage of such a row: it, its case, its joint and the
    /// part in words (none: no such row has a usage).
    pub largest: Option<(f64, String, String, String)>,
}

impl HandCount {
    /// In words: "3 row(s) at 2 joint(s), 1 failing at 1 joint(s); largest
    /// usage 103 % in case W1 (joint N2, plate G1, D1's bolts)" (no case
    /// named where none is given); empty: no such row.
    pub fn words(&self) -> String {
        if self.rows == 0 {
            return String::new();
        }
        let mut s = format!("{} row(s) at {} joint(s), ", self.rows, self.joints.len());
        if self.failing == 0 {
            s.push_str("none failing");
        } else {
            s.push_str(&format!(
                "{} failing at {} joint(s)",
                self.failing,
                self.joints_failing.len()
            ));
        }
        if let Some((u, case, joint, what)) = &self.largest {
            let case = if case.is_empty() {
                String::new()
            } else {
                format!(" in case {case}")
            };
            s.push_str(&format!(
                "; largest usage {}{case} (joint {joint}, {what})",
                crate::percent(Some(*u))
            ));
        }
        s
    }
}

/// The rows at ends left for a hand detail of a run's cases (`cases`:
/// each case's name and joint checks), counted apart.
pub fn hand_count<'a>(cases: impl IntoIterator<Item = (&'a str, &'a [PlateUsage])>) -> HandCount {
    let mut out = HandCount::default();
    let mut rows: BTreeSet<usize> = BTreeSet::new();
    let mut fails: BTreeSet<usize> = BTreeSet::new();
    for (case, plates) in cases {
        for (k, p) in plates.iter().enumerate() {
            if p.hand.is_empty() {
                continue;
            }
            rows.insert(k);
            out.joints.insert(p.joint.clone());
            if failing(p) {
                fails.insert(k);
                out.joints_failing.insert(p.joint.clone());
            }
            if let Some(u) = p.usage
                && out
                    .largest
                    .as_ref()
                    .is_none_or(|b| ohl_structures_fe::check::usage_order(u, b.0).is_gt())
            {
                out.largest = Some((u, case.to_owned(), p.joint.clone(), p.what()));
            }
        }
    }
    out.rows = rows.len();
    out.failing = fails.len();
    out
}
