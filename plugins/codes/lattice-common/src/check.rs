// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! What both codes' member checks share (moved from both plugins' `check`,
//! 2026-12-01): the usage record, the marks in what governs, the largest
//! moments along a member and the order of usages.

use crate::model::{Analysis, Member, MemberForces, MemberKind, Section, Supported};

/// A member's usage in one load case.
#[derive(Debug, Clone, PartialEq)]
pub struct MemberUsage {
    /// Share of the capacity used (1 = 100 %); none: no capacity.
    pub usage: Option<f64>,
    /// What governs, in words.
    pub governs: String,
}

/// The mark before what a capacity method assumed for a member's missing
/// design data, in what governs: `[assumed: length ratios 1, …]`.
pub const ASSUMED: &str = "[assumed:";

/// The mark before what a member's check could not do, so that its usage
/// may be too low: `[not on the safe side: …]` (OpenOHL counts it).
pub const NOT_SAFE: &str = "[not on the safe side:";

/// Whether a capacity method's note on a member is a part it could not
/// check (its usage then possibly too low), not an assumption on the safe
/// side.
pub fn unchecked_note(note: &str) -> bool {
    note.contains("not checked")
}

/// A single angle's (or lattice member's) end moments are left out of
/// its check unless they would add at least this share of its capacity
/// (1 %): above it the member says what they would add.
pub const ANGLE_MOMENTS_SAID: f64 = 0.01;

/// The mark before the conditions a member's ends take from their
/// connections, per end, in what governs: `[joints: …]`.
pub const JOINTS: &str = "[joints:";

/// The mark of a member checked by the simple check under a design code
/// because its section has no yield strength.
pub const NO_YIELD: &str = "no yield strength: simple check";

/// The mark before a limit of the code a member breaks, in what governs:
/// `[limit exceeded: KL/r 210 above 200 (bracing, ASCE 10-97 3.4) …]`
/// (2026-12-21; before, only words after its usage, so it was shown as
/// passing). OpenOHL shows such a member as failing, its usage without
/// limit (`ohl_member_check::LIMIT_FAILS`, 2026-12-22).
pub const LIMIT_EXCEEDED: &str = "[limit exceeded:";

/// [`LIMIT_EXCEEDED`] of the limits `l` in words (a space before it).
pub fn limit_mark(l: &str) -> String {
    format!(" {LIMIT_EXCEEDED} {l} — not allowed by the code, whatever its usage]")
}

/// What a member of a section without a yield strength is not checked for
/// in compression (the simple check).
pub const NO_YIELD_COMPRESSION: &str = "the code's column curve not checked (no yield strength \
     given: elastic buckling alone)";

/// The mark on what governs a bowed tension-only member, followed by its
/// buckling load: `bowed: carries its buckling load 0.83 kN`.
pub const BOWED: &str = "bowed: carries its buckling load";

/// What governs a slack tension-only member of a model whose tension-only
/// members carry no compression (`[analysis] tension_compression =
/// "none"`).
pub const SLACK_NO_COMPRESSION: &str = "slack (no compression)";

/// The mark before a redundant member's nominal force check in what
/// governs (`[analysis] redundant_force`): `[redundant force: 2.5 % of
/// 37.0 kN, the compression of L12 at N4 (the member it braces): 0.93 kN,
/// 6 % — own force governs]`.
pub const REDUNDANT_FORCE: &str = "[redundant force:";

/// The largest bending moments along a member, about its local y and z
/// (N·m), between its joints: from its end forces and the load along it
/// they include (a frame's self-weight), the moment at every point x —
/// M_y(x) = M_y,i + x F_z,i + q_z x² / 2, M_z(x) = M_z,i − x F_y,i − q_y x²
/// / 2 — its largest at an end or where the shear is zero; plus, for the
/// load put on its joints as halves (member wind, ice, a truss's
/// self-weight), q L² / 8 (a simply supported member's: on the safe side,
/// whatever its ends do).
pub fn moments_along(f: &MemberForces) -> [f64; 2] {
    let e = &f.end_forces;
    let l = f.length;
    let largest = |m0: f64, v: f64, q: f64| -> f64 {
        let at = |x: f64| (m0 + v * x + q * x * x / 2.0).abs();
        let mut best = at(0.0).max(at(l));
        if q.abs() > 0.0 {
            let x = -v / q;
            if x > 0.0 && x < l {
                best = best.max(at(x));
            }
        }
        best
    };
    let my = largest(e[4], e[2], f.span_load[2]) + f.lumped_load[2].abs() * l * l / 8.0;
    let mz = largest(e[5], -e[1], -f.span_load[1]) + f.lumped_load[1].abs() * l * l / 8.0;
    [my, mz]
}

