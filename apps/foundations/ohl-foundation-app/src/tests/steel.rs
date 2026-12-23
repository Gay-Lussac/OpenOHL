// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The steel inside a foundation, defined, seen and counted as a user would.

use super::*;

const STUB: &str = "Foundations/pad-with-stub.ohlfo";

/// What the foundation being edited would be saved as.
fn written(h: &mut Harness<'static, FoundationsApp>, dir: &Path) -> String {
    let to = (0..)
        .map(|k| dir.join(format!("copy-{k}.ohlfo")))
        .find(|f| !f.exists())
        .unwrap();
    h.state_mut().panel.save_page_as(to.clone());
    h.run_steps(3);
    std::fs::read_to_string(to).unwrap()
}

fn problems(text: &str) -> Vec<String> {
    let f = ohl_foundation_model::foundation::FoundationType::parse(text).unwrap();
    f.problems().into_iter().map(|p| p.text).collect()
}

/// The bars of a pad added to a foundation of version 1: a layer, copied to
/// the others; the version follows, and taken away again the file is the one
/// of before.
#[test]
fn bars_are_defined_copied_and_taken_away() {
    let dir = folder("bars");
    let mut h = open(&dir.join("tutorial-pylon.ohls"));
    pick(&mut h, PICK, "pad-footing");
    edit(&mut h, 0);
    let before = std::fs::read_to_string(dir.join(PAD)).unwrap();
    assert!(before.contains("version = 1"));
    assert!(!has(&h, "Steel inside"), "nothing of it is there");
    click(&mut h, "Add: Bars of the pad");
    assert!(has(&h, "Steel inside: not enough given"));
    typed(&mut h, "Cover", 0, "50");
    click(&mut h, "Add: Below, along the line");
    typed(&mut h, "Diameter", 0, "14");
    typed(&mut h, "Spacing", 0, "150");
    click(&mut h, "Across as along");
    click(&mut h, "Above as below");
    assert!(!has(&h, "Across as along") && !has(&h, "Above as below"));
    let text = written(&mut h, &dir);
    assert!(text.contains("version = 2"));
    assert_eq!(text.matches("150 mm").count(), 4, "{text}");
    assert!(problems(&text).is_empty());
    assert!(has(&h, "Quantities, all 4 feet together"));
    // An older file says no density; added, it starts with the usual one.
    assert!(has(&h, "Not counted: weights where the density"));
    h.get_by_label("Add: Steel").scroll_to_me();
    h.run_steps(4);
    click(&mut h, "Add: Steel");
    assert!(!has(&h, "Not counted: weights where the density"));
    assert!(written(&mut h, &dir).contains("density = \"7850 kg/m3\""));
    click(&mut h, "Undo");
    // One step a click.
    click(&mut h, "Undo");
    assert_eq!(written(&mut h, &dir).matches("150 mm").count(), 2);
    for _ in 0..6 {
        click(&mut h, "Undo");
    }
    assert_eq!(written(&mut h, &dir), before);
}

/// Bars that do not fit, a cover under the bar's diameter, a clash: the first
/// refused at its field, the others said and calculated all the same.
#[test]
fn what_does_not_fit_is_said_at_its_field() {
    let dir = folder("steel-wrong");
    let mut h = open(&dir.join("tutorial-pylon.ohls"));
    pick(&mut h, PICK, "pad-with-stub");
    edit(&mut h, 0);
    typed(&mut h, "Length in the concrete", 0, "3000");
    assert!(has(&h, "Cannot be: "), "a stub longer than the concrete");
    click(&mut h, "Undo");
    typed(&mut h, "Upright bars", 0, "6");
    assert!(has(&h, "Cannot be: "), "six round a square");
    click(&mut h, "Undo");
    // An upper bar over each upright bar on the middle of a side.
    typed(&mut h, "Upright bars", 0, "4");
    typed(&mut h, "Upright bars", 0, "8");
    assert!(!has(&h, "Cannot be: "));
    typed(&mut h, "Cover", 0, "12");
    assert!(has(
        &h,
        "less than the diameter of the upright bar it covers, 16 mm"
    ));
}

/// The invented footing with all of it: drawn, in the Section, counted, in
/// the report.
#[test]
fn a_whole_footing_is_seen_and_counted() {
    let dir = folder("steel");
    let mut h = open(&dir.join("tutorial-pylon.ohls"));
    pick(&mut h, PICK, "pad-with-stub");
    pick(&mut h, PICK, "hillside");
    edit(&mut h, 0);
    h.get_by_label("Bars of the pad").scroll_to_me();
    look_at_the_feet(&mut h, 1.2);
    assert!(has(&h, "Steel inside: no clash found"));
    screen_shot(&mut h, "foundation-steel");
    click(&mut h, "Section");
    assert!(has(&h, "8 \u{d7} upright bar: \u{d8} 16 mm"));
    screen_shot(&mut h, "foundation-steel-section");
    h.state_mut().show(Panel::View3d);
    // An upper bar more, and the middle one meets the uprights on the middle
    // of two sides.
    typed(&mut h, "Number", 0, "15");
    assert!(has(&h, "Steel inside: 8 clashes"));
    assert!(has(&h, "Quantities, all 4 feet together"));
    h.get_by_label_contains("Quantities, all 4 feet together")
        .scroll_to_me();
    h.run_steps(4);
    for said in ["stub", "cleat", "upright bar", "lower bar along the line"] {
        assert!(has(&h, said), "{said}");
    }
    screen_shot(&mut h, "foundation-quantities");
    click(&mut h, "Undo");
    let whole = std::fs::read_to_string(dir.join(STUB)).unwrap();
    assert_eq!(written(&mut h, &dir), whole);
    click(&mut h, "Section");
    // Off here is off in the 3D view too.
    assert_eq!(h.state().panel.steel_shown(), Some(true));
    click(&mut h, "Steel inside");
    assert_eq!(h.state().panel.steel_shown(), Some(false));
    assert!(!has(&h, "8 \u{d7} upright bar: \u{d8} 16 mm"));

    h.state_mut().show(Panel::Foundation);
    h.run_steps(3);
    click(&mut h, "Calculation");
    run(&mut h);
    let report = h.state().panel.report().unwrap();
    for said in [
        "The steel inside and what the foundation takes",
        "Quantities, all 4 feet together",
        "Formwork",
    ] {
        assert!(report.contains(said), "{said}");
    }
}

