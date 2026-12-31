// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The ground of a project hosted, joined and no longer hosted
//! (2026-12-31: the copy worked on then was opened as a file never seen
//! before, so another ground, or none, took the place of the one chosen).

use std::path::{Path, PathBuf};

use super::joined_writes::serve;
use super::plugins_hosting::run_until;
use super::*;
use crate::model::ViewPrefs;
use crate::surfaces::{Action, SurfaceSettings};

/// Keeps the example's survey, raised by `up` m, in the project `file` as
/// the surface `name`.
fn keep(file: &Path, name: &str, up: f64) {
    let csv = root().join("examples/synthetic-line/synthetic-survey.csv");
    let points = crate::model::Survey::read(&csv).unwrap();
    let scheme = ohl_lidar::ClassScheme::asprs();
    let (_, t) = crate::model::Survey::build(points, &scheme).unwrap();
    let points: Vec<[f64; 3]> = (t.points().iter())
        .map(|p| [p[0], p[1], p[2] + up])
        .collect();
    let s = ohl_session::Session::open(file).unwrap();
    s.put_surface("tester", name, "typed", &points, t.triangles())
        .unwrap();
}

/// The project `file` in a window as this user left it: the surface
/// `ground` their ground, "raised" shown when it is there; the survey file
/// `terrain` given.
fn window(
    file: &Path,
    ground: Option<&str>,
    shown: Option<&str>,
    terrain: Option<PathBuf>,
) -> Harness<'static, App> {
    let surfaces = SurfaceSettings {
        active: ground.map(str::to_owned),
        shown: (shown.iter())
            .map(|n| ((*n).to_owned(), [1, 2, 3]))
            .collect(),
        lidar: false,
    };
    let view = ViewPrefs {
        surfaces,
        ..ViewPrefs::default()
    };
    opened(file, Some(view), terrain)
}

/// The project `file` in a window with the settings `view` kept of it on
/// this computer (none: never opened there).
fn opened(file: &Path, view: Option<ViewPrefs>, terrain: Option<PathBuf>) -> Harness<'static, App> {
    let ex = root().join("examples/synthetic-line");
    let model = model::load(
        Sources {
            file: file.to_path_buf(),
            library: Some(root().join("libraries/cables")),
            weather: Some(ex.join("weather-cases.ohlwc")),
            terrain,
            point_budget: 100_000,
            corridor: 60.0,
            user: Some("tester".into()),
            view,
            ..Sources::default()
        },
        &|_| {},
    )
    .unwrap();
    let mut h = Harness::builder()
        .with_size(egui::vec2(1500.0, 950.0))
        .build_eframe(|_| App::with_model(model, None));
    let app = h.state_mut();
    app.joined_dir = file.parent().unwrap().join("joined");
    app.template = Sources {
        user: Some("tester".into()),
        point_budget: 100_000,
        corridor: 60.0,
        ..Sources::default()
    };
    h.step();
    h
}

/// `user` joined to `server`, in a window of their own.
fn joined(server: &ohl_server::server::Server, name: &str, user: &str) -> Harness<'static, App> {
    let dir = crate::temp_dirs::removed_at_end(
        std::env::temp_dir().join(format!("ohl-app-{name}-{user}-{}", std::process::id())),
    );
    let invitation = server.invitation_for(user).to_string();
    let window = super::connect::window(&invitation, user);
    let mut h = Harness::builder()
        .with_size(egui::vec2(1500.0, 950.0))
        .build_eframe(|cc| {
            let template = Sources {
                point_budget: 100_000,
                corridor: 60.0,
                ..Sources::default()
            };
            let mut app = App::empty(template, cc.wgpu_render_state.clone());
            app.joined_dir = dir;
            app.connect_window = Some(window);
            app
        });
    super::connect::press(&mut h);
    run_until(&mut h, |a| {
        a.ready().is_some_and(|r| r.model.remote.is_some()) && settled(a)
    });
    h
}

/// Its cases are there and nothing about its ground is waited for.
fn settled(a: &mut App) -> bool {
    a.ready()
        .is_some_and(|r| !r.model.cases.is_empty() && r.model.checks_wait().is_none())
}

