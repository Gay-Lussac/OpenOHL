// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! File › Import › Height model… on the synthetic line, with invented
//! height files (ESRI ASCII grids, 5 m): the window's estimate, Run, the
//! progress with Stop (nothing kept), the import kept; files in another
//! system refused; the ticks of Project › Terrain › Backgrounds; the 3D
//! view's tiles read and drawn; and (with `OHL_RENDER_PNG`, made as
//! `USER=tester`) the user guide's pictures.

use super::*;

use ohl_background::height::{self, Extent, HeightStore};

use super::session_edits::synthetic_project;
use crate::height_model::{self as hm, ImportWindow};
use crate::scene::Layer;

/// Invented heights around the synthetic line, m: a valley floor a little
/// under the project's own ground where the line is (that ground drawn
/// over it), slopes rising away from it, ridged and cut by gullies.
fn hills(x: f64, y: f64) -> f64 {
    let dx = (-100.0 - x).max(x - 1350.0).max(0.0);
    let dy = (-150.0 - y).max(y - 650.0).max(0.0);
    let away = dx.hypot(dy);
    let gullies = 9.0 * (away / 300.0).min(1.0) * ((x + 0.6 * y) / 45.0).sin().abs();
    495.0 + 0.004 * x + away * (0.28 + 0.12 * (x / 230.0).sin() * (y / 170.0).cos()) - gullies
}

/// Four ESRI ASCII grids of 350 × 280 samples, 5 m, covering x −1 000 to
/// 2 500 m and y −1 200 to 1 600 m around the synthetic line, in a
/// folder of `dir`; a `.prj` naming `epsg` beside each, if given.
fn height_folder(dir: &Path, epsg: Option<u16>) -> PathBuf {
    let folder = dir.join("heights");
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).unwrap();
    let (s, cols, rows) = (5.0, 350u32, 280u32);
    for (k, (x0, top)) in [
        (-1000.0, 1600.0),
        (750.0, 1600.0),
        (-1000.0, 200.0),
        (750.0, 200.0),
    ]
    .into_iter()
    .enumerate()
    {
        let mut t = format!(
            "ncols {cols}\nnrows {rows}\nxllcorner {x0}\nyllcorner {}\ncellsize {s}\n\
             NODATA_value -9999\n",
            top - f64::from(rows) * s
        );
        for r in 0..rows {
            for c in 0..cols {
                let x = x0 + (f64::from(c) + 0.5) * s;
                let y = top - (f64::from(r) + 0.5) * s;
                t += &format!("{:.2} ", hills(x, y));
            }
            t.push('\n');
        }
        let path = folder.join(format!("h{k}.asc"));
        std::fs::write(&path, t).unwrap();
        if let Some(e) = epsg {
            std::fs::write(
                path.with_extension("prj"),
                format!("PROJCS[\"invented\",AUTHORITY[\"EPSG\",\"{e}\"]]"),
            )
            .unwrap();
        }
    }
    folder
}

/// The project's folder.
fn folder_of(m: &model::Model) -> PathBuf {
    m.sources.file.parent().unwrap().to_path_buf()
}

