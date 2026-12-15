// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Tests of the OHL-Design UI review (decided 2026-10-26): units in the
//! headers, notices, the short status sentence, the layer groups.

use super::*;
use crate::app::Tab;

fn window(model: model::Model) -> Harness<'static, App> {
    let mut h = Harness::builder()
        .with_size(egui::vec2(1400.0, 900.0))
        .build_eframe(|_| App::with_model(model, None));
    h.run();
    h
}

/// The units are in the column headers: a span's weather case table in
/// Properties ("H \[kN\]", "Sag \[m\]"), the Structures table ("E \[m\]").
#[test]
fn units_are_in_the_headers() {
    let mut h = window(synthetic());
    h.state_mut().ready().unwrap().selection = Selection::Span {
        section: "S1".into(),
        span: 0,
    };
    h.run();
    h.get_by_label("H [kN]");
    h.get_by_label("Sag [m]");
    h.get_by_label("Low z [m]");
    assert!(h.query_by_label("H (kN)").is_none());
    h.state_mut()
        .ready()
        .unwrap()
        .tables
        .entry(crate::tables::TableKind::Structures)
        .or_default();
    h.state_mut()
        .dock()
        .push_to_focused_leaf(Tab::Table(crate::tables::TableKind::Structures));
    h.run();
    assert!(
        h.query_all_by_label_contains("E [m]").next().is_some(),
        "the Structures table's easting with its unit"
    );
}

/// A message is also a notice: information fades after a few seconds, an
/// error stays until its × is clicked; the status line keeps it.
#[test]
fn an_error_notice_stays_until_closed() {
    let mut h = window(synthetic());
    h.state_mut().notices.hidden = false;
    h.state_mut().ready().unwrap().status = Some(("it went well".into(), false));
    h.run();
    // The status line and the notice.
    assert_eq!(h.query_all_by_label("it went well").count(), 2);
    for _ in 0..24 {
        h.step();
    }
    assert_eq!(
        h.query_all_by_label("it went well").count(),
        1,
        "the information faded (the status line keeps it)"
    );
    h.state_mut().ready().unwrap().status = Some(("it went wrong".into(), true));
    h.run();
    for _ in 0..40 {
        h.step();
    }
    assert_eq!(
        h.query_all_by_label("it went wrong").count(),
        2,
        "an error stays"
    );
    h.get_by_label("\u{00d7}").click();
    h.run();
    assert_eq!(h.query_all_by_label("it went wrong").count(), 1);
    assert!(h.state_mut().notices.items.is_empty());
}

/// An edit's message reads as a short sentence; the whole text is kept
/// (on hover).
#[test]
fn an_edit_is_reported_in_a_short_sentence() {
    let mut h = window(synthetic_project("ui-review-status"));
    let r = h.state_mut().ready().unwrap();
    let mut s = r.model.line.sections[0].clone();
    assert_eq!(s.id, "S1");
    (s.bundle, s.bundle_spacing) = (2, Some(0.4));
    let (id, value) = (s.id.clone(), serde_json::to_value(&s).unwrap());
    r.perform(crate::edit::Action::Command {
        what: "changed section S1".into(),
        command: ohl_session::Command::Put {
            kind: ohl_session::Kind::Section,
            id,
            value,
            ord: None,
        },
    });
    let (text, _) = r.status.clone().unwrap();
    assert!(text.contains("(log entry"), "{text}");
    h.run();
    h.get_by_label_contains("Section S1 changed");
    assert!(
        h.query_by_label(&text).is_none(),
        "the detail only on hover"
    );
}

/// The Layers list is in groups; a group folds, and stays folded.
#[test]
fn layer_groups_fold() {
    let mut h = window(synthetic());
    h.state_mut().show_tab(Tab::Model);
    h.run();
    h.get_by_label("Ground");
    h.get_by_label_contains("Ground & survey").click();
    h.run();
    assert!(h.query_by_label("Ground").is_none(), "folded");
    assert!(
        h.state_mut()
            .layer_groups
            .folded
            .contains("Ground & survey")
    );
    // The other groups stay open.
    h.get_by_label("Wires (selected case)");
    h.get_by_label_contains("Ground & survey").click();
    h.run();
    h.get_by_label("Ground");
    // Every layer in exactly one group.
    for layer in crate::scene::Layer::ALL {
        let n = crate::scene::LAYER_GROUPS
            .iter()
            .filter(|(_, ls)| ls.contains(&layer))
            .count();
        assert_eq!(n, 1, "{layer:?}");
    }
}

