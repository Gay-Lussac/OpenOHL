// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! A lattice body **proposed** from the structure's height and its
//! attachment points (2026-12-21): the widths at the feet and at the arms,
//! the panels, how deep the arms are at the body, the peak and the feet —
//! a few numbers a person changes, not a form to fill in. Built with the
//! generators there are ([`crate::generators`]), all in one edit.
//!
//! The proportions are not guessed: they are measured from open laser
//! scanning data of overhead lines, 7 985 lattice masts of 131 lines whose
//! legs and arms are well seen (docs/theory/structure-geometry.md,
//! *Proportions of the proposed body*, gives the medians and the spread).
//! They are where masts usually are, no rule and no check: whether the
//! structure stands is for the calculation to say.

use ohl_structures::{LibraryItem, StructureType};
use toml_edit::DocumentMut;

use crate::body::{
    ArmShape, Bracing, Crossarm, Generator, Kind, Panel, Panels, Peak, Plan, Redundants, generators,
};
use crate::rebuild::{Report, apply, rebuild, remove_generator};

/// Masts the proportions are measured on.
pub const MEASURED_MASTS: usize = 7_985;

/// The body's width at the lowest arm, m: a constant, per metre of the
/// longest arm (from the axis to its tip), per metre between the lowest
/// and the highest arm. Fitted to the masts measured: half of them are
/// within 0.30 m of it, nine of ten within 0.79 m.
pub const WAIST: [f64; 3] = [0.22, 0.21, 0.075];

/// The body widens so much per metre below the lowest arm, both sides
/// together (median; eight of ten masts 0.060 to 0.191).
pub const TAPER_BELOW: f64 = 0.080;

/// The body narrows so much per metre from the lowest to the highest arm
/// (median; eight of ten masts 0.059 to 0.089).
pub const TAPER_ABOVE: f64 = 0.072;

/// An arm's depth at the body, m: a constant and per metre of its length
/// from the axis (eight of ten arms from 0.21 m less to 0.34 m more).
pub const ARM_DEPTH: [f64; 2] = [0.75, 0.15];

/// The slope of crossed bracing in a face, degrees from the horizontal
/// (median of 1 637 crossed panels seen; eight of ten 28 to 47).
pub const CROSSED_ANGLE: f64 = 37.0;

/// The slope of single bracing, one diagonal per panel and face, degrees
/// (median of 30 984 diagonals seen; eight of ten 22 to 36).
pub const SINGLE_ANGLE: f64 = 28.0;

/// Two points within this height are at one arm level, m.
const ONE_LEVEL: f64 = 0.5;

/// Off the structure's axis by more than this: an arm's point, m.
const OFF_AXIS: f64 = 0.1;

/// The arms at one height.
#[derive(Debug, Clone, PartialEq)]
pub struct ArmLevel {
    /// Level of their lower chords at the body, m.
    pub level: f64,
    /// The points they reach.
    pub points: Vec<String>,
    /// The longest, from the axis, m.
    pub reach: f64,
    /// Their depth at the body, m: the upper chords start so much higher.
    pub depth: f64,
}

/// A body proposed.
#[derive(Debug, Clone, PartialEq)]
pub struct BodyPlan {
    /// Level of the feet, m.
    pub foot: f64,
    /// Width at the feet, m (square in plan).
    pub base: f64,
    /// Width at the lowest arm, m.
    pub waist: f64,
    /// Width at the top of the body, m.
    pub top: f64,
    /// The pattern of the faces.
    pub bracing: Bracing,
    /// The bracing's slope the panels' heights are made from, degrees.
    pub angle: f64,
    /// Redundants in the panels below the arms.
    pub redundants: Redundants,
    /// Plan bracing where the slope changes and at the arms.
    pub plan: Plan,
    /// The arms, lowest first.
    pub arms: Vec<ArmLevel>,
    /// The arms' shape.
    pub arm_shape: ArmShape,
    /// Points on the axis above the body: a peak to them.
    pub peak: Vec<String>,
    /// Points on the axis no higher than the highest arm, inside the body (a
    /// middle phase): hung from the four corners of its next level up.
    pub inside: Vec<String>,
    /// The feet pinned.
    pub pin_feet: bool,
}

