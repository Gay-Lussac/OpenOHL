// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Each method put to work on a foundation in its ground: the values it
//! takes, what is missing for it, its assumptions, its load cases.

use ohl_foundation_model::foundation::Fill;
use ohl_foundation_model::ground::Layer;
use ohl_foundation_model::loads::{CaseLoads, FootLoad};
use ohl_foundation_model::origin::Missing;

use crate::along::in_proportion;
use crate::beam::{At, Beam, Head as Push, Solved, Stop};
use crate::broms::{self, Clay, Sand};
use crate::downhill;
use crate::footings;
use crate::hays;
use crate::ivey::{self, Strength};
use crate::result::{
    Assumption, CaseResult, Demand, EQUILIBRIUM, Head, Kind, MethodResult, Side, Station, Value,
};
use crate::root;
use crate::search::in_parallel;
use crate::site::Site;
use crate::springs::{Body, Load, State};
use crate::sulzberger::Block;
use crate::{Input, value};

/// Depths at which the pressure on the sides is held against the ground's
/// passive pressure.
const DEPTHS: u32 = 100;

/// Every method for the foundation, those with a value missing included.
pub fn all(site: &Site, input: &Input) -> Vec<MethodResult> {
    if site.pad() {
        return footings::all(site, input);
    }
    let mut out = vec![
        broms_sand(site, input),
        broms_clay(site, input),
        hays_clay(site, input),
    ];
    let own = out.len();
    if site.embedded {
        out.push(ground_in_equilibrium(site, input));
    }
    if site.round {
        out.push(ivey_pier(site, input));
    }
    if !site.embedded {
        out.push(sulzberger_block(site, input));
    }
    out.push(in_equilibrium(site, input));
    if site.embedded {
        let bends = pole_that_bends(site, input);
        tips(&mut out[own], &bends);
        out.push(bends);
    }
    let (beside, under) = (beside_on_a_slope(site), under_on_a_slope(site));
    for m in &mut out {
        if m.id == IVEY {
            if site.falls_beside().is_some() {
                m.assumptions.push(not_safe_here(
                    "level ground: the source has no slope; for comparison only; safe: the \
                     methods that govern, which count it",
                ));
            }
            continue;
        }
        m.assumptions.extend(beside.iter().cloned());
        if m.kind == Kind::Rotation && !site.embedded {
            m.assumptions.extend(under.iter().cloned());
        }
    }
    out
}

/// The id of [`ivey_pier`].
const IVEY: &str = "ivey";

/// Where the pole that bends finds no equilibrium though the ground would
/// hold its loads without the push down: no resistance by the failure method
/// either, for whoever reads those only.
fn tips(failure: &mut MethodResult, bends: &MethodResult) {
    for (r, b) in failure.cases.iter_mut().zip(&bends.cases) {
        if bends.gives_way(b) && r.ratio.is_some_and(|r| r <= 1.0) {
            (r.no_resistance, r.ratio, r.resistance) = (true, None, None);
            let why = (b.notes.last()).map_or("", |n| n.trim_start_matches("NOT CALCULATED: "));
            r.notes.push(format!(
                "without the push down and with a pole that does not bend the ground would hold \
                 this load; with both it does not: {why}"
            ));
        }
    }
    failure.govern(|_| 0.0);
}

/// Those of a pole or a block that give its tilt.
pub(crate) fn rotations(site: &Site, input: &Input) -> Vec<MethodResult> {
    if site.embedded {
        vec![in_equilibrium(site, input), pole_that_bends(site, input)]
    } else {
        vec![sulzberger_block(site, input), in_equilibrium(site, input)]
    }
}

pub(crate) fn safe(text: &str) -> Assumption {
    Assumption {
        text: text.into(),
        side: Side::Safe,
        here: false,
    }
}

pub(crate) fn neutral(text: &str) -> Assumption {
    Assumption {
        text: text.into(),
        side: Side::Neutral,
        here: false,
    }
}

/// What the method leaves out whatever it calculates.
pub(crate) fn not_safe(text: &str) -> Assumption {
    Assumption {
        text: format!("NOT ON THE SAFE SIDE: {text}"),
        side: Side::NotSafe,
        here: false,
    }
}

/// The same, said because of how this foundation, its ground or its loads
/// are, or of what is not given of them: another one would not have it.
pub(crate) fn not_safe_here(text: &str) -> Assumption {
    Assumption {
        here: true,
        ..not_safe(text)
    }
}

/// What a slope takes of the ground beside a pole, a block or a pile.
pub(crate) fn beside_on_a_slope(site: &Site) -> Vec<Assumption> {
    let Some(f) = site.falls() else {
        return Vec::new();
    };
    let degrees = f.angle.to_degrees();
    if site.falls_beside().is_none() {
        return vec![neutral(&format!(
            "the slope of {degrees:.1}° starts {:.1} m away, more than {} widths: nobody measured \
             a difference so far from the edge, and the ground beside counts as level",
            f.level.unwrap_or(0.0),
            downhill::SEEN_TO
        ))];
    }
    let Ok([sand, clay]) = site.least_beside() else {
        return Vec::new();
    };
    let share = sand.0.min(clay.0);
    let edge = if f.level.is_some() {
        ", at its edge"
    } else {
        ""
    };
    vec![
        safe(&format!(
            "on the slope of {degrees:.1}°{edge} the ground beside gives, by layer, down to \
             {:.0} % of what it gives on level ground, in strength and in stiffness: the lower of \
             L. C. Reese's wedge (FHWA-HIF-18-031, GEC 9, 2018, appendix A.7) and of what \
             full-scale tests led to (Oregon State University for Caltrans, 2012, section 14); \
             at every depth, though the slope matters near the surface only, and whichever way \
             the loads act, as if they all pushed downhill",
            100.0 * share
        )),
        not_safe_here(
            "the full-scale tests on slopes are of slender steel piles 0.3 m wide on a slope of 1 \
             in 2; for wide poles and blocks, and other slopes, the share is carried over by the \
             form of Reese's wedge, and one series of small-scale tests at the edge of a slope in \
             sand found less than is taken here; safe with a load test on the slope or a factor \
             that covers it",
        ),
    ]
}

/// What a slope takes of the ground under a base.
pub(crate) fn under_on_a_slope(site: &Site) -> Vec<Assumption> {
    let Some(f) = site.falls() else {
        return Vec::new();
    };
    let strengths = site.under_base().and_then(|u| u.strengths());
    let Ok(strengths) = strengths else {
        return Vec::new();
    };
    let degrees = f.angle.to_degrees();
    if strengths.iter().flatten().all(|g| g.slope == 0.0) {
        return vec![neutral(&format!(
            "the slope of {degrees:.1}° starts {:.1} m away, beyond the ground the base pushes \
             aside: under it the ground counts as level",
            f.level.unwrap_or(0.0)
        ))];
    }
    let mut out = vec![safe(&format!(
        "on the slope of {degrees:.1}° the ground under the base carries less, whichever way the \
         loads act: the lower of Vesić's factors (EPRI EL-2870, equations 7-44 to 7-49) and \
         Hansen's (USACE EM 1110-1-1905, 1992, table 4-5), with the depth at the edge downhill; \
         level ground in front counts only where it is so wide that the slope no longer matters"
    ))];
    // (What comes from a slope counting at all.)
    if let Some(g) = strengths[0].filter(|g| g.slope > 0.0) {
        let n = g.factors();
        let of = |slope| downhill::under_a_base(slope, g.friction_angle, n)[2];
        out.push(safe(&format!(
            "N_γ is {:.1} on level ground, {:.1} as soon as it slopes at all, as Hansen's factor \
             goes with his own lower N_γ, and {:.1} on this slope",
            n[2],
            of(f64::MIN_POSITIVE),
            of(g.slope)
        )));
    }
    out
}

