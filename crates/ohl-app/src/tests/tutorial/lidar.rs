// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Chapter 11 of the tutorial (LiDAR points): the starter's points
//! imported, looked at, the vegetation check on them, a ground built from
//! them. Goes on with the project of the chapters before.

use super::*;

/// The number of points the file has (what the tutorial says).
const POINTS_IN_FILE: usize = 25_902;

/// The chapter, on the open project whose files are in `dir`.
pub(super) fn chapter(h: &mut Harness<'_, App>, dir: &std::path::Path) {
    // File › Import › LiDAR points (LAS/LAZ)…; Choose files… is a native
    // dialog: its file set, for the picture as the reader sees it.
    let file = dir.join(crate::starter::LIDAR);
    assert!(file.is_file(), "copied beside the project");
    click(h, "File");
    h.get_by_label_contains("Import").hover();
    h.run();
    click(h, "LiDAR points (LAS/LAZ)…");
    h.get_by_label("Choose files…");
    let choose = |h: &mut Harness<'_, App>, file: std::path::PathBuf| {
        let r = h.state_mut().ready().unwrap();
        r.survey_import.as_mut().unwrap().files = vec![file];
        h.run();
    };
    choose(
        h,
        std::path::Path::new("/Users/tester/Documents/My first line").join(crate::starter::LIDAR),
    );
    shot_of(h, "import-lidar", "Import LAS/LAZ");
    choose(h, file);
    h.get_by_label("Import").click();
    h.step();
    wait(h, "the import", |a| {
        let r = a.ready().unwrap();
        (r.survey_job.as_ref()).is_some_and(|j| j.done.is_some())
            && r.model.points_written.is_none()
            && !r.model.points.is_empty()
    });
    let (title, said) = {
        let job = h.state_mut().ready().unwrap().survey_job.as_ref().unwrap();
        (job.title.clone(), job.done.clone().unwrap().unwrap())
    };
    assert!(
        said.contains(&format!("{POINTS_IN_FILE} points from 1 files imported")),
        "{said}"
    );
    shot_of(h, "import-lidar-done", &title);
    click(h, "Close");
    // The 3D view: the wood between T2 and T3.
    h.state_mut().show_tab(crate::app::Tab::View3d);
    let t3 = above(h, "T3", 4.0);
    look_at(h, [t3[0] - 110.0, t3[1] + 12.0, t3[2]], 190.0, 240.0, 20.0);
    shot_view(h, "lidar-3d");

    // Project › Terrain › Terrain surfaces (TIN)… › Build from LiDAR.
    crate::tests::line_menu(h, "Terrain");
    click(h, "Terrain surfaces (TIN)…");
    h.get_by_label("Build").scroll_to_me();
    h.run();
    h.get_by_label("Build").click();
    h.step();
    wait(h, "the ground from the points", |a| {
        let r = a.ready().unwrap();
        !r.surfaces.busy()
    });
    // The ground stays the survey's; the checks take the new one (the
    // round button under "checks" in its row).
    let row = h.get_by_label("LiDAR ground").rect().center().y;
    let round = h
        .query_all_by_role(egui::accesskit::Role::RadioButton)
        .filter(|n| (n.rect().center().y - row).abs() < 6.0)
        .max_by(|a, b| a.rect().left().total_cmp(&b.rect().left()))
        .unwrap();
    round.click();
    h.step();
    wait(h, "the checks' ground", |a| {
        let m = &a.ready().unwrap().model;
        m.check_surface.as_deref() == Some("LiDAR ground")
            && m.surface_read.is_none()
            && m.check_ground.is_some()
    });
    assert_eq!(
        h.state_mut().ready().unwrap().model.ground_source,
        "surface starter-survey"
    );
    shot_of(h, "lidar-surface", "Terrain surfaces (TIN)");
    h.state_mut().ready().unwrap().surfaces.open = false;
    h.run();

    // Checks › Vegetation…: every weather case ticked, c left at 5 m, Run.
    click(h, "Checks");
    click(h, "Vegetation…");
    assert!(h.state_mut().ready().unwrap().vegetation.open);
    h.get_by_label_contains("Weather cases: 1 of 5").click();
    h.run();
    click(h, "All");
    close_menus(h);
    assert_eq!(h.state_mut().ready().unwrap().vegetation.cases.len(), 5);
    shot_of(h, "vegetation-setup", "Vegetation and danger trees");
    run_in(h, "Vegetation and danger trees").click();
    h.step();
    wait(h, "the vegetation", |a| {
        matches!(a.ready().unwrap().vegetation.result(), (Some(_), false))
    });
    {
        let r = h.state_mut().ready().unwrap();
        let rep = r.vegetation.result().0.unwrap().as_ref().unwrap();
        // Young trees grown up under the wires, a wood of which some trees
        // could fall onto them; every tree has its base, and nothing is
        // left unchecked.
        assert_eq!(rep.questionable_points, 0);
        let found: Vec<_> = (rep.spans.iter())
            .filter(|s| s.encroaching + s.fall_in > 0)
            .map(|s| (s.section.as_str(), s.span, s.encroaching, s.fall_in))
            .collect();
        assert_eq!(found, [("S1", 1, 0, 99), ("S1", 2, 9, 0), ("S5", 2, 5, 0)]);
        let nearest = rep.spans.iter().filter_map(|s| s.nearest);
        let nearest = nearest.map(|n| n.0).fold(f64::INFINITY, f64::min);
        assert!((nearest - 3.75).abs() < 0.005, "{nearest}");
        assert!(
            !rep.notes.iter().any(|n| n.contains("NOT CHECKED")),
            "{:?}",
            rep.notes
        );
    }
    shot_of(h, "vegetation", "Vegetation and danger trees");
    // A click on the row of the span T2–T3: the views go there.
    click(h, "Dock as a panel");
    h.state_mut().show_tab(crate::app::Tab::View3d);
    h.query_all_by_label("S1 span 2").next().unwrap().click();
    h.run();
    assert_eq!(
        h.state_mut().ready().unwrap().selection,
        Selection::Span {
            section: "S1".into(),
            span: 1,
        }
    );
    shot(h, "danger-trees");
    // The findings by area, for the people who cut.
    click(h, "by work site (6)");
    h.state_mut().ready().unwrap().vegetation.open = false;
    h.run();
}
