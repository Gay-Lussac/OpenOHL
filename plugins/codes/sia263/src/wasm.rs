// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The plugin interface (WebAssembly only; the checks themselves are plain
//! Rust, tested natively): the boundary that asce10 and sia263 share
//! (`lattice-common/plugin/boundary.rs`, compiled here), what is SIA 263's own
//! in it (`code`), the bolts' distances and SIA 261's
//! wind and snow values (`structure-load-values`).

wit_bindgen::generate!({
    path: "../../../crates/ohl-plugins/wit",
    world: "ohl:plugin/structure-code-loads-whole-plugin",
    generate_all,
});

use exports::ohl::plugin::bolt_distances::{DistanceInput, Distances};
use exports::ohl::plugin::structure_load_values as lv;

use crate::model::Grade;
use crate::{sia261, sia263};

#[path = "../../lattice-common/plugin/boundary.rs"]
mod boundary;

/// What is the code's own in the shared boundary.
mod code {
    use super::exports::ohl::plugin::pole_check as pc;
    use crate::lengths::{Lengths, Worked};
    use crate::model::Member;
    use crate::{params, sia263, sia265};
    use std::collections::HashMap;

    pub use crate::shared::Capacity;
    pub use crate::sia263::NAME;

    /// The slenderness of a capacity in words.
    pub const SLENDERNESS: &str = "λ_K, the largest of the member's axes";

    /// The lengths taken where no bracing is found.
    pub const LENGTHS_ASSUMED: &str = "buckling lengths L";

    /// The parameter file of a call read, for the checks that follow in it.
    pub fn parameters(text: &str) -> Result<(), String> {
        params::set(params::parse(text)?);
        Ok(())
    }

    /// The parameter file of `joint-check-groups-tension` and
    /// `joint-check-groups-prying`: read, **its factors not taken** — those
    /// two exports check with the standard's γ_M1 and γ_M2, as they did
    /// before (seen 2026-12-25, left for a decision). OpenOHL asks for
    /// `joint-check-groups-packing`, which takes them.
    pub fn parameters_of_pulled_groups(text: &str) -> Result<(), String> {
        params::parse(text).map(drop)
    }

    /// A parameter file's template.
    pub fn parameters_template() -> Option<String> {
        Some(params::TEMPLATE.to_owned())
    }

    /// The note of a run's results, with the parameters of the call.
    pub fn method_note() -> String {
        format!(
            "{} (Construction en acier; {})",
            sia263::TITLE,
            params::words(&params::now())
        )
    }

    /// A member's capacities, its crossing partner in tension or not.
    pub fn capacity(m: &Member, partner: Option<bool>, worked: Option<&Worked>) -> Capacity {
        sia263::capacity_worked(m, partner, worked).0
    }

    /// The buckling lengths a member is checked with under a case's strength
    /// factor (what holds it is judged by its resistance).
    pub fn lengths(
        l: &Lengths,
        m: &Member,
        axial: Option<&HashMap<String, f64>>,
        strength: f64,
    ) -> Option<Worked> {
        l.worked(m, axial, strength)
    }

    /// The lengths from the bracing, also where they are the member's own.
    pub fn all_lengths(l: &Lengths, m: &Member) -> Option<Worked> {
        l.all(m, None, 1.0)
    }

    /// The lengths in words: an angle's (single, or crossed angles) about its u
    /// and v (5.4.1.6).
    pub fn lengths_in_words(x: &Worked, m: &Member) -> String {
        use ohl_sections::Shape;
        let angle = matches!(
            m.section.profile.as_ref().map(|p| &p.shape),
            Some(Shape::EqualAngle { .. } | Shape::UnequalAngle { .. } | Shape::CrossAngle { .. })
        );
        x.words(angle)
    }

    /// The method's description.
    pub const DESCRIPTION: &str = "SIA 263:2013 (Construction en acier): design values with γ_M1, γ_M2 \
                           (4.1.3); buckling curves, section classes, angles bolted by one leg \
                           with their eccentricity, tension by the net section and the \
                           connection, bolts by Table 16 — bundled with OpenOHL";

    /// What a structure sent without the sections' and forces' details gets.
    pub const NEEDS_FULL: &str = "the SIA 263 check needs the structure as `member-check-full` sends it (the \
             sections' and forces' details); this OpenOHL does not send it — no result, never \
             another check in its place";

    /// The methods of its pole checks.
    pub fn pole_methods() -> Vec<pc::PoleMethod> {
        vec![
            pc::PoleMethod {
                name: sia263::NAME.into(),
                title: sia263::TITLE.into(),
                steel: true,
                wood: false,
                strength_classes: Vec::new(),
                moisture_classes: Vec::new(),
            },
            pc::PoleMethod {
                name: sia265::NAME.into(),
                title: sia265::TITLE.into(),
                steel: false,
                wood: true,
                strength_classes: sia265::classes()
                    .iter()
                    .map(|c| pc::StrengthClass {
                        name: c.name.into(),
                        description: c.words(),
                        elasticity: Some(c.e005 * 1e6),
                    })
                    .collect(),
                moisture_classes: sia265::MOISTURE_CLASSES.to_vec(),
            },
        ]
    }
}

struct Plugin;