/// Orders two usages, a usage that is not a number above every other
/// (whatever its sign bit), so that the worst of a list is never a pass
/// hiding a failed computation.
pub fn usage_order(a: f64, b: f64) -> std::cmp::Ordering {
    let key = |u: f64| if u.is_nan() { f64::INFINITY } else { u };
    key(a)
        .total_cmp(&key(b))
        .then_with(|| a.is_nan().cmp(&b.is_nan()))
}

/// Whether a section is a single angle (a profile `equal_angle` or
/// `unequal_angle`).
pub fn is_single_angle(s: &Section) -> bool {
    matches!(
        s.profile.as_ref().map(|p| &p.shape),
        Some(ohl_sections::Shape::EqualAngle { .. } | ohl_sections::Shape::UnequalAngle { .. })
    )
}

/// Euler buckling load of a member, N (none without a second moment).
pub fn euler_load(m: &Member) -> Option<f64> {
    let s = &m.section;
    let kl = match m.lk {
        Some(lk) => lk,
        None => m.k * m.length,
    };
    (s.i_min > 0.0).then(|| std::f64::consts::PI.powi(2) * s.e * s.i_min / (kl * kl))
}

/// What is said of a member that can buckle (compressed by `n`, N, tension
/// positive; no resistance given on it) without a second moment about one
/// of its axes: a section given by its area alone, or with one of `iy` and
/// `iz` (with `i_min` it is taken in their place,
/// [`crate::model::Section::buckling_moments`]). The codes' curves then have no slenderness about that axis, and
/// the member was taken up to its yield strength without a word (asce10
/// until 2026-12-26; sia263 in words only, not marked).
pub fn no_second_moment(m: &Member, n: f64) -> Option<String> {
    if n >= 0.0 || m.capacity_compression.is_some() || m.section.i_min > 0.0 {
        return None;
    }
    let s = &m.section;
    let missing: Vec<&str> = [("iy", s.iy), ("iz", s.iz), ("i_min", s.i_min)]
        .into_iter()
        .filter(|(_, i)| *i <= 0.0)
        .map(|(name, _)| name)
        .collect();
    (!missing.is_empty()).then(|| {
        format!(
            "its buckling about an axis without a second moment not checked ({} of its section \
             missing or 0: a slender member carries far less than shown — give the section's)",
            missing.join(", ")
        )
    })
}

/// Whether a truss (or tension-only) member's forces carry end moments:
/// the moments of its eccentric ends its solve could not carry, only bars
/// meeting the joint — OpenOHL puts them in its end forces as a uniform
/// moment (2026-11-18; a truss's solve gives none). Such a member is
/// checked with its bending, by the code's interaction of axial force and
/// bending, as a frame is.
pub fn shifted(m: &Member, f: &MemberForces) -> bool {
    !m.is_frame()
        && m.kind != MemberKind::Cable
        && [4, 5, 10, 11].iter().any(|&k| f.end_forces[k] != 0.0)
}

/// Whether a frame member is checked for its axial force only (unless
/// `[analysis] single_angle_moments`): a single angle, or a lattice
/// member — one whose design data give it a class.
pub fn axial_member(m: &Member) -> bool {
    is_single_angle(&m.section) || m.design.class.is_some()
}

/// The member's usage in one case: its own forces `f`, and — a redundant
/// member with the check on — its nominal force (`supported`: the member
/// it braces, else why not found). `usage_of`: the code's usage of the
/// member under forces, everything else of the case held (the crossing
/// partner's force too: whether it holds the member is asked of the
/// nominal force against that force, 2026-12-24; before, as of the
/// member's own). A value that is not a number: a usage that is not one
/// (OpenOHL shows it as the worst), nothing checked.
pub fn member_usage(
    analysis: &Analysis,
    m: &Member,
    f: &MemberForces,
    supported: &Option<Result<Supported, String>>,
    usage_of: impl Fn(&MemberForces) -> MemberUsage,
) -> MemberUsage {
    if let Some(what) = crate::undefined::of_member(m, f, supported) {
        return MemberUsage {
            usage: Some(f64::NAN),
            governs: format!("{what} is not a number: nothing checked"),
        };
    }
    let own = usage_of(f);
    match analysis.redundant_force {
        Some(share) => with_redundant_force(m, f, share, supported, own, usage_of),
        None => own,
    }
}

