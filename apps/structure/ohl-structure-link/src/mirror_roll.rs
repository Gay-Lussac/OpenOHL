// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! **A member's turn at its mirror image** (2026-12-21): a member copied to
//! the other side of a tower is its mirror image only when its
//! cross-section is too. A roll is an angle about the member's own axes,
//! and an `orientation` names directions of the structure: copied as they
//! are, an angle's legs point on the image where the source's pointed, not
//! where the mirror puts them. Here the turn is worked out again: the one
//! that lands the section's outline on the mapped outline ([`turn_onto`]).
//!
//! An angle with unequal legs is not its own mirror image: no turn of the
//! image lands its outline. Its two joints are then given the other way
//! round, which does (the member the same, its axes the other hand).
//!
//! [`make_symmetric`] is the Body menu's *Make symmetric* with it; whatever
//! places a copy turned or mirrored takes [`mapped_turn`].

use ohl_sections::SectionLibrary;
use ohl_structure_edit::symmetry::{self, Image, Made};
use ohl_structures::StructureType;
use ohl_structures::structures::TypeMember;
use toml_edit::DocumentMut;

use crate::export::member_axes;
use crate::layout_run::LayoutRecord;
use ohl_core::geometry::vec3::{add, cross, dot, norm, scale, sub};

/// An outline lands on another when each of its corners is within this of
/// one there, m (the tool's tolerance, as for joints of one kind).
pub const LANDS: f64 = crate::joint_kinds::LEN_TOL;

/// A turn worked out: about the member's axis, from its axes without any
/// (`reference` and `orientation` none).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Turn {
    /// The roll, radians.
    pub roll: f64,
    /// The member runs the other way round: its two joints swapped.
    pub reversed: bool,
    /// The farthest a corner of the outline lies from where it should, m.
    pub off: f64,
}

/// The outline of section `id` in its plane (y, z), about its centroid, m:
/// the library's shape; a section of values only (the file's own
/// `[[section]]`) as the rectangle of its two second moments. None: no such
/// section.
pub fn section_outline(
    t: &StructureType,
    library: &SectionLibrary,
    id: &str,
) -> Option<Vec<[f64; 2]>> {
    if let Some(s) = library.section(id) {
        return Some(ohl_structures_fe::drawn::outline(&s.shape));
    }
    let own = t
        .sections
        .iter()
        .find(|s| s.get("id").and_then(toml::Value::as_str) == Some(id))?;
    let moment = |k: &str| {
        own.get(k)
            .cloned()
            .and_then(|v| v.try_into::<ohl_core::units::SecondMoment>().ok())
            .map_or(0.0, |v| v.si())
    };
    // (Only which of the two is the larger counts: the size is of no
    // meaning, about a decimetre.)
    let (iy, iz) = (moment("iy").max(1e-12), moment("iz").max(1e-12));
    let k = (iy / iz).sqrt().sqrt();
    let (y, z) = (0.05 / k, 0.05 * k);
    Some(vec![[-y, -z], [y, -z], [y, z], [-y, z]])
}

/// The axes (x, y, z) member `m` of `t` has from its fields, between `a`
/// and `b`, its section's outline `outline` (its two legs alike or not
/// says how an `orientation` is read). None: an `orientation` that is
/// none for this member.
fn axes_of(
    m: &TypeMember,
    a: [f64; 3],
    b: [f64; 3],
    outline: &[[f64; 2]],
) -> Option<[[f64; 3]; 3]> {
    let reference = match m.orientation.as_deref().and_then(toml::Value::as_str) {
        Some(o) => {
            let d = sub(b, a);
            let alike = off(outline, &|p| [p[1], p[0]], outline) <= LANDS;
            Some(
                ohl_structures_fe::model::orientation_reference(o, scale(d, 1.0 / norm(d)), alike)
                    .ok()?,
            )
        }
        None => reference_of(m),
    };
    Some(member_axes(
        a,
        b,
        reference,
        ohl_structure_edit::edits::member_roll(m),
    ))
}

/// The `reference` a member's file gives.
fn reference_of(m: &TypeMember) -> Option<[f64; 3]> {
    m.reference
        .as_deref()
        .cloned()
        .and_then(|v| v.try_into::<[f64; 3]>().ok())
}

