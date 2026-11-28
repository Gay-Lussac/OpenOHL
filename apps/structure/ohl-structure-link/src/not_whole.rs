// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! **Honest counts** (O44 L34 step 1; the owner's answer 10 to the
//! engineering review of 2026-11-28: a joint is "whole" *"not with an
//! unheld plate or a clash left"*). Built, in active development, not
//! approved yet.
//!
//! A joint the layout wrote counted as laid out whole when no member end
//! was left for a hand detail — also where a plate it made was bolted to
//! nothing (its members' bolts lie past the flange by design, and its own
//! bolts onto the member it lies on were not given: on short plates, on
//! built-up members, where two did not fit), or where parts the run does
//! not lay out still ran into each other. A plate that nothing holds
//! carries no force: a one-bolt member on it is a mechanism. So, after the
//! run ([`after_run`], [`crate::LayoutSettings::whole_honest`], on by
//! default), every joint written is looked at **as written** (the joint
//! details of the file after the run, the one clash check):
//!
//! - **a plate that nothing holds** ([`unheld`]): a plate — with the
//!   plates welded to it, bent from it or paired with it, one part — that
//!   has none of: bolts of its own onto a member (`[plate.leg_bolts]`,
//!   `[plate.also_bolts]`), a member whose end bolts hold it (`held_by`),
//!   its place between a built-up member's angles (`between`), a bolt of a
//!   member on it that also passes through another member's flange (the
//!   plate then a packing under a bolt that joins the two), or every member
//!   end of the joint on it (the plate is then the joint itself: nothing
//!   else to be held to);
//! - **a clash left** at the joint (every clash the joint details list
//!   there).
//!
//! (At a joint with ends left already only the plates are added: its
//! clashes are those of the ends left as they were, said by them; at most
//! [`CLASH_ROWS_MAX`] clashes are said one by one, the rest counted.)
//! Each is added to the joint's reasons ([`crate::JointOutcome::hand`], the
//! layout record's `hand` row) in words [`crate::left_reasons`] sorts into
//! the classes [`crate::left_reasons::LeftReason::PlateNotHeld`] and
//! [`crate::left_reasons::LeftReason::ClashLeft`]: the joint is then *not whole* in the
//! run's counts, the run's notes, Lay out joints, the review of the joints
//! left and `ohl-structure-layout left`. Nothing in the file's steel, bolts
//! or plates is changed by this: only the count and the record's reasons.
//!
//! **On the safe side**: the look is at the file as written and can only
//! take a joint out of the whole ones, never put one in. Which plates are
//! held is read from what the file gives — whether the holding bolts given
//! are *enough* is the joint checks' question (the joint bolt groups' checks),
//! not this one.

use std::collections::{BTreeMap, BTreeSet};

use ohl_structures::{LibraryItem, StructureType};

use crate::joints::{Arrival, JointDetail, PlateDetail};
use crate::layout_run::{LayoutRecord, LayoutRun, RunAsk};

/// The words of a plate that nothing holds start with this (then the
/// plate's id; [`crate::left_reasons::LeftReason::PlateNotHeld`]).
pub const NOT_HELD: &str = "nothing holds plate ";

/// The words of a clash left at a joint written start with this (then the
/// clash's own words; [`crate::left_reasons::LeftReason::ClashLeft`]).
pub const CLASH_LEFT: &str = "a clash left: ";

/// How far a bolt on a plate may lie from a flange's face, beyond the
/// steel it clamps, and still count as through that flange, m (the
/// drawing's seat along the bolt is for the drawings only: a tolerance of
/// the program's, not a standard's).
const THROUGH_TOLERANCE: f64 = 0.005;

/// A plate (one part with the plates welded to it, bent from it or paired
/// with it) that nothing holds at its joint.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Unheld {
    /// The part's plates, in the joint's order.
    pub plates: Vec<String>,
    /// The members bolted onto it, in the joint's order (each once).
    pub members: Vec<String>,
}

