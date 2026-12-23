// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The push of the ground uphill: on a slope the ground stands higher on one
//! side of a footing or a block than on the other, and pushes it downhill all
//! the time. Own derivation:
//!
//! Where the surface falls by θ without end, every stress depends on the
//! depth below the surface alone. On an upright face at the depth d the
//! ground at rest presses with \\( K_\theta \gamma d \\). An upright column
//! of the ground, A in plan and D deep, has faces whose depths differ by its
//! length times tan θ: the pressures on them do not cancel, and leave
//!
//! \\[ H = K_\theta \tan\theta \, A \int_0^D \gamma \, dz, \quad
//!    K_\theta = (1 - \sin\varphi)(1 + \sin\theta) \\]
//!
//! downhill, evenly over the depth. The foundation with the ground straight
//! above its pad stands in the place of that column. The pressure at rest is
//! J. Jaky's on level ground; the second factor makes it
//! \\( \cos^2\varphi \\) at θ = φ, the only pressure at which such a slope
//! still stands (Rankine), and never less than its active pressure between.
//! Water that falls as the surface does pushes in the same way with its whole
//! weight.
//!
//! On a terrace, level on one side and rising or falling right at the other,
//! both faces are as deep, and one presses with \\( K_\theta \\), the other
//! with \\( K_0 \\): \\( (K_\theta - K_0) \int_0^D \sigma'_v \, dz \\) per
//! metre of its width. The larger of the two counts there.
//!
//! Level ground on both sides takes of the push what [`left`] says; on one
//! side it takes nothing.

use std::f64::consts::PI;

use ohl_core::units::Length;
use ohl_foundation_model::ground::GroundProfile;
use ohl_foundation_model::loads::{FootLoad, SupportLoads};
use ohl_foundation_model::origin::Missing;
use ohl_foundation_model::units::WATER;
use serde::Serialize;

use crate::result::{CaseResult, FootResult, Kind, MethodResult, Results};
use crate::site::Site;
use crate::{Input, footings, value};

/// The push on the foundation of one foot, in every load case.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Push {
    /// The foot.
    pub foot: String,
    /// The force, level, N.
    pub force: f64,
    /// How high above the foundation's underside it acts, m.
    pub above: f64,
    /// The way it acts, right of the line and along it; none: the way the
    /// ground falls to is not given, and it is taken as each load case pushes
    /// the foot.
    pub way: Option<[f64; 2]>,
    /// The foot above the underside, m.
    #[serde(skip)]
    height: f64,
}

/// The ground at rest against an upright face over its vertical stress,
/// where the surface falls by `slope`; a friction angle not given: the most
/// ground that never carried more than now can press with.
fn at_rest(friction_angle: Option<f64>, slope: f64) -> f64 {
    (1.0 - friction_angle.map_or(0.0, f64::sin)) * (1.0 + slope.sin())
}

/// What level ground as far as `level` m on both sides leaves of the push on a
/// foundation `depth` m deep, a share: in an elastic half-space, whose surface
/// carries the ground that rises beyond that on one side and lacks what falls
/// away on the other, without end. A. Flamant's line load q at the distance x
/// presses level on an upright line down to the depth D with
/// \\( q D^2 / \pi(x^2 + D^2) \\); the difference between the two faces of a
/// block, summed over both sides, over the same with the slope at its edge:
///
/// \\[ s = \frac{2}{\pi} \arctan\frac{D}{l} \\]
///
/// at the most, for a narrow block.
fn left(level: f64, depth: f64) -> f64 {
    2.0 / PI * depth.atan2(level)
}

/// A push of which less is left is left out.
const LITTLE: f64 = 0.05;

/// The share of the push that counts: all of it, unless the ground is level
/// on both sides.
fn counts(ground: &GroundProfile, depth: f64) -> f64 {
    match (&ground.level_beside, &ground.level_uphill) {
        (Some(a), Some(b)) => left(a.value.si().min(b.value.si()), depth),
        _ => 1.0,
    }
}

/// The push on a part of the foundation, N, and its moment about the depth it
/// ends at, N·m.
#[derive(Default)]
struct Pressed {
    /// Per m² in plan, the slope going on.
    column: [f64; 2],
    /// Per metre of width, on a terrace.
    face: [f64; 2],
}