/// File › Host this project…, Start hosting.
fn host(h: &mut Harness<'_, App>) {
    h.state_mut().file_action = Some(crate::files::FileAction::Host);
    h.step();
    let w = h.state_mut().host_window.as_mut().unwrap();
    w.port = 0;
    w.bind = std::net::IpAddr::from([127, 0, 0, 1]);
    h.step();
    h.get_by_label("Start hosting").click();
    run_until(h, |a| {
        if let Some(e) = a.host_window.as_ref().and_then(|w| w.error.clone()) {
            panic!("hosting: {e}");
        }
        a.hosting.is_some() && a.ready().is_some_and(|r| r.model.remote.is_some()) && settled(a)
    });
}

/// File › Stop hosting, answered.
fn stop(h: &mut Harness<'_, App>, file: &Path) {
    h.state_mut().file_action = Some(crate::files::FileAction::Leave);
    h.run_steps(3);
    h.get_by_role_and_label(egui::accesskit::Role::Button, "Stop hosting")
        .click();
    run_until(h, |a| {
        a.hosting.is_none() && a.ready().is_some_and(|r| r.model.sources.file == file) && settled(a)
    });
}

fn act(h: &mut Harness<'_, App>, a: Action) {
    let ctx = h.ctx.clone();
    let app = h.state_mut();
    let mut plugins = std::mem::take(&mut app.plugins);
    let r = app.ready().unwrap();
    let project = r.model.sources.file.clone();
    r.surfaces
        .act(a, &mut r.model, &mut plugins, "tester", &project, &ctx);
    app.plugins = plugins;
    run_until(h, settled);
}

/// Where the ground comes from, its height under T2 and the checks' there.
fn ground(h: &mut Harness<'_, App>) -> (String, Option<i64>, Option<i64>) {
    let m = &h.state_mut().ready().unwrap().model;
    let p = m.line.structure("T2").unwrap().position;
    let mm = |z: Option<f64>| z.map(|z| (z * 1000.0).round() as i64);
    let of = |g: Option<std::sync::Arc<ohl_terrain::Terrain>>| mm(g?.height(p[0], p[1]));
    (
        m.ground_source.clone(),
        of(m.ground.clone()),
        of(m.ground_for_checks()),
    )
}

/// What Checks › Wire clearances says of its ground, checked by a rule to
/// the ground, with the notes before Run.
fn checked(h: &mut Harness<'_, App>) -> Vec<String> {
    let ctx = h.ctx.clone();
    let r = h.state_mut().ready().unwrap();
    r.clearances.rules = Some(Ok(ohl_clearance::RuleSet::ground(100.0).rules));
    r.clearances.report = None;
    crate::app::start_clearance_check(&ctx, r);
    run_until(h, |a| {
        let c = &a.ready().unwrap().clearances;
        c.report.is_some() && !c.running()
    });
    let r = h.state_mut().ready().unwrap();
    let rep = r.clearances.report.clone().unwrap().unwrap();
    let mut out = r.clearances.ground_notes.clone();
    out.extend(rep.notes);
    out.extend(rep.not_all_checked);
    out
}

fn has(notes: &[String], words: &str) -> bool {
    notes.iter().any(|n| n.contains(words))
}

/// The terrain surface that is the ground stays it when hosting starts and
/// when it stops, with the others shown; another chosen while hosting stays
/// chosen after.
#[test]
fn hosting_keeps_the_surface_that_is_the_ground() {
    let file = crate::lidar_tests::project_with_cloud_along("hosting-surface");
    keep(&file, "survey", 0.0);
    keep(&file, "raised", 3.0);
    let mut h = window(&file, Some("survey"), Some("raised"), None);
    let before = ground(&mut h);
    assert_eq!(before.0, "surface survey");
    host(&mut h);
    assert_eq!(ground(&mut h), before);
    let shown = |h: &mut Harness<'_, App>| {
        let m = &h.state_mut().ready().unwrap().model;
        (m.other_surfaces.iter())
            .map(|o| o.name.clone())
            .collect::<Vec<_>>()
    };
    assert_eq!(shown(&mut h), ["raised"]);
    let notes = checked(&mut h);
    assert!(has(&notes, "terrain surface \"survey\""), "{notes:?}");
    act(&mut h, Action::Activate("raised".into()));
    let raised = ground(&mut h);
    assert_eq!(raised.1, before.1.map(|z| z + 3000));
    stop(&mut h, &file);
    assert_eq!(ground(&mut h), raised);
}

