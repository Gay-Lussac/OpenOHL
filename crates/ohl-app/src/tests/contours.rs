// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Contour lines of the ground (O37 part 2): made in the background on the
//! example survey's surface, on the surface exactly, made again when the
//! settings change, none for a surface not shown, written as DXF.

use crate::contours::{Contours, Settings, write};

/// Runs `c.frame` until it has made its lines (or 60 s).
fn made(c: &mut Contours, model: &crate::model::Model, s: &Settings) {
    let ctx = eframe::egui::Context::default();
    c.frame(model, s, &ctx);
    let t0 = std::time::Instant::now();
    while c.making() {
        assert!(t0.elapsed().as_secs() < 60, "not made in 60 s");
        std::thread::sleep(std::time::Duration::from_millis(10));
        c.frame(model, s, &ctx);
    }
}

#[test]
fn contours_of_the_ground_are_made_kept_and_written() {
    let model = super::survey_points::surveyed_project("contours", &[]);
    let ground = model.ground.clone().expect("the survey is the ground");
    let mut c = Contours::default();
    let s = Settings::default();
    made(&mut c, &model, &s);
    let d = c.drawn.clone().expect("made");
    assert!(d.label.starts_with("the ground"), "{}", d.label);
    assert!(!d.lines.is_empty());
    assert!(d.lines.iter().any(|l| l.index));
    for l in &d.lines {
        assert_eq!(l.index, (l.z / 5.0).round() * 5.0 == l.z);
        for p in &l.points {
            let h = ground.height(p[0], p[1]).unwrap();
            assert!((h - l.z).abs() < 1e-6, "{h} on the line of {}", l.z);
        }
    }
    // Thinned copies: never more points, ends kept.
    for copy in &d.thinned {
        for (k, l) in copy.iter().enumerate() {
            assert!(l.len() <= d.lines[k].points.len());
            assert_eq!(l.last(), d.lines[k].points.last());
        }
    }
    // Kept: the same settings make nothing again.
    made(&mut c, &model, &s);
    assert!(std::sync::Arc::ptr_eq(&d, c.drawn.as_ref().unwrap()));
    // Another interval: made again, about twice the lines.
    let half = Settings {
        interval: 0.5,
        ..Settings::default()
    };
    made(&mut c, &model, &half);
    let d2 = c.drawn.clone().unwrap();
    assert!(d2.lines.len() > d.lines.len());
    // Written: a DXF with every line.
    let dir = crate::temp_dirs::removed_at_end(
        std::env::temp_dir().join(format!("ohl-app-contours-{}", std::process::id())),
    );
    std::fs::create_dir_all(&dir).unwrap();
    let said = write(&d, &dir.join("c.dxf"), "").unwrap();
    assert!(
        said.starts_with(&format!("{} lines written", d.lines.len())),
        "{said}"
    );
    let back = ohl_background::dxf::read_dxf(&std::fs::read(dir.join("c.dxf")).unwrap()).unwrap();
    assert_eq!(back.lines.len(), d.lines.len());
    let said = write(&d, &dir.join("c.zip"), "").unwrap();
    assert!(said.contains("no .prj"), "{said}");
    // A surface not shown: nothing drawn.
    let other = Settings {
        surface: "not shown".into(),
        ..Settings::default()
    };
    made(&mut c, &model, &other);
    assert!(c.drawn.is_none());
    std::fs::remove_dir_all(&dir).ok();
}
