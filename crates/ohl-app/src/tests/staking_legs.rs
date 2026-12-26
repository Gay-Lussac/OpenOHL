// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Tests: a leg extension per leg (roadmap O30.4, decided 2026-12-13) —
//! the Staking table's Extensions tab choosing each leg on its own and
//! **Apply the extension chosen** (one undoable edit), Properties' legs,
//! the 3D body drawn with the legs chosen.

use ohl_construction::legs::{LegOptions, Verdict};

use super::*;

/// The leg extensions any leg of the project's type-02 may take
/// (invented lengths).
const SET: &str = "[[leg_extension]]\nname = \"+0.1\"\ndz = \"0.1 m\"\n\n\
    [[leg_extension]]\nname = \"+0.2\"\ndz = \"0.2 m\"\n\n\
    [[leg_extension]]\nname = \"+0.5\"\ndz = \"0.5 m\"\n\n\
    [[leg_extension]]\nname = \"+1.0\"\ndz = \"1 m\"\n\n[[node]]";

/// The typed example as a project on the synthetic survey, its type-02
/// given a set of leg extensions ([`SET`]) and its towers on foundations
/// 0.3 m high.
fn legs_project(name: &str) -> model::Model {
    legs_project_with(name, |_| {})
}

/// [`legs_project`] with its line changed first (`edit`).
fn legs_project_with(name: &str, edit: impl FnOnce(&mut ohl_line::Line)) -> model::Model {
    let ex = root().join("examples/synthetic-line");
    let dir = crate::temp_dirs::removed_at_end(
        std::env::temp_dir().join(format!("ohl-app-{}-{name}", std::process::id())),
    );
    std::fs::remove_dir_all(&dir).ok();
    std::fs::create_dir_all(dir.join("Structures")).unwrap();
    for e in std::fs::read_dir(ex.join("Structures")).unwrap() {
        let p = e.unwrap().path();
        std::fs::copy(&p, dir.join("Structures").join(p.file_name().unwrap())).unwrap();
    }
    let t02 = dir.join("Structures/type-02.ohls");
    let text = std::fs::read_to_string(&t02).unwrap();
    assert!(
        text.contains("version = 8\n"),
        "the example's type-02 moved on"
    );
    std::fs::write(
        &t02,
        text.replacen("version = 8\n", "version = 40\n", 1)
            .replacen("[[node]]", SET, 1),
    )
    .unwrap();
    let file = dir.join("p.ohl");
    let mut line = ohl_line::Line::load(&ex.join("synthetic-line-typed.ohl.json")).unwrap();
    for s in &mut line.structures {
        if s.structure_type.as_deref() == Some("type-02") {
            s.height_adjust = 0.3;
        }
    }
    edit(&mut line);
    ohl_session::Session::open(&file)
        .unwrap()
        .import(&line, "tester")
        .unwrap();
    solved_all(
        model::load(
            Sources {
                file,
                library: Some(root().join("libraries/cables")),
                weather: Some(ex.join("weather-cases.ohlwc")),
                terrain: Some(ex.join("synthetic-survey.csv")),
                point_budget: 1000,
                corridor: 60.0,
                user: Some("tester".into()),
                ..Sources::default()
            },
            &|_| {},
        )
        .unwrap(),
    )
}

/// The lowest point of the members structure `id` is drawn with.
fn lowest_drawn(m: &model::Model, id: &str) -> f64 {
    crate::scene::placed_members(&m.bodies, &m.type_versions(), m.line.structure(id).unwrap())
        .iter()
        .flat_map(|(_, p)| p.iter().map(|q| q[2]))
        .fold(f64::INFINITY, f64::min)
}

