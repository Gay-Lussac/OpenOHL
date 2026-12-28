// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! What is said of the groundwater where it is not the same everywhere: under
//! the feet of a frame, and under one pad, slab or block.

use ohl_core::units::Angle;
use ohl_foundation_model::ground::GroundProfile;
use ohl_foundation_model::origin::Given;
use ohl_foundation_model::units::WATER;

use crate::Input;
use crate::column::SAID;
use crate::footings::Held;
use crate::site::Site;

/// Said of footings that beams tie where the water does not stand as high over
/// the underside of each: the frame has it high under all or down under all.
pub(crate) fn by_foot(sites: &[Site]) -> Option<String> {
    let over = |s: &Site| {
        let depth = s.top + s.depth;
        s.water.map_or(0.0, |w| (depth - w).max(0.0))
    };
    let least = sites.iter().map(over).fold(f64::INFINITY, f64::min);
    let most = sites.iter().map(over).fold(0.0, f64::max);
    if most - least < SAID {
        return None;
    }
    let weighs = |s: &Site| Some(Held::of(s).ok()?.weight());
    let off = (sites.iter())
        .filter_map(|s| Some(weighs(s.low.as_deref()?)? - weighs(s)?))
        .fold(0.0, f64::max);
    Some(format!(
        "NOT ON THE SAFE SIDE: over the underside of one footing of the frame the water stands up \
         to {:.2} m higher than over another's, and the frame is calculated with it at its highest \
         under all four or down at the underside under all four. High under some of them only is \
         left out: it takes up to {:.0} kN off one footing and not off the next, which bends and \
         twists the beams more and presses more on the ground; safe once it is calculated too, \
         with a borehole at each foot, the water in some and none in the others (page Ground \
         layers, *No water down to*: `no_water_to`), each way round. \"The feet give\" does not \
         do that",
        most - least,
        off / 1e3
    ))
}

/// Said of footings that beams tie where the water stands over their
/// undersides: only its two ends are calculated.
pub(crate) fn in_between(sites: &[Site]) -> Option<String> {
    let over = |s: &Site| s.water.map_or(0.0, |w| s.top + s.depth - w);
    (sites.iter().any(|s| over(s) >= SAID)).then(|| {
        "NOT ON THE SAFE SIDE: the frame is calculated with the water at its highest and down at \
         the underside, and with no level in between: there a footing can be about to come up while \
         the beams still get most of its load, and they are twisted more or a footing tips sooner \
         than at either end; safe once it is calculated too with the water at some levels in \
         between (page Ground layers, *Its depth*: `[water] depth`, *Groundwater at*: \
         `water` of the boreholes)"
            .into()
    })
}

/// Said where a layer that holds water back lies over one that does not, near
/// the underside: in the lower one the water can stand under pressure. (What
/// has an undrained strength given counts as such a layer. Water given below it
/// is that of the lower one: nothing to say.)
pub(crate) fn pressed(sites: &[Site], input: &Input) -> Option<String> {
    if input.foundation.embedded.is_some() {
        return None;
    }
    let of = |site: &Site| {
        let deep = site.top + site.depth;
        let [b, l] = site.plan;
        let ground = &site.ground;
        let stands = ground.water_taken(f64::INFINITY).depth?;
        let mut top = 0.0;
        let mut found = None;
        for two in ground.layers.windows(2) {
            let to = two[0].to?.si();
            let (tight, below) = (&two[0], &two[1]);
            // (Ends at once where it is not there.)
            let there = to > top && below.to.is_none_or(|t| t.si() > to);
            if there
                && tight.undrained_strength.is_some()
                && below.undrained_strength.is_none()
                && stands < to
                && to <= deep + b.max(l)
            {
                found = Some((tight.name.clone(), below.name.clone(), to));
            }
            top = to;
        }
        let (tight, below, to) = found?;
        // What has to be lifted, dry: the foundation with what lies on it, and
        // the ground between it and the lower layer.
        let lifts = (|| {
            let dry = site.low.as_deref().unwrap_or(site);
            let on = Held::of(dry).ok()?.weight() / (b * l);
            let stress = |z| ground.effective_stress(z, None).ok();
            let from = to.max(deep);
            let under = stress(from)? - stress(deep)?;
            Some((on + under) / WATER.si() - from)
        })();
        Some((lifts, tight, below, to))
    };
    // (Where it takes the least.)
    let (lifts, tight, below, to) = (sites.iter().filter_map(of)).min_by(|a, b| {
        let of = |v: Option<f64>| v.unwrap_or(f64::INFINITY);
        of(a.0).total_cmp(&of(b.0))
    })?;
    let takes = lifts.map_or(String::new(), |up| {
        format!(
            " With no load on it that takes water standing {:.1} m {} the surface, with a leg \
             that pulls less.",
            up.abs(),
            if up < 0.0 { "below" } else { "above" }
        )
    });
    Some(format!(
        "NOT ON THE SAFE SIDE: {tight} holds water back, and in {below} below it, from {to:.1} m \
         down, the water can stand under pressure, higher than the groundwater given: it then lifts \
         the foundation, or the open pit before it is built, from below. That is not \
         calculated.{takes} Safe once the level is measured in that layer and the groundwater \
         given is no lower"
    ))
}

