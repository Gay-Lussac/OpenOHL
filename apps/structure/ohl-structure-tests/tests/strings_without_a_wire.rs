// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! A string without a wire, a counterweight on a wire point fixed to the
//! structure and the string of a removed conductor go from the line to the
//! structure's load table (2026-12-27; before, nothing of them was sent).

use std::path::{Path, PathBuf};

use ohl_line::Line;
use ohl_loads::{LoadCase, RemovedWire};
use ohl_structure_link::{library_recipes, line_values};
use ohl_structure_loads::evaluate;
use ohl_structures::{LibraryItem, StructureLibrary, StructureType};

fn ex() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../examples/synthetic-line")
}

/// The pole type-05 with a string of 5 kN and, below it, a counterweight of
/// 3 kN on a wire point fixed to the pole, 2 m from its axis.
const MORE: &str = r#"
[[point]]
label = "A2"
point = ["2 m", "0 m", "26 m"]
[[wire]]
label = "W2"
[[string]]
label = "S2"
top = "A2"
wire = "W2"
length = "3.5 m"
weight = "5000 N"
[[wire]]
label = "W3"
point = ["2 m", "0 m", "20 m"]
weight = "3000 N"
"#;

#[test]
fn they_reach_the_structures_load_table() {
    let all = StructureLibrary::load_dir(&ex().join("Structures")).unwrap();
    let mut types = StructureLibrary::default();
    let mut pole = None;
    for t in all.iter() {
        let path = all.path(&t.id).unwrap();
        let mut t = t.clone();
        if t.id == "type-05" {
            let text = std::fs::read_to_string(path).unwrap() + MORE;
            t = StructureType::parse(path, &text).unwrap();
            pole = Some(t.clone());
        }
        types.insert(path, t).unwrap();
    }
    let pole = pole.unwrap();
    let mut line = Line::load(&ex().join("synthetic-line-typed.ohl.json"))
        .unwrap()
        .resolve(&types, &ohl_structures::InsulatorLibrary::default())
        .unwrap();
    line.creep_stretch.creep_case = Some("everyday".into());
    let library = ohl_cables::Library::load(&ex().join("../../libraries/cables")).unwrap();
    let weather = ohl_weather::WeatherCases::load(&ex().join("weather-cases.ohlwc"))
        .unwrap()
        .cases;
    // The case without the conductor first: the points' sets come from the
    // other one.
    let mut without = LoadCase::from_weather("everyday");
    without.name = "S3 not strung".into();
    without.vertical = 1.3;
    without.removed = vec![RemovedWire {
        section: "S3".into(),
        set: None,
    }];
    let mut everyday = LoadCase::from_weather("everyday");
    everyday.name = "everyday".into();
    let cases = [without, everyday];
    let budget = ohl_wirefe::default_fe_budget();
    let loads = ohl_loads::structure_loads(&line, &library, &weather, &cases, &budget).unwrap();
    let values = line_values(&loads, &line, "T6");
    let sets = |label: &str| {
        let p = values.points.iter().find(|p| p.label == label);
        p.unwrap_or_else(|| panic!("{label}: {:?}", values.points))
            .sets
            .clone()
    };
    assert_eq!(
        (sets("A1"), sets("A2"), sets("W3")),
        (vec![1], vec![], vec![])
    );

    let recipes = library_recipes(&loads, &weather, &line, "T6");
    let table = evaluate(&recipes, &pole, &values);
    let down = |case: &str, label: &str| {
        let rows: Vec<_> = table.case(case).filter(|r| r.label == label).collect();
        assert!(
            !rows.is_empty() && rows.iter().all(|r| r.missing.is_none()),
            "{case} {label}: {rows:?}"
        );
        rows.iter().map(|r| r.force[2]).sum::<f64>()
    };
    let near = |a: f64, b: f64| (a - b).abs() < 1e-6;
    for (case, factor) in [("S3 not strung", 1.3), ("everyday", 1.0)] {
        assert!(near(down(case, "A2"), 5000.0 * factor));
        assert!(near(down(case, "W3"), 3000.0 * factor));
    }
    // The string S1 weighs 900 N.
    assert!(near(down("S3 not strung", "A1"), 1.3 * 900.0));
    assert!(down("everyday", "A1") > 5000.0);

    // A table naming sets takes the points carrying them only (the guide's
    // `sets`): none of these two, said in the theory.
    let mut of_set = recipes.clone();
    of_set.iter_mut().for_each(|r| r.line[0].sets = vec![1]);
    let table = evaluate(&of_set, &pole, &values);
    let labels: Vec<&str> = (table.case("everyday").map(|r| r.label.as_str()))
        .filter(|l| ["A1", "A2", "W3"].contains(l))
        .collect();
    assert_eq!(labels, ["A1"]);
}