/// What every failure method here shares.
fn shared(site: &Site) -> Vec<Assumption> {
    let mut out = vec![
        safe(
            "the ground is one layer in the method: the lowest strength and the lowest weight of \
             the layers over the depth are taken",
        ),
        safe("the push down and the foundation's weight do not help"),
        safe(
            "the largest moment is the one with the ground pressing in the proportion of the load \
             to the one it gives way at, or on springs that never yield where that is more; the \
             source's formula puts all the ground can carry near the top, which gives a smaller \
             one under a load the ground holds easily",
        ),
        not_safe(
            "that no real ground bends it more is not proved: ground that does nothing over the \
             top, or is far stiffer at the toe than given, gives a larger moment; safe with the \
             ground not counted on down to there (page Ground layers, *Not counted down to*: \
             `not_counted_to`), the toe's modulus at its highest, or a factor that covers it",
        ),
    ];
    if !site.round {
        out.push(safe(
            "the smaller side is taken as the width, whichever way the loads act",
        ));
    }
    out.push(if site.embedded {
        not_safe(
            "the pole is taken as rigid; a slender pole bends in the ground, breaks or leans \
             before the ground gives way over its whole depth; safe for a pole stiff and strong \
             enough for the largest moment given",
        )
    } else {
        not_safe(NO_BLOCK_TEST)
    });
    out
}

/// One load case with its demand on the foundation's foot.
fn case(site: &Site, k: usize, c: &CaseLoads) -> (CaseResult, FootLoad) {
    let load = c.feet[site.index];
    let (demand, apart) = site.demand(&load);
    let mut out = CaseResult::new(k, c, demand);
    if apart && !site.pad() {
        out.notes.push(
            "the horizontal force and the moment act in different directions, taken as acting \
             the same way (safe side)"
                .into(),
        );
    }
    (out, load)
}

impl CaseResult {
    /// The resistance along the demand from the factor on it.
    pub(crate) fn factor(&mut self, k: f64) {
        let d = &self.demand;
        if k == 0.0 {
            self.no_resistance = true;
        } else if k.is_finite() {
            self.resistance = Some([d.horizontal * k, d.moment * k]);
            self.ratio = Some(1.0 / k);
        } else {
            self.ratio = Some(0.0);
        }
    }

    /// The largest moment, where the ground holds at all: beyond its
    /// resistance there is no equilibrium to take one from.
    fn largest_moment(&mut self, (depth, moment): (f64, f64)) {
        if self.no_resistance || self.ratio.is_some_and(|r| r > 1.0) {
            self.notes.push(
                "no largest moment given: the loads are above the ground's resistance".into(),
            );
        } else {
            self.values.extend([
                value(
                    "largest moment in the pole or block",
                    "M_max",
                    moment,
                    "N·m",
                ),
                value("its depth below the surface counted on", "z_M", depth, "m"),
            ]);
        }
    }

    /// Takes the largest moment (its depth, itself) where it is above the one
    /// given; whether it is. Nothing where none is given.
    pub(crate) fn raise_moment(&mut self, (depth, moment): (f64, f64)) -> bool {
        // (More than rounding, or the depth would jump for nothing.)
        let less = |m: f64| m < moment * (1.0 - 1e-9);
        // (Only of a pole or block: a pole that bends has its own springs.)
        if self.value("V_max").is_some() || !self.value("M_max").is_some_and(less) {
            return false;
        }
        for v in &mut self.values {
            match v.symbol.as_str() {
                "M_max" => v.value = moment,
                "z_M" => v.value = depth,
                _ => {}
            }
        }
        true
    }

    /// The same with the one of `other`.
    pub(crate) fn raise_moment_to(&mut self, other: &CaseResult) {
        if let (Some(m), Some(z)) = (other.value("M_max"), other.value("z_M")) {
            self.raise_moment((z, m));
        }
    }
}

/// A method, filled by `run`, which gives the values taken and the cases;
/// a value missing stops it.
pub(crate) struct Method {
    pub id: &'static str,
    pub title: &'static str,
    pub source: &'static str,
    pub kind: Kind,
    pub assumptions: Vec<Assumption>,
}

pub(crate) type Ran = (Vec<Value>, Vec<CaseResult>);

impl Method {
    pub(crate) fn run(
        self,
        rank: impl Fn(&CaseResult) -> f64,
        run: impl FnOnce() -> Result<Ran, Missing>,
    ) -> MethodResult {
        let (mut missing, mut inputs, mut cases) = (Vec::new(), Vec::new(), Vec::new());
        match run() {
            Ok((i, c)) => (inputs, cases) = (i, c),
            Err(m) => missing.push(m.to_string()),
        }
        let mut out = MethodResult {
            id: self.id,
            title: self.title,
            source: self.source,
            kind: self.kind,
            missing,
            inputs,
            assumptions: self.assumptions,
            cases,
            governing: None,
        };
        out.govern(rank);
        out
    }
}

/// Every case by `f`, from its demand.
pub(crate) fn cases(
    site: &Site,
    input: &Input,
    mut f: impl FnMut(&mut CaseResult, Demand, &FootLoad) -> Result<(), Missing>,
) -> Result<Vec<CaseResult>, Missing> {
    (input.loads.cases.iter().enumerate())
        .map(|(k, c)| {
            let (mut r, load) = case(site, k, c);
            let demand = r.demand;
            f(&mut r, demand, &load)?;
            Ok(r)
        })
        .collect()
}

/// The same with the cases shared out over the computer's cores.
pub(crate) fn cases_at_once(
    site: &Site,
    input: &Input,
    f: impl Fn(&mut CaseResult, &FootLoad) + Sync,
) -> Vec<CaseResult> {
    let numbers: Vec<usize> = (0..input.loads.cases.len()).collect();
    in_parallel(&numbers, |&k| {
        let (mut r, load) = case(site, k, &input.loads.cases[k]);
        f(&mut r, &load);
        r
    })
}

fn friction(site: &Site) -> Result<f64, Missing> {
    let of =
        |l: &ohl_foundation_model::ground::Layer| l.friction_angle.as_ref().map(|v| v.value.si());
    Ok(site.lowest("friction angle", of)?.0)
}

fn undrained(site: &Site) -> Result<f64, Missing> {
    let of = |l: &ohl_foundation_model::ground::Layer| {
        l.undrained_strength.as_ref().map(|v| v.value.si())
    };
    Ok(site.lowest("undrained shear strength", of)?.0)
}

fn size(site: &Site) -> [Value; 2] {
    [
        value("width", "B", site.width, "m"),
        value("depth counted on", "L", site.depth, "m"),
    ]
}

/// The share a slope leaves of the ground beside, as a value (nothing:
/// level).
fn share_left(site: &Site, left: f64) -> Option<Value> {
    site.falls_beside().map(|_| {
        let what = "left of the ground's resistance beside it on the slope";
        value(what, "s", left, "")
    })
}