/// The water over a foundation's underside, taken in the calculation as in the
/// middle all over.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Tilt {
    /// How high it stands over the underside at the least and at the most, m,
    /// and in the middle.
    least: f64,
    most: f64,
    middle: f64,
    /// Left out by that: the moment of its pressure, N·m, and what it lifts
    /// more than taken, N.
    moment: f64,
    lift: f64,
}

/// Parts of the underside each way that are looked at.
const PARTS: usize = 20;

impl Tilt {
    /// `over`: how high the water stands over the underside, so far right and
    /// ahead of its middle, m; the underside `b` × `l`.
    ///
    /// A plane pressure p over b × l, ± p at the edges, has the moment
    /// p·b²·l/6. Where some of the underside is dry, or boreholes bend the
    /// level (`plane`: they do not), every part counts with the most water at
    /// its corners where that adds to the moment, and with the least where it
    /// takes off: the moment and the lift are too large rather than too small.
    fn of(over: impl Fn([f64; 2]) -> Option<f64>, [b, l]: [f64; 2], plane: bool) -> Option<Self> {
        let step = |k: usize| k as f64 / PARTS as f64 - 0.5;
        let mut at = Vec::with_capacity(PARTS + 1);
        for i in 0..=PARTS {
            let row = (0..=PARTS).map(|j| over([b * step(i), l * step(j)]));
            at.push(row.collect::<Option<Vec<f64>>>()?);
        }
        let all = || at.iter().flatten().copied();
        let (least, most) = (
            all().fold(f64::INFINITY, f64::min),
            all().fold(0.0, f64::max),
        );
        let middle = over([0.0; 2])?;
        let mut out = Self {
            least,
            most,
            middle,
            moment: 0.0,
            lift: 0.0,
        };
        let last = PARTS;
        if plane && least > 0.0 {
            let of = |rise: f64, b: f64, l: f64| WATER.si() * 0.5 * rise * b * b * l / 6.0;
            out.moment = of(at[last][0] - at[0][0], b, l).hypot(of(at[0][last] - at[0][0], l, b));
            return Some(out);
        }
        let part = WATER.si() * b * l / (PARTS * PARTS) as f64;
        // (Right, left, ahead, back.)
        let mut turns = [0.0_f64; 4];
        for i in 0..PARTS {
            for j in 0..PARTS {
                let four = [at[i][j], at[i + 1][j], at[i][j + 1], at[i + 1][j + 1]];
                let high = four.into_iter().fold(0.0, f64::max);
                let low = four.into_iter().fold(f64::INFINITY, f64::min);
                let half = 0.5 / PARTS as f64;
                for (k, arm) in [b * (step(i) + half), l * (step(j) + half)]
                    .into_iter()
                    .enumerate()
                {
                    for (way, arm) in [arm, -arm].into_iter().enumerate() {
                        turns[2 * k + way] += part * arm * if arm > 0.0 { high } else { low };
                    }
                }
                out.lift += part * (high - middle);
            }
        }
        out.moment = turns[0].max(turns[1]).hypot(turns[2].max(turns[3]));
        out.lift = out.lift.max(0.0);
        Some(out)
    }

    /// How far it is anywhere from the water in the middle, m.
    fn off(&self) -> f64 {
        (self.most - self.middle).max(self.middle - self.least)
    }
}

/// The water under what stands `deep` m in `ground` at `at`, with the
/// underside `plan`. None: the ground does not say it anywhere there.
fn under(ground: &GroundProfile, at: [f64; 2], plan: [f64; 2], deep: f64) -> Option<Tilt> {
    // (Heights that nobody gave: level, as between the boreholes. That the
    // slope is not given is said of the ground.)
    let surface = |at| ground.surface_at(at).unwrap_or(0.0);
    let middle = surface(at);
    let over = |[right, ahead]: [f64; 2]| {
        let at = [at[0] + right, at[1] + ahead];
        // (How deep the underside, which is level, lies there.)
        let deep = deep + surface(at) - middle;
        let water = ground.under(at).ok()?.water_taken(deep).depth;
        // (None down to there: dry, which is as low as the underside.)
        Some(water.map_or(0.0, |w| (deep - w).max(0.0)))
    };
    Tilt::of(over, plan, ground.boreholes.is_empty())
}