/// Runs `h` until `done` or 60 s.
fn until(h: &mut Harness<'_, App>, what: &str, done: impl Fn(&mut Harness<'_, App>) -> bool) {
    let t0 = std::time::Instant::now();
    while !done(h) {
        assert!(t0.elapsed().as_secs() < 60, "{what}: not in 60 s");
        h.step();
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    h.run_steps(2);
}

/// The window reads the files' headers, gives the estimate, runs; Stop
/// keeps nothing; run again, the height model is kept, shown, and the
/// Backgrounds list it.
#[test]
fn the_import_window_estimates_runs_and_stops() {
    let m = synthetic_project("height-import");
    let file = m.sources.file.clone();
    let heights = height_folder(&folder_of(&m), None);
    let mut h = super::ground_windows::harness(m);
    h.state_mut().ready().unwrap().height.import = Some(ImportWindow::with_files(vec![heights]));
    until(&mut h, "the estimate", |h| {
        h.query_by_label_contains("Estimate: about").is_some()
    });
    h.get_by_label_contains("4 files (");
    h.get_by_label_contains("samples every 5 m");
    // Run, held before it reads anything: the progress with Stop.
    hm::HOLD.store(true, std::sync::atomic::Ordering::Relaxed);
    h.get_by_label("Run").click();
    h.run_steps(3);
    // The job's row: what, the bar, the time, Stop.
    h.get_by_role(egui::accesskit::Role::ProgressIndicator);
    h.get_by_label("Stop").click();
    h.run_steps(2);
    hm::HOLD.store(false, std::sync::atomic::Ordering::Relaxed);
    until(&mut h, "stopped", |h| {
        h.query_by_label_contains("nothing was kept").is_some()
    });
    assert!(
        HeightStore::read_only(&file).unwrap().is_none(),
        "a stopped import keeps nothing"
    );
    assert!(
        h.state_mut()
            .ready()
            .unwrap()
            .model
            .backgrounds
            .height
            .is_none()
    );
    // Run to the end.
    h.get_by_label("Run").click();
    until(&mut h, "imported", |h| {
        h.query_by_label_contains("Imported:").is_some()
    });
    let store = HeightStore::read_only(&file).unwrap().unwrap();
    let kept = store.model().unwrap().unwrap();
    assert_eq!((kept.cols, kept.rows, kept.spacing), (700, 560, 5.0));
    assert!(!store.index().unwrap().is_empty());
    let r = h.state_mut().ready().unwrap();
    assert_eq!(r.model.backgrounds.height.as_ref(), Some(&kept));
    assert!(r.visible.contains(&Layer::HeightModel));
    // Heights read back to 1 cm at a sample (level 0, tile 0, 0).
    let t = store.tile(0, 0, 0).unwrap().unwrap();
    let (x, y) = (kept.x0 + 7.0 * 5.0, kept.y0 - 11.0 * 5.0);
    assert!((f64::from(t.h[11 * height::SIDE + 7]) - hills(x, y)).abs() < 0.006);
}

/// Files naming another EPSG system than the project's are refused, with
/// the reason; Run imports nothing.
#[test]
fn files_in_another_system_are_refused() {
    let mut m = synthetic_project("height-crs");
    m.line.crs = "EPSG:2056".into();
    let file = m.sources.file.clone();
    let heights = height_folder(&folder_of(&m), Some(32632));
    let mut h = super::ground_windows::harness(m);
    h.state_mut().ready().unwrap().height.import = Some(ImportWindow::with_files(vec![heights]));
    until(&mut h, "the refusal", |h| {
        h.query_by_label_contains("the files are in EPSG:32632, the project in EPSG:2056")
            .is_some()
    });
    assert!(h.query_by_label_contains("Estimate: about").is_none());
    h.get_by_label("Run").click();
    h.run_steps(4);
    assert!(HeightStore::read_only(&file).unwrap().is_none());
}

/// The synthetic project with the invented height model imported (2 km
/// at full detail, coarser to 50 km: all of it here).
fn imported(name: &str) -> model::Model {
    let mut m = synthetic_project(name);
    let heights = height_folder(&folder_of(&m), None);
    let sources: Vec<height::Source> = height::height_files(&[heights])
        .iter()
        .map(|f| height::scan(f).unwrap())
        .collect();
    let extent = Extent {
        near: 2000.0,
        far_level: 3,
        far: 50_000.0,
    };
    let plan = height::plan(&sources, &m.line.crs, &hm::line_corridor(&m).lines, extent).unwrap();
    hm::run_import(
        &m.sources.file,
        &sources,
        &plan,
        "heights",
        &ohl_terrain::Progress::default(),
    )
    .unwrap();
    let mut log = Vec::new();
    m.backgrounds = crate::backgrounds::load(&m.sources.file, &mut log);
    assert!(m.backgrounds.height.is_some(), "{log:?}");
    m
}

/// Project › Terrain › Backgrounds: the height model shown or hidden (both
/// views), in each view on its own.
#[test]
fn the_layer_ticks_show_and_hide_it_in_each_view() {
    let mut r = crate::app::Ready::new(imported("height-ticks"));
    r.visible.insert(Layer::HeightModel);
    let mut h = Harness::new_ui_state(|ui, r: &mut crate::app::Ready| hm::menu_rows(ui, r), r);
    h.run();
    h.get_by_label_contains("in the plan view").click();
    h.run();
    assert!(h.state().model.hidden_backgrounds.contains(hm::PLAN_KEY));
    assert!(!h.state().model.hidden_backgrounds.contains(hm::VIEW3D_KEY));
    h.get_by_label_contains("in the 3D view").click();
    h.run();
    assert!(h.state().model.hidden_backgrounds.contains(hm::VIEW3D_KEY));
    h.get_by_label_contains("in the plan view").click();
    h.run();
    assert!(!h.state().model.hidden_backgrounds.contains(hm::PLAN_KEY));
    h.get_by_label_contains("Height model (5 m,").click();
    h.run();
    assert!(!h.state().visible.contains(&Layer::HeightModel));
    h.get_by_label_contains("Height model (5 m,").click();
    h.run();
    assert!(h.state().visible.contains(&Layer::HeightModel));
}

/// The 3D view reads the tiles in the background and draws them: the
/// readers' queue empties, tiles are drawn within the budget.
#[test]
fn the_3d_view_reads_and_draws_the_tiles() {
    if !crate::bench::gpu() {
        return;
    }
    let m = imported("height-3d");
    let mut h = Harness::builder()
        .with_size(egui::vec2(1200.0, 800.0))
        .wgpu()
        .build_eframe(|cc| App::with_model(m, cc.wgpu_render_state.clone()));
    h.state_mut().show_tab(crate::app::Tab::View3d);
    h.state_mut()
        .ready()
        .unwrap()
        .visible
        .insert(Layer::HeightModel);
    until(&mut h, "tiles drawn", |h| {
        let s = h.state_mut().ready().unwrap().view3d.height.stats;
        s.drawn > 0 && s.pending == 0
    });
    let s = h.state_mut().ready().unwrap().view3d.height.stats;
    assert!(
        s.triangles > 0 && s.triangles <= crate::lod::DEFAULT_HEIGHT_TRIANGLES,
        "{s:?}"
    );
}

/// Runs `h` until the plan's relief has tiles and none of the view is still
/// to be shaded or put on the graphics card (60 s at most).
fn relief_settled(h: &mut Harness<'_, App>) {
    let relief = |h: &Harness<'_, App>| {
        h.ctx
            .tex_manager()
            .read()
            .allocated()
            .filter(|(_, meta)| meta.name.starts_with("relief-"))
            .count()
    };
    until(h, "relief tiles shaded", |h| {
        relief(h) > 0 && !h.state_mut().ready().unwrap().plan.relief_waits()
    });
}

