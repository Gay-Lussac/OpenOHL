// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! A project with several point clouds, none of them chosen: it opens, no
//! points are read, and every result that would read them says so in red.

use super::*;

/// The synthetic project with the example's invented LiDAR tile in each of
/// the point clouds `names`; its file.
fn with_clouds(name: &str, names: &[&str]) -> std::path::PathBuf {
    let first = synthetic_project(name);
    let file = first.sources.file.clone();
    drop(first);
    for n in names {
        import(&file, n);
    }
    file
}

fn import(file: &std::path::Path, cloud: &str) {
    let ex = root().join("examples/synthetic-line");
    crate::survey_io::import(
        file,
        &[ex.join("synthetic-lidar.las")],
        cloud,
        "",
        64.0,
        None,
        &|_, _| {},
    )
    .unwrap();
}

fn sources(file: &std::path::Path) -> Sources {
    let ex = root().join("examples/synthetic-line");
    Sources {
        file: file.to_path_buf(),
        library: Some(root().join("libraries/cables")),
        weather: Some(ex.join("weather-cases.ohlwc")),
        point_budget: 100_000,
        corridor: 60.0,
        user: Some("tester".into()),
        ..Sources::default()
    }
}

/// The synthetic project with two clouds, none chosen.
pub(super) fn two_clouds(name: &str) -> model::Model {
    load(&with_clouds(name, &["scan-1", "scan-2"]), None)
}

/// The model of `file`, with what this user chose of it.
fn load(file: &std::path::Path, view: Option<model::ViewPrefs>) -> model::Model {
    let mut s = sources(file);
    s.view = view;
    model::load(s, &|_| {}).expect("it opens")
}

fn until(h: &mut Harness<'_, App>, what: &str, done: fn(&crate::app::Ready) -> bool) {
    let t = std::time::Instant::now();
    while !done(h.state_mut().ready().unwrap()) {
        assert!(t.elapsed() < std::time::Duration::from_secs(60), "{what}");
        h.step();
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
}

const SAID: &str = "NOT CHECKED, NOT ON THE SAFE SIDE: no LiDAR points are read: the project has \
                    several point clouds (\"scan-1\", \"scan-2\")";

/// A project with two clouds opens without points; the results on them and
/// on a ground made of them say so, those on a surface do not.
#[test]
fn a_project_with_several_clouds_opens_without_points() {
    use crate::check_ground::{missing, missing_drawn, missing_notes};
    let file = with_clouds("clouds-named-open", &["scan-1", "scan-2"]);
    let mut m = load(&file, None);
    assert_eq!(m.cloud, None);
    assert!(m.points.is_empty() && m.ground.is_none());
    assert!(m.log.iter().any(|l| l.contains("no LiDAR points are read")));
    let notes = missing_notes(&m, [None], false);
    assert!(notes.len() == 1 && notes[0].starts_with(SAID), "{notes:?}");
    assert!(notes[0].contains("Survey data › Point cloud"), "{notes:?}");
    assert!(crate::check_ground::is_ground_line(&notes[0]));
    assert_eq!(missing_notes(&m, [], true), notes);
    let drawn = missing_drawn(&m, true).unwrap();
    assert!(
        drawn.contains("several point clouds, none chosen"),
        "{drawn}"
    );
    // As a check's note: red, under "Not checked", with a short line.
    let of = ohl_document::notes::category(&notes[0], ohl_document::notes::Weight::Red);
    assert!(ohl_document::is_warning(&notes[0]));
    assert_eq!(of, ohl_document::notes::Category::NotChecked);
    let short = ohl_document::notes::short(&notes[0]);
    assert_eq!(
        short,
        "No LiDAR points are read: several point clouds, none chosen"
    );
    // The rules to points, and to the ground there is not.
    let rules = |to: &str| {
        let text = format!(
            "format = \"ohl-clearance-rules\"\nversion = 1\nname = \"t\"\n\n[[rule]]\n\
             name = \"R\"\nvertical = \"7 m\"\n{to}\n"
        );
        ohl_clearance::RuleSet::parse(&text).unwrap().rules
    };
    let points = rules("target = \"points\"\nclasses = [5]");
    let ground = rules("target = \"ground\"");
    assert_eq!(crate::clearance::missing_points(&m, &points).len(), 1);
    assert_eq!(crate::clearance::missing_points(&m, &ground).len(), 1);
    // On a survey's surface: nothing is missing for the rules to it.
    let mesh = [[0.0; 3], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]];
    let t = ohl_terrain::Terrain::from_mesh(mesh.to_vec(), vec![[0, 1, 2]]).unwrap();
    m.ground = Some(std::sync::Arc::new(t));
    m.ground_source = "surface survey".into();
    assert!(missing(&m, [None], false).is_empty());
    assert_eq!(crate::clearance::missing_points(&m, &points).len(), 1);
    assert!(crate::cloud_choice::no_cloud(&m).starts_with("no LiDAR points are read"));
}

