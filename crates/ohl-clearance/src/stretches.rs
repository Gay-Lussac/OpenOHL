// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! **The point rules checked a stretch of the points at a time**
//! (2026-12-27: every point of the routes was held for all the positions of
//! the wires, 28 GB for 136 km of a dense survey). The caller reads the
//! points once, in the order of its source, and hands them over some
//! millions at a time ([`Stretch`]); each position of the wires has its
//! rules checked against them ([`PointRules::check`]) and then they are let
//! go. The results are those of [`crate::case::check_case`] given every
//! point at once, to the last bit:
//!
//! - each point is in one stretch, exactly once, however many routes it is
//!   near, and is checked against every wire it can count for, whichever
//!   stretch the rest of the wire lies in: only wires farther in plan from
//!   every point of the stretch than a point can count for them
//!   ([`crate::checks::plan_reach`]) are passed over;
//! - of two points at the same distance the first one of the source is
//!   kept: a stretch later on replaces a clearance only by a smaller one;
//! - the counts of points below a requirement add up.

use std::collections::HashSet;

use crate::case::{CaseTargets, own_reach, reach_of_every, top_of_case};
use crate::checks::{PointCheck, Wire, WireResult, WireSet, checked_parts, plan_reach};
use crate::geometry::P3;
use crate::rules::{Rule, Target};

/// A box in plan, from – to.
type Box2 = ([f64; 2], [f64; 2]);

/// The side of the squares in which it is known whether there are points, m.
const SQUARE: f64 = 32.0;

/// The squares of the plan points lie in.
#[derive(Debug, Clone)]
pub struct Squares {
    squares: HashSet<(i64, i64)>,
    last: Option<(i64, i64)>,
    lo: (i64, i64),
    hi: (i64, i64),
}

impl Default for Squares {
    fn default() -> Self {
        Self {
            squares: HashSet::new(),
            last: None,
            lo: (i64::MAX, i64::MAX),
            hi: (i64::MIN, i64::MIN),
        }
    }
}

fn square(v: f64) -> i64 {
    (v / SQUARE).floor() as i64
}

impl Squares {
    /// A point is at (x, y).
    pub fn add(&mut self, x: f64, y: f64) {
        let s = (square(x), square(y));
        // (The next point is mostly in the same.)
        if self.last == Some(s) {
            return;
        }
        self.last = Some(s);
        if self.squares.insert(s) {
            self.lo = (self.lo.0.min(s.0), self.lo.1.min(s.1));
            self.hi = (self.hi.0.max(s.0), self.hi.1.max(s.1));
        }
    }

    /// Whether a point may lie in the box from `lo` to `hi`: never "no"
    /// where one does.
    fn any_in(&self, lo: [f64; 2], hi: [f64; 2]) -> bool {
        let (x0, x1) = (square(lo[0]).max(self.lo.0), square(hi[0]).min(self.hi.0));
        let (y0, y1) = (square(lo[1]).max(self.lo.1), square(hi[1]).min(self.hi.1));
        if x0 > x1 || y0 > y1 {
            return false;
        }
        let within = (x1 - x0 + 1).saturating_mul(y1 - y0 + 1);
        if within as u64 > self.squares.len() as u64 {
            let inside = |s: &(i64, i64)| (x0..=x1).contains(&s.0) && (y0..=y1).contains(&s.1);
            return self.squares.iter().any(inside);
        }
        (x0..=x1).any(|x| (y0..=y1).any(|y| self.squares.contains(&(x, y))))
    }
}

/// Some of the points, one after another in the order of their source.
pub struct Stretch<'a> {
    /// Gives a visitor the points of the classes asked for, in their order
    /// (an error: stopped).
    #[allow(clippy::type_complexity)]
    pub feed: &'a dyn Fn(&[u8], &mut dyn FnMut(f64, f64, f64, u8)) -> Result<(), String>,
    /// Where they are, of every class.
    pub squares: &'a Squares,
}

/// A rule of [`PointRules`] and what it found so far.
#[derive(Debug, Clone)]
struct PointRule {
    /// Its place among the rules.
    rule: usize,
    classes: Vec<u8>,
    /// How far from a wire it looks, m, and how far from each in plan a
    /// point can count.
    own: f64,
    plan: Vec<f64>,
    /// One result per wire.
    results: Vec<WireResult>,
}

/// The rules to points that apply to one position of the wires, with what
/// they found in the stretches checked so far ([`PointRules::check`]);
/// given to [`crate::case::check_case_with`] once every stretch was.
#[derive(Debug, Clone)]
pub struct PointRules {
    rules: Vec<PointRule>,
    wanted: Vec<u8>,
    /// Per wire the box in plan a point counts for it in, by any rule
    /// (none: no wire).
    boxes: Vec<Option<Box2>>,
}

