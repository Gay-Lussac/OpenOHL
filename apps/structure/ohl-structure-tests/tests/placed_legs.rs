// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! A placed structure's legs chosen one by one in OHL-Structure (decided
//! 2026-12-13): the line-values file carries them (version 12); the run
//! models them — a portal frame on two fixed feet, foot F2's column 1 m
//! longer: its support 1 m lower, the frame's forces change, said; no legs
//! is the run of before, bit for bit; a type whose model is a separate file
//! cannot take them: its run says NOT ON THE SAFE SIDE (what is left out,
//! why it can be unsafe, what makes it safe).

use std::path::Path;

use ohl_structure_link::{RunInput, SectionAreas, StructureRun, analyse_structure, cases_to_run};
use ohl_structure_loads::{LineValues, PlacedValues, StructureLoadCases, evaluate_with_areas};
use ohl_structures::{LegChoice, LibraryItem, StructureType};
use ohl_structures_fe::default_budget;
#[path = "../../../../tools/test_temp_dirs.rs"]
mod temp_dirs;

/// The type's head: a point at the top, a pull across, a set of leg
/// extensions.
const HEAD: &str = r#"
format = "ohl-structure"
version = 40
id = "portal"
name = "portal"
kind = "other"

[[point]]
label = "A1"
node = "T1"

[[leg_extension]]
name = "0"
dz = "0 m"

[[leg_extension]]
name = "+1"
dz = "1 m"

[[load_case]]
name = "pull"
self_weight = 0

[[load_case.load]]
value = "10 kN"
direction = "x"
points = ["A1"]
"#;

/// The joints of a 6 m by 6 m portal on two fixed feet.
const JOINTS: &str = r#"
[[node]]
id = "F1"
point = ["0 m", "0 m", "0 m"]
support = "fixed"

[[node]]
id = "F2"
point = ["6 m", "0 m", "0 m"]
support = "fixed"

[[node]]
id = "T1"
point = ["0 m", "0 m", "6 m"]

[[node]]
id = "T2"
point = ["6 m", "0 m", "6 m"]

"#;

/// Its members: tubes.
const MEMBERS: &str = r#"
[[member]]
id = "c1"
nodes = ["F1", "T1"]
section = "CHS"
kind = "frame"

[[member]]
id = "c2"
nodes = ["F2", "T2"]
section = "CHS"
kind = "frame"

[[member]]
id = "b"
nodes = ["T1", "T2"]
section = "CHS"
kind = "frame"
"#;

const TUBE: &str = "[[material]]\nid = \"steel\"\nelasticity = \"210 GPa\"\n\
    density = \"7850 kg/m3\"\nyield = \"355 MPa\"\n\
    [[section]]\nid = \"CHS\"\nshape = \"circular_hollow\"\nmaterial = \"steel\"\n\
    d = \"200 mm\"\nt = \"10 mm\"\n";

/// The run of type text `text` (its folder `dir`) with legs `legs`.
fn try_run(
    text: &str,
    dir: Option<&Path>,
    legs: Option<&LegChoice>,
) -> Result<StructureRun, String> {
    let lib = ohl_sections::SectionLibrary::parse(TUBE).unwrap();
    let t = StructureType::parse(Path::new("portal.ohls"), text).unwrap();
    let recipes = StructureLoadCases::from_structure(&t).unwrap();
    let areas = SectionAreas::new(&t, text, None, &lib);
    let table = evaluate_with_areas(&recipes, &t, &LineValues::default(), &areas);
    let cases = cases_to_run(&table, &recipes, None);
    analyse_structure(
        &RunInput {
            structure: &t,
            text,
            dir,
            sections: &lib,
            table: &table,
            recipes: &recipes,
            cases: &cases,
            extension: None,
            bolts: None,
            feet: None,
            legs,
        },
        &default_budget(),
    )
}

fn run(text: &str, dir: Option<&Path>, legs: Option<&LegChoice>) -> StructureRun {
    try_run(text, dir, legs).unwrap()
}

/// The run's cases as text, their solve times left out.
fn cases(r: &StructureRun) -> String {
    let text = format!("{:?}", r.cases);
    let mut out = String::new();
    let mut rest = text.as_str();
    while let Some(k) = rest.find("took: ") {
        out.push_str(&rest[..k]);
        rest = &rest[k..];
        rest = rest.find(", ").map_or("", |e| &rest[e + 2..]);
    }
    out.push_str(rest);
    out
}

fn f2_longer() -> LegChoice {
    [("F2".to_owned(), "+1".to_owned())].into()
}

#[test]
fn the_line_values_carry_the_legs() {
    let mut v = PlacedValues::pending("T2", "line", "portal", "");
    assert!(v.needed_version() < 12);
    v.legs = f2_longer();
    let v = v.at_needed_version();
    assert_eq!(v.version, 12);
    let back = PlacedValues::parse(&v.to_json()).unwrap();
    assert_eq!(back.legs, v.legs);
    assert_eq!(v.legs_note().as_deref(), Some("leg F2 +1"));
}

