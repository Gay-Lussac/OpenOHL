// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Cable mechanics' further models in OHL-Design (roadmap O22): the
//! bimetallic model said in the Sections table, the section window and a
//! span's Properties (item 1). Every value here is INVENTED (the
//! synthetic example line).

use super::*;

use crate::tables::{BIMETALLIC_COLUMN, TableKind};

/// The windows of the O22 items as PNGs in `OHL_RENDER_PNG` (made as
/// `USER=tester`; `OHL_RENDER_ONLY` a comma list of names): the load case
/// form's **subconductors broken** (`load-case-subconductors.png`), the
/// Sections table's bimetallic and initial tension columns
/// (`sections-models.png`) and the Sag to the limits window
/// (`sag-to-limits.png`).
#[test]
fn o22_windows_rendered_for_review() {
    let Some(dir) =
        ohl_core::env::var_os("OHL_RENDER_PNG").filter(|_| ohl_render::headless_device().is_ok())
    else {
        return;
    };
    assert_eq!(crate::files::user(), "tester", "made with USER=tester");
    let dir = PathBuf::from(dir);
    let only = ohl_core::env::var_os("OHL_RENDER_ONLY").map(|s| s.to_string_lossy().into_owned());
    let wanted = |name: &str| {
        only.as_deref()
            .is_none_or(|o| o.split(',').any(|x| x == name))
    };
    let size = egui::vec2(1300.0, 900.0);
    let harness = |model: model::Model| {
        let mut h = Harness::builder()
            .with_size(size)
            .wgpu()
            .build_eframe(|cc| App::with_model(model, cc.wgpu_render_state.clone()));
        h.run();
        h
    };
    let save = |h: &mut Harness<'_, App>, name: &str, rect: Option<egui::Rect>| {
        h.event(egui::Event::PointerGone);
        h.run_steps(4);
        let image = h.render().unwrap();
        let ppp = image.width() as f32 / size.x;
        let image = match rect {
            Some(r) => super::tool_shots::crop(&image, r, ppp),
            None => image,
        };
        crate::write_png(
            &dir.join(format!("{name}.png")),
            image.width(),
            image.height(),
            image.as_raw(),
        )
        .unwrap();
    };
    if wanted("load-case-subconductors") {
        // S1 a twin bundle (in memory), its span 2 broken, 1 of 2.
        let mut model = synthetic_project("o22-shots-subconductors");
        model.line.sections[0].bundle = 2;
        let mut h = harness(model);
        h.state_mut().ready().unwrap().open_page = Some((
            crate::app::Tab::Library(crate::library::LibraryKind::LoadCases),
            None,
        ));
        h.run();
        h.run();
        h.get_by_label_contains("S1 span 2 (").click();
        h.run();
        h.get_all_by_role(egui::accesskit::Role::ComboBox)
            .find(|n| n.accesskit_node().value().as_deref() == Some("all 2 (the whole phase)"))
            .unwrap()
            .click();
        h.run();
        h.get_all_by_label("1")
            .rfind(|n| n.accesskit_node().role() != egui::accesskit::Role::ComboBox)
            .unwrap()
            .click();
        h.run_steps(4);
        let label = h.get_by_label("subconductors broken").rect();
        let rect = egui::Rect::from_min_max(
            egui::pos2(label.left() - 30.0, label.top() - 330.0),
            egui::pos2(label.left() + 600.0, label.bottom() + 60.0),
        )
        .intersect(egui::Rect::from_min_size(egui::Pos2::ZERO, size));
        save(&mut h, "load-case-subconductors", Some(rect));
    }
    if wanted("sections-models") {
        // S1 strung after creep (in memory); the columns of the stringing
        // and the models shown, the others hidden.
        let kind = TableKind::Sections;
        let keep = [
            "id",
            "cable",
            "bundle",
            "condition",
            "value",
            "temp °C",
            crate::tables::INITIAL_COLUMN,
            "calculation",
            BIMETALLIC_COLUMN,
        ];
        // S3 by catenary constant (its tension worked out).
        let mut model = after_creep("o22-shots-sections");
        model.line.sections[2].stringing = ohl_line::Stringing::CatenaryConstant {
            constant: 1500.0,
            temperature: 15.0,
            condition: ohl_line::StrungAt::Initial,
        };
        let mut h = harness(model);
        let hidden = kind
            .columns()
            .iter()
            .map(|c| c.0.to_string())
            .filter(|c| !keep.contains(&c.as_str()))
            .collect();
        crate::tables::hide_columns(&h.ctx, kind, hidden);
        h.state_mut().ready().unwrap().open_page = Some((crate::app::Tab::Table(kind), None));
        run_until(&mut h, |h| {
            let r = h.state_mut().ready().unwrap();
            r.tables
                .get(&kind)
                .is_some_and(|p| p.initial.last.is_some_and(|(n, _)| n >= 2))
        });
        h.run();
        // The table's bar, its heads and rows (as the tables' shots).
        let rect = egui::Rect::from_min_max(egui::pos2(100.0, 110.0), egui::pos2(1250.0, 330.0));
        save(&mut h, "sections-models", Some(rect));
    }
    if wanted("sag-to-limits") {
        let mut rule = ohl_clearance::tension::TensionRule::blank("everyday 20 %");
        rule.cases = vec!["everyday".into()];
        rule.factor = 0.2;
        let mut h = harness(synthetic_project("o22-shots-sag"));
        {
            let r = h.state_mut().ready().unwrap();
            r.wire_tensions.rules = vec![rule];
            crate::app::open_sag_limits(r, vec!["S1".into()]);
        }
        h.run();
        h.get_by_label("Run").click();
        run_until(&mut h, |h| {
            h.state_mut()
                .ready()
                .unwrap()
                .sag_limits
                .job
                .result
                .is_some()
        });
        h.run_steps(4);
        let rect = super::tool_shots::window_rect(&h, "Sag to the limits");
        save(&mut h, "sag-to-limits", rect);
    }
}