/// A redundant member's usage `own` with its nominal force check
/// (`[analysis] redundant_force`): `share` of the compression in the
/// member it braces (`supported`), checked in compression and in tension
/// (the direction of the bracing force is not known; a tension-only
/// member or cable in tension only) by the same capacities as its own
/// force; its usage the larger of its own and the nominal one, what
/// governs saying which ([`REDUNDANT_FORCE`]). Where the braced member
/// could not be determined: said not on the safe side (the nominal check
/// not done). Every other member: `own`.
fn with_redundant_force(
    m: &Member,
    f: &MemberForces,
    share: f64,
    supported: &Option<Result<Supported, String>>,
    mut own: MemberUsage,
    usage_of: impl Fn(&MemberForces) -> MemberUsage,
) -> MemberUsage {
    let Some(supported) = supported else {
        return own;
    };
    let pct = share * 100.0;
    let s = match supported {
        Err(why) => {
            own.governs.push_str(&format!(
                " {NOT_SAFE} redundant force ({pct} %) not checked: {why} — its usage can be \
                 higher]"
            ));
            return own;
        }
        Ok(s) => s,
    };
    let braced = format!(
        "the compression of {} at {} (the member it braces{})",
        s.member,
        s.joint,
        if s.via_redundant {
            ", itself redundant: its design force"
        } else {
            ""
        }
    );
    let nominal = share * s.force;
    if nominal <= 0.0 {
        own.governs.push_str(&format!(
            " {REDUNDANT_FORCE} {braced}: none in this case — none]"
        ));
        return own;
    }
    let pieces = |axial: f64| MemberForces {
        axial,
        end_forces: [0.0; 12],
        slack: false,
        bowed: false,
        length: f.length,
        span_load: [0.0; 3],
        lumped_load: [0.0; 3],
    };
    let mut checks = vec![usage_of(&pieces(nominal))];
    if !matches!(m.kind, MemberKind::Tension | MemberKind::Cable) {
        checks.push(usage_of(&pieces(-nominal)));
    }
    let Some(worst) = checks
        .into_iter()
        .filter(|u| u.usage.is_some())
        .max_by(|a, b| usage_order(a.usage.unwrap_or(0.0), b.usage.unwrap_or(0.0)))
    else {
        own.governs.push_str(&format!(
            " {REDUNDANT_FORCE} {pct} % of {:.2} kN, {braced}: {:.2} kN — no capacity]",
            s.force / 1000.0,
            nominal / 1000.0
        ));
        return own;
    };
    let u_nominal = worst.usage.unwrap_or(0.0);
    let governs_nominal = match own.usage {
        Some(u) => usage_order(u_nominal, u) == std::cmp::Ordering::Greater,
        None => true,
    };
    if governs_nominal {
        MemberUsage {
            usage: worst.usage,
            governs: format!(
                "{} {REDUNDANT_FORCE} {pct} % of {:.2} kN, {braced}: {:.2} kN — governs; own \
                 force {}]",
                worst.governs,
                s.force / 1000.0,
                nominal / 1000.0,
                own.usage
                    .map_or("—".to_owned(), |u| format!("{:.0} %", u * 100.0))
            ),
        }
    } else {
        own.governs.push_str(&format!(
            " {REDUNDANT_FORCE} {pct} % of {:.2} kN, {braced}: {:.2} kN, {:.0} % — own force \
             governs]",
            s.force / 1000.0,
            nominal / 1000.0,
            u_nominal * 100.0
        ));
        own
    }
}

/// What governs a tension-only member that is slack in this case (none:
/// it is not one, or not slack).
pub fn slack(analysis: &Analysis, m: &Member, f: &MemberForces) -> Option<MemberUsage> {
    (m.kind == MemberKind::Tension && f.slack).then(|| MemberUsage {
        usage: Some(0.0),
        governs: if analysis.no_compression {
            SLACK_NO_COMPRESSION.into()
        } else {
            "slack".into()
        },
    })
}

