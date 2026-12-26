// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! **A bolt's ultimate strength that is not its grade's** (2026-12-25;
//! built, in active development, not approved yet). The checks work with
//! the strength a file gives; its grade beside it is only a name to them
//! (SIA 263 takes a factor by it). Until 2026-12-25 the member sizer wrote
//! a larger bolt's diameter, hole, shear capacity and grade and left the
//! old bolt's `ultimate`: such a file reads "5.6" with the strength of 8.8.
//! [`notes`] says it in the results of OHL-Structure, in the member sizer's
//! notes and on the command line (`ohl structure`), with what to do. It
//! changes no value.
//!
//! Compared for the grades of [`ohl_structures::bolts::SIA263_GRADES`]
//! (the strengths the Bolt grade command writes); another grade is known
//! only to its library and not compared. A member whose grade the Bolt
//! grade command set has that grade's strength.

use std::collections::BTreeMap;

use ohl_structures::StructureType;
use ohl_structures::bolts::{BoltLibrary, BoltType, SIA263_GRADES_SOURCE, StandardGrade};
use ohl_structures_fe::Model;
use ohl_structures_fe::design::Grade;

/// How far a strength may be from its grade's before it is said (a
/// strength typed rounded, or in another unit).
const SAME: f64 = 0.01;

/// The members named in one note.
const NAMED: usize = 8;

/// What to do about it.
const TO_DO: &str = "Set the grade of these members' bolts again (OHL-Structure, Design › Bolt \
                     grade…: its strength then counts), or correct `ultimate` in their design data. A larger \
                     bolt written by Choose the members… before 2026-12-25 kept the old bolt's \
                     strength: choose the members again after that";

/// A strength against the grade it is written with.
fn against(grade: &str, ultimate: f64) -> Option<(f64, std::cmp::Ordering)> {
    let own = StandardGrade::sia263(grade)?.ultimate_mpa * 1e6;
    ((ultimate - own).abs() > SAME * own).then(|| (own, ultimate.total_cmp(&own)))
}

/// Pascals in words.
pub fn mpa(v: f64) -> String {
    format!("{} MPa", (v / 1e3).round() / 1e3)
}

/// Ids in words: the first [`NAMED`], then how many more.
fn listed(ids: &[String]) -> String {
    match ids.len().checked_sub(NAMED) {
        Some(more) if more > 0 => format!("{} and {more} more", ids[..NAMED].join(", ")),
        _ => ids.join(", "),
    }
}

/// What a code's plugin says in a member's result where the bearing by its
/// code takes the bolts' ultimate strength and none is given (ASCE 10-97
/// 4.4, the plugin `asce10`; SIA 263's bearing does not take it).
const BEARING_BY_STEEL: &str = "bearing on the member's f_u (the bolt's not given)";

/// Said once for a check, with the members whose bearing was taken by the
/// steel alone (2026-12-26; before, only an assumption in the words of each
/// member): in the `usage` of any of the cases. None: no member.
pub(crate) fn bearing_by_steel_note(
    model: &Model,
    usage: &[Vec<ohl_structures_fe::MemberUsage>],
) -> Option<String> {
    let said: std::collections::BTreeSet<usize> = (usage.iter().flatten())
        .filter(|u| u.governs.contains(BEARING_BY_STEEL))
        .map(|u| u.member)
        .collect();
    let ids: Vec<String> = said.iter().map(|k| model.members[*k].id.clone()).collect();
    (!ids.is_empty()).then(|| {
        format!(
            "NOT ON THE SAFE SIDE: bearing by the bolts' own f_u not checked at {} member(s) \
             ({}), their bolts giving none: taken by the steel alone, a bolt of a lower f_u than \
             the steel's bears less; set their bolts' grade (OHL-Structure, Design › Bolt \
             grade…), or give `ultimate` in the bolt library or in their design data",
            ids.len(),
            listed(&ids)
        )
    })
}

