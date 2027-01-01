// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Points imported into the project open: nothing is computed, drawn or
//! edited from the start of the import until they are read (2026-12-28).
//! Every point is invented.

use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::{Duration, Instant};

use egui_kittest::{Harness, kittest::Queryable};

use crate::app::{App, Ready};
use crate::lidar_tests::{harness, load, project_with_cloud};
use crate::revision::Uses;

fn until(h: &mut Harness<'_, App>, what: &str, done: &mut dyn FnMut(&mut Ready) -> bool) {
    let t = Instant::now();
    while !done(h.state_mut().ready().unwrap()) {
        let r = h.state_mut().ready().unwrap();
        let said = (r.model.checks_wait(), &r.status);
        assert!(t.elapsed() < Duration::from_secs(60), "{what}: {said:?}");
        h.step();
        std::thread::sleep(Duration::from_millis(2));
    }
}

fn settled(r: &mut Ready) -> bool {
    r.model.checks_wait().is_none()
        && !r.lidar_ground.running()
        && !r.lidar_ground_again
        && !r.cloud_reload.running()
}

/// Two files of ground points beside those there, 1 m higher.
fn files(file: &Path, at: [f64; 3]) -> Vec<PathBuf> {
    (0..2)
        .map(|k| {
            let points: Vec<_> = (0..100)
                .map(|i| ohl_lidar::LidarPoint {
                    x: (at[0] + 20.0 + 15.0 * f64::from(k) + f64::from(i / 10)).round(),
                    y: (at[1] + f64::from(i % 10)).round(),
                    z: (at[2] + 3.0).round(),
                    class: 2,
                    intensity: 0,
                    return_number: 1,
                    number_of_returns: 1,
                })
                .collect();
            let path = file.with_file_name(format!("more-{k}.las"));
            let budget = ohl_core::budget::Budget::new();
            ohl_lidar::classify::write_las(&path, &points, &budget).unwrap();
            path
        })
        .collect()
}

/// Imports `files` into the cloud of `project`, as the import window and
/// `ohl` do; held after the first until `go` says to go on.
fn import(
    project: &Path,
    files: &[PathBuf],
    half: &Sender<()>,
    go: &Receiver<()>,
    report: &dyn Fn(String, f32),
) -> Result<String, String> {
    let add = ohl_pointcloud::overlap::Overlap::AddAll;
    crate::survey_io::import_converting(project, files, "c", "", 64.0, None, add, &|said, part| {
        let first = said.starts_with("1/2");
        report(said, part);
        if first {
            half.send(()).unwrap();
            let _ = go.recv();
        }
    })
}

/// While points are imported: no check, no drawing, no edit, no undo; what
/// was computed before (at `was`) is out of date.
fn nothing_runs(h: &mut Harness<'_, App>, was: crate::revision::Revision, wrong: &mut Vec<String>) {
    let ctx = h.ctx.clone();
    let r = h.state_mut().ready().unwrap();
    let mut not = |ok: bool, what: &str| {
        if !ok {
            wrong.push(what.to_owned());
        }
    };
    not(r.model.checks_wait().is_some(), "a check may run");
    not(r.model.ground_waits().is_some(), "a drawing may be made");
    not(r.model.can_edit().is_err(), "the project may be edited");
    r.clearances.rules = Some(Ok(ohl_clearance::RuleSet::ground(100.0).rules));
    crate::app::start_clearance_check(&ctx, r);
    not(!r.clearances.running(), "a check runs");
    let changed = was.changed(&r.model.revision(), Uses::LINE_POINTS);
    not(
        changed.as_deref() == Some("the LiDAR points"),
        "a result of before is current",
    );
}

/// An edit of a structure, to be undone.
fn moved(r: &mut Ready) {
    let id = r.model.line.structures[1].id.clone();
    let mut position = r.model.line.structures[1].position;
    position[2] += 0.5;
    let command = ohl_session::Command::MoveStructure { id, position };
    r.model.apply("moved", command).unwrap();
}

