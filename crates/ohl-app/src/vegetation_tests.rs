// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The vegetation panel: every setting explained and drawn, grouped, with
//! links to the user guide; a dockable panel; its layers drawn while it is
//! open and taken off when it closes; colours and classes chosen; a run
//! saved in the performed checks and reopened (out of date once the
//! points change); a design-code preset (classes, distances, weather
//! cases) chosen from a dropdown grouped by plugin, previewed and applied.

use std::time::{Duration, Instant};

use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use ohl_clearance::work_sites::Findings;

use crate::app::{App, Tab};
use crate::dockable::Panel;
use crate::lidar_tests::{harness, load, project_with_cloud};

/// Steps until `done` (60 s at most).
fn until(h: &mut Harness<'_, App>, what: &str, done: impl Fn(&mut App) -> bool) {
    let started = Instant::now();
    loop {
        h.step();
        if done(h.state_mut()) {
            h.step();
            return;
        }
        assert!(started.elapsed() < Duration::from_secs(60), "{what}");
        std::thread::sleep(Duration::from_millis(10));
    }
}

/// A project with a cloud around its first structure, the panel open on
/// the first case, its clearance so large that every vegetation point
/// grows in.
fn opened(name: &str) -> (std::path::PathBuf, Harness<'static, App>) {
    let (file, _) = project_with_cloud(name, 20);
    let mut h = harness(load(&file), false);
    h.run_steps(3);
    let r = h.state_mut().ready().unwrap();
    r.vegetation.show(0);
    r.vegetation.settings.clearance = ohl_clearance::rules::Requirement::Fixed(80.0);
    h.run_steps(3);
    // Its settings in 4 Model, folded by default.
    crate::tests::open_model(&mut h);
    (file, h)
}

fn run(h: &mut Harness<'_, App>) {
    h.get_by_label("Run").click();
    until(h, "a vegetation run", |a| {
        let r = a.ready().unwrap();
        matches!(r.vegetation.result(), (Some(_), false))
    });
    let r = h.state_mut().ready().unwrap();
    assert!(
        matches!(r.vegetation.result().0, Some(Ok(_))),
        "{:?}",
        r.vegetation.result().0.map(|x| x.as_ref().err())
    );
}

/// Every setting has its explanation beside it, its group heading with a
/// link to the user guide, and the drawings; a link opens the guide at
/// its section.
#[test]
fn every_setting_is_explained_and_drawn() {
    let (file, mut h) = opened("veg-explained");
    for heading in ["Wire positions", "Grow-in", "Fall-in", "Search"] {
        h.get_by_label(heading);
        h.get_by_label(&format!("{heading}: user guide ↗"));
    }
    for drawing in [
        "drawing: falling tree",
        "drawing: grow-in",
        "drawing: wind positions",
        "drawing: tree base",
        "drawing: unbalanced ice",
    ] {
        h.get_by_label(drawing);
    }
    // The explanations in the (?) of their section or field (check pages'
    // guidelines §6, 2026-11-12): no longer a grey line of their own, a
    // (?) beside each — Scope, Rules, Colours, the preset, c, g, b, k, A,
    // the trees, the base, the wind, Wires by, the ice, the classes, the
    // search, the isoclearance lines.
    for moved in [
        "Radially from the conductor's surface",
        "Growth until the next cut",
        "Added to the clearance",
        "The tree turns about the edge of its root ball",
        "What a falling tree must keep from the wire",
        "Points lower than the smallest are not trees",
        "The base is taken from the ground only",
        "Half width of the corridor read",
        "None ticked: each case's own pressure",
        "The span checked carries more ice",
        "Drawn while this",
        "A design-code plugin may preset",
    ] {
        assert!(
            h.query_all_by_label_contains(moved).next().is_none(),
            "{moved}"
        );
    }
    let questions = h.query_all_by_label("(?)").count();
    assert!(questions >= 17, "{questions}");
    // The units in the labels.
    for label in [
        "required clearance c [m]",
        "growth per year g [m]",
        "buffer b [m]",
        "allowance A [m]",
        "smallest tree [m]",
        "tallest tree [m]",
        "search distance ± [m]",
    ] {
        h.get_by_label(label);
    }
    // (Scrolled to: the Setup tab is longer than the window.)
    h.get_by_label("Fall-in: user guide ↗").scroll_to_me();
    h.run();
    h.get_by_label("Fall-in: user guide ↗").click();
    h.run_steps(2);
    let status = h.state_mut().ready().unwrap().status.clone();
    let opened = crate::help::opened();
    assert!(
        opened
            .iter()
            .any(|p| p.display().to_string().contains("vegetation")),
        "{opened:?} {status:?}"
    );
    assert!(
        status
            .as_ref()
            .is_some_and(|s| s.0.contains("#fall-in") || s.0.contains("section fall-in")),
        "{status:?}"
    );
    // The drawings follow the values typed: k and A change, still drawn.
    let r = h.state_mut().ready().unwrap();
    r.vegetation.settings.root_ball = 0.3;
    r.vegetation.settings.allowance = ohl_clearance::rules::Requirement::Fixed(8.0);
    r.vegetation.settings.steps.stepped = true;
    h.run_steps(2);
    h.get_by_label("drawing: falling tree");
    std::fs::remove_dir_all(file.parent().unwrap()).ok();
}

/// The panel docks and floats; its run's points are drawn while it is
/// open (docked or not), taken off when it closes, drawn again when it
/// opens; the colours chosen are the layers' and kept with the view
/// settings; the classes ticked are the run's.
#[test]
fn the_highlights_are_drawn_while_the_panel_is_open() {
    let (file, mut h) = opened("veg-highlights");
    run(&mut h);
    h.run_steps(2);
    let drawn = |h: &mut Harness<'_, App>| {
        let r = h.state_mut().ready().unwrap();
        (r.view3d.vegetation.grow.len(), r.plan.vegetation.grow.len())
    };
    let (n, m) = drawn(&mut h);
    assert!(n > 0 && n == m, "{n} {m}");
    let r = h.state_mut().ready().unwrap();
    if let (Some(Ok(rep)), _) = r.vegetation.result() {
        assert_eq!(rep.grow.len(), n, "every grow-in point drawn");
    }
    // Docked: still drawn.
    h.get_by_label("Dock as a panel").click();
    h.run_steps(3);
    assert!(
        h.state_mut()
            .dock()
            .find_tab(&Tab::Tool(Panel::Vegetation))
            .is_some()
    );
    assert_eq!(drawn(&mut h).0, n);
    // Its tab closed: the panel closes, its points go.
    crate::dockable::host(&h.ctx, |x| x.closed.insert(Panel::Vegetation));
    h.run_steps(3);
    assert!(!h.state_mut().ready().unwrap().vegetation.open);
    assert_eq!(drawn(&mut h), (0, 0), "taken off when closed");
    // Opened again: drawn again.
    h.state_mut().ready().unwrap().vegetation.show(0);
    h.run_steps(3);
    assert_eq!(drawn(&mut h).0, n);
    // A colour chosen: the layers' (and the view settings'), in the
    // Setup tab (Results opened by itself after the run).
    assert_eq!(
        crate::check_ui::current_tab(&h.ctx, "vegetation-panel"),
        crate::check_ui::Tab::Results
    );
    h.get_by_label("Setup").click();
    h.run_steps(2);
    h.get_by_label("colour of the grow-in points")
        .click_accesskit();
    h.run_steps(2);
    h.get_by_label_contains("Colour of the grow-in points");
    let r = h.state_mut().ready().unwrap();
    crate::vegetation::handle(
        r,
        crate::vegetation::Out {
            colors: Some([[1, 2, 3], [4, 5, 6]]),
            ..Default::default()
        },
    );
    h.run_steps(2);
    let r = h.state_mut().ready().unwrap();
    assert_eq!(r.view3d.vegetation.colors, [[1, 2, 3], [4, 5, 6]]);
    assert_eq!(
        r.model.view_prefs().vegetation_colors,
        Some([[1, 2, 3], [4, 5, 6]])
    );
    // The classes: the menu's ticks (by role: 3, 4, 5 of the ASPRS
    // scheme), one more ticked — in 4 Model, folded again in the window
    // opened anew.
    if h.query_all_by_label_contains("by role: vegetation")
        .next()
        .is_none()
    {
        crate::tests::open_model(&mut h);
    }
    let shown = h
        .query_all_by_label_contains("by role: vegetation")
        .next()
        .expect("the classes menu")
        .accesskit_node()
        .label()
        .unwrap_or_default();
    // (By its accessibility action: the colour window may lie over it.)
    h.get_by_label(&shown).click_accesskit();
    h.run_steps(2);
    let ground = h
        .query_all_by_label_contains("2 ")
        .find(|n| {
            n.accesskit_node()
                .label()
                .is_some_and(|l| l.starts_with("2 ") && l.contains("round"))
        })
        .expect("class 2 in the menu");
    ground.click();
    h.run_steps(2);
    let r = h.state_mut().ready().unwrap();
    let mut want = r.model.scheme.codes_with_role("vegetation");
    want.push(2);
    want.sort_unstable();
    assert_eq!(r.vegetation.settings.classes, want);
    std::fs::remove_dir_all(file.parent().unwrap()).ok();
}

/// A run saved in the performed checks (its settings, cases, results and
/// every point), read back the same; reopened from the library its points
/// are drawn; out of date once the points changed since.
#[test]
fn a_saved_run_reads_back_and_tells_when_the_points_changed() {
    let (file, mut h) = opened("veg-saved");
    run(&mut h);
    let before = {
        let r = h.state_mut().ready().unwrap();
        r.vegetation.result().0.unwrap().as_ref().unwrap().clone()
    };
    assert!(!before.grow.is_empty());
    {
        let r = h.state_mut().ready().unwrap();
        r.vegetation.set_save_name("trees 1");
    }
    h.run_steps(2);
    // Under the results (above the Run footer, scrolled out of sight).
    h.get_by_label("Save in Performed checks").click_accesskit();
    h.run_steps(3);
    let saved = {
        let r = h.state_mut().ready().unwrap();
        r.model.session().unwrap().report("trees 1").expect("saved")
    };
    assert_eq!(saved.check, crate::vegetation::CHECK_ID);
    let (back, _) = crate::vegetation::saved::read(&saved).unwrap();
    assert_eq!(back.spans, before.spans);
    assert_eq!(back.labels, before.labels);
    assert_eq!(back.settings, before.settings);
    assert_eq!(back.cases, before.cases);
    assert_eq!(back.grow.len(), before.grow.len());
    for (a, b) in back.grow.iter().zip(before.grow.iter()) {
        for k in 0..3 {
            assert!((a.point[k] - b.point[k]).abs() <= 0.0005);
        }
        assert_eq!(a.label, b.label);
    }
    // Reopened from the library, in a fresh panel: drawn, up to date.
    {
        let r = h.state_mut().ready().unwrap();
        r.vegetation = Default::default();
        r.check_library_out(crate::check_library::Out {
            open: Some(saved.clone()),
            ..Default::default()
        });
    }
    h.run_steps(3);
    {
        let r = h.state_mut().ready().unwrap();
        assert!(r.vegetation.open);
        assert_eq!(r.view3d.vegetation.grow.len(), before.grow.len());
        assert_eq!(r.vegetation.out_of_date(&r.model), None);
    }
    h.get_by_label_contains("saved run \"trees 1\"");
    // A point changed since: reopened, out of date.
    {
        let r = h.state_mut().ready().unwrap();
        let p = *r.model.points.iter().find(|p| p.1 == 2).unwrap();
        let mut f = crate::lidar_edit::PointsForm::of(&r.model, &[p]).unwrap();
        f.points[0].class = 1;
        let (what, command) = f.command().unwrap();
        assert!(r.perform(crate::edit::Action::Command { what, command }));
        r.vegetation = Default::default();
        r.check_library_out(crate::check_library::Out {
            open: Some(saved),
            ..Default::default()
        });
    }
    h.run_steps(3);
    let r = h.state_mut().ready().unwrap();
    assert_eq!(
        r.vegetation.out_of_date(&r.model).as_deref(),
        Some("the LiDAR points")
    );
    std::fs::remove_dir_all(file.parent().unwrap()).ok();
}

