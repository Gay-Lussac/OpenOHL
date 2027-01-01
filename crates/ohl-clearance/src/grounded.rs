// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! **The ground rules checked a part of the wires at a time** (2027-01-01: a
//! ground of every LiDAR point of a long line takes some 300 bytes a point,
//! more memory than there is). The caller has the ground near some spans at
//! hand, checks every position of their wires against it
//! ([`GroundRules::check`]), lets it go and has that near the next ones. A
//! wire's clearances to the ground, whether there is ground under it and
//! where it ends beside it are of that wire and the ground near it alone: the
//! results are those of [`crate::case::check_case`] and
//! [`crate::case::not_checked`] with the whole ground, to the last bit,
//! whatever the order.
//!
//! Where a part of the ground cannot be had, the spans near it are said
//! ([`GroundRules::not_had`]); what was found to the rest of it stays.

use std::collections::HashSet;

use ohl_core::budget::Budget;
use ohl_terrain::Terrain;

use crate::checks::{GroundMax, Wire, WireResult, checked_parts, ground_check_with};
use crate::not_checked::{NotChecked, SpanWithout, end_beside, wire_without};
use crate::rules::{Rule, Target};

/// A box in plan, from – to.
pub type Box2 = ([f64; 2], [f64; 2]);

/// What a rule to the ground found for each wire.
#[derive(Debug, Clone)]
struct Of {
    /// Its place among the rules.
    rule: usize,
    results: Vec<WireResult>,
    /// The part without ground under it, and where it ends beside it.
    without: Vec<Option<SpanWithout>>,
    ends: Vec<Option<SpanWithout>>,
    /// Why the ground near it was not all there.
    not_had: Vec<Option<String>>,
}

/// The rules to the ground that apply to one position of the wires and name
/// no surface of their own, with what they found so far.
#[derive(Debug, Clone)]
pub struct GroundRules {
    rules: Vec<Of>,
    /// The wires checked: the results of the others are of no use.
    taken: Vec<bool>,
}

/// How far around a wire the ground is looked at beyond what a rule asks, m:
/// a cell of the highest ground's raster ([`GroundMax`]) and a square of the
/// ground's rim ([`Terrain::rim_distance`]).
const AROUND: f64 = 70.0;

/// The longest side of a box of [`GroundRules::boxes`] before its margin, m.
const BOX: f64 = 100.0;

impl GroundRules {
    /// Those of `rules` that apply in weather case `case`, for its `wires`, of
    /// which only those of `takes` are checked.
    pub fn of(rules: &[Rule], case: &str, wires: &[Wire], takes: &dyn Fn(&Wire) -> bool) -> Self {
        let n = wires.len();
        Self {
            rules: (0..rules.len())
                .filter(|&k| {
                    let r = &rules[k];
                    crate::case::applies(r, case)
                        && r.case_pairs.is_empty()
                        && r.target == Target::Ground
                        && r.surface.is_none()
                })
                .map(|k| Of {
                    rule: k,
                    results: (wires.iter())
                        .map(|w| WireResult::with(w.required(&rules[k])))
                        .collect(),
                    without: vec![None; n],
                    ends: vec![None; n],
                    not_had: vec![None; n],
                })
                .collect(),
            taken: wires.iter().map(takes).collect(),
        }
    }