/// The farthest a point of `from`, moved by `map`, lies from the nearest of
/// `onto`.
fn off(from: &[[f64; 2]], map: &dyn Fn([f64; 2]) -> [f64; 2], onto: &[[f64; 2]]) -> f64 {
    from.iter()
        .map(|p| {
            let q = map(*p);
            onto.iter()
                .map(|r| (q[0] - r[0]).hypot(q[1] - r[1]))
                .fold(f64::INFINITY, f64::min)
        })
        .fold(0.0, f64::max)
}

/// The turn of a member from `ends[0]` to `ends[1]` that lands its
/// `outline` (y, z) on the same outline carried by the axes `want` (where
/// the source's y and z are mapped to), within `tol`: the nearest to
/// `like` (radians) of those that fit equally well; its joints swapped only
/// where no turn fits as they are. None: neither fits.
pub fn turn_onto(
    outline: &[[f64; 2]],
    want: [[f64; 3]; 2],
    ends: [[f64; 3]; 2],
    like: f64,
    tol: f64,
) -> Option<Turn> {
    let far = outline
        .iter()
        .copied()
        .max_by(|p, q| p[0].hypot(p[1]).total_cmp(&q[0].hypot(q[1])))?;
    [false, true].into_iter().find_map(|reversed| {
        let (a, b) = if reversed {
            (ends[1], ends[0])
        } else {
            (ends[0], ends[1])
        };
        let axes = member_axes(a, b, None, 0.0);
        let there: Vec<[f64; 2]> = outline
            .iter()
            .map(|p| {
                let q = add(scale(want[0], p[0]), scale(want[1], p[1]));
                [dot(q, axes[1]), dot(q, axes[2])]
            })
            .collect();
        // Every turn that carries the outline's farthest corner onto one
        // there as far out, and the one asked for.
        let from = far[1].atan2(far[0]);
        let mut tries = vec![like];
        tries.extend(
            there
                .iter()
                .filter(|q| (q[0].hypot(q[1]) - far[0].hypot(far[1])).abs() <= tol)
                .map(|q| q[1].atan2(q[0]) - from),
        );
        let turned = |r: f64| {
            let (s, c) = r.sin_cos();
            move |p: [f64; 2]| [c * p[0] - s * p[1], s * p[0] + c * p[1]]
        };
        let away = |r: f64| {
            let d = (r - like).rem_euclid(std::f64::consts::TAU);
            d.min(std::f64::consts::TAU - d)
        };
        tries
            .into_iter()
            .map(|roll| Turn {
                roll,
                reversed,
                off: off(outline, &turned(roll), &there),
            })
            .filter(|t| t.off <= tol)
            .min_by(|p, q| {
                // (Equally well: to a micrometre.)
                let step = |t: &Turn| (t.off * 1e6).round();
                step(p)
                    .total_cmp(&step(q))
                    .then(away(p.roll).total_cmp(&away(q.roll)))
            })
    })
}

/// How member `m` of `t` is turned where `map` (a mirror or a turn keeping
/// the vertical, applied to directions) puts it, from joint position
/// `ends[0]` to `ends[1]` (its own joints' images): the fields its image
/// takes.
pub fn mapped_turn(
    t: &StructureType,
    library: &SectionLibrary,
    m: &TypeMember,
    map: &dyn Fn([f64; 3]) -> [f64; 3],
    ends: [[f64; 3]; 2],
) -> Image {
    let given = m.orientation.is_some() || m.reference.is_some() || m.roll.is_some();
    if !given {
        return Image::Untold;
    }
    let at = |id: &str| {
        t.nodes
            .iter()
            .find(|n| n.id == id)
            .map(|n| n.point.map(|v| v.si()))
    };
    let (Some(a), Some(b)) = (at(&m.nodes[0]), at(&m.nodes[1])) else {
        return Image::Unknown;
    };
    if norm(sub(b, a)) < 1e-9 || norm(sub(ends[1], ends[0])) < 1e-9 {
        return Image::Unknown;
    }
    let Some(outline) = m
        .section
        .as_deref()
        .and_then(|s| section_outline(t, library, s))
    else {
        return Image::Unknown;
    };
    let Some(axes) = axes_of(m, a, b, &outline) else {
        return Image::Unknown;
    };
    let want = [map(axes[1]), map(axes[2])];
    // The words of its orientation kept where they can be: the same two
    // directions mapped, the legs landing where the map puts them.
    if let Some(o) = m.orientation.as_deref().and_then(toml::Value::as_str)
        && let Some(o) = mapped_words(o, map)
    {
        let x = scale(sub(ends[1], ends[0]), 1.0 / norm(sub(ends[1], ends[0])));
        let alike = off(&outline, &|p| [p[1], p[0]], &outline) <= LANDS;
        if let Ok(r) = ohl_structures_fe::model::orientation_reference(&o, x, alike) {
            for roll in [
                ohl_structure_edit::edits::member_roll(m),
                -ohl_structure_edit::edits::member_roll(m),
            ] {
                let here = member_axes(ends[0], ends[1], Some(r), roll);
                if lands(&outline, want, here) {
                    return Image::Turned {
                        orientation: Some(o),
                        roll,
                        reversed: false,
                    };
                }
            }
        }
    }
    match turn_onto(
        &outline,
        want,
        ends,
        ohl_structure_edit::edits::member_roll(m),
        LANDS,
    ) {
        Some(x) => Image::Turned {
            orientation: None,
            roll: x.roll,
            reversed: x.reversed,
        },
        None => Image::Unknown,
    }
}