/// Questionable trees (decided 2026-11-11): vegetation points without a
/// tree base near the wires are listed — in the panel (a list of its
/// own, the verdict not green), the notes, the CSV and a saved run
/// (version 2, read back the same); a run with every base found has
/// none and is saved as version 1, as before.
#[test]
fn trees_without_a_base_are_listed_as_questionable() {
    let (file, mut h) = opened("veg-questionable");
    {
        let r = h.state_mut().ready().unwrap();
        assert!(
            r.model.ground_for_checks().is_some(),
            "the example's ground"
        );
        r.vegetation.settings.fall_in = true;
        // No ground point so near any vegetation point: none has a base.
        r.vegetation.settings.base_limit = (true, 0.1);
    }
    h.run_steps(2);
    run(&mut h);
    let report = {
        let r = h.state_mut().ready().unwrap();
        r.vegetation.result().0.unwrap().as_ref().unwrap().clone()
    };
    let n = report.questionable_points;
    assert!(n > 0, "{:?}", report.notes);
    assert_eq!(report.questionable.len() as u64, n);
    assert!(report.fall.is_empty());
    // Nearest to the wires first, each near a span, with its reason.
    assert!(
        report
            .questionable
            .windows(2)
            .all(|w| w[0].distance <= w[1].distance)
    );
    let q = &report.questionable[0];
    assert!(report.questionable_span(q).is_some());
    assert_eq!(report.why(q), "no ground point within 0.1 m");
    assert!(
        report
            .notes
            .iter()
            .any(|t| t.starts_with("NOT CHECKED, NOT ON THE SAFE SIDE: ")
                && t.contains("every one listed as questionable — ")),
        "{:?}",
        report.notes
    );
    // The panel: the list under its own heading; the verdict says them.
    h.run_steps(2);
    h.get_by_label(&crate::vegetation::questionable_title(&report));
    assert!(
        h.query_all_by_label_contains("questionable tree")
            .next()
            .is_some()
    );
    // Drawn in every view with their own mark and word, on a layer of
    // their own (2026-12-25); off with it, gone with the window.
    {
        use crate::scene::Layer;
        let r = h.state_mut().ready().unwrap();
        for o in [
            &r.view3d.vegetation,
            &r.plan.vegetation,
            &r.profile.vegetation,
        ] {
            assert_eq!(o.questionable.len() as u64, n);
            assert_eq!(o.questionable[0], q.point);
            let words = |shown: bool| {
                o.legend(|l| l != Layer::Questionable || shown)
                    .into_iter()
                    .filter(|x| x.0 == Layer::Questionable)
                    .map(|x| x.2)
                    .collect::<Vec<_>>()
            };
            assert_eq!(words(true), ["questionable trees: fall-in not checked"]);
            assert!(words(false).is_empty());
        }
        assert!(r.visible.contains(&Layer::Questionable), "on like the rest");
        // One more than listed: the legend says how many are drawn.
        let mut some = r.plan.vegetation.clone();
        some.questionable_points += 1;
        some.stale = true;
        let said = some.legend(|_| true).pop().unwrap().2;
        assert!(
            said.contains(&format!("(the {n} nearest of {} drawn)", n + 1)),
            "{said}"
        );
        assert!(said.ends_with("OUT OF DATE"), "{said}");
        let scene = crate::scene::vegetation(r.model.origin, &some, Layer::Questionable);
        let n = n as usize;
        assert_eq!(scene.counts(), (4 * n, n, 0), "a cross and a dot each");
    }
    // The CSV: a row each, where and why (with its span's structures).
    let line = h.state_mut().ready().unwrap().model.line.clone();
    let csv = report.csv(&line);
    assert!(csv.starts_with("section,span,from_structure,to_structure,kind,"));
    let rows: Vec<&str> = csv
        .lines()
        .filter(|l| l.contains(",questionable: no ground "))
        .collect();
    assert_eq!(rows.len() as u64, n);
    let header = csv.lines().next().unwrap().split(',').count();
    assert_eq!(rows[0].split(',').count(), header);
    // Saved: version 2 with them, read back the same.
    let results = crate::vegetation::saved::results(&report).unwrap();
    assert_eq!(results["version"], 2);
    {
        let r = h.state_mut().ready().unwrap();
        r.vegetation.set_save_name("questionable");
    }
    h.run_steps(2);
    h.get_by_label("Save in Performed checks").click_accesskit();
    h.run_steps(3);
    let saved = {
        let r = h.state_mut().ready().unwrap();
        r.model
            .session()
            .unwrap()
            .report("questionable")
            .expect("saved")
    };
    let (back, _) = crate::vegetation::saved::read(&saved).unwrap();
    assert_eq!(back.questionable_points, n);
    assert_eq!(back.questionable, report.questionable);
    assert_eq!(back.questionable_spans, report.questionable_spans);
    // A newer version is refused, not read without what it holds.
    let mut newer = saved.clone();
    newer.results["version"] = serde_json::json!(4);
    assert!(crate::vegetation::saved::read(&newer).is_err());
    // The ground was built from the points: nothing better to build. On
    // another one the note names Build from LiDAR (2026-12-30).
    let hint = |notes: &[String]| notes.iter().any(|t| t.contains("Build from LiDAR"));
    assert!(!hint(&report.notes), "{:?}", report.notes);
    {
        let m = &mut h.state_mut().ready().unwrap().model;
        assert!(m.ground_from_lidar);
        m.ground_from_lidar = false;
        m.ground_source = "survey file coarse.csv".into();
    }
    run(&mut h);
    let r = h.state_mut().ready().unwrap();
    let notes = &r.vegetation.result().0.unwrap().as_ref().unwrap().notes;
    assert!(hint(notes), "{notes:?}");
    std::fs::remove_dir_all(file.parent().unwrap()).ok();
    // No fall-in asked (a fresh panel): nothing is questionable, saved as
    // version 1 without the keys, as before.
    let (file, mut h) = opened("veg-questionable-none");
    {
        let r = h.state_mut().ready().unwrap();
        r.vegetation.settings.fall_in = false;
    }
    h.run_steps(2);
    run(&mut h);
    let plain = {
        let r = h.state_mut().ready().unwrap();
        r.vegetation.result().0.unwrap().as_ref().unwrap().clone()
    };
    assert_eq!(plain.questionable_points, 0);
    assert!(plain.questionable.is_empty());
    // (That the invented cloud ends beside the spans is said.)
    let not_checked = |t: &&String| t.starts_with("NOT CHECKED") && !t.contains("the point cloud");
    assert_eq!(plain.notes.iter().find(not_checked), None);
    let results = crate::vegetation::saved::results(&plain).unwrap();
    assert_eq!(results["version"], 1);
    assert!(results.get("questionable").is_none());
    let line = h.state_mut().ready().unwrap().model.line.clone();
    assert!(!plain.csv(&line).contains("questionable"));
    h.run_steps(2);
    assert!(h.query_by_label_contains("Questionable trees").is_none());
    std::fs::remove_dir_all(file.parent().unwrap()).ok();
}

/// The presets of two design-code plugins (invented, as a plugin returns
/// them): the dropdown lists them grouped by plugin (a plugin without a
/// vegetation preset says so); the vegetation preset previewed — its
/// classes 42 and 43, its clearance by voltage, which weather case exists
/// and which is created — then applied: the values in, the missing case
/// created (one undo step) and both ticked.
#[test]
fn a_plugin_preset_is_chosen_previewed_and_applied() {
    let (file, mut h) = opened("veg-preset");
    let head = "format = \"ohl-clearance-rules\"\nversion = 1\nname = \"p\"\n";
    let trees = format!(
        "{head}[check]\nlocal = true\n[wind]\nsteps = true\nstep = \"100 Pa\"\n[vegetation]\nclasses = [42, 43]\n\
         clearance = {{ by_voltage = [[0, \"2.5 m\"], [220, \"7 m\"], [380, \"9 m\"]] }}\n\
         root_ball = 0.05\nfall_through_ground = true\nfall_allowance = \"2 m\"\n\
         max_base_ground_distance = \"5 m\"\nsearch_distance = \"50 m\"\n"
    );
    let cases = "format = \"ohl-weather-cases\"\nversion = 1\n\
                 [[case]]\nname = \"max temperature\"\ndescription = \"maximum conductor temperature\"\n\
                 tags = [\"clearance\"]\ntemperature = \"80 °C\"\n\
                 [[case]]\nname = \"Test warm wind\"\ntemperature = \"60 °C\"\nwind_pressure = \"200 Pa\"\n";
    let ground = format!("{head}[[rule]]\nname = \"g\"\ntarget = \"ground\"\nvertical = \"7 m\"\n");
    let preset = |name: &str, rules: &str, weather: &str| ohl_plugins::RulePreset {
        name: name.into(),
        description: format!("{name}: invented test values"),
        rules: rules.into(),
        weather_cases: weather.into(),
    };
    let list = vec![
        crate::rule_editor::PluginPresets {
            plugin: "code-a".into(),
            dir: std::path::PathBuf::new(),
            presets: ohl_io::codes::check_rule_presets(
                "code-a",
                vec![
                    preset("ground", &ground, ""),
                    preset("trees", &trees, cases),
                ],
            ),
        },
        crate::rule_editor::PluginPresets {
            plugin: "code-b".into(),
            dir: std::path::PathBuf::new(),
            presets: ohl_io::codes::check_rule_presets(
                "code-b",
                vec![preset("ground only", &ground, "")],
            ),
        },
    ];
    {
        let w = &mut h.state_mut().ready().unwrap().rule_editor.presets;
        w.list = list;
        w.asked = true;
    }
    h.run_steps(2);
    // The dropdown: both plugins, the vegetation preset of one.
    h.get_by_value("Choose a preset…").click();
    h.run_steps(2);
    h.get_by_label("code-a");
    h.get_by_label("code-b");
    h.get_by_label("   trees").click();
    h.run_steps(2);
    assert!(
        h.query_all_by_label_contains("no preset for this").count() == 0,
        "the dropdown closed on a choice"
    );
    assert_eq!(
        h.state_mut().ready().unwrap().vegetation.preset,
        Some((0, 1))
    );
    // The preview.
    h.get_by_label_contains("weather case \"max temperature\": uses your case \"max temperature\"");
    h.get_by_label_contains("weather case \"Test warm wind\": creates \"Test warm wind\"");
    assert!(h.query_all_by_label_contains("42").count() >= 1);
    assert!(!h.state_mut().ready().unwrap().vegetation.local);
    h.get_by_label("Apply preset").click();
    h.run_steps(3);
    let entries = {
        let r = h.state_mut().ready().unwrap();
        // Use local conditions as the preset asks (2026-12-22).
        assert!(r.vegetation.local, "{:?}", r.status);
        let s = &r.vegetation.settings;
        assert_eq!(s.classes, [42, 43]);
        assert_eq!(s.clearance.at(380.0), Ok(9.0));
        assert_eq!(s.clearance.at(220.0), Ok(7.0));
        assert_eq!(s.root_ball, 0.05);
        assert!(s.fall_through_ground, "the preset's switch taken");
        assert!(s.params().fall_through_ground);
        assert_eq!(s.base_limit, (true, 5.0));
        assert_eq!(s.search, 50.0);
        assert!(s.steps.stepped && s.steps.step == 100.0);
        let names: Vec<&str> = r
            .vegetation
            .cases
            .iter()
            .map(|&k| r.model.cases[k].case.name.as_str())
            .collect();
        assert_eq!(
            names,
            ["max temperature", "Test warm wind"],
            "{:?}",
            r.status
        );
        r.model.session().unwrap().log().unwrap().len()
    };
    // The table stays editable after.
    h.state_mut().ready().unwrap().vegetation.settings.clearance =
        ohl_clearance::rules::Requirement::ByVoltage(vec![(220.0, 7.5), (380.0, 9.5)]);
    // One undo step takes the created case back.
    let r = h.state_mut().ready().unwrap();
    r.perform(crate::edit::Action::Undo);
    h.run_steps(3);
    let r = h.state_mut().ready().unwrap();
    assert!(
        !r.model
            .cases
            .iter()
            .any(|c| c.case.name == "Test warm wind")
    );
    assert_eq!(r.model.session().unwrap().log().unwrap().len(), entries + 1);
    std::fs::remove_dir_all(file.parent().unwrap()).ok();
}

