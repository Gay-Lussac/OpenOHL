// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The equipment fixed to a structure (`[[equipment]]`) in a run of the
//! structure application (2026-12-27, built, in active development, not
//! approved yet): what a load case puts on it, by the line's own rules
//! ([`ohl_loads::equipment`]), so both applications give the same loads.
//!
//! - Its **weight** in every case, with the case's factor on the structure's
//!   own weight; a case without a recipe (typed, `model`) too.
//! - The case's **wind on the structure** (`[[load_case.structure.wind]]`,
//!   and the pressures on every member) as a pressure: the drag factor is
//!   the piece's. A pressure that includes the members' shape is taken whole,
//!   the larger of its two, with the piece's drag on top (on the safe side
//!   for a drag factor of 1 or more, else said).
//! - The **ice** and **snow** the case has on every member; on members named
//!   only, on those only.

use ohl_loads::IceOn;
use ohl_loads::equipment::{self, OnEquipment};
use ohl_loads::pole::ShaftIce;
use ohl_structure_loads::{At, LoadCaseRecipe, Source};
use ohl_structures::StructureType;
use ohl_structures_fe::{Model, NodalLoad};

use crate::joint_envelope::{Solves, envelope_of};
use crate::run::{RunInput, ice_on_shaft, pressures_on_all};
use crate::{CaseResult, CaseToRun};

/// Said with an export of a structure with equipment.
pub(crate) const IN_THE_EXPORT: &str = "the equipment's weight, wind, ice and snow are loads \
     (\"equipment\") at its joints in every load case; this application also checks each case \
     without them, where they relieve a member: do the same in the other program";

/// With and without the equipment.
const BOTH: Solves = Solves {
    title: "equipment",
    what: "its equipment",
    with: "with its equipment",
    without: equipment::WITHOUT,
};

/// The results of a case `with` the equipment and without it (`bare`): each
/// member and each joint check's row the larger, the reactions of both kept
/// ([`crate::joint_envelope`]). What both say is said once.
pub(crate) fn larger(with: CaseResult, mut bare: CaseResult) -> CaseResult {
    bare.notes.retain(|n| !with.notes.contains(n));
    envelope_of(with, &bare, &BOTH).0
}

/// What `recipe` (none: a case without one, its weight only) puts on the
/// equipment of `t`, in case `case`, with what is said of it. `members`: the
/// ids of the structure's members (an ice on some of them only).
pub(crate) fn of_recipe(
    t: &StructureType,
    recipe: Option<&LoadCaseRecipe>,
    case: &CaseToRun,
    members: &[String],
) -> (OnEquipment, Vec<String>) {
    let mut on = OnEquipment::weight_alone(case.self_weight);
    let mut said = Vec::new();
    let Some(recipe) = recipe.filter(|_| !t.equipment.is_empty()) else {
        return (on, said);
    };
    for (p, d, _) in pressures_on_all(std::slice::from_ref(recipe), &recipe.name) {
        on.wind[0] += p * d[0];
        on.wind[1] += p * d[1];
    }
    let Some(own) = recipe.structure.as_ref() else {
        return (on, said);
    };
    // (A wind with another pressure above a height: its largest is taken.)
    on.by_height = on.wind == [0.0; 2] && own.wind.iter().all(|w| w.above.is_some());
    let mut shaped = false;
    for (k, w) in own.wind.iter().enumerate() {
        let whole = if w.includes_shape {
            w.largest_pressure()
        } else {
            w.pressure
        };
        match whole {
            Some(p) => {
                let to = w.from.towards();
                on.wind[0] += p * w.factor * to[0];
                on.wind[1] += p * w.factor * to[1];
                shaped |= w.includes_shape;
            }
            None => said.push(format!(
                "NOT ALL CHECKED: wind {}: the pressure of {} — the line gives none: not on the \
                 equipment, so the structure can carry more than computed",
                k + 1,
                w.pressure_of.as_deref().unwrap_or("—")
            )),
        }
    }
    // (A pressure with the members' shape in it is higher than the wind's by
    // their drag factor; a piece's own below 1 lowers it.)
    let low: Vec<String> = (t.equipment.iter().enumerate())
        .filter(|(_, e)| shaped && e.drag.is_some_and(|d| d < 1.0))
        .map(|(k, e)| e.name(k))
        .collect();
    if !low.is_empty() {
        said.push(format!(
            "equipment {}: the wind's pressure includes the members' shape and is taken whole, \
             times the piece's own drag factor below 1",
            low.join(", ")
        ));
    }
    for ice in &own.ice {
        let layer = match (ice.thickness, ice.density, ice.load) {
            (_, _, Some(w)) => ShaftIce::PerMetre(w),
            (Some(thickness), Some(density), None) => ShaftIce::Layer(IceOn { thickness, density }),
            _ => continue, // (Refused when the case is read.)
        };
        if ice_on_shaft(&ice.members, members).0 {
            on.ice.push((layer, ice.factor));
        }
    }
    for snow in &own.snow {
        if ice_on_shaft(&snow.members, members).0 {
            on.snow += snow.load * snow.factor;
        }
    }
    let named = |on: &ohl_structure_loads::Pick| !ice_on_shaft(on, members).0;
    if own.ice.iter().any(|i| named(&i.members)) || own.snow.iter().any(|s| named(&s.members)) {
        said.push(
            "an ice or a snow of the case is on the members named only, not on the equipment \
             (every member: the equipment too)"
                .into(),
        );
    }
    (on, said)
}

