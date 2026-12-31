// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Tests: labels, plugin columns, the phase distance check, calculation
//! options, spacers, defaults, load types.

use super::*;

/// Labels: several weather cases drawn give one label per section (its
/// first case); in 3D only those within the label distance of the eye
/// are built.
#[test]
fn labels_are_one_per_section_and_near_only() {
    use crate::annotations::{View, notes, object_notes};
    let mut model = synthetic();
    model.shown_cases = vec![0, 2];
    for k in 0..model.cases.len() {
        model.ensure_solved(k);
    }
    model.section_display.label[View::ThreeD as usize] = true;
    model.section_display.structure_label[View::ThreeD as usize] = true;
    let all = notes(&model, 0, View::ThreeD, None);
    assert_eq!(
        all.len(),
        model.line.sections.len(),
        "one label per section"
    );
    // Far from everything: only the structures' names (written from
    // afar); near the first structure: its other labels too.
    let s = model.line.structures[0].position;
    let far = Some(([s[0] + 1e6, s[1], s[2]], 1500.0));
    assert!(notes(&model, 0, View::ThreeD, far).is_empty());
    let names = object_notes(&model, 0, View::ThreeD, far);
    assert_eq!(names.len(), model.line.structures.len());
    assert!(
        names
            .iter()
            .all(|n| n.kind == crate::annotations::Kind::Structure)
    );
    model.section_display.point_label[View::ThreeD as usize] = true;
    assert_eq!(
        object_notes(&model, 0, View::ThreeD, far).len(),
        model.line.structures.len(),
        "points' labels near only"
    );
    let near = Some((s, 50.0));
    assert!(!object_notes(&model, 0, View::ThreeD, near).is_empty());
    assert_eq!(
        model.section_display.label_range(),
        crate::annotations::DEFAULT_LABEL_DISTANCE
    );
}

/// Plugin columns: a plugin's insulation level in the circuits table
/// (an invented column) — its default shown where not set; a value chosen goes to the
/// circuit's sections in one command; one not among its values refused.
/// Without the plugin the column still shows (unused) and the values stay,
/// through other edits and an OHL XML round trip.
#[test]
fn plugin_columns_in_tables() {
    use crate::tables::{PluginColumn, TableKind};
    let model = synthetic_project("plugin-columns");
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1500.0, 950.0))
        .build_eframe(|_| App::with_model(model, None));
    harness.run();
    let column = PluginColumn {
        table: "circuits".into(),
        key: "example.insulation_level".into(),
        title: "insulation level".into(),
        help: String::new(),
        values: vec!["low".into(), "high".into()],
        default: Some("high".into()),
        plugin: "example 0.1.0".into(),
        in_use: true,
    };
    let own = TableKind::ConductorPaths.columns().len();
    let key = {
        let r = harness.state_mut().ready().unwrap();
        r.model.plugin_columns = vec![column.clone()];
        let rows = TableKind::ConductorPaths.rows(&r.model, 0);
        let x = rows.iter().find(|x| x.cells[6].contains("S3")).unwrap();
        assert_eq!(x.cells[own], "high");
        assert!(x.defaulted[own], "the default, not set");
        // Declared for the circuits only.
        let sections = TableKind::Sections.rows(&r.model, 0);
        assert_eq!(sections[0].cells.len(), TableKind::Sections.columns().len());
        let original = x.cells[own].clone();
        r.tables
            .entry(TableKind::ConductorPaths)
            .or_default()
            .set(&x.key, own, "Low", &original);
        x.key.clone()
    };
    let before = harness
        .state_mut()
        .ready()
        .unwrap()
        .model
        .line
        .sections
        .len();
    apply_table(&mut harness, TableKind::ConductorPaths, false).unwrap();
    let ids = {
        let r = harness.state_mut().ready().unwrap();
        let line = &r.model.line;
        assert_eq!(line.sections.len(), before);
        let c = ohl_line::electrical::circuits(line)
            .into_iter()
            .find(|c| c.sections.contains(&"S3".to_owned()))
            .unwrap();
        for id in &c.sections {
            let s = line.sections.iter().find(|s| &s.id == id).unwrap();
            assert_eq!(s.fields.get(&column.key).map(String::as_str), Some("low"));
        }
        let others = line
            .sections
            .iter()
            .filter(|s| !c.sections.contains(&s.id))
            .count();
        assert!(others > 0);
        assert!(
            line.sections
                .iter()
                .filter(|s| !c.sections.contains(&s.id))
                .all(|s| s.fields.is_empty())
        );
        let rows = TableKind::ConductorPaths.rows(&r.model, 0);
        let x = rows.iter().find(|x| x.key == key).unwrap();
        assert_eq!(x.cells[own], "low");
        assert!(!x.defaulted[own]);
        // A value not among its values: refused.
        r.tables
            .entry(TableKind::ConductorPaths)
            .or_default()
            .set(&key, own, "medium", "low");
        c.sections
    };
    let err = apply_table(&mut harness, TableKind::ConductorPaths, false).unwrap_err();
    assert!(err.contains("not one of"), "{err}");
    harness
        .state_mut()
        .ready()
        .unwrap()
        .tables
        .remove(&TableKind::ConductorPaths);
    // Without the plugin: an unused column in the sections' tables, the
    // values kept.
    let n = TableKind::Sections.columns().len();
    {
        let r = harness.state_mut().ready().unwrap();
        r.model.plugin_columns.clear();
        let cols = TableKind::Sections.plugin_columns(&r.model);
        assert_eq!(cols.len(), 1);
        assert!(!cols[0].in_use && cols[0].key == column.key);
        let rows = TableKind::Sections.rows(&r.model, 0);
        let s3 = rows.iter().find(|x| x.key == "S3").unwrap();
        assert_eq!(s3.cells[n], "low");
        assert_eq!(TableKind::ConductorPaths.plugin_columns(&r.model).len(), 1);
    }
    set_cell(
        &mut harness,
        TableKind::Sections,
        "S3",
        "description",
        "kept its level",
    );
    apply_table(&mut harness, TableKind::Sections, false).unwrap();
    let r = harness.state_mut().ready().unwrap();
    let s3 = r.model.line.sections.iter().find(|s| s.id == "S3").unwrap();
    assert_eq!(s3.description, "kept its level");
    assert_eq!(s3.fields.get(&column.key).map(String::as_str), Some("low"));
    // The OHL XML keeps them.
    let back = ohl_io::ohlxml::from_xml(&ohl_io::ohlxml::to_xml(&r.model.line)).unwrap();
    for id in &ids {
        let s = back.sections.iter().find(|s| &s.id == id).unwrap();
        assert_eq!(s.fields.get(&column.key).map(String::as_str), Some("low"));
    }
}

/// The Swiss LeV plugin in use, when this checkout has it (kept apart
/// from the public code: the private plugin of `local-data/check`) and it
/// is built:
/// whether it is. Without the folder the test is skipped (even when the
/// plugin tests are required); with it, not built: skipped unless they
/// are.
pub(super) fn lev_plugin(h: &mut Harness<'_, App>) -> bool {
    let Some(dir) = ohl_core::env::private_plugin(&root()) else {
        eprintln!("skipping: no private plugin");
        return false;
    };
    let built = ohl_plugins::Manifest::load(&dir).is_ok_and(|m| m.entry_path().is_file());
    assert!(
        built || ohl_core::env::var_os("OHL_REQUIRE_PLUGIN_TESTS").is_none(),
        "the private plugin is not built"
    );
    if !built {
        return false;
    }
    let app = h.state_mut();
    app.plugins = crate::plugins::Plugins::load(None, None);
    app.plugins.folders = vec![dir];
    app.plugins.refresh();
    h.run();
    true
}

/// The two distance windows with the public test plugin
/// (`plugins/tests/check-distance`, an invented z of 3 m; built first,
/// else skipped): opened from its submenu; OpenOHL's *how it is
/// measured ↗* beside *the plugin's rule (check-distance) ↗*, each
/// labelled as whose it is; a run gives its pairs, each against the
/// plugin's 3 m.
#[test]
fn the_distance_windows_run_with_the_test_plugin() {
    for (entry, unequal) in [
        ("Distance between conductors (test)…", false),
        (
            "Distance between conductors under unequal wind (test)…",
            true,
        ),
    ] {
        let mut harness = Harness::builder()
            .with_size(egui::vec2(1600.0, 900.0))
            .build_eframe(|_| App::with_model(synthetic(), None));
        harness.run();
        if !super::check_shots::check_distance_plugin(&mut harness) {
            return;
        }
        harness.get_by_label("Checks").click();
        harness.run();
        harness.get_by_label_contains("Test distances").hover();
        harness.run();
        harness.get_by_label(entry).click();
        harness.run();
        assert!(harness.query_by_label("how it is measured ↗").is_some());
        // In 1 What it checks and in 3 Rules.
        assert_eq!(
            harness
                .query_all_by_label_contains("the plugin's rule (check-distance ")
                .count(),
            2
        );
        {
            let r = harness.state_mut().ready().unwrap();
            let w = if unequal {
                &mut r.unequal_wind
            } else {
                &mut r.phase_distance
            };
            assert!(w.open, "{entry}: its window");
            assert!(w.check().is_ok(), "{:?}", w.check().err());
            if w.cases.is_empty() {
                w.cases.insert(0);
            }
            w.wind_step = 300.0;
        }
        harness.run();
        harness.get_by_label("Run").click();
        let started = std::time::Instant::now();
        loop {
            harness.step();
            let r = harness.state_mut().ready().unwrap();
            let w = if unequal {
                &r.unequal_wind
            } else {
                &r.phase_distance
            };
            if let (Some(rep), false) = w.report() {
                let rep = rep.as_ref().unwrap();
                assert!(rep.pairs > 0 && !rep.rows.is_empty(), "{entry}: pairs");
                for x in &rep.rows {
                    assert!((x.required - 3.0).abs() < 1e-9, "{}", x.required);
                    assert_eq!(x.rule, "invented fixed distance");
                    assert_eq!(x.pressure.is_some(), unequal);
                }
                // The structures rigid: once, in this check's words.
                let rigid: Vec<_> = rep.notes.iter().filter(|n| n.contains("rigid")).collect();
                assert_eq!(rigid.len(), 1, "{:?}", rep.notes);
                assert!(rigid[0].contains("a code can ask a larger distance"));
                break;
            }
            assert!(started.elapsed().as_secs() < 120, "no report in 120 s");
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
    }
}

/// Checks › LeV/OLEI › Distance between conductors under unequal wind:
/// its own page, one weather case with wind (the windiest), run in the
/// background with a coarse step; each pair's two winds 60 … 100 % apart;
/// a result clicked draws its line and the pair's two conductors as
/// measured (at their winds, labelled; the case shown kept, nothing
/// solved); the page closed: both gone.
#[test]
fn the_unequal_wind_check_draws_the_pair_at_its_winds() {
    let model = synthetic();
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1600.0, 900.0))
        .build_eframe(|_| App::with_model(model, None));
    harness.run();
    if !lev_plugin(&mut harness) {
        return;
    }
    harness.get_by_label("Checks").click();
    harness.run();
    harness.get_by_label_contains("LeV/OLEI").hover();
    harness.run();
    harness
        .get_by_label("Distance between conductors under unequal wind (LeV)…")
        .click();
    harness.run();
    assert!(
        harness.state_mut().ready().unwrap().unequal_wind.open,
        "its window"
    );
    {
        let r = harness.state_mut().ready().unwrap();
        let w = &mut r.unequal_wind;
        assert!(w.check().is_ok(), "{:?}", w.check().err());
        assert_eq!(w.cases.len(), 1, "one case");
        let k = *w.cases.first().unwrap();
        assert!(r.model.cases[k].case.wind_pressure.si() > 0.0, "with wind");
        w.wind_step = 1000.0;
    }
    harness.get_by_label("Run").click();
    let started = std::time::Instant::now();
    let row = loop {
        harness.step();
        let r = harness.state_mut().ready().unwrap();
        if let (Some(rep), false) = r.unequal_wind.report() {
            let rep = rep.as_ref().unwrap();
            assert!(!rep.rows.is_empty());
            for x in &rep.rows {
                let [a, b] = x.pressure.expect("the winds");
                assert!(a.min(b) >= 0.6 * a.max(b) - 1e-6, "{a} {b}");
                assert!(x.side.is_some());
                assert!(x.rule.contains("unequal wind"), "{}", x.rule);
            }
            break rep.rows[0].clone();
        }
        assert!(started.elapsed().as_secs() < 120, "no report in 120 s");
        std::thread::sleep(std::time::Duration::from_millis(20));
    };
    // Every pair shown (Only violations unticked).
    crate::check_ui::set_only_violations(&harness.ctx, "unequal-wind-page-rows", false);
    harness.run();
    let shown = harness.state_mut().ready().unwrap().case;
    let label = format!("{} span {}", row.span[0].0, row.span[0].1 + 1);
    // (Scrolled to: the window's items have more room since 2026-10-27.)
    harness
        .query_all_by_label(&label)
        .next()
        .unwrap()
        .scroll_to_me();
    harness.run();
    harness.query_all_by_label(&label).next().unwrap().click();
    harness.run();
    assert_eq!(
        harness
            .state_mut()
            .ready()
            .unwrap()
            .view3d
            .measure
            .clone()
            .map(|m| [m.0, m.1]),
        Some(row.at)
    );
    // The two conductors as measured, drawn at once (nothing solved);
    // the case shown kept.
    let r = harness.state_mut().ready().unwrap();
    assert_eq!(r.case, shown);
    let w = &r.view3d.measure_wires;
    assert_eq!(w.len(), 2);
    assert_eq!(w[0].0, row.wires[0]);
    let [a, _] = row.pressure.unwrap();
    if a > 0.0 {
        assert!(w[0].1.contains(&format!("{a:.0} Pa")), "{}", w[0].1);
    }
    harness.state_mut().ready().unwrap().unequal_wind.open = false;
    harness.run();
    let v = &harness.state_mut().ready().unwrap().view3d;
    assert!(v.measure.is_none() && v.measure_wires.is_empty());
}