/// Whether `outline` in the axes `here` lies on itself in the axes `want`
/// (y, z), within [`LANDS`].
fn lands(outline: &[[f64; 2]], want: [[f64; 3]; 2], here: [[f64; 3]; 3]) -> bool {
    let there: Vec<[f64; 2]> = outline
        .iter()
        .map(|p| {
            let q = add(scale(want[0], p[0]), scale(want[1], p[1]));
            [dot(q, here[1]), dot(q, here[2])]
        })
        .collect();
    let x = cross(want[0], want[1]);
    // (The same line: else its section stands across another.)
    dot(x, here[0]).abs() > 1.0 - 1e-6 && off(outline, &|p| p, &there) <= LANDS
}

/// An orientation's two directions (`x+y-`) mapped, as words again. None:
/// not two directions of the axes.
fn mapped_words(o: &str, map: &dyn Fn([f64; 3]) -> [f64; 3]) -> Option<String> {
    let c: Vec<char> = o.trim().chars().collect();
    if c.len() != 4 {
        return None;
    }
    let mut out = String::new();
    for k in [0, 2] {
        let axis = ['x', 'y', 'z']
            .iter()
            .position(|a| *a == c[k].to_ascii_lowercase())?;
        let mut v = [0.0; 3];
        v[axis] = if c[k + 1] == '+' { 1.0 } else { -1.0 };
        let v = map(v);
        let to = (0..3).find(|i| v[*i].abs() > 0.999)?;
        out.push(['x', 'y', 'z'][to]);
        out.push(if v[to] > 0.0 { '+' } else { '-' });
    }
    Some(out)
}

