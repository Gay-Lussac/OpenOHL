// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! What both codes' member capacities share (moved from the asce10
//! plugin's `asce10` and the sia263 plugin's `shared`, 2026-12-01): whether
//! an end's shear planes are proved, and torsional and torsional-flexural
//! buckling by elastic theory (ASCE 10-97 3.8, 3.9, which the SIA 263 check
//! uses too).

use crate::model::{Onto, Section};

/// Whether `planes` worked out for an end onto `onto` are proved by its
/// plies and so count over the member's design data: a splice's covers,
/// or two planes or more (O49 stage 1b, 2026-11-27; the same rule as
/// OpenOHL's `ohl_structures_fe::member_ends::proved_planes`).
pub fn proved_planes(onto: Option<&Onto>, planes: u32) -> bool {
    matches!(onto, Some(Onto::Splice)) || planes >= 2
}

/// The equivalent radius of gyration for torsional buckling r_t (ASCE
/// 10-97 Eq. 3.8-2): warping constant `cw` (m⁶), torsion constant `j`
/// (m⁴), polar second moment about the shear centre `ips` (m⁴), the length
/// free to warp `kt_l` (m).
pub fn torsional_radius(cw: f64, j: f64, ips: f64, kt_l: f64) -> f64 {
    ((cw + 0.04 * j * kt_l * kt_l) / ips).sqrt()
}

/// The equivalent radius of gyration for torsional-flexural buckling r_tf
/// (ASCE 10-97 Eq. 3.8-1) from r_t, the radius about the axis of symmetry
/// r_u, the shear centre's distance from the centroid `u0` and the polar
/// radius about the shear centre `rps`. Ends that differ for twisting and
/// for bending about u (C3.8): r_t / K_t and r_u / K_u passed, the result
/// then r_tf / K'.
pub fn torsional_flexural_radius(rt: f64, ru: f64, u0: f64, rps: f64) -> f64 {
    let (a, b) = (1.0 / (rt * rt), 1.0 / (ru * ru));
    let c = u0 / (rt * ru * rps);
    let sum = a + b + ((a - b).powi(2) + 4.0 * c * c).sqrt();
    (2.0 / sum).sqrt()
}

/// The length free to twist and the length ratios to it that
/// [`torsional_slenderness`] takes for a crossing diagonal which nothing
/// holds out of its plane (`length`, `ratios`: its own, given for the held
/// one; `whole`: the whole diagonal's length): the whole length for both,
/// about either axis, as which of them lies out of the plane is not known
/// (on the safe side). Only ever longer, never shorter (2026-12-25; before,
/// the bending in the torsional-flexural mode kept the short length given).
pub fn unheld_lengths(length: f64, whole: f64, ratios: [f64; 3]) -> (f64, [f64; 3]) {
    let whole = whole.max(length);
    let share = length / whole;
    (whole, ratios.map(|r| (r * share).max(1.0)))
}

/// The slenderness of torsional or torsional-flexural buckling of the
/// section's profile over `length` (ASCE 10-97 3.9.4–3.9.6), with the
/// mode in words and what it assumed; none where the code asks only for
/// flexural buckling (single angles, 3.7 and C3.7; closed sections, 3.9.7)
/// and where the profile is not known (a `[[section]]` table; a `general`
/// profile: `Err`, 3.9.8). The member's ends free to warp (K_t 1: the
/// length free to warp is its whole length, on the safe side); bending
/// about the axis of symmetry by the member's length ratio for it (a
/// crossing diagonal not held out of its plane: [`unheld_lengths`]).
pub fn torsional_slenderness(
    s: &Section,
    length: f64,
    ratios: [f64; 3],
) -> Option<Result<(f64, &'static str), ()>> {
    use ohl_sections::Symmetry;
    let p = s.profile.as_ref()?;
    let sym = p.shape.symmetry();
    if matches!(sym, Symmetry::Angle | Symmetry::Closed) {
        return None;
    }
    // The properties as OpenOHL worked them out (sent with every profile).
    let q = s.properties.as_ref()?;
    let (Some(sc), Some(cw)) = (q.shear_centre, q.warping) else {
        return Some(Err(()));
    };
    if sym == Symmetry::Unknown || q.area <= 0.0 || length <= 0.0 {
        return Some(Err(()));
    }
    let j = q.it.unwrap_or(s.j);
    let u0 = match sym {
        Symmetry::AboutY => (sc[0] - q.centroid[0]).abs(),
        Symmetry::AboutZ => (sc[1] - q.centroid[1]).abs(),
        _ => 0.0,
    };
    let ips = q.iy + q.iz + q.area * u0 * u0;
    let rt = torsional_radius(cw, j, ips, length);
    Some(Ok(match sym {
        Symmetry::AboutY | Symmetry::AboutZ => {
            let (i, k) = if sym == Symmetry::AboutY {
                (q.iy, ratios[0])
            } else {
                (q.iz, ratios[1])
            };
            let ru = (i / q.area).sqrt() / k.max(f64::MIN_POSITIVE);
            let rps = (ips / q.area).sqrt();
            let rtf = torsional_flexural_radius(rt, ru, u0, rps);
            (length / rtf, "torsional-flexural, 3.9.5")
        }
        _ => (
            length / rt,
            if sym == Symmetry::Double {
                "torsional, 3.9.4"
            } else {
                "torsional, 3.9.6"
            },
        ),
    }))
}