/// A depth, and the moment there `left` times.
fn times((depth, moment): (f64, f64), left: f64) -> (f64, f64) {
    (depth, left * moment)
}

fn broms_sand(site: &Site, input: &Input) -> MethodResult {
    let mut assumptions = shared(site);
    assumptions.extend([
        safe(
            "three times Rankine's passive pressure over the width; the pier measured in sand \
             (report 105-3) held about 1.7 times what the method gives",
        ),
        safe("cohesion is not counted"),
        not_safe(
            "the ground's force behind the toe is put at the toe itself, with no depth of its \
             own; it needs some, and the arm is shorter; covered by the pressure taken in the \
             measured case, not proved for every shape; safe with a resistance factor or a load \
             test",
        ),
    ]);
    Method {
        id: "broms-sand",
        title: "Broms 1964, short pile in sand",
        source: "FHWA-HIF-18-031 (GEC 9, 2018), section 6.5.2, equations 6-13 to 6-17",
        kind: Kind::Failure,
        assumptions,
    }
    .run(
        |_| 0.0,
        || {
            let sand = Sand {
                width: site.width,
                depth: site.depth,
                weight: site.weight()?,
                friction_angle: friction(site)?,
            };
            let [(left, _), _] = site.least_beside()?;
            let mut inputs = size(site).to_vec();
            inputs.extend(share_left(site, left));
            inputs.extend([
                value("effective weight per volume", "γ'", sand.weight, "N/m³"),
                value("friction angle", "φ'", sand.friction_angle, "rad"),
                value(
                    "passive pressure coefficient",
                    "K_p",
                    broms::passive(sand.friction_angle),
                    "",
                ),
            ]);
            let cases = cases(site, input, |r, d, _| {
                let (h, m) = (d.horizontal / left, d.moment / left);
                let factor = sand.factor(h, m);
                r.factor(factor);
                let most = in_proportion(factor, [h, m], |h, m| sand.largest_moment(h, m));
                r.largest_moment(times(most, left));
                Ok(())
            })?;
            Ok((inputs, cases))
        },
    )
}

/// The ground giving way over the whole depth of a pole, the force behind the
/// toe with the depth it needs.
fn ground_in_equilibrium(site: &Site, input: &Input) -> MethodResult {
    let mut out = Method {
        id: EQUILIBRIUM,
        title: "Ground giving way over the whole depth, in equilibrium",
        source: "the pressures of Broms 1964 (FHWA-HIF-18-031, GEC 9, 2018, sections 6.5.1 and \
                 6.5.2) in the equilibrium of force and moment; own derivation",
        kind: Kind::Failure,
        assumptions: vec![
            safe(
                "the ground pushes with the most it carries at each depth, one way above a point \
                 and the other way below it, in each layer its own: three times Rankine's passive \
                 pressure in sand, nothing down to 1.5 widths and 9 c_u below in clay; the four \
                 piles measured in sand held 1.9 to 4.1 times what the method gives",
            ),
            safe(
                "the force behind the toe has the depth it needs, which Broms' formula for sand \
                 leaves out: in one layer of sand this gives 59 to 78 % of that",
            ),
            safe("friction on the sides, and what the toe takes, are left out"),
            not_safe(
                "the pole is taken as rigid and strong enough for its largest moment, and what \
                 the push down adds as it leans is only in the pole that bends; where that one \
                 finds no equilibrium, this one gives no resistance either; safe for a pole \
                 checked for the largest moment",
            ),
            not_safe(
                "in clay alone it is not enough, as Broms' method: against eight measured piers it \
                 gives 25 to 71 % too much in three; read it beside Hays' method and take the \
                 lower; safe with a resistance factor or a load test",
            ),
        ],
    }
    .run(
        |_| 0.0,
        || {
            let ground = site.ground_beside()?;
            let inputs = size(site).to_vec();
            let cases = cases(site, input, |r, d, _| {
                r.factor(ground.holds(Push {
                    force: d.horizontal,
                    moment: d.moment,
                }));
                Ok(())
            })?;
            Ok((inputs, cases))
        },
    );
    if let Some(why) = nothing_counted(site) {
        out.missing.push(why);
        out.cases.clear();
        out.governing = None;
    }
    out
}

/// Said where Broms' pressures count nothing over the whole depth: they end
/// there, which says nothing of the ground.
fn nothing_counted(site: &Site) -> Option<String> {
    let ground = site.ground_beside().ok()?;
    (ground.stretches.iter())
        .all(|s| s.limits == Some([0.0; 2]))
        .then(|| {
            format!(
                "outside the method's range: in clay it leaves out the top 1.5 B = {:.2} m, and \
                 the depth counted on is {:.2} m",
                broms::LEFT_OUT * site.width,
                site.depth
            )
        })
}

/// What an undrained strength is good for.
pub(crate) const SHORT_LOADS: &str = "the undrained strength holds for loads of short duration; \
                          clay under a lasting load creeps and drains; safe for lasting loads \
                          once the drained strength is calculated too";

fn broms_clay(site: &Site, input: &Input) -> MethodResult {
    let mut assumptions = shared(site);
    assumptions.extend([
        safe("the ground's resistance over the top 1.5 B is left out"),
        not_safe(
            "alone it is not enough: against eight measured piers in clay it gives 25 to 71 % too \
             much in three: it does not count that the ground resists less near the surface than \
             in depth; read it beside Hays' method and take the lower; safe with a resistance \
             factor or a load test",
        ),
        not_safe(SHORT_LOADS),
    ]);
    let mut out = Method {
        id: "broms-clay",
        title: "Broms 1964, short pile in clay",
        source: "FHWA-HIF-18-031 (GEC 9, 2018), section 6.5.1, equations 6-8 to 6-12",
        kind: Kind::Failure,
        assumptions,
    }
    .run(
        |_| 0.0,
        || {
            let clay = Clay {
                width: site.width,
                depth: site.depth,
                strength: undrained(site)?,
            };
            let [_, (left, _)] = site.least_beside()?;
            let mut inputs = size(site).to_vec();
            inputs.extend(share_left(site, left));
            inputs.push(value(
                "undrained shear strength",
                "c_u",
                clay.strength,
                "Pa",
            ));
            let cases = cases(site, input, |r, d, _| {
                let (h, m) = (d.horizontal / left, d.moment / left);
                let factor = clay.factor(h, m);
                r.factor(factor);
                if clay.strength > 0.0 {
                    r.values.push(value(
                        "depth needed",
                        "L_min",
                        clay.length_needed(h, m),
                        "m",
                    ));
                }
                let most = in_proportion(factor, [h, m], |h, m| clay.largest_moment(h, m));
                r.largest_moment(times(most, left));
                Ok(())
            })?;
            Ok((inputs, cases))
        },
    );
    // Not deeper than what it leaves out at the top: the method ends there,
    // which says nothing of the ground.
    if out.missing.is_empty() && site.depth <= 1.5 * site.width {
        out.missing.push(format!(
            "outside the method's range: it leaves out the top 1.5 B = {:.2} m, and the depth \
             counted on is {:.2} m",
            1.5 * site.width,
            site.depth
        ));
        out.cases.clear();
        out.governing = None;
    }
    out
}

/// The shallowest of the piers in clay measured (report 211-3F), widths.
const TESTED_FROM: f64 = 2.8;

