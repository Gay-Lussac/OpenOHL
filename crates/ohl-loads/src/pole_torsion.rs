// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The torsion of a bent pole (2026-12-24).
//!
//! The core's pole check takes the torsion about the pole's **straight**
//! axis. A pole that bends one way under a pull the other way has that pull
//! beside the axis of the sections below, and twists more. Here the design
//! code that checks the shaft is asked a second time with the torsion about
//! the bent axis, and where its usage is higher, that answer is the check's:
//! usage, height, moment, capacity and words, never lower than the first.
//! Only where there is no second answer is the check not on the safe side,
//! and says so.
//!
//! A pole with a capacity of its own is not checked for torsion at all,
//! which its result says already.

use std::cell::RefCell;

use ohl_core::budget::Budget;
use ohl_structures_fe::check::{NOT_SAFE, usage_order};
use ohl_structures_fe::condense::{PoleBody, deflect_pole_full};
use ohl_structures_fe::pole::{
    PoleDemand, PoleLoading, ShaftAnswer, ShaftCode, ShaftInput, pole_checks,
};
use ohl_structures_fe::{Pole, PoleCheck, PoleLoad};

/// Said of a check whose answer is the one with that torsion.
const BENT: &str = "torsion about the bent pole";

/// Below this share of the governing bending moment more torsion is not
/// asked about. A torsion T stresses a round shaft half as much as a moment
/// T. In steel √3 of that counts beside the bending: a thousandth of the
/// usage. In wood, whose shear strength is a twelfth to a twenty-fifth of its
/// bending strength, about a hundredth, in the shear check alone.
const LEAST: f64 = 0.001;

/// The pieces the wind on the shaft is summed over.
const PIECES: usize = 32;

/// A pole bent under a load case.
#[derive(Debug, Clone)]
pub(crate) struct Bent {
    /// Its axis: the height (m), how far it moves there (x, y; m) and its
    /// slope, rising from the ground line.
    axis: Vec<(f64, [f64; 2], [f64; 2])>,
    /// The loads on it, the wind on the shaft with them.
    loads: Vec<PoleLoad>,
}

impl Bent {
    /// `pole` bent under `case` with P-Delta. None: it has no elasticity
    /// (said by the check). Err: not solved.
    pub(crate) fn of(
        pole: &Pole,
        case: &PoleLoading,
        budget: &Budget,
    ) -> Option<Result<Self, String>> {
        pole.elasticity?;
        let body = PoleBody {
            wind: case.wind,
            loads: Vec::new(),
        };
        let [x, y] = case.lean;
        let base = [0.0, 0.0, 0.0, -y, x, 0.0];
        // (Its own weight counts once in the tangent, whatever the case's
        // factor: little beside the wires' loads.)
        let axis = deflect_pole_full(pole, Some(case.loads), case.loads, &body, base, budget);
        Some(match axis {
            Ok(axis) => Ok(Self::new(pole, case, &axis)),
            Err(e) => Err(e.to_string()),
        })
    }

    fn new(pole: &Pole, case: &PoleLoading, axis: &[(f64, [f64; 3])]) -> Self {
        let mut loads = case.loads.to_vec();
        let dz = pole.height() / PIECES as f64;
        if case.wind != [0.0; 2] {
            loads.extend((0..PIECES).map(|k| {
                let z = (k as f64 + 0.5) * dz;
                let q = pole.drag_factor() * pole.diameter_at(z) * dz;
                PoleLoad {
                    point: [0.0, 0.0, z],
                    force: [q * case.wind[0], q * case.wind[1], 0.0],
                    moment: [0.0; 3],
                }
            }));
        }
        // The slope of each piece between two nodes, and at a node that of
        // the parabola through it and its neighbours; the base's is known.
        let pieces: Vec<(f64, [f64; 2])> = axis
            .windows(2)
            .map(|w| {
                let l = w[1].0 - w[0].0;
                (l, [0, 1].map(|i| (w[1].1[i] - w[0].1[i]) / l))
            })
            .collect();
        let slope = |k: usize| -> [f64; 2] {
            if k == 0 {
                return case.lean;
            }
            let (a, before) = pieces[k - 1];
            match pieces.get(k) {
                Some((b, after)) => [0, 1].map(|i| (b * before[i] + a * after[i]) / (a + b)),
                None => before,
            }
        };
        let axis = (axis.iter().enumerate())
            .map(|(k, (z, d))| (*z, [d[0], d[1]], slope(k)))
            .collect();
        Self { axis, loads }
    }

    /// How far the axis moves at height `h`, and its slope there.
    fn at(&self, h: f64) -> ([f64; 2], [f64; 2]) {
        let last = self.axis.len() - 1;
        let k = self.axis[1..last].partition_point(|a| a.0 <= h);
        let (a, b) = (&self.axis[k], &self.axis[k + 1]);
        let t = ((h - a.0) / (b.0 - a.0)).clamp(0.0, 1.0);
        let between = |a: [f64; 2], b: [f64; 2]| [0, 1].map(|i| a[i] + (b[i] - a[i]) * t);
        (between(a.1, b.1), between(a.2, b.2))
    }

    /// The torsion of the section at height `h` about the bent axis there,
    /// N·m: the moment of the loads above about the section's own place, in
    /// the direction the axis has.
    fn torsion(&self, h: f64) -> f64 {
        let (_, slope) = self.at(h);
        let m = self.moment(h, |z| z > h);
        m[0] * slope[0] + m[1] * slope[1] + m[2]
    }

