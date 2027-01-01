// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The terrain, background, coordinate-system and LiDAR windows against
//! their help (the help review's batch D5a, decided 2026-12-06: "Unless
//! it's very critical go ahead with recommendations"): every window's
//! **Title: user guide ↗** opens its own page at a section that is a
//! heading of it; with `OHL_RENDER_PNG` naming a folder (and a GPU) each
//! window is rendered as a user sees it (`<name>.png`, the window alone)
//! with the controls it shows, read from its accessibility tree
//! (`<name>-controls.txt`: role and label), to count them against the page
//! (`OHL_RENDER_ONLY` a comma list of names). Made as `USER=tester`.

use super::*;

use egui_kittest::kittest::NodeT;

use crate::tools::Tool;

/// Clicks **`title`: user guide ↗** in `h` and checks what it opened.
pub(super) fn opens(h: &mut Harness<'_, App>, title: &str, guide: (&str, &str)) {
    let label = format!("{title}: user guide ↗");
    h.get_by_label(&label).scroll_to_me();
    h.run();
    h.get_by_label(&label).click_accesskit();
    h.run();
    let ctx = h.ctx.clone();
    opened(&ctx, title, guide);
}

pub(super) fn harness(model: model::Model) -> Harness<'static, App> {
    let mut h = Harness::builder()
        .with_size(egui::vec2(1500.0, 950.0))
        .build_eframe(|_| App::with_model(model, None));
    h.run();
    h
}

/// The synthetic project with the example's invented LiDAR tile in its
/// point cloud "lidar" (the ASPRS classes), read again.
fn lidar_project(name: &str) -> model::Model {
    let first = synthetic_project(name);
    let file = first.sources.file.clone();
    drop(first);
    let ex = root().join("examples/synthetic-line");
    crate::survey_io::import(
        &file,
        &[ex.join("synthetic-lidar.las")],
        "lidar",
        "",
        64.0,
        Some(
            &std::fs::read_to_string(root().join("libraries/lidar-classes/asprs-las-1.4.ohlc"))
                .unwrap(),
        ),
        &|_, _| {},
    )
    .unwrap();
    model::load(
        Sources {
            file,
            library: Some(root().join("libraries/cables")),
            weather: Some(ex.join("weather-cases.ohlwc")),
            load_cases: Some(ex.join("load-cases.ohllc")),
            point_budget: 100_000,
            corridor: 60.0,
            user: Some("tester".into()),
            ..Sources::default()
        },
        &|_| {},
    )
    .unwrap()
}

/// The synthetic project on the example's survey file with the
/// example's survey codes (O28): the road points targets 4.5 m up.
fn survey_codes_project(name: &str) -> model::Model {
    let mut m = synthetic_project_on_ground(name);
    // A copy beside the project (its path is shown).
    let scheme = m.sources.file.with_file_name("survey-codes.ohlc");
    std::fs::copy(
        root().join("examples/synthetic-line/survey-codes.ohlc"),
        &scheme,
    )
    .unwrap();
    m.use_class_scheme(Some(scheme)).unwrap();
    m
}

