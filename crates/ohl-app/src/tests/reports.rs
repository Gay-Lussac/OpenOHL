// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Tests: Plans & sheets › Reports (roadmap O34), opened from the menu on
//! the synthetic example; with OHL_RENDER_PNG its pictures for the user
//! guide.

use super::*;

/// Frames run after a change: a wide table's columns grow over a few
/// frames and its scroll bars settle (each asks for another frame).
const SETTLE: usize = 10;

/// The window as a picture for the docs (OHL_RENDER_PNG).
fn shot(h: &mut Harness<'_, App>, name: &str) {
    h.run_steps(SETTLE);
    if let Some(dir) = ohl_core::env::var_os("OHL_RENDER_PNG")
        && let Ok(image) = h.render()
    {
        let path = std::path::PathBuf::from(dir).join(name);
        crate::write_png(&path, image.width(), image.height(), image.as_raw()).unwrap();
    }
}

/// Runs the window's report and waits for it.
fn run_report(h: &mut Harness<'_, App>) {
    // Its own answer, not the last report's (a run still on its thread
    // under load left the last one in place).
    let before = h.state_mut().ready().unwrap().reports.job.generation;
    h.get_by_label("Run").click();
    run_until(h, |a| {
        let r = a.ready().unwrap();
        r.reports.job.generation > before && !r.reports.job.running()
    });
    h.run_steps(SETTLE);
    note_colours::assert_red(h, "Reports");
}

/// The reports solved in weather cases, the usage of two checks' last runs
/// (the third not run: said first) and the alignment points, from the
/// window.
fn solved_reports(h: &mut Harness<'_, App>) {
    use crate::reports::Kind;
    let ctx = h.ctx.clone();
    for (kind, words, picture) in [
        (Kind::Spans, "after the heaviest load", "reports-spans"),
        (
            Kind::Departure,
            "Each section's own calculation",
            "reports-departure",
        ),
        (
            Kind::Usage,
            "Checks › Structure loads: not run",
            "reports-usage",
        ),
        (
            Kind::Alignments,
            "taken (by route and alignment",
            "reports-alignments",
        ),
        (Kind::WireData, "3 sections taken", "reports-wire-data"),
        (
            Kind::StructureLoads,
            "The last run of Checks › Structure loads: 3 load cases",
            "reports-structure-loads",
        ),
        (
            Kind::Galloping,
            "The last run of Checks › Galloping ellipses: ",
            "reports-galloping",
        ),
        (
            Kind::ThermalLimit,
            "The last run of Checks › Thermal rating › Clearance: 3 sections searched",
            "reports-thermal-limit",
        ),
    ] {
        {
            let r = h.state_mut().ready().unwrap();
            r.reports.kind = kind;
            if kind == Kind::Usage {
                let file = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                    .join("../../examples/synthetic-line/tension-rules.ohlr");
                r.wire_tensions.rules = ohl_clearance::RuleSet::load(&file).unwrap().tension_rules;
                r.string_checks.rules = vec![ohl_clearance::strings::StringRule::blank(
                    "the strings' own limits",
                )];
                r.wire_tensions.start(&r.model, &ctx);
                r.string_checks.start(&r.model, &ctx);
            }
            if kind == Kind::StructureLoads {
                let file = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                    .join("../../examples/synthetic-line/load-cases.ohllc");
                r.model.sources.load_cases = Some(file);
                r.loads.start(&r.model, &ctx);
            }
            if kind == Kind::Galloping {
                let case = r
                    .model
                    .cases
                    .iter()
                    .position(|c| c.case.name.contains("ice"));
                r.galloping.show(&r.model, case.unwrap());
                r.galloping.open = false;
                r.galloping.start(&r.model, &ctx);
            }
            if kind == Kind::ThermalLimit {
                r.thermal.show(&r.model);
                r.thermal.open = false;
                let rules = ohl_clearance::RuleSet::ground(4.0).rules;
                // (The page takes the Wire clearances window's rules.)
                r.clearances.rules = Some(Ok(rules.clone()));
                r.thermal.start(&r.model, rules, &ctx);
            }
        }
        run_until(h, |a| {
            let r = a.ready().unwrap();
            r.thermal.poll();
            !r.wire_tensions.job.running()
                && !r.string_checks.job.running()
                && !r.loads.running()
                && !r.galloping.job.running()
                && !r.thermal.running()
        });
        h.get_by_label("Setup").click();
        h.run();
        h.get_by_label_contains(words);
        shot(h, &format!("{picture}-setup.png"));
        run_report(h);
        {
            let r = h.state_mut().ready().unwrap();
            let m = r.reports.job.result.as_ref().unwrap().as_ref().unwrap();
            assert_eq!(m.kind, kind);
            assert!(!m.table.rows.is_empty());
            crate::reports::assert_read_as_held(m);
            // Its printable page, for the guide's cross-sections.
            if let Some(dir) = ohl_core::env::var_os("OHL_RENDER_PNG") {
                let page = std::path::PathBuf::from(dir).join(format!("{picture}.html"));
                std::fs::write(page, m.document.html()).unwrap();
            }
            assert_eq!(
                m.others.is_empty(),
                matches!(kind, Kind::Alignments | Kind::ThermalLimit)
            );
            if kind == Kind::Usage {
                assert!(m.not_safe[0].starts_with("NOT CHECKED"));
            }
            if kind == Kind::StructureLoads {
                // Every load of the run, each once.
                let own = r.loads.results.as_ref().unwrap().as_ref().unwrap();
                let n: usize = own.iter().map(|c| c.loads.len()).sum();
                assert_eq!(m.table.rows.len(), n);
                assert!(m.document.html().contains("<svg "));
            }
            if kind == Kind::Galloping {
                // Every pair of the run, each once.
                let own = r.galloping.job.result.as_ref().unwrap().as_ref().unwrap();
                assert_eq!(m.others[0].1.len(), own.rows.len());
                assert!(m.document.html().contains("<svg "));
            }
            if kind == Kind::ThermalLimit {
                // The search's own limits, the lowest drawn first; what
                // changed in the page's other mode does not touch them.
                let own = r.thermal.limits.as_ref().unwrap().as_ref().unwrap();
                assert_eq!(m.table.rows.len(), own.len());
                for (row, l) in m.table.rows.iter().zip(own) {
                    if let Ok(ohl_thermal::limit::Limit::At(t)) = l.result {
                        assert_eq!(row.0[5], format!("{t:.1}"));
                    }
                }
                let drawn = own.iter().filter(|l| l.governing.is_some()).count();
                assert!(drawn > 0);
                assert_eq!(m.document.html().matches("<svg ").count(), drawn);
                r.thermal.mode = crate::thermal::ClearanceMode::AtCurrent;
                r.thermal.current = Some(900.0);
                let limit = crate::thermal::ClearanceMode::Limit;
                assert_eq!(r.thermal.out_of_date_of(&r.model, limit), None);
                r.thermal.options.max_temperature += 10.0;
                assert!(r.thermal.out_of_date_of(&r.model, limit).is_some());
                r.thermal.options.max_temperature -= 10.0;
            }
        }
        shot(h, &format!("{picture}.png"));
    }
}

