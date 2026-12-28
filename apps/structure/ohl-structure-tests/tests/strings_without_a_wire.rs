// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! A string without a wire, a counterweight on a wire point fixed to the
//! structure and the string of a removed conductor go from the line to the
//! structure's load table (2026-12-27; before, nothing of them was sent).

use std::path::{Path, PathBuf};

use ohl_line::route_libraries::{RouteLibraries, RouteLibrary};
use ohl_line::{JumperClamp, Line};
use ohl_loads::{LoadCase, RemovedWire};
use ohl_structure_link::{
    library_recipes, line_values, placed_values_with, structure_case_loads, structure_cases,
};
use ohl_structure_loads::{LineForces, LoadTable, evaluate};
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

    // In a case whose line forces name sets, as those a design code's plugin
    // makes, each once too, with that table's factor (2026-12-27).
    let mut of_set = recipes.clone();
    for r in &mut of_set {
        r.line[0].sets = vec![1];
    }
    let named = evaluate(&of_set, &pole, &values);
    let at = |t: &LoadTable, label: &str| {
        let rows: Vec<_> = (t.rows.iter())
            .filter(|r| r.label == label)
            .map(|r| (r.case.clone(), r.force))
            .collect();
        rows
    };
    for label in ["A1", "A2", "W3"] {
        assert_eq!(at(&named, label), at(&table, label), "{label}");
        assert_eq!(at(&named, label).len(), 2, "{label}");
    }
}

/// The string of a jumper's support clamp, at a point of its own on T3: in a
/// case that names the wires' sets, once, as in the line's own case.
#[test]
fn a_jumpers_support_string_too() {
    let types = StructureLibrary::load_dir(&ex().join("Structures")).unwrap();
    let path = types.path("type-03").unwrap();
    // (Where it is matters to the line only.)
    let text = std::fs::read_to_string(path).unwrap()
        + "\n[[point]]\nlabel = \"A9\"\npoint = [\"2 m\", \"0 m\", \"27 m\"]\n\
           [[wire]]\nlabel = \"W9\"\n[[string]]\nlabel = \"S9\"\ntop = \"A9\"\n\
           wire = \"W9\"\nlength = \"2 m\"\nweight = \"400 N\"\n";
    let with = StructureType::parse(path, &text).unwrap();
    let mut line = Line::load(&ex().join("synthetic-line-typed.ohl.json"))
        .unwrap()
        .resolve(&types, &ohl_structures::InsulatorLibrary::default())
        .unwrap();
    line.creep_stretch.creep_case = Some("everyday".into());
    // Its clamp half way between the jumper's ends, 1 m below them.
    let t3 = line.structures.iter_mut().find(|s| s.id == "T3").unwrap();
    let [a, b] = [1, 2].map(|set| t3.wire_at_set(set).unwrap().position);
    let clamp = [
        (a[0] + b[0]) / 2.0,
        (a[1] + b[1]) / 2.0,
        a[2].min(b[2]) - 1.0,
    ];
    let mut point = t3.point("A1").unwrap().clone();
    (point.label, point.position) = ("A9".into(), [clamp[0], clamp[1], clamp[2] + 2.0]);
    let mut wire = t3.wire_at_set(1).unwrap().clone();
    (wire.label, wire.position) = ("W9".into(), clamp);
    (wire.set, wire.weight) = (None, 0.0);
    let mut string = t3.strings.iter().find(|s| s.top == "A1").unwrap().clone();
    (string.label, string.top, string.wire) = ("S9".into(), "A9".into(), "W9".into());
    string.weight = 400.0;
    t3.points.push(point);
    t3.wires.push(wire);
    t3.strings.push(string);
    // (With clamps on it a jumper has a length, not a sag; long enough for
    // the ends as solved, further apart than drawn.)
    let [dx, dy, dz] = [0, 1, 2].map(|k| b[k] - a[k]);
    line.jumpers[0].sag = None;
    line.jumpers[0].length = Some(1.1 * (dx * dx + dy * dy + dz * dz).sqrt() + 4.5);
    line.jumpers[0].set_supports(vec![JumperClamp::new("W9", 0.5)]);
    line.validate().unwrap();

    let library = ohl_cables::Library::load(&ex().join("../../libraries/cables")).unwrap();
    let weather = ohl_weather::WeatherCases::load(&ex().join("weather-cases.ohlwc"))
        .unwrap()
        .cases;
    let mut everyday = LoadCase::from_weather("everyday");
    (everyday.name, everyday.vertical) = ("everyday".into(), 1.3);
    let budget = ohl_wirefe::default_fe_budget();
    let loads = ohl_loads::structure_loads(&line, &library, &weather, &[everyday.clone()], &budget)
        .unwrap();
    assert!(loads[0].failed.is_empty(), "{:?}", loads[0].failed);
    let values = line_values(&loads, &line, "T3");
    let mut recipes = library_recipes(&loads, &weather, &line, "T3");
    let whole = evaluate(&recipes, &with, &values);
    // One table for each of its sets.
    let one = recipes[0].line[0].clone();
    recipes[0].line = [1, 2, 11]
        .map(|set| LineForces {
            sets: vec![set],
            ..one.clone()
        })
        .into();
    let named = evaluate(&recipes, &with, &values);
    let at_a9 = |t: &LoadTable| {
        let rows: Vec<_> = t.rows.iter().filter(|r| r.label == "A9").collect();
        assert!(rows.len() == 1 && rows[0].missing.is_none(), "{rows:?}");
        rows[0].force
    };
    // More than its own 400 N: a part of the jumper hangs on it.
    assert!(at_a9(&named)[2] > 1.3 * 450.0, "{:?}", at_a9(&named));
    assert_eq!(at_a9(&named), at_a9(&whole));
    assert!(ohl_structure_loads::bare_notes(&named, &recipes[0].name).is_empty());

    // The branch (set 2) not strung yet: nor its jumper, its string alone.
    // The jumper's part at the clamp of set 1 is in one sum there, and said.
    let all = structure_case_loads(
        &line,
        &library,
        structure_cases(&weather, &[everyday]),
        &budget,
    )
    .unwrap();
    let placed = placed_values_with(&all, &line, "T3", "synthetic");
    let a9 = placed.values.points.iter().find(|p| p.label == "A9");
    assert_eq!(a9.unwrap().jumpers, [[1, 2]]);
    recipes[0].line.remove(1);
    let stage = evaluate(&recipes, &with, &placed.values);
    let down = at_a9(&stage)[2];
    assert!((down - 1.3 * 400.0).abs() < 1e-6, "{down}");
    let said = ohl_structure_loads::bare_notes(&stage, &recipes[0].name);
    // (And that nobody said whether the strings of set 2 hang already.)
    assert!(said.len() == 2 && said[1].contains(" at A1:"), "{said:?}");
}