/// Staking table › Extensions: with the reveals 0.15 to 0.35 m, T4's legs
/// are chosen one by one from type-02's set (its highest foot lowered),
/// T2 kept. **Apply the extension chosen** waits for a row; T4's applied
/// as one edit (the line's T4 takes the legs, the window says the
/// structure checks are run again, the 3D body is drawn with them, a run
/// then keeps them); Edit › Undo gives the project's line back byte for
/// byte. With OHL_RENDER_PNG: the tab with T4 picked, for the docs.
#[test]
fn the_extension_chosen_is_applied_as_one_edit() {
    let model = legs_project("apply-legs");
    let before = model.stored_line().unwrap().to_json();
    let drawn_before = lowest_drawn(&model, "T4");
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1500.0, 950.0))
        .build_eframe(|_| App::with_model(model, None));
    harness.run();
    harness.state_mut().ready().unwrap().staking.leg_options = LegOptions {
        reveal_min: 0.15,
        reveal_max: 0.35,
    };
    crate::tests::line_menu(&mut harness, "Structures");
    harness.get_by_label("Staking table…").click();
    let done = |a: &mut App| {
        let r = a.ready().unwrap();
        r.staking.result.is_some() && !r.staking.running()
    };
    run_until(&mut harness, done);
    harness.get_by_label("Extensions").click();
    harness.run();
    let chosen = {
        let r = harness.state_mut().ready().unwrap();
        let s = r.staking.result.as_ref().unwrap().as_ref().unwrap();
        let l = s.legs.as_ref().unwrap();
        assert_eq!(l.choice("T2").unwrap().verdict, Verdict::Keep);
        let c = l.choice("T4").unwrap();
        assert_eq!(c.verdict, Verdict::Change, "{}", c.words);
        assert!(c.changes());
        let x = c.chosen.clone().unwrap();
        assert!(!x.legs.is_empty(), "{}", c.words);
        assert!(
            x.legs
                .values()
                .all(|n| ["+0.1", "+0.2"].contains(&n.as_str())),
            "{:?}",
            x.legs
        );
        x
    };
    // Nothing picked: the button waits for a row.
    assert!(
        harness
            .get_by_label("Apply the extension chosen")
            .accesskit_node()
            .is_disabled()
    );
    harness.state_mut().ready().unwrap().staking.picked = Some("T4".into());
    harness.run();
    if let Some(dir) = ohl_core::env::var_os("OHL_RENDER_PNG")
        && let Ok(image) = harness.render()
    {
        let path = std::path::PathBuf::from(dir).join("staking-apply.png");
        crate::write_png(&path, image.width(), image.height(), image.as_raw()).unwrap();
    }
    harness.get_by_label("Apply the extension chosen").click();
    harness.run();
    {
        let r = harness.state_mut().ready().unwrap();
        let t4 = r.model.stored_line().unwrap().structure("T4").unwrap();
        assert_eq!(t4.legs, chosen.legs);
        assert_eq!(t4.extension, chosen.extension);
        // Drawn with its legs: the lowered foot lower than the type's.
        let lower = chosen
            .legs
            .values()
            .map(|n| if n == "+0.2" { 0.2 } else { 0.1 })
            .fold(0.0, f64::max);
        let now = lowest_drawn(&r.model, "T4");
        assert!(
            (drawn_before - now - lower).abs() < 1e-6,
            "{drawn_before} {now} {lower}"
        );
    }
    harness
        .query_by_label_contains("Run the structure checks again")
        .unwrap();
    // Run again: T4 kept as placed with its legs; the button then has
    // nothing to apply. Waits for the new answer (the one before is
    // there while the run is under way: not taken for it).
    let seen = harness.state_mut().ready().unwrap().staking.answers();
    run_in(&harness, "Staking table").click();
    run_until(&mut harness, |a: &mut App| {
        let r = a.ready().unwrap();
        r.staking.answers() > seen && !r.staking.running()
    });
    // The table's columns settle over a few frames (a column grown).
    harness.run_steps(8);
    {
        let r = harness.state_mut().ready().unwrap();
        let s = r.staking.result.as_ref().unwrap().as_ref().unwrap();
        let c = s.legs.as_ref().unwrap().choice("T4").unwrap();
        assert_eq!(c.verdict, Verdict::Keep, "{}", c.words);
        assert_eq!(c.current_legs, chosen.legs);
    }
    assert!(
        harness
            .get_by_label("Apply the extension chosen")
            .accesskit_node()
            .is_disabled()
    );
    // Undone: the project's line as before, byte for byte; drawn as the
    // type again.
    let r = harness.state_mut().ready().unwrap();
    assert!(r.perform(crate::edit::Action::Undo), "{:?}", r.status);
    assert_eq!(r.model.stored_line().unwrap().to_json(), before);
    assert!((lowest_drawn(&r.model, "T4") - drawn_before).abs() < 1e-9);
}