/// A ground from a survey file (not in the project) stays too, and the Host
/// window says that who joins has not got it.
#[test]
fn hosting_keeps_the_ground_of_a_survey_file() {
    let file = crate::lidar_tests::project_with_cloud_along("hosting-survey-file");
    let csv = root().join("examples/synthetic-line/synthetic-survey.csv");
    let mut h = window(&file, None, None, Some(csv));
    let before = ground(&mut h);
    assert!(before.0.starts_with("survey file"), "{before:?}");
    host(&mut h);
    assert_eq!(ground(&mut h), before);
    let notes = checked(&mut h);
    assert!(has(&notes, "synthetic-survey.csv"), "{notes:?}");
    stop(&mut h, &file);
    assert_eq!(ground(&mut h), before);
}

/// Who joins gets the project's ground: the surface of the checks, else the
/// only one it keeps.
#[test]
fn who_joins_gets_the_ground_of_the_project() {
    let file = crate::lidar_tests::project_with_cloud_along("joined-ground");
    keep(&file, "survey", 0.0);
    let server = serve(&file);
    let mut b = joined(&server, "joined-ground", "ben");
    run_until(&mut b, settled);
    assert_eq!(ground(&mut b).0, "surface survey");
    let notes = checked(&mut b);
    assert!(has(&notes, "terrain surface \"survey\""), "{notes:?}");
    drop((b, server));
    // Two of them: the checks'.
    keep(&file, "raised", 3.0);
    ohl_session::Session::open(&file)
        .unwrap()
        .set_setting(crate::surfaces::CHECK_SETTING, Some("raised"))
        .unwrap();
    let server = serve(&file);
    let mut b = joined(&server, "joined-ground-checks", "ben");
    run_until(&mut b, settled);
    let of = ground(&mut b);
    assert_eq!((of.0.as_str(), of.1), ("surface raised", of.2));
}

/// Several surfaces and none for the checks: nobody can tell which one is
/// the ground. Said in the view and with every result, also where the ground
/// made from the LiDAR points stands in; no longer once one is chosen.
#[test]
fn who_joins_is_told_that_no_ground_is_chosen() {
    let model = synthetic_project("joined-no-ground");
    let bare = model.sources.file.clone();
    drop(model);
    let cloud = crate::lidar_tests::project_with_cloud_along("joined-lidar-ground");
    for (file, lidar) in [(bare, false), (cloud, true)] {
        keep(&file, "survey", 0.0);
        keep(&file, "raised", 3.0);
        let server = serve(&file);
        let mut b = joined(&server, "joined-no-ground", "ben");
        run_until(&mut b, settled);
        assert_eq!(ground(&mut b).0, "");
        let m = &b.state_mut().ready().unwrap().model;
        assert_eq!(m.ground.is_some(), lidar);
        let notes = checked(&mut b);
        assert_eq!(has(&notes, "no ground given"), !lidar, "{notes:?}");
        assert!(has(&notes, "no ground is chosen"), "{notes:?}");
        let m = &b.state_mut().ready().unwrap().model;
        assert!(crate::reports::ground_words(m).contains("no ground is chosen"));
        b.run_steps(3);
        b.get_by_label("no ground chosen");
        act(&mut b, Action::Activate("survey".into()));
        b.run_steps(3);
        assert!(b.query_by_label("no ground chosen").is_none());
        let notes = checked(&mut b);
        assert!(!has(&notes, "no ground is chosen"), "{notes:?}");
        assert!(has(&notes, "terrain surface \"survey\""), "{notes:?}");
    }
}