/// The slope proposed for `b`, degrees: as measured for crossed and single
/// bracing; the others (not measured) as crossed.
pub fn usual_angle(b: Bracing) -> f64 {
    match b {
        Bracing::Single | Bracing::Warren => SINGLE_ANGLE,
        Bracing::X | Bracing::K | Bracing::Diamond => CROSSED_ANGLE,
    }
}

/// To a tenth of a metre: a proposal is no more exact.
fn tenth(v: f64) -> f64 {
    (v * 10.0).round() / 10.0
}

fn mm(v: f64) -> f64 {
    (v * 1000.0).round() / 1000.0
}

/// The generator of the kind of `like` the file has (its id), else `like`'s
/// id.
fn id_of(t: &StructureType, like: &Kind, id: &str) -> String {
    let all = generators(t).unwrap_or_default();
    if let Some(g) = all.iter().find(|g| g.kind.key() == like.key()) {
        return g.id.clone();
    }
    match all.iter().any(|g| g.id == id) {
        true => crate::next_id(all.iter().map(|g| g.id.as_str()), id),
        false => id.to_owned(),
    }
}

/// The attachment points a proposal joins: those of the file on no joint
/// or member, or on a joint a generator made.
fn points(t: &StructureType) -> impl Iterator<Item = (&ohl_structures::TypePoint, [f64; 3])> {
    t.points
        .iter()
        .filter(|p| {
            p.member.is_none()
                && p.node
                    .as_ref()
                    .is_none_or(|n| t.nodes.iter().any(|x| &x.id == n && x.made_by.is_some()))
        })
        .map(|p| (p, p.position().map(|v| v.si())))
}

/// The body proposed for `t`, from its feet and its attachment points; why
/// there is none (no point beside the axis yet).
pub fn propose(t: &StructureType) -> Result<BodyPlan, String> {
    let foot = t.foot_level();
    let mut arms: Vec<ArmLevel> = Vec::new();
    let mut at: Vec<(f64, f64, String)> = points(t)
        .filter(|(_, p)| p[0].hypot(p[1]) > OFF_AXIS && p[2] > foot + 1.0)
        .map(|(x, p)| (p[2], p[0].abs().max(p[1].abs()), x.label.clone()))
        .collect();
    at.sort_by(|a, b| a.0.total_cmp(&b.0));
    for (z, reach, label) in at {
        match arms.last_mut() {
            Some(a) if z - a.level <= ONE_LEVEL => {
                a.points.push(label);
                a.reach = a.reach.max(reach);
            }
            _ => arms.push(ArmLevel {
                level: z,
                points: vec![label],
                reach,
                depth: 0.0,
            }),
        }
    }
    let (Some(first), Some(last)) = (arms.first(), arms.last()) else {
        return Err(
            "no attachment point beside the axis yet: where the wires hang decides the arms and \
             the body (Geometry › Points & strings)"
                .into(),
        );
    };
    let (low, high) = (first.level, last.level);
    let longest = arms.iter().map(|a| a.reach).fold(0.0, f64::max);
    let waist = WAIST[0] + WAIST[1] * longest + WAIST[2] * (high - low);
    let base = waist + TAPER_BELOW * (low - foot);
    // Points on the axis above the highest arm: a peak.
    let on_axis: Vec<(String, f64)> = points(t)
        .filter(|(_, p)| p[0].hypot(p[1]) <= OFF_AXIS && p[2] > high)
        .map(|(x, p)| (x.label.clone(), p[2]))
        .collect();
    let inside: Vec<String> = points(t)
        .filter(|(_, p)| p[0].hypot(p[1]) <= OFF_AXIS && p[2] <= high)
        .map(|(x, _)| x.label.clone())
        .collect();
    let lowest_peak = on_axis.iter().map(|p| p.1).fold(f64::INFINITY, f64::min);
    let n = arms.len();
    for k in 0..n {
        let room = match arms.get(k + 1) {
            Some(up) => 0.8 * (up.level - arms[k].level),
            None => 0.8 * (lowest_peak - arms[k].level),
        };
        let depth = ARM_DEPTH[0] + ARM_DEPTH[1] * arms[k].reach;
        arms[k].depth = tenth(depth.min(room)).max(0.1);
    }
    let end = high + arms[n - 1].depth;
    let top = (waist - TAPER_ABOVE * (end - low)).max(0.4 * waist);
    Ok(BodyPlan {
        foot,
        base: tenth(base),
        waist: tenth(waist),
        top: tenth(top),
        bracing: Bracing::X,
        angle: CROSSED_ANGLE,
        redundants: Redundants::None,
        plan: Plan::X,
        arms,
        arm_shape: ArmShape::Triangular,
        peak: on_axis.into_iter().map(|p| p.0).collect(),
        inside,
        pin_feet: true,
    })
}

