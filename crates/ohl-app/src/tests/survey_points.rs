// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Tests: survey points kept with a project's surface (O28 question 1)
//! and their housekeeping (O37).

use super::*;

/// The example as a project edited by "tester", the synthetic survey
/// imported into it as the surface `synthetic-survey` (its points kept),
/// that surface the ground, the example's class scheme (`ROAD*` → class
/// 11 at 4.5 m) in use; `options`: the import's.
pub(crate) fn surveyed_project(name: &str, options: &[(&str, &str)]) -> model::Model {
    let ex = root().join("examples/synthetic-line");
    let dir = crate::temp_dirs::removed_at_end(
        std::env::temp_dir().join(format!("ohl-app-{}-{name}", std::process::id())),
    );
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("p.ohl");
    std::fs::remove_file(&path).ok();
    let line = ohl_line::Line::load(&ex.join("synthetic-line.ohl.json")).unwrap();
    let mut s = ohl_session::Session::open(&path).unwrap();
    s.import(&line, "tester").unwrap();
    let mut r = ohl_io::Registry::with_builtin();
    let options: ohl_io::Options = options
        .iter()
        .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
        .collect();
    ohl_io::surfaces::import_into(
        &mut r,
        &ex.join("synthetic-survey.csv"),
        None,
        &options,
        &s,
        "tester",
        None,
        ohl_io::surfaces::WhenTaken::Rename,
    )
    .unwrap();
    let settings = crate::surfaces::SurfaceSettings {
        active: Some("synthetic-survey".into()),
        ..Default::default()
    };
    s.set_setting(
        crate::surfaces::SETTING,
        Some(&serde_json::to_string(&settings).unwrap()),
    )
    .unwrap();
    drop(s);
    model::load(
        Sources {
            file: path,
            library: Some(root().join("libraries/cables")),
            weather: Some(ex.join("weather-cases.ohlwc")),
            class_scheme: Some(ex.join("survey-codes.ohlc")),
            point_budget: 0,
            corridor: 60.0,
            user: Some("tester".into()),
            ..Sources::default()
        },
        &|_| {},
    )
    .unwrap()
}

/// A survey imported into a project keeps its codes (O28 question 1): on
/// opening, the points are sorted by the scheme's survey codes — the road
/// points targets 4.5 m up (a road class stays ground) — exactly as with
/// the survey file.
#[test]
fn a_surface_s_survey_points_are_sorted_when_the_project_opens() {
    let m = surveyed_project("survey-kept", &[]);
    let s = m.survey.clone().expect("the surface's survey points");
    let (name, kept) = s.kept.as_ref().unwrap();
    assert_eq!(name, "synthetic-survey");
    assert_eq!(kept.counts(), [2960, 0, 0]);
    let roads = s.split.targets.iter().filter(|t| t.is_object()).count();
    assert_eq!(roads, 80);
    assert!(s.split.unmapped.is_empty());
    assert_eq!(m.ground.as_ref().unwrap().num_points(), 2960);
    assert_eq!(m.ground_source, "surface synthetic-survey");
    assert_eq!(s.left_out_note(), None);
    let session = m.session().unwrap();
    assert_eq!(session.surfaces().unwrap()[0].points, 2960);
}

/// Points filtered out on import (O37) are kept, off, and said wherever
/// the survey is read: in neither the terrain nor the targets.
#[test]
fn points_filtered_on_import_are_kept_off_and_said() {
    let m = surveyed_project("survey-filtered", &[("codes_out", "ROAD*")]);
    let s = m.survey.clone().unwrap();
    assert_eq!(s.kept.as_ref().unwrap().1.counts(), [2880, 0, 80]);
    assert!(
        !s.split.targets.iter().any(|t| t.is_object()),
        "no road left as a target"
    );
    assert_eq!(m.ground.as_ref().unwrap().num_points(), 2880);
    let note = s.left_out_note().unwrap();
    assert!(
        note.starts_with("NOT ON THE SAFE SIDE: 0 survey point(s) turned off and 80 filtered out"),
        "{note}"
    );
    assert!(s.notes().contains(&note));
}

