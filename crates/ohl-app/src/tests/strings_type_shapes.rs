// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The shapes of a string (what the internal clearances measure to) when it
//! is changed in the strings window or the Strings table: those its
//! structure type gives it, and its own when it is renamed (2026-12-27).
//! Every value INVENTED.

use super::strings_deleted_assembly::{assemblies, on_assemblies, project};
use super::strings_given_here::{applied, opened};
use super::types_drawings::typed_project_edited;
use super::*;

use crate::tables::{TableKind, TablePage};

/// The typed example, the string S1 of its type of T2 with a horn.
fn horned(name: &str) -> model::Model {
    horned_with(name, |_| {})
}

/// The same, its line changed first by `line`.
fn horned_with(name: &str, line: impl FnOnce(&mut ohl_line::Line)) -> model::Model {
    let horn = |dir: &std::path::Path| {
        let p = dir.join("type-02.ohls");
        let text = std::fs::read_to_string(&p).unwrap();
        let string = "label = \"S1\"\ntop = \"A1\"\nwire = \"W1\"\nlength = \"3.500 m\"\nweight = \"900.0 N\"\n";
        assert_eq!(text.matches(string).count(), 1);
        let horn = "[[string.shape]]\nname = \"horn\"\nkind = \"sphere\"\n\
            state = \"electrified\"\nat_fraction = 1.0\ndiameter = \"0.3 m\"\n";
        std::fs::write(&p, text.replacen(string, &format!("{string}{horn}"), 1)).unwrap();
    };
    typed_project_edited(name, horn, line)
}

/// The shapes of string `label` of `structure`, `line` resolved.
fn shapes(
    m: &model::Model,
    line: &ohl_line::Line,
    structure: &str,
    label: &str,
) -> Vec<ohl_structures::StringShape> {
    let (types, library) = m.types.as_ref().unwrap();
    let line = line.resolve(types, library).unwrap();
    let s = line.structure(structure).unwrap();
    s.string(label).unwrap().shapes.clone()
}

/// Apply in the strings window of a typed structure: the string becomes the
/// structure's own, with the shapes its type gives it.
#[test]
fn the_strings_window_keeps_the_shapes_of_a_types_string() {
    let m = horned("type-shapes-window");
    let was = m
        .line
        .structure("T2")
        .unwrap()
        .string("S1")
        .unwrap()
        .shapes
        .clone();
    assert_eq!(was.len(), 1);
    let (mut f, k) = opened(&m, "T2", "S1");
    f.strings[k].description = "changed".into();
    let line = applied(&m, f);
    assert_eq!(
        line.structure("T2")
            .unwrap()
            .string("S1")
            .unwrap()
            .description,
        "changed"
    );
    assert_eq!(shapes(&m, &line, "T2", "S1"), was);
}

/// The same in the Strings table.
#[test]
fn the_strings_table_keeps_the_shapes_of_a_types_string() {
    let m = horned("type-shapes-table");
    let was = m
        .line
        .structure("T2")
        .unwrap()
        .string("S1")
        .unwrap()
        .shapes
        .clone();
    let k = TableKind::Strings;
    let mut page = TablePage::default();
    let row = page.edits.entry("T2\tS1".into()).or_default();
    row.insert(k.column("description"), "changed".into());
    let changes = k.changes(&m, 0, &k.rows(&m, 0), &page).unwrap();
    let mut line = m.stored_line().unwrap().clone();
    for (_, c) in changes.commands {
        let ohl_session::Command::Put { id, value, .. } = c else {
            panic!("not a structure");
        };
        *line.structures.iter_mut().find(|x| x.id == id).unwrap() =
            serde_json::from_value(value).unwrap();
    }
    assert_eq!(shapes(&m, &line, "T2", "S1"), was);
}

/// A string renamed in the window keeps its own shapes.
#[test]
fn a_string_renamed_in_the_window_keeps_its_own_shapes() {
    let m = project("shapes-renamed", &assemblies(), on_assemblies);
    let was = m
        .line
        .structure("T2")
        .unwrap()
        .string("S11")
        .unwrap()
        .shapes
        .clone();
    assert_eq!(was.len(), 1);
    let (mut f, k) = opened(&m, "T2", "S11");
    f.strings[k].label = "P11".into();
    let line = applied(&m, f);
    assert!(line.structure("T2").unwrap().string("S11").is_none());
    assert_eq!(shapes(&m, &line, "T2", "P11"), was);
}

/// A line saved with a string that lost its type's shapes: said where the
/// internal clearances are run; on the type's own strings nothing is.
#[test]
fn the_internal_clearances_say_a_string_without_its_types_shapes() {
    let run = |m: &model::Model| {
        let case = m.cases[0].case.name.clone();
        let mut w: crate::internal_clearances::InternalClearancesWindow =
            crate::check_ui::with_rules(vec![ohl_clearance::internal::InternalRule {
                cases: vec![case],
                distance: ohl_clearance::rules::Requirement::Fixed(0.5),
                ..ohl_clearance::internal::InternalRule::blank("invented")
            }]);
        w.start(m, &egui::Context::default());
        super::worked_fields::wait(&mut w.job);
        let notes = w.job.result.take().unwrap().unwrap().report.notes;
        let lost = |n: &String| n.contains("without the shapes structure type type-02 gives them");
        notes.into_iter().filter(lost).collect::<Vec<_>>()
    };
    assert!(run(&horned("type-shapes-kept")).is_empty());
    let m = horned_with("type-shapes-lost", |line| {
        let s = line.structures.iter_mut().find(|s| s.id == "T2").unwrap();
        let [x, y, z] = s.position;
        s.wires.push(ohl_line::WirePoint {
            description: String::new(),
            label: "W1".into(),
            position: [x, y, z + 26.5],
            set: Some(1),
            weight: 0.0,
        });
        s.strings.push(ohl_line::InsulatorString {
            label: "S1".into(),
            top: "A1".into(),
            wire: "W1".into(),
            length: 3.5,
            weight: 900.0,
            ..Default::default()
        });
    });
    let said = run(&m);
    assert_eq!(said.len(), 1, "{said:?}");
    assert!(
        said[0].starts_with("NOT ON THE SAFE SIDE: T2: 1 string(s)")
            && said[0].contains("S1 (horn)"),
        "{said:?}"
    );
}