/// The Sections table's **bimetallic** cell says the model of each
/// section's wire with a core — the default as the default, the line's
/// bird cage NOT ON THE SAFE SIDE — and its hover is the command line's
/// note itself (one wording); the section window and Properties show it.
#[test]
fn the_bimetallic_model_is_said_in_the_table_and_the_windows() {
    let mut model = synthetic_project("bimetallic-cell");
    let kind = TableKind::Sections;
    let k = kind.column(BIMETALLIC_COLUMN);
    let s = model.line.sections[0].clone();
    let use_of = crate::wire_models::model_of(&model, &s.cable).expect("a wire with a core");
    let rows = kind.rows(&model, 0);
    let row = rows.iter().find(|r| r.key == s.id).unwrap();
    assert!(
        row.cells[k] == "compression (default)" || row.cells[k].starts_with("compression, past"),
        "{}",
        row.cells[k]
    );
    assert_eq!(use_of, ohl_cables::BimetallicUse::Unlimited);
    // The line's bird cage: not on the safe side, the CLI's note on hover.
    model.line.bimetallic.behavior = ohl_cables::BimetallicBehavior::BirdCage;
    let rows = kind.rows(&model, 0);
    let row = rows.iter().find(|r| r.key == s.id).unwrap();
    assert_eq!(row.cells[k], "bird cage — NOT ON THE SAFE SIDE");
    let hover = crate::wire_models::hover(&model, 0, &s.id, &s.cable).unwrap();
    let cli = ohl_line::bimetallic_notes(&model.line, &model.library);
    let note = ohl_cables::BimetallicUse::BirdCage.note(&s.cable, &format!("section {}", s.id));
    assert!(hover.starts_with(&note), "{hover}");
    // The same words as the command line's (there with all its sections).
    let (head, _) = note.split_once(" (section").unwrap();
    assert!(cli.iter().any(|n| n.starts_with(head)), "{cli:?}");
    // The section window and a span's Properties.
    let mut h = Harness::builder()
        .with_size(egui::vec2(1300.0, 900.0))
        .build_eframe(|_| App::with_model(model, None));
    h.run();
    let span = Selection::Span {
        section: s.id.clone(),
        span: 0,
    };
    h.state_mut().ready().unwrap().select(span.clone());
    h.run();
    assert!(h.query_all_by_label("bimetallic model").count() >= 1);
    assert!(
        h.query_all_by_label("bird cage — NOT ON THE SAFE SIDE")
            .next()
            .is_some()
    );
    super::objects::use_tool(&mut h, crate::tools::Tool::Edit, span, None);
    h.run();
    assert!(h.query_all_by_label("bimetallic model").count() >= 2);
}