    /// What twists its foot about the vertical, N·m: every load beside the
    /// ground line's centre, the pole bent.
    pub(crate) fn twist(&self) -> f64 {
        self.moment(0.0, |_| true)[2]
    }

    /// The moment about the axis's place at height `h` of the loads at the
    /// heights that `count`, N·m.
    fn moment(&self, h: f64, count: impl Fn(f64) -> bool) -> [f64; 3] {
        let (here, _) = self.at(h);
        let mut m = [0.0; 3];
        for l in self.loads.iter().filter(|l| count(l.point[2])) {
            let (there, _) = self.at(l.point[2]);
            let r = [
                l.point[0] + there[0] - here[0],
                l.point[1] + there[1] - here[1],
                l.point[2] - h,
            ];
            let f = l.force;
            m[0] += r[1] * f[2] - r[2] * f[1] + l.moment[0];
            m[1] += r[2] * f[0] - r[0] * f[2] + l.moment[1];
            m[2] += r[0] * f[1] - r[1] * f[0] + l.moment[2];
        }
        m
    }
}

/// A design code, asked a second time with the torsion of the bent poles:
/// it answers with the higher usage of both.
struct Again<'a> {
    code: &'a dyn ShaftCode,
    /// Of each load case the code is asked, in their order.
    bent: Vec<Option<&'a Bent>>,
    /// Per load case why it gave no second answer (none: it did, or was not
    /// asked).
    missing: RefCell<Vec<Option<String>>>,
}

impl ShaftCode for Again<'_> {
    fn check_shaft(&self, input: &ShaftInput) -> Result<ShaftAnswer, String> {
        let mut answer = self.code.check_shaft(input)?;
        let mut missing = vec![None; input.cases.len()];
        let mut more = ShaftInput {
            pole: input.pole,
            heights: input.heights.clone(),
            cases: Vec::new(),
        };
        let mut of = Vec::new();
        for (k, (case, bent)) in input.cases.iter().zip(&self.bent).enumerate() {
            let (Some(bent), Some(governs)) = (bent, answer.results.get(k)) else {
                continue;
            };
            let Some(there) = case.forces.get(governs.section) else {
                continue;
            };
            let wide = |k: usize| input.pole.diameter_at(input.heights[k]);
            let mut twisted = case.clone();
            let mut counts = false;
            for (k, f) in twisted.forces.iter_mut().enumerate() {
                let torsion = bent.torsion(input.heights[k]).abs();
                let more = torsion - f.torsion.abs();
                if more > 0.0 {
                    f.torsion = torsion;
                    // (As much stress as at the governing section.)
                    let as_there = (wide(governs.section) / wide(k)).powi(3);
                    counts |= more * as_there > LEAST * there.moment;
                }
            }
            if counts {
                of.push(k);
                more.cases.push(twisted);
            }
        }
        if !of.is_empty() {
            let second = self.code.check_shaft(&more);
            for (n, k) in of.into_iter().enumerate() {
                let result = match &second {
                    Err(e) => Err(e.clone()),
                    Ok(a) => (a.results.get(n))
                        .filter(|r| r.section < input.heights.len())
                        .ok_or_else(|| "no answer".to_owned()),
                };
                let first = &mut answer.results[k];
                match result {
                    Err(why) => missing[k] = Some(why),
                    Ok(r) if usage_order(r.usage, first.usage).is_gt() => {
                        let mut r = r.clone();
                        if !r.basis.is_empty() {
                            r.basis.push_str(", ");
                        }
                        r.basis.push_str(BENT);
                        *first = r;
                    }
                    Ok(_) => {}
                }
            }
        }
        *self.missing.borrow_mut() = missing;
        Ok(answer)
    }
}

/// Said of a check without a second answer, for `why`.
fn mark(why: &str) -> String {
    format!(
        " {NOT_SAFE} the torsion is taken about the straight pole; bent, it has pulls beside its \
         axis that twist it more, how much is not known ({}), so its usage can be higher than \
         shown; safe once its shaft is checked with the bent pole's torsion]",
        why.replace(['[', ']'], "")
    )
}

/// The core's [`pole_checks`] of `demands`, each with its pole bent under it
/// (`bent`; none: not asked about): the higher usage of its shaft with the
/// torsion about the straight and about the bent axis.
pub(crate) fn checks(
    pole: &Pole,
    demands: Vec<Result<PoleDemand, String>>,
    bent: &[Option<Result<Bent, String>>],
    code: &dyn ShaftCode,
) -> Vec<Result<PoleCheck, String>> {
    let by_code = pole.code_method().is_some();
    // Which demands the code is asked about: those that do not buckle.
    let asked: Vec<bool> = (demands.iter())
        .map(|d| by_code && d.as_ref().is_ok_and(|d| !d.buckles()))
        .collect();
    let again = Again {
        code,
        bent: (asked.iter().zip(bent))
            .filter(|(asked, _)| **asked)
            .map(|(_, b)| b.as_ref().and_then(|b| b.as_ref().ok()))
            .collect(),
        missing: RefCell::default(),
    };
    let mut out = pole_checks(pole, demands, &again);
    let mut missing = again.missing.into_inner().into_iter();
    for ((c, asked), bent) in out.iter_mut().zip(asked).zip(bent) {
        if !asked {
            continue;
        }
        let why = missing.next().flatten();
        let why = match bent {
            Some(Err(e)) => Some(e.clone()),
            _ => why,
        };
        if let (Ok(c), Some(why)) = (c, why) {
            c.governs.push_str(&mark(&why));
        }
    }
    out
}

#[cfg(test)]
#[path = "pole_torsion_tests.rs"]
mod tests;
