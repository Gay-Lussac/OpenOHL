// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! **Does it stand?** (2026-12-21): whether a body's joints are all held,
//! asked of the geometry alone, before any cross-section and any load is
//! chosen. Every member gets one and the same probe section, each
//! attachment point 1 kN across the line, along it and down (one case
//! each); a joint free to move is named. It says nothing of strength or
//! buckling: that is the calculation's, with the real sections and loads.

use ohl_core::budget::Budget;
use ohl_sections::SectionLibrary;
use ohl_structure_loads::{At, LoadRow, LoadTable, Source};
use ohl_structures::{LibraryItem, StructureType};
use toml_edit::{DocumentMut, Item};

use crate::{RunInput, analyse_structure, cases_to_run};

/// The probe section: one equal angle, its size without meaning here.
const PROBE: &str = r#"
format = "ohl-sections"
version = 1
name = "probe"

[[material]]
id = "probe"
name = "probe"
elasticity = "210 GPa"
density = "7850 kg/m3"
yield = "235 MPa"

[[section]]
id = "probe"
name = "probe"
shape = "equal_angle"
h = "120 mm"
t = "12 mm"
material = "probe"
"#;

/// The load at each point, N.
const LOAD: f64 = 1000.0;

/// Whether every joint of the structure `text` is held; else which is not,
/// in words. Its height extensions, joint details, load cases and analysis
/// settings are left out.
pub fn stands(text: &str, budget: &Budget) -> Result<(), String> {
    let library = SectionLibrary::parse(PROBE).map_err(|e| e.to_string())?;
    let mut doc: DocumentMut = text.parse().map_err(|e| format!("not TOML: {e}"))?;
    for key in [
        "extension",
        "equipment",
        "connection",
        "plate",
        "joint_layout",
        "analysis",
        "load_case",
        "section",
        "material",
    ] {
        doc.remove(key);
    }
    // No strength is asked, so no code's plugin is needed.
    let mut analysis = toml_edit::Table::new();
    analysis.insert("capacity", toml_edit::value("simple"));
    doc.insert("analysis", Item::Table(analysis));
    if let Some(a) = doc.get_mut("member").and_then(Item::as_array_of_tables_mut) {
        for m in a.iter_mut() {
            for key in ["pretension", "capacity_tension", "capacity_compression"] {
                m.remove(key);
            }
            m.insert("section", toml_edit::value("probe"));
        }
    }
    let text = doc.to_string();
    let t = StructureType::parse(std::path::Path::new("structure.ohls"), &text)
        .map_err(|e| e.message)?;
    if t.members.is_empty() {
        return Err("no member yet".into());
    }
    if !t.nodes.iter().any(|n| n.support.is_some()) {
        return Err("no joint is supported: it stands on nothing".into());
    }
    let mut table = LoadTable::default();
    for (case, k) in [("across", 0), ("along", 1), ("down", 2)] {
        for p in &t.points {
            let mut force = [0.0; 3];
            force[k] = LOAD;
            table.rows.push(LoadRow {
                case: case.to_owned(),
                load: None,
                at: At::Point,
                label: p.label.clone(),
                force,
                source: Source::Typed,
                evaluated: None,
                missing: None,
                note: String::new(),
                area: None,
                moment: [0.0; 3],
            });
        }
    }
    let cases = cases_to_run(&table, &[], None);
    let run = analyse_structure(
        &RunInput {
            structure: &t,
            text: &text,
            dir: None,
            sections: &library,
            table: &table,
            recipes: &[],
            cases: &cases,
            extension: None,
            bolts: None,
            feet: None,
            legs: None,
        },
        budget,
    )?;
    for c in &run.cases {
        if let Some(Err(e)) = &c.fe {
            return Err(e.clone());
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const LEGS: &str = r#"
id = "T"
name = "t"
kind = "lattice"

[[point]]
label = "A"
node = "T"

[[node]]
id = "1"
point = ["1 m", "1 m", "0 m"]
support = "pinned"

[[node]]
id = "2"
point = ["-1 m", "1 m", "0 m"]
support = "pinned"

[[node]]
id = "3"
point = ["0 m", "-1 m", "0 m"]
support = "pinned"

[[node]]
id = "T"
point = ["0 m", "0 m", "5 m"]

[[member]]
id = "a"
nodes = ["1", "T"]

[[member]]
id = "b"
nodes = ["2", "T"]
"#;

    /// Three legs hold a joint in space, two do not: the joint is named.
    /// No cross-section is needed to ask.
    #[test]
    fn two_legs_do_not_stand_three_do() {
        let e = stands(LEGS, &Budget::new()).unwrap_err();
        assert!(e.contains('T'), "{e}");
        let three = format!("{LEGS}\n[[member]]\nid = \"c\"\nnodes = [\"3\", \"T\"]\n");
        assert_eq!(stands(&three, &Budget::new()), Ok(()));
        let loose = three.replace("support = \"pinned\"\n", "");
        assert!(
            stands(&loose, &Budget::new())
                .unwrap_err()
                .contains("supported")
        );
    }
}