impl Pressed {
    /// Of a part `area` m² in plan and `wide` m across the slope: the larger.
    fn on(&self, area: f64, wide: f64) -> [f64; 2] {
        [0, 1].map(|i| (area * self.column[i]).max(wide * self.face[i]))
    }
}

/// The push down to `depth` m below the real surface.
fn pressed(site: &Site, input: &Input, slope: f64, depth: f64) -> Result<Pressed, Missing> {
    let ground = site.profile();
    let terrace = ground.level_beside.is_some() || ground.level_uphill.is_some();
    let water = site.water.unwrap_or(f64::INFINITY).min(depth);
    let mut cuts = vec![0.0, water, depth];
    cuts.extend((ground.layers.iter()).filter_map(|l| l.to.map(Length::si)));
    cuts.retain(|z| (0.0..=depth).contains(z));
    cuts.sort_by(f64::total_cmp);
    let mut out = Pressed::default();
    for w in cuts.windows(2) {
        let mid = 0.5 * (w[0] + w[1]);
        let layer = &ground.layers[ground.layer_at(mid)];
        let [a, b] = [
            ground.effective_stress(w[0], site.water)?,
            ground.effective_stress(w[1], site.water)?,
        ];
        let angle = layer.friction_angle.as_ref().map(|a| a.value.si());
        let k = at_rest(angle, slope);
        let force = k * (b - a) * slope.tan();
        out.column[0] += force;
        out.column[1] += force * (depth - mid);
        if terrace {
            let (more, h) = (k - at_rest(angle, 0.0), w[1] - w[0]);
            out.face[0] += more * h * (a + b) / 2.0;
            out.face[1] +=
                more * h * ((depth - w[0]) * (2.0 * a + b) + (depth - w[1]) * (a + 2.0 * b)) / 6.0;
        }
    }
    // (Its own slope, else along with the surface.)
    let own = (input.ground.water.as_ref())
        .filter(|w| w.depth.is_some())
        .and_then(|w| w.slope.as_ref());
    let falls = own.map_or(slope, |a| a.value.si());
    let force = WATER.si() * (depth - water) * falls.tan();
    out.column[0] += force;
    out.column[1] += force * (depth - water) / 2.0;
    Ok(out)
}

/// The push on one foundation with one state of the groundwater, N, and its
/// moment about the underside, N·m.
fn on(site: &Site, input: &Input, slope: f64) -> Result<[f64; 2], Missing> {
    let depth = site.top + site.depth;
    let (area, wide) = if site.round {
        (PI / 4.0 * site.width.powi(2), site.width)
    } else {
        // (Across the way it falls; not given: the diagonal.)
        let across = (site.way()).map_or(site.plan[0].hypot(site.plan[1]), |[x, y]| {
            site.plan[1] * x.abs() + site.plan[0] * y.abs()
        });
        (site.plan[0] * site.plan[1], across)
    };
    let mut out = pressed(site, input, slope, depth)?.on(area, wide);
    // (Half of each beam that meets in the footing.)
    if let Some(f) = &input.foundation.frame {
        let under = f.underside.si();
        let long: f64 = [0, 1]
            .map(|i| {
                let at = || input.loads.feet.iter().map(|f| f.position[i]);
                let apart = at().fold(f64::NEG_INFINITY, f64::max) - at().fold(f64::MAX, f64::min);
                (apart - site.plan[i]).max(0.0)
            })
            .iter()
            .sum();
        let half = long / 2.0;
        let [force, moment] = pressed(site, input, slope, under)?.on(f.width.si() * half, half);
        out[0] += force;
        out[1] += moment + force * (depth - under);
    }
    Ok(out)
}