impl PointRules {
    /// The rules to points of `rules` that apply in weather case `case`,
    /// for its `wires`, checked against `targets` (its points are not
    /// asked for here).
    pub fn of(rules: &[Rule], case: &str, wires: &[Wire], targets: &CaseTargets) -> Self {
        let active: Vec<usize> = (0..rules.len())
            .filter(|&k| crate::case::applies(&rules[k], case))
            .collect();
        let top = top_of_case(wires, targets);
        let every = reach_of_every(rules, &active, targets, top);
        let mut wanted = [false; 256];
        let of: Vec<PointRule> = active
            .into_iter()
            .filter(|&k| {
                rules[k].case_pairs.is_empty() && matches!(rules[k].target, Target::Points { .. })
            })
            .filter_map(|k| {
                let classes = targets.point_classes.get(k).filter(|c| !c.is_empty())?;
                for &c in classes {
                    wanted[c as usize] = true;
                }
                let rule = &rules[k];
                let parts = checked_parts(rule, wires);
                let own = own_reach(rule, &parts, targets, top, every);
                Some(PointRule {
                    rule: k,
                    classes: classes.clone(),
                    own,
                    plan: (parts.iter())
                        .map(|w| plan_reach(rule, w, own, [true, true]))
                        .collect(),
                    results: (parts.iter())
                        .map(|w| WireResult::with(w.required(rule)))
                        .collect(),
                })
            })
            .collect();
        let far = |w: usize| of.iter().fold(0.0, |f: f64, r| f.max(r.plan[w]));
        Self {
            boxes: (wires.iter().enumerate())
                .map(|(w, wire)| around(&wire.points, far(w)))
                .collect(),
            wanted: (0..=255u8).filter(|c| wanted[*c as usize]).collect(),
            rules: of,
        }
    }

    /// Checks the points of `stretch`, the next ones of the source: `rules`
    /// and `wires` as given to [`PointRules::of`].
    ///
    /// Expected cost: about 0.1 µs a point and rule near a wire, on every
    /// core; the wires near the stretch indexed again. Exit clause: the
    /// stretch's own.
    pub fn check(
        &mut self,
        rules: &[Rule],
        wires: &[Wire],
        stretch: &Stretch,
    ) -> Result<(), String> {
        if self.rules.is_empty() {
            return Ok(());
        }
        let near: Vec<usize> = (0..wires.len())
            .filter(|&w| self.boxes[w].is_some_and(|(lo, hi)| stretch.squares.any_in(lo, hi)))
            .collect();
        if near.is_empty() {
            return Ok(());
        }
        let some: Vec<Wire> = near.iter().map(|&w| wires[w].clone()).collect();
        let mut sets: Vec<Option<WireSet>> = Vec::new();
        let mut checks: Vec<Option<PointCheck>> = Vec::new();
        for r in &self.rules {
            let rule = &rules[r.rule];
            let plan: Vec<f64> = near.iter().map(|&w| r.plan[w]).collect();
            let set = WireSet::within(checked_parts(rule, &some), r.own, None, &plan);
            let so_far = near.iter().map(|&w| r.results[w].clone()).collect();
            checks.push(Some(PointCheck::new(rule, &r.classes, &set).from(so_far)));
            sets.push(Some(set));
        }
        crate::point_blocks::check_points(&mut checks, &sets, &mut |visit| {
            (stretch.feed)(&self.wanted, visit)
        })?;
        for (r, check) in self.rules.iter_mut().zip(checks) {
            let found = check.map_or_else(Vec::new, |c| c.results);
            for (&w, found) in near.iter().zip(found) {
                r.results[w] = found;
            }
        }
        Ok(())
    }

    /// What rule `k` found, one result per wire (none: not a rule to
    /// points that is checked).
    pub(crate) fn take(&mut self, k: usize) -> Option<Vec<WireResult>> {
        let r = self.rules.iter_mut().find(|r| r.rule == k)?;
        Some(std::mem::take(&mut r.results))
    }
}

