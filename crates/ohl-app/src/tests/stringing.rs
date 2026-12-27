// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Tests: Project › Sections › Stringing chart and Clipping offsets of a
//! pull (roadmap O30), opened from the menu on the synthetic example; with
//! OHL_RENDER_PNG their pictures for the user guide.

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

/// The Stringing chart from the menu: set up, Run, the sections, one
/// section's chart; the numbers are the Sagging panel's.
#[test]
fn stringing_chart_window() {
    let model = crate::bench::synthetic();
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1500.0, 950.0))
        .build_eframe(|_| App::with_model(model, None));
    harness.run();
    line_menu(&mut harness, "Sections");
    harness.get_by_label("Stringing chart…").click();
    harness.run();
    {
        let r = harness.state_mut().ready().unwrap();
        assert!(r.stringing_chart.open);
        r.stringing_chart.temperatures = [-20.0, 80.0, 10.0];
        r.stringing_chart.states = [true, true, false, false];
    }
    harness.run();
    harness.get_by_label("What it gives: user guide ↗");
    harness.get_by_label_contains("3 sections taken");
    shot(&mut harness, "stringing-chart-setup.png");
    harness.get_by_label("Run").click();
    run_until(&mut harness, |a| {
        let r = a.ready().unwrap();
        r.stringing_chart.job.result.is_some() && !r.stringing_chart.job.running()
    });
    harness.step();
    {
        let r = harness.state_mut().ready().unwrap();
        let c = r
            .stringing_chart
            .job
            .result
            .as_ref()
            .unwrap()
            .as_ref()
            .unwrap();
        assert_eq!(c.sections.len(), 3);
        assert!(c.failures().is_empty(), "{:?}", c.failures());
        assert_eq!(c.sections[0].states.len(), 2);
    }
    harness.run();
    harness.get_by_label("Full report (CSV)…");
    // The head line counts the notes under it.
    harness.get_by_label_contains("2 notes NOT ON THE SAFE SIDE below");
    note_colours::assert_red(&harness, "Stringing chart");
    shot(&mut harness, "stringing-chart-sections.png");
    harness.get_by_label_contains("Chart of ").click();
    harness.run();
    shot(&mut harness, "stringing-chart-section.png");
}

/// Clipping offsets of a pull from the menu, on a span of S1: Run, the
/// structures with their offsets.
#[test]
fn clipping_offsets_window() {
    let model = crate::bench::synthetic();
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1500.0, 950.0))
        .build_eframe(|_| App::with_model(model, None));
    harness.run();
    harness.state_mut().ready().unwrap().selection = crate::selection::Selection::Span {
        section: "S1".into(),
        span: 0,
    };
    line_menu(&mut harness, "Sections");
    harness.get_by_label("Clipping offsets of a pull…").click();
    harness.run();
    {
        let r = harness.state_mut().ready().unwrap();
        assert_eq!(r.clipping_offsets.first, "S1");
        r.clipping_offsets.temperatures[1] = r.clipping_offsets.temperatures[0] + 20.0;
    }
    harness.run();
    shot(&mut harness, "clipping-offsets-setup.png");
    harness.get_by_label("Run").click();
    run_until(&mut harness, |a| {
        let r = a.ready().unwrap();
        r.clipping_offsets.job.result.is_some() && !r.clipping_offsets.job.running()
    });
    harness.step();
    {
        let r = harness.state_mut().ready().unwrap();
        let p = r
            .clipping_offsets
            .job
            .result
            .as_ref()
            .unwrap()
            .as_ref()
            .unwrap();
        assert!(p.total > 0.0);
    }
    harness.run();
    harness.get_by_label("The offsets: user guide ↗");
    harness.get_by_label_contains("2 notes NOT ON THE SAFE SIDE below");
    note_colours::assert_red(&harness, "Clipping offsets");
    shot(&mut harness, "clipping-offsets.png");
}
