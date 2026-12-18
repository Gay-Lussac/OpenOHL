// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Create the members from the outline (O49 stage 2) on outlines written
//! as a program writes them (made from scanned towers, 2026-12-18): joints
//! and members written inline (`member = [{…}]`) read as the tables
//! (`[[member]]`) do. An invented two-panel square tower, 6 m high.

use std::path::{Path, PathBuf};

use ohl_sections::SectionLibrary;
use ohl_structure_link::outline_members as outline;
use ohl_structures::{LibraryItem, StructureType};
#[path = "../../../../tools/test_temp_dirs.rs"]
mod temp_dirs;

/// A small library of equal angles (invented values of the usual sizes).
const SECTIONS: &str = r#"format = "ohl-sections"
version = 1
name = "Angles"
default_material = "s355"
[[material]]
id = "s355"
name = "S355"
elasticity = "210 GPa"
shear_modulus = "81 GPa"
density = "7850 kg/m3"
yield = "355 MPa"
ultimate = "490 MPa"
"#;

/// The library: [`SECTIONS`] with angles from 45 × 5 to 200 × 20.
fn library() -> SectionLibrary {
    let mut text = SECTIONS.to_owned();
    for (h, t, r) in [
        (45, 5, 6),
        (50, 5, 6),
        (60, 6, 6),
        (70, 7, 6),
        (80, 8, 7),
        (90, 9, 8),
        (100, 10, 9),
        (120, 10, 10),
        (120, 12, 10),
        (150, 12, 13),
        (150, 15, 13),
        (180, 16, 16),
        (200, 20, 18),
    ] {
        text.push_str(&format!(
            "[[section]]\nid = \"L{h}x{t}\"\nshape = \"equal_angle\"\nh = \"{h} mm\"\n\
             t = \"{t} mm\"\nr = \"{r} mm\"\n"
        ));
    }
    SectionLibrary::parse(&text).unwrap()
}

/// The tower's joints: four at each level (z, half width), m.
const LEVELS: [(&str, f64, f64); 3] = [("A", 0.0, 1.0), ("B", 3.0, 0.8), ("C", 6.0, 0.6)];

/// The corners' signs (x, y), in order round the tower.
const CORNERS: [(f64, f64); 4] = [(1.0, 1.0), (-1.0, 1.0), (-1.0, -1.0), (1.0, -1.0)];

/// The joints as (id, [x, y, z], supported).
fn joints() -> Vec<(String, [f64; 3], bool)> {
    let mut out = Vec::new();
    for (level, z, w) in LEVELS {
        for (k, (sx, sy)) in CORNERS.iter().enumerate() {
            out.push((format!("{level}{k}"), [sx * w, sy * w, z], z == 0.0));
        }
    }
    out
}

/// The members of a panel from joints `low` to `high`: a leg, two
/// crossing diagonals and the horizontal at the top on each face, as
/// (id, [a, b], group).
fn panel(tag: &str, low: &str, high: &str) -> Vec<(String, [String; 2], &'static str)> {
    let mut out = Vec::new();
    for k in 0..4 {
        let n = (k + 1) % 4;
        let (l0, l1, h0, h1) = (
            format!("{low}{k}"),
            format!("{low}{n}"),
            format!("{high}{k}"),
            format!("{high}{n}"),
        );
        out.push((format!("{tag}leg{k}"), [l0.clone(), h0.clone()], "leg"));
        out.push((format!("{tag}d{k}"), [l0.clone(), h1.clone()], "diagonal"));
        out.push((format!("{tag}e{k}"), [l1, h0.clone()], "diagonal"));
        out.push((format!("{tag}h{k}"), [h0, h1], "horizontal"));
    }
    out
}

/// The point, the load case and the header of the tower.
const HEAD: &str = "format = \"ohl-structure\"\nversion = 8\nid = \"small\"\nname = \"small\"\n\
                    kind = \"lattice\"\nheight = \"6 m\"\n";

const LOADS: &str = "[[point]]\nlabel = \"top\"\nnode = \"C0\"\n\
                     [[load_case]]\nname = \"down and across\"\n\
                     [[load_case.load]]\nvalue = \"-20 kN\"\ndirection = \"z\"\npoints = [\"top\"]\n\
                     [[load_case.load]]\nvalue = \"10 kN\"\ndirection = \"x\"\npoints = [\"top\"]\n";

fn point_text(p: [f64; 3]) -> String {
    format!("[\"{} m\", \"{} m\", \"{} m\"]", p[0], p[1], p[2])
}