/// A preset whose plugin declares a page for it (2026-11-12): beside the
/// preset chosen, *user guide (plugin) ↗* opens that page (the test
/// plugin `code-presets`' page of its preset `trees`, rendered to HTML).
#[test]
fn a_presets_own_page_opens_from_its_button() {
    let (file, mut h) = opened("veg-preset-page");
    let dir = std::path::Path::new(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../plugins/tests/code-presets"
    ))
    .to_path_buf();
    let rules = "format = \"ohl-clearance-rules\"\nversion = 1\nname = \"p\"\n\
                 [vegetation]\nclasses = [5]\n";
    {
        let r = h.state_mut().ready().unwrap();
        let w = &mut r.rule_editor.presets;
        w.list = vec![crate::rule_editor::PluginPresets {
            plugin: "code-presets".into(),
            dir,
            presets: ohl_io::codes::check_rule_presets(
                "code-presets",
                vec![ohl_plugins::RulePreset {
                    name: "trees".into(),
                    description: "invented test values".into(),
                    rules: rules.into(),
                    weather_cases: String::new(),
                }],
            ),
        }];
        w.original = w.list.clone();
        w.asked = true;
        r.vegetation.preset = Some((0, 0));
    }
    h.run_steps(2);
    h.get_by_label("user guide (code-presets) ↗").click();
    h.run_steps(2);
    let opened = crate::help::opened();
    assert!(
        opened
            .iter()
            .any(|p| p.ends_with("docs/trees.html") && p.is_file()),
        "{opened:?}"
    );
    std::fs::remove_dir_all(file.parent().unwrap()).ok();
}

/// A vegetation preset whose cases the project has under other names
/// (decided 2026-10-21): "Utility vegetation 80 °C" is the project's "max
/// temperature" (80 °C, still air) — used and ticked, nothing created;
/// its "everyday" (20 °C) is not the project's (10 °C) — created as
/// "everyday (preset)", the preview saying so. Undo takes everything
/// back.
#[test]
fn a_preset_uses_the_projects_cases_of_the_same_weather() {
    let (file, mut h) = opened("veg-preset-same");
    let rules = "format = \"ohl-clearance-rules\"\nversion = 1\nname = \"p\"\n\
                 [vegetation]\nclasses = [5]\n";
    let cases = "format = \"ohl-weather-cases\"\nversion = 1\n\
                 [[case]]\nname = \"Utility vegetation 80 °C\"\ntemperature = \"80 °C\"\n\
                 [[case]]\nname = \"everyday\"\ntemperature = \"20 °C\"\n";
    {
        let r = h.state_mut().ready().unwrap();
        let w = &mut r.rule_editor.presets;
        w.list = vec![crate::rule_editor::PluginPresets {
            plugin: "code-a".into(),
            dir: std::path::PathBuf::new(),
            presets: ohl_io::codes::check_rule_presets(
                "code-a",
                vec![ohl_plugins::RulePreset {
                    name: "trees".into(),
                    description: "invented test values".into(),
                    rules: rules.into(),
                    weather_cases: cases.into(),
                }],
            ),
        }];
        w.original = w.list.clone();
        w.asked = true;
        r.vegetation.preset = Some((0, 0));
    }
    h.run_steps(2);
    let (names, entries) = {
        let r = h.state_mut().ready().unwrap();
        let names: Vec<String> = r.model.cases.iter().map(|c| c.case.name.clone()).collect();
        (names, r.model.session().unwrap().log().unwrap().len())
    };
    h.get_by_label_contains(
        "weather case \"Utility vegetation 80 °C\": uses your case \"max temperature\"",
    );
    h.get_by_label_contains(
        "weather case \"everyday\": creates \"everyday (preset)\" (your \"everyday\" has other",
    );
    h.get_by_label("Apply preset").click();
    h.run_steps(3);
    let steps = {
        let r = h.state_mut().ready().unwrap();
        let now: Vec<&str> = r.model.cases.iter().map(|c| c.case.name.as_str()).collect();
        assert_eq!(now.len(), names.len() + 1, "{now:?}");
        assert!(!now.contains(&"Utility vegetation 80 °C"), "{now:?}");
        let ticked: Vec<&str> = r
            .vegetation
            .cases
            .iter()
            .map(|&k| r.model.cases[k].case.name.as_str())
            .collect();
        assert_eq!(
            ticked,
            ["max temperature", "everyday (preset)"],
            "{:?}",
            r.status
        );
        let everyday = r
            .model
            .cases
            .iter()
            .find(|c| c.case.name == "everyday")
            .unwrap();
        assert_eq!(everyday.case.temperature.celsius(), 10.0);
        r.model.session().unwrap().log().unwrap().len() - entries
    };
    // One change: Undo gives the project's cases as before.
    assert_eq!(steps, 1);
    let r = h.state_mut().ready().unwrap();
    r.perform(crate::edit::Action::Undo);
    h.run_steps(3);
    let r = h.state_mut().ready().unwrap();
    let back: Vec<String> = r.model.cases.iter().map(|c| c.case.name.clone()).collect();
    assert_eq!(back, names);
    std::fs::remove_dir_all(file.parent().unwrap()).ok();
}

/// One big combined preset (40 clearance rules and a `[vegetation]`
/// table; decided 2026-10-21: presets are per check): the vegetation panel
/// lists it, takes no rule and brings only its own cases — "Veg hot"
/// (80 °C) uses the project's "max temperature", "Veg wind" is created;
/// none of the clearance rules' cases.
#[test]
fn the_vegetation_panel_takes_only_its_part_of_a_big_preset() {
    let (file, mut h) = opened("veg-preset-big");
    {
        let r = h.state_mut().ready().unwrap();
        let w = &mut r.rule_editor.presets;
        w.list = vec![crate::rule_editor::PluginPresets {
            plugin: "code-big".into(),
            dir: std::path::PathBuf::new(),
            presets: Ok(vec![crate::preset_cases::tests::big_preset("")]),
        }];
        w.original = w.list.clone();
        w.asked = true;
        r.vegetation.preset = Some((0, 0));
    }
    h.run_steps(2);
    let names: Vec<String> = {
        let r = h.state_mut().ready().unwrap();
        r.model.cases.iter().map(|c| c.case.name.clone()).collect()
    };
    h.get_by_label_contains("weather case \"Veg hot\": uses your case \"max temperature\"");
    h.get_by_label_contains("weather case \"Veg wind\": creates \"Veg wind\"");
    assert_eq!(h.query_all_by_label_contains("\"V hot\"").count(), 0);
    h.get_by_label("Apply preset").click();
    h.run_steps(3);
    let r = h.state_mut().ready().unwrap();
    let added: Vec<String> = r
        .model
        .cases
        .iter()
        .map(|c| c.case.name.clone())
        .filter(|n| !names.contains(n))
        .collect();
    assert_eq!(added, ["Veg wind"], "{:?}", r.status);
    let ticked: Vec<&str> = r
        .vegetation
        .cases
        .iter()
        .map(|&k| r.model.cases[k].case.name.as_str())
        .collect();
    assert_eq!(ticked, ["max temperature", "Veg wind"]);
    assert_eq!(r.vegetation.settings.classes, [5]);
    std::fs::remove_dir_all(file.parent().unwrap()).ok();
}

/// The scope (decided 2026-10-27: "some of them we will model but we
/// don't need them checked"): a circuit unticked, the run checks only the
/// others' spans; the choice is kept in the project (a project setting
/// per project line) and read back by a fresh window.
#[test]
fn a_circuit_unticked_is_not_checked_and_the_choice_is_kept() {
    let (file, mut h) = opened("veg-scope");
    run(&mut h);
    let (all, circuit_of) = {
        let r = h.state_mut().ready().unwrap();
        let rep = r.vegetation.result().0.unwrap().as_ref().unwrap().clone();
        let circuit_of: std::collections::BTreeMap<String, String> = r
            .model
            .line
            .sections
            .iter()
            .map(|s| (s.id.clone(), s.circuit_name.clone()))
            .collect();
        (rep.spans, circuit_of)
    };
    let circuits = crate::check_ui::circuits_of(&h.state_mut().ready().unwrap().model.line);
    assert!(circuits.len() >= 2, "{circuits:?}");
    // The circuit of the first span found: unticked.
    let dropped = circuit_of[&all[0].section].clone();
    {
        let r = h.state_mut().ready().unwrap();
        r.vegetation.scope.circuits = Some(
            circuits
                .iter()
                .filter(|c| **c != dropped)
                .cloned()
                .collect(),
        );
    }
    h.run_steps(3);
    // Back on Setup to run again (Results opened after the first run).
    h.get_by_label("Setup").click();
    h.run_steps(2);
    run(&mut h);
    let r = h.state_mut().ready().unwrap();
    let rep = r.vegetation.result().0.unwrap().as_ref().unwrap().clone();
    // (The other circuit has no vegetation near it in this example: no
    // span of the circuit unticked is left.)
    assert!(!all.is_empty());
    assert!(
        rep.spans.iter().all(|s| circuit_of[&s.section] != dropped),
        "no span of {dropped}"
    );
    assert!(rep.notes.iter().any(|n| n.starts_with("scope: ")));
    // Kept in the project: a fresh window reads it back.
    let line = r.model.session().unwrap().current_line().to_owned();
    let kept = r
        .model
        .session()
        .unwrap()
        .setting(&format!("{}.{line}", crate::vegetation::SETTING))
        .unwrap()
        .expect("kept in the project");
    assert!(kept.contains("\"circuits\""), "{kept}");
    r.vegetation = Default::default();
    h.run_steps(2);
    let r = h.state_mut().ready().unwrap();
    assert_eq!(
        r.vegetation
            .scope
            .circuits
            .as_ref()
            .map(|c| c.contains(&dropped)),
        Some(false)
    );
    std::fs::remove_dir_all(file.parent().unwrap()).ok();
}

