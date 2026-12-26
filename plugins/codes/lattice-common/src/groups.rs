// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! A joint's bolt groups as both codes check them: the records (moved from
//! both plugins' `groups`, 2026-12-01; the bolt and the group 2026-12-25),
//! the prying force on a bolt pulled through a flange or a plate, and every
//! bolt in every case with the worst of them (2026-12-25). What a bolt and
//! a ply resist, and the least distances, are each code's own.

use crate::check::usage_order;
use crate::joints::{Checked, PlateCheck, distance_check, note_once};
use crate::{mm, undefined};

/// A ply the bolts bear on.
#[derive(Debug, Clone, PartialEq)]
pub struct Ply {
    /// Its id (a member's or a plate's).
    pub part: String,
    /// A member (an angle's leg, its free edge rolled); false: a plate.
    pub member: bool,
    /// Thickness, m.
    pub thickness: f64,
    /// Yield strength, Pa.
    pub fy: Option<f64>,
    /// Ultimate strength, Pa.
    pub fu: Option<f64>,
    /// A redundant member.
    pub redundant: bool,
    /// Its edges' distances are known.
    pub known: bool,
}

/// One bolt in one case: its force and, per ply, the distances along the
/// direction it pushes that ply (to the edge, to the next hole) and square
/// to it.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Load {
    /// The force's size, N.
    pub force: f64,
    /// Per ply: to the edge along it, m (none: no edge).
    pub ends: Vec<Option<f64>>,
    /// Per ply: to the nearer edge square to it, m (none: none).
    pub sides: Vec<Option<f64>>,
    /// Per ply: to the next hole's centre along it, m (none: none).
    pub ahead: Vec<Option<f64>>,
}

/// A flange a bolt bends as it pulls (a T-stub's flange; theory page).
#[derive(Debug, Clone, PartialEq)]
pub struct Tee {
    /// The member or plate.
    pub part: String,
    /// Its thickness, m.
    pub thickness: f64,
    /// Its yield strength, Pa.
    pub fy: Option<f64>,
    /// From the bolt to its free edge, m (`a`).
    pub edge: f64,
    /// From the bolt to the web's face, m (`b`).
    pub web: f64,
    /// Its length along the bolts the bolt takes, m (`w`).
    pub width: f64,
}

/// A bolt's data in tension.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct BoltTension {
    /// Its library's tension capacity (its ultimate tensile load f_ub
    /// A_s), N.
    pub capacity: Option<f64>,
    /// The flanges it bends.
    pub tees: Vec<Tee>,
    /// The plates it bends (2026-11-19): flanges without a web — the
    /// whole moment of the pull at the bolt line (each plugin's `groups::plate_prying`).
    pub plates: Vec<Tee>,
    /// The plies it pulls whose bending is not known, in words.
    pub unknown: Vec<String>,
}

/// A group's bolts in tension: per bolt its data, per case per bolt its
/// pull, N.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct GroupTension {
    /// Per bolt (the group's order).
    pub bolts: Vec<BoltTension>,
    /// Per case, per bolt.
    pub loads: Vec<Vec<f64>>,
}

/// What a group gives: per case its usage and the check (none: nothing
/// checked in that case), the governing check, notes and what is not on
/// the safe side.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct GroupResult {
    /// Per case.
    pub usages: Vec<Option<(f64, String)>>,
    /// The governing check over the cases.
    pub governs: String,
    /// Notes.
    pub notes: Vec<String>,
    /// Not on the safe side or not checked.
    pub not_safe: Vec<String>,
}

/// One physical bolt.
#[derive(Debug, Clone, PartialEq)]
pub struct Bolt {
    /// Diameter, m.
    pub diameter: f64,
    /// Hole, m.
    pub hole: Option<f64>,
    /// The bolt's ultimate strength, Pa.
    pub ultimate: Option<f64>,
    /// Shear capacity per plane through the threads, N.
    pub shear_capacity: Option<f64>,
    /// The same through the shank, N.
    pub shank: Option<f64>,
    /// The threads are in the shear plane.
    pub threads_in: Option<bool>,
    /// Its grade as the files name it ("" not given; read by SIA 263's
    /// Table 16).
    pub grade: String,
    /// The planes its force is taken on.
    pub planes: u32,
    /// What it carries (member ends, plates).
    pub carries: Vec<String>,
    /// Where it is from the group's centroid, m.
    pub at: [f64; 2],
}

/// One group.
#[derive(Debug, Clone, PartialEq)]
pub struct Group {
    /// The plies checked.
    pub plies: Vec<Ply>,
    /// The bolts.
    pub bolts: Vec<Bolt>,
    /// Per case, per bolt.
    pub loads: Vec<Vec<Load>>,
    /// Per bolt the total thickness of the packings in its grip, m (0:
    /// none; none: not known, said); none: not sent (an export before
    /// `joint-check-groups-packing`, O49 stage 1c: OpenOHL says where
    /// packings were not sent).
    pub packings: Option<Vec<Option<f64>>>,
}