/// The distance under unequal wind saved in Performed checks and opened
/// again (decided 2026-11-04: "once it's saved in the report library, i
/// can't open it again"): its rows shown on its Results tab, its wind step
/// and share restored, a row clicked draws its pair as saved; Run runs it
/// again with them and compares with the saved report.
#[test]
fn an_unequal_wind_report_opens_again() {
    use crate::phase_distance::{Saved, UNEQUAL_WIND_CHECK_ID};
    let model = synthetic_project("unequal-wind-report");
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1600.0, 950.0))
        .build_eframe(|_| App::with_model(model, None));
    harness.run();
    if !lev_plugin(&mut harness) {
        return;
    }
    let run = |h: &mut Harness<'_, App>| {
        let started = std::time::Instant::now();
        loop {
            h.step();
            let r = h.state_mut().ready().unwrap();
            if let (Some(rep), false) = r.unequal_wind.report() {
                assert!(rep.is_ok(), "{rep:?}");
                break;
            }
            assert!(started.elapsed().as_secs() < 120, "no report in 120 s");
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        h.run();
    };
    {
        let r = harness.state_mut().ready().unwrap();
        r.unequal_wind.show(&r.model);
        r.unequal_wind.wind_step = 1000.0;
        r.unequal_wind.low_share = 0.7;
        let ctx = egui::Context::default();
        r.unequal_wind.start(&r.model, &ctx);
    }
    run(&mut harness);
    // The synthetic line's pairs are far from z: each made 0.5 m above it
    // so that the report keeps them (within 1 m of z) as a real line's.
    {
        let w = &mut harness.state_mut().ready().unwrap().unequal_wind;
        if let Some(Ok(rep)) = &mut w.job.result {
            for x in &mut rep.rows {
                x.required = x.distance - 0.5;
            }
        }
        w.table.clear();
    }
    harness.run();
    harness.get_by_label("Save").click();
    harness.run();
    let saved = {
        let r = harness.state_mut().ready().unwrap();
        let reports = r.model.editing.as_ref().unwrap().session.reports();
        assert_eq!(reports.len(), 1);
        reports[0].clone()
    };
    assert_eq!(saved.check, UNEQUAL_WIND_CHECK_ID);
    assert_eq!(saved.parameters["wind_step_pa"].as_f64(), Some(1000.0));
    let kept: Saved = serde_json::from_value(saved.results.clone()).expect("readable results");
    assert!(!kept.rows.is_empty(), "the synthetic line has pairs near z");
    assert!(
        kept.rows.iter().all(|x| x.wires.len() == 2),
        "drawn as saved"
    );
    // The window closed and set otherwise; the run forgotten.
    {
        let w = &mut harness.state_mut().ready().unwrap().unequal_wind;
        w.open = false;
        w.wind_step = 50.0;
        w.low_share = 0.9;
        w.loaded = None;
        w.job.result = None;
    }
    harness.run();
    // Opened from the library.
    harness.state_mut().ready().unwrap().check_library.show();
    harness.run();
    harness
        .state_mut()
        .ready()
        .unwrap()
        .check_library
        .select(&saved.id);
    harness.run();
    harness.get_by_label("Open").click();
    harness.run();
    let first = {
        let r = harness.state_mut().ready().unwrap();
        assert!(!r.status.as_ref().is_some_and(|s| s.1), "{:?}", r.status);
        let w = &r.unequal_wind;
        assert!(w.open);
        assert_eq!(
            w.loaded.as_ref().map(|x| x.id.as_str()),
            Some(saved.id.as_str())
        );
        assert_eq!((w.wind_step, w.low_share), (1000.0, 0.7), "parameters");
        let rep = w.report().0.unwrap().as_ref().unwrap();
        assert_eq!(rep.rows.len(), kept.rows.len());
        assert_eq!(rep.rows[0].distance, kept.rows[0].distance);
        assert!(rep.rows[0].k[0].is_nan(), "no k under unequal wind");
        rep.rows[0].clone()
    };
    assert_eq!(
        crate::check_ui::current_tab(&harness.ctx, "unequal-wind-page"),
        crate::check_ui::Tab::Results
    );
    harness.state_mut().ready().unwrap().check_library.open = false;
    crate::check_ui::set_only_violations(&harness.ctx, "unequal-wind-page-rows", false);
    harness.run();
    // The table's rows built once, not every frame (decided 2026-11-04:
    // "laggy when the results are shown").
    let built = |h: &mut Harness<'_, App>| {
        let w = &h.state_mut().ready().unwrap().unequal_wind;
        w.table.stamp()
    };
    let before = built(&mut harness);
    assert!(before.is_some(), "the table shown");
    for _ in 0..3 {
        harness.step();
    }
    assert_eq!(built(&mut harness), before, "rows made again in a frame");
    // Its rows shown; one clicked draws its pair as saved.
    let label = format!("{} span {}", first.span[0].0, first.span[0].1 + 1);
    harness
        .query_all_by_label(&label)
        .next()
        .expect("the row shown")
        .scroll_to_me();
    harness.run();
    harness.query_all_by_label(&label).next().unwrap().click();
    harness.run();
    {
        let v = &harness.state_mut().ready().unwrap().view3d;
        assert_eq!(v.measure.as_ref().map(|m| [m.0, m.1]), Some(first.at));
        assert_eq!(v.measure_wires.len(), 2);
    }
    // Run again: with its parameters, compared with the saved report.
    {
        let r = harness.state_mut().ready().unwrap();
        let ctx = egui::Context::default();
        r.unequal_wind.start(&r.model, &ctx);
    }
    run(&mut harness);
    harness.run();
    let r = harness.state_mut().ready().unwrap();
    let rep = r.unequal_wind.report().0.unwrap().as_ref().unwrap();
    assert_eq!(rep.params.wind_step_pa, Some(1000.0));
    assert_eq!(rep.params.low_share, Some(0.7));
    let c = r.unequal_wind.comparison.as_ref().expect("compared");
    assert!(c.changes.is_empty() && c.gone == 0, "{}", c.summary());
    harness
        .get_by_label_contains("Compared with the saved report")
        .hover();
}

/// Checks › LeV/OLEI › Distance between conductors (the menu the LeV
/// plugin defines; none without it): the window opens with the
/// shipped LeV values, checks the ticked case in the background (pairs
/// worst first, every circuit), and a pair's span link selects the span
/// and draws its worst station's line with d and z.
#[test]
fn the_checks_menu_opens_the_phase_distance_window() {
    let model = synthetic();
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1600.0, 900.0))
        .build_eframe(|_| App::with_model(model, None));
    harness.run();
    // Without the plugin: no LeV submenu (the plugin defines it).
    harness.get_by_label("Checks").click();
    harness.run();
    assert!(harness.query_by_label_contains("LeV").is_none());
    assert!(
        harness
            .query_by_label_contains("Distance between")
            .is_none()
    );
    harness.get_by_label("Checks").click();
    harness.run();
    if !lev_plugin(&mut harness) {
        return;
    }
    let original;
    {
        let m = &harness.state_mut().ready().unwrap().model;
        // In the span and under unequal wind.
        assert_eq!(m.checks.len(), 2, "{:?}", m.check_problems);
    }
    harness.get_by_label("Checks").click();
    harness.run();
    harness.get_by_label_contains("LeV/OLEI").hover();
    harness.run();
    harness
        .get_by_label("Distance between conductors (LeV)…")
        .click();
    harness.run();
    // A window like every check window, floating first (its 📌 docks
    // it).
    assert!(harness.state_mut().ready().unwrap().phase_distance.open);
    assert!(
        harness
            .state_mut()
            .dock()
            .find_tab(&crate::app::Tab::Tool(
                crate::dockable::Panel::PhaseDistance
            ))
            .is_none(),
        "floating"
    );
    {
        let r = harness.state_mut().ready().unwrap();
        let w = &mut r.phase_distance;
        assert!(w.file.is_none(), "the plugin's values");
        assert!(w.check().is_ok(), "{:?}", w.check().err());
        assert!(w.circuits.is_none(), "every circuit");
        // A case other than the one shown: a click shows it.
        original = r.case;
        let other = (r.case + 1) % r.model.cases.len();
        assert_ne!(other, r.case);
        w.cases = std::iter::once(other).collect();
    }
    harness.get_by_label("Run").click();
    let started = std::time::Instant::now();
    let (row, below) = loop {
        harness.step();
        let r = harness.state_mut().ready().unwrap();
        if let (Some(rep), false) = r.phase_distance.report() {
            let rep = rep.as_ref().unwrap();
            assert!(!rep.rows.is_empty());
            assert!(
                rep.rows.windows(2).all(|w| w[0].margin() <= w[1].margin()),
                "worst first"
            );
            for x in &rep.rows {
                assert!(x.distance > 0.0 && x.required > x.c);
            }
            break (
                rep.rows[0].clone(),
                rep.rows.iter().filter(|x| x.margin() < 0.0).count(),
            );
        }
        assert!(started.elapsed().as_secs() < 60, "no report in 60 s");
        std::thread::sleep(std::time::Duration::from_millis(20));
    };
    // All pairs shown, then a span link.
    // Every pair shown (Only violations unticked).
    crate::check_ui::set_only_violations(&harness.ctx, "phase-distance-page-rows", false);
    harness.run();
    let _ = below;
    let label = format!("{} span {}", row.span[0].0, row.span[0].1 + 1);
    // (Scrolled to: the window's items have more room since 2026-10-27.)
    harness
        .query_all_by_label(&label)
        .next()
        .unwrap()
        .scroll_to_me();
    harness.run();
    harness.query_all_by_label(&label).next().unwrap().click();
    harness.run();
    let r = harness.state_mut().ready().unwrap();
    assert_eq!(
        r.selection,
        Selection::Span {
            section: row.span[0].0.clone(),
            span: row.span[0].1
        }
    );
    let (a, b, text) = r.view3d.measure.clone().expect("the line drawn");
    assert_eq!([a, b], row.at);
    assert!(text.contains("d ") && text.contains("z "), "{text}");
    // The pair's sections drawn in its weather case (first), the case
    // shown for the line kept (decided 2026-10-27).
    assert_eq!(r.case, original);
    let k = r.model.section_case(&row.span[0].0, r.case);
    assert_eq!(r.model.cases[k].case.name, row.case);
    // The window closed: the line gone, the section in the cases shown.
    harness.state_mut().ready().unwrap().phase_distance.open = false;
    harness.run();
    let r = harness.state_mut().ready().unwrap();
    assert!(r.view3d.measure.is_none());
    assert!(r.model.result_case.is_none());
    assert_eq!(r.model.section_case(&row.span[0].0, r.case), original);
}