fn hays_clay(site: &Site, input: &Input) -> MethodResult {
    let mut assumptions = shared(site);
    assumptions.extend([
        safe("N_p = 2 at the surface whatever the strength; the source raises it in stiff clay"),
        not_safe(
            "against eight measured piers in clay the method gives 8 to 17 % too much in three, \
             the scatter of the ground; safe with a resistance factor or a load test",
        ),
        not_safe(SHORT_LOADS),
    ]);
    let slender = site.depth / site.width;
    if slender > 6.0 {
        assumptions.push(not_safe_here(&format!(
            "the source limits a rigid pier to a depth of about 6 widths, here it is {}; \
             a more slender one bends and the ground gives way from the top down; safe for a \
             pier shown to be rigid",
            ohl_document::limit::shown(slender, Some(6.0), 1)
        )));
    }
    if slender < TESTED_FROM {
        let alone = if slender <= 1.5 {
            "; Broms' method does not reach here either, so this one stands alone"
        } else {
            ""
        };
        assumptions.push(not_safe_here(&format!(
            "the piers measured were {TESTED_FROM} to 7.8 widths deep, here it is {slender:.1}: \
             nothing shows that the method holds for so shallow a foundation{alone}; safe with a \
             load test or a factor that covers it"
        )));
    }
    if !site.round {
        assumptions.push(neutral(
            "the source is for round piers; a block's width is taken as the diameter",
        ));
    }
    Method {
        id: "hays-clay",
        title: "Hays et al. 1974, rigid pier in clay",
        source: "Texas Transportation Institute, report 211-3F (FHWA/TX-81/09+211-3F, 1981), \
                 pages 82 to 101, equations 8, 9, 16 and 17; rotation: equation 7, page 67",
        kind: Kind::Failure,
        assumptions,
    }
    .run(
        |_| 0.0,
        || {
            let pier = hays::Pier {
                width: site.width,
                depth: site.depth,
                strength: undrained(site)?,
                weight: site.weight()?,
            };
            let (p, a) = pier.resistance();
            let [_, (left, _)] = site.least_beside()?;
            let mut inputs = size(site).to_vec();
            inputs.extend(share_left(site, left));
            inputs.extend([
                value("undrained shear strength", "c_u", pier.strength, "Pa"),
                value("effective weight per volume", "γ'", pier.weight, "N/m³"),
                value("resistance per metre at the surface", "p_0", p, "N/m"),
                value("its growth with depth", "a", a, "N/m²"),
            ]);
            let cases = cases(site, input, |r, d, _| {
                if pier.strength == 0.0 {
                    r.no_resistance = true;
                    return Ok(());
                }
                let (h, m) = (d.horizontal / left, d.moment / left);
                let f = pier.failure(h, m);
                r.factor(f.factor);
                r.values.push(value(
                    "depth it rotates about at failure",
                    "Z",
                    f.rotation_depth,
                    "m",
                ));
                match r.ratio.and_then(hays::mean_rotation) {
                    Some(w) => r.values.push(value(
                        "rotation by the mean curve of nine measured piers (single ones 40 % \
                         either way)",
                        "ω",
                        w.to_radians(),
                        "rad",
                    )),
                    None => r
                        .notes
                        .push("no rotation given: beyond the 2° the curve goes to".into()),
                }
                let most = in_proportion(f.factor, [h, m], |h, m| pier.largest_moment(h, m));
                r.largest_moment(times(most, left));
                Ok(())
            })?;
            Ok((inputs, cases))
        },
    )
}

fn ivey_pier(site: &Site, input: &Input) -> MethodResult {
    Method {
        id: IVEY,
        title: "Ivey 1967, pier in ground with cohesion and friction",
        source: "Texas Transportation Institute, report 105-3 (1970), appendix A, pages 54 to 58, \
                 on the theory of report 105-1 (1967)",
        kind: Kind::Comparison,
        assumptions: vec![
            safe(
                "the lowest cohesion, friction angle and weight of the layers over the depth are \
                 taken, above and below the depth it rotates about",
            ),
            not_safe(
                "it gives the load at 5° of rotation with friction on the sides and the base, by \
                 a fit to model tests; two of three measured piers held 7 and 18 % less; for \
                 comparison, it governs nothing here; safe: the methods that do",
            ),
        ],
    }
    .run(
        |_| 0.0,
        || {
            let cohesion = |l: &ohl_foundation_model::ground::Layer| {
                Some(l.cohesion.as_ref().map_or(0.0, |v| v.value.si()))
            };
            // Clay without a friction angle: its undrained strength alone.
            let strength = match (friction(site), undrained(site)) {
                (Ok(friction_angle), _) => Strength {
                    cohesion: site.lowest("cohesion", cohesion)?.0,
                    friction_angle,
                },
                (Err(_), Ok(cohesion)) => Strength {
                    cohesion,
                    friction_angle: 0.0,
                },
                (Err(m), Err(_)) => return Err(m),
            };
            let (weight, own) = (site.weight()?, site.own_weight()?);
            let mut inputs = size(site).to_vec();
            inputs.extend([
                value("cohesion", "c", strength.cohesion, "Pa"),
                value("friction angle", "φ", strength.friction_angle, "rad"),
                value("effective weight per volume", "γ'", weight, "N/m³"),
                value(
                    "multiplier of the earth pressure",
                    "β",
                    ivey::modifier(strength),
                    "",
                ),
                value("foundation's own weight", "W", own, "N"),
            ]);
            // (Report 105-3, page 48: more than 15° with more than 500 psf.)
            let untested =
                strength.friction_angle > 15f64.to_radians() && strength.cohesion > 23.94e3;
            let cases = cases(site, input, |r, d, _| {
                let (k, a) = ivey::Pier {
                    diameter: site.width,
                    depth: site.depth,
                    weight,
                    above: strength,
                    below: strength,
                    vertical: (d.vertical + own).max(0.0),
                }
                .factor(d.horizontal, d.moment);
                r.factor(k);
                r.values.push(value("depth it rotates about", "a", a, "m"));
                if untested {
                    r.notes.push(
                        "outside the tests of the source: more than 15° of friction with more \
                         than 24 kPa of cohesion"
                            .into(),
                    );
                }
                Ok(())
            })?;
            Ok((inputs, cases))
        },
    )
}

/// The rotation as a value, for ranking cases without a ratio.
fn rotation(c: &CaseResult) -> f64 {
    c.tilt().unwrap_or(0.0)
}

fn limit_note(input: &Input) -> String {
    input.rotation_limit.map_or(
        "no largest rotation given: the rotation is said, no ratio".to_owned(),
        |l| format!("largest rotation tan α = {} ({})", l.tan, l.source),
    )
}

