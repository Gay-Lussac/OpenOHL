// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Survey points kept with a surface: stored, read back, changed by a
//! logged command, undone and redone, refused when changed since.

use std::path::PathBuf;

use crate::survey::{State, StoredSurvey, SurveyChange, SurveyRow};
use crate::{Command, Kind, Role, Session};

fn project(tag: &str) -> (PathBuf, Session) {
    let dir = crate::temp_dirs::removed_at_end(
        std::env::temp_dir().join(format!("ohl-survey-{tag}-{}", std::process::id())),
    );
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("p.ohl");
    let s = Session::open(&path).unwrap();
    s.set_user("ann", "ann", Role::Admin).unwrap();
    s.set_user("ann", "vic", Role::Viewer).unwrap();
    (path, s)
}

/// A 4 × 4 grid of points 10 m apart, ground at 400 m, one coded `XW` at
/// 412 m (a crossing wire surveyed) in the middle.
fn survey() -> StoredSurvey {
    let mut points = Vec::new();
    for i in 0..4 {
        for j in 0..4 {
            let wire = (i, j) == (1, 1);
            points.push(SurveyRow {
                xyz: [
                    10.0 * f64::from(i),
                    10.0 * f64::from(j),
                    if wire { 412.0 } else { 400.0 },
                ],
                code: if wire { "XW".into() } else { "GND".into() },
                line: String::new(),
                state: State::On,
            });
        }
    }
    StoredSurvey {
        points,
        max_edge: None,
    }
}

fn store(s: &Session, survey: &StoredSurvey) {
    let t = survey.mesh().unwrap();
    s.put_surface_with(
        "ann",
        "survey",
        "test.csv (points-csv)",
        t.points(),
        t.triangles(),
        Some(survey),
    )
    .unwrap();
}

fn height(s: &Session, x: f64, y: f64) -> f64 {
    let (p, t) = s.surface("survey").unwrap();
    ohl_terrain::Terrain::from_mesh(p, t)
        .unwrap()
        .height(x, y)
        .unwrap()
}

#[test]
fn a_surface_keeps_its_survey_points_and_older_ones_none() {
    let (path, s) = project("kept");
    let mut sv = survey();
    sv.points[3].state = State::Filtered;
    sv.points[3].line = "B1".into();
    sv.max_edge = Some(25.0);
    store(&s, &sv);
    // A mesh alone (an older surface, a LandXML import): no survey.
    s.put_surface(
        "ann",
        "mesh",
        "m.xml",
        &[[0.0; 3], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]],
        &[[0, 1, 2]],
    )
    .unwrap();
    drop(s);
    let s = Session::open(&path).unwrap();
    assert_eq!(s.surface_survey("survey").unwrap(), Some(sv.clone()));
    assert_eq!(s.surface_survey("mesh").unwrap(), None);
    assert_eq!(s.surface_survey("none").unwrap(), None);
    assert_eq!(sv.counts(), [15, 0, 1]);
    // The mesh is the points on: 15 of 16.
    assert_eq!(s.surfaces().unwrap()[1].points, 15);
    // Renamed: the survey goes with it.
    s.rename_surface("ann", "survey", "renamed").unwrap();
    assert_eq!(s.surface_survey("renamed").unwrap(), Some(sv));
}

#[test]
fn a_change_of_survey_points_is_logged_undone_and_redone() {
    let (_path, mut s) = project("undo");
    let sv = survey();
    store(&s, &sv);
    // The wire is a bump in the stored mesh (on the safe side for the
    // ground clearances of every reader that does not sort codes).
    assert!((height(&s, 10.0, 10.0) - 412.0).abs() < 1e-9);
    let k = 5; // (1, 1)
    let mut off = sv.points[k].clone();
    off.state = State::Off;
    let mut moved = sv.points[0].clone();
    moved.xyz[2] = 401.5;
    moved.code = "ROAD".into();
    let change = vec![
        SurveyChange {
            index: k as u64,
            from: sv.points[k].clone(),
            to: off,
        },
        SurveyChange {
            index: 0,
            from: sv.points[0].clone(),
            to: moved.clone(),
        },
    ];
    let cmd = Command::ChangeSurvey {
        surface: "survey".into(),
        points: change.clone(),
    };
    assert!(s.apply("vic", cmd.clone()).is_err(), "a viewer");
    let applied = s.apply("ann", cmd.clone()).unwrap();
    assert_eq!(applied.objects, vec![(Kind::Surface, "survey".to_owned())]);
    assert!(applied.sections.is_empty());
    // Turned off: the bump is gone from the mesh; the corner moved.
    assert!((height(&s, 10.0, 10.0) - 400.0).abs() < 1e-9);
    assert!((height(&s, 0.0, 0.0) - 401.5).abs() < 1e-9);
    let now = s.surface_survey("survey").unwrap().unwrap();
    assert_eq!(now.counts(), [15, 1, 0]);
    assert_eq!(now.points[0], moved);
    // Logged: only the two points, not the survey.
    let log = s.log().unwrap();
    let last = log.last().unwrap();
    assert_eq!(last.objects, vec![(Kind::Surface, "survey".to_owned())]);
    let Command::Batch { commands } = &last.command else {
        panic!("a batch");
    };
    assert!(matches!(&commands[..], [Command::ChangeSurvey { points, .. }] if points.len() == 2));
    // The same change again: refused, the points are not as it says.
    let err = s.apply("ann", cmd).unwrap_err().to_string();
    assert!(err.contains("changed since"), "{err}");
    // One undo takes both back, exactly.
    s.undo("ann").unwrap();
    assert_eq!(s.surface_survey("survey").unwrap(), Some(sv.clone()));
    assert!((height(&s, 10.0, 10.0) - 412.0).abs() < 1e-9);
    s.redo("ann").unwrap();
    assert_eq!(
        s.surface_survey("survey").unwrap().unwrap().points[0],
        moved
    );
    // The surface imported again: the undo is refused, said.
    store(&s, &sv);
    let err = s.undo("ann").unwrap_err().to_string();
    assert!(err.contains("imported again"), "{err}");
}