/// The library of performed checks: a run of the LeV distance between
/// conductors saved (kept with the line, logged); the line edited: the
/// report is stale; opened again: its parameters and results; run again:
/// compared with it, then replaced on request; deleted after a
/// confirmation, undo brings it back.
#[test]
fn performed_checks_are_saved_and_run_again() {
    let model = synthetic_project("performed-checks");
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1600.0, 950.0))
        .build_eframe(|_| App::with_model(model, None));
    harness.run();
    if !lev_plugin(&mut harness) {
        return;
    }
    let run = |h: &mut Harness<'_, App>| {
        let started = std::time::Instant::now();
        loop {
            h.step();
            let r = h.state_mut().ready().unwrap();
            if let (Some(rep), false) = r.phase_distance.report() {
                assert!(rep.is_ok(), "{rep:?}");
                break;
            }
            assert!(started.elapsed().as_secs() < 60, "no report in 60 s");
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        h.run();
    };
    {
        let r = harness.state_mut().ready().unwrap();
        r.phase_distance.show(&r.model);
        if r.phase_distance.cases.is_empty() {
            r.phase_distance.cases.insert(0);
        }
        let model = &r.model;
        let ctx = egui::Context::default();
        r.phase_distance.start(model, &ctx);
    }
    run(&mut harness);
    harness.get_by_label("Save").click();
    harness.run();
    let saved = {
        let r = harness.state_mut().ready().unwrap();
        let s = &r.model.editing.as_ref().unwrap().session;
        let reports = s.reports();
        assert_eq!(reports.len(), 1);
        let x = reports[0].clone();
        assert_eq!(x.id, "Distance between conductors (LeV)");
        assert_eq!(x.check, crate::phase_distance::CHECK_ID);
        assert_eq!(x.status, ohl_session::reports::ReportStatus::Draft);
        assert!(x.summary.contains("pairs"), "{}", x.summary);
        assert!(
            x.parameters["values_text"]
                .as_str()
                .unwrap()
                .contains("[[voltage]]")
        );
        assert!(
            ohl_session::reports::changed_since(&x.state, &s.check_state().unwrap()).is_empty()
        );
        x
    };
    // The line edited: stale.
    {
        let r = harness.state_mut().ready().unwrap();
        let p = r.model.line.structure("T2").unwrap().position;
        r.perform(crate::edit::Action::Command {
            what: "T2 up".into(),
            command: ohl_session::Command::MoveStructure {
                id: "T2".into(),
                position: [p[0], p[1], p[2] + 3.0],
            },
        });
        let s = &r.model.editing.as_ref().unwrap().session;
        let c = ohl_session::reports::changed_since(&saved.state, &s.check_state().unwrap());
        assert!(c.changed.contains(&"structure:T2".to_owned()), "{c:?}");
        r.check_library.show();
    }
    harness.run();
    // In the library: what changed since.
    // (The check's window beside it says so too.)
    harness
        .query_all_by_label_contains("changed since:")
        .next()
        .unwrap()
        .hover();
    // Opened again from the library (its row selected, since the
    // library is a table): its parameters and results.
    harness
        .state_mut()
        .ready()
        .unwrap()
        .check_library
        .select(&saved.id);
    harness.run();
    harness.get_by_label("Open").click();
    harness.run();
    {
        let r = harness.state_mut().ready().unwrap();
        let w = &r.phase_distance;
        assert_eq!(
            w.loaded.as_ref().map(|x| x.id.as_str()),
            Some(saved.id.as_str())
        );
        assert!(
            w.values.is_some(),
            "the values as saved; log {:?}",
            r.model.log.iter().rev().take(3).collect::<Vec<_>>()
        );
        let (rep, _) = w.report();
        let rep = rep.unwrap().as_ref().unwrap();
        let kept: crate::phase_distance::Saved =
            serde_json::from_value(saved.results.clone()).unwrap();
        assert_eq!(rep.rows, kept.rows);
        assert!(
            rep.rows
                .iter()
                .all(|x| x.margin() < crate::phase_distance::KEPT_WITHIN)
        );
    }
    harness.get_by_label_contains("stale").hover();
    // Its pairs dimmed in the 3D view, until it is run again (2026-12-25).
    let dimmed = |h: &mut Harness<'_, App>| h.state_mut().ready().unwrap().view3d.measure_stale;
    harness.run();
    assert_eq!(dimmed(&mut harness), [true, false]);
    // Run again: compared, then replaced on request.
    {
        let r = harness.state_mut().ready().unwrap();
        let ctx = egui::Context::default();
        r.phase_distance.start(&r.model, &ctx);
    }
    run(&mut harness);
    harness.run();
    assert!(
        harness
            .state_mut()
            .ready()
            .unwrap()
            .phase_distance
            .comparison
            .is_some()
    );
    assert_eq!(dimmed(&mut harness), [false, false]);
    harness
        .get_by_label_contains("Compared with the saved report")
        .hover();
    harness.get_by_label("Replace").click();
    harness.run();
    {
        let r = harness.state_mut().ready().unwrap();
        let s = &r.model.editing.as_ref().unwrap().session;
        let reports = s.reports();
        assert_eq!(reports.len(), 1, "replaced, not added");
        assert!(
            ohl_session::reports::changed_since(&reports[0].state, &s.check_state().unwrap())
                .is_empty(),
            "made on the line as it is now"
        );
        assert_ne!(reports[0].state, saved.state);
    }
    // Deleted after a confirmation; undo brings it back (the check's
    // window closed: it lies over the library).
    harness.state_mut().ready().unwrap().phase_distance.open = false;
    harness.run();
    harness.get_by_label("Delete…").click();
    harness.run();
    assert_eq!(
        harness
            .state_mut()
            .ready()
            .unwrap()
            .model
            .editing
            .as_ref()
            .unwrap()
            .session
            .reports()
            .len(),
        1,
        "not before the confirmation"
    );
    harness.get_by_label("Delete").click();
    harness.run();
    let r = harness.state_mut().ready().unwrap();
    assert!(
        r.model
            .editing
            .as_ref()
            .unwrap()
            .session
            .reports()
            .is_empty()
    );
    r.perform(crate::edit::Action::Undo);
    assert_eq!(r.model.editing.as_ref().unwrap().session.reports().len(), 1);
}

/// The LeV values in the window: shown as tables, locked; an admin edits
/// them (Edit values), saved as the project's copy and used by the next run;
/// back to the file; a designer may not edit them.
#[test]
fn phase_distance_values_are_locked_but_an_admin_edits_them() {
    let model = synthetic_project("values-locked");
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1600.0, 950.0))
        .build_eframe(|_| App::with_model(model, None));
    harness.run();
    if !lev_plugin(&mut harness) {
        return;
    }
    {
        let r = harness.state_mut().ready().unwrap();
        r.phase_distance.show(&r.model);
    }
    harness.run();
    // Shown: the 380 kV row.
    harness.get_by_label("380");
    harness.get_by_label("3.64");
    harness.get_by_label("Edit values").click();
    harness.run();
    {
        let r = harness.state_mut().ready().unwrap();
        let w = &mut r.phase_distance;
        let text = w.editing.clone().expect("editing");
        // 380 kV high, C₂: the last line of the first table.
        let tables = w.tables_of(&text).unwrap();
        let last = tables[0].rows.len() as u32 - 1;
        assert_eq!(tables[0].rows[last as usize][4], "3.64");
        w.editing = Some(w.edit_cell(&text, [0, last, 4], "3.70").unwrap());
        assert!(w.edit_cell(&text, [0, last, 4], "-1").is_err());
    }
    harness.run();
    harness.get_by_label("Save in the project").click();
    harness.run();
    {
        let r = harness.state_mut().ready().unwrap();
        assert!(r.phase_distance.editing.is_none());
        let s = &r.model.editing.as_ref().unwrap().session;
        let files = s.library_files("phase-distance").unwrap();
        assert_eq!(files.len(), 1);
        assert!(files[0].0.ends_with(".ohlpd"), "{}", files[0].0);
        assert!(files[0].1.contains("3.7 m"), "{}", files[0].1);
        assert!(files[0].1.starts_with("# Edited in OHL-Design by"));
        // The next run uses them.
        if r.phase_distance.cases.is_empty() {
            r.phase_distance.cases.insert(0);
        }
        let ctx = egui::Context::default();
        r.phase_distance.start(&r.model, &ctx);
    }
    let started = std::time::Instant::now();
    loop {
        harness.step();
        let r = harness.state_mut().ready().unwrap();
        if let (Some(rep), false) = r.phase_distance.report() {
            let rep = rep.as_ref().unwrap();
            assert!(rep.params.values_text.contains("3.7 m"));
            break;
        }
        assert!(started.elapsed().as_secs() < 60);
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    harness.run();
    // The values in the Setup tab (Results opened by itself).
    harness.get_by_label("Setup").click();
    harness.run();
    harness.get_by_label_contains("the project's copy");
    harness.get_by_label("Back to the plugin's").click();
    harness.run();
    {
        let r = harness.state_mut().ready().unwrap();
        let s = &r.model.editing.as_ref().unwrap().session;
        assert!(s.library_files("phase-distance").unwrap().is_empty());
        // A designer: locked.
        let admin = r.model.editing.as_ref().unwrap().user.clone();
        s.set_user(&admin, "dee", ohl_session::Role::Designer)
            .unwrap();
        r.model.editing.as_mut().unwrap().user = "dee".into();
    }
    harness.run();
    assert!(
        harness
            .state_mut()
            .ready()
            .unwrap()
            .phase_distance
            .editing
            .is_none()
    );
    harness.get_by_label("Edit values").click();
    harness.run();
    assert!(
        harness
            .state_mut()
            .ready()
            .unwrap()
            .phase_distance
            .editing
            .is_none(),
        "locked for a designer"
    );
}

/// Sections table: the bundle angle after the bundle and its spacing —
/// 0 shown (dimmed) for a bundle not turned, typed in, emptied: not
/// turned again.
#[test]
fn sections_table_turns_the_bundle() {
    use crate::tables::TableKind;
    let model = synthetic_project("bundle-angle");
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1500.0, 950.0))
        .build_eframe(|_| App::with_model(model, None));
    harness.run();
    let col = TableKind::Sections.column("bundle angle °");
    assert_eq!(col, TableKind::Sections.column("spacing m") + 1);
    set_cell(&mut harness, TableKind::Sections, "S1", "bundle", "3");
    set_cell(&mut harness, TableKind::Sections, "S1", "spacing m", "0.45");
    apply_table(&mut harness, TableKind::Sections, false).unwrap();
    {
        let r = harness.state_mut().ready().unwrap();
        let rows = TableKind::Sections.rows(&r.model, r.case);
        let s1 = rows.iter().find(|x| x.key == "S1").unwrap();
        assert_eq!(s1.cells[col], "0");
        assert!(s1.defaulted[col]);
    }
    set_cell(
        &mut harness,
        TableKind::Sections,
        "S1",
        "bundle angle °",
        "60",
    );
    apply_table(&mut harness, TableKind::Sections, false).unwrap();
    let rot = |h: &mut Harness<'_, App>| {
        let r = h.state_mut().ready().unwrap();
        let s = r.model.line.sections.iter().find(|s| s.id == "S1").unwrap();
        (s.bundle, s.bundle_rotation_deg)
    };
    assert_eq!(rot(&mut harness), (3, Some(60.0)));
    set_cell(
        &mut harness,
        TableKind::Sections,
        "S1",
        "bundle angle °",
        "",
    );
    apply_table(&mut harness, TableKind::Sections, false).unwrap();
    assert_eq!(rot(&mut harness), (3, None));
}

/// The LeV page lists the circuits checked with their insulation level
/// (not set: high); one chosen there goes to all the circuit's sections.
#[test]
fn phase_distance_page_sets_the_insulation_levels() {
    let model = synthetic_project("levels-in-page");
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1600.0, 950.0))
        .build_eframe(|_| App::with_model(model, None));
    harness.run();
    if !lev_plugin(&mut harness) {
        return;
    }
    {
        let r = harness.state_mut().ready().unwrap();
        r.phase_distance.show(&r.model);
    }
    harness.run();
    harness
        .query_all_by_value("high (not set)")
        .next()
        .expect("a circuit's level")
        .click();
    harness.run();
    harness
        .query_all_by_label("low")
        .last()
        .expect("the low choice")
        .click();
    harness.run();
    let r = harness.state_mut().ready().unwrap();
    let line = &r.model.line;
    let low: Vec<&ohl_line::Section> = line
        .sections
        .iter()
        .filter(|s| {
            s.fields
                .iter()
                .any(|(k, v)| k.ends_with(".insulation_level") && v == "low")
        })
        .collect();
    assert!(!low.is_empty());
    let circuit = &low[0].circuit_name;
    assert!(
        line.sections
            .iter()
            .filter(|s| &s.circuit_name == circuit)
            .all(|s| low.iter().any(|l| l.id == s.id)),
        "all the circuit's sections"
    );
    assert!(
        line.sections
            .iter()
            .any(|s| &s.circuit_name != circuit && s.fields.is_empty())
    );
}

/// View › Profile aspect ratio, a ratio of your own: "1:" chooses it (its
/// last value, 3 at first), the value is typed in — 10, also a value of
/// the list, stays the typed choice; a ratio of the list chosen after.
#[test]
fn the_profile_takes_a_ratio_of_your_own() {
    use egui_kittest::kittest::NodeT as _;
    let model = synthetic();
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1400.0, 900.0))
        .build_eframe(|_| App::with_model(model, None));
    harness.run();
    let open = |h: &mut Harness<'_, App>| {
        h.get_by_label("View").click();
        h.run();
        h.get_by_label_contains("Profile aspect ratio").hover();
        h.run();
    };
    let ratio = |h: &mut Harness<'_, App>| h.state_mut().ready().unwrap().model.profile_ratio;
    open(&mut harness);
    harness.get_by_label("1:").click();
    harness.run();
    assert_eq!(ratio(&mut harness), Some(3.0));
    // Typed: 10.
    // The menu's value field: the spin button on the row of "1:".
    let row = harness.get_by_label("1:").rect().center().y;
    let at = harness
        .query_all_by_role(egui::accesskit::Role::SpinButton)
        .map(|x| x.rect().center())
        .min_by(|a, b| (a.y - row).abs().total_cmp(&(b.y - row).abs()))
        .expect("the value field");
    assert!((at.y - row).abs() < 5.0, "{at:?} {row}");
    harness
        .query_all_by_role(egui::accesskit::Role::SpinButton)
        .find(|x| x.rect().center() == at)
        .unwrap()
        .click();
    harness.run();
    assert!(
        harness.query_by_label("1:").is_some(),
        "the menu stays open"
    );
    // Editing: the text selected, typed over.
    harness.event(egui::Event::Text("10".into()));
    harness.run();
    harness.key_press(egui::Key::Enter);
    harness.run();
    assert_eq!(ratio(&mut harness), Some(10.0));
    // Still the typed choice (the list's 1:10 not ticked).
    let typed = harness.get_by_label("1:").accesskit_node().toggled();
    assert_eq!(typed, Some(egui::accesskit::Toggled::True));
    let listed = harness
        .get_by_label("1:10 (heights ×10)")
        .accesskit_node()
        .toggled();
    assert_eq!(listed, Some(egui::accesskit::Toggled::False));
    // One of the list.
    harness.get_by_label("1:5 (heights ×5)").click();
    harness.run();
    assert_eq!(ratio(&mut harness), Some(5.0));
    assert_eq!(
        harness.get_by_label("1:").accesskit_node().toggled(),
        Some(egui::accesskit::Toggled::False)
    );
}