#[test]
fn nothing_runs_from_the_start_of_an_import_until_its_points_are_read() {
    let (file, at) = project_with_cloud("import-waits", 30);
    let more = files(&file, at);
    let mut h = harness(load(&file), false);
    let ctx = h.ctx.clone();
    until(&mut h, "the ground", &mut settled);
    let (half, there) = channel();
    let (go, held) = channel();
    let project = file.clone();
    let mut wrong = Vec::new();
    let (was, points, ground, logged) = {
        let r = h.state_mut().ready().unwrap();
        moved(r);
        let told = "2026-12-01".to_owned();
        r.model.scan_times.insert("S1".into(), told);
        r.survey_job = Some(crate::survey_io::Job::start(
            "Importing".into(),
            true,
            &ctx,
            move |report| import(&project, &more, &half, &held, report),
        ));
        let logged = r.model.session().unwrap().last_seq().unwrap();
        let ground = r.model.ground.clone().unwrap();
        (r.model.revision(), r.model.points.len(), ground, logged)
    };
    h.step();
    nothing_runs(&mut h, was, &mut wrong);
    // Half of it is in the file.
    there.recv_timeout(Duration::from_secs(60)).unwrap();
    h.run_steps(5);
    nothing_runs(&mut h, was, &mut wrong);
    let r = h.state_mut().ready().unwrap();
    r.perform(crate::edit::Action::Undo);
    if r.model.session().unwrap().last_seq().unwrap() != logged {
        wrong.push("an undo is made".into());
    }
    if !r.model.scan_times["S1"].starts_with("out of date") {
        wrong.push("the time of scan is current".into());
    }
    // It ends: read without Close clicked, and never a check on what was
    // there before.
    go.send(()).unwrap();
    let t = Instant::now();
    loop {
        h.step();
        let r = h.state_mut().ready().unwrap();
        let here = r.model.points.len() == points + 200;
        let of_before = std::sync::Arc::ptr_eq(r.model.ground.as_ref().unwrap(), &ground);
        if settled(r) {
            if !here || of_before {
                wrong.push(format!(
                    "checks run after the import: its points here: {here}, on the ground of \
                     before: {of_before}"
                ));
            }
            break;
        }
        assert!(t.elapsed() < Duration::from_secs(120));
        std::thread::sleep(Duration::from_millis(2));
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
    let r = h.state_mut().ready().unwrap();
    assert!(r.survey_job.is_some(), "its report is still shown");
    assert!(r.model.can_edit().is_ok());
    assert!(r.perform(crate::edit::Action::Undo), "{:?}", r.status);
    // As the project opened anew.
    let anew = load(&file);
    let ground = r.model.ground.as_ref().unwrap();
    assert_eq!(ground.points(), anew.ground.unwrap().points());
}

/// An import by another program (a second window, `ohl`) into the project
/// open here.
#[test]
fn an_import_by_another_program_is_seen_and_its_points_read() {
    let (file, at) = project_with_cloud("import-other", 30);
    let more = files(&file, at);
    let mut h = harness(load(&file), false);
    until(&mut h, "the ground", &mut settled);
    let (half, there) = channel();
    let (go, held) = channel();
    let (was, points) = {
        let r = h.state_mut().ready().unwrap();
        (r.model.revision(), r.model.points.len())
    };
    let project = file.clone();
    let other = std::thread::spawn(move || import(&project, &more, &half, &held, &|_, _| {}));
    there.recv_timeout(Duration::from_secs(60)).unwrap();
    let t = Instant::now();
    while t.elapsed() < Duration::from_secs(20) {
        h.step();
        if h.state_mut().ready().unwrap().model.checks_wait().is_some() {
            break;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    let mut wrong = Vec::new();
    nothing_runs(&mut h, was, &mut wrong);
    assert!(wrong.is_empty(), "{wrong:#?}");
    let why = h.state_mut().ready().unwrap().model.checks_wait().unwrap();
    assert!(why.contains("more-1.las of an import not in yet"), "{why}");
    // A project opened meanwhile: the same.
    let meanwhile = load(&file);
    assert_eq!(meanwhile.checks_wait(), Some(why));
    assert!(meanwhile.can_edit().is_err());
    drop(meanwhile);
    go.send(()).unwrap();
    other.join().unwrap().unwrap();
    until(&mut h, "its points", &mut |r| {
        settled(r) && r.model.points.len() == points + 200
    });
    assert!(h.state_mut().ready().unwrap().model.can_edit().is_ok());
}

/// An import whose program was closed stays known: no check runs. Its files
/// may be imported again, at once; edits go on once it must have ended.
#[test]
fn an_import_cut_off_stops_the_checks_until_its_files_are_in() {
    let (file, at) = project_with_cloud("import-cut-off", 30);
    let more = files(&file, at);
    let (half, _there) = channel();
    let (project, tiles) = (file.clone(), more.clone());
    let cut = std::thread::spawn(move || {
        let (go, held) = channel();
        go.send(()).unwrap();
        import(&project, &tiles, &half, &held, &|said, _| {
            assert!(!said.starts_with("1/2"), "closed")
        })
    });
    cut.join().unwrap_err();
    let m = load(&file);
    let why = m.checks_wait().expect("waits");
    assert_eq!(m.can_edit(), Err(why.clone()));
    let dialog = crate::survey_io::ImportDialog::new(&m);
    assert_eq!(dialog.error, None);
    drop(m);
    rusqlite::Connection::open(&file)
        .unwrap()
        .execute_batch("UPDATE pointcloud_importing SET began = datetime('now', '-4 hours')")
        .unwrap();
    let m = load(&file);
    assert_eq!(m.checks_wait(), Some(why));
    assert!(m.can_edit().is_ok());
    drop(m);
    let skip = ohl_pointcloud::overlap::Overlap::SkipDuplicates;
    let again = crate::survey_io::import_converting;
    again(&file, &more, "c", "", 64.0, None, skip, &|_, _| {}).unwrap();
    assert_eq!(load(&file).checks_wait(), None);
}

/// Runs the wire clearances with a rule to the points and one to the ground;
/// the words of its verdict and what it did not check.
fn checked(h: &mut Harness<'_, App>) -> Vec<String> {
    let ctx = h.ctx.clone();
    let r = h.state_mut().ready().unwrap();
    let mut rules = ohl_clearance::RuleSet::ground(5.0).rules;
    let points =
        "[[rule]]\nname = \"Trees\"\ntarget = \"points\"\nclasses = [5]\nradial = \"5 m\"\n";
    rules.extend(ohl_clearance::RuleSet::parse(points).unwrap().rules);
    r.clearances.rules = Some(Ok(rules));
    crate::app::start_clearance_check(&ctx, r);
    assert!(r.clearances.running(), "{:?}", r.model.checks_wait());
    until(h, "the check", &mut |r| !r.clearances.running());
    let r = h.state_mut().ready().unwrap();
    let report = r.clearances.report.as_ref().unwrap().as_ref().unwrap();
    report.not_all_checked.clone()
}

/// Files of an import cut off that are lost: gone on without only by the
/// button in the status bar and its question, which names them; from then on
/// every result on the points says so, until they are imported.
#[test]
fn lost_files_are_gone_on_without_by_name() {
    let (file, at) = project_with_cloud("lost-files", 30);
    let more = files(&file, at);
    let write = |sql: &str| {
        let conn = rusqlite::Connection::open(&file).unwrap();
        conn.busy_timeout(Duration::from_secs(20)).unwrap();
        conn.execute_batch(sql).unwrap();
    };
    let gone = more[1].display();
    write(&format!(
        "INSERT INTO pointcloud_importing (cloud, path) SELECT id, '{gone}' FROM pointcloud"
    ));
    let mut h = harness(load(&file), crate::tests::gpu());
    h.run_steps(3);
    // Its import may still run: the button is grey.
    let ask = "Go on without them…";
    h.get_by_label(ask).click();
    h.run_steps(3);
    assert!(h.state_mut().ready().unwrap().cloud_watch.lost.is_none());
    write("UPDATE pointcloud_importing SET began = datetime('now', '-4 hours')");
    until(&mut h, "it has ended", &mut |r| r.model.import_cut_off());
    let name = more[1].file_name().unwrap().to_str().unwrap().to_owned();
    // Cancel: nothing is done.
    for action in ["Cancel", "Go on without them"] {
        assert!(h.state_mut().ready().unwrap().model.checks_wait().is_some());
        h.step();
        h.get_by_label(ask).click();
        h.run_steps(3);
        assert!(h.query_by_label(&gone.to_string()).is_some(), "named");
        if action == "Cancel" && crate::tests::gpu() {
            // (The place it is in on the picture: none of this computer.)
            let lost = h.state_mut().ready().unwrap().cloud_watch.lost.as_mut();
            lost.unwrap().files = vec!["/survey/2026/tile-0412.laz".into()];
            h.run_steps(3);
            let rect = crate::tests::help_shots::window_rect(&h, crate::cloud_watch::LOST);
            crate::tests::names_taken::picture(&mut h, "lost-files", rect.expand(8.0));
        }
        h.get_by_label(action).click();
        h.run_steps(3);
        assert!(h.state_mut().ready().unwrap().cloud_watch.lost.is_none());
    }
    until(&mut h, "the points", &mut settled);
    assert_eq!(
        h.state_mut().ready().unwrap().model.points_missing(),
        [gone.to_string()]
    );
    assert!(h.query_by_label("LiDAR files missing").is_some());
    let said = checked(&mut h);
    let mine: Vec<_> = said.iter().filter(|n| n.contains(&name)).collect();
    assert_eq!(mine.len(), 1, "{said:?}");
    assert!(mine[0].contains("NOT ON THE SAFE SIDE: the LiDAR points of 1 file(s)"));
    let m = &h.state_mut().ready().unwrap().model;
    // On the ground of the points too, not on a surface surveyed.
    let ground = |m: &crate::model::Model| crate::check_ground::missing(m, [None], false);
    assert_eq!(ground(m).len(), 1);
    assert!(crate::reports::ground_words(m).contains(&name));
    assert!(crate::check_ground::missing(m, [], false).is_empty());
    let surface = crate::field_ground::FieldGround::Checks;
    let read = crate::field_ground::source(m, &surface).read().unwrap().1;
    assert!(read.is_some_and(|n| n.contains(&name)));
    // Opened anew: the same.
    let anew = load(&file);
    assert_eq!(anew.checks_wait(), None);
    assert_eq!(anew.points_missing().len(), 1);
    // On the sheets as in a cross-section.
    let short = format!("NOT ALL CHECKED: without the LiDAR points of {name}");
    assert_eq!(on_sheets(&anew).as_deref(), Some(short.as_str()));
    let plane = crate::xsection::Plane {
        origin: [at[0], at[1]],
        ahead: [1.0, 0.0],
    };
    let grid = crate::xsection::PointGrid::new(&anew);
    let cut = crate::xsection::slab(&anew, &grid, &plane, 5.0, 50.0);
    assert!(cut.ground_from.ends_with(&short), "{}", cut.ground_from);
    drop(anew);
    // Imported after all, by another program.
    let add = ohl_pointcloud::overlap::Overlap::AddAll;
    let import = crate::survey_io::import_converting;
    import(&file, &more[1..], "c", "", 64.0, None, add, &|_, _| {}).unwrap();
    until(&mut h, "its points", &mut |r| {
        r.model.points_missing().is_empty() && settled(r)
    });
    let said = checked(&mut h);
    assert!(said.iter().all(|n| !n.contains(&name)), "{said:?}");
}

/// What the drawing sheets of `m` say they are without.
fn on_sheets(m: &crate::model::Model) -> Option<String> {
    let w = crate::drawings::DrawingsWindow {
        out: Some(std::env::temp_dir()),
        ..Default::default()
    };
    let input = crate::drawings::Input::new(m, 0, &w).unwrap();
    assert_eq!(
        input.missing.is_empty(),
        input.options.not_all_checked.is_none()
    );
    input.options.not_all_checked
}

/// The file `path` of an import into the one cloud of `file`, cut off, gone on
/// without.
fn gone_without(file: &Path, path: &Path) {
    let path = path.display().to_string();
    {
        let conn = rusqlite::Connection::open(file).unwrap();
        conn.execute_batch(&format!(
            "INSERT INTO pointcloud_importing (cloud, path, began)
             SELECT id, '{path}', datetime('now', '-4 hours') FROM pointcloud"
        ))
        .unwrap();
    }
    let mut store = ohl_pointcloud::Store::open(file).unwrap();
    let cloud = store.cloud(None).unwrap();
    store.go_on_without(&cloud, &[path]).unwrap();
}

/// The comparison of two versions and the window of an export say which files
/// are missing, in red; the file exported has a text beside it.
#[test]
fn a_comparison_and_an_export_say_the_files_missing() {
    for lost in [true, false] {
        let (file, at) = project_with_cloud(&format!("lost-said-{lost}"), 30);
        if lost {
            gone_without(&file, &files(&file, at)[0]);
        }
        let mut s = ohl_session::Session::open(&file).unwrap();
        s.commit("tester", "start").unwrap();
        drop(s);
        let m = load(&file);
        let said = crate::check_ground::files_missing(&m);
        assert_eq!(said.len(), usize::from(lost), "{said:?}");
        let short = "The LiDAR points of";
        let mut h = harness(m, false);
        until(&mut h, "the ground", &mut settled);
        let r = h.state_mut().ready().unwrap();
        r.versions.show_page(crate::versions::Page::Changes);
        h.run_steps(5);
        let before = h.query_all_by_label_contains(short).count();
        h.get_by_label("Compare").click();
        h.run_steps(5);
        let after = h.query_all_by_label_contains(short).count();
        assert_eq!(after - before, usize::from(lost));
        drop(h);
        let out = file.with_file_name("out.laz");
        let export = crate::survey_io::export;
        let report = export(&file, None, &out, None, None, false, &|_, _| {}).unwrap();
        assert_eq!(report.contains("more-0.las"), lost, "{report}");
        assert_eq!(ohl_pointcloud::importing::beside(&out).is_file(), lost);
        let mut job = crate::survey_io::Job::start(
            "Exporting".into(),
            false,
            &eframe::egui::Context::default(),
            move |_| Ok(report),
        );
        let t = Instant::now();
        while job.done.is_none() {
            assert!(t.elapsed() < Duration::from_secs(60));
            job.poll();
        }
        let mut h = Harness::new_ui(move |ui| {
            crate::survey_io::job_window(ui.ctx(), &mut job);
        });
        h.run_steps(3);
        assert_eq!(h.query_by_label_contains(short).is_some(), lost);
        assert!(h.query_by_label_contains("points written to").is_some());
    }
}

/// A surface built from the points while files were missing says so also
/// once they are in: it has not got them.
#[test]
fn a_surface_built_without_lost_files_keeps_saying_so() {
    let (file, at) = project_with_cloud("lost-surface", 30);
    let more = files(&file, at);
    gone_without(&file, &more[0]);
    let built = crate::surfaces::build_whole(&file, "from-points");
    assert_eq!(built, Ok(vec!["from-points".to_owned()]));
    let on =
        |m: &crate::model::Model| crate::check_ground::missing(m, [Some("from-points")], false);
    let said = on(&load(&file));
    assert_eq!(said.len(), 1);
    assert!(said[0].contains("of an import cut off are missing: more-0.las."));
    let skip = ohl_pointcloud::overlap::Overlap::SkipDuplicates;
    let import = crate::survey_io::import_converting;
    import(&file, &more[..1], "c", "", 64.0, None, skip, &|_, _| {}).unwrap();
    let said = on(&load(&file));
    assert_eq!(said.len(), 1);
    assert!(
        said[0].contains("was built from the point cloud: more-0.las."),
        "{said:?}"
    );
    let mut m = load(&file);
    m.check_surface = Some("from-points".into());
    assert_eq!(
        on_sheets(&m).as_deref(),
        Some(
            "NOT ALL CHECKED: terrain surface \"from-points\" without the LiDAR points of \
             more-0.las"
        )
    );
    assert_eq!(
        crate::surfaces::build_whole(&file, "again"),
        Ok(vec!["again".to_owned()])
    );
    let m = load(&file);
    assert!(crate::check_ground::missing(&m, [Some("again")], true).is_empty());
}

/// *Read again* after a reading that failed reads the points, not only how
/// many there are.
#[test]
fn read_again_reads_the_points_of_the_import() {
    let (file, at) = project_with_cloud("read-again", 30);
    let more = files(&file, at);
    let mut h = harness(load(&file), false);
    let ctx = h.ctx.clone();
    until(&mut h, "the ground", &mut settled);
    let written = |sql: &str| {
        let conn = rusqlite::Connection::open(&file).unwrap();
        conn.busy_timeout(Duration::from_secs(20)).unwrap();
        conn.execute_batch(sql).unwrap();
    };
    let points = {
        let r = h.state_mut().ready().unwrap();
        let points = r.model.points.len();
        let add = ohl_pointcloud::overlap::Overlap::AddAll;
        let import = crate::survey_io::import_converting;
        import(&file, &more, "c", "", 64.0, None, add, &|_, _| {}).unwrap();
        written("UPDATE ols_meta SET value = '99' WHERE key = 'pointcloud_schema'");
        crate::cloud_reload::start(&ctx, r);
        points
    };
    until(&mut h, "the reading fails", &mut |r| {
        !r.cloud_reload.running()
    });
    h.run_steps(3);
    let r = h.state_mut().ready().unwrap();
    assert!(r.model.checks_wait().is_some() && r.model.can_edit().is_err());
    written("UPDATE ols_meta SET value = '2' WHERE key = 'pointcloud_schema'");
    h.get_by_label("Read again").click();
    h.run_steps(2);
    until(&mut h, "read again", &mut settled);
    let r = h.state_mut().ready().unwrap();
    assert_eq!(r.model.points.len(), points + 200);
    assert!(r.model.can_edit().is_ok());
}