/// A block under a pole on anchor bolts.
#[test]
fn a_block_with_anchor_bolts() {
    let dir = folder("steel-block");
    let mut h = open(&dir.join("tutorial-pole.ohls"));
    pick(&mut h, PICK, "block-with-anchor-bolts");
    pick(&mut h, PICK, "clay");
    edit(&mut h, 0);
    look_at_the_feet(&mut h, 1.6);
    screen_shot(&mut h, "foundation-steel-block");
    assert!(has(&h, "Steel inside: no clash found"));
    click(&mut h, "Section");
    assert!(has(&h, "12 \u{d7} anchor bolt"));
    screen_shot(&mut h, "foundation-steel-block-section");
}

/// What holds the leg after a run: a table of its own, the piece that takes
/// the most marked by a click, the steel drawn for it, the same in the
/// report. The outcome stays the one of the ground.
#[test]
fn how_the_leg_is_held_is_said_and_marked() {
    let dir = folder("hold");
    let mut h = open(&dir.join("tutorial-pylon.ohls"));
    pick(&mut h, PICK, "pad-with-stub");
    pick(&mut h, PICK, "gravel");
    look_at_the_feet(&mut h, 0.5);
    h.state_mut().panel.show_steel(false);
    run(&mut h);
    assert!(has(&h, "How the leg is held in the concrete"));
    assert!(has(&h, "Calculated, not checked"));
    assert!(has(&h, "Every foot: 16"));
    let what = "Pulled: the stub's cleats and plate";
    assert!(has(&h, what));
    h.get_by_label(what).scroll_to_me();
    h.run_steps(4);
    // The row's first cell: the only one on its height that can be clicked.
    let y = h.get_by_label(what).rect().center().y;
    let row = (h.query_all_by_label_contains("foot "))
        .find(|n| (n.rect().center().y - y).abs() < 4.0)
        .unwrap();
    row.click();
    h.run_steps(6);
    assert_eq!(h.state().panel.steel_shown(), Some(true), "drawn for it");
    assert!(has(&h, "largest force of a cleat"));
    screen_shot(&mut h, "foundation-hold");
    click(&mut h, "Section");
    screen_shot(&mut h, "foundation-hold-section");
    let report = h.state().panel.report().unwrap();
    for said in ["How the leg is held in the concrete", "cleat 1"] {
        assert!(report.contains(said), "{said}");
    }
}

/// A pole on anchor bolts whose plate opens on one side: without the moduli no
/// answer, with them one.
#[test]
fn a_plate_that_opens_asks_for_the_moduli() {
    let dir = folder("hold-block");
    let mut h = open(&dir.join("tutorial-pole.ohls"));
    pick(&mut h, PICK, "block-with-anchor-bolts");
    pick(&mut h, PICK, "clay");
    run(&mut h);
    assert!(has(&h, "no answer in"));
    let file = dir.join("Foundations/block-with-anchor-bolts.ohlfo");
    let text = std::fs::read_to_string(&file).unwrap();
    let with = (text.replace("[concrete]", "[concrete]\nelasticity = \"30 GPa\""))
        .replace("[steel]", "[steel]\nelasticity = \"200 GPa\"");
    std::fs::write(&file, with).unwrap();
    let mut h = open(&dir.join("tutorial-pole.ohls"));
    pick(&mut h, PICK, "block-with-anchor-bolts");
    pick(&mut h, PICK, "clay");
    run(&mut h);
    assert!(!has(&h, "no answer in"));
    assert!(has(&h, "largest pull in a bolt"));
    screen_shot(&mut h, "foundation-hold-block");
}

/// What the leg's hold is calculated with: typed, written, refused below 0,
/// and in no file that does not use it.
#[test]
fn the_values_for_the_hold_are_typed() {
    let dir = folder("hold-values");
    let mut h = open(&dir.join("tutorial-pylon.ohls"));
    pick(&mut h, PICK, "pad-with-stub");
    edit(&mut h, 0);
    let before = written(&mut h, &dir);
    assert!(!before.contains("elasticity") && !before.contains("bond"));
    typed(&mut h, "Bond counted on", 0, "0.1");
    typed(&mut h, "Modulus of elasticity", 0, "30");
    typed(&mut h, "Modulus of elasticity", 1, "200");
    typed(&mut h, "Compressive strength", 0, "25");
    let text = written(&mut h, &dir);
    for said in [
        "bond = \"0.1 MPa\"",
        "elasticity = \"30 GPa\"",
        "elasticity = \"200 GPa\"",
        "strength = \"25 MPa\"",
    ] {
        assert!(text.contains(said), "{said} in {text}");
    }
    assert!(problems(&text).is_empty());
    typed(&mut h, "Compressive strength", 0, "-25");
    assert!(has(&h, "Cannot be: "));
}
