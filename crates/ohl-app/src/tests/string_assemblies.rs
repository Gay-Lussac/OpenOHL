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