/// The box in plan around `points`, wider by `far` (none: no wire).
fn around(points: &[P3], far: f64) -> Option<Box2> {
    if points.len() < 2 {
        return None;
    }
    let mut lo = [f64::INFINITY; 2];
    let mut hi = [f64::NEG_INFINITY; 2];
    for p in points {
        for k in 0..2 {
            lo[k] = lo[k].min(p[k]);
            hi[k] = hi[k].max(p[k]);
        }
    }
    Some((lo.map(|v| v - far), hi.map(|v| v + far)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::case::{Outcome, RuleCheck, check_case, check_case_with};
    use crate::rules::RuleSet;

    type Point = (P3, u8);

    /// A wire of `section` at `y` over the spans along x from 0, 200 m
    /// each, 20 m up and 6 m of sag, a point every metre.
    fn wires_of(section: &str, y: f64) -> Vec<Wire> {
        (0..4)
            .map(|span| Wire {
                section: section.into(),
                span,
                circuit: "c".into(),
                phase: "L1".into(),
                points: (0..=200)
                    .map(|k| {
                        let u = f64::from(k) / 200.0;
                        let z = 20.0 - 24.0 * u * (1.0 - u);
                        [200.0 * span as f64 + f64::from(k), y, z]
                    })
                    .collect(),
                ends: vec![],
                potential: None,
                bundle: vec![],
                surface_radius: 0.0,
                polyline_error: 0.0,
                other_shape: false,
                under: None,
            })
            .collect()
    }

    /// Two routes 9 m apart, wires beside wires.
    fn wires() -> Vec<Wire> {
        let mut out = wires_of("A", 0.0);
        out.extend(wires_of("B", 9.0));
        out
    }

    fn rules() -> Vec<Rule> {
        RuleSet::parse(
            "[[rule]]\nname = \"near\"\ntarget = \"points\"\nclasses = [3, 5]\nradial = 6.0\n\
             vertical = 7.0\n\
             [[rule]]\nname = \"far\"\ntarget = \"points\"\nclasses = [5, 6]\nradial = 14.0\n\
             exclude_near_ends = 20.0\n\
             [[rule]]\nname = \"none\"\ntarget = \"points\"\nclasses = [9]\nradial = 3.0\n\
             [[rule]]\nname = \"wires\"\ntarget = \"same_line\"\nradial = 12.0\n\
             include_same_phase = true\n",
        )
        .unwrap()
        .rules
    }

    fn classes() -> Vec<Vec<u8>> {
        vec![vec![3, 5], vec![5, 6], vec![], vec![]]
    }

    fn targets<'a>(classes: &'a [Vec<u8>]) -> CaseTargets<'a> {
        CaseTargets {
            voltages: &[],
            other_voltages: &[],
            ground: None,
            surfaces: &[],
            point_classes: classes,
            points: None,
            other_wires: &[],
            min_reach: 0.0,
        }
    }

    /// The way before: every point at once.
    fn at_once(points: &[Point]) -> Vec<RuleCheck> {
        let classes = classes();
        let mut feed = |asked: &[u8], visit: &mut dyn FnMut(f64, f64, f64, u8)| {
            for (p, c) in points.iter().filter(|p| asked.contains(&p.1)) {
                visit(p[0], p[1], p[2], *c);
            }
            Ok(())
        };
        let targets = CaseTargets {
            points: Some(&mut feed),
            ..targets(&classes)
        };
        check_case(&rules(), "still", &wires(), targets).unwrap()
    }

    /// `points` in stretches of `size`.
    fn in_stretches(points: &[Point], size: usize) -> Vec<RuleCheck> {
        let (rules, wires, classes) = (rules(), wires(), classes());
        let mut found = PointRules::of(&rules, "still", &wires, &targets(&classes));
        for part in points.chunks(size) {
            let mut squares = Squares::default();
            part.iter().for_each(|(p, _)| squares.add(p[0], p[1]));
            let stretch = Stretch {
                feed: &|asked, visit| {
                    for (p, c) in part.iter().filter(|p| asked.contains(&p.1)) {
                        visit(p[0], p[1], p[2], *c);
                    }
                    Ok(())
                },
                squares: &squares,
            };
            found.check(&rules, &wires, &stretch).unwrap();
        }
        check_case_with(&rules, "still", &wires, targets(&classes), Some(found)).unwrap()
    }

    /// `n` points about the wires on a grid of half a metre, so that many
    /// are equally near and some come twice, in tiles of 50 m as a cloud
    /// gives them, not in the order of the line.
    fn points(n: usize) -> Vec<Point> {
        let mut state = 42u64;
        let mut next = |most: u64| {
            state = state.wrapping_mul(6_364_136_223_846_793_005);
            state = state.wrapping_add(1_442_695_040_888_963_407);
            (state >> 33) % most
        };
        let mut out: Vec<Point> = (0..n)
            .map(|_| {
                let at = |v: u64, from: f64| v as f64 * 0.5 + from;
                let p = [
                    at(next(1660), -15.0),
                    at(next(140), -30.0),
                    at(next(60), 0.0),
                ];
                (p, 3 + next(5) as u8)
            })
            .collect();
        let tile = |p: &Point| ((p.0[0] / 50.0).floor() as i64 * 7).rem_euclid(17);
        out.sort_by_key(tile);
        out
    }

    fn found(checks: &[RuleCheck], rule: usize) -> &[WireResult] {
        match &checks[rule].outcome {
            Outcome::Wires(w) => w,
            other => panic!("{other:?}"),
        }
    }

    /// Every result as with all the points at once, the way before: many
    /// points equally near, twice, near both routes; whatever the length
    /// of a stretch (one point; more than a block for the cores; all).
    #[test]
    fn stretches_give_the_results_of_all_points_at_once() {
        let few = points(3_000);
        let want = at_once(&few);
        for k in 0..2 {
            assert!(found(&want, k).iter().any(|r| r.radial_violations > 1));
        }
        for size in [1, 7, 250, 2_999, 3_000] {
            assert_eq!(in_stretches(&few, size), want, "stretches of {size}");
        }
        let many = points(200_000);
        let want = at_once(&many);
        for size in [30_000, 70_000, 150_000] {
            assert_eq!(in_stretches(&many, size), want, "stretches of {size}");
        }
        assert_eq!(in_stretches(&[], 1), at_once(&[]));
    }

    /// By hand: of two points equally near a wire the first of the source
    /// is kept, in one stretch or two; a point between the routes counts
    /// for both; one at the end of a stretch counts for the wire of the
    /// next stretch's spans, nearer than its own points.
    #[test]
    fn ties_shared_points_and_borders() {
        // Lowest of span 0: 14 m at x = 100.
        let left = ([100.0, -4.0, 14.0], 3);
        let right = ([100.0, 4.0, 14.0], 5);
        for size in [1, 2] {
            for two in [[left, right], [right, left]] {
                let r = in_stretches(&two, size);
                assert_eq!(r, at_once(&two));
                let hit = found(&r, 0)[0].radial.unwrap();
                assert_eq!((hit.target, hit.distance), (two[0].0, 4.0));
                assert_eq!(found(&r, 0)[0].radial_violations, 2);
            }
        }
        // 4 m from route A, 5 m from B.
        let r = in_stretches(&[right], 1);
        let near = [0, 4].map(|w| found(&r, 0)[w].radial.unwrap());
        assert_eq!(near.map(|h| h.distance), [4.0, 5.0]);
        assert_eq!(near.map(|h| h.target), [right.0; 2]);
        // The first stretch over span 0 ends 1 m into span 1, 2 m under
        // it; the second's points on span 1 are 5 m away.
        let mut points = vec![left, right, ([201.0, 0.0, 17.5], 3)];
        points.extend((0..3).map(|k| ([230.0 + f64::from(k), 5.0, 17.0], 3)));
        let r = in_stretches(&points, 3);
        assert_eq!(r, at_once(&points));
        assert_eq!(found(&r, 0)[1].radial.unwrap().target, points[2].0);
    }

    /// A stretch stopped in its middle is an error, never a result.
    #[test]
    fn a_stretch_stopped_is_an_error() {
        let (rules, wires, classes) = (rules(), wires(), classes());
        let mut found = PointRules::of(&rules, "still", &wires, &targets(&classes));
        let mut squares = Squares::default();
        squares.add(100.0, 0.0);
        let stretch = Stretch {
            feed: &|_, visit| {
                visit(100.0, 0.0, 12.0, 3);
                Err("stopped".into())
            },
            squares: &squares,
        };
        assert_eq!(
            found.check(&rules, &wires, &stretch),
            Err("stopped".to_owned())
        );
    }

    /// The squares never say "none" where a point is, by a look at each.
    #[test]
    fn squares_hold_their_points() {
        let points = points(300);
        let mut squares = Squares::default();
        assert!(!squares.any_in([-1e9; 2], [1e9; 2]));
        points.iter().for_each(|(p, _)| squares.add(p[0], p[1]));
        let mut empty = 0;
        for k in 0..400 {
            let lo = [
                f64::from(k % 40) * 25.0 - 100.0,
                f64::from(k / 40) * 15.0 - 80.0,
            ];
            for w in [0.0, 10.0, 90.0, 5_000.0] {
                let hi = lo.map(|v| v + w);
                let inside = |p: &Point| (0..2).all(|k| (lo[k]..=hi[k]).contains(&p.0[k]));
                let any = squares.any_in(lo, hi);
                assert!(any || !points.iter().any(inside), "{lo:?} {hi:?}");
                empty += usize::from(!any);
            }
        }
        assert!(empty > 100);
    }
}