fn sulzberger_block(site: &Site, input: &Input) -> MethodResult {
    let mut assumptions = vec![
        not_safe(
            "a rotation, not a failure: it does not show the safety against overturning by \
             itself; the ground never yields in it; safe where the pressures stay below what the \
             ground can carry (both given per load case) and a failure method holds too",
        ),
        not_safe(
            "the horizontal force is left out of the block's balance, only its moment counts; a \
             low structure with a large horizontal force shifts and rotates more; safe: the \
             calculation in full equilibrium",
        ),
        not_safe(NO_BLOCK_TEST),
        safe("the lowest subgrade modulus of the layers over the depth is taken"),
        neutral(
            "a base pressed all over: M_b = C_k b a³ tan α / 12, our own derivation from the same \
             straight-line pressure, not in the sources; it meets their form at P a / 6",
        ),
        safe(UNDER_BASE),
        safe(BLOCK_WATERS),
        not_safe(SOFT_GROUND),
        neutral("the friction on the sides is left out"),
        neutral(&limit_note(input)),
    ];
    if site.round {
        assumptions.push(safe(
            "round: the width of the sides is π/4 of the diameter (no friction) and the base is \
             left out, as in the source",
        ));
    } else {
        assumptions.push(safe(
            "the loads are put along each side in turn, whole; the larger rotation counts",
        ));
    }
    Method {
        id: "sulzberger",
        title: "Sulzberger, block on subgrade springs, as published",
        source: "V. Alonso, master's thesis, University of Seville, section 6.1, equations 6.1 to \
                 6.42; guide LRZ001 (2nd edition, 2024), section 8.3.1, pages 76 and 77",
        kind: Kind::Rotation,
        assumptions,
    }
    .run(rotation, || {
        let side = site.lowest_growth()? * site.depth;
        let base = site.base_modulus()?;
        let own = site.own_weight()?;
        let owns = (site.waters().map(Site::own_weight)).collect::<Result<Vec<_>, _>>()?;
        let mut inputs = vec![
            value("side across the line", "", site.plan[0], "m"),
            value("side along the line", "", site.plan[1], "m"),
            value("depth counted on", "h", site.depth, "m"),
            value("subgrade modulus of the sides at h", "C_h", side, "N/m³"),
            value("subgrade modulus of the base", "C_k", base, "N/m³"),
            value("foundation's own weight", "W", own, "N"),
        ];
        if let Some(l) = input.rotation_limit {
            inputs.push(value("largest rotation given", "tan α_max", l.tan, ""));
        }
        let widths = site.push_width();
        let cases = cases(site, input, |r, d, _| {
            let down = d.vertical + own;
            // About the point at two thirds of the depth.
            let m = d.moment + d.horizontal * site.depth * 2.0 / 3.0;
            let blocks = [0, 1].map(|k| Block {
                along: site.plan[k],
                across: widths[k],
                depth: site.depth,
                side_modulus: side,
                base_modulus: base,
                vertical: if site.round { 0.0 } else { down },
            });
            let tan = blocks.map(|b| b.rotation(m));
            let worse = usize::from(tan[1] > tan[0]);
            r.values.extend([
                value("moment about two thirds of the depth", "M", m, "N·m"),
                value("push down on the base", "P", down, "N"),
                value("rotation", "tan α", tan[worse], ""),
            ]);
            let (b, tan) = (blocks[worse], tan[worse]);
            let mut base = Vec::new();
            for (site, own) in site.waters().zip(&owns) {
                let b = Block {
                    vertical: if site.round { 0.0 } else { d.vertical + own },
                    ..b
                };
                if b.vertical > 0.0 {
                    let mut off = [0.0; 2];
                    off[worse] = b.base(b.rotation(m)) / b.vertical;
                    base.push((site, b.vertical, off));
                }
            }
            if b.vertical > 0.0 {
                r.values.push(value(
                    "largest pressure under the base",
                    "σ_b",
                    b.base_pressure(tan),
                    "Pa",
                ));
            }
            against_ground(site, r, |z| b.side_pressure(tan, z), &base);
            if let Some(l) = input.rotation_limit {
                let given = blocks[0].moment(l.tan).min(blocks[1].moment(l.tan));
                r.values
                    .push(value("moment at the largest rotation", "M_R", given, "N·m"));
                r.factor(if m > 0.0 { given / m } else { f64::INFINITY });
            }
            Ok(())
        })?;
        Ok((inputs, cases))
    })
}

/// Rankine's passive pressure of a wide wall at `z` m below the surface
/// counted on, Pa: in sand by the friction angle, in clay γ z + 2 c_u; both
/// given: the lower. None: a strength or weight is missing.
fn passive(site: &Site, z: f64) -> Option<f64> {
    let stress = site.stress(z).ok()?;
    let layer = site.layer_at(z);
    let [as_sand, as_clay] = site.left_at(z)?;
    let sand =
        (layer.friction_angle.as_ref()).map(|a| as_sand * broms::passive(a.value.si()) * stress);
    let clay = (layer.undrained_strength.as_ref()).map(|c| as_clay * (stress + 2.0 * c.value.si()));
    match (sand, clay) {
        (Some(a), Some(b)) => Some(a.min(b)),
        (a, b) => a.or(b),
    }
}

/// The largest share of the ground's passive pressure that `pressure` (Pa,
/// by depth) takes on the sides, its depth, the pressure there, and the part
/// of the depth where it is above the passive pressure; none: a strength or
/// weight is missing. Looked at from a hundredth of the depth down (at the
/// surface sand has none), and right above and below each layer's underside,
/// where both can jump.
fn against_passive(site: &Site, pressure: impl Fn(f64) -> f64) -> Option<[f64; 4]> {
    let mut out = [0.0; 4];
    let first = site.depth / f64::from(DEPTHS);
    let beside = 1e-6 * site.depth;
    let borders = (site.layers().into_iter())
        .map(|l| l.1)
        .filter(|z| *z > first && *z < site.depth)
        .flat_map(|z| [z - beside, z + beside])
        .map(|z| (z, 0.0));
    let evenly = (1..=DEPTHS).map(|k| (first * f64::from(k), 1.0 / f64::from(DEPTHS)));
    for (z, part) in evenly.chain(borders) {
        let passive = passive(site, z)?;
        let p = pressure(z);
        if p > passive {
            out[3] += part;
        }
        if passive > 0.0 && p / passive > out[0] {
            out = [p / passive, z, p, out[3]];
        }
    }
    Some(out)
}

/// What the ground under the base carries of a push down acting `off` its
/// centre, N; none: a strength or weight is missing.
fn under_base(site: &Site, off: [f64; 2]) -> Option<f64> {
    let strengths = site.under_base().and_then(|u| u.strengths()).ok()?;
    // Round: the square within the circle, turned to the load.
    let (sides, off) = if site.round {
        let side = site.width / 2f64.sqrt();
        ([side; 2], [off[0].hypot(off[1]), 0.0])
    } else {
        (site.plan, off)
    };
    (strengths.into_iter().flatten())
        .map(|g| g.carries(sides, off))
        .reduce(f64::min)
}

/// A push down on the base, N, acting off its centre, m, and the state of
/// the groundwater it belongs to.
pub(crate) type Pushed<'s, 'a> = (&'s Site<'a>, f64, [f64; 2]);