#[test]
fn the_run_models_the_legs_chosen() {
    let text = format!("{HEAD}{JOINTS}{MEMBERS}");
    let plain = run(&text, None, None);
    // No legs chosen (none or empty): the run of before, bit for bit.
    let empty = run(&text, None, Some(&LegChoice::new()));
    assert_eq!(cases(&plain), cases(&empty));
    assert_eq!(plain.notes, empty.notes);
    let legs = f2_longer();
    let longer = run(&text, None, Some(&legs));
    assert!(
        longer
            .notes
            .iter()
            .any(|n| n.contains("legs chosen one by one in the line: leg F2 +1 — modelled")),
        "{:?}",
        longer.notes
    );
    let a = plain.cases[0].fe.as_ref().unwrap().as_ref().unwrap();
    let b = longer.cases[0].fe.as_ref().unwrap().as_ref().unwrap();
    // The longer column is softer: the pull goes more to the other one.
    let across = |c: &ohl_structure_link::CaseResult, id: &str| {
        let r = c.reactions.iter().find(|r| r.joint == id).unwrap();
        r.force[0].abs()
    };
    assert!(
        across(b, "F1") > across(a, "F1") + 1.0,
        "{:?} {:?}",
        a.reactions,
        b.reactions
    );
    assert!(across(b, "F2") < across(a, "F2") - 1.0);
    // A leg extension the type does not hold: the run refused, named.
    let bad: LegChoice = [("F2".to_owned(), "+9".to_owned())].into();
    let e = try_run(&text, None, Some(&bad)).unwrap_err();
    assert!(e.contains("+9"), "{e}");
}

#[test]
fn a_separate_model_file_says_the_legs_are_left_out() {
    let dir = crate::temp_dirs::removed_at_end(
        std::env::temp_dir().join(format!("ohl-structure-legs-{}", std::process::id())),
    );
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(
        dir.join("portal.ohlfe"),
        format!(
            "format = \"ohl-structure-model\"\nversion = 4\nname = \"portal\"\n{JOINTS}{MEMBERS}"
        ),
    )
    .unwrap();
    // The type names the model file; its joints for the points, no
    // members of its own.
    let text = format!(
        "{}{JOINTS}",
        HEAD.replacen(
            "kind = \"other\"\n",
            "kind = \"other\"\nmodel = \"portal.ohlfe\"\n",
            1,
        )
    );
    let legs = f2_longer();
    let r = run(&text, Some(&dir), Some(&legs));
    let n = r
        .notes
        .iter()
        .find(|n| n.starts_with("NOT ON THE SAFE SIDE: the legs chosen one by one (leg F2 +1)"))
        .unwrap_or_else(|| panic!("{:?}", r.notes));
    for words in ["Left out", "Why it can be unsafe", "What makes it safe"] {
        assert!(n.contains(words), "{n}");
    }
    // Solved as written: the forces of the run without legs.
    let plain = run(&text, Some(&dir), None);
    assert_eq!(cases(&plain), cases(&r));
    std::fs::remove_dir_all(&dir).ok();
}

/// OHL-Structure's 3D view draws the placed structure's legs as its
/// Results solve them (O30.4, 2026-12-13): every joint of the view's
/// geometry where the run's model has it — foot F2 1 m lower — and
/// without legs the geometry of before.
#[test]
fn the_view_draws_the_legs_the_run_models() {
    use ohl_structure_edit::geometry::{geometry_placed, geometry_with};
    let text = format!("{HEAD}{JOINTS}{MEMBERS}");
    let t = StructureType::parse(Path::new("portal.ohls"), &text).unwrap();
    let insulators = ohl_structures::InsulatorLibrary::default();
    let lib = ohl_sections::SectionLibrary::parse(TUBE).unwrap();
    let legs = f2_longer();
    let g = geometry_placed(&t, &insulators, None, &legs);
    let model = ohl_structures_fe::model::Model::from_structure_type_placed(
        &text,
        &lib,
        &ohl_structures::bolts::BoltLibrary::default(),
        None,
        &legs,
    )
    .unwrap();
    for n in &model.nodes {
        let j = g.joints.iter().find(|j| j.0 == n.id).unwrap();
        assert!(
            (0..3).all(|k| (j.1[k] - n.point[k]).abs() < 1e-9),
            "{} {:?} {:?}",
            n.id,
            j.1,
            n.point
        );
    }
    let f2 = g.joints.iter().find(|j| j.0 == "F2").unwrap();
    assert!((f2.1[2] + 1.0).abs() < 1e-9, "{f2:?}");
    assert_eq!(
        format!(
            "{:?}",
            geometry_placed(&t, &insulators, None, &LegChoice::new())
        ),
        format!("{:?}", geometry_with(&t, &insulators, None))
    );
}