/// Strings: a tension string may hang from the wire point of a suspension
/// string without a set (a TAK) though that one is not of its group: the
/// editor lists every wire point of the structure as "hangs from", and
/// takes the other group in when one is chosen.
#[test]
fn a_string_hangs_from_another_groups_wire_point() {
    let model = synthetic_project_with("tak-top", |line| {
        let s = line.structures.iter_mut().find(|s| s.id == "T3").unwrap();
        let a = s.points[0].position;
        s.points.push(ohl_line::StructurePoint {
            description: String::new(),
            label: "B".into(),
            position: [a[0] + 2.0, a[1], a[2]],
            ..Default::default()
        });
        s.wires.push(ohl_line::WirePoint {
            label: "WS".into(),
            position: [a[0] + 2.0, a[1], a[2] - 3.0],
            ..Default::default()
        });
        s.strings.push(ohl_line::InsulatorString {
            label: "SUS".into(),
            top: "B".into(),
            wire: "WS".into(),
            ..Default::default()
        });
    });
    let mut f = crate::editors::StringForm::of(&model, "T3", 2).expect("set 2 of T3");
    assert!(!f.strings.iter().any(|x| x.label == "SUS"), "another group");
    let k = f.strings.iter().position(|x| x.wire == "W2").unwrap();
    assert!(f.top_choices(&model, k).contains(&"WS".to_owned()));
    f.hang_from(&model, k, "WS").unwrap();
    let x = &f.strings[k];
    assert_eq!(x.top, "WS");
    assert!(f.strings.iter().any(|x| x.label == "SUS"), "taken in");
    // Applied: the line holds.
    let mut line = model.line.clone();
    let resolved = model.line.structure("T3").cloned();
    let s = line.structures.iter_mut().find(|s| s.id == "T3").unwrap();
    f.apply_to(s, resolved.as_ref());
    line.validate().unwrap();
    let s = line.structure("T3").unwrap();
    assert_eq!(s.strings.iter().find(|y| y.wire == "W2").unwrap().top, "WS");
    assert!(s.strings.iter().any(|y| y.label == "SUS"));
}

/// Criteria › Calculation options: the jumpers' own pull chosen — one
/// command, undoable; the line's settings say so and the sections at the
/// jumper are solved with it.
#[test]
fn calculation_options_choose_the_jumpers_pull() {
    let model = synthetic_project("solver-options");
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1400.0, 900.0))
        .build_eframe(|_| App::with_model(model, None));
    harness.run();
    crate::tests::line_menu(&mut harness, "Criteria");
    harness.run();
    harness.get_by_label("Calculation options…").click();
    harness.run();
    harness.get_by_label("The jumper's own pull").click();
    harness.run();
    harness.get_by_label("OK").click();
    harness.run();
    let r = harness.state_mut().ready().unwrap();
    assert_eq!(
        r.model.line.solver.jumper_loads,
        ohl_line::JumperLoads::Pull
    );
    let stored = r.model.stored_line().unwrap();
    assert_eq!(stored.solver.jumper_loads, ohl_line::JumperLoads::Pull);
    r.perform(crate::edit::Action::Undo);
    assert_eq!(
        r.model.line.solver.jumper_loads,
        ohl_line::JumperLoads::Estimate
    );
}

/// Criteria › Calculation options: the ice and wind per unstretched
/// metre chosen (2026-10-21, as other programs) — warned about in the
/// window, one command, undoable, kept in the line's settings, and every
/// result made since is out of date naming the option.
#[test]
fn calculation_options_choose_the_ice_per_unstretched_metre() {
    let model = synthetic_project("loads-per");
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1400.0, 900.0))
        .build_eframe(|_| App::with_model(model, None));
    harness.run();
    let before = harness.state_mut().ready().unwrap().model.revision();
    crate::tests::line_menu(&mut harness, "Criteria");
    harness.run();
    harness.get_by_label("Calculation options…").click();
    harness.run();
    harness
        .get_by_label("Per unstretched metre (as other programs)")
        .click();
    harness.run();
    assert!(
        harness
            .query_all_by_label_contains("slightly less sag and swing (unsafe side)")
            .next()
            .is_some()
    );
    harness.get_by_label("OK").click();
    harness.run();
    let r = harness.state_mut().ready().unwrap();
    assert_eq!(
        r.model.line.solver.loads_per,
        ohl_line::LoadsPer::Unstretched
    );
    let stored = r.model.stored_line().unwrap();
    assert_eq!(stored.solver.loads_per, ohl_line::LoadsPer::Unstretched);
    let said = before
        .changed(&r.model.revision(), crate::revision::Uses::LINE)
        .unwrap();
    assert_eq!(
        said,
        "the calculation options (now ice and wind per unstretched metre (as other programs; a \
         simplification, about T/EA ≈ 0.1 % less, unsafe side))"
    );
    r.perform(crate::edit::Action::Undo);
    assert_eq!(r.model.line.solver.loads_per, ohl_line::LoadsPer::Stretched);
    assert_eq!(r.model.revision(), before, "back as it was");
}

/// The span tool: a span right-clicked where its wire is clicked gives a
/// window placing a span point there (by distance, as clicked); two span
/// points, one on each conductor of a span, joined with Add string make a
/// spacer (the project's default compression limit), solved and drawn;
/// regular point loads and a spread load by station; the tables list them
/// and change them; deleting a span point takes its spacer.
#[test]
fn spacers_are_laid_between_span_points() {
    use crate::editors::Form;
    use crate::span_tool::{PlaceBy, SpanWhat};
    use crate::tables::TableKind;
    use crate::tools::Tool;
    let model = synthetic_project_with("spacers", |_| {});
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1400.0, 1000.0))
        .build_eframe(|_| App::with_model(model, None));
    harness.run();
    let (s0, s1, on) = {
        let r = harness.state_mut().ready().unwrap();
        let l = &r.model.line;
        let (s0, s1) = (l.sections[0].id.clone(), l.sections[1].id.clone());
        let at = |k: usize| {
            l.sections[k].points[..2]
                .iter()
                .map(|p| p.structure.clone())
                .collect::<Vec<_>>()
        };
        assert_eq!(at(0), at(1));
        let points = &r.model.shape(&s0, r.case).unwrap().spans[0].points;
        // A point of the wire a third of the way along.
        let on = crate::scene::at_fraction(points, 1.0 / 3.0).unwrap();
        (s0, s1, on)
    };
    // Its window: a span point where the span was clicked.
    let add_point = |h: &mut Harness<'_, App>, section: &str| {
        let r = h.state_mut().ready().unwrap();
        r.hotbar.hold(Tool::OnSpan);
        r.use_tool(crate::selection::Use {
            target: Selection::Span {
                section: section.into(),
                span: 0,
            },
            at: None,
            on: Some(on),
        });
        let Some(Form::Span(f)) = &mut r.editor else {
            panic!("{:?}", r.editor);
        };
        assert_eq!(f.what, SpanWhat::Point);
        assert!(
            (f.from / f.horizontal - 1.0 / 3.0).abs() < 0.01,
            "{}",
            f.from
        );
        f.label = "M".into();
        h.run();
        press(h, egui::Key::Enter, egui::Modifiers::NONE);
        let r = h.state_mut().ready().unwrap();
        assert!(r.editor.is_none(), "{:?}", r.status);
    };
    add_point(&mut harness, &s0);
    add_point(&mut harness, &s1);
    {
        let r = harness.state_mut().ready().unwrap();
        let p = r.model.line.sections[0]
            .span_points
            .iter()
            .find(|p| p.label == "M")
            .unwrap();
        assert!(p.at.distance().is_some());
        // Solved where it is: on the wire.
        let shape = r.model.shape(&s0, r.case).unwrap();
        assert!(shape.span_points.iter().any(|(l, _)| l == "M"));
    }
    // Add string: one span point, then the other — the spacer's window.
    let point = |section: &str| Selection::SpanPoint {
        section: section.into(),
        label: "M".into(),
    };
    harness
        .state_mut()
        .ready()
        .unwrap()
        .model
        .line
        .defaults
        .spacer_compression = 7000.0;
    use_tool(&mut harness, Tool::AddString, point(&s0), None);
    assert!(harness.state_mut().ready().unwrap().spacer_from.is_some());
    use_tool(&mut harness, Tool::AddString, point(&s1), None);
    {
        let r = harness.state_mut().ready().unwrap();
        let Some(Form::Spacer(f)) = &mut r.editor else {
            panic!("{:?}", r.editor);
        };
        assert_eq!(f.spacer.compression, Some(7000.0));
        f.spacer.weight = 150.0;
    }
    harness.run();
    press(&mut harness, egui::Key::Enter, egui::Modifiers::NONE);
    {
        let r = harness.state_mut().ready().unwrap();
        assert!(r.editor.is_none(), "{:?}", r.status);
        assert_eq!(r.model.line.spacers.len(), 1);
        let id = r.model.line.spacers[0].id.clone();
        let x = crate::selection::spacer_state(&r.model, r.case, &id).expect("solved");
        assert!(x.force.is_finite());
        // Drawn and selectable.
        let wires = crate::scene::prims(&r.model, crate::scene::Layer::Wires, r.case);
        assert!(wires.iter().any(|p| p.points == x.ends.to_vec()));
        let rows = TableKind::Spacers.rows(&r.model, r.case);
        assert_eq!(rows.len(), 1);
        assert_eq!(
            rows[0].cells[TableKind::Spacers.column("weight N")],
            "150.0"
        );
        assert!(!rows[0].cells[TableKind::Spacers.column("force N")].is_empty());
    }
    // The table changes it.
    let id = harness.state_mut().ready().unwrap().model.line.spacers[0]
        .id
        .clone();
    set_cell(&mut harness, TableKind::Spacers, &id, "compression N", "");
    apply_table(&mut harness, TableKind::Spacers, false).unwrap();
    assert_eq!(
        harness.state_mut().ready().unwrap().model.line.spacers[0].compression,
        None
    );
    // Point loads every 50 m and a spread load by station.
    let before = harness.state_mut().ready().unwrap().model.line.sections[0]
        .objects()
        .count();
    {
        let r = harness.state_mut().ready().unwrap();
        let mut f = crate::span_tool::SpanForm::new(&r.model, r.case, &s0, 0, None).unwrap();
        f.what = SpanWhat::Load;
        (f.regular, f.from, f.to, f.spacing) = (true, 50.0, 150.0, 50.0);
        assert_eq!(f.distances(), vec![50.0, 100.0, 150.0]);
        r.editor = Some(Form::Span(f));
    }
    // (A few frames until the columns of its tables are known.)
    harness.run_steps(8);
    // Beside the pointer, up just enough to show whole, not at the top as
    // for its height in the first frames.
    let window = harness
        .query_all_by_role(egui::accesskit::Role::Window)
        .map(|n| n.rect())
        .next_back()
        .expect("the window");
    assert!(
        (window.bottom() - 1000.0).abs() < 1.0 && window.top() > 200.0,
        "{window:?}"
    );
    harness.run();
    press(&mut harness, egui::Key::Enter, egui::Modifiers::NONE);
    {
        let r = harness.state_mut().ready().unwrap();
        assert!(r.editor.is_none(), "{:?}", r.status);
        assert_eq!(r.model.line.sections[0].objects().count(), before + 3);
        let mut f = crate::span_tool::SpanForm::new(&r.model, r.case, &s0, 0, None).unwrap();
        f.what = SpanWhat::Spread;
        if f.stations.is_some() {
            f.by = PlaceBy::Station;
        }
        (f.from, f.to, f.per_metre) = (10.0, 30.0, 25.0);
        r.editor = Some(Form::Span(f));
    }
    harness.run();
    press(&mut harness, egui::Key::Enter, egui::Modifiers::NONE);
    {
        let r = harness.state_mut().ready().unwrap();
        assert!(r.editor.is_none(), "{:?}", r.status);
        let l = r.model.line.sections[0].spreads.last().unwrap();
        assert_eq!(l.load, 25.0);
        let rows = TableKind::SpanObjects.rows(&r.model, r.case);
        // Every point and spread of every section.
        let all: usize = r
            .model
            .line
            .sections
            .iter()
            .map(|s| s.span_points.len() + s.spreads.len())
            .sum();
        assert_eq!(rows.len(), all);
    }
    // A load's place typed in the table: the first point added with a
    // body on S0.
    let k = {
        let r = harness.state_mut().ready().unwrap();
        let s = &r.model.line.sections[0];
        let first = s.objects().nth(before).unwrap().0.label.clone();
        s.span_points.iter().position(|p| p.label == first).unwrap()
    };
    let key = format!("{s0}\tp\t{k}");
    set_cell(&mut harness, TableKind::SpanObjects, &key, "at", "0.2");
    apply_table(&mut harness, TableKind::SpanObjects, false).unwrap();
    {
        let r = harness.state_mut().ready().unwrap();
        let p = &r.model.line.sections[0].span_points[k];
        assert_eq!(p.at, ohl_line::SpanPlace::Fraction(0.2));
    }
    // The Edit tool on a point opens its own window (not the section's):
    // relabelled and moved there.
    let old = harness.state_mut().ready().unwrap().model.line.sections[0].span_points[k]
        .label
        .clone();
    use_tool(
        &mut harness,
        Tool::Edit,
        Selection::SpanPoint {
            section: s0.clone(),
            label: old.clone(),
        },
        None,
    );
    {
        let r = harness.state_mut().ready().unwrap();
        let Some(Form::Span(f)) = &mut r.editor else {
            panic!("no point window: {:?}", r.editor.as_ref().map(Form::title));
        };
        assert_eq!(f.editing.as_deref(), Some(old.as_str()));
        assert_eq!(f.what, SpanWhat::Load);
        f.label = "EDITED".into();
        f.by = PlaceBy::Fraction;
        f.from = 0.3 * f.horizontal;
    }
    harness.run();
    press(&mut harness, egui::Key::Enter, egui::Modifiers::NONE);
    {
        let r = harness.state_mut().ready().unwrap();
        assert!(r.editor.is_none(), "{:?}", r.status);
        let p = &r.model.line.sections[0].span_points[k];
        assert_eq!(p.label, "EDITED");
        assert!(matches!(p.at, ohl_line::SpanPlace::Fraction(f) if (f - 0.3).abs() < 1e-9));
        assert!(p.object.is_some());
    }
    // Deleting a span point takes its spacer.
    {
        let r = harness.state_mut().ready().unwrap();
        r.hotbar.hold(Tool::Delete);
        r.use_tool(crate::selection::Use {
            target: point(&s1),
            at: None,
            on: None,
        });
    }
    harness.run();
    let r = harness.state_mut().ready().unwrap();
    assert!(r.model.line.spacers.is_empty(), "{:?}", r.status);
    assert!(r.model.line.sections[1].span_points.is_empty());
    assert!(
        r.model.line.sections[0]
            .span_points
            .iter()
            .any(|p| p.label == "M")
    );
}