/// The Edit tool on the ground point nearest the middle of span T2–T3.
fn edit_a_point(h: &mut Harness<'_, App>) {
    let p = {
        let r = h.state_mut().ready().unwrap();
        let a = r.model.line.structure("T2").unwrap().position;
        let b = r.model.line.structure("T3").unwrap().position;
        let mid = [(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0];
        *r.model
            .points
            .iter()
            .filter(|p| p.1 == 2)
            .min_by(|p, q| {
                let d = |x: &crate::model::LidarPoint| {
                    let at = crate::selection::lidar_xyz(&r.model, &x.0);
                    (at[0] - mid[0]).hypot(at[1] - mid[1])
                };
                d(p).total_cmp(&d(q))
            })
            .expect("a ground point")
    };
    use_tool(h, Tool::Edit, Selection::LidarPoint(p), None);
    h.run();
}

/// The window of 40 LiDAR points between T2 and T3, the action withhold
/// (delete) chosen (O41).
fn withhold_points(h: &mut Harness<'_, App>) {
    {
        let r = h.state_mut().ready().unwrap();
        let a = r.model.line.structure("T2").unwrap().position;
        let b = r.model.line.structure("T3").unwrap().position;
        let mid = [(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0];
        let d = |x: &crate::model::LidarPoint| {
            let at = crate::selection::lidar_xyz(&r.model, &x.0);
            (at[0] - mid[0]).hypot(at[1] - mid[1])
        };
        let mut near: Vec<crate::model::LidarPoint> = r.model.points.to_vec();
        near.sort_by(|p, q| d(p).total_cmp(&d(q)));
        near.truncate(40);
        let mut f = crate::lidar_edit::PointsForm::of(&r.model, &near).unwrap();
        f.withhold = true;
        r.editor = Some(crate::editors::Form::Points(f));
    }
    h.run();
}

/// Every window of the batch opens its own section of its page: Terrain
/// surfaces (TIN), the three background windows and the Backgrounds menu,
/// the three coordinate-system windows, Import and Export LAS/LAZ, Survey
/// data display options, Class colours, the LiDAR point editor and the
/// menu Lines on the ground beside the line.
#[test]
fn each_ground_window_opens_its_own_page() {
    type Open = fn(&mut crate::app::Ready);
    let windows: [(&str, Open, (&str, &str)); 12] = [
        (
            "Survey points",
            |r| {
                r.survey_points.get_or_insert_with(Default::default);
            },
            crate::survey_points::HELP,
        ),
        (
            "Terrain surfaces (TIN)",
            |r| r.surfaces.show(&r.model),
            crate::surfaces::HELP,
        ),
        (
            "Import orthophotos or maps",
            |r| r.backgrounds.images = Some(crate::backgrounds::ImageImport::new()),
            crate::backgrounds::IMAGES_HELP,
        ),
        (
            "Import DXF drawing",
            |r| r.backgrounds.drawing = Some(Default::default()),
            crate::backgrounds::DRAWING_HELP,
        ),
        (
            "Remove backgrounds",
            |r| r.backgrounds.remove = Some(None),
            crate::backgrounds::REMOVE_HELP,
        ),
        (
            "Coordinate system",
            |r| r.crs.define = Some(crate::crs::Define::new(&r.model)),
            crate::crs::DEFINE_HELP,
        ),
        (
            "Coordinate system calculator",
            |r| r.crs.calculator = Some(crate::crs::Calculator::new(&r.model)),
            crate::crs::CALCULATOR_HELP,
        ),
        (
            "Reproject project",
            |r| r.crs.reproject = Some(crate::crs::Reproject::new()),
            crate::crs::REPROJECT_HELP,
        ),
        (
            "Import LAS/LAZ",
            |r| r.survey_import = Some(crate::survey_io::ImportDialog::new(&r.model)),
            crate::survey_io::IMPORT_HELP,
        ),
        (
            "Export LAS/LAZ",
            |r| r.survey_export = Some(Default::default()),
            crate::survey_io::EXPORT_HELP,
        ),
        (
            "Survey data display options",
            |r| r.survey_window = Some(crate::app::SurveyDraft::of(&r.model)),
            crate::app::SURVEY_HELP,
        ),
        (
            "Class colours",
            |r| {
                r.class_window.get_or_insert_with(Default::default);
            },
            crate::class_colors::HELP,
        ),
    ];
    let mut h = harness(lidar_project("help-d5a-windows"));
    for (title, open, guide) in windows {
        open(h.state_mut().ready().unwrap());
        h.run();
        h.run();
        opens(&mut h, title, guide);
    }
    // The Edit tool on a LiDAR point: its window's one help entry, the
    // intro's User guide ↗, opens the LiDAR page's section on editing
    // points (help review question 15: no second button).
    let mut h = harness(lidar_project("help-d5a-point"));
    edit_a_point(&mut h);
    assert!(h.query_by_label("LiDAR points: user guide ↗").is_none());
    let form = h
        .state_mut()
        .ready()
        .unwrap()
        .editor
        .take()
        .expect("its window");
    let guide = crate::lidar_edit::HELP;
    assert_eq!(form.guide(), (guide.0.to_owned(), guide.1.to_owned()));
    assert!(anchors_of(guide.0).iter().any(|a| a == guide.1));
    h.run();
    // Project › Terrain › Backgrounds (a menu that stays open).
    let mut h = harness(super::backgrounds_lines::project_with_backgrounds(
        "help-d5a-backgrounds",
    ));
    line_menu(&mut h, "Terrain");
    h.get_by_label("Backgrounds ⏵").hover();
    h.run();
    opens(&mut h, "Backgrounds", crate::backgrounds::MENU_HELP);
}

/// The ground a clearance check measures to is named in its results, a
/// ground built from LiDAR with its NOT ON THE SAFE SIDE note (help
/// review 2026-12-06, Q12); the invented tile names no coordinate system:
/// imported, said and kept with the cloud (Q13).
#[test]
fn clearance_results_name_their_ground() {
    let mut m = lidar_project("ground-named");
    // The ground built when the project opened, from the ground classes.
    assert!(m.ground_from_lidar && m.ground.is_some());
    let notes = crate::check_ground::notes(&m, [("Ground", None), ("Again", None)]);
    assert_eq!(notes.len(), 2, "{notes:?}");
    assert!(
        notes[0].starts_with("Ground: LiDAR ground: lowest point per 1 m cell (classes 2"),
        "{notes:?}"
    );
    assert!(
        notes[1].starts_with("Ground — NOT ON THE SAFE SIDE") && notes[1].contains("each 1 m cell")
    );
    assert!(notes.iter().all(|n| crate::check_ground::is_ground_line(n)));
    // No ground rule: nothing said.
    assert!(crate::check_ground::notes(&m, []).is_empty());
    // Surfaces of the project: one built from LiDAR (its source says so),
    // one imported.
    let s = ohl_session::Session::open(&m.sources.file).unwrap();
    let tri = [[0.0, 0.0, 0.0], [10.0, 0.0, 0.0], [0.0, 10.0, 0.0]];
    s.put_surface(
        "tester",
        "lidar half",
        &crate::check_ground::lidar_source(&[2], 0.5, 50.0, true),
        &tri,
        &[[0, 1, 2]],
    )
    .unwrap();
    s.put_surface("tester", "road", "road.xml (landxml)", &tri, &[[0, 1, 2]])
        .unwrap();
    drop(s);
    m.check_surface = Some("lidar half".into());
    let notes = crate::check_ground::notes(&m, [("Ground", None), ("Road", Some("road"))]);
    assert_eq!(
        notes[0],
        "Ground: terrain surface \"lidar half\" (built from LiDAR: lowest point per 0.5 m cell)"
    );
    assert_eq!(
        notes[1],
        "Ground of rule \"Road\": terrain surface \"road\""
    );
    assert!(notes[2].contains("each 0.5 m cell"), "{notes:?}");
    assert_eq!(notes.len(), 3);
    // A rule's own imported surface alone: named, nothing not safe.
    let notes = crate::check_ground::notes(&m, [("Road", Some("road"))]);
    assert_eq!(
        notes,
        vec!["Ground of rule \"Road\": terrain surface \"road\"".to_owned()]
    );
    // The import's warning kept with the cloud.
    let store = ohl_pointcloud::Store::open(&m.sources.file).unwrap();
    let cloud = store.cloud(Some("lidar")).unwrap();
    assert_eq!(
        store.notes(&cloud).unwrap(),
        vec![format!(
            "synthetic-lidar.las: {}",
            ohl_lidar::crs::NOT_GIVEN
        )]
    );
}

/// Checks › Thermal rating › Clearance names its ground above its results
/// as the clearance checks do (decided 2026-12-07): the notes of
/// [`crate::check_ground::notes`] for its ground rules, shown in the window
/// as a user sees it (a LiDAR ground's NOT ON THE SAFE SIDE note comes from
/// the same notes: [`clearance_results_name_their_ground`]).
#[test]
fn the_thermal_clearance_names_its_ground() {
    use crate::thermal::{ClearanceMode, Page};
    let mut h = harness(synthetic());
    h.get_by_label("Checks").click();
    h.run();
    h.get_by_label("Thermal rating…").click();
    h.run();
    {
        let r = h.state_mut().ready().unwrap();
        if r.thermal.file.is_none() {
            r.thermal
                .choose(root().join("examples/synthetic-line/thermal-ambient.ohlta"));
        }
        r.thermal.page = Page::Clearance;
        r.thermal.mode = ClearanceMode::AtCurrent;
        r.thermal.current = Some(400.0);
    }
    h.run();
    h.get_by_label("Run").click();
    h.step();
    super::plugins_hosting::run_until(&mut h, |a| {
        let r = a.ready().unwrap();
        r.thermal.poll();
        !r.thermal.running() && r.thermal.checks.is_some()
    });
    h.step();
    h.step();
    h.run();
    let notes = {
        let r = h.state_mut().ready().unwrap();
        let rules = match &r.clearances.rules {
            Some(Ok(rules)) => rules.clone(),
            other => panic!("the example's rules: {other:?}"),
        };
        let expected = crate::check_ground::notes(
            &r.model,
            rules
                .iter()
                .filter(|x| x.target == ohl_clearance::Target::Ground)
                .map(|x| (x.name.as_str(), x.surface.as_deref())),
        );
        assert_eq!(r.thermal.ground_notes, expected);
        expected
    };
    assert!(!notes.is_empty());
    assert!(notes[0].starts_with("Ground"), "{notes:?}");
    // Shown above the results.
    for n in &notes {
        h.get_by_label(n);
    }
}

/// View › Lines on the ground beside the line: the menu's **Lines on the
/// ground: user guide ↗** opens its page.
#[test]
fn the_lines_on_the_ground_menu_opens_its_page() {
    let mut settings = crate::ground_lines::Settings::default();
    let mut h = Harness::builder()
        .with_size(egui::vec2(600.0, 900.0))
        .build_ui(move |ui| {
            let mut build = false;
            crate::ground_lines::menu(ui, &mut settings, &[], "", &[], 60.0, None, &mut build);
        });
    h.run();
    h.get_by_label("Lines on the ground: user guide ↗").click();
    h.run();
    let ctx = h.ctx.clone();
    opened(&ctx, "Lines on the ground", crate::ground_lines::HELP);
}

/// A window to render: its name, the window's title (or its start), the
/// project and how it is opened; for a menu, the labels of the items
/// that opened it (their menus shown beside it, the pointer kept on the
/// last).
struct Shot {
    name: &'static str,
    title: &'static str,
    project: fn(&str) -> model::Model,
    open: fn(&mut Harness<'_, App>),
    around: &'static [&'static str],
}

/// Runs `h` until `done` or 180 s.
fn until(h: &mut Harness<'_, App>, done: impl Fn(&mut crate::app::Ready) -> bool) {
    h.run_steps(4);
    let t0 = std::time::Instant::now();
    while !done(h.state_mut().ready().unwrap()) {
        assert!(t0.elapsed().as_secs() < 180, "not done in 180 s");
        h.step();
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    h.run_steps(6);
}

/// The surfaces window with an import under way, as it shows for a big
/// file: its reader 62 % through the data after 25 s, 41 s since the
/// import began. The progress, to stop it.
fn import_under_way(h: &mut Harness<'_, App>) -> std::sync::Arc<ohl_terrain::Progress> {
    use std::time::Duration;
    let p = std::sync::Arc::new(ohl_terrain::Progress::default());
    p.stage(ohl_io::surfaces::stage::FILE, "bytes", Some(184_000_000));
    p.set(184_000_000);
    p.stage(ohl_io::surfaces::stage::DATA, "bytes", Some(184_000_000));
    p.set(114_080_000);
    p.started_ago(Duration::from_secs(25));
    let r = h.state_mut().ready().unwrap();
    r.surfaces.show(&r.model);
    r.surfaces.show_job(
        "importing ground-5m.obj",
        Duration::from_secs(41),
        p.clone(),
    );
    p
}

/// A surface job in the window: what, its stage, the bar of the stage at
/// its share, the time so far and left in the stage, and Stop — which
/// stops it (nothing kept) and says so while it stops.
#[test]
fn a_surface_job_shows_its_stage_bar_time_left_and_stop() {
    let mut h = harness(synthetic_project("surface-job-progress"));
    let p = import_under_way(&mut h);
    h.run_steps(4);
    h.get_by_label_contains("importing ground-5m.obj");
    h.get_by_label_contains("reading the data");
    let bar = h.get_by_role(egui::accesskit::Role::ProgressIndicator);
    assert_eq!(bar.accesskit_node().numeric_value(), Some(62.0));
    // 62 % in 25 s: about 15 s left.
    h.get_by_label_contains("41 s so far · about 15 s left in this stage");
    h.get_by_label("Stop").click();
    h.run_steps(4);
    assert!(p.stopped());
    h.get_by_label_contains("stopping…");
    // A stage not measured: no share, said; once storing, Stop is no
    // longer offered.
    let q = std::sync::Arc::new(ohl_terrain::Progress::default());
    q.keeping().unwrap();
    q.stage(ohl_io::surfaces::stage::STORING, "", None);
    let r = h.state_mut().ready().unwrap();
    r.surfaces
        .show_job("keeping the ground", std::time::Duration::ZERO, q);
    h.run_steps(4);
    h.get_by_label_contains("this stage is not measured");
    h.get_by_label_contains("no estimate");
    let stops: Vec<bool> = h
        .query_all_by_label("Stop")
        .map(|n| n.accesskit_node().is_disabled())
        .collect();
    assert_eq!(stops, [true]);
}

/// The surfaces window with the example's survey imported and a surface
/// built from its LiDAR ground (class 2) kept beside it.
fn surfaces_filled(h: &mut Harness<'_, App>) {
    use crate::surfaces::Action;
    let act = |h: &mut Harness<'_, App>, a: Action| {
        let ctx = h.ctx.clone();
        let app = h.state_mut();
        let mut plugins = std::mem::take(&mut app.plugins);
        let r = app.ready().unwrap();
        let project = r.model.sources.file.clone();
        r.surfaces
            .act(a, &mut r.model, &mut plugins, "tester", &project, &ctx);
        app.plugins = plugins;
    };
    {
        let r = h.state_mut().ready().unwrap();
        r.surfaces.show(&r.model);
    }
    let survey = root().join("examples/synthetic-line/synthetic-survey.csv");
    act(h, Action::Import(survey));
    until(h, |r| r.model.ground_source == "surface synthetic-survey");
    act(h, Action::Lidar);
    until(h, |r| !r.surfaces.busy());
    let r = h.state_mut().ready().unwrap();
    r.surfaces.show(&r.model);
}

/// The surfaces window after a DXF of the example survey (every point a
/// `POINT` on its code's layer, every 40th without a height) imported
/// with the heights of the survey's surface for those (O37 part 2).
fn dxf_imported(h: &mut Harness<'_, App>) {
    use crate::surfaces::Action;
    let csv = std::fs::read_to_string(root().join("examples/synthetic-line/synthetic-survey.csv"))
        .unwrap();
    let mut dxf = String::from("  0\nSECTION\n  2\nENTITIES\n");
    for (k, row) in csv.lines().skip(1).enumerate() {
        let v: Vec<&str> = row.split(',').collect();
        dxf.push_str(&format!(
            "  0\nPOINT\n  8\n{}\n 10\n{}\n 20\n{}\n",
            v[3], v[0], v[1]
        ));
        if k % 40 != 7 {
            dxf.push_str(&format!(" 30\n{}\n", v[2]));
        }
    }
    dxf.push_str("  0\nENDSEC\n  0\nEOF\n");
    let dir = crate::temp_dirs::removed_at_end(
        std::env::temp_dir().join(format!("ohl-dxf-shot-{}", std::process::id())),
    );
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("survey points.dxf");
    std::fs::write(&file, dxf).unwrap();
    {
        let r = h.state_mut().ready().unwrap();
        r.surfaces.show(&r.model);
        r.surfaces.import_name = "survey points (DXF)".into();
        r.surfaces.import_options = "heights_from=synthetic-survey".into();
    }
    let ctx = h.ctx.clone();
    let app = h.state_mut();
    let mut plugins = std::mem::take(&mut app.plugins);
    let r = app.ready().unwrap();
    let project = r.model.sources.file.clone();
    r.surfaces.act(
        Action::Import(file),
        &mut r.model,
        &mut plugins,
        "tester",
        &project,
        &ctx,
    );
    app.plugins = plugins;
    until(h, |r| !r.surfaces.busy());
    let r = h.state_mut().ready().unwrap();
    r.surfaces.show(&r.model);
}

/// The Contour lines window open, the layer shown and the lines made.
fn contours_shown(h: &mut Harness<'_, App>) {
    h.state_mut().show_tab(crate::app::Tab::Plan);
    {
        let r = h.state_mut().ready().unwrap();
        r.visible.insert(crate::scene::Layer::Contours);
        r.contours_window = Some(Default::default());
    }
    until(h, |r| r.contours.drawn.is_some() && !r.contours.making());
}

const SHOTS: &[Shot] = &[
    Shot {
        name: "terrain-surfaces",
        title: "Terrain surfaces (TIN)",
        project: lidar_project,
        open: surfaces_filled,
        around: &[],
    },
    Shot {
        name: "import-orthophotos",
        title: "Import orthophotos or maps",
        project: synthetic_project,
        open: |h| {
            let r = h.state_mut().ready().unwrap();
            let mut w = crate::backgrounds::ImageImport::new();
            w.files = vec![
                PathBuf::from("/data/orthophoto/tile-2600-1200.tif"),
                PathBuf::from("/data/orthophoto/tile-2601-1200.tif"),
                PathBuf::from("/data/orthophoto/tile-2601-1201.ecw"),
            ];
            w.layer = "Orthophoto 2024".into();
            r.backgrounds.images = Some(w);
        },
        around: &[],
    },
    Shot {
        name: "import-dxf",
        title: "Import DXF drawing",
        project: synthetic_project,
        open: |h| {
            let r = h.state_mut().ready().unwrap();
            r.backgrounds.drawing = Some(crate::backgrounds::DrawingImport {
                file: Some(PathBuf::from("/data/cadastre/cadastre.dxf")),
                name: "cadastre".into(),
                ..Default::default()
            });
        },
        around: &[],
    },
    Shot {
        name: "remove-backgrounds",
        title: "Remove backgrounds",
        project: super::backgrounds_lines::project_with_backgrounds,
        open: |h| {
            h.state_mut().ready().unwrap().backgrounds.remove = Some(None);
            h.run();
            h.query_all_by_label("Remove…").next().unwrap().click();
        },
        around: &[],
    },
    Shot {
        name: "backgrounds-menu",
        title: "Orthophotos and maps (plan view)",
        project: with_a_server,
        open: |h| {
            line_menu(h, "Terrain");
            h.get_by_label("Backgrounds ⏵").hover();
            h.run();
        },
        around: &["Terrain ⏵", "Backgrounds ⏵"],
    },
    Shot {
        name: "coordinate-system-define",
        title: "Coordinate system: define",
        project: synthetic_project,
        open: |h| {
            let r = h.state_mut().ready().unwrap();
            let mut d = crate::crs::Define::new(&r.model);
            d.picker.filter = "LV95".into();
            d.picker.spec = "EPSG:2056".into();
            d.datum_name = "LN02".into();
            d.datum_epsg = "5728".into();
            r.crs.define = Some(d);
        },
        around: &[],
    },
    Shot {
        name: "coordinate-system-calculator",
        title: "Coordinate system calculator",
        project: synthetic_project,
        open: |h| {
            let r = h.state_mut().ready().unwrap();
            let mut c = crate::crs::Calculator::new(&r.model);
            c.from = crate::crs::Picker::new("EPSG:2056");
            c.input =
                "# easting northing height\n2600000 1200000 500\n2601250.5 1199870.2 512.3".into();
            c.compute();
            r.crs.calculator = Some(c);
        },
        around: &[],
    },
    Shot {
        name: "reproject-project",
        title: "Reproject project",
        project: synthetic_project,
        open: |h| {
            let r = h.state_mut().ready().unwrap();
            // A project in a system defined (the example's is local):
            // the window as it is used.
            r.model.line.crs = "EPSG:2056".into();
            let mut rp = crate::crs::Reproject::new();
            rp.to = crate::crs::Picker::new("EPSG:32632");
            rp.to.filter = "UTM 32N".into();
            rp.path = "/projects/example EPSG 32632.ohl".into();
            r.crs.reproject = Some(rp);
        },
        around: &[],
    },
    Shot {
        name: "import-las",
        title: "Import LAS/LAZ",
        project: synthetic_project,
        open: |h| {
            let r = h.state_mut().ready().unwrap();
            let mut d = crate::survey_io::ImportDialog::new(&r.model);
            d.files = vec![
                PathBuf::from("/data/lidar/tile_2600_1200.laz"),
                PathBuf::from("/data/lidar/tile_2601_1200.laz"),
            ];
            d.crs = "EPSG:2056".into();
            r.survey_import = Some(d);
        },
        around: &[],
    },
    Shot {
        name: "export-las",
        title: "Export LAS/LAZ",
        project: lidar_project,
        open: |h| h.state_mut().ready().unwrap().survey_export = Some(Default::default()),
        around: &[],
    },
    Shot {
        name: "survey-data-display-options",
        title: "Survey data display options",
        project: lidar_project,
        open: |h| {
            let r = h.state_mut().ready().unwrap();
            let mut d = crate::app::SurveyDraft::of(&r.model);
            // Low vegetation hidden, not applied yet.
            d.hidden.insert(3);
            r.survey_window = Some(d);
        },
        around: &[],
    },
    Shot {
        name: "point-cloud-menu",
        title: "scan-2",
        project: super::clouds_named::two_clouds,
        open: |h| {
            line_menu(h, "Terrain");
            h.get_by_label("Survey data ⏵").hover();
            still(h);
            h.get_by_label("Point cloud ⏵").hover();
            still(h);
        },
        around: &["Terrain ⏵", "Survey data ⏵", "Point cloud ⏵"],
    },
    Shot {
        name: "point-cloud-not-chosen",
        // The whole window: the red words and their list in the status bar.
        title: "",
        project: super::clouds_named::two_clouds,
        open: |h| {
            h.get_by_label("no point cloud chosen").click();
            still(h);
        },
        around: &[],
    },
    Shot {
        name: "class-colours",
        title: "Class colours",
        project: lidar_project,
        open: |h| {
            h.state_mut()
                .ready()
                .unwrap()
                .class_window
                .get_or_insert_with(Default::default);
        },
        around: &[],
    },
    Shot {
        name: "survey-codes",
        title: "Class colours",
        project: survey_codes_project,
        open: |h| {
            let r = h.state_mut().ready().unwrap();
            r.class_window.get_or_insert_with(Default::default);
        },
        around: &[],
    },
    Shot {
        name: "survey-codes-profile",
        title: "",
        project: survey_codes_project,
        open: |_| {},
        around: &[],
    },
    Shot {
        name: "survey-points",
        title: "Survey points",
        project: |n| super::survey_points::surveyed_project(n, &[]),
        open: |h| {
            let r = h.state_mut().ready().unwrap();
            let mut w = crate::survey_points::SurveyPointsWindow {
                codes: "ROAD*".into(),
                ..Default::default()
            };
            w.take_area(vec![
                [1000.0, -170.0],
                [1200.0, -170.0],
                [1200.0, 0.0],
                [1000.0, 0.0],
            ]);
            let kept = &r.model.survey.as_ref().unwrap().kept.as_ref().unwrap().1;
            let road = kept.points.iter().position(|p| p.code == "ROAD").unwrap();
            w.edit = crate::survey_points::PointEdit::of(kept, road);
            r.survey_points = Some(w);
        },
        around: &[],
    },
    Shot {
        name: "surface-import-progress",
        title: "Terrain surfaces (TIN)",
        project: synthetic_project,
        open: |h| {
            import_under_way(h);
        },
        around: &[],
    },
    Shot {
        name: "survey-dxf-import",
        title: "Terrain surfaces (TIN)",
        project: |n| super::survey_points::surveyed_project(n, &[]),
        open: dxf_imported,
        around: &[],
    },
    Shot {
        name: "contour-lines",
        // The whole window: the plan with the lines and the window over it.
        title: "(the whole window)",
        project: |n| super::survey_points::surveyed_project(n, &[]),
        open: contours_shown,
        around: &[],
    },
    Shot {
        name: "profile-between-two-points",
        // The whole window: the cut drawn in the plan, the window over it.
        title: "(the whole window, profile)",
        project: |n| super::survey_points::surveyed_project(n, &[]),
        open: |h| {
            h.state_mut().show_tab(crate::app::Tab::Plan);
            let r = h.state_mut().ready().unwrap();
            let mut w = crate::profile_cut::ProfileWindow::default();
            w.take([[650.0, -150.0], [650.0, 600.0]]);
            r.profile_window = Some(w);
        },
        around: &[],
    },
    Shot {
        name: "lidar-point",
        title: "LiDAR point",
        project: lidar_project,
        open: edit_a_point,
        around: &[],
    },
    Shot {
        name: "lidar-points-withhold",
        title: "LiDAR points (40)",
        project: lidar_project,
        open: withhold_points,
        around: &[],
    },
    Shot {
        name: "lines-on-the-ground",
        title: "Show the lines",
        project: lidar_project,
        open: |h| {
            {
                let r = h.state_mut().ready().unwrap();
                r.model.ground_lines.on = true;
            }
            h.run_steps(20);
            h.get_by_label("View").click();
            still(h);
            h.get_by_label("Lines on the ground beside the line ⏵")
                .hover();
            still(h);
        },
        around: &["Lines on the ground beside the line ⏵"],
    },
];

/// The controls of `areas` (a window's or menus' nodes; the whole screen
/// or none: every control), area by area and top to bottom in each, as
/// `role: label` lines.
pub(super) fn controls(h: &Harness<'_, App>, areas: &[egui::Rect]) -> String {
    let same =
        |a: egui::Rect, b: egui::Rect| (a.min - b.min).length() + (a.max - b.max).length() < 2.0;
    let mut found: Vec<(usize, f32, f32, String)> = Vec::new();
    for role in CONTROLS {
        for n in h.query_all_by_role(role) {
            let r = n.rect();
            // In the area: one of its ancestors is the area's node (not
            // a control of the views drawn under a window).
            let mut up = n.parent();
            let mut k = None;
            while let Some(p) = up {
                if let Some(i) = rect_of(&p).and_then(|m| areas.iter().position(|a| same(*a, m))) {
                    k = Some(i);
                    break;
                }
                up = p.parent();
            }
            let Some(k) = k.or_else(|| (areas.is_empty() || areas == [screen()]).then_some(0))
            else {
                continue;
            };
            let a = n.accesskit_node();
            let label = a.label().unwrap_or_default();
            let value = a.value().map(|v| format!(" = {v}")).unwrap_or_default();
            found.push((k, r.top(), r.left(), format!("{role:?}: {label}{value}")));
        }
    }
    found.sort_by(|a, b| (a.0, a.1, a.2).partial_cmp(&(b.0, b.1, b.2)).unwrap());
    found.into_iter().map(|f| f.3 + "\n").collect()
}

/// `n`'s rect, if it has one (the tree's root has none).
fn rect_of(n: &egui_kittest::Node<'_>) -> Option<egui::Rect> {
    n.accesskit_node().bounding_box().map(|_| n.rect())
}

/// The screen rendered (points).
fn screen() -> egui::Rect {
    egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1400.0, 950.0))
}