/// What a code gives of its own to the bending of a flange or a plate under
/// a bolt's pull.
#[derive(Debug, Clone, PartialEq)]
pub struct PryingCode {
    /// The resistance factor f_y is divided by (1: none).
    pub gamma: f64,
    /// The yield strength's share in the plastic moment as the code writes
    /// it: "f_y / 4".
    pub limit: String,
}

/// The prying force on a bolt (diameter `d`, hole `d0`) pulled by `t`
/// through flanges `tees`: the T-stub model of Struik and de Back as
/// Kulak, Fisher & Struik give it (*Guide to Design Criteria for Bolted and
/// Riveted Joints*, 2nd ed., 1987, Eqs. 17.8–17.12, with the modified
/// distances a′ = a + d/2, b′ = b − d/2 and a ≤ 1.25 b of 17.5 and
/// 17.6.1): B = T (1 + δα b′ / ((1 + δα) a′)), taken with α = δ = 1 — the
/// largest the model gives, B rising with both (on the safe side) — so Q
/// = T b′ / (2 a′); the flange giving the most governs (the least stiff
/// part, Guide 17.6.1). With each flange's bending (the model's mechanism,
/// Eq. 17.12 with α = 1: T b′ ≤ (1 + δ) w t² f_y / 4, δ = 1 − d₀/w; f_y
/// over the code's factor, `code`) and what is not covered. Returns (Q, the flange that gives it, the flanges' checks, not safe).
pub fn prying(
    t: f64,
    d: f64,
    d0: f64,
    tees: &[Tee],
    code: &PryingCode,
) -> (f64, Option<String>, Vec<PlateCheck>, Vec<String>) {
    let mut q = 0.0;
    let mut by = None;
    let mut checks = Vec::new();
    let mut not_safe = Vec::new();
    for x in tees {
        let a = x.edge.min(1.25 * x.web.max(0.0));
        let a1 = a + d / 2.0;
        let b1 = x.web - d / 2.0;
        if b1 <= 0.0 {
            not_safe.push(format!(
                "the bolt within half a diameter of {}'s web: the local prying of its head \
                 (Kulak et al. Fig. 17.19) not covered",
                x.part
            ));
            continue;
        }
        // (A bolt beyond the flange's edge: no lever to hold it by.)
        let qi = if a1 > 0.0 {
            t * b1 / (2.0 * a1)
        } else {
            f64::INFINITY
        };
        if qi > q {
            q = qi;
            by = Some(format!(
                "{}: a′ {:.0} mm, b′ {:.0} mm",
                x.part,
                mm(a1),
                mm(b1)
            ));
        }
        let Some(fy) = x.fy else {
            not_safe.push(format!(
                "the bending of {} under the bolt's pull not checked (no yield strength)",
                x.part
            ));
            continue;
        };
        let delta = (1.0 - d0 / x.width.max(1e-9)).max(0.0);
        checks.push(PlateCheck {
            what: format!(
                "bending of {} under the bolt's pull {:.1} kN (T-stub of Struik and de Back, \
                 Kulak et al. Eq. 17.12, α = 1: T b′ ≤ (1 + δ) w t² {}; b′ {:.0} \
                 mm, w {:.0} mm, δ {:.2})",
                x.part,
                t / 1000.0,
                code.limit,
                mm(b1),
                mm(x.width),
                delta
            ),
            demand: t * b1,
            resistance: (1.0 + delta) * x.width * x.thickness.powi(2) * fy / 4.0 / code.gamma,
            distance: false,
        });
    }
    (q, by, checks, not_safe)
}

