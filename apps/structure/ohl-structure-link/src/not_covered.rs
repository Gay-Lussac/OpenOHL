// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! What a run of a structure does not cover (2026-12-21): the parts of a
//! full design the program does not check for this kind of structure, the
//! extensions not solved and the kinds of load case the table lacks. One
//! list for Results and the report, before any usage. It is not what makes
//! a usage too low — that is marked on the results
//! ([`crate::state`]) — but what a green result does not say.

use ohl_structure_loads::LoadCaseRecipe;
use ohl_structures::StructureType;

use crate::StructureRun;

/// One thing the run does not cover.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NotCovered {
    /// What: "Foundation, base plate, anchor bolts, embedment".
    pub what: String,
    /// What that means here, and the way to it, in one or two sentences.
    pub words: String,
}

/// The kinds of load case a full design usually needs beside wind and ice,
/// and the words by which a case of the table is taken for one (its name or
/// description, lower case). A case is never invented: a missing kind is
/// named.
const USUAL_CASES: [(&str, &[&str]); 3] = [
    (
        "a broken conductor or a one-sided pull",
        &[
            "broken",
            "break",
            "one-sided",
            "one sided",
            "unbalanced",
            "bruch",
            "einseitig",
            "rupture",
            "rompu",
        ],
    ),
    (
        "erection (stringing, lifting)",
        &[
            "erection",
            "stringing",
            "lifting",
            "montage",
            "construction",
        ],
    ),
    (
        "maintenance (a person or gear on the structure)",
        &["maintenance", "climb", "unterhalt", "entretien", "person"],
    ),
];

