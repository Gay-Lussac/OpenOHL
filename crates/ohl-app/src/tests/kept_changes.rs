// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Changes that were lost without a word (code review 2026-12-24): a
//! library saved while the project was lent to an action on LiDAR points, a
//! structure saved in OHL-Structure after OHL-Design was closed, a
//! structure edited in place when the window closes, and what was ticked by
//! place when the weather cases change.

use std::time::{Duration, SystemTime};

use super::*;
use crate::model::Model;

fn app(m: Model) -> Harness<'static, App> {
    let mut h = Harness::builder()
        .with_size(egui::vec2(1500.0, 950.0))
        .build_eframe(|_| App::with_model(m, None));
    h.step();
    h
}

/// Library `name` of `kind` as the project holds it.
fn in_project(m: &Model, kind: &str, name: &str) -> Option<String> {
    let files = m.session().unwrap().library_files(kind).unwrap();
    files.into_iter().find(|(n, _)| n == name).map(|(_, t)| t)
}

fn cases_of(m: &Model) -> Vec<String> {
    m.cases.iter().map(|c| c.case.name.clone()).collect()
}

#[test]
fn a_library_saved_during_an_action_on_points_is_kept_when_it_ends() {
    let mut h = app(synthetic_project("kept-during-run"));
    let r = h.state_mut().ready().unwrap();
    let dir = r.model.library_dir.clone().unwrap().join("ambient");
    std::fs::create_dir_all(&dir).unwrap();
    // The project lent, as while an action runs.
    let lent = std::mem::replace(
        &mut r.model.editing,
        Err(crate::lidar_edit::BUSY.to_owned()),
    );
    std::fs::write(dir.join("own.ohlta"), "# mine\n").unwrap();
    let said = r.model.store_libraries().unwrap_err();
    assert!(said.contains("once it ends"), "{said}");
    // (Closed before that, it would be lost: asked about.)
    assert_eq!(h.state_mut().unsaved().len(), 1);
    let r = h.state_mut().ready().unwrap();
    // It ends: with a word of its own, and the library kept.
    r.model.editing = lent;
    r.status = Some(("120 points withheld".into(), false));
    crate::lidar_edit::take_libraries_owed(r);
    let held = in_project(&r.model, "ambient", "own.ohlta");
    assert_eq!(held.as_deref(), Some("# mine\n"));
    let (text, error) = r.status.clone().unwrap();
    assert!(!error && text.starts_with("120 points withheld"), "{text}");
    assert!(text.contains("kept in the project"), "{text}");
    // Once.
    r.status = None;
    crate::lidar_edit::take_libraries_owed(r);
    assert!(r.status.is_none());
}

/// A copy of `work` left by a process that ended, the project having taken
/// what is in it an hour ago.
fn left_copy(work: &Path) -> PathBuf {
    let name = work.file_name().unwrap().to_str().unwrap();
    let (project, _) = name.rsplit_once('-').unwrap();
    // (No process has this number: above every system's largest.)
    let left = work.with_file_name(format!("{project}-99999999"));
    let mut folders = vec![work.to_path_buf()];
    while let Some(d) = folders.pop() {
        let to = left.join(d.strip_prefix(work).unwrap());
        std::fs::create_dir_all(&to).unwrap();
        for e in std::fs::read_dir(&d).unwrap().flatten() {
            if e.path().is_dir() {
                folders.push(e.path());
            } else {
                std::fs::copy(e.path(), to.join(e.file_name())).unwrap();
            }
        }
    }
    let hour = SystemTime::now() - Duration::from_secs(3600);
    let mut folders = vec![left.clone()];
    while let Some(d) = folders.pop() {
        for e in std::fs::read_dir(&d).unwrap().flatten() {
            if e.path().is_dir() {
                folders.push(e.path());
            } else {
                let f = std::fs::File::options().write(true).open(e.path());
                f.unwrap().set_modified(hour).unwrap();
            }
        }
    }
    crate::library_copies::in_step(&left, hour);
    left
}

