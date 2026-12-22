// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! **A wind on the body whose pressure includes the body's shape**
//! (`includes_shape = true` of `[[load_case.structure.wind]]`, 2026-12-22;
//! built, in active development, not approved yet). Some design codes give
//! the wind on a structure as a force per area seen from the wind, the
//! shape of the body already in it. Then no shape factor may be put on it:
//!
//! - **a member** takes pressure × the area it shows to the wind
//!   ([`Model::projected_area`]), along the wind. Members crossing at a
//!   joint are counted twice there (on the safe side). No inclination
//!   factor: the area shown is already smaller;
//! - **a gusset plate** pressure × its area seen from the wind, never in
//!   the lee;
//! - **the wall in the lee**: `lee` × that on the members the member wind
//!   finds behind another face (`ohl_structures_fe::wind`: the same rule as
//!   the shielding of the section library); 1 (the default): the full wind
//!   on both walls;
//! - **above a height**: a member reaching above it takes the larger of the
//!   two pressures on its whole length. The height is over the structure's
//!   place; the body is taken as standing on its tallest extension (the
//!   more parts above, the more wind);
//! - **a pole**: the pole check multiplies a pressure by the pole's own
//!   drag factor, so it gets this pressure divided by it
//!   ([`on_a_pole`]); the larger pressure where there are two.

use ohl_sections::{Shielding, StructureWind};
use ohl_structure_loads::{BodyWindLoad, ShapeWind};
use ohl_structures::StructureType;
use ohl_structures_fe::wind::{Face, MemberWindSetup, WindPlate};
use ohl_structures_fe::{Model, Pole};

/// The most a point of a structure can stand above its height in the file,
/// m: on its tallest extension, its feet on the ground.
pub(crate) fn tallest_extension(t: &StructureType) -> f64 {
    t.extensions.iter().map(|e| e.dz.si()).fold(0.0, f64::max) - t.foot_level()
}

/// The pressure of `wind` at height `z` over the structure's place, Pa.
fn pressure_at(wind: &ShapeWind, z: f64) -> f64 {
    match wind.above {
        Some((height, above)) if z > height => wind.pressure.max(above),
        _ => wind.pressure,
    }
}

/// Which members of `model` are in the lee of another face for a wind
/// towards `w`: those the member wind shields.
fn in_the_lee(model: &Model, faces: &[Face], w: [f64; 3]) -> Vec<bool> {
    let mut out = vec![false; model.members.len()];
    // (Any solidity ratio, any distance: the code names the wall only.)
    let data = StructureWind {
        shielding: Some(Shielding {
            solidity: vec![0.0, f64::MAX],
            spacing: None,
            factor: vec![vec![0.5, 0.5]],
        }),
        ..StructureWind::default()
    };
    let setup =
        MemberWindSetup::with_faces(model, Some(&data), Err("not asked for"), faces.to_vec());
    for r in setup.wind(1.0, w).members {
        out[r.member] = r.shielded_by.is_some();
    }
    out
}

/// The wind on the members and plates of a model.
pub(crate) struct OnBody {
    /// Per member its force, N, structure axes (z up); none: no profile, so
    /// no area.
    pub members: Vec<Option<[f64; 3]>>,
    /// Per plate the same.
    pub plates: Vec<[f64; 3]>,
    /// Its members in the lee.
    pub sheltered: usize,
}

/// `wind` on the members of `model`, each `extra[k]` m wider (iced), and on
/// its `plates`. `faces`: the model's faces, read only for a lee factor.
/// `raised`: how much higher than drawn the body can stand, m.
pub(crate) fn on_body(
    model: &Model,
    faces: &[Face],
    plates: &[WindPlate],
    wind: &ShapeWind,
    extra: &[f64],
    raised: f64,
) -> OnBody {
    let t = wind.towards;
    // Table axes (vertical down) → structure axes (z up).
    let w = [t[0], t[1], -t[2]];
    let lee = if wind.lee < 1.0 {
        in_the_lee(model, faces, w)
    } else {
        vec![false; model.members.len()]
    };
    let members = model
        .members
        .iter()
        .enumerate()
        .map(|(k, m)| {
            model.sections[m.section].profile.as_ref()?;
            // Along the wind: no area.
            let area = model.across(m, w).map_or(0.0, |(_, sin, width)| {
                (width + extra.get(k).copied().unwrap_or(0.0)) * model.length(m) * sin
            });
            let top = model.nodes[m.i].point[2].max(model.nodes[m.j].point[2]) + raised;
            let share = if lee[k] { wind.lee } else { 1.0 };
            let f = pressure_at(wind, top) * share * area;
            Some(w.map(|c| c * f))
        })
        .collect();
    let plates = plates
        .iter()
        .map(|p| {
            let facing = (0..3).map(|k| p.normal[k] * w[k]).sum::<f64>().abs();
            let f = pressure_at(wind, model.nodes[p.node].point[2] + raised) * p.area * facing;
            w.map(|c| c * f)
        })
        .collect();
    OnBody {
        members,
        plates,
        sheltered: lee.iter().filter(|x| **x).count(),
    }
}

/// The pressure the pole check needs for wind `w` (unresolved: none), so
/// that pole `pole` takes w's pressure × its width, with what to say of it.
/// Err: the pole's drag is 0, so no pressure gives it a wind.
pub(crate) fn on_a_pole(w: &BodyWindLoad, pole: &Pole) -> Option<Result<(f64, String), String>> {
    let pressure = w.largest_pressure()?;
    let drag = pole.drag_factor();
    if drag <= 0.0 {
        return Some(Err(format!(
            "NOT ON THE SAFE SIDE: the pole's drag factor is {drag}, so it gets no wind; give it \
             one above 0"
        )));
    }
    // A polygon seen from its corners is wider than across its flats.
    let corners = pole
        .sides
        .map_or(1.0, |n| 1.0 / (std::f64::consts::PI / f64::from(n)).cos());
    let mut said = format!(
        "{pressure:.0} Pa × the pole's width, its drag factor {} taken out (the pressure \
         includes the shape)",
        pole.drag_text()
    );
    if corners > 1.0 {
        said.push_str(&format!(
            ", × {corners:.3} for the width across its corners"
        ));
    }
    if w.above.is_some_and(|a| Some(a.pressure) != w.pressure) {
        said.push_str("; the larger of its two pressures on the whole pole, on the safe side");
    }
    Some(Ok((pressure * corners / drag, said)))
}