/// The levels that divide the body from `z0` (width `w0`) to `z1` (`w1`)
/// into panels of one slope: `tan` = a panel's height over its width. The
/// tops, the last one `z1`.
fn divide(z0: f64, w0: f64, z1: f64, w1: f64, tan: f64) -> Vec<f64> {
    let (h, k) = (z1 - z0, (w1 - w0) / (z1 - z0));
    let straight = (w1 - w0).abs() < 1e-6;
    let whole = if straight {
        h / (w0 * tan)
    } else {
        (w1 / w0).ln() / (k * tan)
    };
    let n = whole.round().clamp(1.0, 60.0) as usize;
    (1..=n)
        .map(|i| {
            let share = i as f64 / n as f64;
            if i == n {
                z1
            } else if straight {
                z0 + h * share
            } else {
                z0 + (w0 * (w1 / w0).powf(share) - w0) / k
            }
        })
        .collect()
}

impl BodyPlan {
    /// Why it cannot be built, if so.
    pub fn check(&self) -> Result<(), String> {
        for (what, v) in [
            ("the width at the feet", self.base),
            ("the width at the lowest arm", self.waist),
            ("the width at the top", self.top),
        ] {
            if v.is_nan() || v <= 0.0 {
                return Err(format!("{what} must be more than 0"));
            }
        }
        if !(5.0..=80.0).contains(&self.angle) {
            return Err("the bracing's slope must be 5° to 80°".into());
        }
        for (k, a) in self.arms.iter().enumerate() {
            if a.depth.is_nan() || a.depth <= 0.0 {
                return Err(format!(
                    "the arms at {:.2} m: their height at the body must be more than 0",
                    a.level
                ));
            }
            if let Some(up) = self.arms.get(k + 1)
                && a.level + a.depth > up.level + 1e-6
            {
                return Err(format!(
                    "the arms at {:.2} m reach {:.2} m up the body, above the next arms at {:.2} \
                     m: make them less high",
                    a.level, a.depth, up.level
                ));
            }
            let half = self.width_at(a.level) / 2.0;
            if a.reach <= half + 0.05 {
                return Err(format!(
                    "the body is {:.2} m wide at {:.2} m, as far out as {}: make it narrower",
                    2.0 * half,
                    a.level,
                    a.points.join(", ")
                ));
            }
        }
        Ok(())
    }

    /// The top of the body: where the highest arm's upper chords start, m.
    pub fn end(&self) -> f64 {
        self.arms.last().map_or(self.foot, |a| a.level + a.depth)
    }

    /// The body's width at level `z`, m.
    pub fn width_at(&self, z: f64) -> f64 {
        let low = self.arms.first().map_or(self.foot, |a| a.level);
        let end = self.end();
        if z <= low {
            let share = ((z - self.foot) / (low - self.foot).max(1e-9)).clamp(0.0, 1.0);
            self.base + (self.waist - self.base) * share
        } else {
            let share = ((z - low) / (end - low).max(1e-9)).clamp(0.0, 1.0);
            self.waist + (self.top - self.waist) * share
        }
    }

    /// The tops of the panels, lowest first: below the arms by the
    /// bracing's slope, then one per arm's height at the body and what
    /// lies between two arms.
    pub fn tops(&self) -> Vec<f64> {
        let tan = self.angle.to_radians().tan();
        let mut out = Vec::new();
        let mut from = self.foot;
        for a in &self.arms {
            if a.level > from + 1e-3 {
                out.extend(divide(
                    from,
                    self.width_at(from),
                    a.level,
                    self.width_at(a.level),
                    tan,
                ));
            }
            out.push(a.level + a.depth);
            from = a.level + a.depth;
        }
        out.iter().map(|z| mm(*z)).collect()
    }