/// The prying force on a bolt (diameter `d`, hole `d0`) pulled by `t`
/// through plates `plates` (2026-11-19, the decision of that day:
/// a gusset plate's own prying and bending by the same T-stub model as an
/// angle's flange): a plate is a flange **without a web** — the pull
/// reaches it through the bolts of the members on it, which hold it
/// against no turning — so the model's moment at the web is taken as none
/// and the whole moment of the pull is at the bolt line (Kulak, Fisher &
/// Struik's Eq. 17.8 with no moment at the web; their Eq. 17.11 with
/// δα/(1 + δα) at its largest, 1): Q = T b′/a′, twice a flange's with α = δ = 1
/// (on the safe side), with the same a′ = a + d/2, b′ = b − d/2, a ≤ 1.25
/// b. Its bending: the moment at the bolt line on the net section, T b′ ≤
/// δ w t² f_y / 4 (δ = 1 − d₀/w). Returns as [`prying`].
pub fn plate_prying(
    t: f64,
    d: f64,
    d0: f64,
    plates: &[Tee],
    code: &PryingCode,
) -> (f64, Option<String>, Vec<PlateCheck>, Vec<String>) {
    let mut q = 0.0;
    let mut by = None;
    let mut checks = Vec::new();
    let mut not_safe = Vec::new();
    for x in plates {
        let a = x.edge.min(1.25 * x.web.max(0.0));
        let a1 = a + d / 2.0;
        let b1 = x.web - d / 2.0;
        if b1 <= 0.0 {
            not_safe.push(format!(
                "the bolt within half a diameter of where the pull reaches plate {}: the local \
                 prying of its head (Kulak et al. Fig. 17.19) not covered",
                x.part
            ));
            continue;
        }
        let qi = if a1 > 0.0 { t * b1 / a1 } else { f64::INFINITY };
        if qi > q {
            q = qi;
            by = Some(format!(
                "plate {} (no web: Q = T b′/a′): a′ {:.0} mm, b′ {:.0} mm",
                x.part,
                mm(a1),
                mm(b1)
            ));
        }
        let Some(fy) = x.fy else {
            not_safe.push(format!(
                "the bending of plate {} under the bolt's pull not checked (no yield strength)",
                x.part
            ));
            continue;
        };
        let delta = (1.0 - d0 / x.width.max(1e-9)).max(0.0);
        checks.push(PlateCheck {
            what: format!(
                "bending of plate {} under the bolt's pull {:.1} kN (T-stub of Struik and de \
                 Back without a web, Kulak et al. Eq. 17.8 with no moment at the web: T b′ ≤ δ w \
                 t² {}; b′ {:.0} mm, w {:.0} mm, δ {:.2})",
                x.part,
                t / 1000.0,
                code.limit,
                mm(b1),
                mm(x.width),
                delta
            ),
            demand: t * b1,
            resistance: delta * x.width * x.thickness.powi(2) * fy / 4.0 / code.gamma,
            distance: false,
        });
    }
    (q, by, checks, not_safe)
}

/// A bolt's pull with its prying force.
#[derive(Debug, Clone, PartialEq)]
pub struct Pull {
    /// The pull and the prying force together, N.
    pub force: f64,
    /// The prying force in words, after a comma (empty: none).
    pub words: String,
}

/// The prying force on bolt `b` (hole `d0`) pulled by `t` (N): the largest
/// of its flanges' ([`prying`]) and its plates' ([`plate_prying`]); their
/// bending and what is not covered into `out`.
pub fn pull(
    b: &Bolt,
    bt: &BoltTension,
    t: f64,
    d0: f64,
    code: &PryingCode,
    out: &mut Checked,
) -> Pull {
    let d = b.diameter;
    let (qf, byf, flanges, said) = prying(t, d, d0, &bt.tees, code);
    out.checks.extend(flanges);
    out.not_safe.extend(said);
    // The plates' prying (2026-11-19): the largest of all governs.
    let (qp, byp, plates, said) = plate_prying(t, d, d0, &bt.plates, code);
    out.checks.extend(plates);
    out.not_safe.extend(said);
    let (q, by) = if qp > qf { (qp, byp) } else { (qf, byf) };
    for u in &bt.unknown {
        out.not_safe.push(format!(
            "the prying of {u} under the bolt's pull not worked out (its bending not known)"
        ));
    }
    Pull {
        force: t + q,
        words: match &by {
            Some(w) => format!(", prying {:.1} kN ({w})", q / 1000.0),
            None => String::new(),
        },
    }
}

/// What is said of a bolt in tension without a tension capacity or an
/// ultimate strength.
pub const NO_TENSION_CAPACITY: &str =
    "bolt tension not checked (no tension capacity nor ultimate strength of the bolt)";

/// The check of a bolt pulled by `t` (N; `pull`: with its prying) against
/// its resistance `rt` (N) by the code's `rule`.
pub fn bolt_tension(t: f64, pull: &Pull, rt: f64, rule: &str) -> PlateCheck {
    PlateCheck {
        what: format!(
            "bolt tension: pull {:.1} kN{}, {:.1} kN together ({rule})",
            t / 1000.0,
            pull.words,
            pull.force / 1000.0
        ),
        demand: pull.force,
        resistance: rt,
        distance: false,
    }
}

/// The check of a bolt's shear `v` and pull (N) together against their
/// resistances `rv` and `rt` (N): the root of the sum of the shares'
/// squares, by the code's `rule`.
pub fn shear_with_tension(v: f64, rv: f64, pull: &Pull, rt: f64, rule: &str) -> PlateCheck {
    PlateCheck {
        what: format!(
            "bolt shear and tension together {:.1} and {:.1} kN ({rule})",
            v / 1000.0,
            pull.force / 1000.0
        ),
        demand: ((pull.force / rt).powi(2) + (v / rv).powi(2)).sqrt(),
        resistance: 1.0,
        distance: false,
    }
}