/// The push on every foot of `input`; none where the ground is level, or
/// level so far on both sides that hardly any of it is left ([`left_out`]).
/// The error is what is missing.
pub(crate) fn pushes(sites: &[Site], input: &Input) -> Result<Vec<Push>, Missing> {
    let mut out = Vec::new();
    for (site, foot) in sites.iter().zip(&input.loads.feet) {
        let Some(falls) = site.falls() else {
            continue;
        };
        let depth = site.top + site.depth;
        let share = counts(input.ground, depth);
        if share < LITTLE {
            continue;
        }
        // (The larger of both states of the water, force and moment each.)
        let mut most = [0.0_f64; 2];
        for s in site.waters() {
            let of = on(s, input, falls.angle)?;
            most = [0, 1].map(|i| most[i].max(share * of[i]));
        }
        if most[0] > 0.0 {
            out.push(Push {
                foot: foot.id.clone(),
                force: most[0],
                // (A pole takes it at the surface: over the depth it bends
                // it more than one force at half of it.)
                above: if site.embedded {
                    depth
                } else {
                    most[1] / most[0]
                },
                way: site.way(),
                height: site.foot + depth,
            });
        }
    }
    Ok(out)
}

/// Said where the ground slopes and level ground on both sides takes the push
/// away.
pub(crate) fn left_out(sites: &[Site], ground: &GroundProfile) -> Option<String> {
    let far = |s: &Site| counts(ground, s.top + s.depth);
    let share = (sites.iter().filter(|s| s.falls().is_some()).map(far)).reduce(f64::max)?;
    Some(format!(
        "the push of the ground uphill is left out: with level ground as far as given on both \
         sides {:.0} % of it is left at the most, by the elastic half-space",
        (share * 100.0).ceil()
    ))
}

impl Push {
    /// It as a load at the foot, `times` as large, beside `load`.
    pub(crate) fn load(&self, load: &FootLoad, times: f64) -> FootLoad {
        let unit = |v: [f64; 2]| {
            let long = v[0].hypot(v[1]);
            (long > 0.0).then(|| v.map(|v| v / long))
        };
        // (The way the moment (mx, my) overturns: (my, −mx).)
        let way = (self.way)
            .or_else(|| unit([load.force[0], load.force[1]]))
            .or_else(|| unit([load.moment[1], -load.moment[0]]))
            .unwrap_or([0.0, 1.0]);
        let [x, y] = way.map(|w| times * self.force * w);
        // Below the foot by:
        let below = self.height - self.above;
        FootLoad {
            force: [x, y, 0.0],
            moment: [below * y, -(below * x), 0.0],
        }
    }

    /// `load` with it.
    pub(crate) fn with(&self, load: &FootLoad, times: f64) -> FootLoad {
        let own = self.load(load, times);
        FootLoad {
            force: [0, 1, 2].map(|i| load.force[i] + own.force[i]),
            moment: [0, 1, 2].map(|i| load.moment[i] + own.moment[i]),
        }
    }
}

/// `loads` with the pushes on their feet, in each case `times` as large.
pub(crate) fn added(loads: &SupportLoads, all: &[Push], times: &[f64]) -> SupportLoads {
    let mut out = loads.clone();
    for (k, c) in out.cases.iter_mut().enumerate() {
        let times = times.get(k).copied().unwrap_or(1.0);
        for (foot, load) in loads.feet.iter().zip(&mut c.feet) {
            if let Some(p) = all.iter().find(|p| p.foot == foot.id) {
                *load = p.with(load, times);
            }
        }
    }
    out
}

/// Said where the push would help.
const HELPS: &str = "the push of the ground uphill would help here: not counted (safe side)";

/// How bad a case is, to compare the two answers for the same load.
fn rank(kind: Kind, c: &CaseResult) -> (u8, f64) {
    match footings::rank(c) {
        (0, _) if c.ratio.is_none() && kind == Kind::Rotation => (0, c.tilt().unwrap_or(0.0)),
        r => r,
    }
}

/// The largest forces in the beams of `a` or `b`, whichever is larger, each
/// with where it is and what goes with it.
fn larger_forces(a: &mut CaseResult, b: &CaseResult) {
    for symbol in ["M+", "M−", "V", "N+", "N−", "T", "M_h"] {
        let at = |c: &CaseResult| c.values.iter().position(|v| v.symbol == symbol);
        let Some(from) = at(b) else { continue };
        // (With the first two goes the axial force, right behind.)
        let long = if symbol.starts_with('M') && symbol != "M_h" {
            2
        } else {
            1
        };
        let theirs = b.values.iter().skip(from).take(long).cloned();
        match at(a) {
            Some(k) if a.values[k].value >= b.values[from].value => {}
            Some(k) => {
                let end = (k + long).min(a.values.len());
                a.values.splice(k..end, theirs);
            }
            None => a.values.extend(theirs),
        }
    }
}

