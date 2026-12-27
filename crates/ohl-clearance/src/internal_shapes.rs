// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Strings of a structure without the shapes its structure type gives them
//! (2026-12-27): said with the internal clearances, which measure to the
//! shapes a string has.
//!
//! A string of the structure's own stands over its type's string of the same
//! label, whole: until 2026-12-27 one changed in the strings window, in the
//! Strings table or by dragging became the structure's own without the
//! shapes the type gives it. Such a string is told from a line saved then:
//! the type's string of its label has shapes and it has none.
//!
//! **What is not said**, since it cannot be told from what was meant: a
//! string that has some shapes of its own, one with another library entry
//! than the type's whose entry gives it volumes, and one with another label.

use std::collections::BTreeMap;

use ohl_line::Line;
use ohl_structures::{InsulatorLibrary, StructureLibrary};

use crate::internal::StructureBody;

/// The NOT ON THE SAFE SIDE notes on `line` (resolved, each structure under
/// the id its type is read by: `ohl_loads::route_types::reading_types`): one
/// per structure of `bodies` holding strings without the shapes its type
/// gives them.
pub fn notes(
    line: &Line,
    types: &StructureLibrary,
    insulators: &InsulatorLibrary,
    bodies: &[StructureBody],
) -> Vec<String> {
    let mut out = Vec::new();
    // The strings with shapes of each type, by label: most have none.
    let mut shaped: BTreeMap<&str, Vec<&ohl_structures::structures::TypeString>> = BTreeMap::new();
    let checked: std::collections::HashSet<&str> =
        bodies.iter().map(|b| b.structure.as_str()).collect();
    for s in &line.structures {
        let Some(id) = s.structure_type.as_deref() else {
            continue;
        };
        if !checked.contains(s.id.as_str()) {
            continue;
        }
        let of_type = shaped.entry(id).or_insert_with(|| {
            let strings = types.get(id).map(|t| t.strings.as_slice());
            let strings = strings.unwrap_or_default().iter();
            strings.filter(|x| !x.shapes.is_empty()).collect()
        });
        let mut lost = Vec::new();
        for given in of_type.iter() {
            let Some(own) = s.string(&given.label) else {
                continue;
            };
            // Taken away and another made under its label: no string of the
            // type's.
            if !own.shapes.is_empty() || s.omit.contains(&own.label) {
                continue;
            }
            let entry = own.insulator.as_deref().and_then(|i| insulators.get(i));
            if own.insulator == given.insulator || entry.is_none_or(|a| a.volumes.shapes.is_empty())
            {
                let names: Vec<&str> = given.shapes.iter().map(|x| x.name.as_str()).collect();
                lost.push(format!("{} ({})", own.label, names.join(", ")));
            }
        }
        if !lost.is_empty() {
            out.push(format!(
                "NOT ON THE SAFE SIDE: {}: {} string(s) of its own without the shapes structure \
                 type {} gives them: {}. Left out: those shapes, so what stands nearer than the \
                 parts measured is not seen and the real distances can be smaller (strings \
                 changed before 2026-12-27 lost them). To make it safe: Back to the type's \
                 strings in the string's window (their other changes go), or a library entry \
                 with these shapes",
                s.id,
                lost.len(),
                s.structure_type.as_deref().unwrap_or_default(),
                lost.join("; ")
            ));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use ohl_line::InsulatorString;
    use ohl_structures::{ElectricalState, LibraryItem as _, ShapeKind, StringShape};
    use std::path::Path;

    fn horn() -> StringShape {
        StringShape::new("horn", ShapeKind::Sphere, ElectricalState::Electrified)
    }

    /// The typed example, the strings S1 and S11 of T2's type with a horn;
    /// the insulator library: `bare` without volumes, `shaped` with.
    fn example() -> (Line, StructureLibrary, InsulatorLibrary, Vec<StructureBody>) {
        let ex = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/synthetic-line");
        let line = Line::load(&ex.join("synthetic-line-typed.ohl.json")).unwrap();
        let mut types = StructureLibrary::default();
        for e in std::fs::read_dir(ex.join("Structures")).unwrap() {
            let p = e.unwrap().path();
            if p.extension().is_some_and(|x| x == "ohls") {
                let text = std::fs::read_to_string(&p).unwrap();
                let mut t = ohl_structures::StructureType::parse(&p, &text).unwrap();
                if t.id == "type-02" {
                    for x in t
                        .strings
                        .iter_mut()
                        .filter(|x| ["S1", "S11"].contains(&&*x.label))
                    {
                        x.shapes = vec![horn()];
                    }
                }
                types.insert(&p, t).unwrap();
            }
        }
        let mut insulators = InsulatorLibrary::default();
        for (id, shape) in [("bare", None), ("shaped", Some(horn()))] {
            let p = std::path::PathBuf::from(format!("{id}.ohli"));
            let text = format!(
                "format = \"ohl-insulator\"\nversion = 4\nid = \"{id}\"\nname = \"INVENTED\"\n\
                 kind = \"suspension\"\nlength = \"3.5 m\"\nweight = \"900 N\"\n{}",
                shape.map_or(String::new(), |s| s.to_toml())
            );
            let a = ohl_structures::InsulatorAssembly::parse(&p, &text).unwrap();
            insulators.insert(&p, a).unwrap();
        }
        let bodies = line
            .structures
            .iter()
            .map(|s| StructureBody {
                structure: s.id.clone(),
                members: Vec::new(),
            })
            .collect();
        (line, types, insulators, bodies)
    }

    /// Of a structure's strings only those without the shapes their type
    /// gives them are said, and none that may be meant.
    #[test]
    fn strings_that_lost_their_types_shapes_are_said() {
        let (line, types, insulators, bodies) = example();
        let said = |edit: &dyn Fn(&mut ohl_line::Structure, InsulatorString), bodies: &[_]| {
            let mut line = line.clone();
            let own = line.resolve(&types, &insulators).unwrap();
            let mut own = own.structure("T2").unwrap().string("S1").unwrap().clone();
            own.shapes.clear();
            let s = line.structures.iter_mut().find(|s| s.id == "T2").unwrap();
            edit(s, own);
            let line = line.resolve(&types, &insulators).unwrap();
            notes(&line, &types, &insulators, bodies)
        };
        // The type's own strings.
        assert!(said(&|_, _| {}, &bodies).is_empty());
        // Its own, as saved before.
        let found = said(&|s, x| s.strings.push(x), &bodies);
        assert_eq!(found.len(), 1, "{found:?}");
        assert!(
            found[0].starts_with(
                "NOT ON THE SAFE SIDE: T2: 1 string(s) of its own without the shapes structure \
                 type type-02 gives them: S1 (horn). Left out:"
            ) && found[0].contains("Back to the type's strings"),
            "{found:?}"
        );
        assert!(ohl_document::is_warning(&found[0]));
        // Given the entry the program finds for it, without volumes: too.
        let with = |entry: &'static str| {
            move |s: &mut ohl_line::Structure, x: InsulatorString| {
                s.strings.push(InsulatorString {
                    insulator: Some(entry.into()),
                    ..x
                })
            }
        };
        assert_eq!(said(&with("bare"), &bodies).len(), 1);
        // Another entry with volumes, a shape of its own, a string taken
        // away and made anew, a structure not checked: not said.
        assert!(said(&with("shaped"), &bodies).is_empty());
        let own_shape = |s: &mut ohl_line::Structure, mut x: InsulatorString| {
            x.shapes = vec![horn()];
            s.strings.push(x);
        };
        assert!(said(&own_shape, &bodies).is_empty());
        let anew = |s: &mut ohl_line::Structure, x: InsulatorString| {
            s.omit.push(x.label.clone());
            s.strings.push(x);
        };
        assert!(said(&anew, &bodies).is_empty());
        assert!(said(&|s, x| s.strings.push(x), &[]).is_empty());
    }
}
