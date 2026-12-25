// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The plugin interface (WebAssembly only; the checks themselves are plain
//! Rust, tested natively): the boundary that asce10 and sia263 share
//! (`lattice-common/plugin/boundary.rs`, compiled here), what is ASCE 10-97's own
//! in it (`code`) and the bolts' distances.

wit_bindgen::generate!({
    path: "../../../crates/ohl-plugins/wit",
    world: "ohl:plugin/structure-code-pole-whole-plugin",
    generate_all,
});

use exports::ohl::plugin::bolt_distances::{DistanceInput, Distances};

use crate::asce10;

#[path = "../../lattice-common/plugin/boundary.rs"]
mod boundary;

/// What is the code's own in the shared boundary.
mod code {
    use super::exports::ohl::plugin::pole_check as pc;
    use crate::lengths::{Lengths, Worked};
    use crate::model::Member;
    use crate::{asce10, asce48, params};
    use std::collections::HashMap;

    pub use crate::asce10::{Capacity, NAME};

    /// The slenderness of a capacity in words.
    pub const SLENDERNESS: &str = "KL/r, the effective slenderness";

    /// The lengths taken where no bracing is found.
    pub const LENGTHS_ASSUMED: &str = "length ratios 1";

    /// The parameter file of a call read: ASCE 10-97 has no factors to set (a
    /// file with values is refused).
    pub fn parameters(text: &str) -> Result<(), String> {
        params::parse(text)
    }

    /// The parameter file of a bolt group in tension: the same.
    pub fn parameters_of_pulled_groups(text: &str) -> Result<(), String> {
        parameters(text)
    }

    /// A parameter file's template: none.
    pub fn parameters_template() -> Option<String> {
        None
    }

    /// The note of a run's results.
    pub fn method_note() -> String {
        asce10::TITLE.to_owned()
    }

    /// A member's capacities, its crossing partner in tension or not.
    pub fn capacity(m: &Member, partner: Option<bool>, worked: Option<&Worked>) -> Capacity {
        asce10::capacity_worked(m, partner, worked)
    }

    /// The buckling lengths a member is checked with (ASCE 10-97's do not
    /// read the case's strength factor).
    pub fn lengths(
        l: &Lengths,
        m: &Member,
        axial: Option<&HashMap<String, f64>>,
        _strength: f64,
    ) -> Option<Worked> {
        l.worked(m, axial)
    }

    /// The lengths from the bracing, also where they are the member's own.
    pub fn all_lengths(l: &Lengths, m: &Member) -> Option<Worked> {
        l.all(m, None)
    }

    /// The lengths in words.
    pub fn lengths_in_words(x: &Worked, _m: &Member) -> String {
        x.words()
    }

    /// The method's description.
    pub const DESCRIPTION: &str = "ASCE 10-97 (Design of Latticed Steel Transmission Structures): \
                           compression by the effective slenderness, local buckling and the \
                           column curve, tension by the net section, block shear and the \
                           connection, bolts by 4.3 and 4.4 — OpenOHL's default, bundled with it";

    /// What a structure sent without the sections' and forces' details gets.
    pub const NEEDS_FULL: &str = "the ASCE 10-97 check needs the structure as `member-check-full` sends it (the \
             sections' and forces' details); this OpenOHL does not send it — no result, never \
             another check in its place";

    /// The methods of its pole checks.
    pub fn pole_methods() -> Vec<pc::PoleMethod> {
        vec![pc::PoleMethod {
            name: asce48::NAME.into(),
            title: asce48::TITLE.into(),
            steel: true,
            wood: false,
            strength_classes: Vec::new(),
            moisture_classes: Vec::new(),
        }]
    }
}

struct Plugin;

impl Guest for Plugin {
    fn describe() -> PluginInfo {
        PluginInfo {
            name: "asce10".into(),
            version: env!("CARGO_PKG_VERSION").into(),
            description: "ASCE 10-97 for structures: members, joints, bolt distances; ASCE/SEI \
                          48-19 for steel pole shafts"
                .into(),
        }
    }
}

impl exports::ohl::plugin::bolt_distances::Guest for Plugin {
    fn minimum_distances(
        method: String,
        input: DistanceInput,
    ) -> Result<Option<Distances>, String> {
        boundary::ours(&method)?;
        // ASCE 10-97 4.5 with the bolt's force (none: the force terms left
        // out), the edge sheared or rolled, a redundant member's own rule.
        let [end, spacing, edge] = asce10::bolt_minimums(
            input.diameter,
            input.thickness,
            input.ultimate.unwrap_or(0.0),
            input.bolt_force,
            input.redundant,
            input.sheared_edge,
        );
        Ok(Some(Distances {
            end,
            spacing,
            edge,
            hole: Some(input.diameter + asce10::STANDARD_HOLE),
            clauses: [
                if input.redundant {
                    "4.5.1, redundant"
                } else {
                    "4.5.1"
                },
                "4.5.2",
                if input.sheared_edge {
                    "4.5.3, Eq. 4.5-7"
                } else {
                    "4.5.3, Eq. 4.5-6"
                },
            ]
            .map(str::to_owned)
            .to_vec(),
            notes: Vec::new(),
        }))
    }
}

impl exports::ohl::plugin::bolt_distances_full::Guest for Plugin {
    fn minimum_distances_full(
        method: String,
        input: exports::ohl::plugin::bolt_distances_full::DistanceInput,
    ) -> Result<Option<exports::ohl::plugin::bolt_distances_full::Distances>, String> {
        boundary::ours(&method)?;
        code::parameters(&input.parameters)?;
        // The analysis' force per bolt, else the most one bolt can pass
        // into the part: the smaller of its own design shear capacity
        // (4.3.2; third round, 2026-11-18: worked out here, as the core did
        // before for every code) and its bearing cap in the part, 1.5 f_u
        // d t (4.4, f_u the lower of the part's and the bolt's; O44 L16's
        // question 4, the decision of 2026-11-24).
        let shear = input.bolts.as_ref().and_then(|b| {
            asce10::bolt_shear(
                input.diameter,
                b.shear_planes,
                b.shear_capacity,
                b.shear_capacity_shank,
                b.threads_in_shear,
                b.ultimate,
            )
        });
        let bearing = asce10::bearing_cap(
            input.diameter,
            input.thickness,
            input.ultimate,
            input.bolts.as_ref().and_then(|b| b.ultimate),
        );
        let (own, basis) = asce10::force_without_analysis(shear, bearing);
        let bolt_force = input.analysis_force.or(own);
        let d = <Plugin as exports::ohl::plugin::bolt_distances::Guest>::minimum_distances(
            method,
            DistanceInput {
                diameter: input.diameter,
                thickness: input.thickness,
                ultimate: input.ultimate,
                bolt_force,
                sheared_edge: input.sheared_edge,
                redundant: input.redundant,
            },
        )?;
        Ok(
            d.map(|d| exports::ohl::plugin::bolt_distances_full::Distances {
                end: d.end,
                spacing: d.spacing,
                edge: d.edge,
                hole: d.hole,
                clauses: d.clauses,
                notes: d.notes,
                bolt_force,
                force_basis: if input.analysis_force.is_none() {
                    basis.to_owned()
                } else {
                    String::new()
                },
            }),
        )
    }
}

export!(Plugin);