/// Criteria › Default values: every value of the project, changed in the
/// window and kept with OK (one command); the weather table's velocities
/// from the project's Q where a case gives none, a vertical clearance
/// window's zone from the project's width; the program's values are those
/// of each part of OpenOHL.
#[test]
fn the_project_default_values_are_used() {
    use crate::tables::TableKind;
    let d = ohl_line::Defaults::default();
    assert_eq!(
        d.jumper_exit_angle_deg,
        ohl_line::jumper::DEFAULT_TERMINAL_ANGLE_DEG
    );
    assert_eq!(
        d.insulator_stiffness,
        ohl_line::solve::DEFAULT_INSULATOR_STIFFNESS
    );
    assert_eq!(
        d.air_density_factor,
        ohl_weather::DEFAULT_AIR_DENSITY_FACTOR
    );
    assert_eq!(d.thermal_emissivity, ohl_thermal::DEFAULT_EMISSIVITY);
    assert_eq!(d.thermal_time_step, ohl_thermal::DEFAULT_TIME_STEP);
    assert_eq!(
        d.clearance_search_margin,
        ohl_clearance::rules::DEFAULT_SEARCH_MARGIN
    );
    assert_eq!(d.clearance_zone_width, ohl_clearance::zone::DEFAULT_WIDTH);
    let model = synthetic_project("default-values");
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1400.0, 1000.0))
        .build_eframe(|_| App::with_model(model, None));
    harness.run();
    {
        let r = harness.state_mut().ready().unwrap();
        let mut d = r.model.line.defaults;
        d.air_density_factor = 0.5;
        d.clearance_zone_width = 2.5;
        r.defaults_window = Some((d, None));
    }
    harness.run();
    harness.get_by_label("air density factor Q");
    harness.get_by_label("OK").click();
    harness.run();
    let r = harness.state_mut().ready().unwrap();
    assert!(r.defaults_window.is_none());
    assert_eq!(r.model.line.defaults.air_density_factor, 0.5);
    let s = &r.model.editing.as_ref().unwrap().session;
    assert_eq!(s.line().defaults.clearance_zone_width, 2.5);
    // A weather case without its own Q: V = √(P / 0.5).
    let rows = TableKind::WeatherCases.rows(&r.model, r.case);
    let (k, w) = r
        .model
        .cases
        .iter()
        .map(|c| &c.case)
        .enumerate()
        .find(|(_, c)| c.air_density_factor.is_none() && c.wind_pressure.si() > 0.0)
        .expect("a windy case without its own Q");
    let v = (w.wind_pressure.si() / 0.5).sqrt();
    assert_eq!(rows[k].cells[crate::tables::W_VELOCITY], format!("{v:.2}"));
    // A vertical clearance window's zone.
    r.vertical_clearances.show(&r.model);
    assert_eq!(r.vertical_clearances.zone.width, 2.5);
}

/// Points on a jumper: the span tool on a jumper puts a point with a tap
/// clamp (a template) there; it is picked like any point; Add jumper from
/// that clamp to a string makes a jumper on the tap (given by its length),
/// solved; the table edits its shape (advanced: its own values then);
/// deleting the point takes the jumper on it.
#[test]
fn a_jumper_starts_from_a_tap_on_another_jumper() {
    use crate::editors::Form;
    use crate::span_tool::SpanWhat;
    use crate::tables::TableKind;
    use crate::tools::Tool;
    let model = synthetic_project("jumper-tap");
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1400.0, 1000.0))
        .build_eframe(|_| App::with_model(model, None));
    harness.run();
    let (host, end) = {
        let r = harness.state_mut().ready().unwrap();
        let j = &r.model.line.jumpers[0];
        (j.id.clone(), j.from.point().unwrap().clone())
    };
    {
        let r = harness.state_mut().ready().unwrap();
        let mut f = crate::span_tool::SpanForm::on_jumper(&r.model, r.case, &host, None).unwrap();
        f.what = SpanWhat::Load;
        f.object = f.library.get("tap-clamp").unwrap().object().unwrap();
        f.label = "K".into();
        r.editor = Some(Form::Span(f));
    }
    harness.run();
    press(&mut harness, egui::Key::Enter, egui::Modifiers::NONE);
    let point = Selection::JumperPoint {
        jumper: host.clone(),
        label: "K".into(),
    };
    {
        let r = harness.state_mut().ready().unwrap();
        assert!(r.editor.is_none(), "{:?}", r.status);
        let j = &r.model.line.jumpers[0];
        let p = j.points.iter().find(|p| p.label == "K").unwrap();
        assert_eq!(p.object.as_ref().unwrap().kind, ohl_line::ObjectKind::Clamp);
        // Solved there, a candidate to click.
        r.model.ensure_solved(r.case);
        assert!(point.focus(&r.model, r.case).is_some());
        let snaps = r.effective_snaps();
        assert!(
            crate::selection::candidates(&r.model, r.case, &snaps)
                .iter()
                .any(|c| c.0 == point)
        );
    }
    // Add jumper: the clamp, then a string.
    let n = harness
        .state_mut()
        .ready()
        .unwrap()
        .model
        .line
        .jumpers
        .len();
    use_tool(&mut harness, Tool::AddJumper, point.clone(), None);
    assert!(harness.state_mut().ready().unwrap().jumper_tap.is_some());
    use_tool(
        &mut harness,
        Tool::AddJumper,
        string_at(&end.structure, end.set),
        None,
    );
    let tapped = {
        let r = harness.state_mut().ready().unwrap();
        assert_eq!(r.model.line.jumpers.len(), n + 1, "{:?}", r.status);
        let j = r.model.line.jumpers.last().unwrap().clone();
        assert!(
            matches!(j.from.as_tap(), Some(ohl_line::Tap::Jumper { jumper, point }) if *jumper == host && point == "K")
        );
        assert!(j.length.is_some() && j.sag.is_none());
        r.model.ensure_solved(r.case);
        assert!(r.model.jumper_shape(&j.id, r.case).is_some(), "solved");
        j.id
    };
    // The table: its shape typed in.
    let key = {
        let r = harness.state_mut().ready().unwrap();
        let k = r.model.line.jumpers[0]
            .points
            .iter()
            .position(|p| p.label == "K")
            .unwrap();
        format!("{host}\tj\t{k}")
    };
    set_cell(&mut harness, TableKind::SpanObjects, &key, "shape", "box");
    set_cell(&mut harness, TableKind::SpanObjects, &key, "size 1", "0.3");
    apply_table(&mut harness, TableKind::SpanObjects, false).unwrap();
    {
        let r = harness.state_mut().ready().unwrap();
        let o = r.model.line.jumpers[0]
            .points
            .iter()
            .find(|p| p.label == "K")
            .unwrap()
            .object
            .clone()
            .unwrap();
        assert!(matches!(o.shape, ohl_line::Shape::Box { along, .. } if along == 0.3));
        assert_eq!(o.type_id, None, "its own values now");
        assert_eq!(o.kind, ohl_line::ObjectKind::Clamp);
    }
    // Deleting the point takes the jumper on it.
    {
        let r = harness.state_mut().ready().unwrap();
        r.hotbar.hold(Tool::Delete);
        r.use_tool(crate::selection::Use {
            target: point,
            at: None,
            on: None,
        });
    }
    harness.run();
    let r = harness.state_mut().ready().unwrap();
    assert!(
        r.model.line.jumpers.iter().all(|j| j.id != tapped),
        "{:?}",
        r.status
    );
    assert!(
        r.model.line.jumpers[0]
            .points
            .iter()
            .all(|p| p.label != "K")
    );
}

/// Bodies drawn by their shape: a box and a cylinder as closed solids
/// facing out, oriented along the wire; a point nothing.
#[test]
fn bodies_are_drawn_by_their_shape() {
    use crate::scene::body_mesh;
    let at = [10.0, 20.0, 30.0];
    let solid = |s: &ohl_line::Shape| {
        let t = body_mesh(s, at, [0.0, 1.0]);
        assert!(!t.is_empty() && t.len().is_multiple_of(3));
        for tri in t.as_chunks::<3>().0 {
            let u = [0, 1, 2].map(|k| tri[1][k] - tri[0][k]);
            let v = [0, 1, 2].map(|k| tri[2][k] - tri[0][k]);
            let n = [
                u[1] * v[2] - u[2] * v[1],
                u[2] * v[0] - u[0] * v[2],
                u[0] * v[1] - u[1] * v[0],
            ];
            let m = [0, 1, 2].map(|k| (tri[0][k] + tri[1][k] + tri[2][k]) / 3.0 - at[k]);
            assert!(n[0] * m[0] + n[1] * m[1] + n[2] * m[2] >= -1e-12);
        }
        t
    };
    let b = solid(&ohl_line::Shape::Box {
        along: 2.0,
        across: 0.5,
        height: 0.3,
    });
    // Along the wire (y here): 2 m.
    let ys = b.iter().map(|p| p[1] - at[1]);
    let span = ys.clone().fold(f64::MIN, f64::max) - ys.fold(f64::MAX, f64::min);
    assert!((span - 2.0).abs() < 1e-9, "{span}");
    let c = solid(&ohl_line::Shape::Cylinder {
        diameter: 0.2,
        length: 1.0,
        axis: ohl_line::Axis::Vertical,
    });
    let zs = c.iter().map(|p| p[2] - at[2]);
    let h = zs.clone().fold(f64::MIN, f64::max) - zs.fold(f64::MAX, f64::min);
    assert!((h - 1.0).abs() < 1e-9);
    assert!(body_mesh(&ohl_line::Shape::Point, at, [1.0, 0.0]).is_empty());
}

/// The point and spread load types: the templates listed; one changed
/// becomes the project's own (kept in the project, used by the span
/// tool); a new type added; the project's copy deleted brings the
/// template back; a template cannot be deleted.
#[test]
fn load_types_are_the_templates_and_the_projects_own() {
    use crate::tables::TableKind;
    let model = synthetic_project("load-types");
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1400.0, 1000.0))
        .build_eframe(|_| App::with_model(model, None));
    harness.run();
    let col = |n: &str| TableKind::LoadTypes.column(n);
    {
        let r = harness.state_mut().ready().unwrap();
        let rows = TableKind::LoadTypes.rows(&r.model, r.case);
        let ball = rows.iter().find(|x| x.key == "marker-ball-600").unwrap();
        assert_eq!(ball.cells[col("source")], "template");
        assert_eq!(ball.cells[col("shape")], "sphere");
    }
    set_cell(
        &mut harness,
        TableKind::LoadTypes,
        "marker-ball-600",
        "weight N",
        "80",
    );
    apply_table(&mut harness, TableKind::LoadTypes, false).unwrap();
    {
        let r = harness.state_mut().ready().unwrap();
        let lib = r.model.object_library();
        assert_eq!(lib.get("marker-ball-600").unwrap().weight, 80.0);
        let rows = TableKind::LoadTypes.rows(&r.model, r.case);
        let ball = rows.iter().find(|x| x.key == "marker-ball-600").unwrap();
        assert_eq!(ball.cells[col("source")], "project");
        let files = r
            .model
            .editing
            .as_ref()
            .unwrap()
            .session
            .library_files("objects")
            .unwrap();
        assert_eq!(files.len(), 1);
        // A new type.
        let mut row = TableKind::LoadTypes.new_row(&r.model, r.case, &[]);
        row.resize(TableKind::LoadTypes.columns().len(), String::new());
        row[col("id")] = "lamp".into();
        row[col("name")] = "Lamp".into();
        row[col("kind")] = "body".into();
        row[col("weight N")] = "60".into();
        row[col("shape")] = "box".into();
        row[col("size 1")] = "0.3".into();
        row[col("size 2")] = "0.2".into();
        row[col("size 3")] = "0.4".into();
        r.tables
            .entry(TableKind::LoadTypes)
            .or_default()
            .added
            .push(row);
    }
    apply_table(&mut harness, TableKind::LoadTypes, false).unwrap();
    {
        let r = harness.state_mut().ready().unwrap();
        let lamp = r.model.object_library().get("lamp").cloned().unwrap();
        assert!(matches!(lamp.shape, Some(ohl_line::Shape::Box { height, .. }) if height == 0.4));
        // The span tool offers it.
        let s0 = r.model.line.sections[0].id.clone();
        let f = crate::span_tool::SpanForm::new(&r.model, r.case, &s0, 0, None).unwrap();
        assert!(f.library.get("lamp").is_some());
        // A template cannot be deleted; the project's copy can.
        r.tables
            .entry(TableKind::LoadTypes)
            .or_default()
            .deleted
            .insert("weight-50kg".into());
    }
    assert!(apply_table(&mut harness, TableKind::LoadTypes, false).is_err());
    {
        let r = harness.state_mut().ready().unwrap();
        let page = r.tables.entry(TableKind::LoadTypes).or_default();
        page.clear();
        page.deleted.insert("marker-ball-600".into());
    }
    apply_table(&mut harness, TableKind::LoadTypes, false).unwrap();
    let r = harness.state_mut().ready().unwrap();
    assert_eq!(
        r.model
            .object_library()
            .get("marker-ball-600")
            .unwrap()
            .weight,
        70.0
    );
}

