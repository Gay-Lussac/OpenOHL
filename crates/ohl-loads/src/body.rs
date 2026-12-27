// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The loads on the structures' own bodies listed per structure: the wind
//! on their wind bands ([`crate::add_structure_wind`]) and, version 4,
//! the ice and snow on them (decided 2026-11-03: "a load case should be
//! able to apply ice and snow on a pylon structure").

use ohl_line::Line;
use ohl_weather::WeatherCase;

use crate::analysis::{Analyses, body_weights};
use crate::equipment::{OnEquipment, OnPiece, lacking};
use crate::pole::{ShaftIce, pole_ice};
use crate::{AttachmentLoad, CaseLoads};

/// [`crate::add_structure_wind`], and the ice and snow of each case on
/// the structures taking it ([`crate::LoadCase::structure_ice_at`]: with
/// the local conditions taken and a weather case with ice, each
/// structure's local ice too,
/// [`crate::LoadCase::structure_snow_at`]), each a load without a point,
/// down, at the weights' centroid on the structure's axis, labelled "ice
/// on the structure" and "snow on the structure", factored by the
/// vertical factor:
///
/// - a type with a structure model (its members, or `model = "….ohlfe"`):
///   on the members with a profile (the project's `sections` first, then
///   the type's), as the finite-element check takes them
///   (`analysis::body_weights`): ice all round each member's outline,
///   snow on its plan;
/// - a type with a pole: the ice on its shaft (no snow);
/// - else (wind bands or attachment points only): none — the type gives
///   no surface to put them on; a note says which structures.
///
/// And in every case the loads of the structures' equipment
/// (`[[equipment]]`, `add_equipment_loads`).
///
/// These rows are data for the reports and the checks that take the
/// body's loads: the finite-element and pole checks compute the same
/// weights on their members and shaft themselves; the allowable loads at
/// the attachments (Method 2) do not take loads without a point (as the
/// wind bands).
///
/// Expected cost: reads each type's model once (as the usage check).
pub fn add_structure_loads(
    results: &mut [CaseLoads],
    line: &Line,
    types: &ohl_structures::StructureLibrary,
    sections: &ohl_sections::SectionLibrary,
    weather: &[WeatherCase],
) {
    let read = crate::route_types::reading_types(line);
    let line = &*read;
    crate::add_structure_wind(results, line, types, weather);
    add_equipment_loads(results, line, types, weather);
    let weather_of = |r: &CaseLoads| weather.iter().find(|w| w.name == r.case.weather);
    if !results
        .iter()
        .any(|r| weather_of(r).is_some_and(|w| r.case.ices_or_snows(w)))
    {
        return;
    }
    let analyses = Analyses::load_for(types, sections, line);
    let sets = line.case_sets();
    for r in results {
        let Some(w) = weather_of(r) else {
            continue;
        };
        if !r.case.ices_or_snows(w) {
            continue;
        }
        let mut without: Vec<&str> = Vec::new();
        let mut no_snow: Vec<&str> = Vec::new();
        let mut beyond: (Vec<&str>, String) = Default::default();
        for s in &line.structures {
            if !sets.takes(&s.id, r.case.set_name()) {
                continue;
            }
            let ice = match r.case.structure_ice_at(w, Some(s)) {
                Ok(i) => i,
                Err(e) => {
                    if !r.notes.contains(&e) {
                        r.notes.push(e);
                    }
                    None
                }
            };
            // A pole's shaft takes no snow (no horizontal surface): nothing of
            // it is left out there.
            let shaft_alone = r.case.on_structure.snow
                && (s.structure_type.as_deref())
                    .and_then(|t| types.get(t))
                    .is_some_and(|t| {
                        let model = analyses.model_of(t, s.extension.as_deref(), &s.legs);
                        !matches!(model, Some((Ok(_), ..)))
                            && matches!(analyses.pole_of(&t.id), Some(Ok(_)))
                    });
            let snowed = (!shaft_alone).then_some(s);
            if let Some(why) = r.case.structure_snow_beyond(snowed) {
                beyond.0.push(&s.id);
                beyond.1 = why;
            }
            if snowed.is_some_and(|s| r.case.structure_snow_not_given(Some(s)).is_some()) {
                no_snow.push(&s.id);
            }
            let snow = match r.case.structure_snow_at(snowed) {
                Ok(snow) => snow,
                Err(e) => {
                    if !r.notes.contains(&e) {
                        r.notes.push(e);
                    }
                    None
                }
            };
            if ice.is_none() && snow.is_none() {
                continue;
            }
            let Some(t) = s.structure_type.as_deref().and_then(|t| types.get(t)) else {
                without.push(&s.id);
                continue;
            };
            let dz = s
                .extension
                .as_deref()
                .and_then(|e| t.extension(e))
                .map_or(0.0, |e| e.dz.si());
            // (weight, label, height above the structure's base).
            let mut rows: Vec<(f64, &str, f64)> = Vec::new();
            if let Some((Ok(model), extended, _)) =
                analyses.model_of(t, s.extension.as_deref(), &s.legs)
            {
                let weights = body_weights(model, ice, snow.map(|x| x.load()));
                let up = if extended { 0.0 } else { dz };
                if weights.iced == 0 && weights.bare > 0 {
                    // No member with a profile: no outline, no plan.
                    without.push(&s.id);
                }
                if weights.ice > 0.0 {
                    rows.push((weights.ice, "ice on the structure", weights.height + up));
                }
                if weights.snow > 0.0 {
                    rows.push((weights.snow, "snow on the structure", weights.height + up));
                }
            } else if let Some(Ok(pole)) = analyses.pole_of(&t.id) {
                if let Some(i) = ice {
                    let (_, total) = pole_ice(pole, ShaftIce::Layer(i));
                    rows.push((total, "ice on the structure", pole.height() / 2.0 + dz));
                }
            } else {
                without.push(&s.id);
            }
            for (weight, label, z) in rows {
                r.loads.push(without_a_point(
                    s,
                    label.to_owned(),
                    [0.0, 0.0, z],
                    [0.0, 0.0, weight],
                    [0.0, 0.0, weight * r.case.vertical],
                ));
            }
        }
        if !beyond.0.is_empty() {
            r.notes
                .push(format!("{} — at {}", beyond.1, beyond.0.join(", ")));
        }
        if !no_snow.is_empty() {
            r.notes.push(format!(
                "{} — at {}",
                crate::SNOW_NOT_GIVEN,
                no_snow.join(", ")
            ));
        }
        if !without.is_empty() {
            r.notes.push(format!(
                "ice and snow on the structures not counted at {} (their type has no members \
                 with a profile from the cross-section library and no pole: no surface to put \
                 them on — NOT ON THE SAFE SIDE: their weight and wind area are missing from \
                 the loads; give the type a model with profiles or a pole)",
                without.join(", ")
            ));
        }
    }
}