/// Survey points changed inside an area (O37): one command, one log
/// entry, one undo; the ground and the targets made again from the
/// points on; the clearance results out of date (the ground's revision);
/// what is left out said.
#[test]
fn survey_points_changed_inside_an_area_are_one_undo_step() {
    use crate::survey_points::{AreaAction, AreaPick, Which, area_changes, inside};
    let mut m = surveyed_project("survey-area", &[]);
    let kept = m.survey.as_ref().unwrap().kept.clone().unwrap().1;
    let revision = m.revisions.ground;
    let log = m.session().unwrap().log().unwrap().len();
    // The road points north of y = 0 turned off.
    let area = AreaPick::Rect([1000.0, 0.0, 1200.0, 1000.0]);
    let places = inside(&kept, &area, "ROAD*", Which::On);
    assert!(!places.is_empty() && places.len() < 80, "{}", places.len());
    let n = places.len();
    let changes = area_changes(&kept, &places, &AreaAction::Off);
    m.apply(
        "roads off",
        ohl_session::Command::ChangeSurvey {
            surface: "synthetic-survey".into(),
            points: changes,
        },
    )
    .unwrap();
    assert_eq!(m.session().unwrap().log().unwrap().len(), log + 1);
    let s = m.survey.clone().unwrap();
    assert_eq!(s.kept.as_ref().unwrap().1.counts(), [2960 - n, n, 0]);
    assert_eq!(
        s.split.targets.iter().filter(|t| t.is_object()).count(),
        80 - n
    );
    assert_ne!(
        m.revisions.ground, revision,
        "the clearance results are out of date"
    );
    assert!(
        s.left_out_note()
            .unwrap()
            .contains(&format!("{n} survey point(s) turned off"))
    );
    assert_eq!(m.ground.as_ref().unwrap().num_points(), 2960 - n);
    // A ground point's code changed to a crossing line (class 64, not
    // ground): out of the ground, a target.
    let g = inside(&kept, &AreaPick::Whole, "GND", Which::On)[0];
    let one = area_changes(&kept, &[g], &AreaAction::Code("XW".into()));
    m.apply(
        "a road",
        ohl_session::Command::ChangeSurvey {
            surface: "synthetic-survey".into(),
            points: one,
        },
    )
    .unwrap();
    assert_eq!(m.ground.as_ref().unwrap().num_points(), 2960 - n - 1);
    // Undone one step at a time: as imported again.
    m.undo().unwrap();
    assert_eq!(m.ground.as_ref().unwrap().num_points(), 2960 - n);
    m.undo().unwrap();
    let s = m.survey.clone().unwrap();
    assert_eq!(s.kept.as_ref().unwrap().1, kept);
    assert_eq!(s.split.targets.iter().filter(|t| t.is_object()).count(), 80);
    assert_eq!(s.left_out_note(), None);
    assert_eq!(m.ground.as_ref().unwrap().num_points(), 2960);
}