/// Holds the pressures at the rotation found against what the ground can
/// carry: the sides by depth, and the push down on the base, for each state
/// of the groundwater ([`Site::waters`]) in which it is pressed; the worse
/// counts.
pub(crate) fn against_ground(
    site: &Site,
    r: &mut CaseResult,
    sides: impl Fn(f64) -> f64,
    base: &[Pushed],
) {
    match against_passive(site, sides) {
        Some([share, z, p, over]) => {
            r.values.extend([
                value(
                    "largest share of the passive pressure on the sides (below a hundredth of the \
                     depth)",
                    "p/p_p",
                    share,
                    "",
                ),
                value("its depth below the surface counted on", "z_p", z, "m"),
                value("the pressure there", "p", p, "Pa"),
                value("part of the depth where it is above 1", "", over, ""),
            ]);
            if share > 1.0 {
                // (Beside a layer's border alone it is no hundredth.)
                let where_it_is = if over > 0.0 {
                    format!("over {:.0} % of the depth", 100.0 * over)
                } else {
                    "at the border of two layers".to_owned()
                };
                r.notes.push(format!(
                    "NOT ON THE SAFE SIDE: {where_it_is} the pressure on the side is \
                     above the passive pressure (at most {} times, {z:.2} m deep); the \
                     springs do not know that the ground gives way there, and the rotation is \
                     larger than given; safe with a larger foundation, or by the failure methods",
                    crate::report::beside_one(share)
                ));
            }
        }
        None => r.notes.push(
            "NOT ON THE SAFE SIDE: the pressure on the sides is not held against the passive \
             pressure, a layer has no strength or weight given; the ground can give way before; \
             safe once they are given"
                .into(),
        ),
    }
    // Per state the push down, what the ground carries, and whether the
    // water is the lowered one.
    let states: Option<Vec<(f64, f64, bool)>> = (base.iter())
        .map(|(state, down, off)| {
            let low = !std::ptr::eq(*state, site);
            Some((*down, under_base(state, *off)?, low))
        })
        .collect();
    let Some(states) = states else {
        r.notes.push(
            "NOT ON THE SAFE SIDE: the push down is not held against what the ground under the \
             base carries: a layer there has no strength or weight given, or the ground slopes \
             more than the method reaches; soft ground can give way under it; safe once they are \
             given, or the ground is level"
                .into(),
        );
        return;
    };
    let share = |s: &(f64, f64, bool)| s.0 / s.1.max(f64::MIN_POSITIVE);
    let worse = states.into_iter().reduce(|a, b| {
        if share(&b) > share(&a) * footings::SAME {
            b
        } else {
            a
        }
    });
    let Some((down, carried, low)) = worse else {
        return;
    };
    if low {
        r.notes.push(
            "the push under the base: the worse of two, the groundwater down at the underside, the \
             block with its full weight"
                .into(),
        );
        r.values.push(value(
            "push down on the base with the water so",
            "P_w",
            down,
            "N",
        ));
    }
    r.values.push(value(
        "what the ground under the base carries at that place",
        "N_ult",
        carried,
        "N",
    ));
    if carried > 0.0 {
        r.values.push(value(
            "share of it the push down takes",
            "P/N_ult",
            down / carried,
            "",
        ));
    }
    if down > carried {
        r.notes.push(
            "NOT ON THE SAFE SIDE: the push down is above what the ground under the base \
             carries, and the springs do not know that it gives way; the block sinks and rotates \
             more than given; safe with a larger base"
                .into(),
        );
    }
}

/// No measurement to hold a block's result against.
const NO_BLOCK_TEST: &str = "no open measured test of a block foundation was found; the \
                             calculation is checked against published and exact numbers only; \
                             safe with a load test or a factor that covers it";

/// What the bearing capacity leaves out.
const SOFT_GROUND: &str = "in soft or loose ground the source lowers what the ground under the \
                           base carries by a rigidity factor, which is not built; safe in stiff \
                           or dense ground, or with a factor for it";

/// How the ground under the base is taken.
const UNDER_BASE: &str = "what the ground under the base carries: Vesić's factors (EPRI EL-2870, \
                          1983, equations 7-2 to 7-4 and 7-26 to 7-31) on the effective area, no \
                          depth factors, the lowest values down to the base's smaller side below \
                          it, a round base as the square within it";

/// How the groundwater is taken for a block.
const BLOCK_WATERS: &str = "the push down is held against what the ground under the base carries \
                            with the groundwater at its highest and with it down at the \
                            underside, where the block presses with its full weight; the worse \
                            counts, and is said where it is the second; the rotation is \
                            calculated with the water at its highest, where less weight holds the \
                            block";

/// How the springs lie with the depth.
const MODULUS: &str = "the subgrade modulus grows from zero at the surface counted on to the value \
                       given at 2 m and on in proportion, or is the same all through a layer \
                       where it is given so; in each layer its own";

fn in_equilibrium(site: &Site, input: &Input) -> MethodResult {
    let mut assumptions = vec![
        not_safe(
            "a rotation, not a failure: the ground never yields in it; where the pressure on the \
             sides is above the passive pressure (given per load case) the ground gives way and \
             the rotation is larger; safe where that share stays below 1 and a failure method \
             holds too",
        ),
        safe("friction on the sides and under the base is left out"),
        neutral(MODULUS),
        safe("the base cannot pull; under an uplift it is left out"),
        neutral(&limit_note(input)),
    ];
    if site.round {
        assumptions.push(safe(
            "round: the sides push square to the surface, π/4 of the diameter counts",
        ));
    }
    if site.embedded {
        assumptions.extend([
            safe("the pole's end does not count as a base"),
            not_safe(
                "the pole is taken as rigid; its own bending in the ground adds to the shift and \
                 the lean; safe: the calculation of the pole that bends, beside this one",
            ),
        ]);
    } else {
        assumptions.extend([
            not_safe(NO_BLOCK_TEST),
            safe(UNDER_BASE),
            safe(BLOCK_WATERS),
            not_safe(SOFT_GROUND),
        ]);
    }
    Method {
        id: "springs",
        title: "Block or pole on subgrade springs in full equilibrium",
        source: "the springs of Sulzberger's method (University of Seville thesis, equations 6.1 \
                 to 6.9; guide LRZ001, section 8.3.1) with the equilibrium of the horizontal \
                 force, the push down and the moments in both directions; Rankine's passive \
                 pressure: GEC 9, equation 6-14, and report 211-3F, equation 2",
        kind: Kind::Rotation,
        assumptions,
    }
    .run(rotation, || {
        let owns = if site.embedded {
            vec![0.0]
        } else {
            (site.waters().map(Site::own_weight)).collect::<Result<Vec<_>, _>>()?
        };
        let own = owns[0];
        let body = body(site)?;
        let mut inputs = vec![
            value("side across the line", "", site.plan[0], "m"),
            value("side along the line", "", site.plan[1], "m"),
            value("depth counted on", "h", site.depth, "m"),
            value(
                "subgrade modulus of the sides at h",
                "C_h",
                body.modulus_at(site.depth),
                "N/m³",
            ),
        ];
        if !site.embedded {
            inputs.extend([
                value(
                    "subgrade modulus of the base",
                    "C_k",
                    body.base_modulus,
                    "N/m³",
                ),
                value("foundation's own weight", "W", own, "N"),
            ]);
        }
        if let Some(l) = input.rotation_limit {
            inputs.push(value("largest rotation given", "tan α_max", l.tan, ""));
        }
        let cases = cases(site, input, |r, d, load| {
            let at_base = Load {
                force: [load.force[0], load.force[1]],
                down: d.vertical + own,
                moment: site.moment_at(load, site.depth),
            };
            let state = match body.solve(&at_base) {
                Ok(s) => s,
                Err(e) => {
                    r.no_resistance = true;
                    r.notes.push(format!("NOT CALCULATED: {e}"));
                    return Ok(());
                }
            };
            let far = |z: f64| {
                let [x, y] = state.shift(z);
                x.hypot(y)
            };
            r.values.extend([
                value("rotation", "tan α", state.rotation(), ""),
                value("shift at the real surface", "u_0", far(-site.top), "m"),
                value("shift at the foot", "u_f", far(-site.top - site.foot), "m"),
            ]);
            if let Some(p) = state.base_pressed {
                r.values.extend([
                    value("part of the base pressed", "", p, ""),
                    value(
                        "largest pressure under the base",
                        "σ_b",
                        state.base_pressure,
                        "Pa",
                    ),
                    value("settlement of its centre", "w", state.settlement(), "m"),
                ]);
            } else if !site.embedded {
                r.notes
                    .push("nothing pushes down on the base: it is left out".into());
            }
            let mut base = Vec::new();
            for (k, (site, own)) in site.waters().zip(&owns).enumerate() {
                let down = d.vertical + own;
                let of = |s: &State| s.base_pressed.map(|_| (site, down, s.base_off_centre));
                base.extend(if k == 0 {
                    of(&state)
                } else {
                    (body.solve(&Load { down, ..at_base }).ok()).and_then(|s| of(&s))
                });
            }
            against_ground(site, r, |z| body.modulus_at(z) * far(z), &base);
            if let Some(l) = input.rotation_limit {
                match body.factor_at(&at_base, l.tan) {
                    Ok(k) => r.factor(k),
                    Err(e) => {
                        r.no_resistance = true;
                        r.notes.push(format!("NOT CALCULATED: {e}"));
                    }
                }
            }
            Ok(())
        })?;
        Ok((inputs, cases))
    })
}