#[test]
fn a_change_is_checked_before_it_is_applied() {
    let (_path, mut s) = project("checked");
    let sv = survey();
    store(&s, &sv);
    let one = |index: u64, from: SurveyRow, to: SurveyRow| Command::ChangeSurvey {
        surface: "survey".into(),
        points: vec![SurveyChange { index, from, to }],
    };
    let p = sv.points[0].clone();
    let mut q = p.clone();
    q.state = State::Off;
    for (cmd, why) in [
        (one(0, p.clone(), p.clone()), "unchanged"),
        (one(99, p.clone(), q.clone()), "no survey point 99"),
        (
            Command::ChangeSurvey {
                surface: "nothing".into(),
                points: vec![SurveyChange {
                    index: 0,
                    from: p.clone(),
                    to: q.clone(),
                }],
            },
            "no surface",
        ),
    ] {
        let err = s.apply("ann", cmd).unwrap_err().to_string();
        assert!(err.contains(why), "{why}: {err}");
    }
    // Every point off but two: no terrain, refused, nothing changed.
    let all: Vec<SurveyChange> = sv
        .points
        .iter()
        .enumerate()
        .skip(2)
        .map(|(k, p)| {
            let mut to = p.clone();
            to.state = State::Off;
            SurveyChange {
                index: k as u64,
                from: p.clone(),
                to,
            }
        })
        .collect();
    let err = s
        .apply(
            "ann",
            Command::ChangeSurvey {
                surface: "survey".into(),
                points: all,
            },
        )
        .unwrap_err()
        .to_string();
    assert!(err.contains("2 of 16 survey points on"), "{err}");
    assert_eq!(s.surface_survey("survey").unwrap(), Some(sv));
}

#[test]
fn survey_data_damaged_is_refused() {
    use crate::survey::{decode_from, encode_into};
    let sv = survey();
    let mut raw = Vec::new();
    encode_into(&mut raw, &sv).unwrap();
    assert_eq!(decode_from(&raw).unwrap(), Some(sv));
    assert_eq!(decode_from(&[]).unwrap(), None);
    for bad in [&raw[..raw.len() - 1], &raw[1..], b"OHLSRV01 too short"] {
        assert!(decode_from(bad).is_err());
    }
    // A count beyond what the data holds allocates nothing.
    let mut huge = raw[..16].to_vec();
    huge.extend_from_slice(&u64::MAX.to_le_bytes());
    assert!(decode_from(&huge).is_err());
}

/// Measured (O37, `--release --ignored --nocapture`): a surface of a
/// million survey points stored with them; its mesh read alone (what the
/// project's opening read before), its survey read and triangulated (what
/// it does now when the surface is the ground), one point changed (one
/// command: the mesh triangulated again).
#[test]
#[ignore = "a measurement"]
fn survey_of_a_million_points_measured() {
    use std::time::Instant;
    let (path, mut s) = project("measured");
    let n = 1000;
    let mut points = Vec::with_capacity(n * n);
    for i in 0..n {
        for j in 0..n {
            let (x, y) = (i as f64 * 2.0, j as f64 * 2.0);
            points.push(SurveyRow {
                xyz: [x, y, 400.0 + (x * 0.01).sin() + (y * 0.013).cos()],
                code: if (i + j) % 97 == 0 {
                    "ROAD".into()
                } else {
                    "GND".into()
                },
                line: String::new(),
                state: State::On,
            });
        }
    }
    let sv = StoredSurvey {
        points,
        max_edge: None,
    };
    let t = Instant::now();
    let mesh = sv.mesh().unwrap();
    let tri = t.elapsed();
    let t = Instant::now();
    s.put_surface_with(
        "ann",
        "big",
        "big.csv",
        mesh.points(),
        mesh.triangles(),
        Some(&sv),
    )
    .unwrap();
    let put = t.elapsed();
    let t = Instant::now();
    let _ = s.surface("big").unwrap();
    let mesh_read = t.elapsed();
    let t = Instant::now();
    let read = s.surface_survey("big").unwrap().unwrap();
    let survey_read = t.elapsed();
    let mut to = read.points[10].clone();
    to.state = State::Off;
    let t = Instant::now();
    s.apply(
        "ann",
        Command::ChangeSurvey {
            surface: "big".into(),
            points: vec![SurveyChange {
                index: 10,
                from: read.points[10].clone(),
                to,
            }],
        },
    )
    .unwrap();
    let change = t.elapsed();
    let size = std::fs::metadata(&path).unwrap().len();
    println!(
        "10^6 survey points: triangulated {tri:.2?}; stored {put:.2?}; mesh read {mesh_read:.2?}; \
         survey read {survey_read:.2?}; one point changed {change:.2?}; file {} MB",
        size / 1_000_000
    );
}