/// A project opened for the first time on a computer has the project's
/// ground, as a copy joined has; where settings are kept, nothing is chosen
/// behind the user's back.
#[test]
fn a_project_never_opened_here_has_its_own_ground() {
    let file = crate::lidar_tests::project_with_cloud_along("first-opened");
    keep(&file, "survey", 0.0);
    let told = |h: &mut Harness<'_, App>| {
        crate::check_ground::not_chosen(&h.state_mut().ready().unwrap().model)
    };
    let mut h = opened(&file, None, None);
    assert_eq!(ground(&mut h).0, "surface survey");
    assert_eq!(told(&mut h), None);
    // Settings kept without a choice: the LiDAR points', said.
    let mut h = opened(&file, Some(ViewPrefs::default()), None);
    assert_eq!(ground(&mut h).0, "");
    assert!(told(&mut h).unwrap().contains("made from the LiDAR points"));
    // Two of them: none, until one is the checks'.
    keep(&file, "raised", 3.0);
    let mut h = opened(&file, None, None);
    assert_eq!(ground(&mut h).0, "");
    assert!(told(&mut h).unwrap().contains("2 terrain surfaces"));
    act(&mut h, Action::Check(Some("raised".into())));
    let mut h = opened(&file, None, None);
    let of = ground(&mut h);
    assert_eq!((of.0.as_str(), of.1), ("surface raised", of.2));
    // A survey file given is the ground.
    let csv = root().join("examples/synthetic-line/synthetic-survey.csv");
    let mut h = opened(&file, None, Some(csv));
    assert!(ground(&mut h).0.starts_with("survey file"));
}

/// The ground made from the LiDAR points can be chosen, in the table of the
/// surfaces: no result says then that none is chosen, each names it. It is
/// kept with the settings, when hosting too, and until a surface is chosen.
#[test]
fn the_ground_of_the_lidar_points_can_be_chosen() {
    let file = crate::lidar_tests::project_with_cloud_along("lidar-chosen");
    keep(&file, "survey", 0.0);
    let mut h = window(&file, Some("survey"), None, None);
    let r = h.state_mut().ready().unwrap();
    r.surfaces.show(&r.model);
    h.run_steps(3);
    h.get_by_label("made from the LiDAR points: the ground")
        .click();
    h.run_steps(2);
    run_until(&mut h, |a| {
        settled(a) && a.ready().unwrap().model.ground.is_some()
    });
    let of_points = ground(&mut h);
    assert_eq!(of_points.0, "");
    let view = {
        let m = &h.state_mut().ready().unwrap().model;
        assert!(m.ground_from_lidar);
        assert_eq!(crate::check_ground::not_chosen(m), None);
        let (words, to_do) = crate::surfaces::for_who_joins(m).unwrap();
        assert!(words.contains("the only surface"), "{words}");
        assert!(!to_do);
        m.view_prefs()
    };
    let notes = checked(&mut h);
    assert!(has(&notes, "Ground: LiDAR ground"), "{notes:?}");
    assert!(!has(&notes, "no ground is chosen"), "{notes:?}");
    h.run_steps(3);
    assert!(h.query_by_label("no ground chosen").is_none());
    // Kept with the settings, and while hosting.
    let mut h = opened(&file, Some(view), None);
    assert_eq!(ground(&mut h), of_points);
    host(&mut h);
    assert_eq!(ground(&mut h), of_points);
    let m = &h.state_mut().ready().unwrap().model;
    assert_eq!(crate::check_ground::not_chosen(m), None);
    stop(&mut h, &file);
    assert_eq!(ground(&mut h), of_points);
    // Kept as a surface on purpose: that one is the ground then.
    act(&mut h, Action::KeepGround);
    run_until(&mut h, |a| {
        a.ready().unwrap().model.ground_source == "surface ground"
    });
    let m = &h.state_mut().ready().unwrap().model;
    assert!(!m.surface_settings.lidar);
}

/// A surface chosen after a survey file was given stays the ground when
/// hosting starts and stops.
#[test]
fn a_surface_chosen_after_a_survey_file_stays() {
    let file = crate::lidar_tests::project_with_cloud_along("survey-then-surface");
    keep(&file, "raised", 3.0);
    let csv = root().join("examples/synthetic-line/synthetic-survey.csv");
    let mut h = window(&file, None, None, Some(csv));
    let survey = ground(&mut h);
    act(&mut h, Action::Activate("raised".into()));
    let raised = ground(&mut h);
    assert_eq!(raised.1, survey.1.map(|z| z + 3000));
    host(&mut h);
    assert_eq!(ground(&mut h), raised);
    stop(&mut h, &file);
    assert_eq!(ground(&mut h), raised);
}