/// Properties of T4 (type-02 has a set of leg extensions): a row per leg
/// with its leg extension (a list of the set, each length with the
/// reveal it gives), its reveal and fit; a leg changed there is one edit
/// of the structure, undone byte for byte. With OHL_RENDER_PNG: the page,
/// for the docs.
#[test]
fn properties_show_and_change_the_legs() {
    let model = legs_project("properties-legs");
    let before = model.stored_line().unwrap().to_json();
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1400.0, 1000.0))
        .build_eframe(|_| App::with_model(model, None));
    harness.run();
    harness.state_mut().ready().unwrap().selection = Selection::Structure("T4".into());
    harness.state_mut().show_tab(crate::app::Tab::Properties);
    harness.run_steps(3);
    harness.get_by_label("Legs");
    for leg in ["leg A (L0C)", "leg B (L0D)", "leg C (L0A)", "leg D (L0B)"] {
        harness.get_by_label(leg);
    }
    assert_eq!(harness.query_all_by_value("as the extension").count(), 4);
    if let Some(dir) = ohl_core::env::var_os("OHL_RENDER_PNG")
        && let Ok(image) = harness.render()
    {
        let path = std::path::PathBuf::from(dir).join("properties-legs.png");
        crate::write_png(&path, image.width(), image.height(), image.as_raw()).unwrap();
    }
    // Leg D (L0B, the second row) 0.2 m longer from its list: one edit.
    harness
        .query_all_by_value("as the extension")
        .nth(1)
        .unwrap()
        .click();
    harness.run();
    harness.get_by_label_contains("+0.2 — reveal").click();
    harness.run();
    let r = harness.state_mut().ready().unwrap();
    let t4 = r.model.stored_line().unwrap().structure("T4").unwrap();
    assert_eq!(t4.legs.get("D").map(String::as_str), Some("+0.2"));
    assert_eq!(t4.legs.len(), 1);
    // The rows are kept between frames (2026-12-18) and follow the edit,
    // and its undoing.
    harness.run_steps(2);
    assert_eq!(harness.query_all_by_value("as the extension").count(), 3);
    assert_eq!(harness.query_all_by_value("+0.2").count(), 1);
    let r = harness.state_mut().ready().unwrap();
    assert!(r.perform(crate::edit::Action::Undo), "{:?}", r.status);
    assert_eq!(r.model.stored_line().unwrap().to_json(), before);
    harness.run_steps(2);
    assert_eq!(harness.query_all_by_value("as the extension").count(), 4);
}

/// The bodies drawn, made on their thread while the project opens, are
/// those made after it (2026-12-19): the types' bodies, with those of the
/// structures choosing their legs one by one.
#[test]
fn the_bodies_made_while_opening_are_those_made_after() {
    let model = legs_project_with("bodies-opening", |line| {
        let t4 = line.structures.iter_mut().find(|s| s.id == "T4").unwrap();
        t4.legs = [("C".to_owned(), "+0.2".to_owned())].into_iter().collect();
    });
    let types = model.types.as_ref().unwrap();
    let wanted = model::leg_keys(&model.line);
    assert_eq!(wanted.len(), 1);
    let plain = model::drawn_bodies(Some(types), &model.sections_folder());
    assert!(!plain.has_legs_of(&wanted));
    let library = ohl_sections::SectionLibrary::load(&model.sections_folder()).unwrap();
    let made = plain.with_legs(&types.0, &library, &wanted);
    assert!(made.has_legs_of(&wanted));
    assert_eq!(*model.bodies, made);
    assert_ne!(*model.bodies, *plain);
}