/// What `run` of `t` (its cases by `recipes`) does not cover, the parts
/// that carry the whole structure first.
pub fn not_covered(
    t: &StructureType,
    run: &StructureRun,
    recipes: &[LoadCaseRecipe],
) -> Vec<NotCovered> {
    let mut out: Vec<NotCovered> = Vec::new();
    let mut add = |what: &str, words: String| {
        out.push(NotCovered {
            what: what.to_owned(),
            words,
        });
    };
    let pole = run.pole.is_some();
    let members = run.cases.iter().any(|c| c.fe.is_some());
    if pole {
        add(
            "Foundation, base plate, anchor bolts, embedment",
            "the pole is taken as held rigidly at its ground line; what holds it there is not \
             checked. The moment at the ground line is in the pole check."
                .into(),
        );
        let off_axis = t
            .points
            .iter()
            .any(|p| p.point.is_some_and(|[x, y, _]| x.si().hypot(y.si()) > 1e-6));
        if members {
            add(
                "The members' fixing to the shaft",
                "its bolts, welds and brackets, and the hole or the wall where they are fixed, \
                 are not checked."
                    .into(),
            );
        } else if off_axis {
            add(
                "Arms and their fixing to the shaft",
                "a pole's arms are sticks, neither designed nor checked: neither they nor their \
                 bolts, welds and brackets, nor the hole or the wall where they are fixed. \
                 Their weight, and the wind and ice on them, are in no load unless typed."
                    .into(),
            );
        }
        let material = match &run.pole {
            Some(Ok(p)) => p.material.as_str(),
            _ => "",
        };
        match material {
            "steel" => {
                add(
                    "Slip joints, flange joints, holes, door openings",
                    "the shaft is checked as one tube without them; each weakens it or needs a \
                     check of its own."
                        .into(),
                );
                add(
                    "Vibration in steady wind, fatigue",
                    "of the bare pole and of empty arms: not checked.".into(),
                );
            }
            "wood" => add(
                "Notches, holes, crossarm bolts, decay at the ground line",
                "the shaft is checked with its full, sound cross-section.".into(),
            ),
            "concrete" => add(
                "Cracking, the lower stiffness when cracked, prestress",
                "the shaft is checked with the stiffness and the capacity given.".into(),
            ),
            _ => {}
        }
        add(
            "A shaft out of plumb or not straight",
            "it is taken upright and straight before the loads bend it, no allowance added: \
             set at a slant, its weight and the wires' add to its bending."
                .into(),
        );
        add(
            "Deflection",
            "no limit is checked, and the movement of the pole's top is not shown.".into(),
        );
    }
    if members {
        if !pole {
            add(
                "Foundation, stubs, base plates, anchor bolts",
                "the feet are taken as rigid; what holds them is not checked. The reactions \
                 are the forces to design it for."
                    .into(),
            );
        }
        let plates = run
            .cases
            .iter()
            .any(|c| matches!(&c.fe, Some(Ok(r)) if !r.plates.is_empty()));
        if !plates {
            add(
                "Bolts, plates and welds of the joints",
                "no joint has details here, so none is checked (Design \u{203a} Joint details, \
                 or Lay out joints)."
                    .into(),
            );
        }
        if t.members.iter().any(|m| m.kind.as_deref() == Some("cable")) {
            add(
                "Guys: anchors, end fittings, the pretension over time",
                "only the cable itself is checked.".into(),
            );
        }
        if run.cases.iter().any(|c| {
            matches!(&c.fe, Some(Ok(r))
                if r.notes.iter().any(|n| n == ohl_member_check::NO_CLIMBING_LOAD))
        }) {
            add(
                "A person climbing",
                "the climbing load is not given, so no member was checked for it.".into(),
            );
        }
        add(
            "Crooked members, a structure out of plumb",
            "the geometry is taken as drawn, no allowance added.".into(),
        );
        if !pole {
            add(
                "Deflection",
                "no limit is checked; the largest displacement of a case is shown.".into(),
            );
        }
    }
    if !t.equipment.is_empty() {
        add(
            "The equipment and its fixing",
            "it is a load on the structure: neither it nor its brackets, bolts and what they \
             bear on are checked, nor the loads of its working (the pull of its leads, the kick \
             of a switch, a short circuit) unless typed."
                .into(),
        );
    }
    // The other extensions: each is a structure of its own to check.
    let mut others: Vec<&str> = t
        .extensions
        .iter()
        .map(|e| e.name.as_str())
        .filter(|n| Some(*n) != run.extension.as_deref())
        .collect();
    if run.extension.is_some() {
        others.insert(0, "as written");
    }
    if !others.is_empty() {
        add(
            "Other extensions and legs",
            format!(
                "solved {}; not solved: {}. Choose each and run.",
                run.extension
                    .as_deref()
                    .map_or("as written".to_owned(), |e| format!("on {e}")),
                others.join(", ")
            ),
        );
    }
    // The kinds of load case the table lacks.
    let missing: Vec<&str> = USUAL_CASES
        .iter()
        .enumerate()
        .filter(|(k, (_, words))| {
            let by_name = |name: &str| {
                let name = name.to_lowercase();
                words.iter().any(|w| name.contains(w))
            };
            let one_sided = |r: &LoadCaseRecipe| {
                *k == 0
                    && (r.loads.iter().any(|l| l.one_sided.is_some())
                        || r.line.iter().any(|l| l.scales_span_pull())
                        || r.pulls.iter().any(|p| p.share < 1.0))
            };
            !run.cases.iter().any(|c| {
                by_name(&c.name)
                    || recipes
                        .iter()
                        .any(|r| r.name == c.name && (by_name(&r.description) || one_sided(r)))
            })
        })
        .map(|(_, (what, _))| *what)
        .collect();
    if !missing.is_empty() {
        add(
            "Load cases not in this run",
            format!(
                "no case was found, by its name, its description or a one-sided load, for: {}. \
                 Whether they are needed is the design's to say (Loads \u{203a} Load cases).",
                missing.join("; ")
            ),
        );
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use ohl_structures::LibraryItem;

    fn run(cases: &[&str], extension: Option<&str>, material: Option<&str>) -> StructureRun {
        StructureRun {
            extension: extension.map(str::to_owned),
            dz: 0.0,
            notes: Vec::new(),
            sections: Vec::new(),
            pole: material.map(|m| {
                Ok(crate::PoleInfo {
                    id: "p".into(),
                    material: m.into(),
                    height: 20.0,
                    ground_diameter: 0.5,
                    top_diameter: 0.2,
                    drag: 1.2,
                    ground_capacity: 1e5,
                    ground_bending_stiffness: None,
                })
            }),
            cases: cases
                .iter()
                .map(|c| crate::StructureCase {
                    name: (*c).to_owned(),
                    fe: material.is_none().then(|| Err("not solved".into())),
                    pole: None,
                })
                .collect(),
            counted_self_weight: false,
            no_self_weight: false,
            quantities: None,
            estimates: None,
        }
    }

    fn structure(more: &str) -> StructureType {
        let text = format!(
            "format = \"ohl-structure\"\nversion = 3\nid = \"p\"\nname = \"p\"\n\
             kind = \"other\"\n{more}"
        );
        StructureType::parse(std::path::Path::new("p.ohls"), &text).unwrap()
    }

    /// Only what the structure has: a wood pole its notches, not a steel
    /// tube's joints; arms only with a point beside the axis; the other
    /// extensions by name; the kinds of case the table lacks.
    #[test]
    fn only_what_the_structure_has() {
        let what = |v: &[NotCovered]| v.iter().map(|n| n.what.clone()).collect::<Vec<_>>();
        let t = structure(
            "[[point]]\nlabel = \"A\"\npoint = [\"0 m\", \"0 m\", \"20 m\"]\n\
             [[extension]]\nname = \"+3\"\ndz = \"3 m\"\n[[extension]]\nname = \"+6\"\n\
             dz = \"6 m\"\n",
        );
        let v = not_covered(&t, &run(&["wind", "ice"], Some("+3"), Some("wood")), &[]);
        let w = what(&v);
        assert!(w.iter().any(|x| x.starts_with("Notches")), "{w:?}");
        assert!(
            !w.iter()
                .any(|x| x.starts_with("Slip") || x.starts_with("Arms"))
        );
        assert!(
            !w.iter().any(|x| x.starts_with("Bolts")),
            "no members: {w:?}"
        );
        assert!(
            w.iter().any(|x| x.starts_with("A shaft out of plumb")),
            "{w:?}"
        );
        let e = v.iter().find(|x| x.what.starts_with("Other ext")).unwrap();
        assert!(
            e.words.contains("not solved: as written, +6"),
            "{}",
            e.words
        );
        let c = v.last().unwrap();
        for kind in ["broken conductor", "erection", "maintenance"] {
            assert!(c.words.contains(kind), "{}", c.words);
        }
        // Named by its words, or by a one-sided load.
        let t = structure("[[point]]\nlabel = \"A\"\npoint = [\"1 m\", \"0 m\", \"20 m\"]\n");
        let mut r = LoadCaseRecipe::new("ice");
        r.line.push(ohl_structure_loads::LineForces {
            back: Some(60.0),
            ..ohl_structure_loads::LineForces::new("ice")
        });
        let of = run(&["ice", "Stringing"], None, Some("steel"));
        let v = not_covered(&t, &of, &[r]);
        let w = what(&v);
        assert!(w.iter().any(|x| x.starts_with("Arms")), "{w:?}");
        assert!(w.iter().any(|x| x.starts_with("Slip")), "{w:?}");
        assert!(!w.iter().any(|x| x.starts_with("Other ext")), "{w:?}");
        let c = v.last().unwrap();
        assert!(!c.words.contains("broken") && !c.words.contains("erection"));
        assert!(c.words.contains("maintenance"), "{}", c.words);
        // Members: the feet and the joints instead.
        let v = not_covered(&t, &run(&["broken wire"], None, None), &[]);
        let w = what(&v);
        assert!(w.iter().any(|x| x.starts_with("Bolts, plates")), "{w:?}");
        assert!(w[0].starts_with("Foundation, stubs"), "{w:?}");
    }
}