/// Who joins again on the branch they worked on last: what they change goes
/// to that branch, from the first change on (2026-12-31: the first one went
/// to the main line, and was not seen).
#[test]
fn who_joins_again_edits_the_branch_shown() {
    let model = synthetic_project("joined-branch");
    let file = model.sources.file.clone();
    drop(model);
    let mut s = ohl_session::Session::open(&file).unwrap();
    s.create_line("tester", "phase 1", "main").unwrap();
    s.set_user("tester", "ben", ohl_session::Role::Designer)
        .unwrap();
    drop(s);
    let server = serve(&file);
    let mut b = joined(&server, "joined-branch", "ben");
    let r = b.state_mut().ready().unwrap();
    r.model.switch_line("phase 1").unwrap();
    run_until(&mut b, settled);
    // (The strings stored in the library now, as opening does: what is sent
    // first after joining again is the change below.)
    let r = b.state_mut().ready().unwrap();
    r.catalogue_strings();
    b.state_mut().file_action = Some(crate::files::FileAction::Leave);
    run_until(&mut b, |a| a.ready().is_none());
    let invitation = server.invitation_for("ben").to_string();
    b.state_mut().connect_window = Some(super::connect::window(&invitation, "ben"));
    super::connect::press(&mut b);
    run_until(&mut b, |a| {
        a.ready().is_some_and(|r| r.model.remote.is_some()) && settled(a)
    });
    let r = b.state_mut().ready().unwrap();
    assert_eq!(r.model.project_line(), "phase 1");
    let (was, to) = moved(&mut b, "T2", 3.0);
    let r = b.state_mut().ready().unwrap();
    assert_eq!(r.model.line.structure("T2").unwrap().position, to);
    let kept = ohl_session::Session::open_read_only(&file).unwrap();
    let at = |line: &str| {
        let l = kept.line_named(line).unwrap();
        l.structure("T2").unwrap().position
    };
    assert_eq!((at("main"), at("phase 1")), (was, to));
}

/// Structure `id` moved by `by` m to the side: from where, to where.
fn moved(h: &mut Harness<'_, App>, id: &str, by: f64) -> ([f64; 3], [f64; 3]) {
    let r = h.state_mut().ready().unwrap();
    let was = r.model.line.structure(id).unwrap().position;
    let position = [was[0], was[1] + by, was[2]];
    let id = id.to_owned();
    assert!(
        r.perform(crate::edit::Action::Move { id, position }),
        "{:?}",
        r.status
    );
    (was, position)
}

/// The branch worked on stays it when hosting starts, and what is changed
/// then is changed on it: not on the main line, which nobody looks at.
#[test]
fn hosting_stays_on_the_branch_worked_on() {
    let model = synthetic_project("hosting-branch");
    let file = model.sources.file.clone();
    drop(model);
    ohl_session::Session::open(&file)
        .unwrap()
        .create_line("tester", "phase 1", "main")
        .unwrap();
    let mut h = window(&file, None, None, None);
    let r = h.state_mut().ready().unwrap();
    r.model.switch_line("phase 1").unwrap();
    run_until(&mut h, settled);
    // (Stored now: what is sent first while hosting is the change below.)
    let r = h.state_mut().ready().unwrap();
    r.catalogue_strings();
    host(&mut h);
    let r = h.state_mut().ready().unwrap();
    assert_eq!(r.model.project_line(), "phase 1");
    let (was, to) = moved(&mut h, "T2", 3.0);
    stop(&mut h, &file);
    let r = h.state_mut().ready().unwrap();
    assert_eq!(r.model.project_line(), "phase 1");
    assert_eq!(r.model.line.structure("T2").unwrap().position, to);
    let main = r.model.session().unwrap().line_named("main").unwrap();
    assert_eq!(main.structure("T2").unwrap().position, was);
}