/// The menu (popup) holding the control labelled `inside`: the largest of
/// its ancestors that holds it and is smaller than the screen.
fn menu_rect(h: &Harness<'_, App>, inside: &str) -> Option<egui::Rect> {
    let n = h.query_all_by_label(inside).next()?;
    let r = n.rect();
    let mut best: Option<egui::Rect> = None;
    let mut up = n.parent();
    while let Some(p) = up {
        let Some(m) = rect_of(&p) else {
            up = p.parent();
            continue;
        };
        if m.contains_rect(r) && m.width() < 900.0 && m.height() < 900.0 && m.area() > r.area() {
            best = Some(best.map_or(m, |b| if m.area() > b.area() { m } else { b }));
        }
        up = p.parent();
    }
    best
}

/// Runs `h` until nothing asks for another frame: a 3D view asks for one as
/// long as points of its cloud are still being read, which on a busy computer
/// takes more frames than [`Harness::run`] waits for.
fn still(h: &mut Harness<'_, App>) {
    let from = std::time::Instant::now();
    while let Err(e) = h.try_run() {
        assert!(from.elapsed().as_secs() < 60, "never still: {e}");
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
}

/// Every window of the batch as a PNG and its controls in
/// `OHL_RENDER_PNG` (made as `USER=tester`); a menu with the menus that
/// opened it, cut to them.
#[test]
fn ground_windows_rendered_for_review() {
    let Some(dir) =
        ohl_core::env::var_os("OHL_RENDER_PNG").filter(|_| ohl_render::headless_device().is_ok())
    else {
        return;
    };
    assert_eq!(crate::files::user(), "tester", "made with USER=tester");
    let dir = PathBuf::from(dir);
    let only = ohl_core::env::var_os("OHL_RENDER_ONLY").map(|s| s.to_string_lossy().into_owned());
    for shot in SHOTS {
        if only
            .as_deref()
            .is_some_and(|o| !o.split(',').any(|x| x == shot.name))
        {
            continue;
        }
        let name = format!("d5a-shots-{}", shot.name);
        let model = (shot.project)(&name);
        let mut harness = Harness::builder()
            .with_size(egui::vec2(1400.0, 950.0))
            .wgpu()
            .build_eframe(|cc| App::with_model(model, cc.wgpu_render_state.clone()));
        still(&mut harness);
        (shot.open)(&mut harness);
        harness.run_steps(8);
        // A window without the pointer's hover; a menu with the pointer
        // on the item that opened it (moved away, it closes).
        if shot.around.is_empty() {
            harness.event(egui::Event::PointerGone);
        }
        harness.run_steps(2);
        let image = harness.render().unwrap();
        let ppp = image.width() as f32 / 1400.0;
        let areas: Vec<egui::Rect> = if shot.around.is_empty() {
            // No title: the whole screen (every label holds the empty text).
            let window = Some(shot.title).filter(|t| !t.is_empty()).and_then(|t| {
                super::tool_shots::window_rect(&harness, t)
                    .filter(|r| r.area() > 20_000.0)
                    .or_else(|| menu_rect(&harness, t))
            });
            vec![window.unwrap_or_else(screen)]
        } else {
            shot.around
                .iter()
                .chain([&shot.title])
                .map(|l| {
                    menu_rect(&harness, l)
                        .unwrap_or_else(|| panic!("{}: no menu holding {l}", shot.name))
                })
                .collect()
        };
        let all = areas.iter().fold(areas[0], |u, a| u.union(*a));
        let image = if all == screen() {
            image
        } else {
            super::tool_shots::crop(&image, all, ppp)
        };
        let path = dir.join(format!("{}.png", shot.name));
        crate::write_png(&path, image.width(), image.height(), image.as_raw()).unwrap();
        std::fs::write(
            dir.join(format!("{}-controls.txt", shot.name)),
            controls(&harness, &areas),
        )
        .unwrap();
    }
}

/// A project with backgrounds, joined on a server that has photos and
/// heights (invented).
fn with_a_server(name: &str) -> crate::model::Model {
    let mut m = super::backgrounds_lines::project_with_backgrounds(name);
    let kinds = crate::country_photos_bench::kinds([-8e3, 8e3], 16e3);
    let photos = crate::country_photos_bench::in_turns();
    m.server_tiles = crate::country_photos_bench::played(&kinds, |_, _| 0.0, photos);
    m
}
