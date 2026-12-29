// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The Load case editor driven as a user would (egui_kittest), started
//! for a placed structure with invented line results: line forces added,
//! a point unticked, Mirror wind.

use std::path::{Path, PathBuf};

use eframe::egui;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use ohl_structure_loads::{
    CaseWind, Direction, LinePoint, LineQuantity, LineValue, LineValues, PlacedValues, Source,
    line_values_path,
};

use crate::app::StructureApp;
use crate::tests::{menu, press};

const LEFT: &str = "storm — wind from the left";
const RIGHT: &str = "storm — wind from the right";

/// type-02 and invented line results at T2's points A1 (set 1) and A11
/// (set 11), in a folder of its own.
fn placed(tag: &str) -> (PathBuf, PathBuf) {
    let from = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../examples/synthetic-line/Structures/type-02.ohls");
    let dir = crate::temp_dirs::removed_at_end(
        std::env::temp_dir().join(format!("ohl-structure-editor-{tag}-{}", std::process::id())),
    );
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("type-02.ohls");
    std::fs::copy(&from, &path).unwrap();
    let mut values = LineValues::default();
    for (label, set) in [("A1", 1), ("A11", 11)] {
        values.points.push(LinePoint {
            label: label.into(),
            sets: vec![set],
            phases: vec![],
            ..LinePoint::default()
        });
        for (case, t) in [(LEFT, 3000.0), (RIGHT, -3000.0)] {
            for (q, v) in [
                (LineQuantity::Transverse, t),
                (LineQuantity::Longitudinal, 100.0),
                (LineQuantity::Vertical, 6000.0),
            ] {
                values.values.push(LineValue {
                    case: case.into(),
                    point: Some(label.into()),
                    set: None,
                    quantity: q,
                    value: v,
                });
            }
        }
    }
    values.structure_wind = [(LEFT, Direction::Right), (RIGHT, Direction::Left)]
        .map(|(case, towards)| CaseWind {
            case: case.into(),
            pressure: 500.0,
            factor: 1.0,
            towards,
            origin: String::new(),
            from_deg: None,
        })
        .to_vec();
    let at = line_values_path(&path, "T2");
    let mut v = PlacedValues::pending("T2", "test line", "type-02", "");
    v.note = None;
    v.cases = vec![LEFT.into(), RIGHT.into()];
    v.values = values;
    v.save(&at).unwrap();
    (path, at)
}

fn harness(path: &Path, values: &Path) -> Harness<'static, StructureApp> {
    let gpu = ohl_render::headless_device().is_ok();
    assert!(
        gpu || ohl_core::env::var_os("OHL_REQUIRE_GPU_TESTS").is_none(),
        "no GPU"
    );
    let mut builder = Harness::builder().with_size(egui::vec2(1400.0, 950.0));
    if gpu {
        builder = builder.wgpu();
    }
    let (path, values) = (path.to_path_buf(), values.to_path_buf());
    let mut h = builder.build_eframe(move |cc| {
        let mut app = StructureApp::new(cc.wgpu_render_state.clone());
        app.loads.placed = Some("T2".into());
        app.line_values = Some(values.clone());
        app.open(&path);
        app
    });
    h.run();
    h
}

/// Saves the window as `name` in `OHL_RENDER_PNG` (a GPU rendering).
fn shot(h: &mut Harness<'static, StructureApp>, name: &str) {
    if ohl_render::headless_device().is_ok()
        && let Some(dir) = ohl_core::env::var_os("OHL_RENDER_PNG")
    {
        let image = h.render().unwrap();
        image.save(Path::new(&dir).join(name)).unwrap();
    }
}

fn last_case(h: &Harness<'static, StructureApp>) -> ohl_structure_loads::LoadCaseRecipe {
    let f = h.state().file.as_ref().unwrap();
    ohl_structure_loads::StructureLoadCases::from_structure(f.structure())
        .unwrap()
        .pop()
        .unwrap()
}