/// A tension-only member in compression (its buckling is in the solve, the
/// cap: no Euler term) against the member's given compression, its
/// section's, else area × yield: its usage and words. Without any of them
/// (`Err`): no usage, but a bowed member says so.
pub fn tension_only_compression(
    m: &Member,
    f: &MemberForces,
    strength: f64,
) -> Result<(f64, String), MemberUsage> {
    let s = &m.section;
    let n = f.axial;
    let bowed = if f.bowed {
        format!("{BOWED} {:.2} kN — ", kn(-n))
    } else {
        String::new()
    };
    let cap = m.capacity_compression.map(|c| (c, " (given)")).or(s
        .compression
        .or(s.yield_strength.map(|y| y * s.area))
        .map(|c| (c, "")));
    match cap {
        Some((cap, given)) => Ok((
            -n / (strength * cap),
            format!(
                "{bowed}compression {:.1} kN of {:.1} kN{given}",
                kn(-n),
                kn(cap)
            ),
        )),
        None => Err(MemberUsage {
            usage: None,
            governs: bowed.trim_end_matches(" — ").to_owned(),
        }),
    }
}

/// A member in compression (`n`, N, tension positive) without a capacity
/// by the code: against the lower of its section's allowable compression
/// (else area × yield) and its elastic buckling load.
pub fn elastic_compression(m: &Member, n: f64, strength: f64) -> Option<(f64, String)> {
    let s = &m.section;
    let squash = s.compression.or(s.yield_strength.map(|y| y * s.area));
    let euler = euler_load(m);
    let cap = match (squash, euler) {
        (Some(a), Some(b)) => Some(if b < a { (b, true) } else { (a, false) }),
        (Some(a), None) => Some((a, false)),
        (None, Some(b)) => Some((b, true)),
        (None, None) => None,
    };
    cap.map(|(cap, buckling)| {
        (
            -n / (strength * cap),
            format!(
                "compression {:.1} kN of {:.1} kN{}",
                kn(-n),
                kn(cap),
                if buckling { " (buckling)" } else { "" }
            ),
        )
    })
}

/// What follows a member's usage in words — `first` (a limit exceeded, no
/// yield strength), its ends' conditions (`joints`), what the method
/// `assumed` on the safe side — and apart what it could not check (its
/// usage then possibly too low).
pub fn marks(first: String, joints: &[String], assumed: &[String]) -> (String, Vec<String>) {
    let mut out = first;
    if !joints.is_empty() {
        out.push_str(&format!(" {JOINTS} {}]", joints.join("; ")));
    }
    let (unchecked, safe): (Vec<&String>, Vec<&String>) =
        assumed.iter().partition(|n| unchecked_note(n));
    if !safe.is_empty() {
        let safe: Vec<&str> = safe.iter().map(|n| n.as_str()).collect();
        out.push_str(&format!(" {ASSUMED} {}]", safe.join(", ")));
    }
    (out, unchecked.into_iter().cloned().collect())
}

/// The mark [`NOT_SAFE`] of the notes `notes` (a space before it; none:
/// empty).
pub fn not_safe_mark(notes: &[String]) -> String {
    if notes.is_empty() {
        return String::new();
    }
    format!(
        " {NOT_SAFE} {} — its usage can be higher than shown; give what is missing, or check it \
         by hand]",
        notes.join(", ")
    )
}

/// Compression (`n`, N, tension positive) without a yield strength:
/// elastic buckling alone, no column curve (2026-12-21: marked; before,
/// said in words only).
pub fn no_yield_compression(m: &Member, n: f64) -> Option<String> {
    (n < 0.0
        && m.section.yield_strength.is_none()
        && m.capacity_compression.is_none()
        && !matches!(m.kind, MemberKind::Cable | MemberKind::Tension))
    .then(|| NO_YIELD_COMPRESSION.to_owned())
}

/// The section's moment resistances about y and z, N·m: given, else f_y W
/// over the code's resistance factor `gamma` (none: neither).
pub fn moment_resistances(s: &Section, gamma: f64) -> [Option<f64>; 2] {
    let of = |given: Option<f64>, w: Option<f64>| {
        given.or(w.zip(s.yield_strength).map(|(w, fy)| w * fy / gamma))
    };
    [of(s.moment_y, s.wy), of(s.moment_z, s.wz)]
}

/// Whether a member is checked with its bending moments: a frame (but one
/// checked for its axial force only, [`axial_member`]), or a truss with the
/// moments of its shift ([`shifted`]).
pub fn bent(analysis: &Analysis, m: &Member, f: &MemberForces) -> bool {
    shifted(m, f) || (m.is_frame() && (!axial_member(m) || analysis.single_angle_moments))
}