/// Keeps per case the worse of `with` the push and `without` it.
fn worse_of(with: &mut MethodResult, without: &MethodResult) {
    let kind = with.kind;
    for (a, b) in with.cases.iter_mut().zip(&without.cases) {
        if kind == Kind::Forces {
            let more = |c: &CaseResult| c.value("M").unwrap_or(0.0);
            let (mut most, other) = if more(b) > more(a) {
                (b.clone(), a.clone())
            } else {
                (a.clone(), b.clone())
            };
            larger_forces(&mut most, &other);
            most.open = most.open.or(other.open);
            *a = most;
            continue;
        }
        let beside = [a.ratio_without_beside, b.ratio_without_beside];
        if rank(kind, b) > rank(kind, a) {
            *a = b.clone();
            a.notes.push(HELPS.to_owned());
        }
        if a.ratio_without_beside.is_some() {
            a.ratio_without_beside = beside.into_iter().flatten().reduce(f64::max);
        }
    }
    with.govern(|c| match kind {
        Kind::Forces => c.value("M").unwrap_or(0.0),
        Kind::Rotation => c.tilt().unwrap_or(0.0),
        _ => 0.0,
    });
}

/// The results `with` the push, in each case the worse of them and those
/// `without`: it does not count where it helps.
pub(crate) fn worse(mut with: Results, without: &Results) -> Results {
    for (a, b) in with.feet.iter_mut().zip(&without.feet) {
        let mut methods = std::mem::take(&mut a.methods);
        for (a, b) in methods.iter_mut().zip(&b.methods) {
            worse_of(a, b);
        }
        *a = FootResult::new(&a.foot, methods, a.lowest.len());
    }
    let whole = with
        .whole
        .iter_mut()
        .chain(&mut with.movement)
        .chain(&mut with.frame);
    for (a, b) in whole.zip(without.together()) {
        worse_of(a, b);
    }
    with
}

/// Puts the pushes into `r`: their own place in it, a value beside every
/// load of a foot, and what is said.
pub(crate) fn say(r: &mut Results, all: Vec<Push>, times: &[f64], sites: &[Site]) {
    for f in &mut r.feet {
        let Some(p) = all.iter().find(|p| p.foot == f.foot) else {
            continue;
        };
        for c in f.methods.iter_mut().flat_map(|m| &mut m.cases) {
            let counts = !c.notes.iter().any(|n| n == HELPS);
            let times = times.get(c.case).copied().unwrap_or(1.0);
            let force = if counts { times * p.force } else { 0.0 };
            c.values.push(value(IN_LOADS, "H_g", force, "N"));
        }
    }
    let Some(most) = all.iter().max_by(|a, b| a.force.total_cmp(&b.force)) else {
        return;
    };
    r.measures.extend([
        value(OF_FOOT, "H_g", most.force, "N"),
        value("how high above the underside it acts", "", most.above, "m"),
    ]);
    r.notes.push(format!(
        "the ground uphill pushes the foundation downhill all the time: {} (own derivation, ground \
         at rest). In every load case, beside the structure's loads and not among them; where it \
         would help it does not count",
        all.iter()
            .map(|p| format!(
                "foot {} {:.1} kN, {:.2} m above the underside",
                p.foot,
                p.force / 1e3,
                p.above
            ))
            .collect::<Vec<_>>()
            .join("; ")
    ));
    let ground = sites[0].profile();
    match (&ground.level_beside, &ground.level_uphill) {
        (Some(_), Some(_)) => {
            let share = |s: &Site| counts(ground, s.top + s.depth);
            let most = sites.iter().map(share).fold(0.0, f64::max);
            r.notes.push(format!(
                "of that push {:.0} % counts, with the level ground given on both sides, the \
                 nearer side taken for both (elastic half-space, safe side)",
                (most * 100.0).ceil()
            ));
        }
        (Some(_), None) => r.notes.push(
            "level ground downhill takes nothing off that push: the ground can rise right behind the \
             foundation; `level_uphill`, the level ground on that side, would"
                .into(),
        ),
        (None, Some(_)) => r.notes.push(
            "level ground uphill alone takes nothing off that push: the ground falls away right at \
             the foundation; `level_beside`, the level ground on that side, would"
                .into(),
        ),
        (None, None) => {}
    }
    if all.iter().any(|p| p.way.is_none()) {
        // (One round pole: the same any way, and its push at the surface
        // with the case's own force is the most there can be.)
        if sites.len() == 1 && sites[0].embedded && sites[0].round {
            r.notes.push(
                "the way the ground falls to is not given: its push is taken as each load case \
                 pushes the pole, the worst for a round one (safe side)"
                    .into(),
            );
        } else {
            r.not_calculated.push(
                "NOT ON THE SAFE SIDE: the way the ground falls to is not given, and its push \
                 downhill is taken as each load case pushes each foot. A base with corners can tip or \
                 give way sooner with a smaller load across it, and under a structure as a whole the \
                 ground pushes every foot the same way; safe once `slope_direction` is given"
                    .into(),
            );
        }
    }
    r.not_calculated.push(
        "NOT ON THE SAFE SIDE: the push of the ground uphill is that of ground at rest which never \
         carried more than now; ground that did (under ice, or under ground since worn away) or was \
         rammed presses more, twice as much or above that; so does a slope that creeps; safe with a \
         push measured, or level ground far on both sides"
            .into(),
    );
    r.from_uphill = all;
}

