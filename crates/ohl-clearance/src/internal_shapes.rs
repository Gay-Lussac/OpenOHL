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
use ohl_structures::{InsulatorLibrary, StringShape, StructureLibrary};

/// The button that takes them back, as OHL-Design names it.
pub const TAKE_BACK: &str = "Take the type's shapes back";

/// The strings of a structure without the shapes its type gives them.
#[derive(Debug, Clone, PartialEq)]
pub struct Lost {
    /// The structure.
    pub structure: String,
    /// Its structure type, as its type is read.
    pub structure_type: String,
    /// Its strings: label, the shapes the type gives it.
    pub strings: Vec<(String, Vec<StringShape>)>,
}

impl Lost {
    /// NOT ON THE SAFE SIDE: what is left out, why it can be unsafe, what
    /// makes it safe.
    pub fn note(&self) -> String {
        let strings: Vec<String> = self
            .strings
            .iter()
            .map(|(label, shapes)| {
                let names: Vec<&str> = shapes.iter().map(|x| x.name.as_str()).collect();
                format!("{label} ({})", names.join(", "))
            })
            .collect();
        format!(
            "NOT ON THE SAFE SIDE: {}: {} string(s) of its own without the shapes structure type \
             {} gives them: {}. Left out: those shapes, so what stands nearer than the parts \
             measured is not seen and the real distances can be smaller (strings changed before \
             2026-12-27 lost them). To make it safe: the button {TAKE_BACK} (OHL-Design, Checks › \
             Internal clearances), which changes nothing else, then run again; or Back to the \
             type's strings in the string's window (their other changes go), or a library entry \
             with these shapes",
            self.structure,
            strings.len(),
            self.structure_type,
            strings.join("; ")
        )
    }
}

/// The strings of `line` that lost their type's shapes (the module says
/// which), of the structures `checked`. `line`: resolved, each structure
/// under the id its type is read by
/// (`ohl_loads::route_types::reading_types`).
pub fn lost(
    line: &Line,
    types: &StructureLibrary,
    insulators: &InsulatorLibrary,
    checked: impl Fn(&str) -> bool,
) -> Vec<Lost> {
    let mut out = Vec::new();
    // The strings with shapes of each type: most have none.
    let mut shaped: BTreeMap<&str, Vec<&ohl_structures::structures::TypeString>> = BTreeMap::new();
    for s in line.structures.iter().filter(|s| checked(&s.id)) {
        let Some(id) = s.structure_type.as_deref() else {
            continue;
        };
        let of_type = shaped.entry(id).or_insert_with(|| {
            let strings = types.get(id).map(|t| t.strings.as_slice());
            let strings = strings.unwrap_or_default().iter();
            strings.filter(|x| !x.shapes.is_empty()).collect()
        });
        let mut strings = Vec::new();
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
                strings.push((own.label.clone(), given.shapes.clone()));
            }
        }
        if !strings.is_empty() {
            out.push(Lost {
                structure: s.id.clone(),
                structure_type: id.to_owned(),
                strings,
            });
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use ohl_line::InsulatorString;
    use ohl_structures::{ElectricalState, LibraryItem as _, ShapeKind};
    use std::path::Path;

    fn horn() -> StringShape {
        StringShape::new("horn", ShapeKind::Sphere, ElectricalState::Electrified)
    }

    /// The typed example, the strings S1 and S11 of T2's type with a horn;
    /// the insulator library: `bare` without volumes, `shaped` with.
    fn example() -> (Line, StructureLibrary, InsulatorLibrary) {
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
        (line, types, insulators)
    }

    /// Of a structure's strings only those without the shapes their type
    /// gives them are said, and none that may be meant.
    #[test]
    fn strings_that_lost_their_types_shapes_are_said() {
        let (line, types, insulators) = example();
        let said = |edit: &dyn Fn(&mut ohl_line::Structure, InsulatorString), checked: bool| {
            let mut line = line.clone();
            let own = line.resolve(&types, &insulators).unwrap();
            let mut own = own.structure("T2").unwrap().string("S1").unwrap().clone();
            own.shapes.clear();
            let s = line.structures.iter_mut().find(|s| s.id == "T2").unwrap();
            edit(s, own);
            let line = line.resolve(&types, &insulators).unwrap();
            let found = lost(&line, &types, &insulators, |_| checked);
            found.iter().map(Lost::note).collect::<Vec<_>>()
        };
        // The type's own strings.
        assert!(said(&|_, _| {}, true).is_empty());
        // Its own, as saved before.
        let found = said(&|s, x| s.strings.push(x), true);
        assert_eq!(found.len(), 1, "{found:?}");
        assert!(
            found[0].starts_with(
                "NOT ON THE SAFE SIDE: T2: 1 string(s) of its own without the shapes structure \
                 type type-02 gives them: S1 (horn). Left out:"
            ) && found[0].contains("To make it safe: the button Take the type's shapes back"),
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
        assert_eq!(said(&with("bare"), true).len(), 1);
        // Another entry with volumes, a shape of its own, a string taken
        // away and made anew, a structure not checked: not said.
        assert!(said(&with("shaped"), true).is_empty());
        let own_shape = |s: &mut ohl_line::Structure, mut x: InsulatorString| {
            x.shapes = vec![horn()];
            s.strings.push(x);
        };
        assert!(said(&own_shape, true).is_empty());
        let anew = |s: &mut ohl_line::Structure, x: InsulatorString| {
            s.omit.push(x.label.clone());
            s.strings.push(x);
        };
        assert!(said(&anew, true).is_empty());
        assert!(said(&|s, x| s.strings.push(x), false).is_empty());
    }
}
