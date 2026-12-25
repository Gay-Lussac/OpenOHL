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
        }
        run_until(h, |a| {
            let r = a.ready().unwrap();
            !r.wire_tensions.job.running() && !r.string_checks.job.running()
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
            assert_eq!(m.others.is_empty(), kind == Kind::Alignments);
            if kind == Kind::Usage {
                assert!(m.not_safe[0].starts_with("NOT CHECKED"));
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
        let flagged = m.table.rows.iter().filter(|r| r.1).count();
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

/// Every check window keeps the limits of the departure angles its rule
/// file gives and writes them back; a file without them stays without.
#[test]
fn the_check_windows_keep_the_departure_limits() {
    let model = crate::bench::synthetic();
    let dir = crate::temp_dirs::removed_at_end(
        std::env::temp_dir().join(format!("ohl-app-{}-departure-limits", std::process::id())),
    );
    std::fs::create_dir_all(&dir).unwrap();
    for (name, limits) in [("with.ohlr", 1), ("without.ohlr", 0)] {
        let file = dir.join(name);
        let table = "[[departure_limit]]\nname = \"clamp A\"\nmax_down_deg = 12.0\n";
        std::fs::write(&file, table.repeat(limits)).unwrap();
        let set = ohl_clearance::RuleSet::load(&file).unwrap();
        assert_eq!(set.departure_limits.len(), limits);
        macro_rules! kept {
            ($($window:ty),+) => {$({
                let mut w = <$window>::default();
                w.file = Some(file.clone());
                w.show(&model);
                let written = w.rule_set();
                assert_eq!(written.departure_limits, set.departure_limits, "{}", stringify!($window));
                assert_eq!(written.written_version() == 4, limits == 1);
            })+};
        }
        kept!(
            crate::wire_tensions::WireTensionsWindow,
            crate::string_checks::StringChecksWindow,
            crate::lightning::LightningWindow,
            crate::ice_shedding::IceSheddingWindow,
            crate::internal_clearances::InternalClearancesWindow
        );
    }
}
