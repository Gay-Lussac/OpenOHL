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

pub(super) fn problems(text: &str) -> Vec<String> {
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
    h.get_by_label("Add: Bars of the pad").scroll_to_me();
    h.run_steps(4);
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
    last(&h, ohl_ui::notes::OPEN_ALL).scroll_to_me();
    h.run_steps(4);
    click(&mut h, ohl_ui::notes::OPEN_ALL);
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
    typed(&mut h, "Upright bars", 0, "12");
    assert!(!has(&h, "Cannot be: "));
    typed(&mut h, "Cover", 0, "12");
    assert!(has(
        &h,
        "less than the diameter of the upright bar it covers, 20 mm"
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
    assert!(has(&h, "12 \u{d7} upright bar: \u{d8} 20 mm"));
    screen_shot(&mut h, "foundation-steel-section");
    h.state_mut().show(Panel::View3d);
    // An upper bar less, and two of them meet the uprights beside the middle
    // of two sides: four under each foot.
    typed(&mut h, "Number", 0, "14");
    assert!(has(&h, "Steel inside: 16 clashes"));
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
    assert!(!has(&h, "12 \u{d7} upright bar: \u{d8} 20 mm"));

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

/// Clicks the row of the method `what` in a table of what is inside.
fn click_row(h: &mut Harness<'static, FoundationsApp>, what: &str) {
    let find = |h: &Harness<'static, FoundationsApp>| {
        let of = h.query_all_by_label(what).next().unwrap();
        of.scroll_to_me();
        of.rect().center().y
    };
    // (Rows out of sight are not drawn: from the top of the answer down.)
    let wheel = |h: &mut Harness<'static, FoundationsApp>, by: f32| {
        h.event(egui::Event::PointerMoved(egui::pos2(300.0, 860.0)));
        h.event(egui::Event::MouseWheel {
            unit: egui::MouseWheelUnit::Point,
            delta: egui::vec2(0.0, by),
            phase: egui::TouchPhase::Move,
            modifiers: egui::Modifiers::NONE,
        });
        h.run_steps(8);
    };
    if h.query_all_by_label(what).next().is_none() {
        wheel(h, 1e5);
    }
    for _ in 0..80 {
        if h.query_all_by_label(what).next().is_some() {
            break;
        }
        wheel(h, -40.0);
    }
    find(h);
    h.run_steps(4);
    let y = find(h);
    // The row's first cell: the only one on its height that can be clicked.
    (h.query_all_by_label_contains("foot ")
        .chain(h.query_all_by_label("the frame")))
    .find(|n| (n.rect().center().y - y).abs() < 4.0)
    .unwrap()
    .click();
    h.run_steps(6);
}

/// What holds the leg after a run: a table of its own, the piece that takes
/// the most marked by a click, the steel drawn for it, the same in the
/// report. The outcome stays the one of the ground.
#[test]
fn how_the_leg_is_held_is_said_and_marked() {
    if !with_wind() {
        return;
    }
    let dir = folder("hold");
    let mut h = open(&dir.join("tutorial-pylon.ohls"));
    pick(&mut h, PICK, "pad-with-stub");
    pick(&mut h, PICK, "gravel");
    look_at_the_feet(&mut h, 0.5);
    h.state_mut().panel.show_steel(false);
    run(&mut h);
    assert!(has(&h, "How the leg is held in the concrete"));
    assert!(has(&h, "Calculated, no design code"));
    assert!(has(&h, "Every foot: 16"));
    let what = "Pulled: the stub's cleats and plate";
    click_row(&mut h, what);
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

/// What the chimney's and the pad's bars take: a second table, its bars marked
/// in both drawings, its forces along it in the report.
#[test]
fn what_the_concrete_and_its_bars_take_is_said_and_marked() {
    if !with_wind() {
        return;
    }
    let dir = folder("steel-sections");
    let mut h = open(&dir.join("tutorial-pylon.ohls"));
    pick(&mut h, PICK, "pad-with-stub");
    pick(&mut h, PICK, "gravel");
    look_at_the_feet(&mut h, 0.5);
    run(&mut h);
    assert!(has(&h, "What the concrete and its bars take"));
    assert!(has(&h, "Every foot: 44"));
    click_row(&mut h, "Chimney: its upright bars");
    assert!(has(&h, "largest pull of an upright bar"));
    click_row(&mut h, "Pad: its upper bars");
    screen_shot(&mut h, "foundation-sections");
    click(&mut h, "Section");
    click(&mut h, "Along the line");
    screen_shot(&mut h, "foundation-sections-section");
    // The bond its bars need at their ends, the bar that needs the most marked.
    h.state_mut().show(Panel::View3d);
    h.state_mut().show(Panel::Foundation);
    h.run_steps(3);
    click_row(&mut h, "Chimney: its bars held in the pad");
    assert!(has(&h, "bond needed along the straight part beyond"));
    h.get_by_label_contains("bond needed along all of it")
        .scroll_to_me();
    h.run_steps(4);
    screen_shot(&mut h, "foundation-ends");
    let report = h.state().panel.report().unwrap();
    for said in ["The forces along it", "compared with nothing"] {
        assert!(report.contains(said), "{said}");
    }
    assert!(!report.contains("the strength of the pad"));
}

/// Laps given for the pad's bars: the bond they need is a row of its own, the
/// bar is marked, the quantities count them, and it says that no design code
/// has judged it.
#[test]
fn the_laps_along_the_bars_are_said_and_marked() {
    if !with_wind() {
        return;
    }
    let dir = folder("laps");
    let file = dir.join("Foundations/pad-with-stub.ohlfo");
    let text = std::fs::read_to_string(&file).unwrap();
    let with = (text.replace("version = 2", "version = 4")).replace(
        "[footing.pad_bars]",
        "[footing.pad_bars]\npiece = \"2 m\"\npiece_lap = \"600 mm\"",
    );
    assert_ne!(text, with);
    std::fs::write(&file, with).unwrap();
    let mut h = open(&dir.join("tutorial-pylon.ohls"));
    pick(&mut h, PICK, "pad-with-stub");
    pick(&mut h, PICK, "gravel");
    look_at_the_feet(&mut h, 0.5);
    run(&mut h);
    click_row(&mut h, "Pad: its lower bars along their laps");
    assert!(has(&h, "bond needed along the lap"));
    h.get_by_label_contains("the lap of its pieces")
        .scroll_to_me();
    h.run_steps(4);
    screen_shot(&mut h, "foundation-laps");
    let report = h.state().panel.report().unwrap();
    for said in [
        "along their laps",
        "no design code has judged it",
        "lap in each",
    ] {
        assert!(report.contains(said), "{said}");
    }
    assert!(!report.contains("nothing is said of laps"));
}

/// The bars of the beams that tie four footings: in the same table, of no
/// foot, and marked where they are pulled most.
#[test]
fn the_bars_of_tie_beams_are_said_and_marked() {
    if !with_wind() {
        return;
    }
    let dir = folder("sections-beams");
    let mut h = open(&dir.join("tutorial-pylon.ohls"));
    pick(&mut h, PICK, "tie-beams-with-bars");
    pick(&mut h, PICK, "gravel");
    edit(&mut h, 0);
    // Two beams meet in each chimney, the bars of one over the other's.
    assert!(!has(&h, "clashes"));
    click(&mut h, "Calculation");
    look_at_the_feet(&mut h, 0.6);
    run(&mut h);
    click_row(&mut h, "Beams: their bars");
    assert!(has(&h, "largest pull of a bar"));
    screen_shot(&mut h, "foundation-sections-beams");
}

/// A pole on anchor bolts whose plate opens on one side: without the moduli no
/// answer, with them one.
#[test]
fn a_plate_that_opens_asks_for_the_moduli() {
    if !with_wind() {
        return;
    }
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
    // Its bars and links by the ground beside it.
    click_row(&mut h, "Block: shear");
    assert!(has(&h, "largest shear force in it"));
    click_row(&mut h, "Block: its bars held in it");
    screen_shot(&mut h, "foundation-block-shear");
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
    assert!(!before.contains("strength") && !before.contains("bond"));
    typed(&mut h, "Bond counted on", 0, "0.1");
    typed(&mut h, "Modulus of elasticity", 0, "31");
    typed(&mut h, "Modulus of elasticity", 1, "205");
    typed(&mut h, "Compressive strength", 0, "25");
    let text = written(&mut h, &dir);
    for said in [
        "bond = \"0.1 MPa\"",
        "elasticity = \"31 GPa\"",
        "elasticity = \"205 GPa\"",
        "strength = \"25 MPa\"",
    ] {
        assert!(text.contains(said), "{said} in {text}");
    }
    assert!(problems(&text).is_empty());
    // Strengths for a design code, as they are typed.
    typed(&mut h, "Largest aggregate", 0, "32");
    typed(&mut h, "Yield strength of the bolts", 0, "640");
    typed(&mut h, "Tensile strength of the bolts", 0, "800");
    typed(&mut h, "Yield strength", 1, "500");
    let text = written(&mut h, &dir);
    for said in [
        "largest_aggregate = \"32 mm\"",
        "bolt_yield_strength = \"640 MPa\"",
        "bolt_tensile_strength = \"800 MPa\"",
    ] {
        assert!(text.contains(said), "{said} in {text}");
    }
    let bars = text.split("[footing.chimney_bars]").nth(1).unwrap();
    assert!(bars.contains("yield_strength = \"500 MPa\""), "{text}");
    assert!(problems(&text).is_empty());
    typed(&mut h, "Compressive strength", 0, "-25");
    assert!(has(&h, "Cannot be: "));
}

/// A design code judges the parts inside the concrete too, each by itself:
/// the row of its verdict marks the pieces it is of. One that does not says
/// which parts it leaves out.
#[test]
fn a_design_code_judges_what_is_inside() {
    let dir = folder("judged-inside");
    if !with_plugin(&dir) || !with_wind() {
        return;
    }
    let mut h = open(&dir.join("tutorial-pylon.ohls"));
    pick(&mut h, PICK, "pad-with-stub");
    pick(&mut h, PICK, "gravel");
    until(&mut h, "the plugin found", |h| {
        h.state().panel.checks().contains(&APART)
    });
    let judged_by = |h: &mut Harness<'static, FoundationsApp>, norm: &str| {
        h.state_mut().panel.pick_norm(Some(norm.into()));
        h.run_steps(2);
        run(h);
        h.state().panel.checked().unwrap().clone()
    };
    let c = judged_by(&mut h, APART);
    assert!(c.beside.is_empty(), "{:?}", c.beside);
    assert_eq!(c.inside.len(), 3);
    let of = |clause: &str| c.verdicts.iter().any(|v| v.clause == clause);
    assert!(of("E 7") && of("E 8") && of("E 10"));
    assert!(!has(&h, "not judged by this code"));
    // The worst of the second foot is of a bar of its chimney: it is marked.
    h.state_mut().panel.show_steel(false);
    h.query_all_by_label(&foot_there(&h, "body-L0-2"))
        .next()
        .unwrap()
        .click();
    h.run_steps(4);
    assert_eq!(h.state().panel.steel_shown(), Some(true), "drawn for it");
    h.get_by_label_contains("Every clause: ").click();
    h.run_steps(4);
    look_at_the_feet(&mut h, 2.0);
    screen_shot(&mut h, "foundation-judged-inside");
    let c = judged_by(&mut h, "foundation-check-example/example-whole");
    assert_eq!(c.beside.len(), 3, "{:?}", c.beside);
    assert!(has(
        &h,
        "not judged by this code: the leg's hold in the concrete"
    ));
    // Another foundation: the beams with the others.
    pick(&mut h, "pad-with-stub", "tie-beams-with-bars");
    let c = judged_by(&mut h, APART);
    assert!(
        c.inside
            .iter()
            .any(|p| p == "the beams between the footings")
    );
}

/// A hook, the radius of the bends and starter bars, typed and written; a hook
/// without its radius is said and not drawn.
#[test]
fn the_ends_of_bars_are_typed() {
    let dir = folder("ends");
    let mut h = open(&dir.join("tutorial-pylon.ohls"));
    pick(&mut h, PICK, "pad-with-stub");
    edit(&mut h, 0);
    typed(&mut h, "Bent end at the top", 0, "150");
    typed(&mut h, "Radius of the bends", 0, "50");
    typed(&mut h, "Starter bars, up beside them", 0, "900");
    let text = written(&mut h, &dir);
    for said in [
        "head = \"150 mm\"",
        "bend_radius = \"50 mm\"",
        "lap = \"900 mm\"",
    ] {
        assert!(text.contains(said), "{said} in {text}");
    }
    assert!(problems(&text).is_empty());
    h.get_by_label_contains("Quantities, all 4 feet together")
        .scroll_to_me();
    h.run_steps(4);
    assert!(has(&h, "starter bar"));
}

/// Where a foundation is made the three usual ones of a pylon come first. Two
/// of them as they are seen: feet tied two by two, and all four tied, with
/// bars and without a clash.
#[test]
fn the_three_usual_ones_of_a_pylon() {
    let dir = folder("three");
    let mut h = open(&dir.join("tutorial-pylon.ohls"));
    new(&mut h, 0);
    let tops = [
        "One footing for each foot",
        "Feet tied two by two",
        "All four feet tied",
        "Pads tied by beams",
    ]
    .map(|label| h.get_by_label(label).rect().top());
    assert!(tops.is_sorted(), "{tops:?}");
    screen_shot(&mut h, "foundation-usual-list");

    let mut h = open(&dir.join("tutorial-pylon.ohls"));
    pick(&mut h, PICK, "paired-feet");
    edit(&mut h, 0);
    assert!(!has(&h, "Cannot be: "));
    look_at_the_feet(&mut h, 3.0);
    screen_shot(&mut h, "foundation-usual-pairs");

    let mut h = open(&dir.join("tutorial-pylon.ohls"));
    pick(&mut h, PICK, "closed-frame-with-bars");
    edit(&mut h, 0);
    assert!(has(&h, "Steel inside: no clash found"));
    look_at_the_feet(&mut h, 2.0);
    screen_shot(&mut h, "foundation-usual-frame");
}

/// The corner of a closed frame bends about its chimney by what its beams
/// bring, and their bars are its bars.
#[test]
fn the_corner_of_a_frame_has_the_bars_of_its_beams() {
    if !with_wind() {
        return;
    }
    let dir = folder("corner");
    let mut h = open(&dir.join("tutorial-pylon.ohls"));
    pick(&mut h, PICK, "closed-frame-with-bars");
    pick(&mut h, PICK, "gravel");
    look_at_the_feet(&mut h, 1.0);
    run(&mut h);
    click_row(&mut h, "Corner: its lower bars");
    assert!(!has(&h, "Pad: "));
    assert!(has(&h, "largest pull of a lower bar"));
    assert!(has(&h, "pull in it by the beams"));
    // Marked in the 3D view as a bar of a beam.
    assert!(h.state().panel.beams_bars_marked() > 0);
    screen_shot(&mut h, "foundation-usual-corner");
}

/// A foundation of beams on its page: the beams first, then the chimney, and
/// the corner as wide, as high and as deep as they, until it is made wider.
#[test]
fn a_foundation_of_beams_begins_with_its_beams() {
    const WIDTH: &str = "Width of a beam";
    const WIDER: &str = "Wider corner";
    const ACROSS: &str = "Corner across the line";
    let dir = folder("beams-first");
    let mut h = open(&dir.join("tutorial-pylon.ohls"));
    pick(&mut h, PICK, "paired-feet");
    edit(&mut h, 0);
    let tops = [
        "Beams from foot to foot",
        "Its underside",
        "Chimney and corner on each foot",
        "Its side",
        WIDER,
    ]
    .map(|label| (h.query_all_by_label(label).next()).map(|n| n.rect().top()));
    assert!(
        tops.iter().all(Option::is_some) && tops.is_sorted(),
        "{tops:?}"
    );
    let pads = [
        "Pad under each leg",
        "Pad across the line",
        "Height of the pad",
    ];
    assert!(!pads.iter().any(|p| has(&h, p)) && !has(&h, ACROSS));
    assert!(!is_ticked(&h, WIDER));
    look_at_the_feet(&mut h, 3.0);
    screen_shot(&mut h, "foundation-usual-measures");
    let mut all = open(&dir.join("tutorial-pylon.ohls"));
    pick(&mut all, PICK, "closed-frame");
    edit(&mut all, 0);
    assert!(has(&all, "Beams from foot to foot") && !has(&all, "Pad under each leg"));
    assert!(!is_ticked(&all, WIDER));
    look_at_the_feet(&mut all, 3.0);
    screen_shot(&mut all, "foundation-usual-measures-frame");

    // The beam is typed once.
    typed(&mut h, WIDTH, 0, "2.8");
    typed(&mut h, "Its height", 0, "1.2");
    typed(&mut h, "Its underside", 0, "3.2");
    let as_wide = written(&mut h, &dir);
    for (key, v) in [
        ("width", "2.8 m"),
        ("length", "2.8 m"),
        ("pad_height", "1.2 m"),
        ("depth", "3.2 m"),
    ] {
        assert!(
            as_wide.contains(&format!("\n{key} = \"{v}\"")),
            "{key}: {as_wide}"
        );
    }
    assert!(problems(&as_wide).is_empty() && !has(&h, "Cannot be: "));

    // A wider corner has its own sides, and the file says so when it is
    // opened again.
    click(&mut h, WIDER);
    assert!(is_ticked(&h, WIDER));
    typed(&mut h, ACROSS, 0, "3.2");
    screen_shot(&mut h, "foundation-usual-wider");
    let wider = written(&mut h, &dir);
    assert!(wider.contains("\nwidth = \"3.2 m\"") && wider.contains("\nlength = \"2.8 m\""));
    std::fs::write(dir.join("Foundations/wider.ohlfo"), &wider).unwrap();
    let mut h = open(&dir.join("tutorial-pylon.ohls"));
    pick(&mut h, PICK, "wider");
    edit(&mut h, 0);
    assert!(is_ticked(&h, WIDER) && has(&h, "Beams from foot to foot"));
    assert_eq!(says(&h, ACROSS, 0), "3.2 m");
    // Taken back in one step: as wide as the beam again.
    click(&mut h, WIDER);
    assert!(!is_ticked(&h, WIDER) && !has(&h, ACROSS));
    assert!(!written(&mut h, &dir).contains("\nwidth = \"3.2 m\""));

    // Pads with beams between them stay pads.
    let mut h = open(&dir.join("tutorial-pylon.ohls"));
    pick(&mut h, PICK, "pad-with-tie-beams");
    edit(&mut h, 0);
    assert!(has(&h, "Pad under each leg") && !has(&h, WIDER));
}