/// The Reports window from the menu: the line summary set up and run,
/// then the structure heights with a limit, some flagged.
#[test]
fn reports_window() {
    let model = crate::bench::synthetic();
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1500.0, 950.0))
        .build_eframe(|_| App::with_model(model, None));
    harness.run();
    harness.get_by_label("Plans & sheets").click();
    harness.run();
    harness.get_by_label("Reports…").click();
    harness.run();
    assert!(harness.state_mut().ready().unwrap().reports.open);
    harness.get_by_label("Report: user guide ↗");
    harness.get_by_label_contains("3 sections taken");
    shot(&mut harness, "reports-setup.png");
    run_report(&mut harness);
    {
        let r = harness.state_mut().ready().unwrap();
        let m = r.reports.job.result.as_ref().unwrap().as_ref().unwrap();
        assert_eq!(m.kind, crate::reports::Kind::Summary);
        let spans: usize = r.model.cases[r.reports.case]
            .shapes
            .iter()
            .map(|s| s.spans.len())
            .sum();
        assert_eq!(m.table.rows.len(), spans);
    }
    harness.get_by_label("Printable page (HTML)…");
    harness.get_by_label("Shapefiles…");
    shot(&mut harness, "reports-summary.png");
    {
        let r = harness.state_mut().ready().unwrap();
        r.reports.kind = crate::reports::Kind::Heights;
        r.reports.limit = "28".into();
    }
    harness.run();
    run_report(&mut harness);
    {
        let r = harness.state_mut().ready().unwrap();
        let m = r.reports.job.result.as_ref().unwrap().as_ref().unwrap();
        assert_eq!(m.kind, crate::reports::Kind::Heights);
        let flagged = m.table.rows.iter().filter(|r| r.1.is_set()).count();
        assert!(flagged > 0 && flagged < m.table.rows.len());
    }
    shot(&mut harness, "reports-heights.png");
    solved_reports(&mut harness);
    // The clearance report (part 2): from the Vertical clearances
    // window's last run — a ground rule of 30 m, every span below.
    let ctx = harness.ctx.clone();
    {
        let r = harness.state_mut().ready().unwrap();
        let w = &mut r.vertical_clearances;
        w.show(&r.model);
        let mut rule = crate::clearance_zones::first_rule();
        rule.distance = ohl_clearance::rules::Requirement::Fixed(30.0);
        w.rules = vec![rule];
        w.start(&mut r.model, &ctx);
        w.wait(std::time::Duration::from_secs(60), |_| {});
        w.open = false;
        let found = w.report.as_ref().unwrap().as_ref().unwrap();
        assert!(!found.zone.findings.is_empty());
        assert_eq!(found.cuts.len(), found.zone.findings.len());
        r.reports.kind = crate::reports::Kind::Clearances;
    }
    harness.run();
    harness.get_by_label("Setup").click();
    harness.run();
    harness.get_by_label_contains("to draw (the check's own rules");
    shot(&mut harness, "reports-clearances-setup.png");
    run_report(&mut harness);
    {
        let r = harness.state_mut().ready().unwrap();
        let m = r.reports.job.result.as_ref().unwrap().as_ref().unwrap();
        assert_eq!(m.kind, crate::reports::Kind::Clearances);
        let found = r
            .vertical_clearances
            .report
            .as_ref()
            .unwrap()
            .as_ref()
            .unwrap();
        assert_eq!(m.table.rows.len(), found.zone.findings.len());
        // Its printable page with the drawings, for the guide.
        if let Some(dir) = ohl_core::env::var_os("OHL_RENDER_PNG") {
            std::fs::write(
                std::path::PathBuf::from(dir).join("clearance-report.html"),
                m.document.html(),
            )
            .unwrap();
        }
    }
    shot(&mut harness, "reports-clearances.png");
    // The wire clearance report (part 3): from the Clearances window's
    // last run — the phases closer than 30 m, every pair below.
    {
        let r = harness.state_mut().ready().unwrap();
        let rules = ohl_clearance::RuleSet::parse(
            "[[rule]]\nname = \"Phases (30 m)\"\ntarget = \"same_line\"\nradial = 30\n",
        )
        .unwrap()
        .rules;
        let input = super::clearances::clearance_input(&r.model, rules);
        let found = crate::clearance::run(&input).unwrap();
        assert!(!found.findings.is_empty());
        r.clearances.report = Some(Ok(found));
        r.clearances.stale = false;
        r.reports.kind = crate::reports::Kind::Wires;
    }
    harness.run();
    run_report(&mut harness);
    {
        let r = harness.state_mut().ready().unwrap();
        let m = r.reports.job.result.as_ref().unwrap().as_ref().unwrap();
        assert_eq!(m.kind, crate::reports::Kind::Wires);
        let found = r.clearances.report.as_ref().unwrap().as_ref().unwrap();
        assert_eq!(m.table.rows.len(), found.findings.len());
        if let Some(dir) = ohl_core::env::var_os("OHL_RENDER_PNG") {
            std::fs::write(
                std::path::PathBuf::from(dir).join("wire-clearance-report.html"),
                m.document.html(),
            )
            .unwrap();
        }
    }
    shot(&mut harness, "reports-wire-clearances.png");
}

