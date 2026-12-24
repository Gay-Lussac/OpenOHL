// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The profiles a foundation's stubs and cleats are cut from: those of a
//! structure's legs where they meet it, and those of the section library.

use ohl_foundation_model::foundation::FoundationType;
use ohl_foundation_model::inside::{Angle, Leg, Profile, Profiles};
use ohl_sections::SectionLibrary;
use ohl_structure_link::convex_parts;
use ohl_structure_link::foot_legs::{foot_legs, section_profile};
use ohl_structures::LegChoice;

fn of(
    p: &ohl_structure_link::Profile,
    area: f64,
    density: Option<f64>,
    yields_at: Option<f64>,
) -> Profile {
    let outlines: Vec<Vec<[f64; 2]>> = p.pieces().map(<[_]>::to_vec).collect();
    let convex = (outlines.iter())
        .flat_map(|o| {
            (convex_parts(o).into_iter())
                .map(|part| part.into_iter().map(|k| o[k]).collect())
                .collect::<Vec<_>>()
        })
        .collect();
    Profile {
        name: p.section_id.clone(),
        outlines,
        convex,
        angle: p.angle.map(|a| Angle {
            heel: a.heel,
            b: a.b,
            h: a.h,
            t: a.t,
        }),
        area: Some(area),
        density,
        yields_at,
    }
}

/// The profiles there are for the structure file `text` standing on `extension`
/// with `legs` chosen one by one: at each of its `feet` the leg's, and those of
/// `library`. A structure whose members have no cross-section yet has no legs
/// here.
pub fn profiles(
    text: &str,
    library: &SectionLibrary,
    extension: Option<&str>,
    legs: &LegChoice,
    feet: &[[f64; 3]],
) -> Profiles {
    let sections = (library.sections.iter())
        .map(|s| {
            let steel = library.material_of(s);
            let density = steel.map(|m| m.density);
            let yields_at = steel.and_then(|m| m.yield_strength);
            let area = s.elastic_properties().area;
            (
                s.id.clone(),
                of(&section_profile(s), area, density, yields_at),
            )
        })
        .collect();
    let legs = foot_legs(text, library, extension, legs, feet).unwrap_or_default();
    let yields_at = |id: &str| {
        let s = library.sections.iter().find(|s| s.id == id)?;
        library.material_of(s)?.yield_strength
    };
    let legs = (legs.into_iter())
        .map(|l| {
            l.map(|l| Leg {
                profile: (l.profile.as_ref())
                    .map(|p| of(p, l.area, Some(l.density), yields_at(&p.section_id))),
                axes: [l.axes[1], l.axes[2]],
                down: l.down,
            })
        })
        .collect();
    Profiles { legs, sections }
}

/// Where the steel of the stub and of each cleat of `f` yields by the section
/// library, Pa, by the name of the table it is of (`stub`, `stub.cleat.1`):
/// only where the foundation gives no value of its own and the library has one.
/// Of a stub that goes on from the legs the lowest of them, and none where one
/// of them is not known.
pub fn library_yields(f: &FoundationType, all: &Profiles) -> Vec<(String, f64)> {
    let Some(stub) = f.inside_parts().stub else {
        return Vec::new();
    };
    let of = |section: &str| all.sections.get(section)?.yields_at;
    let mut out = Vec::new();
    if stub.yield_strength.is_none() {
        let own = if stub.section.is_empty() {
            let legs = (all.legs.iter()).map(|l| l.as_ref()?.profile.as_ref()?.yields_at);
            (legs.collect::<Option<Vec<f64>>>())
                .and_then(|all| all.into_iter().min_by(f64::total_cmp))
        } else {
            of(&stub.section)
        };
        out.extend(own.map(|v| ("stub".to_owned(), v)));
    }
    for (k, c) in stub.cleats.iter().enumerate() {
        if c.yield_strength.is_none() {
            let name = format!("stub.cleat.{}", k + 1);
            out.extend(of(&c.section).map(|v| (name, v)));
        }
    }
    out
}