/// What the check does with the member's strength for an end's bolts of
/// another grade that give none (2026-12-26).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Taken {
    /// Keeps its f_ub as a lower bound.
    Kept,
    /// Keeps its shear capacity where the code shows it to be one.
    ByTheCode,
    /// Not taken: their shear not checked.
    Not,
}

/// A library bolt with a strength and no grade, at ends with a grade typed
/// whose strength is another.
struct TypedFor {
    /// The library bolt's strength, Pa.
    strength: f64,
    /// The typed grade's, Pa.
    grades: f64,
    /// The bolt's is the higher one.
    above: bool,
    /// The members' ends ("D1 at N2").
    ends: Vec<String>,
}

/// The bolts of structure `t` (its model `model`, its bolts `lib`) whose
/// ultimate strength is not their grade's: a member's own bolts, and the
/// bolts at a member's end whose library gives no strength, for which the
/// check takes the member's own bolts' — or none, their shear not checked,
/// where the member's are of another grade (2026-12-26), unless the member's
/// f_ub is a lower bound by their grade, or its shear capacity is one by the
/// code (each code's own: said here that it depends on it, at the member
/// which it is). One line per grade
/// and strength; the lines of a strength above the grade's, and of a shear
/// not checked, NOT ON THE SAFE SIDE.
pub fn notes(t: &StructureType, model: &Model, lib: &BoltLibrary) -> Vec<String> {
    // (Grade, strength as written) → its strength by the grade, whether
    // above, the members.
    let mut own: BTreeMap<(String, String), (f64, bool, Vec<String>)> = BTreeMap::new();
    // (Grade at the end, the member's strength) → above or not known.
    let mut ends: BTreeMap<(String, String), (bool, Vec<String>)> = BTreeMap::new();
    // (Grade typed, library bolt) → what is said of them.
    let mut typed_for: BTreeMap<(String, String), TypedFor> = BTreeMap::new();
    // (Grade at the end, the member's grade, what the check does) → the
    // ends.
    let mut other: BTreeMap<(String, String, Taken), Vec<String>> = BTreeMap::new();
    for m in &model.members {
        let (Some(b), None) = (m.design.bolts, &m.design.bolt_grade) else {
            continue;
        };
        let grade = b.grade.map(|g| g.name());
        if b.count > 0
            && let Some(g) = &grade
            && let Some(u) = b.ultimate
            && let Some((by, order)) = against(g, u)
        {
            (own.entry((g.clone(), mpa(u))))
                .or_insert_with(|| (by, order.is_gt(), Vec::new()))
                .2
                .push(m.id.clone());
        }
        for c in t.connections.iter().filter(|c| c.member == m.id) {
            let Some(cb) = c.bolts.as_ref().filter(|b| b.count > 0) else {
                continue;
            };
            let l = cb.bolt.as_deref().and_then(|id| lib.get(id));
            // A grade typed for a library bolt that gives a strength and no
            // grade: the check takes the two together (2026-12-26).
            if let (Some(l), Some(typed)) = (l, cb.grade.as_deref().map(str::trim))
                && let (Some(u), None) = (l.ultimate, &l.grade)
                && let Some((by, order)) = against(typed, u.si())
            {
                (typed_for.entry((typed.to_owned(), l.id.clone())))
                    .or_insert_with(|| TypedFor {
                        strength: u.si(),
                        grades: by,
                        above: order.is_gt(),
                        ends: Vec::new(),
                    })
                    .ends
                    .push(format!("{} at {}", m.id, c.joint));
            }
            if l.is_some_and(|l| l.ultimate.is_some() || l.shear_capacity.is_some()) {
                continue;
            }
            // (The library's grade first, as the check takes it.)
            let Some(g) = (l.and_then(|l| l.grade.as_deref()))
                .or(cb.grade.as_deref())
                .map(str::trim)
                .filter(|g| !g.is_empty())
            else {
                continue;
            };
            let at = format!("{} at {}", m.id, c.joint);
            if let (Some(end), Some(own)) = (Grade::parse(g), b.grade)
                && end != own
                && (b.ultimate.is_some() || b.shear_capacity.is_some())
            {
                let of = |g: Grade| StandardGrade::sia263(&g.name()).map(|g| g.ultimate_mpa * 1e6);
                // (The same comparison as the codes' plugins make.)
                let covers = |u: f64| of(end).is_some_and(|x| x >= u * (1.0 - 1e-9));
                let size = |id: &BoltType| (id.diameter.si() - b.diameter).abs() < 1e-9;
                let taken = match b.ultimate {
                    Some(u) if covers(u) => Taken::Kept,
                    None if of(own).is_none_or(covers) && l.is_none_or(size) => Taken::ByTheCode,
                    _ => Taken::Not,
                };
                (other.entry((end.name(), own.name(), taken)))
                    .or_default()
                    .push(at);
                continue;
            }
            let Some(u) = b.ultimate else {
                continue;
            };
            let above = match against(g, u) {
                Some((_, order)) => order.is_gt(),
                // The grade's own strength, or one not known here: said
                // where the member's bolts are of another grade.
                None if StandardGrade::sia263(g).is_some() => continue,
                None if grade.as_deref().is_none_or(|own| own == g) => continue,
                None => true,
            };
            (ends.entry((g.to_owned(), mpa(u))))
                .or_insert_with(|| (above, Vec::new()))
                .1
                .push(at);
        }
    }
    let mut out = Vec::new();
    for ((g, bolt), x) in typed_for {
        out.push(format!(
            "{}grade {g} typed for bolt {bolt} of the library at {} member end(s) ({}): the library \
             gives it {} and no grade, the grade's strength is {} ({SIA263_GRADES_SOURCE}). The \
             check takes the library's strength with the grade typed (SIA 263's factor goes by \
             it). Give the bolt its grade in the library, or correct the one typed",
            if x.above { "NOT ON THE SAFE SIDE: " } else { "" },
            x.ends.len(),
            listed(&x.ends),
            mpa(x.strength),
            mpa(x.grades),
        ));
    }
    for ((g, u), (by, above, ids)) in own {
        out.push(format!(
            "{}bolts of grade {g} written with an ultimate strength of {u}, the grade's is {} \
             ({SIA263_GRADES_SOURCE}): {} member(s) ({}). The check takes the strength written{}. \
             {TO_DO}",
            if above { "NOT ON THE SAFE SIDE: " } else { "" },
            mpa(by),
            ids.len(),
            listed(&ids),
            if above {
                ": more than such a bolt holds"
            } else {
                ", less than such a bolt holds (on the safe side)"
            },
        ));
    }
    for ((g, own, taken), ids) in other {
        out.push(format!(
            "{}bolts of grade {g} at {} member end(s) ({}) without a strength \
             of their own, on members whose bolts are {own}: {}. Choose a bolt of the library that \
             gives its strength at these \
             ends, or set the grade of these members' bolts (OHL-Structure, Design › Bolt grade…)",
            if taken == Taken::Not {
                "NOT ON THE SAFE SIDE: "
            } else {
                ""
            },
            ids.len(),
            listed(&ids),
            match taken {
                Taken::Kept => {
                    "the check keeps the f_ub of these as a lower bound, with the end's own size \
                     and factor: by their grade the end's bolts have at least that"
                }
                Taken::ByTheCode => {
                    "the check keeps their shear capacity where by its code one of the end's \
                     bolts carries at least as much; where not, their shear is not checked. \
                     Which, the member's own notes say"
                }
                Taken::Not => "that strength is not theirs, and their shear is not checked",
            },
        ));
    }
    for ((g, u), (above, ids)) in ends {
        out.push(format!(
            "{}bolts of grade {g} at {} member end(s) ({}) without a strength of their own: the \
             check takes that of the member's own bolts, {u}{}. Choose a bolt of the library that \
             gives its strength at these ends, or set the grade of these members' bolts \
             (OHL-Structure, Design › Bolt grade…)",
            if above { "NOT ON THE SAFE SIDE: " } else { "" },
            ids.len(),
            listed(&ids),
            if above {
                ", which such a bolt may not hold"
            } else {
                ", less than such a bolt holds (on the safe side)"
            },
        ));
    }
    out
}