/// What the Host window says of the ground of those who join: nothing where
/// they get the one shown here.
#[test]
fn the_host_window_says_what_ground_others_get() {
    let file = crate::lidar_tests::project_with_cloud_along("host-window-ground");
    let said = |h: &mut Harness<'_, App>| {
        crate::surfaces::for_who_joins(&h.state_mut().ready().unwrap().model).map(|w| w.0)
    };
    let csv = root().join("examples/synthetic-line/synthetic-survey.csv");
    let mut h = window(&file, None, None, Some(csv));
    let words = said(&mut h).unwrap();
    assert!(words.contains("is not in the project"), "{words}");
    h.state_mut().file_action = Some(crate::files::FileAction::Host);
    h.run_steps(3);
    h.get_by_label_contains("is not in the project");
    keep(&file, "survey", 0.0);
    assert_eq!(said(&mut window(&file, Some("survey"), None, None)), None);
    keep(&file, "raised", 3.0);
    let mut h = window(&file, Some("survey"), None, None);
    let words = said(&mut h).unwrap();
    assert!(words.contains("is asked to choose"), "{words}");
    act(&mut h, Action::Check(Some("survey".into())));
    assert_eq!(said(&mut h), None);
    act(&mut h, Action::Check(Some("raised".into())));
    let words = said(&mut h).unwrap();
    assert!(
        words.contains("Who joins sees the ground \"raised\""),
        "{words}"
    );
}

/// The note is one of its own kind, with its short line.
#[test]
fn the_note_has_its_short_line() {
    let model = synthetic_project("ground-note");
    assert_eq!(crate::check_ground::not_chosen(&model), None);
    keep(&model.sources.file, "survey", 0.0);
    let note = crate::check_ground::not_chosen(&model).unwrap();
    assert!(ohl_document::is_warning(&note));
    assert_eq!(
        ohl_document::notes::short(&note),
        "No ground is chosen, though the project keeps terrain surfaces"
    );
    let drawn = crate::check_ground::missing_drawn(&model, false).unwrap();
    assert!(note.starts_with(&drawn), "{drawn}");
}

/// The engineering impact names the ground its clearances were measured to,
/// and says in red where nobody chose it.
#[test]
fn the_engineering_impact_names_its_ground() {
    let file = crate::lidar_tests::project_with_cloud_along("impact-ground");
    keep(&file, "survey", 0.0);
    keep(&file, "raised", 3.0);
    ohl_session::Session::open(&file)
        .unwrap()
        .commit("tester", "start")
        .unwrap();
    const RED: &str = "No ground is chosen, though the project keeps terrain surfaces";
    for ground in [Some("survey"), None] {
        let mut h = window(&file, ground, None, None);
        run_until(&mut h, settled);
        moved(&mut h, "T2", 3.0);
        let r = h.state_mut().ready().unwrap();
        r.versions.show_page(crate::versions::Page::Changes);
        h.run_steps(5);
        h.get_by_label("Compare").click();
        h.run_steps(5);
        h.get_by_label("Engineering impact").click();
        h.run_steps(5);
        match ground {
            Some(_) => h.get_by_label("Ground: terrain surface \"survey\""),
            None => h.get_by_label_contains("Ground: LiDAR ground"),
        };
        let red = h.query_all_by_label_contains(RED).count();
        assert_eq!(red > 0, ground.is_none(), "{red}");
    }
}

/// Properties show a structure's base and the ground under it: two values
/// where it stands off the ground.
#[test]
fn properties_tell_the_base_from_the_ground() {
    let file = crate::lidar_tests::project_with_cloud_along("base-and-ground");
    keep(&file, "survey", 0.0);
    let mut h = window(&file, Some("survey"), None, None);
    let on = f64::from(i32::try_from(ground(&mut h).1.unwrap()).unwrap()) / 1000.0;
    let mut show = |up: f64| {
        let r = h.state_mut().ready().unwrap();
        let mut position = r.model.line.structure("T2").unwrap().position;
        position[2] = on + up;
        let id = "T2".to_owned();
        assert!(r.perform(crate::edit::Action::Move { id, position }));
        r.selection = Selection::Structure("T2".into());
        h.state_mut().show_tab(crate::app::Tab::Properties);
        h.run_steps(5);
        h.get_by_label(&format!("{:.3} m", on + up));
        h.query_all_by_label_contains("m (base ")
            .map(|n| format!("{n:?}"))
            .collect::<Vec<_>>()
    };
    let raised = show(10.0);
    assert!(
        raised[0].contains(&format!("{on:.3} m (base 10.000 m above)")),
        "{raised:?}"
    );
    let sunk = show(-0.5);
    assert!(sunk[0].contains("(base 0.500 m below)"), "{sunk:?}");
}