/// The outline (no member has a section): its joints and members written
/// inline (`node = [{…}]`, `member = [{…}]`) or one table each.
fn outline_text(inline: bool) -> String {
    let members: Vec<_> = panel("p", "A", "B")
        .into_iter()
        .chain(panel("q", "B", "C"))
        .collect();
    let mut s = HEAD.to_owned();
    if inline {
        let nodes: Vec<String> = joints()
            .iter()
            .map(|(id, p, sup)| {
                format!(
                    "{{id = \"{id}\", point = {}{}}}",
                    point_text(*p),
                    if *sup { ", support = \"pinned\"" } else { "" }
                )
            })
            .collect();
        s.push_str(&format!("node = [{}]\n", nodes.join(", ")));
        let ms: Vec<String> = members
            .iter()
            .map(|(id, [a, b], g)| {
                format!("{{id = \"{id}\", nodes = [\"{a}\", \"{b}\"], group = \"{g}\"}}")
            })
            .collect();
        s.push_str(&format!("member = [{}]\n", ms.join(", ")));
        s.push_str(LOADS);
    } else {
        s.push_str(LOADS);
        for (id, p, sup) in joints() {
            s.push_str(&format!(
                "[[node]]\nid = \"{id}\"\npoint = {}\n{}",
                point_text(p),
                if sup { "support = \"pinned\"\n" } else { "" }
            ));
        }
        for (id, [a, b], g) in &members {
            s.push_str(&format!(
                "[[member]]\nid = \"{id}\"\nnodes = [\"{a}\", \"{b}\"]\ngroup = \"{g}\"\n"
            ));
        }
    }
    s
}

/// A folder where the bundled plugin is found, with the repository's
/// example bolts (invented) beside the structure.
fn dir() -> PathBuf {
    let d = crate::temp_dirs::removed_at_end(
        std::env::temp_dir().join(format!("ohl-outline-forms-{}", std::process::id())),
    );
    std::fs::create_dir_all(d.join("Bolts")).unwrap();
    std::fs::write(
        d.join("Bolts/example-bolts.ohlb"),
        include_str!("../../../../libraries/bolts/example-bolts.ohlb"),
    )
    .unwrap();
    d
}

/// Create the members from the outline `text`.
fn created(text: &str, lib: &SectionLibrary, d: &Path) -> Result<outline::Creation, String> {
    let t = StructureType::parse(Path::new("t.ohls"), text).map_err(|e| e.message)?;
    let (table, recipes) = ohl_structure_export::own_load_table(text, lib)?;
    let cases = ohl_structure_link::cases_to_run(&table, &recipes, None);
    outline::create(
        &outline::Input {
            structure: &t,
            text,
            dir: Some(d),
            sections: lib,
            table: &table,
            recipes: &recipes,
            cases: &cases,
            settings: &outline::Settings::default(),
        },
        &ohl_core::budget::Budget::new(),
        &|_| {},
    )
}

/// Per group its first and final section.
fn choices(c: &outline::Creation) -> Vec<(String, String, String)> {
    c.groups
        .iter()
        .zip(&c.sizing.groups)
        .map(|(g, x)| (g.name.clone(), g.first.clone(), x.to.clone()))
        .collect()
}

/// Joints and members written inline are created as written one table
/// each (before: "missing field `section`" — the members' sections were
/// written into `[[member]]` tables only, so none was found).
#[test]
fn members_written_inline_are_created_as_tables_are() {
    let lib = library();
    let d = dir();
    let inline = outline_text(true);
    let tables = outline_text(false);
    assert!(inline.contains("member = [{"));
    let a = created(&inline, &lib, &d).unwrap();
    let b = created(&tables, &lib, &d).unwrap();
    assert_eq!(a.groups.iter().map(|g| g.bare.len()).sum::<usize>(), 32);
    assert_eq!(a.left_bare(), 0);
    assert_eq!(choices(&a), choices(&b));
    assert_eq!(a.sizing.mass, b.sizing.mass);
    // Applied: every member has its section, the file now one table each.
    let applied = outline::apply(&inline, &a, &a.takeable()).unwrap();
    assert!(applied.contains("[[member]]") && !applied.contains("member = [{"));
    let t = StructureType::parse(Path::new("t.ohls"), &applied).unwrap();
    assert_eq!(t.detail(), ohl_structures::Detail::Design);
    assert!(t.members.iter().all(|m| m.section.is_some()));
    assert_eq!(t.members.len(), 32);
    assert_eq!(t.nodes.len(), 12);
}

/// The editor reads inline joints and members as one table each (the
/// file shows the change not saved yet); the text as given otherwise.
#[test]
fn the_editor_reads_inline_members_as_tables() {
    let inline = outline_text(true);
    let f = ohl_structure_edit::StructureFile::parse(&inline, None).unwrap();
    let text = f.text();
    assert!(
        text.contains("[[node]]") && text.contains("[[member]]"),
        "{text}"
    );
    assert_eq!(f.structure().members.len(), 32);
    let tables = outline_text(false);
    assert_eq!(ohl_structure_edit::edits::in_tables_form(&tables), tables);
    // A value that is not a table: left for the reading to refuse.
    let odd = format!("{HEAD}member = [1, 2]\n");
    assert_eq!(ohl_structure_edit::edits::in_tables_form(&odd), odd);
}