/// The calculation chosen (decided 2026-11-01) is kept with the settings
/// and read back.
#[test]
fn the_vegetation_calculation_reads_back() {
    use crate::vegetation::Settings;
    let s = Settings {
        calculation: Some(ohl_line::condition::Calculation::LOAD_RS),
        ..Settings::default()
    };
    let (back, _) = Settings::from_json(&s.to_json(&[])).unwrap();
    assert_eq!(back.calculation, s.calculation);
}

/// The window's user guide buttons open its own page (decided 2026-11-12:
/// every check window "with a helper page"): each section they link to
/// is a heading of `docs/user-guide/vegetation.md` (mdBook's anchors:
/// lower case, spaces as `-`, punctuation dropped).
#[test]
fn the_user_guide_buttons_open_the_vegetation_page() {
    assert_eq!(crate::vegetation::GUIDE, "user-guide/vegetation");
    let text = std::fs::read_to_string(crate::tests::root().join("docs/user-guide/vegetation.md"))
        .unwrap();
    let anchors: Vec<String> = text
        .lines()
        .filter_map(|l| l.strip_prefix('#'))
        .map(|h| {
            h.trim_start_matches('#')
                .trim()
                .to_lowercase()
                .chars()
                .filter_map(|c| match c {
                    ' ' => Some('-'),
                    c if c.is_alphanumeric() || c == '-' || c == '_' => Some(c),
                    _ => None,
                })
                .collect()
        })
        .collect();
    // The sections' buttons (1, 2, 3, 5) and the headings' (Grow-in,
    // Fall-in, Wire positions, Search).
    for a in [
        "1-what-it-checks",
        "2-scope",
        "3-rules",
        "5-colours-in-the-views",
        "grow-in",
        "fall-in",
        "wire-positions",
        "search",
    ] {
        assert!(anchors.iter().any(|x| x == a), "{a} not in {anchors:?}");
    }
}

/// A windy case with neither the swing arc nor the wind steps: only the
/// blowouts are checked — said in the window and in the results, not on
/// the safe side (2026-11-12); with the arc, not said.
#[test]
fn only_the_blowouts_is_said_not_on_the_safe_side() {
    let (file, mut h) = opened("veg-blowouts");
    let r = h.state_mut().ready().unwrap();
    let windy = r
        .model
        .cases
        .iter()
        .position(|c| c.case.wind_pressure.si() > 0.0)
        .expect("a windy case");
    r.vegetation.cases = vec![windy];
    r.vegetation.settings.arc = false;
    r.vegetation.settings.steps.stepped = false;
    h.run_steps(3);
    h.get_by_label(crate::vegetation::BLOWOUTS_ONLY);
    run(&mut h);
    let r = h.state_mut().ready().unwrap();
    let Some(Ok(report)) = r.vegetation.result().0 else {
        panic!("a report");
    };
    assert!(
        report
            .notes
            .iter()
            .any(|n| n == crate::vegetation::BLOWOUTS_ONLY)
    );
    r.vegetation.settings.arc = true;
    // (The run is out of date now: the line saying so moves the tabs.)
    h.run_steps(2);
    h.get_by_label("Setup").click();
    h.run_steps(3);
    assert!(h.query_by_label(crate::vegetation::BLOWOUTS_ONLY).is_none());
    std::fs::remove_dir_all(file.parent().unwrap()).ok();
}

/// Unbalanced ice whose solves fail is said in the results as not checked
/// (2026-12-29: before, only the number of those that did not).
#[test]
fn unbalanced_ice_left_out_is_said() {
    let (file, mut h) = opened("veg-ice-left-out");
    let r = h.state_mut().ready().unwrap();
    // 1 km of ice, the most its field takes: the solves end without a
    // solution.
    r.vegetation.settings.ice = (crate::vegetation::Ice::Thickness, 1e6);
    run(&mut h);
    let r = h.state_mut().ready().unwrap();
    let Some(Ok(report)) = r.vegetation.result().0 else {
        panic!("a report");
    };
    let mark = ohl_clearance::not_checked::MARK;
    let said = format!("{mark}: unbalanced ice: ");
    assert!(
        (report.notes.iter()).any(|n| n.starts_with(&said) && n.contains("solves left out")),
        "{:#?}",
        report.notes
    );
    std::fs::remove_dir_all(file.parent().unwrap()).ok();
}

/// Grow-in by a rectangle chosen in the window (2026-12-25): its two
/// fields in place of c; every point found radially found with both
/// distances c; the table, the CSV and the saved run (version 3) with the
/// two distances, read back the same; the way not taken changes nothing.
#[test]
fn grow_in_by_a_rectangle() {
    use ohl_clearance::rules::Requirement;
    let (file, mut h) = opened("veg-rectangle");
    {
        let r = h.state_mut().ready().unwrap();
        r.vegetation.settings.clearance = Requirement::Fixed(40.0);
        r.vegetation.settings.fall_in = false;
    }
    h.run_steps(2);
    run(&mut h);
    let of = |h: &mut Harness<'_, App>| {
        let r = h.state_mut().ready().unwrap();
        r.vegetation.result().0.unwrap().as_ref().unwrap().clone()
    };
    let radial = of(&mut h);
    assert!(!radial.grow.is_empty());
    assert!(radial.spans.iter().all(|s| s.nearest_gap.is_none()));
    let saved = crate::vegetation::saved::results(&radial).unwrap();
    assert_eq!(saved["version"], 1);
    h.get_by_label("Setup").click();
    h.run_steps(2);
    h.get_by_label("drawing: grow-in");
    h.get_by_label("across and up (a rectangle)").click();
    h.run_steps(2);
    h.get_by_label("drawing: grow-in by a rectangle");
    h.get_by_label("horizontal distance [m]");
    h.get_by_label("vertical distance [m]");
    assert!(h.query_by_label("required clearance c [m]").is_none());
    {
        let r = h.state_mut().ready().unwrap();
        assert!(r.vegetation.settings.by_rectangle);
        assert!(
            r.vegetation.out_of_date(&r.model).is_some(),
            "asked otherwise"
        );
        r.vegetation.settings.across = Requirement::Fixed(40.0);
        r.vegetation.settings.up = Requirement::Fixed(40.0);
    }
    h.run_steps(2);
    run(&mut h);
    let found = of(&mut h);
    assert!(found.grow.len() >= radial.grow.len());
    for p in radial.grow.iter() {
        assert!(found.grow.iter().any(|q| q.point == p.point), "{p:?}");
    }
    let s = &found.spans[0];
    assert_eq!((s.required, s.required_up), (40.0, Some(40.0)));
    let [across, up, margin] = s.nearest_gap.unwrap();
    assert!(margin < 0.0 && (across - 40.0).max(up - 40.0) >= margin - 1e-9);
    // The radial distance is not used now: changing it changes nothing.
    {
        let r = h.state_mut().ready().unwrap();
        r.vegetation.settings.clearance = Requirement::Fixed(3.0);
        assert_eq!(r.vegetation.out_of_date(&r.model), None);
        r.vegetation.settings.up = Requirement::Fixed(3.0);
        assert!(r.vegetation.out_of_date(&r.model).is_some());
        r.vegetation.settings.up = Requirement::Fixed(40.0);
    }
    h.run_steps(2);
    h.get_by_label_contains("Across × up [m]");
    h.get_by_label_contains("m to the rectangle with growth and buffer");
    let line = h.state_mut().ready().unwrap().model.line.clone();
    let csv = found.csv(&line);
    let cells: std::collections::BTreeSet<usize> =
        csv.lines().map(|l| l.split(',').count()).collect();
    assert!(
        csv.lines()
            .next()
            .unwrap()
            .ends_with(",across_m,up_m,required_up_m")
    );
    // (A case's name holding a comma is one cell in quotes.)
    assert!(!cells.is_empty() && csv.lines().any(|l| l.ends_with(",40.000")));
    // Saved: version 3, read back.
    let results = crate::vegetation::saved::results(&found).unwrap();
    assert_eq!(results["version"], 3);
    {
        let r = h.state_mut().ready().unwrap();
        r.vegetation.set_save_name("rectangle");
    }
    h.run_steps(2);
    h.get_by_label("Save in Performed checks").click_accesskit();
    h.run_steps(3);
    let r = h.state_mut().ready().unwrap();
    let saved = r
        .model
        .session()
        .unwrap()
        .report("rectangle")
        .expect("saved");
    let (back, _) = crate::vegetation::saved::read(&saved).unwrap();
    assert_eq!(back.spans, found.spans);
    assert!(back.settings.by_rectangle);
    assert_eq!(back.settings.up, Requirement::Fixed(40.0));
    std::fs::remove_dir_all(file.parent().unwrap()).ok();
}