/// A case added, its line forces added (the first line result), a point
/// unticked (its forces left out, the menu still open), each one undo
/// step; Mirror wind makes the case of the other side.
#[test]
fn line_forces_are_added_a_point_unticked_and_the_wind_mirrored() {
    let (path, at) = placed("parts");
    let mut h = harness(&path, &at);
    menu(&mut h, "Loads", "Load case editor");
    press(&mut h, "+ Case");
    press(&mut h, "Add line forces");
    let c = last_case(&h);
    assert_eq!(c.name, "case 1");
    assert_eq!(c.line.len(), 1);
    assert_eq!(c.line[0].result, LEFT);
    assert_eq!(
        h.state().file.as_ref().unwrap().undo_name(),
        Some("add line forces of case 1")
    );
    // The shares of the spans' pull have their columns (empty: 100).
    h.get_by_label("Back %");
    h.get_by_label("Ahead %");
    assert_eq!((c.line[0].back, c.line[0].ahead), (None, None));
    // The sentence and the rows.
    h.get_by_label_contains(
        "storm — wind from the left: vertical × 1.0, transverse × 1.0, longitudinal × 1.0 at \
         every point",
    );
    let f = h.state().file.clone().unwrap();
    h.state_mut().loads.refresh(&f);
    let row = |h: &Harness<'static, StructureApp>, label: &str| {
        h.state()
            .loads
            .table()
            .rows
            .iter()
            .find(|r| r.case == "case 1" && r.load == Some(1001) && r.label == label)
            .cloned()
            .unwrap()
    };
    let a11 = row(&h, "A11");
    assert_eq!(
        (a11.force, a11.source),
        ([3000.0, 100.0, 6000.0], Source::Line)
    );
    assert!(
        h.state()
            .file
            .as_ref()
            .unwrap()
            .text()
            .contains("version = 8")
    );

    // A11 unticked: its line forces left out; the menu stays open.
    press(&mut h, "Points (0 off)");
    press(&mut h, "A11 · set 11");
    assert_eq!(last_case(&h).line[0].off, ["A11"]);
    h.get_by_label("A1 · set 1");
    let f = h.state().file.clone().unwrap();
    h.state_mut().loads.refresh(&f);
    let a11 = row(&h, "A11");
    assert_eq!(a11.force, [0.0; 3]);
    assert!(a11.note.starts_with("off"), "{}", a11.note);
    assert_eq!(
        h.state().file.as_ref().unwrap().undo_name(),
        Some("A11's line forces off of case 1")
    );
    h.get_by_label_contains("(without A11)");
    // Closed with a click outside it.
    h.key_press(egui::Key::Escape);
    h.run();

    // Mirror wind: the case from the right, one undo step.
    let before = h.state().file.as_ref().unwrap().text();
    press(&mut h, "Mirror wind");
    let m = last_case(&h);
    assert_eq!(m.name, "case 1 (mirrored)");
    assert_eq!(m.line[0].result, RIGHT);
    assert_eq!(m.line[0].off, ["A11"]);
    h.state_mut().undo();
    h.run();
    assert_eq!(h.state().file.as_ref().unwrap().text(), before);
    std::fs::remove_dir_all(path.parent().unwrap()).ok();
}

/// Add ice starts with glaze ice's density, the weather cases' when none
/// is given (help review question 36; before, 1 kg/m³, so a case left at
/// it carried almost no ice); a stored density below 100 kg/m³ is kept
/// as it is and said, in the load table's row and the run's notes naming
/// the case.
#[test]
fn add_ice_starts_with_glaze_ice() {
    let (path, at) = placed("ice");
    let mut h = harness(&path, &at);
    menu(&mut h, "Loads", "Load case editor");
    press(&mut h, "+ Case");
    press(&mut h, "Add ice");
    let c = last_case(&h);
    let ice = &c.structure.as_ref().unwrap().ice[0];
    assert_eq!(ice.thickness, Some(0.01));
    assert_eq!(ice.density, Some(ohl_structure_link::ICE_START_DENSITY));
    assert_eq!(ohl_structure_link::ICE_START_DENSITY, 913.0);
    assert!(ice.density_warning().is_none());
    // A stored 1 kg/m³ (a file of before): kept, said.
    let mut old = ice.clone();
    old.density = Some(1.0);
    let why = old.density_warning().unwrap();
    assert!(
        why.starts_with("NOT ON THE SAFE SIDE: ice density 1 kg/m³, below 100 kg/m³"),
        "{why}"
    );
    std::fs::remove_dir_all(path.parent().unwrap()).ok();
}

/// The example's case of the two parts mirrored from the menu's case:
/// its name, line result and body wind turned to the right.
#[test]
fn mirror_wind_turns_the_body_wind_too() {
    let (path, at) = placed("mirror");
    let mut h = harness(&path, &at);
    menu(&mut h, "Loads", "Load case editor");
    let k = h
        .state()
        .loads
        .recipes()
        .unwrap()
        .iter()
        .position(|c| c.name == "high wind, from the left")
        .unwrap();
    h.state_mut().loads.recipe = k;
    h.run();
    shot(&mut h, "load-case-editor.png");
    press(&mut h, "Mirror wind");
    // The line here sends no "high wind": the window says it first.
    assert!(h.state().mirror_window.is_some());
    press(&mut h, "Add the mirrored case");
    let m = last_case(&h);
    assert_eq!(m.name, "high wind, from the right");
    assert_eq!(m.line[0].result, "high wind — wind from the right");
    let w = &m.structure.as_ref().unwrap().wind[0];
    assert_eq!(w.from, ohl_structure_loads::WindFrom::Right);
    assert_eq!(
        w.pressure_of.as_deref(),
        Some("high wind — wind from the right")
    );
    // Mirrored again: the name is there already, nothing added.
    let n = h.state().loads.recipes().unwrap().len();
    let k = h
        .state()
        .loads
        .recipes()
        .unwrap()
        .iter()
        .position(|c| c.name == "high wind, from the left")
        .unwrap();
    h.state_mut().loads.recipe = k;
    h.run();
    press(&mut h, "Mirror wind");
    press(&mut h, "Add the mirrored case");
    assert_eq!(h.state().loads.recipes().unwrap().len(), n);
    assert!(h.state().message.as_ref().unwrap().1);
    std::fs::remove_dir_all(path.parent().unwrap()).ok();
}