/// Criteria › Calculation options: the simplified in-the-blocks model
/// (equal H) chosen (2026-10-25; over sheaves the default) — one command,
/// undoable and redoable, kept in the line's settings.
#[test]
fn calculation_options_choose_the_simplified_blocks() {
    let model = synthetic_project("blocks");
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1400.0, 1000.0))
        .build_eframe(|_| App::with_model(model, None));
    harness.run();
    assert_eq!(
        harness
            .state_mut()
            .ready()
            .unwrap()
            .model
            .line
            .solver
            .blocks,
        ohl_line::InTheBlocks::Sheaves
    );
    crate::tests::line_menu(&mut harness, "Criteria");
    harness.run();
    harness.get_by_label("Calculation options…").click();
    harness.run();
    // (The window's body scrolls, its OK in view.)
    harness.get_by_label("Simplified (equal H)").scroll_to_me();
    harness.run();
    harness.get_by_label("Simplified (equal H)").click();
    harness.run();
    harness.get_by_label("OK").click();
    harness.run();
    let r = harness.state_mut().ready().unwrap();
    assert_eq!(r.model.line.solver.blocks, ohl_line::InTheBlocks::EqualH);
    let stored = r.model.stored_line().unwrap();
    assert_eq!(stored.solver.blocks, ohl_line::InTheBlocks::EqualH);
    r.perform(crate::edit::Action::Undo);
    assert_eq!(r.model.line.solver.blocks, ohl_line::InTheBlocks::Sheaves);
    r.perform(crate::edit::Action::Redo);
    assert_eq!(r.model.line.solver.blocks, ohl_line::InTheBlocks::EqualH);
}

/// The Setup tab of the window in front, saved as `name`-1.png, -2.png …
/// scrolled down a page at a time (the layout looked at as a whole).
fn setup_shots(harness: &mut Harness<'_, App>, dir: &std::path::Path, name: &str) {
    harness.get_by_label("Setup").click();
    harness.run();
    harness.run_steps(5);
    for i in 1..=5 {
        let image = harness.render().unwrap();
        let path = dir.join(format!("{name}-{i}.png"));
        crate::write_png(&path, image.width(), image.height(), image.as_raw()).unwrap();
        harness.event(egui::Event::PointerMoved(egui::pos2(440.0, 400.0)));
        harness.event(egui::Event::MouseWheel {
            unit: egui::MouseWheelUnit::Point,
            delta: egui::vec2(0.0, -550.0),
            modifiers: egui::Modifiers::NONE,
            phase: egui::TouchPhase::Move,
        });
        harness.run_steps(4);
    }
}

/// Checks › Electrical › Magnetic field…: Run is greyed until a circuit
/// has a current; then a profile per span with a limit's line; the line
/// edited, the results are out of date.
#[test]
fn the_magnetic_field_window_runs_and_goes_out_of_date() {
    use egui_kittest::kittest::NodeT;
    let model = synthetic();
    let png =
        ohl_core::env::var_os("OHL_RENDER_PNG").filter(|_| ohl_render::headless_device().is_ok());
    let mut builder = Harness::builder().with_size(egui::vec2(1600.0, 1000.0));
    if png.is_some() {
        builder = builder.wgpu();
    }
    let mut harness =
        builder.build_eframe(|cc| App::with_model(model, cc.wgpu_render_state.clone()));
    harness.run();
    submenu(&mut harness, "Checks", "Electrical");
    harness.get_by_label("Magnetic field…").click();
    harness.run();
    assert!(harness.state_mut().ready().unwrap().magnetic_field.open);
    assert!(
        run_in(&harness, "Magnetic field")
            .accesskit_node()
            .is_disabled(),
        "no current yet"
    );
    {
        let r = harness.state_mut().ready().unwrap();
        let circuits = ohl_electrical::magnetic::circuits(&r.model.line);
        assert!(!circuits.is_empty());
        r.magnetic_field.set_current(&circuits[0].label(), 800.0);
        r.magnetic_field.set_limit(Some(1.0));
    }
    harness.run();
    run_in(&harness, "Magnetic field").click();
    let started = std::time::Instant::now();
    loop {
        harness.step();
        let r = harness.state_mut().ready().unwrap();
        if let Some(res) = &r.magnetic_field.job.result {
            let a = res.as_ref().expect("a field");
            assert!(!a.field.profiles.is_empty());
            assert!(a.field.profiles.iter().all(|p| p.max_ut > 0.0));
            break;
        }
        assert!(started.elapsed().as_secs() < 60, "no field in 60 s");
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    harness.run();
    assert!(harness.query_by_label_contains("Export CSV").is_some());
    if let Some(dir) = &png {
        let image = harness.render().unwrap();
        let path = std::path::PathBuf::from(dir).join("ohl-design-magnetic-field.png");
        crate::write_png(&path, image.width(), image.height(), image.as_raw()).unwrap();
    }
    let r = harness.state_mut().ready().unwrap();
    assert!(r.magnetic_field.out_of_date(&r.model).is_none());
    // A setting changed after the run is said (2026-12-24); the page shown
    // is none: what is asked is that of the page it ran on.
    let page = r.magnetic_field.common.page;
    r.magnetic_field.common.page = crate::field_common::FieldPage::Volumes;
    assert!(r.magnetic_field.out_of_date(&r.model).is_none());
    r.magnetic_field.common.page = page;
    r.magnetic_field.common.jumpers ^= true;
    let said = r.magnetic_field.out_of_date(&r.model).unwrap();
    assert!(said.contains("the jumpers"), "{said}");
    r.magnetic_field.common.jumpers ^= true;
    r.model.line.structures[1].position[2] += 1.0;
    r.model.line_version += 1;
    assert!(r.magnetic_field.out_of_date(&r.model).is_some());
    // The images that need other settings than the run's: after what is
    // asserted of them, the line as it was.
    r.model.line.structures[1].position[2] -= 1.0;
    r.model.line_version -= 1;
    if let Some(dir) = png {
        // (Every view on: their rows drawn too.)
        harness
            .state_mut()
            .ready()
            .unwrap()
            .magnetic_field
            .set_views(Some(2.0), Some(0.5), Some(2.0));
        {
            // Earth wires and a circuit given by its end points: their
            // rows drawn too.
            let r = harness.state_mut().ready().unwrap();
            r.magnetic_field.set_earth_wires(true);
            let ends = ohl_electrical::magnetic::circuit_ends(&r.model.line);
            if let Some((key, points)) = ends.iter().find(|(_, e)| e.len() >= 2) {
                let mut list: Vec<(String, Option<f64>)> =
                    points.iter().map(|p| (p.clone(), Some(0.0))).collect();
                list[0].1 = Some(700.0);
                let last = list.len() - 1;
                list[last].1 = None;
                r.magnetic_field.set_ends(&key.label(), list);
            }
        }
        setup_shots(
            &mut harness,
            std::path::Path::new(&dir),
            "ohl-design-magnetic-field-setup",
        );
        // The Line parameters window's setup (its drawing).
        {
            let r = harness.state_mut().ready().unwrap();
            r.magnetic_field.open = false;
            r.line_parameters.show(0);
        }
        harness.run();
        let image = harness.render().unwrap();
        let path = std::path::PathBuf::from(&dir).join("ohl-design-line-parameters-setup.png");
        crate::write_png(&path, image.width(), image.height(), image.as_raw()).unwrap();
    }
}

/// A circuit given by its end points (decided 2026-10-29): the current in
/// at one end, the rest out at the other; the run says so.
#[test]
fn the_magnetic_field_currents_at_the_end_points() {
    let model = synthetic();
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1600.0, 1000.0))
        .build_eframe(|_| App::with_model(model, None));
    harness.run();
    let ctx = harness.ctx.clone();
    {
        let r = harness.state_mut().ready().unwrap();
        let ends = ohl_electrical::magnetic::circuit_ends(&r.model.line);
        let (key, points) = ends
            .iter()
            .find(|(_, e)| e.len() >= 2)
            .expect("a circuit with ends");
        let mut list: Vec<(String, Option<f64>)> =
            points.iter().map(|p| (p.clone(), Some(0.0))).collect();
        list[0].1 = Some(700.0);
        let last = list.len() - 1;
        list[last].1 = None;
        r.magnetic_field.set_ends(&key.label(), list);
        r.magnetic_field.show(r.case);
        r.magnetic_field.start(&r.model, &ctx);
    }
    let started = std::time::Instant::now();
    loop {
        harness.step();
        let r = harness.state_mut().ready().unwrap();
        if let Some(res) = &r.magnetic_field.job.result {
            let a = res.as_ref().expect("a field");
            assert!(
                a.field.notes.iter().any(|n| n.contains("end points")),
                "{:?}",
                a.field.notes
            );
            assert!(a.field.profiles.iter().any(|p| p.max_ut > 0.0));
            break;
        }
        assert!(started.elapsed().as_secs() < 120, "no field in 120 s");
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
}

/// The magnetic field's views (decided 2026-10-29): isolines from above
/// and a volume's surfaces drawn on the Magnetic field layer once a run
/// ends, a cross-section panel's cut computed from the run's wires, and
/// everything gone when the window closes.
#[test]
fn the_magnetic_field_views_are_drawn() {
    let model = synthetic();
    let png =
        ohl_core::env::var_os("OHL_RENDER_PNG").filter(|_| ohl_render::headless_device().is_ok());
    let mut builder = Harness::builder().with_size(egui::vec2(1600.0, 1000.0));
    if png.is_some() {
        builder = builder.wgpu();
    }
    let mut harness =
        builder.build_eframe(|cc| App::with_model(model, cc.wgpu_render_state.clone()));
    harness.run();
    let ctx = harness.ctx.clone();
    {
        let r = harness.state_mut().ready().unwrap();
        // Every circuit loaded: none at 0 A in the guide's picture.
        let circuits = ohl_electrical::magnetic::circuits(&r.model.line);
        for (c, amps) in circuits.iter().zip([800.0, 400.0]) {
            r.magnetic_field.set_current(&c.label(), amps);
        }
        r.magnetic_field.set_views(Some(5.0), Some(1.0), Some(4.0));
        // A volume over the first span: it alone ticked.
        r.magnetic_field.tick_only(&r.model, 0);
        r.magnetic_field.show(r.case);
        r.magnetic_field.start(&r.model, &ctx);
    }
    let started = std::time::Instant::now();
    loop {
        harness.step();
        let r = harness.state_mut().ready().unwrap();
        if let Some(res) = &r.magnetic_field.job.result {
            let a = res.as_ref().expect("a field");
            // 3D (a volume asked): the volume only (decided 2026-11-01).
            assert!(a.field.grids.is_empty() && a.field.profiles.is_empty());
            assert_eq!(a.field.volumes.len(), 1);
            assert!(a.wires.is_some());
            break;
        }
        assert!(started.elapsed().as_secs() < 120, "no field in 120 s");
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    harness.run();
    {
        let r = harness.state_mut().ready().unwrap();
        let o = &r.view3d.magnetic_field;
        assert!(o.plan.is_empty(), "no isolines from above (dropped)");
        assert!(!o.surfaces.is_empty(), "surfaces");
    }
    // The volume in the 3D view beside its window (an image for the docs
    // and the website, with OHL_RENDER_PNG): the window made wide for it,
    // then as it was.
    if let Some(dir) = &png {
        harness.get_by_label("Show in 3D").click();
        harness.set_size(egui::vec2(2600.0, 1000.0));
        harness.run_steps(6);
        let image = harness.render().unwrap();
        let path = std::path::PathBuf::from(dir).join("ohl-design-magnetic-field-3d.png");
        crate::write_png(&path, image.width(), image.height(), image.as_raw()).unwrap();
        // The user guide's: the 3D view alone (`crop` adds its margin).
        let view = egui::Rect::from_min_size(egui::pos2(884.0, 62.0), egui::vec2(1028.0, 578.0));
        let image = super::tool_shots::crop(&image, view, image.width() as f32 / 2600.0);
        let path = std::path::PathBuf::from(dir).join("magnetic-field-3d.png");
        crate::write_png(&path, image.width(), image.height(), image.as_raw()).unwrap();
        harness.set_size(egui::vec2(1600.0, 1000.0));
        harness.run();
    }
    {
        let r = harness.state_mut().ready().unwrap();
        // A cross-section panel in the first span.
        r.open_cut(crate::xsection::CutSpec {
            alignment: "main".into(),
            at: crate::xsection::At::Station(155.0),
            depth: crate::xsection::DEFAULT_DEPTH,
            width: 30.0,
        });
    }
    let started = std::time::Instant::now();
    loop {
        harness.step();
        if harness
            .state_mut()
            .ready()
            .unwrap()
            .magnetic_field
            .panel_cuts_done()
            == 1
        {
            break;
        }
        assert!(started.elapsed().as_secs() < 60, "no panel cut in 60 s");
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    harness.run();
    {
        let r = harness.state_mut().ready().unwrap();
        assert_eq!(r.view3d.magnetic_field.cuts.len(), 1);
    }
    if let Some(dir) = png {
        harness.run_steps(4);
        let image = harness.render().unwrap();
        let path = std::path::PathBuf::from(dir).join("ohl-design-magnetic-field-views.png");
        crate::write_png(&path, image.width(), image.height(), image.as_raw()).unwrap();
    }
    harness.state_mut().ready().unwrap().magnetic_field.fill = false;
    {
        let r = harness.state_mut().ready().unwrap();
        let o = r.magnetic_field.overlay_change(&r.model).expect("changed");
        assert_eq!(o.cuts.len(), 1);
        assert!(!o.cuts[0].lines.is_empty() && o.cuts[0].bands.is_empty());
        // Closed: nothing drawn.
        r.magnetic_field.open = false;
        let o = r.magnetic_field.overlay_change(&r.model).expect("changed");
        assert!(o.plan.is_empty() && o.surfaces.is_empty() && o.cuts.is_empty());
    }
}

/// The Magnetic field window's inputs are kept in the project (decided
/// 2026-10-27): a current and a limit set, written into the project's
/// setting for the line worked on once a run starts (decided 2026-10-28:
/// not at every change on the page), and read back by a window opened
/// anew.
#[test]
fn the_magnetic_field_inputs_are_kept_in_the_project() {
    let model = crate::tests::session_edits::synthetic_project("magnetic-kept");
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1600.0, 1000.0))
        .build_eframe(|_| App::with_model(model, None));
    harness.run();
    let label = {
        let r = harness.state_mut().ready().unwrap();
        let circuits = ohl_electrical::magnetic::circuits(&r.model.line);
        let label = circuits[0].label();
        r.magnetic_field.set_current(&label, 650.0);
        r.magnetic_field.set_limit(Some(1.0));
        r.magnetic_field.set_views(Some(3.0), Some(0.5), Some(2.0));
        label
    };
    harness.run();
    let key = {
        let r = harness.state_mut().ready().unwrap();
        let session = r.model.session().unwrap();
        let key = format!(
            "{}.{}",
            crate::magnetic_field::SETTING,
            session.current_line()
        );
        // Changed only: not written yet.
        let text = session.setting(&key).unwrap().unwrap_or_default();
        assert!(!text.contains("650"), "{text}");
        key
    };
    let ctx = harness.ctx.clone();
    {
        let r = harness.state_mut().ready().unwrap();
        r.magnetic_field.start(&r.model, &ctx);
    }
    harness.run();
    let r = harness.state_mut().ready().unwrap();
    let session = r.model.session().unwrap();
    let text = session.setting(&key).unwrap().unwrap();
    assert!(text.contains("650") && text.contains(&label), "{text}");
    let mut fresh = crate::magnetic_field::MagneticFieldWindow::default();
    fresh.keep(&mut r.model, &egui::Context::default());
    assert_eq!(fresh.current_of(&label), Some(650.0));
    assert_eq!(fresh.limit(), Some(1.0));
    assert_eq!(fresh.views(), (Some(3.0), Some(0.5), Some(2.0)));
}