/// The findings in work sites (2026-12-25): the table by work site, a
/// site clicked listing its points and brought into the views; another
/// grouping distance groups the same findings again, the run not out of
/// date; a saved run has the same sites, one saved before them says to run
/// it again.
#[test]
fn the_findings_in_work_sites() {
    use crate::vegetation_sites::{NO_PLACES, Shown, SitesView};
    let file = forest("veg-sites");
    let mut h = harness(load(&file), false);
    h.run_steps(3);
    {
        let r = h.state_mut().ready().unwrap();
        r.vegetation.show(0);
        r.vegetation.settings.clearance = ohl_clearance::rules::Requirement::Fixed(6.0);
    }
    h.run_steps(3);
    run(&mut h);
    h.run_steps(2);
    let report = {
        let r = h.state_mut().ready().unwrap();
        r.vegetation.result().0.unwrap().as_ref().unwrap().clone()
    };
    // Every point found is one finding, a danger tree that also grows in
    // at the same span once with both margins.
    let list = report.findings().listed();
    let count =
        |f: fn(&ohl_clearance::work_sites::Finding) -> bool| list.iter().filter(|x| f(x)).count();
    assert_eq!(count(|f| f.grow.is_some()), report.grow.len());
    assert_eq!(count(|f| f.fall.is_some()), report.fall.len());
    assert!(count(|f| f.grow.is_some() && f.fall.is_some()) > 0);
    assert!(list.iter().all(|f| f.margin() < 0.0));
    let sites = ohl_clearance::work_sites::work_sites(&list, 10.0);
    // The clumps lie 80 m apart: a site each.
    assert!(sites.sites.len() > 5, "{}", sites.sites.len());
    let all: usize = sites.sites.iter().map(|s| s.findings.len()).sum();
    assert_eq!(all, list.len());
    // The table.
    h.get_by_label(&format!("by work site ({})", sites.sites.len()))
        .click();
    h.run_steps(2);
    h.get_by_label_contains("grouping distance [m]");
    h.get_by_label("Worst grow-in [m]");
    // The questionable trees' list open below, the table still shows five
    // rows whole (2026-12-26; before, two).
    let bottom = h.get_by_label_contains("Questionable trees (").rect().top();
    let seen = sites.sites.iter().filter(|s| {
        let at = format!("{:.1}, {:.1}", s.centre[0], s.centre[1]);
        let row = h.query_by_label(&at);
        row.is_some_and(|n| n.rect().bottom() < bottom)
    });
    assert!(seen.count() >= 5);
    // What is reserved below the table is enough: the window does not grow
    // frame after frame.
    let footer = |h: &Harness<'_, App>| h.get_by_label("Run").rect().top();
    let at = footer(&h);
    h.run_steps(10);
    assert_eq!(footer(&h), at);
    h.get_by_label("by span").click();
    h.run_steps(10);
    assert_eq!(footer(&h), at);
    h.get_by_label(&format!("by work site ({})", sites.sites.len()))
        .click();
    h.run_steps(2);
    {
        // Another distance: the same findings in other sites, not run
        // again.
        let r = h.state_mut().ready().unwrap();
        assert_eq!(r.vegetation.sites.shown, Shown::Sites);
        r.vegetation.settings.site_distance = 200.0;
        assert_eq!(r.vegetation.out_of_date(&r.model), None);
    }
    h.run_steps(2);
    let fewer = ohl_clearance::work_sites::work_sites(&list, 200.0);
    assert!(fewer.sites.len() < sites.sites.len());
    h.get_by_label(&format!("by work site ({})", fewer.sites.len()));
    h.state_mut()
        .ready()
        .unwrap()
        .vegetation
        .settings
        .site_distance = 10.0;
    h.run_steps(2);
    // The first site, by the spans in its row: its points listed.
    let names = {
        let r = h.state_mut().ready().unwrap();
        report.span_names(&r.model.line)
    };
    let words = ohl_clearance::work_sites::spans_words(&sites.sites[0], &names);
    assert!(h.query_all_by_label(&words).next().is_some());
    let [x, y] = sites.sites[0].centre;
    h.get_by_label(&format!("{x:.1}, {y:.1}")).click();
    h.run_steps(3);
    h.get_by_label("points of site 1");
    let points = sites.sites[0].findings.len();
    h.get_by_label(&format!("{points} of {points} rows shown"));
    {
        let r = h.state_mut().ready().unwrap();
        let v = &r.vegetation.sites;
        assert_eq!((v.shown, v.site), (Shown::Points, 0));
        if let Some(cam) = &r.view3d.camera {
            let c = sites.sites[0].centre;
            let d = (cam.target[0] - c[0]).hypot(cam.target[1] - c[1]);
            assert!(d <= sites.sites[0].length, "{d}");
        }
    }
    // Saved and read back: the same sites (the margins to the millimetre,
    // rounded down).
    h.state_mut()
        .ready()
        .unwrap()
        .vegetation
        .set_save_name("sites");
    h.run_steps(2);
    h.get_by_label("Save in Performed checks").click_accesskit();
    h.run_steps(3);
    let r = h.state_mut().ready().unwrap();
    let mut saved = r.model.session().unwrap().report("sites").expect("saved");
    let (back, _) = crate::vegetation::saved::read(&saved).unwrap();
    assert!(back.placed);
    let mut view = SitesView::default();
    let (found, again) = view.grouped(&back, (1, 1), 10.0).unwrap();
    assert_eq!(found.count(), list.len());
    let told = |w: &ohl_clearance::work_sites::WorkSites| {
        let mut v: Vec<_> = w
            .sites
            .iter()
            .map(|s| (s.points, s.grow_in, s.fall_in, s.spans.len()))
            .collect();
        v.sort_unstable();
        v
    };
    assert_eq!(told(again), told(&sites));
    // Saved before: no places, no sites, said.
    for k in ["places", "grow_in_places", "fall_in_places"] {
        saved.results.as_object_mut().unwrap().remove(k).expect(k);
    }
    let (old, _) = crate::vegetation::saved::read(&saved).unwrap();
    assert!(!old.placed && old.grow.len() == back.grow.len());
    assert!(view.grouped(&old, (2, 1), 10.0).is_none());
    assert!(NO_PLACES.contains("run the check again"));
    std::fs::remove_dir_all(file.parent().unwrap()).ok();
}

/// Many findings (2026-12-27): grouped into work sites and placed along
/// the profile on threads of their own, a few frames after the result came;
/// the same sites and the same places as made at once, bit for bit.
#[test]
fn a_large_result_is_taken_over_frames_the_same() {
    use crate::vegetation_sites::{Look, SitesView};
    let file = forest("veg-threads");
    let mut h = harness(load(&file), false);
    h.run_steps(3);
    {
        let r = h.state_mut().ready().unwrap();
        r.vegetation.show(0);
        r.vegetation.settings.clearance = ohl_clearance::rules::Requirement::Fixed(6.0);
    }
    h.run_steps(3);
    run(&mut h);
    let r = h.state_mut().ready().unwrap();
    let report = r.vegetation.result().0.unwrap().as_ref().unwrap().clone();
    let list = report.findings().listed();
    assert!(list.len() > 100);
    struct Off;
    impl Drop for Off {
        fn drop(&mut self) {
            crate::off_thread::set_always(false);
        }
    }
    let _off = Off;
    crate::off_thread::set_always(true);
    let ctx = eframe::egui::Context::default();
    let mut view = SitesView::default();
    let mut wait = |distance: f64| {
        let t = std::time::Instant::now();
        let first = view.look(&ctx, &report, (1, 1), distance);
        while view.look(&ctx, &report, (1, 1), distance) != Look::There {
            assert!(t.elapsed().as_secs() < 60, "never grouped");
            std::thread::yield_now();
        }
        let (found, sites) = view.grouped(&report, (1, 1), distance).unwrap();
        assert_eq!(found.listed(), list);
        assert_eq!(
            *sites,
            ohl_clearance::work_sites::work_sites(&list, distance)
        );
        first
    };
    assert_eq!(wait(10.0), Look::Making);
    // Another distance, then the first again.
    assert_eq!(wait(200.0), Look::Making);
    assert_eq!(wait(10.0), Look::Making);
    // The profile's places.
    let overlay = crate::vegetation::Overlay::of(&report, [[0; 3]; 2]);
    let views = r.model.alignment_views();
    let centreline = views[0].centreline(&r.model.line);
    let [grow, fall, questionable] = crate::profile::place_vegetation(&centreline, &overlay);
    let along = |p: [f64; 3]| ohl_line::route::project(&centreline, p);
    assert!(grow.iter().copied().eq(overlay.grow.points().map(along)));
    assert!(fall.iter().copied().eq(overlay.fall.points().map(along)));
    assert!(
        questionable
            .iter()
            .copied()
            .eq(overlay.questionable.iter().map(|p| along(*p)))
    );
    std::fs::remove_dir_all(file.parent().unwrap()).ok();
}

/// The files for maps (2026-12-25): the synthetic line's coordinates are
/// invented, so no KML, and the window says why; the shapefiles are
/// written, and the KML once the line has a known system; a run out of
/// date is not written.
#[test]
fn the_findings_for_maps() {
    use crate::vegetation_sites::{Map, SitesView};
    let (file, mut h) = opened("veg-maps");
    run(&mut h);
    h.run_steps(2);
    h.get_by_label("Shapefiles…");
    h.get_by_label("KML…").click();
    h.run_steps(2);
    h.get_by_label_contains("coordinate system");
    let r = h.state_mut().ready().unwrap();
    let report = r.vegetation.result().0.unwrap().as_ref().unwrap().clone();
    let mut line = r.model.line.clone();
    let mut view = SitesView::default();
    let mut file_of = |what, line: &ohl_line::Line, stale| {
        view.map_file(what, &report, line, (1, 1), 10.0, stale, |name, write| {
            let path = file.with_file_name(name);
            write(&path).unwrap();
            (name.to_owned(), std::fs::read(&path).unwrap())
        })
    };
    let e = file_of(Map::Kml, &line, None).unwrap_err();
    assert!(e.contains("coordinate system"), "{e}");
    let (name, zip) = file_of(Map::Shapefiles, &line, None).unwrap();
    assert_eq!(name, "vegetation-shapefiles.zip");
    assert!(zip.starts_with(b"PK"));
    let e = file_of(Map::Shapefiles, &line, Some("the line")).unwrap_err();
    assert!(e.contains("the line changed since this run"), "{e}");
    line.crs = "EPSG:2056".into();
    let (name, kml) = file_of(Map::Kml, &line, None).unwrap();
    assert_eq!(name, "vegetation.kml");
    let kml = String::from_utf8(kml).unwrap();
    assert!(kml.contains("<name>work site 1</name>"));
    let points = report.findings().count();
    assert!(kml.matches("<Placemark>").count() > points);
    std::fs::remove_dir_all(file.parent().unwrap()).ok();
}

/// Points are read as far as the check looks, by the distance at the
/// wires' voltage (2026-12-25): 1 m + 0.355 m/kV above 0 is 79.1 m at the
/// line's 220 kV. With a search distance of 1 m the same points are found
/// as with 79.1 m given for every wire; before, they were read within
/// 6 m of the spans, by the base alone.
#[test]
fn points_are_read_as_far_as_the_distance_by_voltage() {
    use ohl_clearance::rules::Requirement;
    let (file, mut h) = opened("veg-reach");
    let mut found = |clearance: Requirement| {
        let r = h.state_mut().ready().unwrap();
        r.vegetation.show(0);
        r.vegetation.settings.fall_in = false;
        r.vegetation.settings.search = 1.0;
        r.vegetation.settings.clearance = clearance;
        h.run_steps(3);
        run(&mut h);
        let r = h.state_mut().ready().unwrap();
        let mut found: Vec<_> = {
            let report = r.vegetation.result().0.unwrap().as_ref().unwrap();
            let at = |p: &[f64; 3]| p.map(|v| (v * 1000.0).round() as i64);
            report.grow.iter().map(|p| at(&p.point)).collect()
        };
        found.sort_unstable();
        found
    };
    let by_voltage = found(Requirement::Formula {
        base: 1.0,
        per_kv: 0.355,
        above_kv: 0.0,
    });
    let one = found(Requirement::Fixed(1.0 + 0.355 * 220.0));
    assert!(one.len() > 100, "{}", one.len());
    assert_eq!(by_voltage, one);
    std::fs::remove_dir_all(file.parent().unwrap()).ok();
}

/// A tree farther out than the point cloud goes is in no result: the spans
/// beside which it ends nearer than a tree can count are said (2026-12-26;
/// before, not a word). Trees and ground were scanned within 40 m of the
/// first spans only: a distance that covers says nothing of these.
#[test]
fn spans_beyond_the_scan_are_said() {
    use ohl_clearance::rules::Requirement;
    let file = forest("veg-scan");
    let mut h = harness(load(&file), false);
    h.run_steps(3);
    let mut note = |clearance: f64| {
        let r = h.state_mut().ready().unwrap();
        r.vegetation.show(0);
        r.vegetation.settings.fall_in = false;
        r.vegetation.settings.clearance = Requirement::Fixed(clearance);
        h.run_steps(3);
        run(&mut h);
        let r = h.state_mut().ready().unwrap();
        let report = r.vegetation.result().0.unwrap().as_ref().unwrap();
        (report.notes.iter())
            .find(|n| n.contains("without any point nearer to"))
            .cloned()
    };
    let spans = |note: &str| -> usize {
        let n = note.split("nearer to ").nth(1).unwrap();
        n.split(' ').next().unwrap().parse().unwrap()
    };
    let near = note(2.0).expect("spans the scan does not reach");
    assert!(
        near.starts_with("NOT CHECKED, NOT ON THE SAFE SIDE"),
        "{near}"
    );
    // 60 m: beside the scanned spans too.
    let far = note(60.0).unwrap();
    assert!(spans(&far) > spans(&near), "{near}\n{far}");
    std::fs::remove_dir_all(file.parent().unwrap()).ok();
}