/// The plan view's relief: tiles read and shaded in the background, put
/// on the graphics card as textures, none asked for once all are there.
#[test]
fn the_plan_shades_the_relief_in_the_background() {
    let m = imported("height-plan");
    let mut h = super::ground_windows::harness(m);
    h.state_mut().show_tab(crate::app::Tab::Plan);
    h.state_mut()
        .ready()
        .unwrap()
        .plan
        .set_view([700.0, 200.0], 0.2);
    relief_settled(&mut h);
    // Every tile of the view shaded: an idle frame asks for no other. (The
    // reader asks for a frame just after it hands its last tile over: that
    // one may still come.)
    until(&mut h, "an idle frame", |h| {
        let delay = h
            .output()
            .viewport_output
            .get(&egui::ViewportId::ROOT)
            .map(|v| v.repaint_delay);
        delay == Some(std::time::Duration::MAX)
    });
    assert!(!h.state_mut().ready().unwrap().plan.relief_waits());
}

/// The user guide's pictures of the height model (`OHL_RENDER_PNG`, made
/// as `USER=tester`): the import window with its estimate, the 3D view,
/// the plan's relief.
#[test]
fn height_model_rendered_for_the_guide() {
    let Some(dir) =
        ohl_core::env::var_os("OHL_RENDER_PNG").filter(|_| ohl_render::headless_device().is_ok())
    else {
        return;
    };
    assert_eq!(crate::files::user(), "tester", "made with USER=tester");
    let dir = PathBuf::from(dir);
    let size = egui::vec2(1400.0, 900.0);
    let save = |h: &mut Harness<'_, App>, name: &str, title: Option<&str>| {
        h.event(egui::Event::PointerGone);
        h.run_steps(2);
        let image = h.render().unwrap();
        let ppp = image.width() as f32 / size.x;
        let image = match title.and_then(|t| super::tool_shots::window_rect(h, t)) {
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
    // The window with its estimate (the files given, the model not
    // imported yet).
    let m = synthetic_project("height-shot-window");
    let heights = height_folder(&folder_of(&m), None);
    let mut h = Harness::builder()
        .with_size(size)
        .wgpu()
        .build_eframe(|cc| App::with_model(m, cc.wgpu_render_state.clone()));
    h.run();
    h.state_mut().ready().unwrap().height.import = Some(ImportWindow::with_files(vec![heights]));
    until(&mut h, "the estimate", |h| {
        h.query_by_label_contains("Estimate: about").is_some()
    });
    save(&mut h, "height-model-import", Some("Import a height model"));
    // Imported: the 3D view, then the plan.
    let m = imported("height-shot-views");
    let mut h = Harness::builder()
        .with_size(size)
        .wgpu()
        .build_eframe(|cc| App::with_model(m, cc.wgpu_render_state.clone()));
    h.state_mut().show_tab(crate::app::Tab::View3d);
    h.state_mut()
        .ready()
        .unwrap()
        .visible
        .insert(Layer::HeightModel);
    h.run_steps(3);
    // Farther than the line fitted: the valley's slopes in view.
    if let Some(cam) = h.state_mut().ready().unwrap().view3d.camera.as_mut() {
        cam.distance *= 2.2;
    }
    until(&mut h, "tiles drawn", |h| {
        let s = h.state_mut().ready().unwrap().view3d.height.stats;
        s.drawn > 0 && s.pending == 0
    });
    save(&mut h, "height-model-3d", None);
    h.state_mut().show_tab(crate::app::Tab::Plan);
    let r = h.state_mut().ready().unwrap();
    r.visible.remove(&Layer::Orthophotos);
    // The whole height model in view (3.5 km).
    r.plan.set_view([700.0, 200.0], 0.2);
    relief_settled(&mut h);
    save(&mut h, "height-model-plan", None);
}