/// Checks › Electrical › Magnetic field…: a current per wire (decided
/// 2026-11-11). A circuit given **per phase** shows each phase's current
/// and angle and their net current, runs, and its result names the
/// phases and the net current; a balanced circuit's result says that it
/// holds no net current (not on the safe side far from the line). An
/// earth wire's typed current is carried. Both are kept in the project.
#[test]
fn the_magnetic_field_takes_a_current_per_wire() {
    use egui_kittest::kittest::NodeT;
    use ohl_electrical::magnetic::BALANCED_NOTE;
    let model = crate::tests::session_edits::synthetic_project("magnetic-per-wire");
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1600.0, 1000.0))
        .build_eframe(|_| App::with_model(model, None));
    harness.run();
    submenu(&mut harness, "Checks", "Electrical");
    harness.get_by_label("Magnetic field…").click();
    harness.run();
    assert!(
        run_in(&harness, "Magnetic field")
            .accesskit_node()
            .is_disabled(),
        "no current yet"
    );
    // The first circuit per phase: 500 A in each phase but 550 A in the
    // first, at its system's angles; an earth wire at 40 A.
    let (label, rows, earth) = {
        let r = harness.state_mut().ready().unwrap();
        let circuits = ohl_electrical::magnetic::circuits(&r.model.line);
        let c = &circuits[0];
        let system = r
            .model
            .line
            .systems
            .iter()
            .find(|s| s.id == c.system)
            .unwrap();
        let n = system.phases.len() as f64;
        let rows: Vec<(String, f64, f64)> = system
            .phases
            .iter()
            .enumerate()
            .map(|(k, p)| {
                (
                    p.label.clone(),
                    if k == 0 { 550.0 } else { 500.0 },
                    p.angle_deg.unwrap_or(-(k as f64) * 360.0 / n),
                )
            })
            .collect();
        let earth = r
            .model
            .line
            .sections
            .iter()
            .find(|s| s.system.is_none())
            .map(|s| s.id.clone())
            .expect("the example has an earth wire");
        r.magnetic_field.set_phases(&c.label(), rows.clone());
        r.magnetic_field.set_earth_typed(&earth, 40.0, 10.0);
        (c.label(), rows, earth)
    };
    harness.run();
    // The phases' sum, said beside them; the choice explained.
    let (net, _) = crate::magnetic_field::net_current(&rows);
    harness.get_by_label_contains(&format!("net current {net:.1} A"));
    assert_eq!(crate::magnetic_field::PER_PHASE_LABEL, "per phase");
    for said in [
        "1/d",
        "not on the safe side far from the line",
        "No effect on the time",
    ] {
        assert!(
            crate::magnetic_field::PER_PHASE_HELP.contains(said),
            "{said}"
        );
    }
    assert!(crate::magnetic_field::EARTH_TYPED_HELP.contains("instead of a computed one"));
    harness.get_by_label_contains("Earth wire currents typed (1 of ");
    assert!(
        !run_in(&harness, "Magnetic field")
            .accesskit_node()
            .is_disabled(),
        "a circuit per phase carries current"
    );
    run_in(&harness, "Magnetic field").click();
    let wait = |harness: &mut Harness<'_, App>| -> Vec<String> {
        let started = std::time::Instant::now();
        loop {
            harness.step();
            let r = harness.state_mut().ready().unwrap();
            if !r.magnetic_field.job.running()
                && let Some(res) = &r.magnetic_field.job.result
            {
                let a = res.as_ref().expect("a field");
                assert!(a.field.profiles.iter().all(|p| p.max_ut > 0.0));
                return a.field.notes.clone();
            }
            assert!(started.elapsed().as_secs() < 60, "no field in 60 s");
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
    };
    let notes = wait(&mut harness);
    assert!(
        notes.iter().any(|n| n
            .starts_with(&format!("circuit {label}: currents per phase as given"))
            && n.contains("the net current")),
        "{notes:?}"
    );
    assert!(
        notes
            .iter()
            .any(|n| n.starts_with(&format!("earth wire {earth}: its current as typed, 40.0 A"))),
        "{notes:?}"
    );
    assert!(!notes.iter().any(|n| n == BALANCED_NOTE), "{notes:?}");
    // Kept in the project (written when the run started), read back by a
    // window opened anew.
    {
        let r = harness.state_mut().ready().unwrap();
        let mut fresh = crate::magnetic_field::MagneticFieldWindow::default();
        fresh.keep(&mut r.model, &egui::Context::default());
        assert_eq!(fresh.phases(&label), Some(&rows));
        assert_eq!(fresh.earth_typed(&earth), Some((40.0, 10.0)));
    }
    // The same circuit balanced: said not to hold a net current.
    {
        let r = harness.state_mut().ready().unwrap();
        r.magnetic_field.clear_phases(&label);
        r.magnetic_field.set_current(&label, 500.0);
        assert_eq!(r.magnetic_field.phases(&label), None);
    }
    harness.run();
    assert!(harness.query_by_label_contains("net current ").is_none());
    let ctx = harness.ctx.clone();
    {
        let r = harness.state_mut().ready().unwrap();
        r.magnetic_field.start(&r.model, &ctx);
    }
    harness.step();
    let notes = wait(&mut harness);
    assert!(notes.iter().any(|n| n == BALANCED_NOTE), "{notes:?}");
    assert!(BALANCED_NOTE.starts_with("NOT ON THE SAFE SIDE far from the line"));
}