/// **Make symmetric** ([`symmetry::make_symmetric`]) with every member's
/// image turned as the mirror puts it ([`mapped_turn`]). A turn that is
/// automatic (Orient angles, the joint layout) is automatic on the image
/// too, so that a later run treats the two sides alike.
pub fn make_symmetric(doc: &mut DocumentMut, t: &StructureType, library: &SectionLibrary) -> Made {
    let made = symmetry::make_symmetric(doc, t, &|m, signs, ends| {
        mapped_turn(
            t,
            library,
            m,
            &|v| [v[0] * signs[0], v[1] * signs[1], v[2] * signs[2]],
            ends,
        )
    });
    let before = LayoutRecord::of(t);
    let mut rec = before.clone();
    for (of, image) in &made.members {
        if let Some((_, kind)) = before.oriented.get(of) {
            rec.oriented.insert(image.clone(), (String::new(), *kind));
        }
        if before.rolled.contains_key(of) {
            rec.rolled.insert(image.clone(), String::new());
        }
    }
    if rec != before {
        rec.write(doc);
    }
    made
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::joints_tests::library;
    use ohl_structures::LibraryItem;

    fn parse(text: &str) -> StructureType {
        StructureType::parse(std::path::Path::new("s.ohls"), text).unwrap()
    }

    /// Half an invented tower: a leg, a face diagonal and a level member,
    /// each with the fields `turn` gives it, mirrored in x.
    fn half(section: &str, turn: &str) -> String {
        let mut s = String::from("id = \"H\"\nname = \"h\"\nkind = \"lattice\"\nversion = 3\n");
        for (id, p) in [
            ("A", [2.0, 1.5, 0.0]),
            ("B", [1.7, 1.2, 4.0]),
            ("C", [1.7, -1.2, 4.0]),
        ] {
            s.push_str(&format!(
                "\n[[node]]\nid = \"{id}\"\npoint = [\"{} m\", \"{} m\", \"{} m\"]\n",
                p[0], p[1], p[2]
            ));
        }
        for (id, a, b) in [("L", "A", "B"), ("D", "A", "C"), ("H", "B", "C")] {
            s.push_str(&format!(
                "\n[[member]]\nid = \"{id}\"\nnodes = [\"{a}\", \"{b}\"]\nsection = \"{section}\"\n\
                 kind = \"frame\"\n{turn}\n"
            ));
        }
        s.push_str("\n[[symmetry]]\nmirror = \"x\"\n");
        s
    }

    /// The corners of member `m`'s cross-section where it starts, in the
    /// structure's axes.
    fn corners(t: &StructureType, lib: &SectionLibrary, m: &TypeMember) -> Vec<[f64; 3]> {
        let at = |id: &str| {
            let n = t.nodes.iter().find(|n| n.id == id).unwrap();
            n.point.map(|v| v.si())
        };
        let o = section_outline(t, lib, m.section.as_deref().unwrap()).unwrap();
        let x = axes_of(m, at(&m.nodes[0]), at(&m.nodes[1]), &o).unwrap();
        o.iter()
            .map(|p| add(scale(x[1], p[0]), scale(x[2], p[1])))
            .collect()
    }

    /// Every member's image has its cross-section where the mirror puts it
    /// (within 1 mm), whatever gave the turn; before, the fields were
    /// copied as they were and an angle's legs pointed the wrong way.
    #[test]
    fn make_symmetric_mirrors_every_cross_section() {
        let lib = library();
        for section in ["EA-61x7", "UA-83x52x6"] {
            for turn in [
                "roll = \"30 deg\"",
                "roll = \"-90 deg\"",
                "orientation = \"x+z-\"",
                "orientation = \"z-x-\"",
                "reference = [1.0, 0.2, 0.0]\nroll = \"10 deg\"",
            ] {
                let text = half(section, turn);
                let t = parse(&text);
                // (An orientation unequal legs cannot have is the file's
                // own fault, said when the model is built.)
                let outline = section_outline(&t, &lib, section).unwrap();
                let read = t.members.iter().all(|m| {
                    let at = |k: usize| {
                        let n = t.nodes.iter().find(|n| n.id == m.nodes[k]).unwrap();
                        n.point.map(|v| v.si())
                    };
                    axes_of(m, at(0), at(1), &outline).is_some()
                });
                if !read {
                    continue;
                }
                let mut doc: DocumentMut = text.parse().unwrap();
                let made = make_symmetric(&mut doc, &t, &lib);
                assert_eq!(made.members.len(), 3, "{section} {turn}");
                assert!(made.unknown.is_empty(), "{section} {turn}: {made:?}");
                let after = parse(&doc.to_string());
                let member = |id: &str| after.members.iter().find(|m| m.id == id).unwrap();
                for (of, image) in &made.members {
                    let want: Vec<[f64; 3]> = corners(&after, &lib, member(of))
                        .into_iter()
                        .map(|p| [-p[0], p[1], p[2]])
                        .collect();
                    for p in corners(&after, &lib, member(image)) {
                        assert!(
                            want.iter().any(|q| norm(sub(p, *q)) < 1e-3),
                            "{section} {turn}: {image}, the image of {of}, is not its mirror"
                        );
                    }
                }
            }
        }
    }

    /// A member with no turn given gets none (Orient angles turns both
    /// sides later), one without a section known is said.
    #[test]
    fn a_member_with_no_turn_or_no_section_is_said() {
        let lib = library();
        let text = half("EA-61x7", "");
        let mut doc: DocumentMut = text.parse().unwrap();
        let made = make_symmetric(&mut doc, &parse(&text), &lib);
        assert_eq!((made.untold.len(), made.unknown.len()), (3, 0));
        assert!(!doc.to_string().contains("roll"));
        let text = half("nowhere", "roll = \"90 deg\"");
        let mut doc: DocumentMut = text.parse().unwrap();
        let made = make_symmetric(&mut doc, &parse(&text), &lib);
        assert_eq!(made.unknown.len(), 3);
    }
}
