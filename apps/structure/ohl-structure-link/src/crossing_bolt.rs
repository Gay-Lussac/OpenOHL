// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! (O44 L34, question 77, decided 2026-12-10) **The crossing bolt**: at a
//! joint where two members' runs cross, each running on through it as one
//! part and nothing else there to lay out, one bolt through the two legs
//! whose faces face each other, a packing between them where they do not
//! touch (`[[crossing]]`, structure file version 39). Asked after the run
//! ([`after_run`], [`crate::LayoutSettings::crossing_bolt`], off by
//! default); the joint is not counted whole by it (the bolt is not drawn
//! in the joint details nor checked yet): it is counted apart, said.

use std::collections::BTreeSet;

use ohl_structures::{LibraryItem as _, StructureType};
use toml_edit::DocumentMut;

use crate::joints::{Arrival, JointDetail};
use crate::{LayoutRun, RunAsk};

/// The words a joint's plan carries when its crossing bolt is written.
pub const CROSSING_WRITTEN: &str = "a crossing bolt written";

/// The faces of the two legs taken as facing each other when their
/// normals are within this of opposite, degrees.
pub const CROSSING_FACES_DEG: f64 = 5.0;

/// The least angle between the two runs for one bolt at their crossing,
/// degrees (nearer parallel: their legs overlap along a length, more than
/// one bolt's joint).
pub const CROSSING_LEAST_DEG: f64 = 20.0;

/// The thickest packing between the two legs a crossing bolt takes by
/// default, m: the bolt's own diameter for the common M16 (a thicker
/// packing bends the bolt; the checks of it are not built yet).
pub const CROSSING_PACKING_MAX: f64 = 0.016;

/// The gap between the two legs below which they touch (no packing), m.
pub const CROSSING_TOUCH: f64 = 0.0005;

/// The two runs crossing at a joint with nothing else to lay out, by the
/// plan's words for its members ("M: runs on into O as one part"); none
/// where any member says otherwise or the runs are not two.
pub fn two_runs(left: &[String]) -> Option<[BTreeSet<String>; 2]> {
    const RUNS: &str = "runs on into ";
    const PART: &str = " as one part";
    let mut runs: Vec<BTreeSet<String>> = Vec::new();
    for w in left {
        let (m, why) = w.split_once(": ")?;
        let o = why.strip_prefix(RUNS)?.strip_suffix(PART)?;
        let hit: Vec<usize> = (0..runs.len())
            .filter(|&k| runs[k].contains(m) || runs[k].contains(o))
            .collect();
        let mut g: BTreeSet<String> = [m.to_owned(), o.to_owned()].into_iter().collect();
        for k in hit.into_iter().rev() {
            g.extend(runs.remove(k));
        }
        runs.push(g);
    }
    let [a, b]: [BTreeSet<String>; 2] = runs.try_into().ok()?;
    Some([a, b])
}

/// One leg of a single angle at the joint: a point of its outer face
/// (the heel), the face's outward normal, the direction across the leg
/// from the heel, its width and the member's axis.
#[derive(Debug, Clone, Copy)]
struct Leg {
    heel: [f64; 3],
    normal: [f64; 3],
    width: f64,
    along: [f64; 3],
    // The angle's thickness and root radius.
    t: f64,
    r: f64,
    // How far the member's line (the profile's centre) lies behind the
    // face, m.
    depth: f64,
}

fn add(a: [f64; 3], b: [f64; 3], k: f64) -> [f64; 3] {
    [a[0] + k * b[0], a[1] + k * b[1], a[2] + k * b[2]]
}