/// Vertical clearances (OHL-Design UI review, 2026-10-26): one
/// table of rules edited in place — no separate "Add a rule" form; Add
/// rule adds a row, a name typed in its row is kept —; run, the result
/// first: a banner with the worst margin, its span and case, red below a
/// rule; a click on it (or on a row) brings the views there and draws the
/// span in the finding's weather case (2026-10-27) until the window
/// closes.
#[test]
fn the_vertical_clearances_rules_are_one_table_and_the_result_a_banner() {
    let model = synthetic();
    let mut h = Harness::builder()
        .with_size(egui::vec2(1400.0, 1600.0))
        .build_eframe(|_| App::with_model(model, None));
    h.run();
    open_clearance_window(&mut h, "Vertical clearances…");
    let dir = crate::temp_dirs::removed_at_end(
        std::env::temp_dir().join(format!("ohl-app-{}-ui-review-v", std::process::id())),
    );
    std::fs::create_dir_all(&dir).unwrap();
    h.state_mut().ready().unwrap().vertical_clearances.file = Some(dir.join("rules.ohlr"));
    h.run();
    assert!(
        h.query_by_label_contains("Add a rule").is_none(),
        "no second form"
    );
    assert!(h.query_by_label("Add this rule").is_none());
    // Help behind a (?), one short line kept.
    assert!(h.query_all_by_label("(?)").next().is_some());
    // Add rule: a row more.
    h.get_by_label("Add rule").click();
    h.run();
    assert_eq!(
        h.state_mut()
            .ready()
            .unwrap()
            .vertical_clearances
            .rules
            .len(),
        2
    );
    // Its name typed in its row.
    // (Its field below the table.)
    let field = h.get_by_label("Rule name");
    assert_eq!(field.value().as_deref(), Some("Rule 2"));
    field.focus();
    h.run();
    h.get_by_label("Rule name").type_text(" high");
    h.run();
    h.run();
    {
        let w = &mut h.state_mut().ready().unwrap().vertical_clearances;
        assert_eq!(w.rules[1].name, "Rule 2 high");
        // The distances (a requirement each) and the targets, as their
        // rows set them: the ground far too close in high wind.
        w.rules[0].distance = ohl_clearance::Requirement::Fixed(5.0);
        w.rules[1].distance = ohl_clearance::Requirement::Fixed(100.0);
        w.rules[1].ground = true;
        w.rules[1].cases = vec!["high wind".into()];
    }
    h.run();
    h.get_by_label("Run").click();
    let started = std::time::Instant::now();
    loop {
        h.step();
        if let (Some(_), false) = h.state_mut().ready().unwrap().vertical_clearances.result() {
            break;
        }
        // A guard against a hang only: some 30 s alone in a debug build
        // since the swing arc is on by default (2026-11-12), longer while
        // the whole suite runs.
        assert!(started.elapsed().as_secs() < 300, "no report in 300 s");
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    h.run();
    let (worst, margin, case) = {
        let w = &h.state_mut().ready().unwrap().vertical_clearances;
        let Some(Ok(rep)) = &w.report else {
            panic!("a report")
        };
        let f = rep
            .zone
            .findings
            .iter()
            .min_by(|a, b| (a.distance - a.required).total_cmp(&(b.distance - b.required)))
            .unwrap();
        (
            Selection::Span {
                section: f.section.clone(),
                span: f.span,
            },
            f.distance - f.required,
            rep.states[f.state].name.clone(),
        )
    };
    assert!(margin < 0.0);
    let banner = h
        .query_all_by_label_contains("worst margin")
        .next()
        .expect("the result banner");
    let text = format!("{banner:?}");
    assert!(text.contains(&format!("{margin:+.2} m")), "{text}");
    assert!(
        text.contains(&worst.describe()) && text.contains("high wind"),
        "{text}"
    );
    assert!(text.contains("✖"), "red: below a rule");
    h.query_all_by_label_contains("worst margin")
        .next()
        .unwrap()
        .click();
    h.run();
    assert_eq!(h.state_mut().ready().unwrap().selection, worst);
    // Its span drawn in the weather case it was found in (decided
    // 2026-10-27), first; the case said beside it; the case shown for the
    // line kept.
    {
        let r = h.state_mut().ready().unwrap();
        let Selection::Span { section, .. } = &worst else {
            unreachable!()
        };
        let k = r
            .model
            .cases
            .iter()
            .position(|c| c.case.name == case)
            .unwrap();
        assert_ne!(r.case, k, "another case than the one shown");
        assert_eq!(r.model.section_case(section, r.case), k);
        let rc = r.model.result_case.as_ref().expect("the finding's case");
        assert!(rc.says.contains(&case), "{}", rc.says);
    }
    // The units in the result table's headers.
    h.get_by_label("Required [m]");
    h.get_by_label("To surface [m]");
    // The window closed: the span in the cases shown again.
    h.state_mut().ready().unwrap().vertical_clearances.open = false;
    h.run();
    h.run();
    assert!(h.state_mut().ready().unwrap().model.result_case.is_none());
    std::fs::remove_dir_all(dir).ok();
}

/// The menus by task (OHL-Design UI review, 2026-10-26): File,
/// Edit, View, Project (Line until 2026-12-11), Checks, Plans & sheets,
/// Versions, Help; every moved action reachable at its new path; the quick bar's commands icon
/// buttons named for screen readers.
#[test]
fn the_menus_are_grouped_by_task() {
    use egui_kittest::kittest::NodeT as _;
    let mut h = window(synthetic_project("ui-review-menus"));
    for top in [
        "File",
        "Edit",
        "View",
        "Project",
        "Checks",
        "Plans & sheets",
        "Versions",
        "Help",
    ] {
        h.get_by_label(top);
    }
    for gone in [
        "Terrain",
        "Structures",
        "Sections",
        "Criteria",
        "Tools",
        "Plugins",
    ] {
        assert!(
            h.query_all_by_label(gone)
                .all(|n| n.accesskit_node().role() != egui::accesskit::Role::Button),
            "{gone} is no menu of the bar any more"
        );
    }
    let close = |h: &mut Harness<'_, App>| {
        h.key_press(egui::Key::Escape);
        h.run();
    };
    let reach: [(&str, &str, &[&str]); 7] = [
        (
            "Project",
            "Terrain",
            &["Backgrounds ⏵", "Coordinate system ⏵"],
        ),
        (
            "Project",
            "Structures",
            &["Spot structures…", "Structures table"],
        ),
        ("Project", "Sections", &["Sections table", "Jumpers table"]),
        (
            "Project",
            "Criteria",
            &["Weather cases", "Calculation options…"],
        ),
        ("Edit", "Tools", &["Tool inventory", "Measurements panel"]),
        ("File", "Plugins", &["Plugin manager…", "Python console"]),
        ("View", "UI scale", &["100 %", "150 %"]),
    ];
    for (menu, sub, items) in reach {
        crate::tests::submenu(&mut h, menu, sub);
        for item in items {
            assert!(
                h.query_all_by_label_contains(item).next().is_some(),
                "{menu} › {sub} › {item}"
            );
        }
        close(&mut h);
        close(&mut h);
    }
    h.get_by_label("Plans & sheets").click();
    h.run();
    // One item per drawing, each its own window (decided 2026-11-08).
    for item in [
        "Profile sheets…",
        "Route plan…",
        "Situation plans…",
        "Phase plan…",
        "Plan set…",
        "Bill of materials ⏵",
    ] {
        h.get_by_label(item);
    }
    close(&mut h);
    // File › Export keeps the line, the points, the libraries; the sheets
    // went to Plans & sheets.
    crate::tests::submenu(&mut h, "File", "Export");
    h.get_by_label("The line…");
    assert!(h.query_by_label("Profile sheets…").is_none());
    close(&mut h);
    close(&mut h);
    // A tool held from Edit › Tools.
    crate::tests::submenu(&mut h, "Edit", "Tools");
    h.query_all_by_label_contains("Move structure")
        .last()
        .unwrap()
        .click();
    h.run();
    assert_eq!(
        h.state_mut().ready().unwrap().hotbar.tool(),
        crate::tools::Tool::Move
    );
    // The quick bar: icon buttons, their names for screen readers.
    for name in [
        "Undo",
        "Redo",
        "Save all",
        "Fit views",
        "Check wire clearances",
    ] {
        assert!(h.query_all_by_label(name).next().is_some(), "{name}");
    }
    // The UI scale chosen: kept for the window (100 % by default).
    assert_eq!(h.state_mut().ui_scale, 1.0);
    crate::tests::submenu(&mut h, "View", "UI scale");
    h.get_by_label("125 %").click();
    h.run();
    assert_eq!(h.state_mut().ui_scale, 1.25);
    // (The tick menu stays open on a tick.)
    h.get_by_label("150 %");
}

