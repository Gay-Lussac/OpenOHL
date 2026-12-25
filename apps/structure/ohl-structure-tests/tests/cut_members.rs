// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! A leg member cut at an attachment point placed along it buckles as every
//! other member: each axis between the points that hold it, the joint of
//! the cut holding nothing by itself (2026-12-25). Pieces an earlier version
//! cut keep the length it wrote, and the result says so. Invented bars,
//! checked by the bundled ASCE 10-97 and SIA 263 plugins.

use std::path::Path;

use ohl_structure_link::{RunInput, StructureRun, analyse_structure, cases_to_run};
use ohl_structures::{LibraryItem, StructureType};

const ANGLE: &str = r#"
format = "ohl-sections"
version = 1
default_material = "s355"
[[material]]
id = "s355"
elasticity = "210 GPa"
density = "7850 kg/m3"
yield = "355 MPa"
ultimate = "510 MPa"
[[section]]
id = "L160x15"
shape = "equal_angle"
h = "160 mm"
t = "15 mm"
r = "0 mm"
"#;

fn run(text: &str) -> StructureRun {
    let lib = ohl_sections::SectionLibrary::parse(ANGLE).unwrap();
    let t = StructureType::parse(Path::new("s.ohls"), text).unwrap();
    let (table, recipes) = ohl_structure_export::own_load_table(text, &lib).unwrap();
    let cases = cases_to_run(&table, &recipes, None);
    analyse_structure(
        &RunInput {
            structure: &t,
            text,
            dir: None,
            sections: &lib,
            table: &table,
            recipes: &recipes,
            cases: &cases,
            extension: None,
            bolts: None,
            feet: None,
            legs: None,
        },
        &ohl_structures_fe::default_budget(),
    )
    .unwrap()
}

/// A leg of L 160x15 up z, 3 m to N1 (held along x only) and 3 m on to N2
/// (held both ways), 20 kN down at N2; `lower`: its lower member and the
/// point P, 1.5 m up.
fn leg(lower: &str) -> String {
    let mut t = String::from(
        "format = \"ohl-structure\"\nversion = 6\nid = \"leg\"\nname = \"a leg (invented)\"\n\
         kind = \"lattice\"\n[analysis]\nself_weight = false\nnonlinear = false\n",
    );
    for (id, [x, y, z], fixed) in [
        ("N0", [0, 0, 0], true),
        ("N1", [0, 0, 3], false),
        ("N2", [0, 0, 6], false),
        ("X1", [2, 0, 3], true),
        ("X2", [2, 0, 6], true),
        ("Y2", [0, 2, 6], true),
    ] {
        let support = if fixed { "support = \"fixed\"\n" } else { "" };
        t.push_str(&format!(
            "[[node]]\nid = \"{id}\"\npoint = [\"{x} m\", \"{y} m\", \"{z} m\"]\n{support}"
        ));
    }
    for (id, a, b) in [
        ("BX1", "N1", "X1"),
        ("BX2", "N2", "X2"),
        ("BY2", "N2", "Y2"),
    ] {
        t.push_str(&format!(
            "[[member]]\nid = \"{id}\"\nnodes = [\"{a}\", \"{b}\"]\nsection = \"L160x15\"\n"
        ));
    }
    t.push_str(
        "[[member]]\nid = \"L2\"\nnodes = [\"N1\", \"N2\"]\nsection = \"L160x15\"\nkind = \"frame\"\n\
         [[load]]\nnode = \"N2\"\nforce = [\"0 kN\", \"0 kN\", \"-20 kN\"]\n",
    );
    t + lower
}

/// The lower member in two pieces at P, each with `more`; P held along x
/// too when `held`.
fn pieces(more: &str, held: bool) -> String {
    let mut t = String::from(
        "[[node]]\nid = \"P\"\npoint = [\"0 m\", \"0 m\", \"1.5 m\"]\nkind = \"attach\"\n\
         [[point]]\nlabel = \"P\"\nnode = \"P\"\n",
    );
    for (id, a, b) in [("L1", "N0", "P"), ("L1-2", "P", "N1")] {
        t.push_str(&format!(
            "[[member]]\nid = \"{id}\"\nnodes = [\"{a}\", \"{b}\"]\nsection = \"L160x15\"\n\
             kind = \"frame\"\n{more}\n"
        ));
    }
    if held {
        t.push_str(
            "[[node]]\nid = \"XP\"\npoint = [\"2 m\", \"0 m\", \"1.5 m\"]\nsupport = \"fixed\"\n\
             [[member]]\nid = \"BXP\"\nnodes = [\"P\", \"XP\"]\nsection = \"L160x15\"\n",
        );
    }
    leg(&t)
}

