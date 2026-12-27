// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The strings window shows a string as it is stored: what its library
//! entry gives it is not its own, and is not made so by Apply (2026-12-27).
//! Every value INVENTED.

use super::strings_deleted_assembly::{
    POST, TWIN, VEE, assemblies, assembly, on_assemblies, project, volumes,
};
use super::strings_given_here::{applied, opened};
use super::types_drawings::typed_project_edited;
use super::*;

use crate::editors::Form;
use ohl_structures::{Arrangement, AssemblyKind, InsulatorLibrary, StructureLibrary};

/// The strings on library entries of the example: a post by its entry, one
/// that says so itself, a suspension string, a dead end, a V's legs, a
/// hinged post.
const STRINGS: [(&str, &str); 7] = [
    ("T2", "S1"),
    ("T2", "S11"),
    ("T3", "S1"),
    ("T3", "S2"),
    ("T4", "S-V1"),
    ("T4", "S-V2"),
    ("T4", "S-P"),
];

/// The typed example, string S1 of T2's type on the suspension entry.
fn type_on_an_entry(name: &str) -> model::Model {
    let mut m = typed_project_edited(name, |_| {}, |_| {});
    let (types, _) = m.types.as_ref().unwrap();
    let mut changed = StructureLibrary::default();
    for t in types.iter() {
        let mut t = t.clone();
        if t.id == "type-02" {
            let x = t.strings.iter_mut().find(|x| x.label == "S1").unwrap();
            x.insulator = Some(TWIN.into());
            (x.length, x.weight, x.wind_area) = (None, None, None);
        }
        let file = types.path(&t.id).unwrap().to_path_buf();
        changed.insert(&file, t).unwrap();
    }
    let mut library = InsulatorLibrary::default();
    let twin = assembly(
        TWIN,
        AssemblyKind::Suspension,
        volumes(1, Arrangement::Across),
    );
    library.insert(Path::new("twin.ohli"), twin).unwrap();
    m.line = m
        .stored_line()
        .unwrap()
        .resolve(&changed, &library)
        .unwrap()
        .into();
    m.types = Some((changed, library));
    m
}

/// Opened, drawn, applied without a change: the line as it was, nothing to
/// undo.
#[test]
fn applied_without_a_change_the_line_is_the_same() {
    let entries = project("window-stored", &assemblies(), on_assemblies);
    let typed = type_on_an_entry("window-stored-type");
    for (model, strings) in [(entries, &STRINGS[..]), (typed, &[("T2", "S1")][..])] {
        let mut h = Harness::builder()
            .with_size(egui::vec2(1500.0, 1100.0))
            .build_eframe(|_| App::with_model(model, None));
        h.run();
        for (structure, label) in strings {
            let what = format!("{structure} {label}");
            let r = h.state_mut().ready().unwrap();
            let before = r.model.stored_line().unwrap().clone();
            let changes = r.model.line_version;
            let (f, _) = opened(&r.model, structure, label);
            assert!(!f.changed(&r.model), "{what}");
            assert_eq!(applied(&r.model, f.clone()), before, "{what}");
            r.editor = Some(Form::String(f));
            h.run_steps(4);
            let r = h.state_mut().ready().unwrap();
            let Some(Form::String(f)) = &r.editor else {
                panic!("{what}: the window is closed");
            };
            assert!(!f.changed(&r.model), "{what}: changed by being drawn");
            h.key_press(egui::Key::Enter);
            h.run_steps(4);
            let r = h.state_mut().ready().unwrap();
            assert!(r.editor.is_none(), "{what}: {:?}", r.status);
            assert_eq!(r.model.stored_line().unwrap(), &before, "{what}");
            assert_eq!(r.model.line_version, changes, "{what}: no step");
            let said = &r.status.as_ref().unwrap().0;
            assert_eq!(said, &format!("{structure}: nothing changed"));
        }
    }
}

