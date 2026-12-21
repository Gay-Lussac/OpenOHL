// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! What both codes' member checks share (moved from both plugins' `check`,
//! 2026-12-01): the usage record, the marks in what governs, the largest
//! moments along a member and the order of usages.

use crate::model::MemberForces;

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
/// passing). OpenOHL counts such a member as it counts one marked not on
/// the safe side: never as passing (`ohl_member_check::LIMIT_EXCEEDED`,
/// whose `LIMIT_FAILS` makes it a failure).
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
pub fn is_single_angle(s: &crate::model::Section) -> bool {
    matches!(
        s.profile.as_ref().map(|p| &p.shape),
        Some(ohl_sections::Shape::EqualAngle { .. } | ohl_sections::Shape::UnequalAngle { .. })
    )
}