fn sub(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

/// The two legs of `a`'s single angle at the joint at `at` (none: not a
/// single angle).
fn legs(a: &Arrival, at: [f64; 3]) -> Option<[Leg; 2]> {
    let p = a.profile.as_ref()?;
    let g = p.angle?;
    let [x, y, z] = p.axes;
    let o = add(at, a.offset, 1.0);
    let heel = add(add(o, y, g.heel[0]), z, g.heel[1]);
    let neg = |v: [f64; 3]| [-v[0], -v[1], -v[2]];
    Some([
        // The leg along y: its outer face at the heel's z.
        Leg {
            heel,
            normal: neg(z),
            width: g.b,
            along: x,
            t: g.t,
            r: g.r,
            depth: dot(sub(o, heel), z),
        },
        Leg {
            heel,
            normal: neg(y),
            width: g.h,
            along: x,
            t: g.t,
            r: g.r,
            depth: dot(sub(o, heel), y),
        },
    ])
}

/// Where the crossing bolt of two members goes: the packing (m, 0: the
/// legs touch) and the bolt's diameter; or why there is none.
#[derive(Debug, Clone, PartialEq)]
pub struct Crossing {
    /// The two members (one piece of each run).
    pub members: [String; 2],
    /// The gap between the legs facing each other, m (a packing there);
    /// below 0 their overlap as modelled (the legs back to back in the
    /// joint, the members' lines that far apart across them).
    pub gap: f64,
    /// The bolt's diameter, m.
    pub diameter: f64,
    /// Its grade (none: not given).
    pub grade: Option<String>,
}

/// A member's bolts in its design data (`[member.design]` `bolts`): the
/// diameter, m, and the grade (none: not given).
pub fn design_bolt(t: &StructureType, m: &str) -> Option<(f64, Option<String>)> {
    let b = t
        .members
        .iter()
        .find(|x| x.id == m)?
        .design
        .as_ref()?
        .get("bolts")?;
    let d: ohl_core::units::Length = b.get("diameter")?.clone().try_into().ok()?;
    let grade = b.get("grade").and_then(|g| g.as_str()).map(str::to_owned);
    Some((d.si(), grade))
}

/// The crossing bolt of the joint `j` between the pieces `a` and `b` of
/// two runs of structure `t`; `packing_max`: the thickest packing taken,
/// m.
pub fn crossing_of(
    t: &StructureType,
    j: &JointDetail,
    a: &str,
    b: &str,
    packing_max: f64,
) -> Result<Crossing, String> {
    let get = |m: &str| {
        j.arrivals
            .iter()
            .find(|x| x.member == m)
            .ok_or_else(|| format!("{m}: not at the joint"))
    };
    let (ra, rb) = (get(a)?, get(b)?);
    let (Some(la), Some(lb)) = (legs(ra, j.position), legs(rb, j.position)) else {
        return Err("not two single angles".to_owned());
    };
    let bolt = |r: &Arrival| {
        design_bolt(t, &r.member)
            .ok_or_else(|| format!("{}: no bolts in its design data", r.member))
    };
    let ((da, grade), (db, _)) = (bolt(ra)?, bolt(rb)?);
    if (da - db).abs() > 1e-6 {
        return Err(format!(
            "their bolts differ ({:.0} and {:.0} mm)",
            da * 1e3,
            db * 1e3
        ));
    }
    // The edge distance across the leg: the member's, else 1.3 bolt
    // diameters (the larger of the codes' rules for a sheared edge at
    // M16-M24, on the safe side).
    let edge = |r: &Arrival| r.edge_distance.value.unwrap_or(1.3 * da).max(0.0);
    // The gauge on a leg: the member's first, else worked out midway
    // between the least (the nut clear of the root fillet and the other
    // leg) and the most (the edge distance kept to the toe).
    let gauge = |r: &Arrival, l: &Leg| -> Option<f64> {
        let given = r.gauges.value.as_ref().and_then(|g| g.first().copied());
        let least = l.t + l.r + crate::joints::BOLT_DRAWN[0] * da / 3f64.sqrt();
        let most = l.width - edge(r);
        match given {
            Some(g) => (g <= most + 1e-9).then_some(g),
            None => (least <= most + 1e-9).then_some(0.5 * (least + most)),
        }
    };
    let cos = CROSSING_FACES_DEG.to_radians().cos();
    let sin_least = CROSSING_LEAST_DEG.to_radians().sin();
    let mut best: Option<(f64, String)> = None;
    let mut why = "no legs facing each other".to_owned();
    for p in &la {
        for q in &lb {
            if dot(p.normal, q.normal) > -cos {
                continue;
            }
            // The gap from p's face out to q's (q's steel beyond it);
            // below 0 the legs overlap as modelled — the two lines meeting
            // at the node — and lie back to back in the joint, their lines
            // that far apart across them: taken while the overlap is no
            // more than the two members' lines lie behind their faces.
            let gap = dot(sub(q.heel, p.heel), p.normal);
            if gap < -(p.depth + q.depth + CROSSING_TOUCH) {
                why = format!(
                    "the legs facing each other overlap by {:.1} mm, more than the members' lines \
                     lie behind them",
                    -gap * 1e3
                );
                continue;
            }
            if gap > packing_max {
                why = format!(
                    "the legs facing each other {:.1} mm apart (a packing at most {:.0} mm)",
                    gap * 1e3,
                    packing_max * 1e3
                );
                continue;
            }
            if gauge(ra, p).is_none() || gauge(rb, q).is_none() {
                why = "no room for a bolt across a leg (its edge distance and the nut clear of the root)"
                    .to_owned();
                continue;
            }
            // The two gauge lines in p's face plane: where they cross.
            let s = {
                let c = [
                    p.along[1] * q.along[2] - p.along[2] * q.along[1],
                    p.along[2] * q.along[0] - p.along[0] * q.along[2],
                    p.along[0] * q.along[1] - p.along[1] * q.along[0],
                ];
                dot(c, c).sqrt()
            };
            if s < sin_least {
                why = format!("the runs less than {CROSSING_LEAST_DEG:.0}° apart");
                continue;
            }
            if best.as_ref().is_none_or(|(g, _)| gap.abs() < g.abs()) {
                best = Some((gap, String::new()));
            }
        }
    }
    match best {
        Some((gap, _)) => Ok(Crossing {
            members: [a.to_owned(), b.to_owned()],
            gap,
            diameter: da,
            grade,
        }),
        None => Err(why),
    }
}

/// (Question 77) The crossing bolts after the run, where asked: at each
/// joint with nothing laid out whose members are two runs crossing, the
/// bolt written where the legs face each other (the joint's plan saying
/// so, not counted whole); where none fits, the reason in its notes.
pub fn after_run(mut run: LayoutRun, ask: &RunAsk<'_>) -> Result<LayoutRun, String> {
    if !ask.settings.crossing_bolt {
        return Ok(run);
    }
    let asked: Vec<(usize, [BTreeSet<String>; 2])> = run
        .joints
        .iter()
        .enumerate()
        .filter(|(_, o)| !o.whole() && o.plan.ends.is_empty() && o.plan.hand_members.is_empty())
        .filter_map(|(k, o)| two_runs(&o.plan.left).map(|r| (k, r)))
        .collect();
    if asked.is_empty() {
        return Ok(run);
    }
    let only: BTreeSet<String> = asked
        .iter()
        .map(|(k, _)| run.joints[*k].joint.clone())
        .collect();
    let d = crate::joints::joint_details_at(&run.text, ask.library, ask.bolts, Some(&only))?;
    let t = StructureType::parse(std::path::Path::new("structure.ohls"), &run.text)
        .map_err(|e| e.message)?;
    let mut doc: DocumentMut = run.text.parse().map_err(|e| format!("not TOML: {e}"))?;
    let mut written = 0usize;
    for (k, [ra, rb]) in &asked {
        let id = run.joints[*k].joint.clone();
        let (Some(j), Some(a), Some(b)) = (d.joint(&id), ra.first(), rb.first()) else {
            continue;
        };
        match crossing_of(&t, j, a, b, ask.settings.crossing_packing_max) {
            Ok(c) => {
                let bolt = ohl_structure_edit::connection_edits::CrossingBolt {
                    members: [a.as_str(), b.as_str()],
                    count: 1,
                    diameter: c.diameter,
                    grade: c.grade.as_deref(),
                    packing: (c.gap > CROSSING_TOUCH).then(|| (c.gap * 1e4).ceil() / 1e4),
                };
                ohl_structure_edit::connection_edits::set_crossing(
                    &mut doc,
                    &t,
                    &id,
                    [a.as_str(), b.as_str()],
                    Some(&bolt),
                )?;
                let packing = match bolt.packing {
                    Some(p) => format!("a packing of {:.1} mm", p * 1e3),
                    None if c.gap < -CROSSING_TOUCH => format!(
                        "the legs back to back, the members' lines {:.1} mm apart across them where \
                         the model has them meet: NOT ON THE SAFE SIDE — left out: that offset, in \
                         the analysis (both lines through the node) and in the checks; why it can be \
                         unsafe: the moment it adds at the crossing is not checked; what makes it \
                         safe: the joint detailed and checked by hand, or the members modelled with \
                         that offset",
                        -c.gap * 1e3
                    ),
                    None => "the legs touching".to_owned(),
                };
                run.joints[*k].plan.notes.push(format!(
                    "{CROSSING_WRITTEN} through {a} and {b} (M{:.0}, {packing}) — not drawn in \
                     the joint details nor checked yet: the joint not counted whole",
                    c.diameter * 1e3
                ));
                written += 1;
            }
            Err(why) => run.joints[*k]
                .plan
                .notes
                .push(format!("no crossing bolt through {a} and {b}: {why}")),
        }
    }
    if written > 0 {
        run.text = doc.to_string();
        run.notes.push(format!(
            "crossing bolts written at {written} of the {} joint(s) where two runs cross \
             (question 77; not drawn nor checked yet, the joints not counted whole)",
            asked.len()
        ));
    }
    Ok(run)
}