impl Guest for Plugin {
    fn describe() -> PluginInfo {
        PluginInfo {
            name: "sia263".into(),
            version: env!("CARGO_PKG_VERSION").into(),
            description: "SIA 263:2013 for structures: members, joints, bolt distances, steel \
                          pole shafts; SIA 265:2012 for solid wood poles"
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
        // SIA 263 Table 17: minimums by bolt size, the same for any force
        // and edge (none for a size the table does not list).
        Ok(
            sia263::bolt_minimums(input.diameter).map(|[end, spacing, edge]| Distances {
                end,
                spacing,
                edge,
                hole: sia263::standard_hole(input.diameter),
                clauses: ["Table 17, e_1", "Table 17, p_1", "Table 17, e_2"]
                    .map(str::to_owned)
                    .to_vec(),
                notes: Vec::new(),
            }),
        )
    }
}

impl exports::ohl::plugin::bolt_distances_full::Guest for Plugin {
    fn minimum_distances_full(
        method: String,
        input: exports::ohl::plugin::bolt_distances_full::DistanceInput,
    ) -> Result<Option<exports::ohl::plugin::bolt_distances_full::Distances>, String> {
        boundary::ours(&method)?;
        // γ_M2 from the structure's parameter file, as the joints take it.
        code::parameters(&input.parameters)?;
        // The analysis' force per bolt, else the bolt's own design shear
        // resistance by Table 16 (third round, 2026-11-18; before, ASCE
        // 10-97's from the core). Table 17's minimums take no force.
        let own = input.bolts.as_ref().and_then(|b| {
            sia263::bolt_shear(
                input.diameter,
                b.shear_planes,
                b.shear_capacity,
                b.shear_capacity_shank,
                b.threads_in_shear,
                b.ultimate,
                Grade::parse(&b.grade),
            )
        });
        let bolt_force = input.analysis_force.or(own.as_ref().map(|o| o.0));
        Ok(
            sia263::bolt_minimums(input.diameter).map(|[end, spacing, edge]| {
                exports::ohl::plugin::bolt_distances_full::Distances {
                    end,
                    spacing,
                    edge,
                    hole: sia263::standard_hole(input.diameter),
                    clauses: ["Table 17, e_1", "Table 17, p_1", "Table 17, e_2"]
                        .map(str::to_owned)
                        .to_vec(),
                    notes: vec!["Table 17's minimums do not depend on the force".to_owned()],
                    bolt_force,
                    force_basis: match (&input.analysis_force, own) {
                        (None, Some((_, words))) => words,
                        _ => String::new(),
                    },
                }
            }),
        )
    }
}

/// An inclination factor of SIA 261 as OpenOHL takes it.
fn inclination(i: &sia261::Inclination) -> lv::Inclination {
    lv::Inclination {
        angles: sia261::BETA.to_vec(),
        rows: i.rows.iter().map(|r| r.to_vec()).collect(),
        table: sia261::TAB74.0.into(),
        page: sia261::TAB74.1.into(),
        profiles: i.profiles.into(),
        name: i.name.into(),
    }
}

/// A coefficient of the snow load as OpenOHL takes it.
fn snow_coefficient((value, clause, condition): sia261::SnowCoefficient) -> lv::SnowCoefficient {
    lv::SnowCoefficient {
        value,
        clause: clause.into(),
        condition: condition.into(),
    }
}

impl lv::Guest for Plugin {
    fn wind() -> Option<lv::WindValues> {
        let shaft = |(coefficient, source): (f64, &str)| lv::ShaftCoefficient {
            coefficient,
            source: source.into(),
        };
        Some(lv::WindValues {
            standard: sia261::TITLE.into(),
            coefficients: sia261::COEFFICIENTS
                .iter()
                .map(|c| lv::ForceCoefficient {
                    shape: c.shape.into(),
                    back_legs_up_to: c.back_legs_up_to,
                    coefficient: c.coefficient,
                    reference: match c.reference {
                        sia261::Reference::LargerExtent => lv::ReferenceWidth::LargerExtent,
                        sia261::Reference::Diameter => lv::ReferenceWidth::Diameter,
                        sia261::Reference::AcrossCorners => lv::ReferenceWidth::AcrossCorners,
                    },
                    source: c.source.into(),
                })
                .collect(),
            plate: sia261::PLATE,
            sharp_edged: inclination(&sia261::SHARP_EDGED),
            round: inclination(&sia261::ROUND_BARS),
            round_shaft: shaft(sia261::ROUND_SHAFT),
            polygonal_shaft: shaft(sia261::POLYGONAL_SHAFT),
        })
    }

    fn snow() -> Option<lv::SnowValues> {
        let g = sia261::GROUND_SNOW;
        Some(lv::SnowValues {
            standard: sia261::TITLE.into(),
            ground: lv::GroundSnow {
                base: g.base,
                altitude: g.altitude,
                least: g.least,
                source: g.source.into(),
                up_to: Some(lv::AltitudeLimit {
                    altitude: g.up_to.0,
                    clause: g.up_to.1.into(),
                    above: g.up_to.2.into(),
                }),
            },
            shape: snow_coefficient(sia261::SHAPE),
            exposure: snow_coefficient(sia261::EXPOSURE),
            thermal: snow_coefficient(sia261::THERMAL),
        })
    }
}

export!(Plugin);
