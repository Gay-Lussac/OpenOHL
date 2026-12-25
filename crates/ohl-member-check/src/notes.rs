// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! What a run says of its model as a whole, once, whatever the load case.

use ohl_structures_fe::Model;

/// Said when the members' self-weight is switched off (2026-12-25; before,
/// nothing said so, and a tower's notes named the factor it would have
/// had); none: it is on.
pub fn no_self_weight_note(model: &Model) -> Option<String> {
    (!model.analysis.self_weight && !model.members.is_empty()).then(|| {
        "NOT ON THE SAFE SIDE: the members' self-weight is off ([analysis] self_weight = false): \
         no load case has it, whatever factor it gives, so what the weight loads (legs, feet, \
         members it bends) gets too little; switch it on"
            .to_owned()
    })
}

/// Said when single angles are modelled as frames and the solve follows
/// their bending into the second order (2026-12-25): the frame bends about
/// the axes along the angle's legs, its product of inertia left out, so
/// about its weak axis it is too stiff by as much as the least second
/// moment along a leg is above the profile's least. None: none is, or the
/// solve is first order (`nonlinear = false`).
pub fn angle_frames_note(model: &Model) -> Option<String> {
    const NAMED: usize = 10;
    if !model.analysis.nonlinear {
        return None;
    }
    let mut ids: Vec<&str> = Vec::new();
    let mut ratio = 1.0_f64;
    for m in model.members.iter().filter(|m| m.is_frame()) {
        let s = &model.sections[m.section];
        if ohl_structures_fe::check::is_single_angle(s) && s.i_min > 0.0 {
            ids.push(&m.id);
            ratio = ratio.max(s.iy.min(s.iz) / s.i_min);
        }
    }
    (!ids.is_empty()).then(|| {
        format!(
            "NOT ON THE SAFE SIDE: {} single angle(s) modelled as frames bend in the solve about \
             axes along their legs, not about their weak axis, there up to {ratio:.1} times too \
             stiff: where they run through a joint nothing holds sideways, the P-Delta forces and \
             displacements can be too low and their buckling is found too late (the member check \
             does take the weak axis); hold such joints by members, or take a section that is not \
             an angle there: {}{}",
            ids.len(),
            ids[..ids.len().min(NAMED)].join(", "),
            if ids.len() > NAMED { ", …" } else { "" }
        )
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Two pieces of 1 m in line, `kind`, of an equal angle; `analysis`.
    fn strut(kind: &str, analysis: &str) -> Model {
        let library = ohl_sections::SectionLibrary::parse(
            "format = \"ohl-sections\"\nversion = 1\ndefault_material = \"steel\"\n\
             [[material]]\nid = \"steel\"\nelasticity = \"210 GPa\"\nyield = \"355 MPa\"\n\
             [[section]]\nid = \"a\"\nshape = \"equal_angle\"\n\
             h = \"60 mm\"\nt = \"8 mm\"\nr = \"0 mm\"\n",
        )
        .unwrap();
        let text = format!(
            "[analysis]\n{analysis}\n\
             [[node]]\nid = \"A\"\npoint = [0, 0, 0]\nsupport = \"fixed\"\n\
             [[node]]\nid = \"M\"\npoint = [0, 0, 1]\n\
             [[node]]\nid = \"B\"\npoint = [0, 0, 2]\nsupport = \"fixed\"\n\
             [[member]]\nid = \"1\"\nnodes = [\"A\", \"M\"]\nsection = \"a\"\nkind = \"{kind}\"\n\
             [[member]]\nid = \"2\"\nnodes = [\"M\", \"B\"]\nsection = \"a\"\nkind = \"{kind}\"\n"
        );
        Model::parse_with(&text, &library).unwrap()
    }

    /// Said with how many and by how much, for frames in the second order
    /// alone. By hand, 60 × 60 × 8 without its fillet: 29.7 cm⁴ along a
    /// leg, 12.3 cm⁴ the least, 2.4 times.
    #[test]
    fn angles_as_frames_are_said() {
        let said = angle_frames_note(&strut("frame", "nonlinear = true")).unwrap();
        assert!(said.contains("2 single angle(s)"), "{said}");
        assert!(said.contains("up to 2.4 times"), "{said}");
        assert!(said.ends_with(": 1, 2"), "{said}");
        assert_eq!(
            angle_frames_note(&strut("frame", "nonlinear = false")),
            None
        );
        assert_eq!(angle_frames_note(&strut("truss", "nonlinear = true")), None);
    }

    /// Off: said. On, the default: not.
    #[test]
    fn a_self_weight_switched_off_is_said() {
        assert!(no_self_weight_note(&strut("truss", "self_weight = false")).is_some());
        assert_eq!(no_self_weight_note(&strut("truss", "")), None);
    }
}