/// The value among the measures: what a plugin gets beside the loads.
const OF_FOOT: &str = "push of the ground uphill on a foot's foundation, downhill, in every load \
                       case, not among the structure's loads";

/// The value beside the loads of a case.
const IN_LOADS: &str = "in the demand the push of the ground uphill, not from the structure";

/// Said where it could not be calculated.
pub(crate) fn not_known(m: &Missing) -> String {
    format!(
        "NOT ON THE SAFE SIDE: the ground uphill pushes the foundation downhill all the time, and \
         how much is not calculated: {m}; safe once that is given"
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Between the active pressure of such a slope and the only one at which
    /// it still stands; on level ground Jaky's.
    #[test]
    fn at_rest_lies_above_the_active_pressure_of_the_slope() {
        for phi in [15f64, 25.0, 35.0, 45.0].map(f64::to_radians) {
            assert!((at_rest(Some(phi), 0.0) - (1.0 - phi.sin())).abs() < 1e-12);
            assert!((at_rest(Some(phi), phi) - phi.cos().powi(2)).abs() < 1e-12);
            for k in 0..=100 {
                let slope = phi * f64::from(k) / 100.0;
                // Rankine's, on an upright face, its level part.
                let root = (slope.cos().powi(2) - phi.cos().powi(2)).max(0.0).sqrt();
                let active = slope.cos().powi(2) * (slope.cos() - root) / (slope.cos() + root);
                assert!(at_rest(Some(phi), slope) >= active - 1e-9, "{k}");
            }
        }
    }
    /// Line loads on both sides, summed: ground rising from 0 at `l` m
    /// uphill, lacking the same downhill; the level force on a block `b` m
    /// long over that of the slope without end is never above the share.
    #[test]
    fn what_level_ground_leaves_by_line_loads() {
        for (depth, b) in [(2.5, 2.0), (3.0, 0.1)] {
            for l in [0.0, 1.0, 5.0, 30.0] {
                let on = |x: f64| depth * depth / (PI * (x * x + depth * depth));
                let (mut sum, mut before) = (0.0, 0.0);
                for k in 1..=20_000 {
                    let to = 1.0006_f64.powi(k) - 1.0;
                    let at = 0.5 * (to + before);
                    sum += 2.0 * at * (to - before) * (on(l + at) - on(l + b + at));
                    before = to;
                }
                let exact = sum / (b * depth);
                let share = left(l, depth);
                assert!(exact <= share * 1.001, "{exact} {share}");
                // (Nearly it for a narrow one.)
                assert!(b > 1.0 || exact > 0.97 * share, "{exact} {share}");
            }
        }
        // Twice as far as it is deep: 30 % is left. Below 5 % from 12.7.
        assert!((left(2.0, 1.0) - 0.2952).abs() < 1e-4);
        assert!(left(12.6, 1.0) > LITTLE && left(12.8, 1.0) < LITTLE);
    }
}