/// A string changed is stored with the change and nothing of its entry; the
/// strings with it in the window stay as they were stored.
#[test]
fn a_changed_string_is_given_nothing_of_its_entry() {
    let m = project("window-changed", &assemblies(), on_assemblies);
    for (structure, label) in STRINGS {
        let mut wanted = m.stored_line().unwrap().clone();
        let s = wanted.structures.iter_mut().find(|s| s.id == structure);
        let x = super::strings_deleted_assembly::string(s.unwrap(), label);
        x.description = "changed".into();
        let (mut f, k) = opened(&m, structure, label);
        f.strings[k].description = "changed".into();
        assert!(f.changed(&m));
        assert_eq!(applied(&m, f), wanted, "{structure} {label}");
    }

    // A type's string becomes the structure's own: its label, not its
    // entry's values; the line calculated with is the same.
    let m = type_on_an_entry("window-changed-type");
    let (mut f, k) = opened(&m, "T2", "S1");
    f.strings[k].description = "changed".into();
    let line = applied(&m, f);
    let x = line.structure("T2").unwrap().string("S1").unwrap();
    assert_eq!(x.insulator.as_deref(), Some(TWIN));
    assert_eq!((x.weight, x.wind_area, x.stiffness), (0.0, 0.0, None));
    assert!(x.limits().is_empty() && x.ratings.is_none(), "{x:?}");
    let (types, library) = m.types.as_ref().unwrap();
    let line = line.resolve(types, library).unwrap();
    let now = line.structure("T2").unwrap().string("S1").unwrap();
    let was = m.line.structure("T2").unwrap().string("S1").unwrap();
    assert_eq!(
        super::strings_given_here::kept(now).get("max_load"),
        super::strings_given_here::kept(was).get("max_load")
    );
    assert_eq!(
        (now.weight, now.wind_area, now.stiffness, now.limits()),
        (was.weight, was.wind_area, was.stiffness, was.limits())
    );
}

/// What the entry gives is in the window all the same: dimmed, a V's leg its
/// share.
#[test]
fn the_window_shows_what_the_entry_gives() {
    let model = project("window-shows", &assemblies(), on_assemblies);
    let mut h = Harness::builder()
        .with_size(egui::vec2(1500.0, 1100.0))
        .build_eframe(|_| App::with_model(model, None));
    h.run();
    for (structure, label, id, weight) in [
        ("T3", "S1", TWIN, "1237 N"),
        ("T2", "S1", POST, "1235 N"),
        ("T4", "S-V1", VEE, "617 N"),
    ] {
        let r = h.state_mut().ready().unwrap();
        let (f, k) = opened(&r.model, structure, label);
        assert_eq!(f.strings[k].weight, 0.0, "{label}");
        assert_eq!(f.strings[k].insulator.as_deref(), Some(id));
        r.editor = Some(Form::String(f));
        h.run_steps(4);
        let shown = h
            .get_all_by_role(egui::accesskit::Role::SpinButton)
            .any(|n| {
                let n = n.accesskit_node();
                n.value().is_some_and(|v| v.contains(weight))
                    || n.numeric_value()
                        .is_some_and(|v| weight == format!("{v} N"))
            });
        assert!(shown, "{structure} {label}: {weight}");
        assert!(h.query_all_by_label("123000 N").next().is_some(), "{label}");
        let post = h.query_by_label("stands on").is_some();
        assert_eq!(post, id == POST, "{label}");
    }
}

