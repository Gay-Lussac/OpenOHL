// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! **The strength an end's bolts take from the member's** in the joints'
//! own checks (2026-12-26; built, in active development, not approved yet),
//! by the rules of the member check (the plugins' `ends::end_bolts`; theory
//! page `docs/theory/joint-groups.md`). The core's merged bolts
//! ([`ohl_structures_fe::member_ends::end_bolts`]) leave the strength out
//! where the grades differ: they also give the minimum distances, which
//! need the most a bolt can pass. The checks need the least it carries:
//!
//! - the member's f_ub where the end's by its grade is at least that: a
//!   **lower bound**, with the end's own size and factor;
//! - the member's shear capacity, for the same size, where the code gives a
//!   bolt of the end's grade at least that (asked of its plugin);
//! - a strength that may be another bolt's: NOT ON THE SAFE SIDE, said.

use ohl_member_check::joints::{bearing_takes_bolt_ultimate, one_bolts_shear};
use ohl_structures::bolts::StandardGrade;
use ohl_structures_fe::Model;
use ohl_structures_fe::design::Bolts;

/// The strength of an end's bolts for the joints' checks.
#[derive(Debug, Clone, PartialEq, Default)]
pub(crate) struct Lent {
    /// Their f_ub, Pa.
    pub(crate) ultimate: Option<f64>,
    /// One bolt's shear capacity in one plane, N.
    pub(crate) shear: Option<f64>,
    /// The member's strength kept as a lower bound, in words.
    pub(crate) kept: Option<String>,
    /// NOT ON THE SAFE SIDE, in words.
    pub(crate) not_safe: Option<String>,
    /// The same where these bolts are pulled only: the code's bearing does
    /// not take their f_ub.
    pub(crate) pulled: Option<String>,
}

/// The strength of the bolts `merged` (the core's) at end `end` of member
/// `k` of `model`.
pub(crate) fn of_end(model: &Model, k: usize, end: usize, merged: &Bolts) -> Lent {
    let mut out = Lent {
        ultimate: merged.ultimate,
        shear: merged.shear_capacity,
        ..Lent::default()
    };
    let d = &model.members[k].design;
    let own = (d.ends.get(end).and_then(Option::as_ref)).and_then(|e| e.bolts);
    let (Some(own), Some(theirs)) = (own, d.bolts) else {
        return out;
    };
    let (Some(size), None) = (own.diameter, own.ultimate) else {
        return out;
    };
    let of = &model.members[k].id;
    // Their shear by a capacity of their own: only the f_ub is taken.
    let shank = own.shear_capacity_shank.is_some() && own.threads_in_shear == Some(false);
    let has_shear = own.shear_capacity.is_some() || shank;
    let what = if has_shear { "f_u" } else { "strength" };
    let same = (size - theirs.diameter).abs() < 1e-9;
    let capacity = theirs.shear_capacity.filter(|_| same && !has_shear);
    match (own.grade, theirs.grade) {
        (Some(g), t) if t != Some(g) => {
            let g = g.name();
            let by_grade = StandardGrade::sia263(&g).map(|x| x.ultimate_mpa * 1e6);
            // (Equal but for the rounding.)
            let reaches = |have: f64, need: f64| have >= need * (1.0 - 1e-9);
            let covers = |u: f64| by_grade.is_some_and(|x| reaches(x, u));
            let ultimate = theirs.ultimate.filter(|u| covers(*u));
            let shear = capacity
                .filter(|_| theirs.ultimate.is_none_or(covers))
                .filter(|c| {
                    let one = |u, c, g: &str| one_bolts_shear(model, size, g, u, c);
                    matches!(
                        (one(by_grade, None, &g), one(None, Some(*c), "")),
                        (Some(have), Some(need)) if reaches(have, need)
                    )
                });
            let theirs_in_words = t.map_or(String::new(), |t| format!("{} ", t.name()));
            if ultimate.is_some() || shear.is_some() {
                out.ultimate = ultimate;
                out.shear = own.shear_capacity.or(shear);
                out.kept = Some(format!(
                    "{what} of {of}'s {g} bolts not given, that of its own {theirs_in_words}bolts \
                     kept as a lower bound (by their grade they have at least that, taken with \
                     their own size and factor)"
                ));
            } else if t.is_none() && (merged.ultimate.is_some() || capacity.is_some()) {
                out.may_be_another(
                    model,
                    has_shear,
                    &format!("{what} of {of}'s {g} bolts not given"),
                    "its own bolts taken, of no grade",
                );
            }
        }
        (None, _) if !same && merged.ultimate.is_some() => out.may_be_another(
            model,
            has_shear,
            &format!(
                "{what} and grade of {of}'s {:.0} mm bolts not given",
                size * 1e3
            ),
            &format!("its {:.0} mm bolts taken", theirs.diameter * 1e3),
        ),
        _ => {}
    }
    out
}

impl Lent {
    /// Says that the strength taken may be another bolt's: `missing` ("f_u
    /// of D1's 5.6 bolts not given"), `taken` ("its own bolts taken").
    fn may_be_another(&mut self, model: &Model, has_shear: bool, missing: &str, taken: &str) {
        let say = |why: &str, give: &str| {
            Some(format!(
                "NOT ON THE SAFE SIDE: {missing}, that of {taken}{why}; name a library bolt that \
                 gives its {give}"
            ))
        };
        if !has_shear {
            self.not_safe = say(" — a weaker bolt carries less", "strength");
        } else if bearing_takes_bolt_ultimate(model) {
            self.not_safe = say(
                " for the bearing — a bolt of a lower f_u bears less",
                "ultimate strength",
            );
        } else {
            self.pulled = say(
                " for the bolts in tension — a bolt of a lower f_u carries less",
                "ultimate strength",
            );
        }
    }
}
