// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! What the concrete and the steel inside a foundation take, beside the
//! ground's own results: how the leg is held ([`hold`]), and the forces and
//! stresses in chimney, pad, block and beams ([`sections`]). Under every load
//! case, **those with a foot at its resistance too**: the ground is not judged
//! by them, but the leg pulls on its concrete with all the ground holds then,
//! which is often the most it ever does.

use ohl_foundation_model::inside::Profiles;
use ohl_foundation_model::loads::{CaseLoads, SupportLoads};

use crate::result::{MethodResult, Results};
use crate::{Input, calculate_with, hold, sections};

/// Adds to the results `r` of `input` what its concrete and steel take, for
/// the profiles there are; `at_limits`: the loads of the cases with a foot at
/// its resistance, that are not among those of `input`.
pub fn add(r: &mut Results, input: &Input, profiles: &Profiles, at_limits: &[CaseLoads]) {
    add_with(r, input, profiles, at_limits, &[]);
}

/// The same for results with the push of the ground uphill `times` as large
/// ([`crate::calculate_with`]): a factor per load case of `input`, then one
/// per case of `at_limits` (none given: 1).
pub fn add_with(
    r: &mut Results,
    input: &Input,
    profiles: &Profiles,
    at_limits: &[CaseLoads],
    times: &[f64],
) {
    let of = |r: &mut Results, input: &Input| {
        hold::add(r, input, profiles);
        sections::add(r, input, profiles);
    };
    of(r, input);
    if r.inside.is_empty() || at_limits.is_empty() {
        return;
    }
    let loads = SupportLoads {
        cases: at_limits.to_vec(),
        ..input.loads.clone()
    };
    let there = Input {
        loads: &loads,
        ..*input
    };
    let times = times.get(input.loads.cases.len()..).unwrap_or(&[]);
    let mut more = match calculate_with(&there, times) {
        Ok(more) => more,
        Err(why) => {
            r.not_calculated.push(format!(
                "NOT ON THE SAFE SIDE: what the steel and the concrete inside take with a foot at \
                 its resistance is not calculated ({why}); it can be the most; safe once it is"
            ));
            return;
        }
    };
    of(&mut more, &there);
    let before = input.loads.cases.len();
    for (foot, more) in r.inside.iter_mut().zip(more.inside) {
        beside(&mut foot.methods, more.methods, before);
    }
    let beams = |m: &MethodResult| m.id.starts_with(sections::BEAM);
    let (mut own, rest) = std::mem::take(&mut r.frame).into_iter().partition(beams);
    r.frame = rest;
    let more = more.frame.into_iter().filter(beams).collect();
    beside(&mut own, more, before);
    r.frame.append(&mut own);
    r.notes.push(AT_LIMITS.to_owned());
}

/// Said where such load cases are in it.
const AT_LIMITS: &str = "What the steel and the concrete inside take is given under the load cases \
     with a foot at its resistance too (\"at its resistance\" in their names). The ground is not \
     judged by those";

/// Puts the load cases of `more` after the `before` ones of the same methods.
fn beside(all: &mut [MethodResult], more: Vec<MethodResult>, before: usize) {
    for n in more {
        if let Some(m) = all.iter_mut().find(|m| m.id == n.id) {
            m.cases.extend(n.cases.into_iter().map(|mut c| {
                c.case += before;
                c
            }));
            hold::by_first(m);
        }
    }
}