/// The lower member as drawn, in one.
const WHOLE: &str =
    "[[member]]\nid = \"L1\"\nnodes = [\"N0\", \"N1\"]\nsection = \"L160x15\"\nkind = \"frame\"\n";

fn built(plugin: &str) -> bool {
    let wasm = Path::new(env!("CARGO_MANIFEST_DIR")).join(format!(
        "../../../plugins/codes/{plugin}/target/wasm32-wasip2/release/{plugin}.wasm"
    ));
    let there = wasm.is_file();
    assert!(
        there || std::env::var_os("OHL_REQUIRE_PLUGIN_TESTS").is_none(),
        "plugins/codes/{plugin} not built"
    );
    if !there {
        eprintln!("skipping: plugins/codes/{plugin} not built");
    }
    there
}

/// Whether the run says a cut member's length is not on the safe side.
fn says(r: &StructureRun) -> bool {
    r.notes
        .iter()
        .any(|n| n.contains("cut at an attachment point"))
}

/// The lower member's usage and what governs it, in words.
fn governs(r: &StructureRun) -> String {
    let c = r.cases[0].fe.as_ref().unwrap().as_ref().unwrap();
    format!("{:?}", c.members.iter().find(|m| m.id == "L1").unwrap())
}

fn usage(r: &StructureRun) -> f64 {
    let c = r.cases[0].fe.as_ref().unwrap().as_ref().unwrap();
    let m = c.members.iter().find(|m| m.id == "L1").unwrap();
    // (Not above the code's slenderness limit, where every usage is ∞.)
    m.usage.filter(|u| u.is_finite()).unwrap()
}

#[test]
fn a_cut_member_buckles_as_every_other() {
    for (plugin, method) in [("asce10", ""), ("sia263", "capacity = \"sia263-2013\"\n")] {
        if !built(plugin) {
            continue;
        }
        let run = |t: &str| run(&t.replace("[analysis]\n", &format!("[analysis]\n{method}")));
        let uncut = run(&leg(WHOLE));
        // The point placed along the member, as older files give it.
        let along = run(&leg(&format!(
            "{WHOLE}[[point]]\nlabel = \"P\"\nmember = \"L1\"\nat = 0.5\n"
        )));
        // The same as a cut writes it now.
        let cut = run(&pieces("cut_from = \"L1\"", false));
        for r in [&along, &cut] {
            assert!(!says(r), "{plugin}: {:?}", r.notes);
            assert!(
                (usage(r) - usage(&uncut)).abs() < 1e-6 * usage(&uncut),
                "{plugin}:\n{}\n{}",
                governs(r),
                governs(&uncut)
            );
        }
        // Another member holds P along x: as drawn in two there.
        let held = usage(&run(&pieces("cut_from = \"L1\"", true)));
        let drawn = usage(&run(&pieces("", true)));
        assert!(
            (held - drawn).abs() < 1e-9 * drawn,
            "{plugin}: {held} {drawn}"
        );
        // Cut by an earlier version, or typed by hand (it cannot be known):
        // the 3 m kept, and said.
        let old = run(&pieces("lk = \"3.0 m\"", false));
        assert!(says(&old), "{plugin}: {:?}", old.notes);
        println!(
            "{plugin}: usage of L1: {:.4} with the 3 m kept, {:.4} cut, {:.4} uncut, {held:.4} \
             with P held along x",
            usage(&old),
            usage(&cut),
            usage(&uncut)
        );
        assert!(usage(&cut) > 1.2 * usage(&old));
        // A length typed on the pieces after the cut wins.
        let typed = run(&pieces("cut_from = \"L1\"\nlk = \"3.0 m\"", false));
        assert!((usage(&typed) - usage(&old)).abs() < 1e-9);
        assert!(!says(&typed), "{plugin}: {:?}", typed.notes);
    }
}

/// Per member with its length from a cut: that length (m), whatever the
/// order in the file.
fn from_cuts(text: &str) -> Vec<(String, f64)> {
    let m = ohl_structures_fe::Model::from_structure_type(text).unwrap();
    let mut out: Vec<(String, f64)> = m
        .members
        .iter()
        .filter(|m| m.lk_from_cut)
        .map(|m| (m.id.clone(), (m.lk.unwrap() * 1e6).round() / 1e6))
        .collect();
    out.sort_by(|a, b| a.0.cmp(&b.0));
    out
}

