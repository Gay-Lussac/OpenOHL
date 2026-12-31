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

/// [`horned`], its T2 saved with a string S1 of its own that lost the horn.
fn lost(name: &str) -> model::Model {
    horned_with(name, |line| {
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
            weight: 912.0,
            ..Default::default()
        });
    })
}

/// The window's rule: 0.5 m in the first weather case.
fn rule(m: &model::Model) -> ohl_clearance::internal::InternalRule {
    ohl_clearance::internal::InternalRule {
        cases: vec![m.cases[0].case.name.clone()],
        distance: ohl_clearance::rules::Requirement::Fixed(0.5),
        ..ohl_clearance::internal::InternalRule::blank("invented")
    }
}

/// The notes on lost shapes among `notes`.
fn of_shapes(notes: &[String]) -> Vec<String> {
    let lost = |n: &&String| n.contains("without the shapes structure type type-02 gives them");
    notes.iter().filter(lost).cloned().collect()
}

/// A line saved with a string that lost its type's shapes: said where the
/// internal clearances are run; on the type's own strings nothing is.
#[test]
fn the_internal_clearances_say_a_string_without_its_types_shapes() {
    let run = |m: &model::Model| {
        let mut w: crate::internal_clearances::InternalClearancesWindow =
            crate::check_ui::with_rules(vec![rule(m)]);
        w.start(m, &egui::Context::default());
        super::worked_fields::wait(&mut w.job);
        of_shapes(&w.job.result.take().unwrap().unwrap().report.notes)
    };
    assert!(run(&horned("type-shapes-kept")).is_empty());
    let said = run(&lost("type-shapes-lost"));
    assert_eq!(said.len(), 1, "{said:?}");
    assert!(
        said[0].starts_with("NOT ON THE SAFE SIDE: T2: 1 string(s)")
            && said[0].contains("S1 (horn)")
            && said[0].contains("To make it safe: the button Take the type's shapes back"),
        "{said:?}"
    );
}

/// Runs the window's check in `h`: the notes on lost shapes.
fn checked(h: &mut Harness<'_, App>) -> Vec<String> {
    let ctx = h.ctx.clone();
    let r = h.state_mut().ready().unwrap();
    r.internal_clearances.show(&r.model);
    r.internal_clearances.rules = vec![rule(&r.model)];
    // (A run keeps the result before it until it is done.)
    r.internal_clearances.job.result = None;
    r.internal_clearances.start(&r.model, &ctx);
    super::worked_fields::wait(&mut r.internal_clearances.job);
    let Some(Ok(done)) = &r.internal_clearances.job.result else {
        panic!("no result");
    };
    let said = of_shapes(&done.report.notes);
    h.run_steps(6);
    said
}

const BUTTON: &str = "Take the type's shapes back (1 string(s))";

/// The button beside the note: the string named gets the shapes its type
/// gives it, nothing else of the line changes, one undo takes it back; on a
/// route not worked on it is refused as any edit is.
#[test]
fn the_types_shapes_are_taken_back_with_a_button() {
    let mut h = Harness::builder()
        .with_size(egui::vec2(1500.0, 1000.0))
        .build_eframe(|_| App::with_model(lost("type-shapes-back"), None));
    h.run();
    assert_eq!(checked(&mut h).len(), 1);
    let stored = |h: &mut Harness<'_, App>| {
        let r = h.state_mut().ready().unwrap();
        r.model.stored_line().unwrap().clone()
    };
    let before = stored(&mut h);

    // The string's route not worked on: nothing changes.
    let tick = |h: &mut Harness<'_, App>, id: &str| {
        let r = h.state_mut().ready().unwrap();
        r.model.tick_routes(&[id.to_owned()].into()).unwrap();
        h.run_steps(4);
    };
    tick(&mut h, "branch");
    h.get_by_label(BUTTON).click();
    h.run_steps(4);
    let r = h.state_mut().ready().unwrap();
    assert!(r.status.as_ref().unwrap().1, "{:?}", r.status);
    r.model.route_asked = None;
    assert_eq!(stored(&mut h), before);
    tick(&mut h, "main");

    h.get_by_label(BUTTON).click();
    h.run_steps(4);
    let after = stored(&mut h);
    let mut wanted = before.clone();
    let s = wanted.structures.iter_mut().find(|s| s.id == "T2").unwrap();
    let r = h.state_mut().ready().unwrap();
    let of_type = r.model.types.as_ref().unwrap().0.get("type-02").unwrap();
    let given = of_type.strings.iter().find(|x| x.label == "S1").unwrap();
    assert_eq!(given.shapes.len(), 1);
    let own = s.strings.iter_mut().find(|x| x.label == "S1").unwrap();
    own.shapes.clone_from(&given.shapes);
    assert_eq!(after, wanted, "its shapes, nothing else");
    // The button is gone, and what to do next is said.
    assert!(h.query_by_label(BUTTON).is_none());
    h.get_by_label("The strings named have their type's shapes: run again.");

    h.state_mut()
        .ready()
        .unwrap()
        .perform(crate::edit::Action::Undo);
    h.run_steps(4);
    assert_eq!(stored(&mut h), before, "one undo");
    h.get_by_label(BUTTON);
    h.state_mut()
        .ready()
        .unwrap()
        .perform(crate::edit::Action::Redo);
    h.run_steps(4);
    assert!(checked(&mut h).is_empty(), "run again: nothing said");
}

/// The note and its button, for the user guide:
/// `internal-clearances-shapes-back.png`, with `OHL_SHOTS` naming a folder
/// (made as `USER=tester`); without it (or a GPU), nothing.
#[test]
fn the_types_shapes_button_rendered_for_the_user_guide() {
    let Some(dir) =
        ohl_core::env::var_os("OHL_SHOTS").filter(|_| ohl_render::headless_device().is_ok())
    else {
        return;
    };
    assert_eq!(crate::files::user(), "tester", "made with USER=tester");
    let size = egui::vec2(1300.0, 1000.0);
    let mut h = Harness::builder()
        .with_size(size)
        .wgpu()
        .build_eframe(|cc| App::with_model(lost("type-shapes-shot"), cc.wgpu_render_state.clone()));
    h.run();
    checked(&mut h);
    // The first note of the strings, this one, opened under its short line.
    assert!(super::analysis_windows::open_a_note(
        &mut h,
        "Internal clearances"
    ));
    h.input_mut().events.push(egui::Event::PointerGone);
    h.run_steps(2);
    let image = h.render().unwrap();
    let ppp = image.width() as f32 / size.x;
    let rect = super::tool_shots::window_rect(&h, "Internal clearances").expect("the window");
    super::tool_shots::crop(&image, rect, ppp)
        .save(PathBuf::from(dir).join("internal-clearances-shapes-back.png"))
        .unwrap();
}