    /// The generators of the file this body takes the place of (their ids):
    /// every body, crossarm and peak generator.
    pub fn replaced(&self, t: &StructureType) -> Vec<String> {
        generators(t)
            .unwrap_or_default()
            .into_iter()
            .filter(|g| matches!(g.kind, Kind::Panels(_) | Kind::Crossarm(_) | Kind::Peak(_)))
            .map(|g| g.id)
            .collect()
    }

    /// The generators that build it, in their order; the ids those the file
    /// has where it has one of the kind.
    pub fn generators(&self, t: &StructureType) -> Vec<Generator> {
        let tops = self.tops();
        let low = self.arms.first().map_or(self.foot, |a| a.level);
        let n = tops.len();
        let panels = Kind::Panels(Panels {
            bottom: None,
            feet: [self.base, self.base],
            waist: [self.top, self.top],
            panels: tops
                .iter()
                .enumerate()
                .map(|(k, z)| Panel {
                    top: *z,
                    bracing: self.bracing,
                    horizontal: true,
                    // Where the slope changes: at the lowest arm.
                    width: ((*z - low).abs() < 1e-3 && k + 1 < n)
                        .then_some([self.waist, self.waist]),
                    redundants: match *z <= low + 1e-3 {
                        true => self.redundants,
                        false => Redundants::None,
                    },
                    plan: Plan::None,
                })
                .collect(),
            plan_auto: self.plan,
        });
        // Several points on one side at one level: one arm carries them.
        let side = |label: &str| {
            t.points.iter().find(|p| p.label == label).map(|p| {
                let [x, y, _] = p.position().map(|v| v.si());
                if x.abs() >= y.abs() {
                    (0, x > 0.0)
                } else {
                    (1, y > 0.0)
                }
            })
        };
        let one_arm = self.arms.iter().any(|a| {
            let s: Vec<_> = a.points.iter().map(|p| side(p)).collect();
            (1..s.len()).any(|k| s[..k].contains(&s[k]))
        });
        let arms = Kind::Crossarm(Crossarm {
            points: self.arms.iter().flat_map(|a| a.points.clone()).collect(),
            shape: self.arm_shape,
            one_arm,
        });
        let mut out = vec![
            Generator {
                id: id_of(t, &panels, "body"),
                kind: panels,
            },
            Generator {
                id: id_of(t, &arms, "arms"),
                kind: arms,
            },
        ];
        if !(self.peak.is_empty() && self.inside.is_empty()) {
            let peak = Kind::Peak(Peak {
                points: self.peak.iter().chain(&self.inside).cloned().collect(),
                height: 0.0,
            });
            out.push(Generator {
                id: id_of(t, &peak, "peak"),
                kind: peak,
            });
        }
        out
    }
}

/// Builds `plan` in `doc` (the document of `t`): body, arms, peak, the
/// body's plan bracing at the arms, the feet pinned; one edit.
pub fn build(doc: &mut DocumentMut, t: &StructureType, plan: &BodyPlan) -> Result<Report, String> {
    plan.check()?;
    let read = |doc: &DocumentMut| {
        StructureType::parse(std::path::Path::new("structure.ohls"), &doc.to_string())
            .map_err(|e| e.message)
    };
    let mut now = t.clone();
    let mut report = Report::default();
    let all = plan.generators(t);
    // Another body, arm or peak generator would build into this one.
    for g in plan.replaced(t) {
        if all.iter().any(|x| x.id == g) {
            continue;
        }
        report.removed += remove_generator(doc, &now, &g).removed;
        now = read(doc)?;
    }
    for g in &all {
        let r = apply(doc, &now, g)?;
        report.joints += r.joints;
        report.members += r.members;
        report.removed += r.removed;
        report.kept.extend(r.kept);
        now = read(doc)?;
    }
    if plan.plan != Plan::None {
        // Built again now that the arms' levels are known.
        let before = now
            .members
            .iter()
            .filter(|m| m.made_by.as_deref() == Some(all[0].id.as_str()))
            .count();
        let r = rebuild(doc, &now, &all[0].id)?;
        report.members += r.members - before.min(r.members);
        now = read(doc)?;
    }
    if plan.pin_feet {
        for n in &now.nodes {
            if (n.point[2].si() - plan.foot).abs() < 1e-3 && n.support.is_none() {
                crate::set_support(doc, &n.id, Some("pinned"));
            }
        }
    }
    Ok(report)
}
