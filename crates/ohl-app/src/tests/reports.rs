// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Tests: Plans & sheets › Reports (roadmap O34), opened from the menu on
//! the synthetic example; with OHL_RENDER_PNG its pictures for the user
//! guide.

use super::*;

/// The window as a picture for the docs (OHL_RENDER_PNG).
fn shot(h: &mut Harness<'_, App>, name: &str) {
    h.run();
    if let Some(dir) = ohl_core::env::var_os("OHL_RENDER_PNG")
        && let Ok(image) = h.render()
    {
        let path = std::path::PathBuf::from(dir).join(name);
        crate::write_png(&path, image.width(), image.height(), image.as_raw()).unwrap();
    }
}

/// Runs the window's report and waits for it.
fn run_report(h: &mut Harness<'_, App>) {
    h.get_by_label("Run").click();
    run_until(h, |a| {
        let r = a.ready().unwrap();
        r.reports.job.result.is_some() && !r.reports.job.running()
    });
    h.step();
    h.run();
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
}