impl Unheld {
    /// In words (one reason of the joint; no "; " within).
    pub fn words(&self) -> String {
        let on = if self.members.is_empty() {
            "no member end is bolted onto it".to_owned()
        } else {
            format!(
                "{} on it pass{} no force into the rest of the joint",
                self.members.join(", "),
                if self.members.len() == 1 { "es" } else { "" }
            )
        };
        format!(
            "{NOT_HELD}{}: no bolts of its own onto a member, no member's end bolts holding it, \
             not between a built-up member's angles, none of the bolts on it through another \
             member's flange — {on}",
            self.plates.join("+")
        )
    }
}

fn sub(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

/// The plates of joint `j` grouped into parts: each plate with its welded
/// or bent assembly, and a second plate (L33) with its first.
fn parts(j: &JointDetail) -> Vec<Vec<&PlateDetail>> {
    let mut groups: Vec<BTreeSet<&str>> = Vec::new();
    for p in &j.plates {
        let mut ids: BTreeSet<&str> = p.assembly.iter().map(String::as_str).collect();
        ids.insert(p.id.as_str());
        if let Some(q) = &p.paired {
            ids.insert(q.first.as_str());
        }
        let mut k = 0;
        while k < groups.len() {
            if groups[k].iter().any(|x| ids.contains(x)) {
                ids.extend(groups.remove(k));
            } else {
                k += 1;
            }
        }
        groups.push(ids);
    }
    let mut out: Vec<Vec<&PlateDetail>> = groups
        .iter()
        .map(|g| {
            j.plates
                .iter()
                .filter(|p| g.contains(p.id.as_str()))
                .collect()
        })
        .collect();
    // In the joint's order of each part's first plate.
    let place = |v: &Vec<&PlateDetail>| {
        j.plates
            .iter()
            .position(|p| v.first().is_some_and(|q| q.id == p.id))
    };
    out.sort_by_key(place);
    out
}

/// A bolt of end `a` (bolted onto plate `p`) passes through a flange of
/// another member of joint `j` too: within that flange's width (its hole
/// whole), along that member's steel, and no farther from the flange than
/// the steel between them.
fn through_a_flange(j: &JointDetail, a: &Arrival, p: &PlateDetail) -> bool {
    let hole = a
        .bolts
        .value
        .as_ref()
        .map_or(0.0, |b| b.hole.unwrap_or(b.diameter));
    j.arrivals
        .iter()
        .filter(|h| h.member != a.member && !h.modelling)
        .any(|h| {
            let Some(f) = crate::joints::host_flange(a, h) else {
                return false;
            };
            // Where its steel starts, where it ends at the joint and that
            // is known (one part through the joint: on both sides).
            let ends = h.continuous.is_none()
                && !j
                    .arrivals
                    .iter()
                    .any(|b| b.continuous.as_deref() == Some(h.member.as_str()));
            let start = (ends && h.cut.known()).then(|| h.cut.value.unwrap_or(0.0));
            let reach = f.t + p.thickness + a.grip[0] + THROUGH_TOLERANCE;
            a.bolt_points.iter().any(|q| {
                let from = sub(*q, j.position);
                let rel = sub(from, f.heel);
                let g = dot(rel, f.across);
                let n = dot(rel, f.out);
                let s = dot(from, h.direction);
                g - hole / 2.0 >= -0.001
                    && g + hole / 2.0 <= f.width + 0.001
                    && n.abs() <= reach
                    && start.is_none_or(|c| s >= c - 0.001)
                    && s <= h.length + 0.001
            })
        })
}

/// The plates of joint `j` (as written) that nothing holds, each part
/// once ([module docs](self)).
pub fn unheld(j: &JointDetail) -> Vec<Unheld> {
    let mut out = Vec::new();
    for part in parts(j) {
        let ids: BTreeSet<&str> = part.iter().map(|p| p.id.as_str()).collect();
        let on_part = |a: &Arrival| {
            a.onto.value.as_deref().is_some_and(|o| ids.contains(o))
                || a.other_onto.as_deref().is_some_and(|o| ids.contains(o))
        };
        let own_bolts = part.iter().any(|p| {
            p.holding_ends().any(|a| {
                !a.bolt_points.is_empty() || a.bolts.value.as_ref().is_some_and(|b| b.count > 0)
            })
        });
        let by_member = part.iter().any(|p| {
            p.held_by.as_deref().is_some_and(|m| {
                j.arrivals
                    .iter()
                    .any(|a| a.member == m && a.onto.value.as_deref() == Some(p.id.as_str()))
            })
        });
        let between = part.iter().any(|p| p.between);
        let through = part.iter().any(|p| {
            j.arrivals
                .iter()
                .filter(|a| !a.modelling && a.onto.value.as_deref() == Some(p.id.as_str()))
                .any(|a| through_a_flange(j, a, p))
        });
        // The plate is the joint itself: every member end there on it (at
        // least two members).
        let ends: Vec<&Arrival> = j.arrivals.iter().filter(|a| !a.modelling).collect();
        let members: BTreeSet<&str> = ends.iter().map(|a| a.member.as_str()).collect();
        let the_joint = members.len() >= 2 && ends.iter().all(|a| on_part(a));
        if own_bolts || by_member || between || through || the_joint {
            continue;
        }
        let mut on: Vec<String> = Vec::new();
        for a in j.arrivals.iter().filter(|a| on_part(a)) {
            if !on.contains(&a.member) {
                on.push(a.member.clone());
            }
        }
        out.push(Unheld {
            plates: part.iter().map(|p| p.id.clone()).collect(),
            members: on,
        });
    }
    out
}

/// What keeps joint `j` as written from counting whole: its plates that
/// nothing holds, then its clashes left — each in the words the joints
/// left are sorted by ([`NOT_HELD`], [`CLASH_LEFT`]). Empty: nothing.
pub fn found_at(j: &JointDetail) -> Vec<String> {
    let mut out: Vec<String> = unheld(j).iter().map(Unheld::words).collect();
    let mut clashes: Vec<String> = Vec::new();
    for c in &j.clashes {
        let w = format!("{CLASH_LEFT}{}", c.words());
        if !clashes.contains(&w) {
            clashes.push(w);
        }
    }
    // The first few said one by one, the rest counted (the record stays
    // short: the joint details list every one).
    let more = clashes.len().saturating_sub(CLASH_ROWS_MAX);
    clashes.truncate(CLASH_ROWS_MAX);
    out.extend(clashes);
    if more > 0 {
        out.push(format!("{CLASH_LEFT}{more} more at this joint"));
    }
    out
}

/// The most clashes left at one joint said one by one in its reasons
/// ([`found_at`]): the rest are counted in one more row (the program's
/// bound on the record's length, not a standard's).
pub const CLASH_ROWS_MAX: usize = 5;

/// [`found_at`] for the joints `only` of the structure file `text` (none:
/// every joint the file's layout record lists as laid out): joint → its
/// reasons, the joints with none left out. Read from the file as it is
/// (also one laid out before L34: what its record counts whole that is
/// not).
pub fn found_in(
    text: &str,
    library: &crate::SectionLibrary,
    bolts: &ohl_structures::bolts::BoltLibrary,
    only: Option<&BTreeSet<String>>,
) -> Result<BTreeMap<String, Vec<String>>, String> {
    let laid;
    let only = match only {
        Some(s) => s,
        None => {
            let t = StructureType::parse(std::path::Path::new("structure.ohls"), text)
                .map_err(|e| e.message)?;
            laid = LayoutRecord::of(&t).joints;
            &laid
        }
    };
    if only.is_empty() {
        return Ok(BTreeMap::new());
    }
    let d = crate::joint_details_at(text, library, bolts, Some(only))?;
    Ok(d.joints
        .iter()
        .filter(|j| only.contains(&j.id))
        .map(|j| (j.id.clone(), found_at(j)))
        .filter(|(_, f)| !f.is_empty())
        .collect())
}

/// The run's note on the joints [`after_run`] took out of the whole ones:
/// how many, by what, and the plates counted. None: none.
fn note(
    newly: usize,
    already: usize,
    plates: (usize, usize),
    clashes: (usize, usize),
) -> Option<String> {
    if newly + already == 0 {
        return None;
    }
    let s = |n: usize| if n == 1 { "" } else { "s" };
    let mut parts: Vec<String> = Vec::new();
    if plates.0 > 0 {
        parts.push(format!(
            "{} plate{} that nothing holds at {} joint{} (no bolts of its own onto a member, no \
             member's end bolts holding it: the ends on it pass no force into the joint)",
            plates.0,
            s(plates.0),
            plates.1,
            s(plates.1)
        ));
    }
    if clashes.0 > 0 {
        parts.push(format!(
            "{} clash{} left at {} joint{}",
            clashes.0,
            if clashes.0 == 1 { "" } else { "es" },
            clashes.1,
            s(clashes.1)
        ));
    }
    Some(format!(
        "honest counts (L34): {newly} joint{} written with no end left {} not counted whole{} — \
         {}; each listed with the joints left, with what to look at",
        s(newly),
        if newly == 1 { "is" } else { "are" },
        if already > 0 {
            format!(" ({already} more with ends left already have the same said of them)")
        } else {
            String::new()
        },
        parts.join(", ")
    ))
}

/// After a run ([`crate::lay_out`]): every joint it wrote looked at as
/// written ([`found_at`]); what is found added to the joint's reasons
/// ([`crate::JointOutcome::hand`]) and to the layout record's `hand` row,
/// said in the run's notes. Off ([`crate::LayoutSettings::whole_honest`]):
/// the run as it is.
pub fn after_run(mut run: LayoutRun, ask: &RunAsk<'_>) -> Result<LayoutRun, String> {
    if !ask.settings.whole_honest {
        return Ok(run);
    }
    let written: BTreeSet<String> = run
        .joints
        .iter()
        .filter(|o| o.written)
        .map(|o| o.joint.clone())
        .collect();
    if written.is_empty() {
        return Ok(run);
    }
    let found = found_in(&run.text, ask.library, ask.bolts, Some(&written))?;
    if found.is_empty() {
        return Ok(run);
    }
    let t = StructureType::parse(std::path::Path::new("structure.ohls"), &run.text)
        .map_err(|e| e.message)?;
    let mut rec = LayoutRecord::of(&t);
    let (mut newly, mut already) = (0, 0);
    let (mut plates, mut clashes) = ((0, 0), (0, 0));
    for o in run.joints.iter_mut().filter(|o| o.written) {
        let Some(f) = found.get(&o.joint) else {
            continue;
        };
        if o.hand.is_empty() {
            newly += 1;
        } else {
            already += 1;
        }
        // A joint with ends left already says why (a clash after writing
        // among its reasons: its clashes are those of the ends left as they
        // were): only its plates that nothing holds are added. A joint with
        // no end left gets every reason.
        let ends_left = !o.hand.is_empty();
        let f: Vec<&String> = f
            .iter()
            .filter(|w| !ends_left || w.starts_with(NOT_HELD))
            .collect();
        if f.is_empty() {
            already -= 1;
            continue;
        }
        let p = f.iter().filter(|w| w.starts_with(NOT_HELD)).count();
        let c = f.iter().filter(|w| w.starts_with(CLASH_LEFT)).count();
        plates = (plates.0 + p, plates.1 + usize::from(p > 0));
        clashes = (clashes.0 + c, clashes.1 + usize::from(c > 0));
        for w in f {
            if !o.hand.contains(w) {
                o.hand.push(w.clone());
            }
        }
        rec.hand.insert(o.joint.clone(), o.hand.join("; "));
    }
    let mut doc: toml_edit::DocumentMut = run.text.parse().map_err(|e| format!("{e}"))?;
    rec.write(&mut doc);
    run.text = doc.to_string();
    if let Some(n) = note(newly, already, plates, clashes) {
        run.notes.push(n);
    }
    Ok(run)
}

#[cfg(test)]
#[path = "not_whole_tests.rs"]
mod tests;