/// The synthetic project with invented trees along its first two spans: a
/// clump every 80 m, 7 to 15 m beside the wires, one of them under dense
/// firs without a ground point.
fn with_trees(name: &str) -> model::Model {
    let first = synthetic_project(name);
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
    for (k, w) in at.windows(2).enumerate().take(2) {
        let (a, b) = (w[0], w[1]);
        let length = (b[0] - a[0]).hypot(b[1] - a[1]);
        let u = [(b[0] - a[0]) / length, (b[1] - a[1]) / length];
        let place = |s: f64, off: f64, up: f64| {
            let z = a[2] + s / length * (b[2] - a[2]) + up;
            [
                a[0] + s * u[0] - off * u[1],
                a[1] + s * u[1] + off * u[0],
                z,
            ]
        };
        let hole = |s: f64, off: f64| k == 1 && (90.0..=170.0).contains(&s) && off.abs() > 2.0;
        for i in 0..=(length / 4.0) as usize {
            for j in -10..=10 {
                let (s, off) = (4.0 * i as f64, 4.0 * f64::from(j));
                if !hole(s, off) {
                    add(place(s, off, 0.0), 2);
                }
            }
        }
        let clumps = ((length - 50.0) / 80.0).max(0.0) as usize;
        for c in 0..=clumps {
            let side = if c % 2 == 0 { 1.0 } else { -1.0 };
            for t in 0..14_u32 {
                let (i, j) = (f64::from(t * 7 % 11), f64::from(t * 5 % 8));
                let s = 30.0 + 80.0 * c as f64 + 2.5 * i;
                let high = 6.0 + f64::from(t * 13 % 19);
                add(place(s, side * (7.0 + 1.2 * j), high), 5);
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
    crate::lidar_tests::load(&file)
}

/// The vegetation and danger trees: refused before a run, then its own
/// findings in its own sites, each drawn, the questionable trees with
/// them; out of date once the check's settings change.
#[test]
fn danger_trees_from_the_last_run() {
    use crate::reports::Kind;
    let model = with_trees("reports-danger-trees");
    let file = model.sources.file.clone();
    let mut h = Harness::builder()
        .with_size(egui::vec2(1500.0, 950.0))
        .build_eframe(|_| App::with_model(model, None));
    h.run();
    {
        let r = h.state_mut().ready().unwrap();
        r.reports.open = true;
        r.reports.kind = Kind::DangerTrees;
        r.vegetation.show(0);
        r.vegetation.settings.clearance = ohl_clearance::rules::Requirement::Fixed(6.0);
    }
    h.run();
    h.get_by_label_contains("no vegetation check run yet (Checks › Vegetation)");
    let ctx = h.ctx.clone();
    {
        let r = h.state_mut().ready().unwrap();
        r.vegetation.start(&r.model, &ctx);
    }
    run_until(&mut h, |a| {
        let v = &a.ready().unwrap().vegetation;
        v.job.result.is_some() && !v.job.running()
    });
    h.state_mut().ready().unwrap().vegetation.open = false;
    h.run();
    h.get_by_label_contains("The last run of Checks › Vegetation: ");
    shot(&mut h, "reports-danger-trees-setup.png");
    run_report(&mut h);
    {
        let r = h.state_mut().ready().unwrap();
        let own = r.vegetation.job.result.as_ref().unwrap().as_ref().unwrap();
        // The wires of the spans with findings, no others, kept with it.
        let wires = own.wires.as_ref().expect("a run keeps them");
        assert_eq!(wires.spans.len(), own.places.len());
        assert!(
            (wires.spans.iter())
                .all(|s| { own.places.contains(&(s.wire.section.clone(), s.wire.span)) })
        );
        let findings = own.findings();
        let distance = r.vegetation.settings.site_distance;
        let sites = ohl_clearance::work_sites::work_sites(&findings, distance);
        assert!(!sites.sites.is_empty() && own.questionable_points > 0);
        let m = r.reports.job.result.as_ref().unwrap().as_ref().unwrap();
        assert_eq!(m.kind, Kind::DangerTrees);
        assert_eq!(m.table.rows.len(), sites.sites.len());
        for (row, s) in m.table.rows.iter().zip(&sites.sites) {
            assert_eq!(row.0[2], s.points.to_string());
            let worst = format!("{:.2}", s.worst(&findings));
            assert!(row.0[5] == worst || row.0[6] == worst, "{row:?} {worst}");
        }
        assert_eq!(m.others[0].1.len(), findings.listed().len());
        assert_eq!(m.others[1].1.len(), own.questionable.len());
        crate::reports::assert_read_as_held(m);
        let html = m.document.html();
        assert_eq!(html.matches("<svg ").count(), sites.sites.len());
        if let Some(dir) = ohl_core::env::var_os("OHL_RENDER_PNG") {
            let page = std::path::PathBuf::from(dir).join("danger-trees-report.html");
            std::fs::write(page, html).unwrap();
        }
    }
    shot(&mut h, "reports-danger-trees.png");
    // A saved run holds no wires: solved again, the same drawings.
    let page = |h: &mut Harness<'_, App>| {
        let r = h.state_mut().ready().unwrap();
        let m = r.reports.job.result.as_ref().unwrap().as_ref().unwrap();
        let mut points = Vec::new();
        m.others[0].1.csv_to(&mut points).unwrap();
        (m.document.html(), String::from_utf8(points).unwrap())
    };
    let kept = page(&mut h);
    {
        let r = h.state_mut().ready().unwrap();
        let own = r.vegetation.job.result.as_mut().unwrap().as_mut().unwrap();
        own.wires = None;
    }
    h.run();
    run_report(&mut h);
    assert_eq!(page(&mut h), kept);
    // The table of every point shown: every row of it, those in view
    // written, one searched for found.
    let points = kept.1.lines().count() - 1;
    h.get_by_label("points").click();
    h.run();
    h.get_by_label(&format!("{points} of {points} rows shown"));
    shot(&mut h, "reports-danger-trees-points.png");
    h.get_by_label("main").click();
    h.run();
    // The run saved in the performed checks and opened from there again:
    // the same points in the same rows. (It keeps the margins to the
    // millimetre: rounded again to two decimals, the last may differ.)
    {
        let r = h.state_mut().ready().unwrap();
        r.vegetation.open = true;
        r.vegetation.set_save_name("trees 1");
    }
    h.run_steps(2);
    h.get_by_label("Save in Performed checks").click_accesskit();
    h.run_steps(3);
    {
        let r = h.state_mut().ready().unwrap();
        let saved = r.model.session().unwrap().report("trees 1").expect("saved");
        r.vegetation = Default::default();
        r.check_library_out(crate::check_library::Out {
            open: Some(saved),
            ..Default::default()
        });
    }
    h.run_steps(3);
    h.state_mut().ready().unwrap().vegetation.open = false;
    h.run();
    run_report(&mut h);
    let again = page(&mut h);
    let rows = |text: &str| -> Vec<Vec<String>> {
        let split = |l: &str| l.split(',').map(str::to_owned).collect();
        text.lines().map(split).collect()
    };
    let (again, kept) = (rows(&again.1), rows(&kept.1));
    assert_eq!(again.len(), kept.len());
    for (a, b) in again.iter().zip(&kept) {
        assert_eq!(a.len(), b.len());
        for (a, b) in a.iter().zip(b) {
            let near = match (a.parse::<f64>(), b.parse::<f64>()) {
                (Ok(a), Ok(b)) => (a - b).abs() < 0.0101,
                _ => a == b,
            };
            assert!(near, "{a} {b}");
        }
    }
    {
        let r = h.state_mut().ready().unwrap();
        let m = r.reports.job.result.as_ref().unwrap().as_ref().unwrap();
        crate::reports::assert_read_as_held(m);
    }
    // Another setting in the check's window: its run is out of date, and
    // so is the report's.
    h.state_mut().ready().unwrap().vegetation.settings.buffer += 1.0;
    h.run();
    run_report(&mut h);
    {
        let r = h.state_mut().ready().unwrap();
        let m = r.reports.job.result.as_ref().unwrap().as_ref().unwrap();
        assert!(m.not_safe[0].starts_with("NOT CHECKED"), "{:?}", m.not_safe);
        assert!(!m.document.html().contains("<svg "));
    }
    drop(h);
    std::fs::remove_dir_all(file.parent().unwrap()).ok();
}

/// A rule file with something in every table.
const EVERY_TABLE: &str = r#"
format = "ohl-clearance-rules"
version = 4
name = "everything"
[wind]
steps = true
step = "50 Pa"
sides = "both"
[check]
circuits = ["Example 1"]
search_distance = "80 m"
wind_study_min = 120.0
cases = ["everyday"]
[vegetation]
classes = [42]
root_ball = 0.05
[aviation]
height_limit = "60 m"
source = "a law, article 1"
[[departure_limit]]
name = "clamp A"
max_down_deg = 12.0
[[rule]]
name = "Ground"
target = "ground"
vertical = "7 m"
[[rule]]
name = "Radial"
target = "ground"
radial = "6 m"
[[rule]]
name = "Between wires"
target = "same_line"
radial = "3 m"
[[tension_rule]]
name = "Everyday"
factor = 0.25
[[string_rule]]
name = "Strings"
[[internal_rule]]
name = "Inside"
distance = "2 m"
[[lightning_rule]]
name = "Shield"
method = "angle"
outer_angle = 30.0
[[ice_shedding_rule]]
name = "Shed"
distance = "2 m"
factor = 0.5
"#;

/// Every window that writes a rule file writes back what it read of it and
/// does not edit: each table, and what `[check]` holds for another window.
/// A table added to the rule file later is asked for here: the pattern below
/// names every field, and each must be in [`EVERY_TABLE`]. A window written
/// later: the sources are searched for the ones that write a rule file.
#[test]
fn the_check_windows_write_the_whole_rule_file_back() {
    use ohl_clearance::RuleSet;
    let model = crate::bench::synthetic();
    let dir = crate::temp_dirs::removed_at_end(
        std::env::temp_dir().join(format!("ohl-app-{}-whole-rule-file", std::process::id())),
    );
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("everything.ohlr");
    std::fs::write(&file, EVERY_TABLE).unwrap();
    let read = RuleSet::load(&file).unwrap();
    // The parts of a set, each by name and as written alone; the name of
    // the set and the checks it declares are the window's.
    let parts = |set: &RuleSet| -> Vec<(&'static str, String, bool)> {
        let RuleSet {
            name: _,
            checks: _,
            rules,
            wind,
            check,
            vegetation,
            tension_rules,
            string_rules,
            internal_rules,
            lightning_rules,
            ice_shedding_rules,
            aviation,
            departure_limits,
        } = set;
        let mut names: Vec<&str> = rules.iter().map(|r| r.name.as_str()).collect();
        names.sort_unstable();
        // (A window's scope and Use local conditions are its own.)
        let check = check.as_ref().map(|c| (c.wind_study_min, &c.cases));
        vec![
            ("rule", format!("{names:?}"), rules.is_empty()),
            ("wind", format!("{wind:?}"), wind.is_none()),
            ("check", format!("{check:?}"), check.is_none()),
            (
                "vegetation",
                format!("{vegetation:?}"),
                vegetation.is_none(),
            ),
            (
                "tension_rule",
                format!("{tension_rules:?}"),
                tension_rules.is_empty(),
            ),
            (
                "string_rule",
                format!("{string_rules:?}"),
                string_rules.is_empty(),
            ),
            (
                "internal_rule",
                format!("{internal_rules:?}"),
                internal_rules.is_empty(),
            ),
            (
                "lightning_rule",
                format!("{lightning_rules:?}"),
                lightning_rules.is_empty(),
            ),
            (
                "ice_shedding_rule",
                format!("{ice_shedding_rules:?}"),
                ice_shedding_rules.is_empty(),
            ),
            ("aviation", format!("{aviation:?}"), aviation.is_none()),
            (
                "departure_limit",
                format!("{departure_limits:?}"),
                departure_limits.is_empty(),
            ),
        ]
    };
    for (table, _, empty) in parts(&read) {
        assert!(!empty, "EVERY_TABLE has no {table}");
    }
    let mut windows: Vec<(&str, RuleSet)> = Vec::new();
    macro_rules! of {
        ($($module:ident :: $window:ident),+) => {$({
            let mut w = crate::$module::$window::default();
            w.file = Some(file.clone());
            w.show(&model);
            windows.push((stringify!($module), w.rule_set()));
        })+};
    }
    of!(
        wire_tensions::WireTensionsWindow,
        string_checks::StringChecksWindow,
        lightning::LightningWindow,
        ice_shedding::IceSheddingWindow,
        internal_clearances::InternalClearancesWindow
    );
    for measure in [
        ohl_clearance::zone::Measure::Vertical,
        ohl_clearance::zone::Measure::Radial,
    ] {
        let mut w = crate::clearance_zones::ZoneWindow::new(measure);
        w.file = Some(file.clone());
        w.show(&model);
        windows.push(("clearance_zones", w.rule_set()));
    }
    for (window, written) in &windows {
        let again = RuleSet::parse(&written.to_toml()).unwrap();
        for ((table, want, _), (_, got, _)) in parts(&read).into_iter().zip(parts(&again)) {
            assert_eq!(got, want, "{window} changed [{table}]");
        }
        assert_eq!(again.written_version(), 4, "{window}");
        // For the checks it was for, and the window's own.
        for c in ohl_clearance::rules::PresetCheck::ALL {
            assert!(again.is_for(c), "{window}: {c:?}");
        }
    }
    let src = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    for f in std::fs::read_dir(src).unwrap() {
        let f = f.unwrap().path();
        let module = f.file_stem().unwrap().to_string_lossy().into_owned();
        if !f.extension().is_some_and(|e| e == "rs") {
            continue;
        }
        let text = std::fs::read_to_string(&f).unwrap();
        // (Its own, or the common one of the windows with a kind of rule.)
        if text.contains("fn rule_set(&self) -> RuleSet")
            || text.contains("impl check_ui::WindowRule for ")
        {
            assert!(
                windows.iter().any(|(w, _)| *w == module),
                "{module} is not tested here"
            );
        }
    }
}