/// [`of_recipe`] of a run's case.
pub(crate) fn on_equipment(
    input: &RunInput,
    case: &CaseToRun,
    members: &[String],
) -> (OnEquipment, Vec<String>) {
    let recipe = input.recipes.iter().find(|r| r.name == case.name);
    let (on, mut said) = of_recipe(input.structure, recipe, case, members);
    said.extend(loads_beside(input, case));
    (on, said)
}

/// The equipment's loads at the joints of `model`, on `extension`, in case
/// `case`, and what is said of them.
pub(crate) fn on_model_of(
    t: &StructureType,
    recipe: Option<&LoadCaseRecipe>,
    case: &CaseToRun,
    model: &Model,
    extension: Option<&str>,
) -> (Vec<NodalLoad>, Vec<String>) {
    if t.equipment.is_empty() {
        return Default::default();
    }
    let members: Vec<String> = model.members.iter().map(|m| m.id.clone()).collect();
    let (on, mut said) = of_recipe(t, recipe, case, &members);
    let loads = equipment::on_joints(t, model, &on, &mut said);
    let dz = equipment::raised(t, extension);
    said.extend(equipment::said_on_members(t, &on, dz));
    (loads, said)
}

/// [`on_model_of`] of a run's case.
pub(crate) fn on_model(
    input: &RunInput,
    case: &CaseToRun,
    model: &Model,
) -> (Vec<NodalLoad>, Vec<String>) {
    let recipe = input.recipes.iter().find(|r| r.name == case.name);
    let (loads, mut said) = on_model_of(input.structure, recipe, case, model, input.extension);
    said.extend(loads_beside(input, case));
    (loads, said)
}

/// Loads typed at a joint that has a piece too, or at a point on it (the way
/// before 2026-12-27: `[[load]]`, or a point load of the case): both act,
/// which is said. Not of a load where a wire hangs: it is the wire's.
fn loads_beside(input: &RunInput, case: &CaseToRun) -> Option<String> {
    let t = input.structure;
    let of_wire = |point: &str| t.strings.iter().any(|s| s.top == point);
    let typed_at = |joint: &str| {
        input.table.case(&case.name).any(|r| {
            matches!(r.source, Source::Typed | Source::Point)
                && r.missing.is_none()
                && match r.at {
                    At::Joint => r.label == joint,
                    At::Point => t
                        .points
                        .iter()
                        .any(|p| p.label == r.label && p.joint == joint && !of_wire(&p.label)),
                    _ => false,
                }
        })
    };
    let mut names: Vec<String> = (t.equipment.iter().enumerate())
        .filter(|(_, e)| e.joint.as_deref().is_some_and(typed_at))
        .map(|(k, e)| format!("{} (joint {})", e.name(k), e.joint.as_deref().unwrap_or("")))
        .collect();
    names.dedup();
    (!names.is_empty()).then(|| {
        format!(
            "a load of this case stands at the joint of equipment {}: both act; take the typed \
             load out if it stood for the equipment, else it is counted twice (on the safe side \
             where it adds)",
            names.join(", ")
        )
    })
}

/// How many times a run of `t` solves each case for its equipment, at most:
/// a lattice twice, a pole in every way its loads can act.
pub fn times_solved(t: &StructureType) -> usize {
    match (t.equipment.is_empty(), t.pole.is_some()) {
        (true, _) => 1,
        (false, true) => equipment::most_ways(t).max(2),
        (false, false) => 2,
    }
}