#[test]
fn what_was_saved_after_the_project_was_closed_is_offered_and_taken() {
    let m = super::types_drawings::typed_project("kept-left");
    let work = m.library_dir.clone().unwrap();
    let left = left_copy(&work);
    let mut h = app(m);
    assert!(
        h.state_mut().ready().unwrap().left_behind.files.is_empty(),
        "nothing saved since: nothing offered"
    );
    // OHL-Structure, still open, saves the structure and a new file.
    let kind = "structures";
    let types = h.state_mut().ready().unwrap();
    let types = types.model.session().unwrap().library_files(kind).unwrap();
    let (name, before) = types.first().unwrap();
    let text = format!("{before}\n# stronger legs\n");
    let folder = left.join(crate::model::library_folder(kind));
    std::fs::write(folder.join(name), &text).unwrap();
    std::fs::write(folder.join("type-02.T2.loads.csv"), "case,load\n").unwrap();
    std::thread::sleep(Duration::from_millis(5100));
    h.step();
    h.step();
    h.get_by_label("takes the place of the project's");
    h.get_by_label("new in the project");
    let r = h.state_mut().ready().unwrap();
    assert_eq!(r.left_behind.files.len(), 2);
    let held = |r: &crate::app::Ready| in_project(&r.model, kind, name).unwrap();
    assert_eq!(held(r), *before, "not before it is asked for");
    // Nothing is ticked, and Enter takes nothing.
    assert!(r.left_behind.files.iter().all(|(_, t)| !t));
    h.key_press(egui::Key::Enter);
    h.get_by_label("Take into the project").click();
    h.step();
    h.step();
    let r = h.state_mut().ready().unwrap();
    assert_eq!((held(r), r.left_behind.files.len()), (before.clone(), 2));
    h.get_by_label("Tick all").click();
    h.step();
    h.step();
    h.get_by_label("Take into the project").click();
    h.step();
    h.step();
    let r = h.state_mut().ready().unwrap();
    assert_eq!(held(r), text, "{:?}", r.status);
    assert!(in_project(&r.model, "loads", "type-02.T2.loads.csv").is_some());
    assert!(r.left_behind.files.is_empty());
    // Changed again in the project: the old one is not offered again.
    let at = work.join(crate::model::library_folder(kind)).join(name);
    std::fs::write(&at, before).unwrap();
    r.model.store_libraries().unwrap();
    let s = r.model.session().unwrap();
    assert!(crate::library_copies::left_behind(&work, s).is_empty());
    // Another one: Escape asks again the next time, not now.
    std::fs::write(folder.join(name), format!("{text}##\n")).unwrap();
    std::thread::sleep(Duration::from_millis(5100));
    h.step();
    h.step();
    h.get_by_label("Leave the project as it is");
    h.key_press(egui::Key::Escape);
    h.step();
    h.step();
    assert!(h.query_by_label("Leave the project as it is").is_none());
    std::thread::sleep(Duration::from_millis(5100));
    h.step();
    let r = h.state_mut().ready().unwrap();
    assert!(r.left_behind.files.is_empty());
    let s = r.model.session().unwrap();
    assert_eq!(crate::library_copies::left_behind(&work, s).len(), 1);
    // Saved once more, and the project left as it is.
    std::fs::write(folder.join(name), format!("{text}#\n")).unwrap();
    std::thread::sleep(Duration::from_millis(5100));
    h.step();
    h.step();
    h.get_by_label("Leave the project as it is").click();
    h.step();
    h.step();
    let r = h.state_mut().ready().unwrap();
    assert_eq!(held(r), *before);
    let s = r.model.session().unwrap();
    assert!(crate::library_copies::left_behind(&work, s).is_empty());
    std::fs::remove_dir_all(&left).unwrap();
}

#[test]
fn a_structure_edited_in_place_is_asked_about_when_closing() {
    let mut h = app(synthetic_project("kept-placed"));
    assert!(h.state_mut().unsaved().is_empty());
    let r = h.state_mut().ready().unwrap();
    let mut p = crate::placed_editor::PlacedEditor::open(r.placed_line(), "T3").unwrap();
    p.doc["description"] = toml_edit::value("changed, not applied");
    r.placed = Some(p);
    let asked = h.state_mut().unsaved();
    assert_eq!(asked, ["structure T3: changes not applied"]);
}

#[test]
fn what_is_ticked_follows_the_weather_cases_by_name() {
    let mut h = app(synthetic_project("kept-ticks"));
    let r = h.state_mut().ready().unwrap();
    let names = cases_of(&r.model);
    let at = |n: &str| names.iter().position(|m| m == n).unwrap();
    let (hot, ice, wind) = (at("max temperature"), at("glaze ice"), at("high wind"));
    r.vegetation.cases = vec![hot, ice, wind];
    r.safety_volume.cases = vec![wind];
    r.phase_distance.cases = [ice, wind].into();
    r.thermal.base_case = wind;
    r.galloping.case = ice;
    r.galloping.open = true;
    r.show_cases(vec![wind, hot]);
    // The glaze ice case removed in the table, another one first.
    let file = r.model.sources.weather.clone().unwrap();
    let file = if file.is_dir() {
        file.join("weather-cases.ohlwc")
    } else {
        file
    };
    let text = std::fs::read_to_string(&file).unwrap();
    let (head, cases) = text.split_once("[[case]]").unwrap();
    let kept: Vec<&str> = (cases.split("[[case]]"))
        .filter(|c| !c.contains("\"glaze ice\""))
        .collect();
    let text = format!(
        "{head}[[case]]\nname = \"new\"\ntemperature = \"0 °C\"\n\n[[case]]{}",
        kept.join("[[case]]")
    );
    assert!(r.write_table_file(&file, &text), "{:?}", r.status);
    let now = cases_of(&r.model);
    assert_ne!(now, names);
    let named = |ks: &[usize]| ks.iter().map(|k| now[*k].as_str()).collect::<Vec<_>>();
    assert_eq!(named(&r.vegetation.cases), ["max temperature", "high wind"]);
    assert_eq!(named(&r.safety_volume.cases), ["high wind"]);
    let of: Vec<usize> = r.phase_distance.cases.iter().copied().collect();
    assert_eq!(named(&of), ["high wind"]);
    assert_eq!(named(&[r.thermal.base_case]), ["high wind"]);
    assert_eq!(
        named(&r.model.shown_cases),
        ["high wind", "max temperature"]
    );
    assert_eq!(named(&[r.case]), ["high wind"]);
    // The one gone is said, by window.
    let (text, _) = r.status.clone().unwrap();
    for w in ["Vegetation", "Distance between conductors", "Galloping"] {
        assert!(text.contains(&format!("\"glaze ice\" in {w}")), "{text}");
    }
}