/// The pole or the block on its springs.
pub(crate) fn body(site: &Site) -> Result<Body, Missing> {
    Ok(Body {
        depth: site.depth,
        push_width: site.push_width(),
        sides: site.springs()?,
        base: if site.embedded {
            Vec::new()
        } else {
            site.outline()
        },
        base_modulus: site.base_modulus()?,
    })
}

/// Depths the pole is given at.
const STATIONS: u32 = 40;

/// The lean over the rigid pole's from which that one is said to be too
/// favourable: for the words only, nothing is judged by it.
const BENDS_SAID: f64 = 1.05;

/// The largest rotation's load is found to this share of it.
const LIMIT_FOUND: f64 = 1e-5;

fn pole_that_bends(site: &Site, input: &Input) -> MethodResult {
    let mut assumptions = vec![
        neutral(
            "the ground pushes back in proportion to the shift up to the most it carries at that \
             depth, and with that from there on: in sand three times Rankine's passive pressure \
             over the pole's width, in clay nothing down to 1.5 widths and 9 c_u below (Broms); \
             the lower where a layer has both strengths",
        ),
        not_safe(YIELDING_TESTED),
        safe("friction on the sides, and what the toe takes, are left out"),
        neutral(MODULUS),
        safe(
            "the push down goes whole to the toe, nothing is taken off by friction on the way; a \
             pull up, which would straighten the pole, is left out",
        ),
        not_safe(
            "the pole's own weight in the ground is not in the push down; safe where the factor \
             for the push down given per load case is near 1, as the weight is small beside it",
        ),
        safe("round: the springs push square to the surface, π/4 of the diameter counts"),
        neutral(&limit_note(input)),
    ];
    if site.stiffness_of_structure() {
        assumptions.push(not_safe_here(
            "the pole's bending stiffness is the structure's at its ground line, all the way down, \
             uncracked and sound; a pole that narrows below, a concrete one that cracks or a \
             rotten one is softer; safe with its own given by depth (page Measures, *Bending \
             stiffness of the pole*: `bending_stiffness`)",
        ));
    }
    let filled = (input.foundation.embedded.iter()).any(|e| e.fill == Some(Fill::Concrete));
    if filled {
        assumptions.push(safe(
            "the concrete in the hole pushes the ground over its whole width, but what it adds to \
             the pole's bending stiffness is left out",
        ));
    }
    Method {
        id: "bending-pole",
        title: "Pole that bends, on springs that yield",
        source: "beam on springs (Winkler; M. Hetényi 1946), the exact solutions as in F. D. \
                 Fischer, E. Gamsjäger, Technische Mechanik 28 (2008), equation 1; the springs of \
                 the rigid pole; the most the ground carries: Broms 1964 in FHWA-HIF-18-031 (GEC \
                 9, 2018), sections 6.5.1 and 6.5.2",
        kind: Kind::Rotation,
        assumptions,
    }
    .run(rotation, || {
        let stiffness = site.bending_stiffness()?;
        let rigid = Body {
            depth: site.depth,
            push_width: site.push_width(),
            sides: site.springs()?,
            base: Vec::new(),
            base_modulus: 0.0,
        };
        let without = site.beam(0.0)?;
        let outside = nothing_counted(site);
        let mut inputs = vec![
            value(
                "width the springs push against",
                "",
                site.push_width()[0],
                "m",
            ),
            value("width the ground carries over", "B", site.width, "m"),
            value("depth below the surface", "D", site.top + site.depth, "m"),
            value("depth counted on", "h", site.depth, "m"),
            value(
                "subgrade modulus of the sides at the toe",
                "C_h",
                rigid.modulus_at(site.depth),
                "N/m³",
            ),
        ];
        if let (_, Some(most)) = without.ground_at(site.top + site.depth) {
            let name = "most the ground carries beside the toe, over the width";
            inputs.push(value(name, "p_u", most / site.width, "Pa"));
        }
        for (at, v) in &stiffness {
            let name = format!("bending stiffness {at:.2} m below the surface");
            inputs.push(value(&name, "EI", *v, "N·m²"));
        }
        if let Some(l) = input.rotation_limit {
            inputs.push(value("largest rotation given", "tan α_max", l.tan, ""));
        }
        let cases = cases(site, input, |r, d, load| {
            if outside.is_some() {
                r.open.clone_from(&outside);
                return Ok(());
            }
            let beam = site.beam(d.vertical.max(0.0))?;
            let heads = pushes(load);
            match beam.solve_yielding(heads) {
                Ok(pole) => bent(site, r, load, (&beam, &pole), &without, &rigid),
                // (No finding about the ground.)
                Err(e @ Stop::Rough(_)) => {
                    r.open = Some(e.to_string());
                    return Ok(());
                }
                Err(e) => {
                    r.no_resistance = true;
                    r.notes.push(format!("NOT CALCULATED: {e}"));
                    return Ok(());
                }
            }
            if let Some(l) = input.rotation_limit {
                // The push down stays; a load the ground does not carry is
                // beyond the largest rotation.
                let lean = |k: f64| {
                    let more = heads.map(|h| Push {
                        force: k * h.force,
                        moment: k * h.moment,
                    });
                    (beam.solve_yielding(more))
                        .map_or(f64::MAX, |s| both(&s, more, 0.0, |a| a.lean))
                };
                r.factor(if lean(1.0) > 0.0 {
                    root::rising_from_zero_within(LIMIT_FOUND, |k| lean(k) - l.tan)
                } else {
                    f64::INFINITY
                });
            }
            Ok(())
        })?;
        Ok((inputs, cases))
    })
}