/// A load on the body of `s` without an attachment point, at `at` above its
/// base (its axes); `local` and `factored`: across, along, down.
fn without_a_point(
    s: &ohl_line::Structure,
    label: String,
    at: [f64; 3],
    local: [f64; 3],
    factored: [f64; 3],
) -> AttachmentLoad {
    let (right, ahead) = ohl_line::links::axes(s.orientation_deg);
    let turned = |[x, y]: [f64; 2]| {
        [
            x * right[0] + y * ahead[0] + 0.0,
            x * right[1] + y * ahead[1] + 0.0,
        ]
    };
    let ([dx, dy], [fx, fy]) = (turned([at[0], at[1]]), turned([local[0], local[1]]));
    AttachmentLoad {
        structure: s.id.clone(),
        point: String::new(),
        label,
        sets: Vec::new(),
        sections: Vec::new(),
        at: [
            s.position[0] + dx,
            s.position[1] + dy,
            s.position[2] + at[2],
        ],
        force: [fx, fy, 0.0 - local[2]],
        local,
        factored,
        broken_span: None,
        pull_back: [0.0; 2],
        pull_ahead: [0.0; 2],
        pulls_by_set: Vec::new(),
        span_verticals: Vec::new(),
        lever: [0.0; 3],
        couple: [0.0; 3],
        couple_factored: [0.0; 3],
    }
}

/// The loads of the structures' equipment in every case, each piece's weight,
/// wind, and ice and snow a load of its own without an attachment point, at
/// its middle, factored as the checks take them ([`crate::equipment`]). What
/// a piece does not give is said in the case's notes.
fn add_equipment_loads(
    results: &mut [CaseLoads],
    line: &Line,
    types: &ohl_structures::StructureLibrary,
    weather: &[WeatherCase],
) {
    let of = |s: &ohl_line::Structure| {
        types
            .get(s.structure_type.as_deref()?)
            .filter(|t| !t.equipment.is_empty())
    };
    if !line.structures.iter().any(|s| of(s).is_some()) {
        return;
    }
    let sets = line.case_sets();
    for r in results {
        let w = weather.iter().find(|w| w.name == r.case.weather);
        for s in &line.structures {
            let Some(t) = of(s).filter(|_| sets.takes(&s.id, r.case.set_name())) else {
                continue;
            };
            let turned = w.and_then(|w| r.case.in_structure_axes(w, line, s));
            let case = turned.as_ref().unwrap_or(&r.case);
            let ([plain, factored], said) = {
                let (plain, _) = OnEquipment::of(case, w, Some(s), false);
                let (factored, said) = OnEquipment::of(case, w, Some(s), true);
                ([plain, factored], said)
            };
            let dz = (s.extension.as_deref())
                .and_then(|e| t.extension(e))
                .map_or(0.0, |e| e.dz.si());
            for (k, e) in t.equipment.iter().enumerate() {
                let [p, f] = [&plain, &factored].map(|on| OnPiece::of(e, on));
                // (A joint of a separate model's: at the structure's base.)
                let [x, y, z] = t.equipment_place(e).unwrap_or([0.0, 0.0, t.foot_level()]);
                let at = [x, y, z - t.foot_level() + dz];
                let across = |p: &OnPiece| [p.wind[0], p.wind[1], 0.0];
                let down = |f: f64| [0.0, 0.0, f];
                for (what, local, factored) in [
                    ("weight", down(p.weight), down(f.weight)),
                    ("wind", across(&p), across(&f)),
                    ("ice and snow", down(p.ice + p.snow), down(f.ice + f.snow)),
                ] {
                    if local != [0.0; 3] {
                        let label = format!("equipment {}: {what}", e.name(k));
                        (r.loads).push(without_a_point(s, label, at, local, factored));
                    }
                }
            }
            let said = said
                .into_iter()
                .chain((lacking(t, &factored).into_iter()).map(|n| format!("type {}: {n}", t.id)));
            for n in said {
                if !r.notes.contains(&n) {
                    r.notes.push(n);
                }
            }
        }
    }
}
