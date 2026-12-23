// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The legs where they meet the foundation: each foot's leg with its profile
//! turned as the finite-element model turns it, and the way it comes down. What
//! a foundation needs to draw the leg's stub in its concrete.

use ohl_sections::{Section, SectionLibrary};
use ohl_structures::LegChoice;
use ohl_structures::bolts::BoltLibrary;
use ohl_structures_fe::Model;

use crate::export::{ExportSection, member_axes, outline_box};
use crate::joints::{Profile, profile};

/// A leg at its foot.
#[derive(Debug, Clone, PartialEq)]
pub struct FootLeg {
    /// The member.
    pub member: String,
    /// Its profile (none: its section has no shape in the library).
    pub profile: Option<Profile>,
    /// The directions of its axes: along it, its cross-section's y and z.
    pub axes: [[f64; 3]; 3],
    /// Its area, m².
    pub area: f64,
    /// Its steel's density, kg/m³.
    pub density: f64,
    /// Down along it, a unit vector.
    pub down: [f64; 3],
}

/// The profile of the library's section `s` as the joint details draw it, its
/// axes those of its own plane.
pub fn section_profile(s: &Section) -> Profile {
    let q = s.properties();
    let (size, centroid) = outline_box(s, &q);
    let of = ExportSection {
        id: s.id.clone(),
        name: s.id.clone(),
        material: 0,
        shape: Some(s.shape.clone()),
        area: q.area,
        iy: 0.0,
        iz: 0.0,
        it: 0.0,
        wpl: [None; 2],
        size,
        centroid,
    };
    profile([[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]], &of)
}

/// The leg at each of `feet` (m, in the structure's axes) of the structure file
/// `text` standing on `extension` with `legs` chosen one by one: of the members
/// that end there the steepest. None at a foot no member with a cross-section
/// comes down to; an error where the structure gives no model (below level 3).
pub fn foot_legs(
    text: &str,
    library: &SectionLibrary,
    extension: Option<&str>,
    legs: &LegChoice,
    feet: &[[f64; 3]],
) -> Result<Vec<Option<FootLeg>>, String> {
    let bolts = BoltLibrary::default();
    let model = Model::from_structure_type_placed(text, library, &bolts, extension, legs)?;
    let one = |foot: &[f64; 3]| {
        let at = |k: usize| {
            let p = model.nodes[k].point;
            (0..3).all(|i| (p[i] - foot[i]).abs() < 1e-6)
        };
        let mut found: Option<(f64, FootLeg)> = None;
        for m in &model.members {
            let (a, b) = (model.nodes[m.i].point, model.nodes[m.j].point);
            let up = match (at(m.i), at(m.j)) {
                (true, false) => [0, 1, 2].map(|i| b[i] - a[i]),
                (false, true) => [0, 1, 2].map(|i| a[i] - b[i]),
                _ => continue,
            };
            let long = up.iter().map(|v| v * v).sum::<f64>().sqrt();
            let steep = up[2] / long.max(1e-12);
            if steep <= found.as_ref().map_or(0.0, |f| f.0) {
                continue;
            }
            let s = &model.sections[m.section];
            found = Some((
                steep,
                FootLeg {
                    member: m.id.clone(),
                    // (A section of the structure's own values has no shape.)
                    profile: library.section(&s.id).map(section_profile),
                    axes: member_axes(a, b, m.reference, m.roll),
                    area: s.area,
                    density: s.density,
                    down: up.map(|v| -v / long),
                },
            ));
        }
        found.map(|f| f.1)
    };
    Ok(feet.iter().map(one).collect())
}