/// Runs frames until `done` holds (a background run answered), at most
/// some 30 s.
fn run_until(h: &mut Harness<'_, App>, done: impl Fn(&mut Harness<'_, App>) -> bool) {
    for _ in 0..600 {
        h.run_steps(2);
        if done(h) {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    panic!("not done in time");
}

/// S1 of the synthetic line strung to 22 kN after creep (in memory).
fn after_creep(name: &str) -> model::Model {
    let mut model = synthetic_project(name);
    model.line.sections[0].stringing = ohl_line::Stringing::Tension {
        horizontal_tension: 22_000.0,
        temperature: 15.0,
        condition: ohl_line::StrungAt::Creep,
    };
    model
}

/// The Sections table's **initial kN** (roadmap O22 item 3): the initial
/// tension worked back of a section strung after creep, with the line
/// `ohl line` prints as its hover (the same words), worked out in the
/// background for the rows drawn only — the sections strung to an
/// initial value ask nothing — and taken by Copy.
#[test]
fn the_initial_tension_is_worked_back_for_the_rows_drawn() {
    let model = after_creep("initial-column");
    let budget = ohl_loads::default_budget();
    let cli = ohl_line::solve::final_stringing_notes(&model.line, &model.library, &budget);
    let (text, hover) =
        crate::tables::worked_back_cell(&model.line, &model.library, "S1", &budget).unwrap();
    assert_eq!(cli, std::slice::from_ref(&hover));
    assert!(
        hover.starts_with("section S1: sagged to 22.00 kN")
            && hover.contains(&format!(": {text} kN initial")),
        "{hover}"
    );
    let initial: f64 = text.parse().unwrap();
    // Creep only lengthens: never below the value after creep.
    assert!(initial >= 22.0, "{initial}");
    let mut h = Harness::builder()
        .with_size(egui::vec2(1500.0, 900.0))
        .build_eframe(|_| App::with_model(model, None));
    h.run();
    h.state_mut().ready().unwrap().open_page =
        Some((crate::app::Tab::Table(TableKind::Sections), None));
    let copied = |h: &mut Harness<'_, App>, id: &str| {
        let r = h.state_mut().ready().unwrap();
        r.tables
            .get(&TableKind::Sections)
            .and_then(|p| p.initial.copied(id))
    };
    run_until(&mut h, |h| copied(h, "S1").is_some());
    assert_eq!(copied(&mut h, "S1").unwrap(), text);
    // Strung to an initial tension: nothing worked back, nothing asked.
    assert_eq!(copied(&mut h, "S2"), None);
    let r = h.state_mut().ready().unwrap();
    let page = r.tables.get(&TableKind::Sections).unwrap();
    assert!(page.initial.last.is_some_and(|(n, _)| n == 1));
}

/// **Sag to these limits…** of a section's window (roadmap O22 item 3):
/// the window closes, Sag to the limits opens for the section with the
/// Wire tensions window's rules; Run finds what `ohl tensions
/// --sag-to-limits` finds and shows it with the rule that governs before
/// anything changes; Apply makes it the section's stringing as one
/// change, one undo takes it back.
#[test]
fn sag_to_the_limits_is_shown_before_apply_and_applied_as_one_change() {
    use ohl_clearance::tension::TensionRule;
    let model = synthetic_project("sag-limits");
    let mut rule = TensionRule::blank("everyday 20 %");
    rule.cases = vec!["everyday".into()];
    rule.factor = 0.2;
    let mut h = Harness::builder()
        .with_size(egui::vec2(1300.0, 900.0))
        .build_eframe(|_| App::with_model(model, None));
    h.run();
    h.state_mut().ready().unwrap().wire_tensions.rules = vec![rule.clone()];
    let span = Selection::Span {
        section: "S1".into(),
        span: 0,
    };
    super::objects::use_tool(&mut h, crate::tools::Tool::Edit, span, None);
    h.run();
    h.get_by_label("Sag to these limits…").click();
    h.run();
    {
        let r = h.state_mut().ready().unwrap();
        assert!(r.editor.is_none());
        assert!(r.sag_limits.open);
        assert_eq!(r.sag_limits.sections, ["S1"]);
    }
    h.run();
    h.get_by_label("Run").click();
    run_until(&mut h, |h| {
        let r = h.state_mut().ready().unwrap();
        r.sag_limits.job.result.is_some()
    });
    h.run();
    // The command line's own answer.
    let (expected, before) = {
        let r = h.state_mut().ready().unwrap();
        let cases: Vec<_> = r.model.cases.iter().map(|c| c.case.clone()).collect();
        let cli = ohl_clearance::tension::sag_to_limits(
            &r.model.line,
            &r.model.library,
            std::slice::from_ref(&rule),
            &cases,
            &["S1".to_owned()],
            &Default::default(),
            &ohl_core::budget::Budget::new(),
        );
        let found = r.sag_limits.job.result.as_ref().unwrap().as_ref().unwrap();
        assert_eq!(found.sections, cli.sections);
        let s = cli.sections[0].stringing.clone().expect("sagged");
        (s, r.model.line.sections[0].stringing.clone())
    };
    assert_ne!(expected, before);
    // Shown before Apply: the stringing found and what governs.
    h.get_by_label(&crate::editors::describe(&expected));
    assert!(
        h.query_all_by_label_contains("\"everyday 20 %\" in everyday")
            .next()
            .is_some()
    );
    {
        let r = h.state_mut().ready().unwrap();
        assert_eq!(r.model.line.sections[0].stringing, before);
    }
    h.get_by_label("Apply").click();
    h.run();
    let r = h.state_mut().ready().unwrap();
    assert!(!r.sag_limits.open, "{:?}", r.status);
    assert_eq!(r.model.line.sections[0].stringing, expected);
    r.model.undo().unwrap();
    assert_eq!(r.model.line.sections[0].stringing, before);
}

/// **Sag to the limits** with the structures' local conditions
/// (2026-12-22): **Use local conditions** as in Wire tensions when it
/// opens; ticked, it finds what the command finds on the line with them, a
/// lower tension; unticked, it says NOT ON THE SAFE SIDE.
#[test]
fn sag_to_the_limits_takes_the_local_conditions() {
    use ohl_clearance::tension::TensionRule;
    let mut model = synthetic_project("sag-limits-local");
    let mut rule = TensionRule::blank("iced 40 %");
    rule.cases = vec!["glaze ice".into()];
    rule.factor = 0.4;
    model.line.structures[0].local.wire_ice = Some(2.0);
    // A suspension string without a weight (the others have none for the
    // wind area).
    let light = &mut model.line.structures[1].strings[0];
    (light.weight, light.insulator) = (0.0, None);
    let strings = [
        ohl_clearance::solve_notes::NO_WEIGHT_PREFIX,
        ohl_clearance::solve_notes::NO_WIND_AREA_PREFIX,
    ];
    // Those, and the clamps with an estimated jumper, are said either way.
    let jumpers = "NOT ON THE SAFE SIDE for the stringing found";
    let either_way = |n: &str| n.starts_with(jumpers) || strings.iter().any(|p| n.starts_with(p));
    let ctx = egui::Context::default();
    let find = |local: bool| {
        let mut w = crate::sag_limits::SagToLimitsWindow::default();
        w.open_for(
            &model,
            vec!["S1".into()],
            std::slice::from_ref(&rule),
            local,
        );
        assert_eq!(w.local, local);
        w.start(&model, &ctx);
        let t = std::time::Instant::now();
        while w.job.result.is_none() {
            assert!(t.elapsed().as_secs() < 120, "the run hangs");
            std::thread::sleep(std::time::Duration::from_millis(20));
            w.job.poll();
        }
        let found = w.job.result.unwrap().unwrap();
        let Some(ohl_line::Stringing::Tension {
            horizontal_tension, ..
        }) = found.sections[0].stringing
        else {
            panic!("{:?}", found.sections);
        };
        (horizontal_tension, found.notes)
    };
    let (without, said) = find(false);
    for p in strings.into_iter().chain([jumpers]) {
        assert!(said.iter().any(|n| n.starts_with(p)), "{p}: {said:?}");
    }
    assert!(
        said.iter()
            .any(|n| n.contains("NOT ON THE SAFE SIDE") && !either_way(n)),
        "{said:?}"
    );
    let (with, said) = find(true);
    assert!(
        !said
            .iter()
            .any(|n| n.contains("NOT ON THE SAFE SIDE") && !either_way(n)),
        "{said:?}"
    );
    assert!(said[0].contains("1 structure(s)"), "{said:?}");
    assert!(with < 0.95 * without, "{with} {without}");
    let line = ohl_line::local::localized(&model.line, ohl_line::local::Purpose::Strength);
    let cases: Vec<_> = model
        .cases
        .iter()
        .map(|c| c.case.clone())
        .filter(|c| rule.applies(&c.name))
        .collect();
    let cli = ohl_clearance::tension::sag_to_limits(
        &line,
        &model.library,
        std::slice::from_ref(&rule),
        &cases,
        &["S1".to_owned()],
        &Default::default(),
        &ohl_core::budget::Budget::new(),
    );
    assert!(matches!(
        cli.sections[0].stringing,
        Some(ohl_line::Stringing::Tension { horizontal_tension, .. }) if horizontal_tension == with
    ));
}

/// The **Initial [kN]** column on the synthetic country (`OHL_BENCH_PYLONS`,
/// 12 000 by default; every section strung after creep): the table's rows
/// built (nothing worked back), then the rows a table shows worked back as
/// it does (cold, and again), how long. The app's own solve of the line
/// for its views is left out (it runs whether the column is shown or
/// not). One JSON line per measure.
///
/// ```bash
/// cargo test -p ohl-app initial_tensions_on_the_synthetic_country -- --ignored --nocapture
/// ```
#[test]
#[ignore = "a benchmark of the synthetic country"]
fn initial_tensions_on_the_synthetic_country() {
    let pylons = ohl_core::env::var("OHL_BENCH_PYLONS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(12_000);
    let country = ohl_synth::country(&ohl_synth::Settings {
        pylons,
        extent_scale: (pylons as f64 / 12_000.0).sqrt().clamp(0.1, 10.0),
        ..Default::default()
    })
    .expect("a country");
    let t = std::time::Instant::now();
    let model = super::session_edits::synthetic_project_unsolved("initial-country", |line| {
        // The example's creep and load stretch cases kept.
        let creep = line.creep_stretch.clone();
        *line = country.line.clone();
        line.creep_stretch = creep;
        for s in &mut line.sections {
            if let ohl_line::Stringing::Tension { condition, .. } = &mut s.stringing {
                *condition = ohl_line::StrungAt::Creep;
            }
        }
    });
    let sections = model.line.sections.len();
    println!(
        "{}",
        serde_json::json!({"measure": "opened", "pylons": pylons, "sections": sections,
            "seconds": t.elapsed().as_secs_f64()})
    );
    let t = std::time::Instant::now();
    let rows = TableKind::Sections.rows(&model, 0);
    println!(
        "{}",
        serde_json::json!({"measure": "rows built", "rows": rows.len(),
            "seconds": t.elapsed().as_secs_f64()})
    );
    // The rows a table shows (some 20), worked back one after the other
    // as the table's background run does.
    let budget = ohl_loads::default_budget();
    let shown: Vec<String> = model
        .line
        .sections
        .iter()
        .filter(|s| crate::tables::InitialTensions::needs(s))
        .take(21)
        .map(|s| s.id.clone())
        .collect();
    for pass in ["cold", "again"] {
        let t = std::time::Instant::now();
        let good = shown
            .iter()
            .filter(|id| {
                crate::tables::worked_back_cell(&model.line, &model.library, id, &budget).is_ok()
            })
            .count();
        println!(
            "{}",
            serde_json::json!({"measure": "rows shown worked back", "pass": pass,
                "sections": shown.len(), "worked back": good, "of": sections,
                "seconds": t.elapsed().as_secs_f64()})
        );
        assert_eq!(good, shown.len());
    }
}

/// The drop-down of the wire types: each by its id and its name, which says
/// what is assumed in the shipped wires, with a search; the one found is
/// taken.
#[test]
fn a_wire_type_is_found_by_its_name() {
    let library = ohl_cables::Library::load_dir(&root().join("libraries/cables")).unwrap();
    let mut h = Harness::builder()
        .with_size(egui::vec2(900.0, 700.0))
        .build_ui_state(
            |ui, cable: &mut String| {
                crate::editors::wire_type_combo(ui, "test-wire", &library, cable);
            },
            "acsr-drake-26-7".to_owned(),
        );
    h.run();
    h.get_by_role(egui::accesskit::Role::ComboBox).click();
    h.run();
    h.event(egui::Event::Text("Lapwing".into()));
    h.run();
    h.get_by_label_contains("creep partly assumed").click();
    h.run();
    assert_eq!(h.state(), "us-acsr-lapwing");
}

/// On the Model page: a shipped wire strained beyond where its curves are
/// known, by weather case, and the strings computed without a weight or a
/// wind area.
#[test]
fn the_model_page_says_curves_exceeded_and_strings_without_values() {
    let ex = root().join("examples/synthetic-line");
    let dir = crate::temp_dirs::removed_at_end(
        std::env::temp_dir().join(format!("ohl-app-beyond-curves-{}", std::process::id())),
    );
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("line.ohl.json");
    let text = std::fs::read_to_string(ex.join("synthetic-line.ohl.json")).unwrap();
    std::fs::write(&file, text.replace("acsr-drake-26-7", "us-acsr-linnet")).unwrap();
    let model = model::load(
        Sources {
            file,
            library: Some(root().join("libraries/cables")),
            weather: Some(ex.join("weather-cases.ohlwc")),
            point_budget: 1000,
            corridor: 60.0,
            ..Sources::default()
        },
        &|_| {},
    )
    .unwrap();
    let mut h = Harness::builder()
        .with_size(egui::vec2(1400.0, 2400.0))
        .build_eframe(|_| App::with_model(model, None));
    h.run();
    // Solved when shown: the case with ice and wind.
    {
        let r = h.state_mut().ready().unwrap();
        let ice = (r.model.cases.iter())
            .position(|c| c.case.name == "rime ice + wind")
            .unwrap();
        r.show_cases(vec![ice]);
    }
    let started = std::time::Instant::now();
    while h.query_all_by_label_contains("stress-strain").count() == 0 {
        assert!(started.elapsed().as_secs() < 60, "no warning in 60 s");
        std::thread::sleep(std::time::Duration::from_millis(20));
        h.step();
    }
    // (The assemblies give the weights; none gives a wind area.) Its short line
    // in sight, the whole on a click.
    let short = "strings without a wind area: ";
    assert!(h.query_by_label_contains(short).is_some(), "{short}");
    note_colours::open_every_note(&mut h);
    let said = ohl_clearance::solve_notes::NO_WIND_AREA_PREFIX;
    assert!(h.query_by_label_contains(said).is_some(), "{said}");
    let not = ohl_clearance::solve_notes::NO_WEIGHT_PREFIX;
    assert!(h.query_by_label_contains(not).is_none(), "{not}");
    std::fs::remove_dir_all(&dir).ok();
}