/// Checks › Electrical › Electric field…: Run is greyed while every
/// circuit is voltage-free; then a profile per span with the charges per
/// wire; the line edited, the results are out of date.
#[test]
fn the_electric_field_window_runs_and_goes_out_of_date() {
    use egui_kittest::kittest::NodeT;
    let model = synthetic();
    let png =
        ohl_core::env::var_os("OHL_RENDER_PNG").filter(|_| ohl_render::headless_device().is_ok());
    let mut builder = Harness::builder().with_size(egui::vec2(1600.0, 1000.0));
    if png.is_some() {
        builder = builder.wgpu();
    }
    let mut harness =
        builder.build_eframe(|cc| App::with_model(model, cc.wgpu_render_state.clone()));
    harness.run();
    submenu(&mut harness, "Checks", "Electrical");
    harness.get_by_label("Electric field…").click();
    harness.run();
    // No highest operating voltage in the example's systems and none typed:
    // the grid says each circuit is at its nominal, not on the safe side
    // (2026-11-11).
    assert!(
        harness
            .query_all_by_label(crate::electric_field::NOMINAL_VOLTAGE_LABEL)
            .next()
            .is_some()
    );
    let circuits = {
        let r = harness.state_mut().ready().unwrap();
        assert!(r.electric_field.open);
        let circuits = ohl_electrical::magnetic::circuits(&r.model.line);
        assert!(!circuits.is_empty());
        for c in &circuits {
            r.electric_field.set_voltage(&c.label(), 0.0);
        }
        circuits
    };
    harness.run();
    assert!(
        run_in(&harness, "Electric field")
            .accesskit_node()
            .is_disabled(),
        "every circuit voltage-free"
    );
    // *nominal* beside each voltage given: back to its system's.
    for left in (0..circuits.len()).rev() {
        harness
            .query_all_by_label("nominal")
            .next()
            .expect("a voltage given")
            .click();
        harness.run();
        assert_eq!(harness.query_all_by_label("nominal").count(), left);
    }
    {
        let r = harness.state_mut().ready().unwrap();
        for c in &circuits {
            assert_eq!(r.electric_field.voltage_of(&c.label()), None);
        }
        r.electric_field.set_voltage(&circuits[0].label(), 400.0);
        // (The plane: the window's code; the tiled floor has its own tests.)
        r.electric_field.set_tiled(false);
        r.electric_field.set_limit(Some(5.0));
    }
    harness.run();
    run_in(&harness, "Electric field").click();
    let started = std::time::Instant::now();
    loop {
        harness.step();
        let r = harness.state_mut().ready().unwrap();
        if let Some(res) = &r.electric_field.job.result {
            let a = res.as_ref().expect("a field");
            assert!(!a.field.profiles.is_empty());
            assert!(a.field.profiles.iter().all(|p| p.max_kv_m > 0.0));
            assert!(!a.field.charges.is_empty());
            assert!(a.charges.is_some());
            break;
        }
        assert!(started.elapsed().as_secs() < 60, "no field in 60 s");
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    harness.run();
    assert!(harness.query_by_label_contains("Export CSV").is_some());
    if let Some(dir) = &png {
        let image = harness.render().unwrap();
        let path = std::path::PathBuf::from(dir).join("ohl-design-electric-field.png");
        crate::write_png(&path, image.width(), image.height(), image.as_raw()).unwrap();
        // The user guide's: the window alone, its red notes' short lines.
        assert!(super::analysis_windows::open_a_heading(
            &mut harness,
            "Electric field"
        ));
        harness.event(egui::Event::PointerGone);
        harness.run_steps(4);
        let image = harness.render().unwrap();
        let rect = super::tool_shots::window_rect(&harness, "Electric field").unwrap();
        let image = super::tool_shots::crop(&image, rect, image.width() as f32 / 1600.0);
        let path = std::path::PathBuf::from(dir).join("electric-field-window.png");
        crate::write_png(&path, image.width(), image.height(), image.as_raw()).unwrap();
    }
    let r = harness.state_mut().ready().unwrap();
    assert!(r.electric_field.out_of_date(&r.model).is_none());
    // A setting changed after the run is said (2026-12-24); the page shown
    // is none: what is asked is that of the page it ran on.
    let page = r.electric_field.common.page;
    r.electric_field.common.page = crate::field_common::FieldPage::Volumes;
    assert!(r.electric_field.out_of_date(&r.model).is_none());
    r.electric_field.common.page = page;
    r.electric_field.common.jumpers ^= true;
    let said = r.electric_field.out_of_date(&r.model).unwrap();
    assert!(said.contains("the jumpers"), "{said}");
    r.electric_field.common.jumpers ^= true;
    r.model.line.structures[1].position[2] += 1.0;
    r.model.line_version += 1;
    assert!(r.electric_field.out_of_date(&r.model).is_some());
    // The images that need other settings than the run's: after what is
    // asserted of them, the line as it was.
    r.model.line.structures[1].position[2] -= 1.0;
    r.model.line_version -= 1;
    if let Some(dir) = png {
        // (The tiled floor's drawing.)
        harness
            .state_mut()
            .ready()
            .unwrap()
            .electric_field
            .set_tiled(true);
        harness
            .state_mut()
            .ready()
            .unwrap()
            .electric_field
            .set_views(Some(0.5), Some(2.0));
        setup_shots(
            &mut harness,
            std::path::Path::new(&dir),
            "ohl-design-electric-field-setup",
        );
    }
}

/// The structures' steel earthed is made by the run, off the window's
/// thread (2026-12-21: every structure's body made on it, 1.9 s on a
/// country): the same field to the bit as with the steel made on the
/// window's thread, the steel said in the notes.
#[test]
fn the_steel_made_by_the_run_gives_the_same_field() {
    let model = || {
        let mut m = synthetic();
        // (A stick drawing for the structures without a body.)
        for st in &mut m.line.structures {
            if st.members.is_empty() {
                let p = st.position;
                st.members = vec![vec![p, [p[0], p[1], p[2] + 30.0]]].into();
            }
        }
        m
    };
    let run = |model: model::Model, here: bool| {
        let mut h = Harness::builder()
            .with_size(egui::vec2(1400.0, 900.0))
            .build_eframe(|_| App::with_model(model, None));
        h.run();
        let ctx = h.ctx.clone();
        {
            let r = h.state_mut().ready().unwrap();
            r.electric_field.tick_only(&r.model, 0);
            r.electric_field.set_steel(true);
            r.electric_field.steel_made_here = here;
            r.electric_field.show(r.case);
            r.electric_field.start(&r.model, &ctx);
        }
        let started = std::time::Instant::now();
        loop {
            h.step();
            let r = h.state_mut().ready().unwrap();
            if let Some(res) = &r.electric_field.job.result {
                let a = res.as_ref().expect("a field");
                return format!("{:?}", a.field);
            }
            assert!(started.elapsed().as_secs() < 300, "no field in 300 s");
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
    };
    let there = run(model(), false);
    assert!(there.contains("the structures' steel earthed"), "{there}");
    assert_eq!(there, run(model(), true));
}

/// The electric field's views: a volume's surfaces drawn on the Electric
/// field layer once a run ends, a cross-section panel's cut computed from
/// the run's charges (the kept charges give the profiles' values again),
/// and everything gone when the window closes.
#[test]
fn the_electric_field_views_are_drawn() {
    let model = synthetic();
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1600.0, 1000.0))
        .build_eframe(|cc| App::with_model(model, cc.wgpu_render_state.clone()));
    harness.run();
    let ctx = harness.ctx.clone();
    {
        let r = harness.state_mut().ready().unwrap();
        r.electric_field.set_views(Some(1.0), Some(4.0));
        // A volume over the first span: it alone ticked.
        r.electric_field.tick_only(&r.model, 0);
        // (The plane: the window's code; the tiled floor has its own tests.)
        r.electric_field.set_tiled(false);
        r.electric_field.show(r.case);
        r.electric_field.start(&r.model, &ctx);
    }
    let started = std::time::Instant::now();
    loop {
        harness.step();
        let r = harness.state_mut().ready().unwrap();
        if let Some(res) = &r.electric_field.job.result {
            let a = res.as_ref().expect("a field");
            assert_eq!(a.field.volumes.len(), 1);
            assert!(a.charges.is_some());
            break;
        }
        assert!(started.elapsed().as_secs() < 120, "no field in 120 s");
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    harness.run();
    {
        let r = harness.state_mut().ready().unwrap();
        let o = &r.view3d.electric_field;
        assert!(!o.surfaces.is_empty(), "surfaces");
        assert!(o.plan.is_empty(), "no isolines from above yet");
        // A cross-section panel in the first span.
        r.open_cut(crate::xsection::CutSpec {
            alignment: "main".into(),
            at: crate::xsection::At::Station(155.0),
            depth: crate::xsection::DEFAULT_DEPTH,
            width: 30.0,
        });
    }
    let started = std::time::Instant::now();
    loop {
        harness.step();
        if harness
            .state_mut()
            .ready()
            .unwrap()
            .electric_field
            .panel_cuts_done()
            == 1
        {
            break;
        }
        assert!(started.elapsed().as_secs() < 60, "no panel cut in 60 s");
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    harness.run();
    {
        let r = harness.state_mut().ready().unwrap();
        assert_eq!(r.view3d.electric_field.cuts.len(), 1);
        let values = r.electric_field.panel_values();
        assert!(values[0].values.iter().any(|v| *v > 0.0));
    }
    harness.state_mut().ready().unwrap().electric_field.fill = false;
    {
        let r = harness.state_mut().ready().unwrap();
        let o = r.electric_field.overlay_change(&r.model).expect("changed");
        assert_eq!(o.cuts.len(), 1);
        assert!(!o.cuts[0].lines.is_empty() && o.cuts[0].bands.is_empty());
        // Closed: nothing drawn.
        r.electric_field.open = false;
        let o = r.electric_field.overlay_change(&r.model).expect("changed");
        assert!(o.surfaces.is_empty() && o.cuts.is_empty());
    }
    // 2D (decided 2026-11-01: the profiles a run of their own): the kept
    // charges on the run's ground give the profiles' values.
    {
        let r = harness.state_mut().ready().unwrap();
        r.electric_field.open = true;
        r.electric_field.set_views(None, None);
        r.electric_field.start(&r.model, &ctx);
    }
    let started = std::time::Instant::now();
    loop {
        harness.step();
        if harness
            .state_mut()
            .ready()
            .unwrap()
            .electric_field
            .job
            .result
            .is_some()
            && !harness
                .state_mut()
                .ready()
                .unwrap()
                .electric_field
                .job
                .running()
        {
            break;
        }
        assert!(started.elapsed().as_secs() < 120, "no field in 120 s");
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    {
        let r = harness.state_mut().ready().unwrap();
        assert!(
            r.electric_field
                .job
                .result
                .as_ref()
                .unwrap()
                .as_ref()
                .unwrap()
                .field
                .volumes
                .is_empty()
        );
        // The kept charges on the run's ground give the profiles' values.
        let Some(Ok(a)) = &r.electric_field.job.result else {
            panic!("a field")
        };
        let charges = a.charges.clone().unwrap();
        let terrain = r.model.ground_for_checks();
        let feet = ohl_electrical::electric::feet_ground(&r.model.line);
        let ground = |x: f64, y: f64| {
            terrain
                .as_ref()
                .and_then(|t| t.height(x, y))
                .unwrap_or_else(|| feet(x, y))
        };
        for p in a.field.profiles[0].points.iter().step_by(10) {
            let plane = ohl_electrical::electric::GroundPlane::fitted(&ground, p.x, p.y, a.radius);
            let e = charges.field([p.x, p.y, p.z], &plane) / 1e3;
            assert!(
                (e - p.e_kv_m).abs() <= 1e-6 * p.e_kv_m.max(1e-3),
                "{e} {}",
                p.e_kv_m
            );
        }
    }
}

/// The Electric field window's inputs are kept in the project: a voltage
/// and a limit set, written into the project's setting for the line
/// worked on once a run starts (not at every change on the page), and
/// read back by a window opened anew.
#[test]
fn the_electric_field_inputs_are_kept_in_the_project() {
    let model = crate::tests::session_edits::synthetic_project("electric-kept");
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1600.0, 1000.0))
        .build_eframe(|_| App::with_model(model, None));
    harness.run();
    let label = {
        let r = harness.state_mut().ready().unwrap();
        let circuits = ohl_electrical::magnetic::circuits(&r.model.line);
        let label = circuits[0].label();
        r.electric_field.set_voltage(&label, 245.0);
        // (The plane: the window's code; the tiled floor has its own tests.)
        r.electric_field.set_tiled(false);
        r.electric_field.set_limit(Some(5.0));
        r.electric_field.set_views(Some(0.5), Some(2.0));
        label
    };
    harness.run();
    let key = {
        let r = harness.state_mut().ready().unwrap();
        let session = r.model.session().unwrap();
        let key = format!(
            "{}.{}",
            crate::electric_field::SETTING,
            session.current_line()
        );
        // Changed only: not written yet.
        let text = session.setting(&key).unwrap().unwrap_or_default();
        assert!(!text.contains("245"), "{text}");
        key
    };
    let ctx = harness.ctx.clone();
    {
        let r = harness.state_mut().ready().unwrap();
        r.electric_field.start(&r.model, &ctx);
    }
    harness.run();
    let r = harness.state_mut().ready().unwrap();
    let session = r.model.session().unwrap();
    let text = session.setting(&key).unwrap().unwrap();
    assert!(text.contains("245") && text.contains(&label), "{text}");
    let mut fresh = crate::electric_field::ElectricFieldWindow::default();
    fresh.keep(&mut r.model, &egui::Context::default());
    assert_eq!(fresh.voltage_of(&label), Some(245.0));
    assert_eq!(fresh.limit(), Some(5.0));
    assert_eq!(fresh.views(), (Some(0.5), Some(2.0)));
}

/// The distance from `p` to the polyline `line`, m.
fn off_polyline(p: [f64; 3], line: &[[f64; 3]]) -> f64 {
    use ohl_core::geometry::vec3::{dist, dot, lerp, sub};
    line.windows(2)
        .map(|w| {
            let d = sub(w[1], w[0]);
            let t = (dot(sub(p, w[0]), d) / dot(d, d).max(1e-30)).clamp(0.0, 1.0);
            dist(p, lerp(w[0], w[1], t))
        })
        .fold(f64::INFINITY, f64::min)
}

/// Distance between conductors in the span with the test plugin and an
/// invented z of 20 m (every pair below it; decided 2026-12-11: "it should
/// work similarly as the unequal winds check"): each pair keeps its two
/// wires as the check computed them — the subconductor its worst station
/// is on, in the pair's weather case —; a row clicked draws them,
/// labelled with the conductor and the case, the line between them on
/// them; **Show all not met** (on) gives the views every pair below z the
/// same way, unticked none; the window closed, none. Display only: the
/// rows are those of a run without it.
#[test]
fn a_distance_result_draws_its_pair_as_computed() {
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1600.0, 900.0))
        .build_eframe(|_| App::with_model(synthetic(), None));
    harness.run();
    if !super::check_shots::check_distance_plugin(&mut harness) {
        return;
    }
    harness.get_by_label("Checks").click();
    harness.run();
    harness.get_by_label_contains("Test distances").hover();
    harness.run();
    harness
        .get_by_label("Distance between conductors (test)…")
        .click();
    harness.run();
    {
        let w = &mut harness.state_mut().ready().unwrap().phase_distance;
        assert!(w.check().is_ok(), "{:?}", w.check().err());
        if w.cases.is_empty() {
            w.cases.insert(0);
        }
        w.values = Some(("invented.toml".into(), "distance = 20.0\n".into()));
    }
    harness.run();
    harness.get_by_label("Run").click();
    let started = std::time::Instant::now();
    let rep = loop {
        harness.step();
        let r = harness.state_mut().ready().unwrap();
        if let (Some(rep), false) = r.phase_distance.report() {
            break rep.as_ref().unwrap().clone();
        }
        assert!(started.elapsed().as_secs() < 120, "no report in 120 s");
        std::thread::sleep(std::time::Duration::from_millis(20));
    };
    assert!(!rep.rows.is_empty());
    // The wires kept are the check's: each a subconductor of its
    // conductor as solved in the pair's case, the worst station on it.
    {
        let r = harness.state_mut().ready().unwrap();
        for x in &rep.rows {
            assert!(x.margin() < 0.0, "z 20 m: {}", x.distance);
            assert_eq!(x.wires.len(), 2);
            let case = r
                .model
                .cases
                .iter()
                .find(|c| c.case.name == x.case)
                .expect("the pair's case is a model case");
            let solved =
                crate::model::Solved::as_shown(&r.model.line, &r.model.library, case.case.clone());
            let cs = ohl_clearance::phase_distance::conductors(
                &r.model.line,
                &solved.shapes,
                &r.model.library,
            );
            for k in 0..2 {
                assert!(off_polyline(x.at[k], &x.wires[k]) < 1e-6, "{x:?}");
                let c = cs
                    .iter()
                    .find(|c| (c.wire.section.clone(), c.wire.span) == x.span[k])
                    .unwrap();
                let subs = ohl_clearance::phase_distance::subconductors(&c.wire);
                assert!(
                    subs.iter().any(|s| s.len() == x.wires[k].len()
                        && s.iter()
                            .zip(&x.wires[k])
                            .all(|(a, b)| ohl_core::geometry::vec3::dist(*a, *b) < 1e-9)),
                    "{:?} {k}",
                    x.span
                );
            }
        }
    }
    // Show all not met, on by default: every pair below z, as computed.
    harness.get_by_label("Show all not met");
    {
        let v = &harness.state_mut().ready().unwrap().view3d;
        let all = &v.measure_all[crate::phase_distance::Kind::Span as usize];
        assert_eq!(all.len(), rep.rows.len());
        for (d, x) in all.iter().zip(&rep.rows) {
            assert_eq!([d.measure.0, d.measure.1], x.at);
            assert!(d.measure.2.contains(&x.case), "{}", d.measure.2);
            assert_eq!(d.wires[0].0, x.wires[0]);
            assert_eq!(d.wires[1].0, x.wires[1]);
        }
    }
    // A row clicked: its two wires as computed, labelled, the line on them.
    let row = &rep.rows[0];
    let label = format!("{} span {}", row.span[0].0, row.span[0].1 + 1);
    harness
        .query_all_by_label(&label)
        .next()
        .unwrap()
        .scroll_to_me();
    harness.run();
    harness.query_all_by_label(&label).next().unwrap().click();
    harness.run();
    {
        let v = &harness.state_mut().ready().unwrap().view3d;
        assert_eq!(v.measure.clone().map(|m| [m.0, m.1]), Some(row.at));
        assert_eq!(v.measure_wires.len(), 2);
        for k in 0..2 {
            assert_eq!(v.measure_wires[k].0, row.wires[k]);
            let want = format!("{} in {}", row.what[k], row.case);
            assert_eq!(v.measure_wires[k].1, want);
        }
    }
    // Unticked: none; ticked: back.
    harness.get_by_label("Show all not met").click();
    harness.run();
    let all = |h: &mut Harness<'_, App>| {
        h.state_mut().ready().unwrap().view3d.measure_all
            [crate::phase_distance::Kind::Span as usize]
            .len()
    };
    assert_eq!(all(&mut harness), 0);
    harness.get_by_label("Show all not met").click();
    harness.run();
    assert_eq!(all(&mut harness), rep.rows.len());
    // The window closed: gone.
    harness.state_mut().ready().unwrap().phase_distance.open = false;
    harness.run();
    assert_eq!(all(&mut harness), 0);
}