    /// The wires to be checked, by their places; none without a rule.
    pub fn wanted(&self) -> impl Iterator<Item = usize> + '_ {
        let any = !self.rules.is_empty();
        (0..self.taken.len()).filter(move |&w| any && self.taken[w])
    }

    /// Boxes in plan around `wire` beyond which its check looks at no ground
    /// (`rules` as given to [`GroundRules::of`]).
    pub fn boxes(&self, rules: &[Rule], wire: &Wire) -> Vec<Box2> {
        let far = (self.rules.iter())
            .map(|r| {
                let (rule, outer) = (&rules[r.rule], wire.outer_radius());
                let required = wire.required(rule);
                let radial = required.largest() + rule.search_margin + 2.0 * outer + 1.0;
                let band = required.band.unwrap_or(rule.vertical_band);
                let beside = crate::reach::ground_needed(rule, wire).unwrap_or(0.0);
                radial.max(band).max(beside)
            })
            .fold(0.0, f64::max)
            + AROUND;
        let mut out: Vec<Box2> = Vec::new();
        for p in &wire.points {
            let p = [p[0], p[1]];
            match out.last_mut() {
                Some((lo, hi)) if (0..2).all(|k| hi[k].max(p[k]) - lo[k].min(p[k]) <= BOX) => {
                    *lo = [0, 1].map(|k| lo[k].min(p[k]));
                    *hi = [0, 1].map(|k| hi[k].max(p[k]));
                }
                _ => out.push((p, p)),
            }
        }
        // (What lies between the last point of a box and the first of the
        // next belongs to neither.)
        let long = (wire.points.windows(2))
            .map(|s| (s[1][0] - s[0][0]).hypot(s[1][1] - s[0][1]))
            .fold(0.0, f64::max);
        for (lo, hi) in &mut out {
            *lo = lo.map(|v| v - far - long);
            *hi = hi.map(|v| v + far + long);
        }
        out
    }

    /// Checks the wires `which` of `wires` against `ground` (`top`: of it),
    /// of which all near them is there; with `why`, not all of it: what is
    /// there is checked, and `why` is said of them. `rules` and `wires` as
    /// given to [`GroundRules::of`].
    ///
    /// Expected cost: that of [`crate::checks::ground_check`] for these
    /// wires, on every core. Exit clause: `budget` for the looks for missing
    /// ground.
    #[allow(clippy::too_many_arguments)]
    pub fn check(
        &mut self,
        rules: &[Rule],
        wires: &[Wire],
        which: &[usize],
        ground: &Terrain,
        top: &GroundMax,
        why: Option<&str>,
        budget: &Budget,
    ) -> Result<(), String> {
        let some: Vec<Wire> = which.iter().map(|&w| wires[w].clone()).collect();
        for of in &mut self.rules {
            let rule = &rules[of.rule];
            let parts = checked_parts(rule, &some);
            let found = ground_check_with(rule, &parts, ground, top);
            for (&w, r) in which.iter().zip(found) {
                of.results[w] = r;
            }
            if let Some(why) = why {
                for (&w, part) in which.iter().zip(&parts) {
                    of.not_had[w] = (!part.points.is_empty()).then(|| why.to_owned());
                }
                continue;
            }
            let looked = crate::positions::parallel(parts.len(), budget, |k| {
                let part = &parts[k];
                let without = wire_without(part, ground);
                let ends = match (&without, crate::reach::ground_needed(rule, part)) {
                    (None, Some(needed)) => {
                        end_beside(part, needed, |a, b, r| ground.rim_distance(a, b, r))
                    }
                    _ => None,
                };
                Ok((without, ends))
            })?;
            for (&w, (without, ends)) in which.iter().zip(looked) {
                (of.without[w], of.ends[w]) = (without, ends);
            }
        }
        Ok(())
    }

    /// Of the wires `which` not all the ground near them was there, for the
    /// reason `why`.
    pub fn not_had(&mut self, which: &[usize], why: &str) {
        for of in &mut self.rules {
            for &w in which {
                of.not_had[w] = Some(why.to_owned());
            }
        }
    }

    /// What rule `k` found, one result per wire (none: not a rule to the
    /// ground checked here).
    pub(crate) fn take(&mut self, k: usize) -> Option<Vec<WireResult>> {
        let r = self.rules.iter_mut().find(|r| r.rule == k)?;
        Some(std::mem::take(&mut r.results))
    }

    /// Adds what rule `k`, `rule`, did not check of the `wires` for which
    /// `of` holds to `out`; false: not a rule to the ground checked here.
    pub(crate) fn left_out(
        &self,
        (k, rule): (usize, &Rule),
        wires: &[Wire],
        of: &dyn Fn(&Wire) -> bool,
        out: &mut NotChecked,
    ) -> bool {
        let Some(r) = self.rules.iter().find(|r| r.rule == k) else {
            return false;
        };
        let those = |of_each: &[Option<SpanWithout>]| -> Vec<SpanWithout> {
            (wires.iter().zip(of_each))
                .filter(|(w, _)| of(w))
                .filter_map(|(_, s)| s.clone())
                .collect()
        };
        let mut whys: Vec<(&String, Vec<SpanWithout>)> = Vec::new();
        for (w, why) in wires.iter().zip(&r.not_had) {
            let Some(why) = why.as_ref().filter(|_| of(w)) else {
                continue;
            };
            let span = SpanWithout {
                section: w.section.clone(),
                span: w.span,
                length: 0.0,
                share: 1.0,
                at: w
                    .points
                    .get(w.points.len() / 2)
                    .copied()
                    .unwrap_or_default(),
                beside: None,
            };
            match whys.iter_mut().find(|(other, _)| *other == why) {
                Some((_, spans)) => spans.push(span),
                None => whys.push((why, vec![span])),
            }
        }
        for (why, spans) in whys {
            out.ground_not_had(&rule.name, why, &spans);
        }
        let without = those(&r.without);
        out.ground_missing(&rule.name, &without);
        let said: HashSet<(&str, usize)> = (without.iter())
            .map(|s| (s.section.as_str(), s.span))
            .collect();
        let mut ends = those(&r.ends);
        ends.retain(|s| !said.contains(&(s.section.as_str(), s.span)));
        out.ground_ends(&rule.name, &ends);
        true
    }
}