/// The whole member's length follows every edit after the cut (2026-12-25):
/// the far end moved, the joint of the cut moved along the member, a second
/// cut, an end put on another joint, a joint of a cut deleted with its two
/// pieces; and undone, the file is as it was, byte for byte.
#[test]
fn a_cut_length_follows_the_edits() {
    use ohl_structure_edit::{Handle, StructureFile, links, removal, remove, symmetry};
    let text = "format = \"ohl-structure\"\nversion = 6\nid = \"a\"\nname = \"an arm (invented)\"\n\
        kind = \"lattice\"\n\
        [[material]]\nid = \"steel\"\nelasticity = \"210 GPa\"\nyield = \"355 MPa\"\n\
        [[section]]\nid = \"s\"\nmaterial = \"steel\"\narea = \"20 cm2\"\ni_min = \"50 cm4\"\n\
        [[node]]\nid = \"A\"\npoint = [\"0 m\", \"0 m\", \"9 m\"]\nsupport = \"fixed\"\n\
        [[node]]\nid = \"B\"\npoint = [\"6 m\", \"0 m\", \"9 m\"]\n\
        [[node]]\nid = \"C\"\npoint = [\"12 m\", \"0 m\", \"9 m\"]\nsupport = \"fixed\"\n\
        [[member]]\nid = \"arm\"\nnodes = [\"A\", \"B\"]\nsection = \"s\"\n";
    let mut f = StructureFile::parse(text, None).unwrap();
    assert!(from_cuts(&f.text()).is_empty());
    let named = |v: &[(&str, f64)]| -> Vec<(String, f64)> {
        v.iter().map(|(n, l)| ((*n).to_owned(), *l)).collect()
    };
    let joint = f
        .edit("cut", |doc, t| links::insert_joint(doc, t, "arm", 0.5))
        .unwrap();
    assert!(f.text().contains("version = 42"));
    assert!(!f.text().contains("lk ="), "{}", f.text());
    assert_eq!(from_cuts(&f.text()), named(&[("arm", 6.0), ("arm-2", 6.0)]));
    // The joint of the cut moved along it, then the far end moved out.
    f.edit("move", |doc, t| {
        symmetry::move_joint(doc, t, &joint, [2.0, 0.0, 9.0])
    })
    .unwrap();
    assert_eq!(from_cuts(&f.text()), named(&[("arm", 6.0), ("arm-2", 6.0)]));
    f.edit("move", |doc, t| {
        symmetry::move_joint(doc, t, "B", [8.0, 0.0, 9.0])
    })
    .unwrap();
    assert_eq!(from_cuts(&f.text()), named(&[("arm", 8.0), ("arm-2", 8.0)]));
    // Cut again: three pieces of the one member.
    let second = f
        .edit("cut", |doc, t| links::insert_joint(doc, t, "arm-2", 0.5))
        .unwrap();
    let three = from_cuts(&f.text());
    assert_eq!(three.len(), 3, "{three:?}");
    assert!(three.iter().all(|(_, l)| *l == 8.0), "{three:?}");
    // The last piece's end put on another joint.
    let before = f.text();
    f.edit("end", |doc, _| {
        let m = doc["member"].as_array_of_tables_mut().unwrap();
        let last = m
            .iter_mut()
            .find(|m| {
                m["nodes"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .any(|n| n.as_str() == Some("B"))
            })
            .unwrap();
        let from = last["nodes"][0].as_str().unwrap().to_owned();
        last["nodes"] = toml_edit::value(toml_edit::Array::from_iter([from.as_str(), "C"]));
    });
    assert!(from_cuts(&f.text()).iter().all(|(_, l)| *l == 12.0));
    f.undo().unwrap();
    assert_eq!(f.text(), before);
    // The second joint deleted, with the two pieces that end there: the one
    // left is a member of its own length again.
    f.edit("delete", |doc, t| {
        let r = removal(t, &Handle::Joint(second.clone()));
        remove(doc, &r);
    });
    assert_eq!(from_cuts(&f.text()), named(&[("arm", 2.0)]));
    while f.undo().is_some() {}
    assert_eq!(f.text(), text);
}