/// A case with loads across the line: the Mirror wind window lists them,
/// ticked; the wires' pull at an angle unticked stays, the wind on the
/// wires turns; Escape adds nothing; a line result without its other side
/// is said with the mark.
#[test]
fn mirror_wind_asks_which_loads_turn() {
    use ohl_structure_loads::{Direction, LineForces, PointLoad};
    let (path, at) = placed("mirror-across");
    let mut h = harness(&path, &at);
    menu(&mut h, "Loads", "Load case editor");
    press(&mut h, "+ Case");
    let mut c = last_case(&h);
    let point = |value: f64, set: u32| PointLoad {
        value,
        direction: Direction::Right,
        points: None,
        sets: vec![set],
        phases: Vec::new(),
        note: String::new(),
    };
    c.line.push(LineForces::new("high wind"));
    c.structure = Some(ohl_structure_loads::OwnLoads {
        point: vec![point(9000.0, 1), point(4000.0, 2)],
        ..Default::default()
    });
    let n = h.state().loads.recipes().unwrap().len();
    h.state_mut().mirror_case(&c);
    h.run();
    h.get_by_label("9 kN to the right at the points of set 1");
    h.get_by_label_contains("here the line case \"high wind\"");
    crate::tool_window_tests::window_shot(&mut h, "Mirror wind", "mirror-wind");
    h.key_press(egui::Key::Escape);
    h.run();
    assert!(h.state().mirror_window.is_none());
    assert_eq!(h.state().loads.recipes().unwrap().len(), n);
    // Again, set 2's load not of the wind.
    h.state_mut().mirror_case(&c);
    h.run();
    press(&mut h, "4 kN to the right at the points of set 2");
    press(&mut h, "Add the mirrored case");
    let m = last_case(&h);
    assert_eq!(m.name, "case 1 (mirrored)");
    let d: Vec<Direction> = m
        .structure
        .as_ref()
        .unwrap()
        .point
        .iter()
        .map(|p| p.direction)
        .collect();
    assert_eq!(d, [Direction::Left, Direction::Right]);
    assert!(m.description.contains("kept as it was, not of the wind"));
    assert!(m.description.contains("NOT ON THE SAFE SIDE"));
    assert!(h.state().message.as_ref().unwrap().1);
    std::fs::remove_dir_all(path.parent().unwrap()).ok();
}

/// An extra case taking the line forces of a case the line does not send
/// (2026-11-15: the weather cases once sent on their own are gone; here
/// the example's case on "high wind — wind from the left", the line
/// sending only the invented storm cases): said in the status block in
/// the warning colour, NOT ON THE SAFE SIDE, naming the cases sent —
/// never run silently without them.
#[test]
fn a_case_on_a_line_case_not_sent_is_said() {
    let (path, at) = placed("unsent");
    let mut h = harness(&path, &at);
    menu(&mut h, "Loads", "Load case editor");
    let said = h.state().loads.unsent_line_forces();
    assert_eq!(said.len(), 1, "{said:?}");
    assert!(
        said[0].starts_with("Case high wind, from the left takes the line forces of \"high wind — wind from the left\"")
            && said[0].contains("NOT ON THE SAFE SIDE")
            && said[0].contains(LEFT),
        "{}",
        said[0]
    );
    let status = h.state().loads.line_status();
    assert!(
        status
            .iter()
            .any(|(t, tone)| *t == said[0] && *tone == crate::load_cases_tab::Tone::Warn)
    );
    // (Its short line; a click opens the whole text.)
    assert!(
        h.query_by_label_contains("which the line does not send")
            .is_none()
    );
    h.get_by_label_contains("⏵ Not on the safe side: a load case takes line forces the line")
        .click();
    h.run();
    h.get_by_label_contains("which the line does not send");
    std::fs::remove_dir_all(path.parent().unwrap()).ok();
}