/// T4 on two routes whose library sets hold another version of its type, the
/// strings of 900 N in one and of 5 kN in the other: the case under each set
/// has the strings of the tower's version there, so that a stage is checked
/// with both.
#[test]
fn routes_with_other_versions_of_a_type_send_their_own_strings() {
    const OTHER: &str = "type-02__other1";
    let all = StructureLibrary::load_dir(&ex().join("Structures")).unwrap();
    let mut types = StructureLibrary::default();
    for t in all.iter() {
        types.insert(all.path(&t.id).unwrap(), t.clone()).unwrap();
    }
    let path = all.path("type-02").unwrap();
    let text = std::fs::read_to_string(path).unwrap();
    assert_eq!(text.matches("weight = \"900.0 N\"").count(), 2);
    let text = text
        .replace("weight = \"900.0 N\"", "weight = \"5000 N\"")
        .replace("id = \"type-02\"", &format!("id = \"{OTHER}\""));
    let at = path.with_file_name(format!("{OTHER}.ohls"));
    let other = StructureType::parse(&at, &text).unwrap();
    types.insert(&at, other).unwrap();
    let mut line = Line::load(&ex().join("synthetic-line-typed.ohl.json")).unwrap();
    let t4 = line.structures.iter_mut().find(|s| s.id == "T4").unwrap();
    t4.routes = vec!["main".into(), "branch".into()];
    line.creep_stretch.creep_case = Some("everyday".into());
    line.route_libraries = std::sync::Arc::new(RouteLibraries {
        sets: vec![RouteLibrary {
            routes: vec!["branch".into()],
            entries: [(
                "structures".into(),
                [("type-02".into(), OTHER.into())].into(),
            )]
            .into(),
            words: String::new(),
        }],
        ..RouteLibraries::default()
    });
    let line = line
        .resolve(&types, &ohl_structures::InsulatorLibrary::default())
        .unwrap();
    assert!(line.has_route_parameters());
    let library = ohl_cables::Library::load(&ex().join("../../libraries/cables")).unwrap();
    let weather = ohl_weather::WeatherCases::load(&ex().join("weather-cases.ohlwc"))
        .unwrap()
        .cases;
    let mut everyday = LoadCase::from_weather("everyday");
    everyday.name = "everyday".into();
    let budget = ohl_wirefe::default_fe_budget();
    let cases = structure_cases(&weather, &[everyday]);
    let sent = structure_case_loads(&line, &library, cases, &budget).unwrap();
    let v = placed_values_with(&sent, &line, "T4", "synthetic");
    let down = |case: &str| {
        let of = (v.values.strings_alone.iter()).find(|s| s.case == case && s.point == "A11");
        of.unwrap_or_else(|| panic!("{case}: {:?}", v.values.strings_alone))
            .force[2]
    };
    // The tower as drawn (its first other version), then under each set.
    let sent: Vec<(&str, i64)> = (v.cases.iter())
        .map(|c| (c.as_str(), down(c).round() as i64))
        .collect();
    let expected = [
        ("everyday", 5000),
        ("everyday, under the line's parameters", 900),
        ("everyday, under route branch's library set", 5000),
    ];
    assert_eq!(sent, expected);
    // Where the wire hangs its section's own version counts, in every case.
    let whole = |case: &str| {
        let vertical = ohl_structure_loads::LineQuantity::Vertical;
        v.values.get(case, "A11", &[11], vertical).unwrap()
    };
    for c in &v.cases {
        assert!((whole(c) - whole("everyday")).abs() < 1e-6, "{c}");
    }
}