/// A coded survey point that no applying rule checks is said by the
/// Clearances, the Vertical clearances and the Thermal rating alike, and
/// how many are checked (2026-12-25): a rule for the road's vehicles that
/// applies in no weather case checked, or to a voltage no wire has
/// (2026-12-26), checks none of them, though its class is theirs; the ground
/// rule checks the road, not the vehicles on it.
#[test]
fn coded_points_no_applying_rule_checks_are_said() {
    use crate::clearance_zones::{ZoneWindow, first_rule};
    use ohl_clearance::rules::Requirement;
    let mut m = surveyed_project("points-said", &[]);
    let ctx = egui::Context::default();
    let end = std::time::Instant::now() + std::time::Duration::from_secs(300);
    let wait = || {
        assert!(std::time::Instant::now() < end, "no answer in 300 s");
        std::thread::sleep(std::time::Duration::from_millis(5));
    };
    for (cases, voltages, applies) in [
        // (No case: every one; else a case the project does not have.)
        (vec![], vec![], true),
        (vec![], vec![220.0], true),
        (vec!["nowhere".to_owned()], vec![], false),
        (vec![], vec![110.0], false),
    ] {
        let mut rules = ohl_clearance::RuleSet::parse(
            "[[rule]]\nname = \"Vehicles\"\ntarget = \"points\"\nclasses = [11]\n\
             radial = \"6.3 m\"\n\n\
             [[rule]]\nname = \"Ground\"\ntarget = \"ground\"\nvertical = \"1 m\"\n",
        )
        .unwrap()
        .rules;
        rules[0].cases = cases.clone();
        rules[0].voltages = voltages.clone();
        let mut said: Vec<(&str, Vec<String>)> = Vec::new();

        let case = m.cases[0].case.clone();
        let input = crate::clearance::Input {
            solved: None,
            sections: m.line.sections.iter().map(|s| s.id.clone()).collect(),
            ..crate::clearance::Input::one_case(&m, &case, Vec::new(), Vec::new(), rules.clone())
        };
        said.push(("clearances", crate::clearance::run(&input).unwrap().notes));

        let mut w = ZoneWindow::new(ohl_clearance::Measure::Vertical);
        w.rules = vec![
            ohl_clearance::zone::ZoneRule {
                distance: Requirement::Fixed(1.0),
                ..first_rule()
            },
            ohl_clearance::zone::ZoneRule {
                name: "Vehicles".into(),
                ground: false,
                classes: vec![11],
                cases: cases.clone(),
                voltages: voltages.clone(),
                distance: Requirement::Fixed(1.0),
                ..first_rule()
            },
        ];
        w.start(&mut m, &ctx);
        while w.result().1 {
            w.poll();
            wait();
        }
        let zone = w.result().0.expect("a result").as_ref().expect("a run");
        said.push(("vertical clearances", zone.zone.notes.clone()));

        let mut w = crate::thermal::ThermalWindow::default();
        w.mode = crate::thermal::ClearanceMode::Limit;
        w.start(&m, rules, &ctx);
        while w.running() {
            w.poll();
            wait();
        }
        let limits = w.limits.expect("run").expect("limits");
        said.push(("thermal rating", limits[0].notes.clone()));

        for (what, notes) in &said {
            let has = |of: &str| notes.iter().any(|n| n.contains(of));
            let left = notes.iter().find(|n| n.contains("that stay ground"));
            assert_eq!(left.is_some(), !applies, "{what}: {notes:?}");
            assert_eq!(
                has("80 coded survey point(s) of the rules' classes checked"),
                applies,
                "{what}: {notes:?}"
            );
            if !voltages.is_empty() && *what != "thermal rating" {
                assert_eq!(
                    has("\"Vehicles\": no wire of 110 kV"),
                    !applies,
                    "{what}: {notes:?}"
                );
            }
            if let Some(n) = left {
                assert!(n.starts_with("NOT ON THE SAFE SIDE: 80 coded"), "{n}");
                assert!(n.contains("class 11"), "{n}");
            }
        }
    }
}

/// Checks › Thermal rating › Clearance takes the survey's coded points as
/// the other clearance windows and `ohl thermal` do (2026-12-24: it took
/// the LiDAR points only, so that a surveyed object did not limit the
/// temperature), and says the rules it had no points for.
#[test]
fn the_thermal_clearance_takes_the_surveys_objects() {
    use crate::thermal::{ClearanceMode, ThermalWindow};
    let run = |m: &model::Model, class: u8| {
        let rules = ohl_clearance::RuleSet::parse(&format!(
            "[[rule]]\nname = \"Vehicles\"\ntarget = \"points\"\nclasses = [{class}]\n\
             radial = \"6.3 m\"\n\n\
             [[rule]]\nname = \"Ground\"\ntarget = \"ground\"\nvertical = \"1 m\"\n"
        ))
        .unwrap()
        .rules;
        let mut w = ThermalWindow::default();
        w.mode = ClearanceMode::Limit;
        w.start(m, rules, &egui::Context::default());
        let end = std::time::Instant::now() + std::time::Duration::from_secs(180);
        while w.running() && std::time::Instant::now() < end {
            w.poll();
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        w.limits.expect("run").expect("limits")
    };
    // The road's vehicles are 6.30 m from a wire at 80 °C.
    let m = surveyed_project("thermal-objects", &[]);
    let limits = run(&m, 11);
    assert!(
        limits.iter().all(|l| l.not_checked.is_empty()),
        "{limits:?}"
    );
    assert!(
        limits
            .iter()
            .any(|l| l.governing.as_ref().is_some_and(|g| g.rule == "Vehicles")),
        "{limits:?}"
    );
    // No point of the class at all: the rule is not checked, and said.
    let limits = run(&m, 5);
    assert!(
        limits
            .iter()
            .all(|l| l.not_checked.notes().iter().any(|n| n.contains("Vehicles"))),
        "{limits:?}"
    );
    // The objects turned off: said.
    let m = surveyed_project("thermal-objects-off", &[("codes_out", "ROAD*")]);
    let limits = run(&m, 11);
    let off = m.survey.as_ref().unwrap().left_out_note().unwrap();
    assert!(limits.iter().all(|l| l.notes.contains(&off)), "{limits:?}");
}