/// A value typed over a dimmed one is the string's own; 0 is the entry's
/// again, and the string as it was stored.
#[test]
fn a_value_typed_over_the_entrys_is_the_strings_own() {
    let model = project("window-typed", &assemblies(), on_assemblies);
    let mut h = Harness::builder()
        .with_size(egui::vec2(1500.0, 1100.0))
        .build_eframe(|_| App::with_model(model, None));
    h.run();
    let r = h.state_mut().ready().unwrap();
    let (f, k) = opened(&r.model, "T3", "S1");
    r.editor = Some(Form::String(f));
    h.run_steps(4);
    // The field right of its name.
    let label = h.get_all_by_label("weight").next().unwrap().rect();
    let at = h
        .get_all_by_role(egui::accesskit::Role::SpinButton)
        .map(|n| n.rect().center())
        .filter(|c| c.x > label.right() && (c.y - label.center().y).abs() < 6.0)
        .min_by(|a, b| a.x.total_cmp(&b.x))
        .unwrap();
    for (typed, own) in [("950", 950.0), ("0", 0.0)] {
        h.get_all_by_role(egui::accesskit::Role::SpinButton)
            .find(|n| n.rect().contains(at))
            .unwrap()
            .click();
        h.run_steps(3);
        // One digit at a time: the field stays the same one.
        for c in typed.chars() {
            h.event(egui::Event::Text(c.to_string()));
            h.run_steps(2);
        }
        h.key_press(egui::Key::Tab);
        h.run_steps(3);
        let r = h.state_mut().ready().unwrap();
        let Some(Form::String(f)) = &r.editor else {
            panic!("the window is closed");
        };
        assert_eq!(f.strings[k].weight, own, "{typed}");
        assert_eq!(f.changed(&r.model), own != 0.0, "{typed}");
    }
}

/// A post entry chosen for a string that was none: a post at once, in the
/// window and in the line; a suspension entry after it: a string again.
#[test]
fn a_post_entry_makes_the_string_a_post_at_once() {
    let m = project("window-post-entry", &assemblies(), on_assemblies);
    let (types, library) = m.types.as_ref().unwrap();
    let (mut f, k) = opened(&m, "T3", "S1");
    assert!(!f.strings[k].post.post);
    f.take_from_library(k, library, POST);
    assert!(f.strings[k].post.post);
    let line = applied(&m, f.clone());
    let x = line.structure("T3").unwrap().string("S1").unwrap();
    assert!(!x.post && x.cantilever_load.is_none(), "its entry says so");
    let line = line.resolve(types, library).unwrap();
    let x = line.structure("T3").unwrap().string("S1").unwrap();
    assert!(x.post && !x.strain);
    assert_eq!(x.cantilever_load, Some(9_100.0));
    let mut back = f.clone();
    back.take_from_library(k, library, TWIN);
    assert_eq!(back.strings[k].post, Default::default());

    let mut h = Harness::builder()
        .with_size(egui::vec2(1500.0, 1100.0))
        .build_eframe(|_| App::with_model(m, None));
    h.run();
    h.state_mut().ready().unwrap().editor = Some(Form::String(f));
    h.run_steps(4);
    h.get_by_label("stands on");
    assert!(
        h.get_by_label("post insulator")
            .accesskit_node()
            .is_disabled()
    );
}

/// The strings window for the user guide (`strings-window-entry.png`: a
/// string on a library entry, a value of its own among the dimmed ones), with
/// `OHL_SHOTS` naming a folder (made as `USER=tester`); without it (or a
/// GPU), nothing.
#[test]
fn the_strings_window_rendered_for_the_user_guide() {
    let Some(dir) =
        ohl_core::env::var_os("OHL_SHOTS").filter(|_| ohl_render::headless_device().is_ok())
    else {
        return;
    };
    assert_eq!(crate::files::user(), "tester", "made with USER=tester");
    let size = egui::vec2(1300.0, 1000.0);
    let model = project("window-shot", &assemblies(), on_assemblies);
    let mut h = Harness::builder()
        .with_size(size)
        .wgpu()
        .build_eframe(|cc| App::with_model(model, cc.wgpu_render_state.clone()));
    h.run();
    let r = h.state_mut().ready().unwrap();
    let (mut f, k) = opened(&r.model, "T3", "S1");
    f.strings[k].limits.max_swing_deg = Some(55.0);
    r.editor = Some(Form::String(f));
    h.run_steps(6);
    h.input_mut().events.push(egui::Event::PointerGone);
    h.run_steps(2);
    let title = h
        .state_mut()
        .ready()
        .unwrap()
        .editor
        .as_ref()
        .unwrap()
        .title();
    let image = h.render().unwrap();
    let ppp = image.width() as f32 / size.x;
    let rect = super::tool_shots::window_rect(&h, &title).expect("the window");
    super::tool_shots::crop(&image, rect, ppp)
        .save(PathBuf::from(dir).join("strings-window-entry.png"))
        .unwrap();
}