/// *Wire clearances* and *Thermal rating* read the points as far as their
/// rules look from the wires where they swing (2026-12-26): invented trees
/// 7 to 15 m beside the spans, 14 m required. With a corridor of 1 m the
/// same is found as with 200 m, and how far was read is said; before, only
/// the points within 1 m of the spans were looked at, without a word. The
/// spans beyond the trees' scan are said as not checked, whatever the
/// corridor.
#[test]
fn points_are_read_as_far_as_the_rules_look() {
    use crate::thermal::{ClearanceMode, ThermalWindow};
    let file = forest("rules-reach");
    let mut m = load(&file);
    let rules = ohl_clearance::RuleSet::parse(
        "[[rule]]\nname = \"Trees\"\ntarget = \"points\"\nclasses = [5]\nradial = \"14 m\"\n",
    )
    .unwrap()
    .rules;
    let case = (m.cases.iter().map(|c| &c.case))
        .max_by(|a, b| a.wind_pressure.si().total_cmp(&b.wind_pressure.si()))
        .unwrap()
        .clone();
    assert!(case.wind_pressure.si() > 0.0);
    let mut run = |corridor: f64| {
        m.sources.corridor = corridor;
        let input = crate::clearance::Input {
            solved: None,
            sections: m.line.sections.iter().map(|s| s.id.clone()).collect(),
            ..crate::clearance::Input::one_case(&m, &case, Vec::new(), Vec::new(), rules.clone())
        };
        let report = crate::clearance::run(&input).unwrap();
        let mut found: Vec<_> = (report.findings.iter())
            .map(|f| (format!("{:?}", f.wire), format!("{:.3}", f.distance)))
            .collect();
        found.sort();
        let mut w = ThermalWindow::default();
        w.mode = ClearanceMode::Limit;
        w.start(&m, rules.clone(), &eframe::egui::Context::default());
        let end = std::time::Instant::now() + std::time::Duration::from_secs(300);
        while w.running() {
            assert!(std::time::Instant::now() < end, "no limits in 300 s");
            w.poll();
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        let limits = w.limits.expect("run").expect("limits");
        let said = |notes: &[String]| {
            (notes.iter())
                .find(|n| n.starts_with("LiDAR points: read within"))
                .cloned()
        };
        let results: Vec<_> = (limits.iter())
            .map(|l| {
                let g = l.governing.as_ref();
                (l.result.clone(), g.map(|g| format!("{:.3}", g.clearance)))
            })
            .collect();
        let unscanned = |not: &ohl_clearance::NotChecked| {
            let of = |e: &ohl_clearance::not_checked::Entry| {
                let mut names: Vec<String> = e.spans.iter().map(|s| s.name()).collect();
                names.sort();
                (e.note(), names)
            };
            (not.entries().iter())
                .find(|e| e.why == ohl_clearance::not_checked::Why::ScanEnds)
                .map(of)
        };
        let of_limits: Vec<_> = limits.iter().map(|l| unscanned(&l.not_checked)).collect();
        (
            (found, results, unscanned(&report.not_checked), of_limits),
            [said(&report.notes), said(&limits[0].notes)],
        )
    };
    let (near, near_said) = run(1.0);
    let (far, far_said) = run(200.0);
    assert!(!far.0.is_empty(), "no tree too near");
    assert!(far.1.iter().any(|r| r.1.is_some()), "{:?}", far.1);
    assert_eq!(near, far);
    let (note, spans) = far.2.expect("spans beyond the scan");
    assert!(
        note.contains("rule \"Trees\": the point cloud has places without any point nearer to"),
        "{note}"
    );
    assert!(spans.len() > 3, "{spans:?}");
    assert!(far.3.iter().any(Option::is_some));
    assert_eq!(far_said, [None, None]);
    for n in near_said {
        let n = n.expect("how far was read");
        assert!(n.contains("(1 m otherwise: the model's corridor)"), "{n}");
    }
    drop(m);
    std::fs::remove_dir_all(file.parent().unwrap()).ok();
}

/// A COPC file as the point cloud (`--pointcloud survey.copc.laz`): checked
/// as the same points stored in the project are (2026-12-26: before, the
/// check refused it, though the clearance checks read it).
#[test]
fn a_copc_file_is_checked_as_a_stored_cloud_is() {
    let file = forest("veg-copc");
    let budget = ohl_core::budget::Budget::new();
    let copc = file.with_file_name("survey.copc.laz");
    {
        let store = ohl_pointcloud::Store::open(&file).unwrap();
        let cloud = store.cloud(None).unwrap();
        store
            .export_copc(&cloud, &copc, None, None, &budget)
            .unwrap();
    }
    let found = [None, Some(copc.display().to_string())].map(|pointcloud| {
        let ex = crate::tests::root().join("examples/synthetic-line");
        let model = crate::model::load(
            crate::model::Sources {
                file: file.clone(),
                library: Some(crate::tests::root().join("libraries/cables")),
                weather: Some(ex.join("weather-cases.ohlwc")),
                pointcloud,
                point_budget: 1_000_000,
                corridor: 60.0,
                user: Some("tester".into()),
                ..Default::default()
            },
            &|_| {},
        )
        .unwrap();
        let mut h = harness(model, false);
        h.run_steps(3);
        let r = h.state_mut().ready().unwrap();
        r.vegetation.show(0);
        r.vegetation.settings.clearance = ohl_clearance::rules::Requirement::Fixed(6.0);
        h.run_steps(3);
        run(&mut h);
        let r = h.state_mut().ready().unwrap();
        let report = r.vegetation.result().0.unwrap().as_ref().unwrap();
        let spans: Vec<_> = report
            .spans
            .iter()
            .map(|s| (s.section.clone(), s.span, s.encroaching, s.fall_in))
            .collect();
        (
            report.points,
            report.grow.len(),
            report.fall.len(),
            report.questionable_points,
            spans,
        )
    });
    assert!(found[0].1 > 0 && found[0].2 > 0, "{found:?}");
    assert_eq!(found[0], found[1]);
    std::fs::remove_dir_all(file.parent().unwrap()).ok();
}

/// The synthetic project with invented trees beside its first spans: a
/// ground point every 4 m, clumps of trees of 6 to 24 m now left, now
/// right of the wires, and in the second span no ground point near them
/// (as under dense firs), so that they have no tree base there.
fn forest(name: &str) -> std::path::PathBuf {
    let first = crate::tests::synthetic_project(name);
    let file = first.sources.file.clone();
    let at: Vec<[f64; 3]> = first.line.structures.iter().map(|s| s.position).collect();
    drop(first);
    let mut points = Vec::new();
    let mut add = |p: [f64; 3], class: u8| {
        points.push(ohl_lidar::LidarPoint {
            x: p[0],
            y: p[1],
            z: p[2],
            class,
            intensity: 0,
            return_number: 1,
            number_of_returns: 1,
        });
    };
    for (k, w) in at.windows(2).enumerate().take(4) {
        let (a, b) = (w[0], w[1]);
        let length = (b[0] - a[0]).hypot(b[1] - a[1]);
        if !(50.0..=800.0).contains(&length) {
            continue;
        }
        let u = [(b[0] - a[0]) / length, (b[1] - a[1]) / length];
        let place = |s: f64, off: f64, up: f64| {
            [
                a[0] + s * u[0] - off * u[1],
                a[1] + s * u[1] + off * u[0],
                a[2] + s / length * (b[2] - a[2]) + up,
            ]
        };
        // Under dense firs: no ground point there.
        let hole = |s: f64, off: f64| k == 1 && (90.0..=170.0).contains(&s) && off.abs() > 2.0;
        for i in 0..=(length / 4.0) as usize {
            for j in -10..=10 {
                let (s, off) = (4.0 * i as f64, 4.0 * f64::from(j));
                if !hole(s, off) {
                    add(place(s, off, 0.0), 2);
                }
            }
        }
        // Clumps of trees: 80 m apart along the span, 7 to 15 m beside it.
        let mut s0 = 30.0;
        let mut side = 1.0;
        while s0 < length - 20.0 {
            for t in 0..14_u32 {
                let (i, j) = (f64::from(t * 7 % 11), f64::from(t * 5 % 8));
                let (s, off) = (s0 + 2.5 * i, side * (7.0 + 1.2 * j));
                let h = 6.0 + f64::from(t * 13 % 19);
                add(place(s, off, h), 5);
                add(place(s + 0.8, off + 0.6, h - 1.5), 5);
                add(place(s - 0.7, off - 0.8, h - 2.5), 5);
            }
            s0 += 80.0;
            side = -side;
        }
    }
    ohl_pointcloud::Store::open(&file)
        .unwrap()
        .import_points(
            "invented trees",
            "",
            None,
            64.0,
            0.001,
            points,
            &ohl_core::budget::Budget::new(),
        )
        .unwrap();
    file
}

/// The window and the views with what it found, as PNGs in
/// `OHL_RENDER_PNG` (made as `USER=tester`; without it, nothing): the
/// marks in the plan, the profile and the 3D view, looked at by eye. The
/// whole screen is `vegetation-screen-<name>.png`, the window alone (the
/// user guide's) `vegetation-<name>.png`.
#[test]
fn vegetation_rendered_for_review() {
    let Some(dir) =
        ohl_core::env::var_os("OHL_RENDER_PNG").filter(|_| ohl_render::headless_device().is_ok())
    else {
        return;
    };
    assert_eq!(crate::files::user(), "tester", "made with USER=tester");
    let dir = std::path::PathBuf::from(dir);
    let file = forest("veg-review");
    let mut h = harness(load(&file), true);
    h.run_steps(3);
    let save = |h: &mut Harness<'_, App>, name: &str| {
        let image = h.render().unwrap();
        let write = |name: String, i: &image::RgbaImage| {
            crate::write_png(&dir.join(name), i.width(), i.height(), i.as_raw()).unwrap();
        };
        write(format!("vegetation-screen-{name}.png"), &image);
        // The user guide's: the window alone.
        if matches!(name, "setup" | "results" | "sites") {
            let ppp = image.width() as f32 / h.ctx.content_rect().width();
            let rect = crate::tests::tool_shots::window_rect(h, "Vegetation and danger trees")
                .expect("the window");
            let cut = crate::tests::tool_shots::crop(&image, rect, ppp);
            write(format!("vegetation-{name}.png"), &cut);
        }
    };
    {
        let r = h.state_mut().ready().unwrap();
        r.vegetation.show(0);
        r.vegetation.settings.clearance = ohl_clearance::rules::Requirement::Fixed(6.0);
    }
    h.run_steps(3);
    save(&mut h, "setup");
    for (by, name) in [(true, Some("rectangle")), (false, None)] {
        let r = h.state_mut().ready().unwrap();
        r.vegetation.settings.by_rectangle = by;
        h.run_steps(3);
        if let Some(name) = name {
            save(&mut h, name);
        }
    }
    run(&mut h);
    h.run_steps(4);
    save(&mut h, "results");
    h.get_by_label_contains("by work site (").click();
    h.run_steps(3);
    save(&mut h, "sites");
    h.state_mut().ready().unwrap().vegetation.sites.shown = crate::vegetation_sites::Shown::Points;
    h.run_steps(3);
    save(&mut h, "site-points");
    h.get_by_label("Dock as a panel").click();
    h.run_steps(3);
    for (tab, name) in [
        (Tab::Plan, "plan"),
        (Tab::Profile, "profile"),
        (Tab::View3d, "3d"),
    ] {
        h.state_mut().show_tab(tab);
        h.run_steps(3);
        save(&mut h, &format!("{name}-whole"));
        let r = h.state_mut().ready().unwrap();
        let q = {
            let rep = r.vegetation.result().0.unwrap().as_ref().unwrap();
            rep.questionable_span(&rep.questionable[0]).unwrap()
        };
        r.go_to(q);
        h.run_steps(6);
        save(&mut h, name);
    }
    std::fs::remove_dir_all(file.parent().unwrap()).ok();
}