/// The check of a bolt's shear force `f` against the resistance `cap` of
/// its planes (N) by the code's `rule`; `cap` none: said not checked.
pub fn bolt_in_shear(b: &Bolt, f: f64, cap: Option<(f64, String)>, out: &mut Checked) {
    let planes = b.planes.max(1);
    match cap {
        Some((cap, rule)) => out.checks.push(PlateCheck {
            what: format!(
                "bolt shear, {planes} plane{} ({rule})",
                if planes == 1 { "" } else { "s" }
            ),
            demand: f,
            resistance: cap,
            distance: false,
        }),
        None => out.not_safe.push(
            "bolt shear not checked (no shear capacity nor ultimate strength of the bolt)".into(),
        ),
    }
}

/// A distance of a bolt in ply `part` against the code's least one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Distance {
    /// To the ply's edge along the bolt's force.
    End,
    /// To the next hole along it.
    Spacing,
    /// To the ply's edge square to it.
    Edge,
}

/// The check of a bolt's distance `have` in ply `part` against the code's
/// `least` one (m) of its `clause`.
pub fn ply_distance(kind: Distance, part: &str, have: f64, least: f64, clause: &str) -> PlateCheck {
    let what = match kind {
        Distance::End => format!("end distance in {part} along the bolt's force"),
        Distance::Spacing => format!("spacing in {part} to the next hole along the bolt's force"),
        Distance::Edge => format!("edge distance in {part} square to the bolt's force"),
    };
    distance_check(&what, have, least, clause)
}

/// Every bolt of `g` checked in every case (`strengths`: each case's
/// strength factor), in tension too where `tension` gives its pull: per
/// case the most loaded bolt's usage and check. The code's own: `bolt` —
/// a bolt (its number and record) bearing on the group's plies under a
/// load; `pulled` — the same bolt pulled by a force beside its shear, N.
/// `out`: the result with what the code says of the group before.
pub fn check_group(
    g: &Group,
    strengths: &[f64],
    tension: Option<&GroupTension>,
    mut out: GroupResult,
    bolt: impl Fn(usize, &Bolt, &Load) -> Checked,
    pulled: impl Fn(usize, &Bolt, &BoltTension, f64, f64) -> Checked,
) -> GroupResult {
    let mut worst: Option<f64> = None;
    for (n, strength) in strengths.iter().enumerate() {
        let mut best: Option<(f64, String)> = None;
        for (k, b) in g.bolts.iter().enumerate() {
            let Some(l) = g.loads.get(n).and_then(|x| x.get(k)) else {
                continue;
            };
            let pull = tension.and_then(|gt| {
                let t = gt.loads.get(n)?.get(k).copied()?;
                Some((gt.bolts.get(k)?, t))
            });
            if let Some(what) = undefined::of_bolt(g, k, l, pull) {
                let mut c = Checked::default();
                c.not_a_number(&format!("bolt {} of {}", k + 1, g.bolts.len()), what);
                for w in c.not_safe {
                    note_once(&mut out.not_safe, w);
                }
                continue;
            }
            let mut c = bolt(k, b, l);
            if let Some((bt, t)) = pull
                && t > 0.0
            {
                let mut x = pulled(k, b, bt, t, l.force);
                // What is not worked out matters where the pull is 1 %
                // or more of the shear (the core's rule).
                if t < 0.01 * l.force || t < 1.0 {
                    x.not_safe.retain(|w| !w.contains("not worked out"));
                }
                c.checks.extend(x.checks);
                c.notes.extend(x.notes);
                c.not_safe.extend(x.not_safe);
            }
            for w in &c.notes {
                note_once(&mut out.notes, w.clone());
            }
            for w in &c.not_safe {
                note_once(&mut out.not_safe, w.clone());
            }
            if let Some((u, chk)) = c.governing(*strength)
                && best.as_ref().is_none_or(|x| usage_order(u, x.0).is_gt())
            {
                best = Some((
                    u,
                    format!(
                        "bolt {} of {} (carries {}; at {:+.0}, {:+.0} mm), {:.1} kN: {}",
                        k + 1,
                        g.bolts.len(),
                        b.carries.join(", "),
                        mm(b.at[0]),
                        mm(b.at[1]),
                        l.force / 1000.0,
                        chk.what
                    ),
                ));
            }
        }
        if let Some((u, w)) = &best
            && worst.is_none_or(|x| usage_order(*u, x).is_gt())
        {
            worst = Some(*u);
            out.governs = w.clone();
        }
        out.usages.push(best);
    }
    out
}