/// An engineering impact without a ground says why once in red: that no
/// surface is chosen where there are some, else that no cloud is.
#[test]
fn an_impact_without_a_ground_says_why_once() {
    let file = with_clouds("clouds-named-impact", &["scan-1", "scan-2"]);
    let red = |m: &model::Model| {
        assert!(m.ground.is_none());
        let mut of = crate::check_ground::of_impact(m);
        of.retain(|n| ohl_document::is_warning(n));
        of
    };
    let one = red(&load(&file, None));
    assert!(one.len() == 1 && one[0].starts_with(SAID), "{one:?}");
    let mesh = [[0.0; 3], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]];
    let s = ohl_session::Session::open(&file).unwrap();
    for name in ["survey", "older"] {
        s.put_surface("tester", name, "typed", &mesh, &[[0, 1, 2]])
            .unwrap();
    }
    drop(s);
    let one = red(&load(&file, None));
    assert!(
        one.len() == 1 && one[0].contains("no ground is chosen on this computer"),
        "{one:?}"
    );
}

/// The one chosen is read, now and at the next opening; one that is not
/// there any more is no choice.
#[test]
fn the_cloud_chosen_is_read() {
    let file = with_clouds("clouds-named-chosen", &["scan-1", "scan-2"]);
    let mut h = super::ground_windows::harness(load(&file, None));
    assert!(h.query_by_label("no point cloud chosen").is_some());
    h.get_by_label("no point cloud chosen").click();
    h.run_steps(3);
    h.get_by_label("scan-2").click();
    h.run_steps(2);
    until(&mut h, "its points", |r| {
        r.model.cloud.is_some() && r.model.checks_wait().is_none() && r.model.ground.is_some()
    });
    h.run_steps(3);
    assert!(h.query_by_label("no point cloud chosen").is_none());
    let m = &h.state_mut().ready().unwrap().model;
    assert_eq!(m.cloud, Some(format!("{}#scan-2", file.display())));
    assert!(!m.points.is_empty());
    assert!(crate::check_ground::missing(m, [None], true).is_empty());
    let mut view = m.view_prefs();
    assert_eq!(view.cloud.as_deref(), Some("scan-2"));
    drop(h);
    let again = load(&file, Some(view.clone()));
    assert_eq!(again.cloud, Some(format!("{}#scan-2", file.display())));
    assert!(again.ground.is_some());
    view.cloud = Some("scan-9".into());
    let gone = load(&file, Some(view));
    assert_eq!(gone.cloud, None);
    assert!(gone.log.iter().any(|l| l.contains("\"scan-9\", chosen on")));
}

/// A second cloud comes in while the project is open: the points shown go,
/// and the ground made of them.
#[test]
fn a_second_cloud_leaves_none_chosen() {
    let file = with_clouds("clouds-named-second", &["scan-1"]);
    let m = load(&file, None);
    assert_eq!(m.cloud, Some(file.display().to_string()));
    assert!(m.ground.is_some() && m.ground_from_lidar);
    assert!(m.clouds_unchosen().is_empty());
    let mut h = super::ground_windows::harness(m);
    // (By another program.)
    import(&file, "scan-2");
    until(&mut h, "both", |r| {
        r.model.cloud.is_none() && r.model.points_written.is_none()
    });
    h.run_steps(3);
    let r = h.state_mut().ready().unwrap();
    assert_eq!(r.model.clouds_unchosen(), ["scan-1", "scan-2"]);
    assert!(r.model.points.is_empty() && r.model.ground.is_none());
    assert!(r.model.checks_wait().is_none());
    let (said, red) = r.status.clone().unwrap();
    assert!(
        red && said.starts_with("no LiDAR points are read"),
        "{said}"
    );
    assert!(h.query_by_label("no point cloud chosen").is_some());
}

/// A `#` in the names of the project's file and of its clouds.
#[test]
fn a_number_sign_in_the_names_is_no_other_file() {
    let first = with_clouds("clouds-named-sign", &["scan #1"]);
    let file = first.with_file_name("line #2.ohl");
    std::fs::copy(&first, &file).unwrap();
    let one = load(&file, None);
    assert!(one.cloud.is_some() && !one.points.is_empty());
    drop(one);
    import(&file, "scan #2");
    let view = model::ViewPrefs {
        cloud: Some("scan #2".into()),
        ..Default::default()
    };
    let m = load(&file, Some(view));
    assert_eq!(m.cloud, Some(format!("{}#scan #2", file.display())));
    assert!(!m.points.is_empty() && m.checks_wait().is_none());
}