/// The synthetic project with invented trees along every span of every
/// route, a ground point every 5 m, none in some places.
fn forest_everywhere(name: &str) -> std::path::PathBuf {
    let first = crate::tests::synthetic_project(name);
    let file = first.sources.file.clone();
    let near = ohl_lidar::Corridor::along_spans(&first.line, 45.0);
    let at: Vec<[f64; 3]> = first.line.structures.iter().map(|s| s.position).collect();
    drop(first);
    let (lo, hi) = near.bounds().unwrap();
    let steps = |k: usize| ((hi[k] - lo[k]) / 5.0) as u32;
    // The height of the nearest structure's foot.
    let foot = |x: f64, y: f64| {
        let d = |p: &[f64; 3]| (p[0] - x).hypot(p[1] - y);
        at.iter().min_by(|a, b| d(a).total_cmp(&d(b))).unwrap()[2]
    };
    let mut points = Vec::new();
    let mut add = |x: f64, y: f64, z: f64, class: u8| {
        points.push(ohl_lidar::LidarPoint {
            x,
            y,
            z,
            class,
            intensity: 0,
            return_number: 1,
            number_of_returns: 1,
        });
    };
    for i in 0..steps(0) {
        for j in 0..steps(1) {
            let (x, y) = (lo[0] + 5.0 * f64::from(i), lo[1] + 5.0 * f64::from(j));
            if !near.contains(x, y) {
                continue;
            }
            let z = foot(x, y);
            if (i / 12 + j / 9) % 5 != 0 {
                add(x, y, z, 2);
            }
            if (i * 7 + j * 13) % 5 < 2 {
                let h = 4.0 + f64::from((i * 31 + j * 17) % 23);
                add(x + 1.2, y + 0.7, z + h, 5);
                // (Two in one place, of two classes.)
                add(x + 1.2, y + 0.7, z + h, 4);
                add(x + 2.3, y - 1.1, z + 0.7 * h, 5);
            }
        }
    }
    ohl_pointcloud::Store::open(&file)
        .unwrap()
        .import_points(
            "invented trees",
            "",
            None,
            64.0,
            0.001,
            points,
            &ohl_core::budget::Budget::new(),
        )
        .unwrap();
    file
}

/// What a run of [`outcome`] covers.
#[derive(Debug, Clone, Copy)]
struct Covers {
    /// The routes worked on (none: all).
    on: &'static [&'static str],
    /// The routes ticked in its scope.
    routes: &'static [&'static str],
    /// The sections ticked in its scope (none: all).
    ticked: &'static [&'static str],
    /// The sections with something near them. (Every section of this line
    /// passes the structure its two routes share, so a route alone takes
    /// them all.)
    found: &'static [&'static str],
}

const COVERS: [Covers; 5] = {
    let all = Covers {
        on: &[],
        routes: &[],
        ticked: &[],
        found: &["S1", "S2", "S3"],
    };
    [
        all,
        Covers {
            on: &["branch"],
            ..all
        },
        Covers {
            on: &["branch"],
            routes: &["main", "branch"],
            ..all
        },
        Covers {
            ticked: &["S3"],
            found: &["S3"],
            ..all
        },
        Covers {
            routes: &["main", "branch"],
            ticked: &["S1", "S3"],
            found: &["S1", "S3"],
            ..all
        },
    ]
};

/// What a run gives: its CSV and its saved results, as text, and the
/// sections something was found at.
fn outcome(file: &std::path::Path, covers: Covers, ice: bool) -> (String, Vec<String>) {
    let (csv, results, sections) = outcome_in_parts(file, covers, ice);
    (format!("{csv}\n{results}"), sections)
}

/// [`outcome`], its CSV and its saved results apart.
fn outcome_in_parts(
    file: &std::path::Path,
    covers: Covers,
    ice: bool,
) -> (String, serde_json::Value, Vec<String>) {
    use crate::vegetation::Ice;
    let named = |r: &[&str]| r.iter().map(|r| (*r).to_owned()).collect::<Vec<_>>();
    let mut m = load(file);
    if !covers.on.is_empty() {
        m.set_work_routes(named(covers.on).into_iter().collect());
    }
    let mut h = harness(m, false);
    h.run_steps(3);
    h.state_mut().ready().unwrap().vegetation.show(1);
    h.run_steps(3);
    // (Every one of them: the project keeps those of the run before.)
    let r = h.state_mut().ready().unwrap();
    // The case with ice, and one with wind.
    let cases = r.model.cases.iter().map(|c| &c.case);
    let icy = cases
        .clone()
        .position(|c| c.ice_thickness.si() > 0.0 || c.ice_load.is_some());
    let windy = cases.clone().position(|c| c.wind_pressure.si() > 0.0);
    r.vegetation.cases = vec![icy.unwrap(), windy.unwrap()];
    r.vegetation.settings.clearance = ohl_clearance::rules::Requirement::Fixed(6.0);
    r.vegetation.settings.ice.0 = if ice { Ice::OfCase } else { Ice::Off };
    r.vegetation.scope = crate::check_ui::Scope {
        routes: named(covers.routes),
        sections: (!covers.ticked.is_empty()).then(|| named(covers.ticked)),
        ..Default::default()
    };
    h.run_steps(3);
    run(&mut h);
    let r = h.state_mut().ready().unwrap();
    let report = r.vegetation.result().0.unwrap().as_ref().unwrap();
    let results = crate::vegetation::saved::results(report).unwrap();
    let mut sections: Vec<String> = report.spans.iter().map(|s| s.section.clone()).collect();
    sections.dedup();
    let iced = report.notes.iter().any(|n| n.contains("unbalanced ice"));
    assert_eq!(iced, ice, "{:?}", report.notes);
    (report.csv(&r.model.line), results, sections)
}

/// The runs started from here go on as they are.
struct Untried;

impl Drop for Untried {
    fn drop(&mut self) {
        tried(None, None, None);
    }
}

/// How the next runs go through the points, and where they end.
fn tried(batch: Option<usize>, side: Option<f64>, ends: Option<(f64, bool)>) {
    use crate::vegetation_run::{TRIED, Tried};
    TRIED.set(Tried {
        batch,
        side,
        ends,
        whole_line: false,
    });
}

/// The rows of a CSV of trees that are questionable, and the others.
fn questionable_apart(csv: &str) -> (Vec<&str>, Vec<&str>) {
    csv.lines().partition(|l| l.contains(",questionable: "))
}

/// Some sections ticked: only the points along them are read (2026-12-29).
/// What is found, written and saved is the same to the bit as with those
/// along the whole line read, with and without unbalanced ice; the number
/// of points read is smaller. Of the trees without a base only those too
/// far from the sections to reach their wires are no longer listed.
#[test]
fn ticked_sections_read_the_points_along_them_alone() {
    use crate::vegetation_run::{TRIED, Tried};
    let _reset = Untried;
    let file = forest_everywhere("veg-ticked");
    let line = load(&file).line.clone();
    let chords = ohl_clearance::reach::Chords::of(&line);
    let mut farther = 0;
    for on in COVERS.into_iter().filter(|c| !c.ticked.is_empty()) {
        // How far from the spans of the sections ticked a row's tree is.
        let off = |row: &&str| {
            let of: Vec<f64> = (row.split(',').skip(6).take(3))
                .map(|v| v.parse().unwrap())
                .collect();
            (line.sections.iter())
                .filter(|s| on.ticked.contains(&s.id.as_str()))
                .flat_map(|s| (1..s.points.len()).map(|k| (&s.id, k - 1)))
                .map(|(id, k)| chords.off(id, k)([of[0], of[1], of[2]]))
                .fold(f64::INFINITY, f64::min)
        };
        for ice in [false, true] {
            let run = |whole_line| {
                TRIED.set(Tried {
                    whole_line,
                    ..Tried::default()
                });
                let (csv, mut results, sections) = outcome_in_parts(&file, on, ice);
                let points = results["points"].take().as_u64().unwrap();
                // (They count the points without a base.)
                let notes = results["notes"].as_array_mut().unwrap();
                let counts = [" points without a tree base ", " with no tree base "];
                notes.retain(|n| !counts.iter().any(|c| n.as_str().unwrap().contains(c)));
                (points, csv, results, sections)
            };
            let (all, along) = (run(true), run(false));
            println!(
                "{:?}, ice {ice}: {} points of {}",
                on.ticked, along.0, all.0
            );
            assert_eq!(along.3, on.found);
            let ((far, rows), (near, own)) =
                (questionable_apart(&all.1), questionable_apart(&along.1));
            assert!(own.len() > 20 && own == rows, "{on:?} {ice}: the CSV");
            for (what, was) in all.2.as_object().unwrap() {
                if !what.starts_with("questionable") {
                    assert_eq!(&along.2[what], was, "{on:?} {ice}: {what}");
                }
            }
            assert!(near.iter().all(|l| far.contains(l)), "{on:?} {ice}");
            let widest = near.iter().map(off).fold(0.0, f64::max);
            for l in far.iter().filter(|l| !near.contains(l)) {
                assert!(off(l) > widest, "{on:?} {ice}: {l}, {widest} m");
                farther += 1;
            }
            assert!(0 < along.0 && along.0 < all.0, "{on:?} {ice}");
        }
    }
    assert!(farther > 0);
    std::fs::remove_dir_all(file.parent().unwrap()).ok();
}

/// The points are checked a batch at a time, never all held (2026-12-29):
/// the same findings, CSV and saved results as with all of them checked at
/// once, bit for bit, however the line is cut into pieces, with unbalanced
/// ice (which reads them once more) and on some of the routes.
#[test]
fn points_checked_in_batches_give_the_same() {
    let _reset = Untried;
    let file = forest_everywhere("veg-batches");
    let mut seen = Vec::new();
    for on in COVERS {
        for ice in [false, true] {
            tried(Some(100_000_000), None, None);
            let want = outcome(&file, on, ice);
            assert_eq!(want.1, on.found, "{on:?}");
            // (Each of them another run.)
            assert!(!seen.contains(&want.0), "{on:?} {ice}");
            seen.push(want.0.clone());
            for (batch, side) in [
                (Some(37), None),
                (Some(1000), Some(300.0)),
                (None, Some(170.0)),
            ] {
                tried(batch, side, None);
                let got = outcome(&file, on, ice);
                assert!(
                    got == want,
                    "{on:?}, unbalanced ice {ice}, {batch:?} {side:?}"
                );
            }
        }
    }
    std::fs::remove_dir_all(file.parent().unwrap()).ok();
}