/// Two routes that differ in their criteria only, the towers T1 to T5 of one
/// type each on both: every case, under each route's parameters and in every
/// combination, has the strings that hang without a wire; a building stage made
/// from it (one circuit's wires strung) takes them at the other circuit's
/// points and the strung wires' forces of that route's parameters.
#[test]
fn routes_with_other_criteria_send_their_stages_forces() {
    let types = StructureLibrary::load_dir(&ex().join("Structures")).unwrap();
    let mut line = Line::load(&ex().join("synthetic-line-typed.ohl.json"))
        .unwrap()
        .resolve(&types, &ohl_structures::InsulatorLibrary::default())
        .unwrap();
    line.creep_stretch.creep_case = Some("oblique".into());
    for s in &mut line.structures {
        s.routes = match s.id.as_str() {
            "T6" | "T7" => vec!["branch".into()],
            _ => vec!["main".into(), "branch".into()],
        };
    }
    let mut p = line.parameters();
    p.solver.wind.law = ohl_weather::ObliqueLaw::CrossFlow;
    p.solver.jumper_loads = ohl_line::JumperLoads::Pull;
    p.defaults.insulator_stiffness *= 0.5;
    p.defaults.jumper_stiffness_factor *= 0.2;
    let branch = line.routes.iter_mut().find(|r| r.id == "branch").unwrap();
    branch.parameters = Some(p.clone());
    let library = ohl_cables::Library::load(&ex().join("../../libraries/cables")).unwrap();
    let weather = ohl_weather::WeatherCases::parse(
        "[[case]]\nname = \"oblique\"\ntemperature = \"15 °C\"\nwind_pressure = \"800 Pa\"\n\
         wind_direction = 45\n",
    )
    .unwrap()
    .cases;
    let case = LoadCase {
        name: "storm".into(),
        vertical: 1.3,
        ..LoadCase::from_weather("oblique")
    };
    let budget = ohl_wirefe::default_fe_budget();
    let of = |line: &Line, structure: &str| {
        let cases = structure_cases(&weather, std::slice::from_ref(&case));
        let sent = structure_case_loads(line, &library, cases, &budget).unwrap();
        assert!(sent.library_failed.is_empty(), "{:?}", sent.library_failed);
        placed_values_with(&sent, line, structure, "synthetic")
    };
    // The case made from the line's `name` with the wires of set 1 alone.
    let stage = |v: &ohl_structure_loads::PlacedValues, name: &str| {
        let mut r = (v.library_cases.iter().find(|c| c.name == name))
            .unwrap_or_else(|| panic!("{name}: {:?}", v.cases))
            .clone();
        for l in &mut r.line {
            l.sets = vec![1];
        }
        r.name = "stage".into();
        let t = types.get(&v.structure_type).unwrap();
        // (Without the wind on its members, whose model is not given here.)
        let mut rows = evaluate(&[r], t, &v.values).rows;
        rows.retain(|r| !r.label.is_empty());
        assert!(rows.iter().all(|r| r.missing.is_none()), "{name}: {rows:?}");
        rows.into_iter()
            .map(|r| (r.label, r.force))
            .collect::<Vec<_>>()
    };
    let near = |a: &[(String, [f64; 3])], b: &[(String, [f64; 3])]| {
        a.len() == b.len()
            && (a.iter().zip(b))
                .all(|(a, b)| a.0 == b.0 && (0..3).all(|k| (a.1[k] - b.1[k]).abs() < 1e-3))
    };
    let under = "storm, under route branch's parameters";
    let (own, alone) = (
        line.with_parameters(&line.parameters()),
        line.with_parameters(&p),
    );
    for structure in ["T2", "T3", "T4"] {
        let v = of(&line, structure);
        let t = types.get(&v.structure_type).unwrap();
        assert!(v.cases.len() >= 2, "{structure}: {:?}", v.cases);
        println!("{structure}: {:?}", v.cases);
        for name in &v.cases {
            for x in t.points.iter() {
                let known =
                    (v.values.strings_alone.iter()).any(|s| s.case == *name && s.point == x.label);
                let loaded = v
                    .values
                    .values
                    .iter()
                    .any(|y| y.case == *name && y.point.as_deref() == Some(x.label.as_str()));
                assert!(known || !loaded, "{structure} {name} {}", x.label);
            }
        }
        // As the line with these parameters on every route.
        let (first, second) = (of(&own, structure), of(&alone, structure));
        let [a, b, x, y] = [
            stage(&v, "storm"),
            stage(&first, "storm"),
            stage(&v, under),
            stage(&second, "storm"),
        ];
        println!("{structure}: {a:.0?}\n{x:.0?}");
        assert!(near(&a, &b), "{structure}: {a:.1?}\n{b:.1?}");
        assert!(near(&x, &y), "{structure}: {x:.1?}\n{y:.1?}");
        assert!(!near(&a, &x), "{structure}: the sets give the same");
    }
}