/// Every way the ground can fall to where that is not given: `ground` itself,
/// or once for each.
fn every_way(ground: &GroundProfile, [b, l]: [f64; 2]) -> Vec<GroundProfile> {
    const WAYS: u8 = 16;
    let falls = (ground.slope.as_ref()).is_some_and(|s| s.value.si() > 0.0);
    if !falls || ground.slope_direction.is_some() {
        return vec![ground.clone()];
    }
    (0..WAYS)
        .map(|k| f64::from(k) * std::f64::consts::TAU / f64::from(WAYS))
        // (Towards a corner of the underside.)
        .chain([b.atan2(l)])
        .map(|way| {
            let mut out = ground.clone();
            out.slope_direction = Some(Given::plain(Angle::from_si(way)));
            out
        })
        .collect()
}

/// Said where the water is not level under a foundation that it lifts: more
/// under one edge than under the other.
pub(crate) fn tilts(sites: &[Site], input: &Input) -> Option<String> {
    // (A pole's weight in the water is not counted.)
    if input.foundation.embedded.is_some() {
        return None;
    }
    let level = |g: &GroundProfile| {
        !g.lies_uneven() && g.slope.as_ref().is_none_or(|s| s.value.si() == 0.0)
    };
    if level(input.ground) {
        return None;
    }
    let mut worst: Option<Tilt> = None;
    for (site, foot) in sites.iter().zip(&input.loads.feet) {
        let at = [foot.position[0], foot.position[1]];
        for ground in every_way(input.ground, site.plan) {
            let Some(one) = under(&ground, at, site.plan, site.top + site.depth) else {
                continue;
            };
            if one.off() >= SAID && worst.is_none_or(|w| one.moment > w.moment) {
                worst = Some(one);
            }
        }
    }
    let w = worst?;
    let (lifts, added) = if w.lift > 0.0 {
        (
            format!(" and a lift of up to {:.1} kN more", w.lift / 1e3),
            "moment and that lift",
        )
    } else {
        (String::new(), "moment")
    };
    Some(format!(
        "NOT ON THE SAFE SIDE: the water does not stand level under the foundation: {:.2} m over \
         its underside at one place, {:.2} m at another, {:.2} m in the middle, as it is taken \
         everywhere. It lifts one side more. Left out is a moment of up to {:.1} kN\u{b7}m on the \
         underside{lifts}; safe with that {added} added to the loads, the way that is worse",
        w.most,
        w.least,
        w.middle,
        w.moment / 1e3
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The moment and the lift by many small parts.
    fn summed(over: impl Fn([f64; 2]) -> f64, [b, l]: [f64; 2]) -> (f64, f64) {
        const N: usize = 800;
        let part = WATER.si() * b * l / (N * N) as f64;
        let mid = |k: usize| (k as f64 + 0.5) / N as f64 - 0.5;
        let (mut x, mut y, mut lift) = (0.0, 0.0, 0.0);
        for i in 0..N {
            for j in 0..N {
                let at = [b * mid(i), l * mid(j)];
                let p = part * over(at);
                x += p * at[0];
                y += p * at[1];
                lift += p - part * over([0.0; 2]);
            }
        }
        (x.hypot(y), lift.max(0.0))
    }

    /// Level that is a plane, a dry edge, a dry middle with one wet corner, and
    /// a level bent by a borehole in the middle: never less than what is there,
    /// and not much more.
    #[test]
    fn the_moment_left_out_is_never_too_small() {
        let plan = [9.0, 6.0];
        type Level = fn([f64; 2]) -> f64;
        let levels: [(&str, Level); 6] = [
            ("plane", |[x, y]| 1.0 + 0.1 * x + 0.05 * y),
            ("dry edge", |[x, _]| (0.2 + 0.2 * x).max(0.0)),
            ("dry middle", |[x, _]| (0.3 * x - 0.5).max(0.0)),
            ("wet corner", |[x, y]| (0.3 * x + 0.3 * y - 0.6).max(0.0)),
            ("wet middle", |[x, y]| (1.0 - 0.4 * x.hypot(y)).max(0.0)),
            ("bent", |[x, y]| 0.5 + 0.2 * x.max(0.0) + 0.1 * y.min(0.0)),
        ];
        for (name, over) in levels {
            let (moment, lift) = summed(over, plan);
            let plane = name == "plane";
            let t = Tilt::of(|at| Some(over(at)), plan, plane).unwrap();
            // (Of the whole water at its most.)
            let whole = WATER.si() * t.most * plan[0] * plan[1];
            assert!(t.moment >= moment * (1.0 - 1e-5), "{name}: {t:?} {moment}");
            assert!(t.lift >= lift * (1.0 - 1e-5), "{name}: {t:?} {lift}");
            let near = if plane { 1e-5 } else { 0.03 };
            assert!(
                t.moment - moment < near * whole * plan[0],
                "{name}: {t:?} {moment}"
            );
            assert!(t.lift - lift < 0.1 * whole, "{name}: {t:?} {lift}");
        }
    }
}