/// A run ended before its last point, by Stop or by its time limit
/// (2026-12-29): the sections checked whole have the results of a run gone
/// through; the others are NOT CHECKED by name, in the window, the CSV, the
/// saved run, the danger tree report and the files for maps, and nothing
/// passes.
#[test]
fn a_run_ended_early_keeps_the_sections_it_finished() {
    let _reset = Untried;
    let file = forest_everywhere("veg-early");
    let mut h = harness(load(&file), false);
    h.run_steps(3);
    let r = h.state_mut().ready().unwrap();
    r.vegetation.show(1);
    h.run_steps(3);
    let r = h.state_mut().ready().unwrap();
    r.vegetation.settings.clearance = ohl_clearance::rules::Requirement::Fixed(6.0);
    h.run_steps(3);
    tried(Some(50), Some(300.0), None);
    run(&mut h);
    fn report(h: &mut Harness<'_, App>) -> crate::vegetation::Report {
        let r = h.state_mut().ready().unwrap();
        r.vegetation.result().0.unwrap().as_ref().unwrap().clone()
    }
    let whole = report(&mut h);
    assert!(whole.early.is_none());
    for by_stop in [true, false] {
        tried(Some(50), Some(300.0), Some((0.9, by_stop)));
        run(&mut h);
        let got = report(&mut h);
        let early = got.early.clone().expect("ended early");
        let left: Vec<&str> = early.not_checked.iter().map(|s| s.0.as_str()).collect();
        println!("{by_stop}: {early:?}");
        let sections = h.state_mut().ready().unwrap().model.line.sections.len();
        assert_eq!(early.sections, sections);
        assert!(!left.is_empty() && left.len() < sections);
        assert!((0.9..1.0).contains(&early.share), "{}", early.share);
        assert_eq!(early.why.contains("stopped by hand"), by_stop);
        assert_eq!(early.why.contains("time limit"), !by_stop);
        // The sections finished: the same rows and points.
        let rows = |r: &crate::vegetation::Report| -> Vec<String> {
            (r.spans
                .iter()
                .filter(|s| !left.contains(&s.section.as_str())))
            .map(|s| {
                let named = |l: u32| r.label(l).to_owned();
                let worst: Vec<_> = (s.worst.iter())
                    .map(|w| (w.point, w.class, w.margin, named(w.label)))
                    .collect();
                let near = s.nearest.map(|n| (n.0, named(n.1)));
                let fall = s.worst_fall.map(|n| (n.0, named(n.1)));
                let id = (&s.section, s.span, s.encroaching, s.fall_in);
                format!("{id:?} {near:?} {fall:?} {worst:?}")
            })
            .collect()
        };
        assert!(!rows(&got).is_empty());
        assert_eq!(rows(&got), rows(&whole));
        assert_eq!(got.spans.len(), rows(&got).len(), "nothing of the others");
        let points = |r: &crate::vegetation::Report| -> Vec<String> {
            let of = |p: &crate::found_points::FoundPoint| {
                let place = &r.places[p.place as usize];
                (!left.contains(&place.0.as_str()))
                    .then(|| format!("{place:?} {:?} {:?} {}", p.point, p.base, p.margin))
            };
            (r.grow.iter().chain(r.fall.iter()))
                .filter_map(|p| of(&p))
                .collect()
        };
        assert_eq!(points(&got), points(&whole));
        assert_eq!(points(&got).len(), got.grow.len() + got.fall.len());
        // Said first, by name, on the unsafe side.
        let note = &got.notes[0];
        assert!(
            note.starts_with("NOT ALL CHECKED, NOT ON THE SAFE SIDE: "),
            "{note}"
        );
        assert!(note.contains(&left.join(", ")), "{note}");
        // In the window under *Not checked*, by a short line.
        {
            use ohl_document::notes::{Category, Weight, category, short};
            assert_eq!(category(note, Weight::Red), Category::NotChecked);
            let line = "The run ended early: the sections it had not finished are not checked";
            assert_eq!(short(note), line);
        }
        let words = format!(
            "NOT ALL CHECKED: {} of {sections} sections NOT CHECKED",
            left.len()
        );
        h.run_steps(3);
        assert!(h.query_by_label_contains(&format!("✖ {words}")).is_some());
        assert!(h.query_by_label_contains("✔").is_none());
        let r = h.state_mut().ready().unwrap();
        let csv = got.csv(&r.model.line);
        for id in &left {
            let row = format!("\n{id},,,,NOT CHECKED,,,,,,,,,,");
            assert!(csv.contains(&row), "{id}");
        }
        // Saved and read back, of a version older programs refuse.
        let saved = (r.vegetation.to_check_report(&r.model, "early")).unwrap();
        assert!(saved.summary.starts_with(&words), "{}", saved.summary);
        assert_eq!(saved.results["version"], 4);
        let (back, _) = crate::vegetation::saved::read(&saved).unwrap();
        assert_eq!(back.early, got.early);
        let mut cut = saved.clone();
        cut.results.as_object_mut().unwrap().remove("early");
        assert!(crate::vegetation::saved::read(&cut).is_err());
        // The map files (the line's own invented coordinates: shapefiles).
        let mut view = crate::vegetation_sites::SitesView::default();
        let zip = file.with_extension("zip");
        view.map_file(
            crate::vegetation_sites::Map::Shapefiles,
            &got,
            &r.model.line,
            (9, 9),
            10.0,
            None,
            |_, write| write(&zip).unwrap(),
        )
        .unwrap();
        let bytes = std::fs::read(&zip).unwrap();
        let has = |b: &[u8]| bytes.windows(b.len()).any(|w| w == b);
        assert!(has(b"sections_not_checked.shp"));
    }
    // Only some sections asked for: of the others nothing is said.
    let ticked = ["S1", "S3"].map(str::to_owned).to_vec();
    h.state_mut().ready().unwrap().vegetation.scope.sections = Some(ticked);
    h.run_steps(3);
    tried(Some(50), Some(300.0), Some((0.9, true)));
    run(&mut h);
    let some = report(&mut h).early.unwrap();
    assert_eq!((some.sections, some.not_checked.len()), (2, 1));
    assert_eq!(some.not_checked[0].0, "S3");
    // Ended before any section is checked whole: the result before stays.
    // (Its wires go as a run starts.)
    let mut before = report(&mut h);
    before.wires = None;
    tried(Some(50), Some(300.0), Some((0.0, true)));
    let r = h.state_mut().ready().unwrap();
    let ctx = eframe::egui::Context::default();
    r.vegetation.start(&r.model, &ctx);
    r.vegetation.job.end_early();
    let ended = |a: &mut App| !a.ready().unwrap().vegetation.result().1;
    until(&mut h, "the end", ended);
    assert!(report(&mut h) == before);
    // By its time limit: there is no result, and why.
    tried(Some(50), Some(300.0), Some((0.0, false)));
    h.get_by_label("Run").click();
    until(&mut h, "the start", |a| {
        a.ready().unwrap().vegetation.result().1
    });
    until(&mut h, "the end", ended);
    let r = h.state_mut().ready().unwrap();
    let why = r
        .vegetation
        .result()
        .0
        .unwrap()
        .as_ref()
        .unwrap_err()
        .clone();
    assert!(
        why.starts_with("NOT CHECKED: ended by its time limit"),
        "{why}"
    );
    std::fs::remove_dir_all(file.parent().unwrap()).ok();
}

/// Before Run: the points along the sections chosen, counted by the stored
/// squares; the time only once a run gave the rate (2026-12-29).
#[test]
fn the_points_are_counted_and_the_time_estimated_before_a_run() {
    let file = forest_everywhere("veg-plan");
    let mut h = harness(load(&file), false);
    h.run_steps(3);
    let r = h.state_mut().ready().unwrap();
    r.vegetation.show(1);
    fn shown(h: &mut Harness<'_, App>, what: &str) {
        let t = std::time::Instant::now();
        while h.query_by_label_contains(what).is_none() {
            assert!(t.elapsed().as_secs() < 60, "never shown: {what}");
            h.step();
        }
    }
    shown(
        &mut h,
        "vegetation points along them — the time is estimated once the first points",
    );
    // With a section ticked those along it: fewer.
    let number = |h: &mut Harness<'_, App>| {
        // (Not the words while they are counted.)
        shown(h, ", about ");
        let words = h
            .get_by_label_contains(", about ")
            .accesskit_node()
            .value()
            .unwrap();
        let words = words.split(", about ").nth(1).unwrap();
        let mut words = words.split(' ');
        let n: f64 = words.next().unwrap().parse().unwrap();
        n * if words.next() == Some("thousand") {
            1e3
        } else {
            1.0
        }
    };
    let whole = number(&mut h);
    let r = h.state_mut().ready().unwrap();
    r.vegetation.scope.sections = Some(vec!["S3".to_owned()]);
    h.step();
    shown(&mut h, "1 section (");
    let some = number(&mut h);
    assert!(0.0 < some && some < whole, "{some} of {whole}");
    run(&mut h);
    shown(&mut h, "at the last run's rate");
    std::fs::remove_dir_all(file.parent().unwrap()).ok();
}

/// Run stays where it is when the points' count arrives and its
/// words change (2026-12-29): a click then is not lost.
#[test]
fn run_stays_in_place_when_the_points_are_counted() {
    let file = forest_everywhere("veg-footer");
    for covers in [COVERS[0], COVERS[4]] {
        let mut h = harness(load(&file), false);
        h.run_steps(3);
        let r = h.state_mut().ready().unwrap();
        r.vegetation.show(1);
        r.vegetation.scope = crate::check_ui::Scope {
            routes: covers.routes.iter().map(|r| (*r).to_owned()).collect(),
            sections: (!covers.ticked.is_empty())
                .then(|| covers.ticked.iter().map(|s| (*s).to_owned()).collect()),
            ..Default::default()
        };
        let counting = |h: &Harness<'_, App>| {
            h.query_by_label_contains("counting the vegetation points")
                .is_some()
        };
        let top = |h: &Harness<'_, App>| h.get_by_label("Run").rect().top();
        // (Counted anew for another distance, on its own thread.)
        let mut seen = false;
        for k in 0..20 {
            let r = h.state_mut().ready().unwrap();
            r.vegetation.settings.search = 50.0 + 0.01 * f64::from(k);
            h.step();
            let (was, at) = (counting(&h), top(&h));
            std::thread::sleep(Duration::from_millis(60));
            h.step();
            if was && !counting(&h) {
                seen = true;
                assert!((top(&h) - at).abs() < 11.0, "{covers:?}: {at} {}", top(&h));
            }
        }
        assert!(seen);
        let r = h.state_mut().ready().unwrap();
        r.vegetation.settings.search = 60.0;
        h.step();
        assert!(idle(&mut h));
        h.get_by_label("Run").click();
        std::thread::sleep(Duration::from_millis(60));
        h.step();
        assert!(!idle(&mut h), "{covers:?}: the click was lost");
    }
    std::fs::remove_dir_all(file.parent().unwrap()).ok();
}

/// Whether no vegetation run was started.
fn idle(h: &mut Harness<'_, App>) -> bool {
    !h.state_mut().ready().unwrap().vegetation.job.started()
}