/// A member checked for its axial force alone (not a cable): its bending
/// between its joints from the loads along it (its own weight, member
/// wind, ice), said when it would add at least [`ANGLE_MOMENTS_SAID`] of
/// its moment resistances `caps`. About an axis without one (no section
/// modulus or no yield strength) what it would add is not known: said,
/// whatever the moment, from 1 N·m on.
pub fn bending_left_out(
    analysis: &Analysis,
    m: &Member,
    f: &MemberForces,
    strength: f64,
    caps: [Option<f64>; 2],
) -> Option<String> {
    if bent(analysis, m, f) || m.kind == MemberKind::Cable {
        return None;
    }
    let moments = moments_along(f);
    let mut add = 0.0;
    let mut unknown: Vec<&str> = Vec::new();
    for ((axis, moment), cap) in ["y", "z"].into_iter().zip(moments).zip(caps) {
        match cap.filter(|c| *c > 0.0) {
            Some(c) => add += moment / (strength * c),
            None if moment > 1.0 => unknown.push(axis),
            None => {}
        }
    }
    let would = if unknown.is_empty() {
        if add < ANGLE_MOMENTS_SAID {
            return None;
        }
        format!("it would add {:.0} %", add * 100.0)
    } else {
        let known = if add >= ANGLE_MOMENTS_SAID {
            format!(
                "it would add {:.0} % about the other axis, and ",
                add * 100.0
            )
        } else {
            String::new()
        };
        format!(
            "{known}what it would add about {} is not known (no section modulus or no yield \
             strength: give the section's)",
            unknown.join(" and ")
        )
    };
    Some(format!(
        "bending not checked (axial check{}): {would} (My {:.2}, Mz {:.2} kN m along it)",
        if m.is_frame() {
            ", single_angle_moments off — turn it on to take them"
        } else {
            ": a truss member — make it a frame to take them"
        },
        kn(moments[0]),
        kn(moments[1])
    ))
}

/// The bending of a member ([`bent`]) about an axis without a moment
/// resistance among `caps`: it is in no usage, so it is said, each
/// axis with its largest moment (asce10 since 2026-12-25: before, left out
/// without a word). Below 1 N·m nothing is said.
pub fn bending_without_resistance(f: &MemberForces, caps: [Option<f64>; 2]) -> Vec<String> {
    ["y", "z"]
        .into_iter()
        .zip(moments_along(f))
        .zip(caps)
        .filter(|((_, moment), cap)| *moment > 1.0 && cap.is_none_or(|c| c <= 0.0))
        .map(|((axis, moment), _)| {
            format!(
                "its bending about {axis} ({:.2} kN m) not checked (no section modulus or no \
                 yield strength: give the section's)",
                kn(moment)
            )
        })
        .collect()
}

/// The usage of a member checked for its axial force alone.
pub fn axial_alone(axial: Option<(f64, String)>) -> MemberUsage {
    MemberUsage {
        usage: axial.as_ref().map(|a| a.0),
        governs: axial.map(|a| a.1).unwrap_or_default(),
    }
}

/// The linear interaction N/N_c + M_y/M_y,c + M_z/M_z,c with the largest
/// moments along the member ([`moments_along`]) against `caps`
/// ([`moment_resistances`]); a part without a capacity left out. A member
/// without an axial check has no words of its own to say it with: said
/// here ([`bending_without_resistance`]).
pub fn axial_and_bending(
    axial: Option<(f64, String)>,
    f: &MemberForces,
    strength: f64,
    caps: [Option<f64>; 2],
) -> MemberUsage {
    let moments = moments_along(f);
    let said = if axial.is_none() {
        not_safe_mark(&bending_without_resistance(f, caps))
    } else {
        String::new()
    };
    let mut parts: Vec<(f64, String)> = Vec::new();
    parts.extend(axial);
    for ((name, m), cap) in ["My", "Mz"].into_iter().zip(moments).zip(caps) {
        if let Some(c) = cap {
            parts.push((
                m / (strength * c),
                format!("{name} {:.1} kN m of {:.1}", kn(m), kn(c)),
            ));
        }
    }
    if parts.is_empty() {
        return MemberUsage {
            usage: None,
            governs: said.trim_start().to_owned(),
        };
    }
    let usage = parts.iter().map(|p| p.0).sum();
    let governs = if parts.len() == 1 {
        parts[0].1.clone()
    } else {
        parts
            .iter()
            .map(|p| format!("{} ({:.0} %)", p.1, p.0 * 100.0))
            .collect::<Vec<_>>()
            .join(" + ")
    };
    MemberUsage {
        usage: Some(usage),
        governs: governs + &said,
    }
}

/// Newtons in kilonewtons (for the words of a result).
fn kn(x: f64) -> f64 {
    x / 1000.0
}