/// How the pole on springs that yield stood against measured piles: the
/// benchmarks foundation-036 to foundation-049.
const YIELDING_TESTED: &str = "the ground softens long before it gives way, and these springs only \
     then: against measured piles the largest moment came out up to 9 % too small in dense sand \
     and up to 20 % in clay, the shift up to 26 % and 47 %; in two other tests in sand the shift \
     was 1.3 to 6 times the measured one; safe with a factor on the loads or the ground that \
     covers it, or a load test";

/// What pushes at the pole's head, right of the line and along it: the
/// moment about y tips it to the right, the one about x back.
fn pushes(load: &FootLoad) -> [Push; 2] {
    [
        Push {
            force: load.force[0],
            moment: load.moment[1],
        },
        Push {
            force: load.force[1],
            moment: -load.moment[0],
        },
    ]
}

/// A value of the pole at a depth, both directions together.
pub(crate) fn both(pole: &Solved, heads: [Push; 2], z: f64, f: fn(&At) -> f64) -> f64 {
    let [x, y] = heads.map(|h| f(&pole.at(z, h)));
    x.hypot(y)
}

/// The same said with every case, for the ground the pole stands in: by how
/// much its values were too small against the piles measured there.
pub(crate) const SOFTER_CLAY: &str = "NOT ON THE SAFE SIDE in clay: the largest moment can be up \
     to 20 % too small and the shift up to 47 % (piles measured in clay): the ground softens long \
     before it gives way, and these springs only then; safe with the moment taken 1.3 times and \
     the shift 1.9 times as large, which covers those piles, or with a load test";

/// In sand; the largest gap lies at middling loads.
pub(crate) const SOFTER_SAND: &str = "NOT ON THE SAFE SIDE in sand: at loads well below what the \
     ground holds the largest moment can be up to 9 % too small and the shift up to 26 % (a pile \
     measured in dense sand): the ground softens long before it gives way, and these springs only \
     then; safe with the moment taken 1.1 times and the shift 1.4 times as large, which covers \
     that pile, or with a load test";

/// What of the two applies to the layers the pole stands in.
fn softer(site: &Site) -> Vec<String> {
    let any = |has: fn(&Layer) -> bool| {
        (site.layers().iter()).any(|(_, from, to)| has(site.layer_at(0.5 * (from + to))))
    };
    let mut out = Vec::new();
    if any(|l| l.undrained_strength.is_some()) {
        out.push(SOFTER_CLAY.into());
    }
    if any(|l| l.friction_angle.is_some()) {
        out.push(SOFTER_SAND.into());
    }
    out
}

/// The pole under one case's loads: its values, its profile and the
/// pressures against the ground. `without`: the pole without the push down.
fn bent(
    site: &Site,
    r: &mut CaseResult,
    load: &FootLoad,
    (beam, pole): (&Beam, &Solved),
    without: &Beam,
    rigid: &Body,
) {
    let heads = pushes(load);
    let far = |z: f64| both(pole, heads, z, |a| a.shift);
    let lean = both(pole, heads, 0.0, |a| a.lean);
    let (z_m, moment) = pole.largest(|z| both(pole, heads, z, |a| a.moment));
    let (z_v, shear) = pole.largest(|z| both(pole, heads, z, |a| a.shear));
    let toe = pole.length();
    r.values.extend([
        value("rotation at the surface", "tan α", lean, ""),
        value("shift at the surface", "u_0", far(0.0), "m"),
        value("shift at the toe", "u_f", far(toe), "m"),
        value("largest moment in the pole", "M_max", moment, "N·m"),
        value("its depth below the surface", "z_M", z_m, "m"),
        value("largest horizontal force in it", "V_max", shear, "N"),
        value("its depth below the surface", "z_V", z_v, "m"),
    ]);
    r.notes.extend(softer(site));
    // Where the ground gives way.
    let depths = (1..=DEPTHS).map(|k| site.top + site.depth * f64::from(k) / f64::from(DEPTHS));
    let (mut yields, mut unknown) = (0.0, false);
    for z in depths {
        match beam.ground_at(z) {
            (_, None) => unknown = true,
            (spring, Some(most)) if spring * far(z) > most => yields += 1.0 / f64::from(DEPTHS),
            _ => {}
        }
    }
    r.values.push(value(
        "part of the depth where the ground gives way",
        "",
        yields,
        "",
    ));
    let holds = beam.holds(Push {
        force: r.demand.horizontal,
        moment: both(pole, heads, 0.0, |a| a.moment),
    });
    if holds.is_finite() {
        r.values.push(value(
            "times the loads the ground holds, giving way over the whole depth (force and moment \
             the same way, no push down, a pole that does not bend)",
            "λ",
            holds,
            "",
        ));
    }
    if unknown {
        r.notes.push(
            "NOT ON THE SAFE SIDE: a layer has no strength or no weight given, and the ground is \
             taken as never giving way there; it can, and the pole then shifts and leans more and \
             carries a larger moment; safe once they are given"
                .into(),
        );
    }
    // Against a pole in ground that never yields, and one not pushed down.
    if let Ok(whole) = beam.solve() {
        let first = both(&whole, heads, 0.0, |a| a.shift);
        let (_, least) = whole.largest(|z| both(&whole, heads, z, |a| a.moment));
        if yields > 0.0 && first > 0.0 && least > 0.0 {
            r.values.extend([
                value(
                    "shift at the surface over that in ground that never yields",
                    "",
                    far(0.0) / first,
                    "",
                ),
                value(
                    "largest moment over that in ground that never yields",
                    "",
                    moment / least,
                    "",
                ),
            ]);
        }
    }
    if let Ok(light) = without.solve_yielding(heads) {
        let first = both(&light, heads, 0.0, |a| a.shift);
        if first > 0.0 {
            r.values.push(value(
                "shift at the surface over that without the push down",
                "",
                far(0.0) / first,
                "",
            ));
        }
    }
    // The rigid pole on the same springs, never yielding.
    let stiff = rigid.solve(&Load {
        force: [load.force[0], load.force[1]],
        down: 0.0,
        moment: site.moment_at(load, site.depth),
    });
    if let Ok(s) = stiff
        && s.rotation() > 0.0
    {
        let [x, y] = s.shift(-site.top);
        let (more, shift) = (lean / s.rotation(), x.hypot(y));
        r.values
            .push(value("rotation over the rigid pole's", "", more, ""));
        if shift > 0.0 {
            r.values.push(value(
                "shift over the rigid pole's",
                "",
                far(0.0) / shift,
                "",
            ));
        }
        if more > BENDS_SAID {
            r.notes.push(format!(
                "the rigid pole is not on the safe side here: this one leans {more:.2} times as \
                 much; take the shift and the lean from this method"
            ));
        }
    }
    r.head = Some(Head {
        down: beam.down,
        stiffness: pole.stiffness(),
    });
    r.profile = (0..=STATIONS)
        .map(|k| {
            let depth = toe * f64::from(k) / f64::from(STATIONS);
            let [x, y] = heads.map(|h| pole.at(depth, h));
            let (spring, most) = beam.ground_at(depth);
            let push = spring * x.shift.hypot(y.shift);
            Station {
                depth,
                shift: [x.shift, y.shift],
                rotation: [-y.lean, x.lean],
                moment: [-y.moment, x.moment],
                shear: [x.shear, y.shear],
                pressure: most.map_or(push, |m| push.min(m)) / site.width,
                carried: most.map(|m| m / site.width),
            }
        })
        .collect();
}
