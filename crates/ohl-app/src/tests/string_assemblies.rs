// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Tests: a string's insulator assembly in OHL-Design (2026-12-24).

use super::*;

/// The example line without structure types, T2's string S1 without a
/// weight of its own and naming `assembly`, in a folder of its own: as a
/// line file, or (`project`) as a project of "tester" given the shipped
/// insulators.
fn named(assembly: &str, project: bool) -> model::Model {
    let ex = root().join("examples/synthetic-line");
    let dir = crate::temp_dirs::removed_at_end(std::env::temp_dir().join(format!(
        "ohl-app-assembly-{}-{assembly}",
        std::process::id()
    )));
    std::fs::create_dir_all(&dir).unwrap();
    let mut line = ohl_line::Line::load(&ex.join("synthetic-line.ohl.json")).unwrap();
    let string = &mut line.structures[1].strings[0];
    assert_eq!(string.label, "S1");
    string.weight = 0.0;
    string.insulator = Some(assembly.into());
    let path = dir.join(if project { "p.ohl" } else { "l.ohl.json" });
    std::fs::remove_file(&path).ok();
    if project {
        ohl_session::Session::open(&path)
            .unwrap()
            .import(&line, "tester")
            .unwrap();
    } else {
        std::fs::write(&path, line.to_json()).unwrap();
    }
    let mut m = model::load(
        Sources {
            file: path,
            library: Some(root().join("libraries/cables")),
            insulators: project.then(|| root().join("libraries/insulators")),
            weather: Some(ex.join("weather-cases.ohlwc")),
            point_budget: 0,
            corridor: 60.0,
            user: Some("tester".into()),
            ..Sources::default()
        },
        &|_| {},
    )
    .unwrap();
    m.shown_cases = vec![0];
    m.ensure_solved(0);
    m
}

/// A line file without structure types and without a `Structures` folder
/// beside it has its strings' assemblies too.
#[test]
fn an_assembly_is_read_without_structure_types() {
    let m = named("example-220-i", false);
    assert_eq!(m.line.structures[1].strings[0].weight, 450.0);
    assert!(m.cases[0].failed.is_empty(), "{:?}", m.cases[0].failed);
}

/// An assembly the library does not have (2026-12-24): the project opens,
/// the section on the string is drawn in its place with the reason, every
/// other one is solved; the line is edited as before, and choosing an
/// assembly there is solves the section again.
#[test]
fn a_line_with_a_missing_assembly_opens_and_is_mended() {
    let mut m = named("nowhere", true);
    let missing = |m: &model::Model| -> Vec<String> {
        assert_eq!(
            m.cases[0].shapes.len() + m.cases[0].unsolved.len(),
            m.line.sections.len()
        );
        m.cases[0].unsolved.iter().map(|u| u.0.clone()).collect()
    };
    assert_eq!(missing(&m), ["S1"]);
    let drawn = m.unsolved_drawn("S1", 0).unwrap();
    assert!(drawn.spans.iter().all(|s| s.len() >= 2), "{drawn:?}");
    for word in ["S1", "T2", "nowhere", "Add the assembly"] {
        assert!(drawn.reason.contains(word), "{word}: {}", drawn.reason);
    }
    // Edited elsewhere and at the structure itself.
    let mut p = m.line.structures[1].position;
    p[0] += 1.0;
    let id = "T2".into();
    let command = ohl_session::Command::MoveStructure { id, position: p };
    m.apply("T2 moved", command).unwrap();
    assert_eq!(missing(&m), ["S1"]);
    let mut stored = m.stored_line().unwrap().structures[1].clone();
    assert_eq!(stored.position[0], p[0]);
    stored.strings[0].insulator = Some("example-220-i".into());
    let command = ohl_session::Command::Put {
        kind: ohl_session::Kind::Structure,
        id: "T2".into(),
        value: serde_json::to_value(&stored).unwrap(),
        ord: None,
    };
    m.apply("another assembly", command).unwrap();
    assert!(missing(&m).is_empty(), "{:?}", m.cases[0].unsolved);
    assert_eq!(m.line.structures[1].strings[0].weight, 450.0);
}