/// The plan windows look alike (decided 2026-11-07: "make sure that the
/// menu for the plans look similar … but each keep their own parameters
/// and functionality"; 2026-11-08: "one menu per type that isn't opening
/// the same window as others"): Plans & sheets › Profile sheets, Route
/// plan, Situation plans and Phase plan each open their own window, all
/// with the rows Template, Route, Paper, Formats and Folder and an Export
/// button, the scaled ones a Scale; each keeps its own (the plans their
/// scale and what lies under them, the sheets their sheet breaks, the
/// phase plan its alignments drawn together). No plan window offers the
/// others. With a GPU and OHL_RENDER_PNG set, the windows saved as images.
#[test]
fn the_plan_windows_look_alike() {
    use crate::drawings::PlanKind;
    let gpu = ohl_render::headless_device().is_ok();
    let mut builder = Harness::builder().with_size(egui::vec2(1400.0, 900.0));
    if gpu {
        builder = builder.wgpu();
    }
    let model = synthetic_project("ui-review-plan-windows");
    let mut h = builder.build_eframe(|cc| App::with_model(model, cc.wgpu_render_state.clone()));
    h.run();
    let shared = ["Template", "Route", "Paper", "Formats", "Folder", "Export"];
    let save = |h: &mut Harness<'static, App>, name: &str| {
        if gpu && let Some(dir) = ohl_core::env::var_os("OHL_RENDER_PNG") {
            h.run_steps(8);
            let image = h.render().unwrap();
            let path = std::path::PathBuf::from(dir).join(name);
            crate::write_png(&path, image.width(), image.height(), image.as_raw()).unwrap();
        }
    };
    for (kind, file) in [
        (PlanKind::Route, "route-plan-window.png"),
        (PlanKind::Situation, "situation-plans-window.png"),
        (PlanKind::Phase, "phase-plan-window.png"),
    ] {
        h.state_mut().ready().unwrap().plans.of(kind).show();
        // A window opened is sized first, drawn after.
        h.run_steps(6);
        h.get_by_label(kind.title());
        for row in shared {
            h.get_by_label(row);
        }
        // Its own template, chosen as in Profile sheets (2026-11-08).
        h.get_by_label("Load file…");
        h.get_by_label("Save as file…");
        h.get_by_label("Values of the template (title block)");
        // Only its own plan: no tabs to the others.
        for other in [PlanKind::Route, PlanKind::Situation, PlanKind::Phase] {
            if other != kind {
                assert!(h.query_by_label(other.title()).is_none(), "{other:?}");
            }
        }
        if kind == PlanKind::Phase {
            h.get_by_label("Add a plan of several");
            assert!(h.query_by_label("Scale").is_none());
        } else {
            h.get_by_label("Scale");
            h.get_by_label("Under it");
        }
        assert!(h.query_by_label("Sheet breaks").is_none());
        save(&mut h, file);
        h.state_mut().ready().unwrap().plans.of(kind).open = false;
        h.run_steps(2);
    }
    // Each keeps its own paper and route; the route plan's paper is
    // chosen automatically by default (decided 2026-11-13).
    {
        let r = h.state_mut().ready().unwrap();
        assert_eq!(r.plans.route.page, crate::drawings::AUTOMATIC_PAPER);
        r.plans.route.page = "A1".into();
        assert_eq!(r.plans.situation.page, "A3");
        r.plans.route.route = Some(0);
        assert_eq!(r.plans.situation.route, None);
        assert_eq!(r.plans.route.request().route, Some(0));
    }
    // No link to the Profile sheets window (decided 2026-11-13): the plan's
    // own route choice instead.
    h.state_mut().ready().unwrap().plans.situation.show();
    h.run_steps(6);
    assert!(h.query_by_label("Profile sheets…").is_none());
    assert!(
        h.query_all_by_value("every route").next().is_some()
            || h.query_all_by_label_contains("every route")
                .next()
                .is_some(),
        "the window's own route choice"
    );
    h.state_mut().ready().unwrap().plans.situation.open = false;
    h.state_mut().ready().unwrap().drawings.open();
    // A window opened is sized first, drawn after.
    h.run_steps(6);
    for row in shared {
        h.get_by_label(row);
    }
    h.get_by_label("Scale");
    h.get_by_label("Sheet breaks");
    assert!(h.query_by_label("Under it").is_none());
    save(&mut h, "sheets-window.png");
}
