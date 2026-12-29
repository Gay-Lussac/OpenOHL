// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The tools a foundation is built with in the drawings, used with the
//! pointer as in the window.

use egui::{Event, Key, Modifiers, PointerButton, Pos2, Vec2, vec2};

use super::*;

pub(super) fn button(h: &mut Harness<'static, FoundationsApp>, pos: Pos2, pressed: bool) {
    h.event(Event::PointerButton {
        pos,
        button: PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    });
    h.run_steps(2);
}

pub(super) fn go(h: &mut Harness<'static, FoundationsApp>, to: Pos2) {
    h.event(Event::PointerMoved(to));
    h.run_steps(2);
}

/// The button pressed at `from` and drawn `by` px away, still down.
pub(super) fn draw(h: &mut Harness<'static, FoundationsApp>, from: Pos2, by: Vec2) {
    go(h, from);
    button(h, from, true);
    for k in 1..=4_u8 {
        go(h, from + by * (f32::from(k) / 4.0));
    }
}

fn drag(h: &mut Harness<'static, FoundationsApp>, from: Pos2, by: Vec2) {
    draw(h, from, by);
    button(h, from + by, false);
}

/// (Quick: held for long it is no click.)
pub(super) fn click_at(h: &mut Harness<'static, FoundationsApp>, pos: Pos2) {
    go(h, pos);
    for pressed in [true, false] {
        h.event(Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        });
    }
    h.run_steps(4);
}

/// Where the handle of `name` is, the pointer near it.
pub(super) fn handle(h: &mut Harness<'static, FoundationsApp>, name: &str, section: bool) -> Pos2 {
    let at = |h: &Harness<'static, FoundationsApp>| h.state().panel.handle_at(name, section);
    let first = at(h).unwrap_or_else(|| panic!("no handle {name:?}"));
    // (Those of the foot nearest to the pointer are shown.)
    go(h, first);
    at(h).unwrap()
}

/// A length typed in a field, m.
pub(super) fn metres(h: &Harness<'static, FoundationsApp>, label: &str) -> f64 {
    let text = says(h, label, 0);
    let number = text.strip_suffix(" m").unwrap_or_else(|| panic!("{text}"));
    number.parse().unwrap()
}

pub(super) fn key(h: &mut Harness<'static, FoundationsApp>, modifiers: Modifiers, key: Key) {
    h.key_press_modifiers(modifiers, key);
    h.run_steps(3);
}

/// The page Measures of the example `foundation` under the tutorial's pylon,
/// the 3D view at its feet; none: no GPU here.
fn measures(tag: &str, foundation: &str) -> Option<Harness<'static, FoundationsApp>> {
    if ohl_render::headless_device().is_err() {
        eprintln!("skipping: no GPU");
        return None;
    }
    let dir = folder(tag);
    let mut h = open(&dir.join("tutorial-pylon.ohls"));
    pick(&mut h, PICK, foundation);
    look_at_the_feet(&mut h, 2.5);
    assert!(
        h.state().panel.handle_at("Depth", false).is_none(),
        "nothing is dragged where the calculation is read"
    );
    edit(&mut h, 0);
    Some(h)
}

/// A side dragged in the 3D view: in steps, both views and the field follow,
/// one step to undo, Escape takes it back; elsewhere a drag turns the view.
#[test]
fn a_size_is_dragged_in_the_3d_view() {
    const WIDTH: &str = "Pad across the line";
    let Some(mut h) = measures("drag", "pad-footing") else {
        return;
    };
    // (The foot in front, whose outer side is seen.)
    go(&mut h, egui::pos2(1065.0, 690.0));
    let at = handle(&mut h, WIDTH, false);
    let by = vec2(-25.0, 14.0);
    draw(&mut h, at, by);
    screen_shot(&mut h, "foundation-drag");
    let there = metres(&h, WIDTH);
    assert!((there - 2.8).abs() > 0.1, "{there}");
    assert!(
        ((there * 20.0).round() / 20.0 - there).abs() < 1e-9,
        "{there}"
    );
    // The handle is under the pointer, to half a step of the whole side.
    let now = h.state().panel.handle_at(WIDTH, false).unwrap();
    assert!(now.distance(at) > 5.0);
    button(&mut h, at + by, false);
    assert!(!has(&h, "Cannot be"));
    let other = metres(&h, "Pad along the line");
    assert!((other - 2.8).abs() < 1e-9, "the other side stays");
    // One step back, and forth.
    key(&mut h, Modifiers::COMMAND, Key::Z);
    assert_eq!(says(&h, WIDTH, 0), "2.8 m");
    assert!(is_disabled(&h, "Undo"), "one drag is one step");
    key(&mut h, Modifiers::COMMAND | Modifiers::SHIFT, Key::Z);
    assert!((metres(&h, WIDTH) - there).abs() < 1e-9);
    // Escape: as if it had not been.
    let at = handle(&mut h, WIDTH, false);
    draw(&mut h, at, vec2(-30.0, 0.0));
    assert!((metres(&h, WIDTH) - there).abs() > 0.05);
    key(&mut h, Modifiers::NONE, Key::Escape);
    go(&mut h, at + vec2(-60.0, 0.0));
    button(&mut h, at + vec2(-60.0, 0.0), false);
    assert!((metres(&h, WIDTH) - there).abs() < 1e-9);
    // Beside the handles the view turns and nothing changes.
    let at = handle(&mut h, "Depth", false);
    drag(&mut h, at + vec2(90.0, 120.0), vec2(60.0, 0.0));
    let turned = h.state().panel.handle_at("Depth", false).unwrap();
    assert!(turned.distance(at) > 1.0, "the view turned");
    assert!((metres(&h, WIDTH) - there).abs() < 1e-9);
    assert_eq!(says(&h, "Depth", 0), "2.5 m");
}

/// A click on a handle opens a field there: the exact value, in the unit
/// typed; what cannot be is refused with why; Escape writes nothing.
#[test]
fn a_size_is_typed_where_it_stands() {
    const FIELD: &str = "Depth, exact";
    let Some(mut h) = measures("exact", "pad-footing") else {
        return;
    };
    let at = handle(&mut h, "Depth", false);
    click_at(&mut h, at);
    assert_eq!(says(&h, FIELD, 0), "2.5 m");
    screen_shot(&mut h, "foundation-exact");
    let write = |h: &mut Harness<'static, FoundationsApp>, text: &str, end: Key| {
        h.event(Event::Text(text.to_owned()));
        h.run_steps(2);
        key(h, Modifiers::NONE, end);
    };
    // (What stood there is typed over.)
    write(&mut h, "2137 mm", Key::Enter);
    assert_eq!(says(&h, "Depth", 0), "2137 mm");
    assert!(!has(&h, FIELD));
    let at = handle(&mut h, "Depth", false);
    click_at(&mut h, at);
    write(&mut h, "0.2 m", Key::Enter);
    assert!(has(&h, FIELD), "it stays open, with why");
    assert_eq!(says(&h, "Depth", 0), "2137 mm");
    key(&mut h, Modifiers::NONE, Key::Escape);
    assert!(!has(&h, FIELD));
    key(&mut h, Modifiers::COMMAND, Key::Z);
    assert_eq!(says(&h, "Depth", 0), "2.5 m");
    assert!(is_disabled(&h, "Undo"));
}

/// The same in the Section: the drawing stands still while it is dragged, a
/// drag stops at what cannot be, Alt goes without steps.
#[test]
fn a_size_is_dragged_in_the_section() {
    let dir = folder("drag-section");
    let mut h = open(&dir.join("tutorial-pylon.ohls"));
    pick(&mut h, PICK, "pad-on-micropiles");
    pick(&mut h, PICK, "clay-over-gravel");
    click(&mut h, "Section");
    h.state_mut().show(Panel::Foundation);
    h.run_steps(3);
    edit(&mut h, 0);
    let (width, depth) = (metres(&h, "Pad across the line"), metres(&h, "Depth"));
    let at = handle(&mut h, "Depth", true);
    let side = h.state().panel.handle_at("Pad across the line", true);
    draw(&mut h, at, vec2(0.0, 25.0));
    let deeper = metres(&h, "Depth");
    assert!(deeper > depth, "{deeper}");
    // Its handle went along with the pointer, the scale as it was.
    let now = h.state().panel.handle_at("Depth", true).unwrap();
    let px = (now.y - at.y) / 25.0;
    assert!((0.6..1.4).contains(&px), "{px}");
    let beside = h.state().panel.handle_at("Pad across the line", true);
    assert!((side.unwrap().x - beside.unwrap().x).abs() < 0.5);
    screen_shot(&mut h, "foundation-drag-section");
    // Up into the pad: it stops where it is as deep as high, and says so.
    go(&mut h, at - vec2(0.0, 600.0));
    let least = metres(&h, "Depth");
    let high = metres(&h, "Height of the pad");
    assert!(
        least < depth && least - high < 0.051,
        "{least}, {high} m high"
    );
    assert!(!has(&h, "Cannot be: "));
    button(&mut h, at - vec2(0.0, 600.0), false);
    key(&mut h, Modifiers::COMMAND, Key::Z);
    assert!((metres(&h, "Depth") - depth).abs() < 1e-9);
    // Without steps.
    let at = handle(&mut h, "Pad across the line", true);
    draw(&mut h, at, vec2(17.0, 0.0));
    let wide = metres(&h, "Pad across the line");
    assert!((wide - width).abs() > 0.01);
    h.event(Event::ModifiersChanged(Modifiers::ALT));
    h.event(Event::PointerMoved(at + vec2(18.0, 0.0)));
    h.run_steps(2);
    let fine = metres(&h, "Pad across the line");
    h.event(Event::ModifiersChanged(Modifiers::NONE));
    let steps = (fine * 1000.0).round() / 1000.0;
    assert!((steps - fine).abs() < 1e-9, "{fine}: to the mm");
    button(&mut h, at + vec2(18.0, 0.0), false);
    // A pile's length, along the pile.
    let long = metres(&h, "Length");
    let at = handle(&mut h, "Length of the piles", true);
    drag(&mut h, at, vec2(0.0, -20.0));
    assert!(metres(&h, "Length") < long);
}

const ADD: &str = "Add a foundation\u{2026}";

/// A pad under each leg made from nothing in the 3D view: seen before it is
/// there, its measures by clicks and typed, one step once added; nothing is
/// run, and nothing is lost unasked.
#[test]
fn a_foundation_is_added_under_the_feet() {
    if ohl_render::headless_device().is_err() {
        eprintln!("skipping: no GPU");
        return;
    }
    const WIDTH: &str = "Pad across the line";
    let dir = folder("add");
    let mut h = open(&dir.join("tutorial-pylon.ohls"));
    click(&mut h, ADD);
    assert!(h.state().panel.is_adding());
    assert!(is_disabled(&h, "Block") && !is_disabled(&h, "One footing for each foot"));
    assert!(is_disabled(&h, "Add") && has(&h, "Next: Pad across the line. "));
    // Drawn from the start, and it goes with the pointer.
    let drawn = |h: &mut Harness<'static, FoundationsApp>| h.state_mut().foundation_drawn();
    let first = drawn(&mut h).expect("a ghost");
    go(&mut h, egui::pos2(930.0, 560.0));
    assert_ne!(drawn(&mut h), Some(first));
    assert_eq!(says(&h, WIDTH, 0), "", "nothing is set before the click");
    click_at(&mut h, egui::pos2(930.0, 560.0));
    let wide = metres(&h, WIDTH);
    assert!(wide > 0.0 && ((wide * 20.0).round() / 20.0 - wide).abs() < 1e-9);
    assert!(has(&h, "Next: Pad along the line. "));
    typed(&mut h, WIDTH, 0, "2.4");
    typed(&mut h, "Pad along the line", 0, "2.2");
    assert!(has(&h, "Next: Depth. "));
    go(&mut h, egui::pos2(960.0, 640.0));
    screen_shot(&mut h, "foundation-add");
    click_at(&mut h, egui::pos2(960.0, 640.0));
    assert!(metres(&h, "Depth") > 0.0);
    typed(&mut h, "Depth", 0, "2");
    typed(&mut h, "Height of the pad", 0, "3");
    typed(&mut h, "Its side", 0, "0.6");
    assert!(is_disabled(&h, "Add"), "a pad higher than it lies deep");
    typed(&mut h, "Height of the pad", 0, "0.5");
    assert!(!is_disabled(&h, "Add"));
    // Nothing of it is there yet.
    assert!(has(&h, "Pick a foundation first"));
    click(&mut h, "Add");
    assert!(!h.state().panel.is_adding() && !h.state().panel.running());
    assert!(has(&h, "Still needed: Id, "), "what it needs is asked for");
    assert_eq!(says(&h, WIDTH, 0), "2.4 m");
    let there = drawn(&mut h);
    assert!(there.is_some(), "seen though it is not whole yet");
    look_at_the_feet(&mut h, 3.0);
    screen_shot(&mut h, "foundation-added");
    key(&mut h, Modifiers::COMMAND, Key::Z);
    assert_eq!(says(&h, WIDTH, 0), "");
    assert!(is_disabled(&h, "Undo"), "all of it was one step");
    key(&mut h, Modifiers::COMMAND | Modifiers::SHIFT, Key::Z);
    assert_eq!(drawn(&mut h), there);

    // Another one: Escape leaves all as it was, Add asks for what is not
    // saved first.
    let slab = "Slab under all legs";
    click(&mut h, ADD);
    click(&mut h, slab);
    key(&mut h, Modifiers::NONE, Key::Escape);
    assert!(!h.state().panel.is_adding());
    assert_eq!(drawn(&mut h), there);
    click(&mut h, ADD);
    click(&mut h, slab);
    // (The window's fields are drawn after the page's.)
    for (label, text) in [
        ("Pad across the line", "9"),
        ("Pad along the line", "9"),
        ("Depth", "1.5"),
        ("Height of the pad", "0.6"),
        ("Its side", "0.7"),
    ] {
        typed(&mut h, label, 1, text);
    }
    key(&mut h, Modifiers::NONE, Key::Enter);
    assert!(has(&h, "Changes not saved"));
    click(&mut h, "Don't save");
    assert!(!h.state().panel.is_adding());
    assert_eq!(says(&h, "Pad across the line", 0), "9 m");
}

/// Under a structure with one foot: the pole itself, as thick as it is.
#[test]
fn a_pole_is_set_in_the_ground() {
    if ohl_render::headless_device().is_err() {
        eprintln!("skipping: no GPU");
        return;
    }
    let dir = folder("add-pole");
    let mut h = open(&dir.join("tutorial-pole.ohls"));
    click(&mut h, ADD);
    assert!(is_disabled(&h, "Slab under all legs") && !is_disabled(&h, "Block"));
    assert!(has(&h, "Next: Depth. "));
    typed(&mut h, "Depth", 0, "2.2");
    screen_shot(&mut h, "foundation-add-pole");
    key(&mut h, Modifiers::NONE, Key::Enter);
    assert_eq!(says(&h, "Depth", 0), "2.2 m");
    assert!(has(&h, "Still needed: Id"));
    assert!(h.state_mut().foundation_drawn().is_some());
}

const COPY: &str = "Start from a copy\u{2026}";

/// Another foundation taken as the beginning of a new one: seen before, under
/// an id nobody has, in no file, one step to undo; the other one's file is not
/// touched.
#[test]
fn a_foundation_begins_as_a_copy() {
    let dir = folder("copy");
    let from = dir.join("Foundations/pad-with-stub.ohlfo");
    let before = std::fs::read(&from).unwrap();
    let mut h = open(&dir.join("tutorial-pylon.ohls"));
    new(&mut h, 0);
    click(&mut h, COPY);
    assert!(h.state().panel.is_copying());
    // What cannot stand under four feet is not offered; the rest is found by
    // what it is called.
    assert!(is_disabled(&h, "block") && !is_disabled(&h, "pad-footing"));
    typed(&mut h, "Find", 0, "cleats and bars");
    assert!(h.query_all_by_label("pad-footing").next().is_none());
    assert!(is_disabled(&h, "Copy"));
    assert!(h.state_mut().foundation_drawn().is_none());
    click(&mut h, "pad-with-stub");
    if ohl_render::headless_device().is_ok() {
        assert!(h.state_mut().foundation_drawn().is_some(), "a ghost");
    }
    typed(&mut h, "Id of the copy", 0, "pad-2.8");
    assert!(is_disabled(&h, "Copy"));
    assert!(has(&h, "pad-2.8 is the id of pad-footing already"));
    typed(&mut h, "Find", 0, "");
    typed(&mut h, "Id of the copy", 0, "S12-pad");
    assert!(!is_disabled(&h, "Copy"));
    look_at_the_feet(&mut h, 2.5);
    screen_shot(&mut h, "foundation-copy");
    click(&mut h, "Copy");
    assert!(!h.state().panel.is_copying() && !h.state().panel.running());
    assert!(has(&h, "A copy of pad-with-stub, in no file yet"));
    assert_eq!(says(&h, "Id", 0), "S12-pad");
    assert_eq!(says(&h, "Drawing or record", 0), "copy of pad-2.8-stub");
    assert_eq!(says(&h, "Pad across the line", 0), "2.8 m");
    typed(&mut h, "Pad across the line", 0, "3");
    let to = dir.join("Foundations/S12-pad.ohlfo");
    h.state_mut().panel.save_page_as(to.clone());
    h.run_steps(4);
    let text = std::fs::read_to_string(&to).unwrap();
    assert!(steel::problems(&text).is_empty(), "{text}");
    assert_eq!(std::fs::read(&from).unwrap(), before);
    // Escape: nothing taken. Changes not saved are asked about first.
    typed(&mut h, "Pad across the line", 0, "3.1");
    click(&mut h, "Calculation");
    new(&mut h, 0);
    click(&mut h, COPY);
    click(&mut h, "pad-footing");
    typed(&mut h, "Id of the copy", 0, "another");
    key(&mut h, Modifiers::NONE, Key::Enter);
    assert!(has(&h, "Changes not saved"));
    click(&mut h, "Cancel");
    assert!(h.state().panel.is_copying());
    key(&mut h, Modifiers::NONE, Key::Escape);
    assert!(!h.state().panel.is_copying());
    edit(&mut h, 0);
    assert_eq!(says(&h, "Id", 0), "S12-pad");
}

const PILES: &str = "Add micropiles\u{2026}";

/// Micropiles in a row and in a ring by clicks on the pad's plan: seen before
/// they are there, none of their values proposed, one step to undo.
#[test]
fn micropiles_are_set_on_the_plan() {
    let dir = folder("piles");
    let mut h = open(&dir.join("tutorial-pylon.ohls"));
    pick(&mut h, PICK, "pad-footing");
    edit(&mut h, 0);
    h.get_by_label(PILES).scroll_to_me();
    h.run_steps(3);
    click(&mut h, PILES);
    assert!(h.state().panel.is_piling() && is_disabled(&h, "Add"));
    let on = |h: &Harness<'static, FoundationsApp>, at| h.state().panel.plan_at(at).unwrap();
    // The pointer has the next head; only a click sets it.
    let p = on(&h, [1.0, 1.0]);
    go(&mut h, p);
    assert_eq!(says(&h, "First head", 0), "");
    click_at(&mut h, p);
    assert_eq!(says(&h, "First head", 0), "1 m, 1 m");
    let p = on(&h, [1.0, -1.0]);
    click_at(&mut h, p);
    assert_eq!(says(&h, "Last head", 0), "1 m, -1 m");
    assert!(has(&h, "Still needed: Number"));
    typed(&mut h, "Number", 0, "3");
    typed(&mut h, "Leans by", 0, "10");
    typed(&mut h, "Leans towards", 0, "90 deg");
    assert!(has(&h, "3 piles under each pad, 1 m from middle to middle"));
    assert!(has(&h, "Still needed: Length") && is_disabled(&h, "Add"));
    typed(&mut h, "Length", 0, "8 m");
    typed(&mut h, "Diameter of the hole", 0, "150 mm");
    assert!(!is_disabled(&h, "Add"));
    assert!(has(
        &h,
        "Asked for on the page Measures: Bond length, Diameter of the bar"
    ));
    if ohl_render::headless_device().is_ok() {
        assert!(h.state_mut().foundation_drawn().is_some(), "a ghost");
    }
    let file = dir.join("Foundations/pad-footing.ohlfo");
    let before = std::fs::read(&file).unwrap();
    click(&mut h, "Add");
    assert!(!h.state().panel.is_piling() && !h.state().panel.running());
    assert_eq!(says(&h, "Leans towards", 0), "90 deg");
    assert_eq!(says(&h, "Heads", 0), "1 m, 1 m; 1 m, 0 m; 1 m, -1 m");
    assert_eq!(says(&h, "Bond length", 0), "", "still needed");
    typed(&mut h, "Bond length", 0, "5 m");
    typed(&mut h, "Diameter of the bar", 0, "40 mm");
    typed(&mut h, "Yield strength of the bar", 0, "500 MPa");
    // A ring round the chimney, each leaning outwards, the rest as the row.
    h.get_by_label(PILES).scroll_to_me();
    h.run_steps(3);
    click(&mut h, PILES);
    click(&mut h, "In a ring");
    let p = on(&h, [0.0, 0.7]);
    click_at(&mut h, p);
    assert_eq!(says(&h, "Radius", 0), "0.7 m");
    typed(&mut h, "Number", 0, "6");
    // (The first is that of the row there is, on the page.)
    typed(&mut h, "Leans by", 1, "15");
    click(&mut h, "each away from the pad's middle");
    choose(&mut h, "Values of", "row 1");
    // The strengths and the casing are asked for here, once for all rows. (The
    // first of each is that of the row there is, on the page.)
    assert_eq!(says(&h, "Yield strength of the bar", 1), "500 MPa");
    typed(&mut h, "Strength of the grout", 1, "25 MPa");
    assert!(!is_disabled(&h, "Add"));
    assert!(has(&h, "6 rows: one for each way they lean"));
    look_at_the_feet(&mut h, 2.5);
    screen_shot(&mut h, "foundation-piles");
    key(&mut h, Modifiers::NONE, Key::Enter);
    assert!(!h.state().panel.is_piling());
    let to = dir.join("Foundations/piled.ohlfo");
    h.state_mut().panel.save_page_as(to.clone());
    h.run_steps(4);
    let text = std::fs::read_to_string(&to).unwrap();
    let f = ohl_foundation_model::foundation::FoundationType::parse(&text).unwrap();
    let piles = f.footing.unwrap().piles;
    assert_eq!(piles.len(), 7);
    assert!(piles.iter().all(|p| p.bar_yield.is_some()));
    let grout = piles.iter().filter(|p| p.grout_strength.is_some()).count();
    assert_eq!(grout, 6, "the new ones");
    assert_eq!(std::fs::read(&file).unwrap(), before);
    // Escape: nothing added.
    click(&mut h, PILES);
    typed(&mut h, "Number", 0, "4");
    key(&mut h, Modifiers::NONE, Key::Escape);
    assert!(!h.state().panel.is_piling());
    assert!(!has(&h, "Changes not saved"));
}

const BARS: &str = "Set bars\u{2026}";

/// Bars set by a click on a face: nothing proposed, several faces in one step,
/// drawn before they are written, and none of it left after Escape.
#[test]
fn bars_are_set_by_a_click_on_a_face() {
    if ohl_render::headless_device().is_err() {
        eprintln!("skipping: no GPU");
        return;
    }
    let dir = folder("bars-by-face");
    let mut h = open(&dir.join("tutorial-pylon.ohls"));
    pick(&mut h, PICK, "pad-footing");
    edit(&mut h, 0);
    look_at_the_feet(&mut h, 2.5);
    let on = handle(&mut h, "Pad across the line", false);
    let chimney = handle(&mut h, "Side of the chimney", false);
    click(&mut h, BARS);
    look_at_the_feet(&mut h, 2.5);
    assert!(h.state().panel.is_barring() && is_disabled(&h, "Apply"));
    assert!(has(&h, "Click a face first"));
    // The upper half of the pad's side.
    let before = h.state_mut().foundation_drawn();
    click_at(&mut h, on - vec2(0.0, 6.0));
    assert!(has(&h, "Next to the face") || has(&h, "Above, along the line"));
    assert!(has(&h, "Still needed: Cover"));
    typed(&mut h, "Cover", 0, "50");
    typed(&mut h, "Diameter", 0, "16");
    typed(&mut h, "Spacing", 0, "200");
    click(&mut h, "Across as along");
    assert!(!is_disabled(&h, "Apply"));
    // The chimney, in the same go.
    click_at(&mut h, chimney);
    typed(&mut h, "Cover", 0, "50");
    typed(&mut h, "Upright bars", 0, "12");
    typed(&mut h, "Their diameter", 0, "20");
    assert!(!is_disabled(&h, "Apply"));
    assert_ne!(h.state_mut().foundation_drawn(), before, "drawn inside");
    screen_shot(&mut h, "foundation-bars");
    let file = dir.join("Foundations/pad-footing.ohlfo");
    let was = std::fs::read(&file).unwrap();
    click(&mut h, "Apply");
    assert!(!h.state().panel.is_barring() && !h.state().panel.running());
    let to = dir.join("Foundations/barred.ohlfo");
    h.state_mut().panel.save_page_as(to.clone());
    h.run_steps(4);
    let text = std::fs::read_to_string(&to).unwrap();
    assert!(steel::problems(&text).is_empty(), "{text}");
    let f = ohl_foundation_model::foundation::FoundationType::parse(&text).unwrap();
    let f = f.footing.unwrap();
    let pad = f.pad_bars.unwrap();
    assert!(pad.above_along.is_some() && pad.above_across == pad.above_along);
    assert!(pad.below_along.is_none() && f.chimney_bars.is_some());
    assert_eq!(std::fs::read(&file).unwrap(), was);
    // Escape: nothing set.
    click(&mut h, BARS);
    click(&mut h, "Pad, below");
    assert!(has(&h, "It has bars already"));
    key(&mut h, Modifiers::NONE, Key::Escape);
    assert!(!h.state().panel.is_barring());
    let now = std::fs::read_to_string(&to).unwrap();
    assert!(now == text && !has(&h, "Below, along the line, "));
}

const HOLES: &str = "Set boreholes\u{2026}";

/// The two numbers of a place in a field.
fn place(h: &Harness<'static, FoundationsApp>, label: &str) -> [f64; 2] {
    let text = says(h, label, 0);
    let mut all = text.split(',').map(|v| v.trim().parse().unwrap());
    [all.next().unwrap(), all.next().unwrap()]
}

/// Boreholes set by clicks on the ground: the depths the layers had go into
/// the first one, nothing else is given, all of them one step; none of it
/// left after Escape.
#[test]
fn boreholes_are_set_on_the_ground() {
    if ohl_render::headless_device().is_err() {
        eprintln!("skipping: no GPU");
        return;
    }
    let dir = folder("holes");
    let mut h = open(&dir.join("tutorial-pylon.ohls"));
    click(&mut h, HOLES);
    assert!(!h.state().panel.is_boring());
    assert!(has(&h, "Boreholes go into a ground"));
    pick(&mut h, PICK, "pad-footing");
    pick(&mut h, PICK, "gravel");
    edit(&mut h, 1);
    click(&mut h, HOLES);
    assert!(h.state().panel.is_boring() && is_disabled(&h, "Apply"));
    assert!(has(&h, "Click on the ground first"));
    assert!(has(&h, "go into the first borehole"));
    click_at(&mut h, egui::pos2(760.0, 640.0));
    let at = place(&h, "Right, ahead, m, borehole 1");
    assert!(at[0] < -1.0 && at[1] < -1.0, "{at:?}");
    assert!(
        at.iter()
            .all(|v| (v * 20.0 - (v * 20.0).round()).abs() < 1e-6)
    );
    assert_eq!(says(&h, "Topsoil down to, borehole 1", 0), "0.3 m");
    assert_eq!(says(&h, "No water down to, borehole 1", 0), "4 m");
    assert_eq!(says(&h, "Name, borehole 1", 0), "");
    assert!(has(&h, "Still needed: Name, borehole 1"));
    // A click on it sets no other one there.
    click_at(&mut h, egui::pos2(760.0, 640.0));
    typed(&mut h, "Name, borehole 1", 0, "BH-1");
    typed(&mut h, "Silty gravel down to, borehole 1", 0, "8");
    assert!(!is_disabled(&h, "Apply"));
    click_at(&mut h, egui::pos2(900.0, 640.0));
    assert!(is_disabled(&h, "Apply"));
    let other = place(&h, "Right, ahead, m, borehole 2");
    assert!(other[0] > at[0] && other[1] < at[1], "{other:?}");
    typed(&mut h, "Name, borehole 2", 0, "BH-2");
    typed(&mut h, "Topsoil down to, borehole 2", 0, "0.5");
    typed(&mut h, "Silty gravel down to, borehole 2", 0, "7.5");
    typed(&mut h, "Groundwater at, borehole 2", 0, "3.8");
    assert!(!is_disabled(&h, "Apply"));
    go(&mut h, egui::pos2(720.0, 480.0));
    screen_shot(&mut h, "foundation-holes");
    let file = dir.join("Foundations/gravel.ohlgr");
    let was = std::fs::read(&file).unwrap();
    click(&mut h, "Apply");
    assert!(!h.state().panel.is_boring() && !h.state().panel.running());
    assert_eq!(std::fs::read(&file).unwrap(), was, "not before Save");
    let to = dir.join("Foundations/bored.ohlgr");
    h.state_mut().panel.save_page_as(to.clone());
    h.run_steps(4);
    let text = std::fs::read_to_string(&to).unwrap();
    assert!(text.contains("# Ground of a level site"), "{text}");
    let g = ohl_foundation_model::ground::GroundProfile::parse(&text).unwrap();
    assert_eq!(g.boreholes_at().unwrap(), [at, other]);
    assert!(g.boreholes.iter().all(|b| b.surface.is_none()));
    key(&mut h, Modifiers::COMMAND, Key::Z);
    assert!(is_disabled(&h, "Undo"), "all of them one step");
    key(&mut h, Modifiers::COMMAND | Modifiers::SHIFT, Key::Z);
    // Escape: nothing set.
    click(&mut h, HOLES);
    click_at(&mut h, egui::pos2(850.0, 700.0));
    assert!(says(&h, "Name, borehole 3", 0).is_empty());
    key(&mut h, Modifiers::NONE, Key::Escape);
    assert!(!h.state().panel.is_boring() && !has(&h, "Changes not saved"));
}

/// On the line's terrain, by coordinates: the place clicked is the one the
/// calculation has the borehole at.
#[test]
fn boreholes_are_set_on_the_lines_terrain() {
    use ohl_structure_loads::{PlacedFoundation, PlacedTerrain};
    if ohl_render::headless_device().is_err() {
        eprintln!("skipping: no GPU");
        return;
    }
    let (at, dir) = at_t2("holes-on-line");
    let mut v = values_of(20_000.0);
    // (A bank ahead, 3 m high, 6 to 10 m from the structure.)
    let bank = |[_, y]: [f64; 2]| Some(((y - 6.0) / 4.0).clamp(0.0, 1.0) * 3.0);
    v.foundation = Some(PlacedFoundation {
        foundation_type: Some("pad-2.8".into()),
        ground: Some("boreholes".into()),
        confirmed: false,
        at: [2_600_030.0, 1_200_040.0, 480.0],
        crs: Some("EPSG:2056".into()),
        surface: None,
        right_deg: Some(-30.0),
        terrain: Some(PlacedTerrain::new(1.0, 40, &[1.0; 81 * 81], bank)),
    });
    write(&v, at.line_values.as_ref().unwrap());
    // (A ground with layers and no depth yet.)
    let ground = dir.join("Foundations/boreholes.ohlgr");
    let text = std::fs::read_to_string(&ground).unwrap();
    let (layers, _) = text.split_once("[[borehole]]").unwrap();
    std::fs::write(&ground, layers).unwrap();
    let mut h = open_at(at);
    until(&mut h, "picked", |h| {
        boxes(h).iter().any(|b| b == "boreholes")
    });
    click(&mut h, HOLES);
    click(&mut h, "by coordinates");
    let on = egui::pos2(900.0, 400.0);
    go(&mut h, on);
    screen_shot(&mut h, "foundation-holes-line");
    click_at(&mut h, on);
    typed(&mut h, "Name, borehole 1", 0, "BH-1");
    typed(&mut h, "Gravel down to, borehole 1", 0, "9");
    let place = place(&h, "East, north, m, borehole 1");
    assert!((place[0] - 2_600_030.0).hypot(place[1] - 1_200_040.0) < 45.0);
    assert!(!is_disabled(&h, "Apply"));
    click(&mut h, "Apply");
    let to = dir.join("Foundations/bored.ohlgr");
    h.state_mut().panel.save_page_as(to.clone());
    h.run_steps(4);
    let text = std::fs::read_to_string(&to).unwrap();
    assert!(
        text.contains(&format!("position = [{:?}, {:?}]", place[0], place[1])),
        "{text}"
    );
}

/// A layer's underside dragged in the Section: at a borehole and in a ground
/// without them; on a step, one step to undo, marked in the file; only on
/// the page of the ground.
#[test]
fn a_layers_underside_is_dragged_in_the_section() {
    const AT_B2: &str = "Loam down to, borehole B2";
    let dir = folder("undersides");
    let mut h = open(&dir.join("tutorial-pylon.ohls"));
    pick(&mut h, PICK, "pad-footing");
    pick(&mut h, PICK, "boreholes");
    click(&mut h, "Section");
    // (The second borehole is within 5 m of its cut.)
    h.query_all_by_role(egui::accesskit::Role::ComboBox)
        .find(|n| n.value().is_some_and(|v| v.starts_with("Foot 1")))
        .unwrap()
        .click();
    h.run_steps(3);
    h.query_all_by_label_contains(": behind, ")
        .last()
        .unwrap()
        .click();
    h.run_steps(3);
    click(&mut h, ohl_foundation_ui::AS_WIDE);
    h.state_mut().show(Panel::Foundation);
    h.run_steps(3);
    assert!(h.state().panel.handle_at(AT_B2, true).is_none());
    edit(&mut h, 1);
    h.get_by_label("Remove the borehole").scroll_to_me();
    h.run_steps(3);
    let field = "Loam down to, borehole 2";
    assert_eq!(says(&h, field, 0), "1.4 m");
    let at = handle(&mut h, AT_B2, true);
    let by = vec2(0.0, 13.0);
    draw(&mut h, at, by);
    assert!(has(&h, "Drag depths in steps of"));
    screen_shot(&mut h, "foundation-undersides");
    let there = metres(&h, field);
    assert!(there > 1.6 && ((there * 20.0).round() / 20.0 - there).abs() < 1e-9);
    let now = h.state().panel.handle_at(AT_B2, true).unwrap();
    assert!((now.y - at.y - by.y).abs() < 6.0, "with the pointer");
    button(&mut h, at + by, false);
    let to = dir.join("Foundations/moved.ohlgr");
    h.state_mut().panel.save_page_as(to.clone());
    h.run_steps(4);
    let read = || {
        let text = std::fs::read_to_string(&to).unwrap();
        ohl_foundation_model::ground::GroundProfile::parse(&text).unwrap()
    };
    let g = read();
    assert!(g.boreholes[1].origin.unwrap().to_confirm());
    assert!(g.boreholes[0].origin.is_none(), "the others stay");
    // One step back; Escape as if it had not been; drawn back to where it was
    // it is no change.
    key(&mut h, Modifiers::COMMAND, Key::Z);
    assert_eq!(says(&h, field, 0), "1.4 m");
    assert!(is_disabled(&h, "Undo"), "one drag is one step");
    let at = handle(&mut h, AT_B2, true);
    draw(&mut h, at, vec2(0.0, 30.0));
    key(&mut h, Modifiers::NONE, Key::Escape);
    button(&mut h, at + vec2(0.0, 30.0), false);
    assert_eq!(says(&h, field, 0), "1.4 m");
    let at = handle(&mut h, AT_B2, true);
    draw(&mut h, at, vec2(0.0, 30.0));
    go(&mut h, at);
    button(&mut h, at, false);
    assert_eq!(says(&h, field, 0), "1.4 m");
    assert!(is_disabled(&h, "Undo"));
    // Not through the one below: as far as it can go.
    let at = handle(&mut h, AT_B2, true);
    draw(&mut h, at, vec2(0.0, 400.0));
    assert!(metres(&h, field) < 4.1);
    button(&mut h, at + vec2(0.0, 400.0), false);
    key(&mut h, Modifiers::COMMAND, Key::Z);
    assert!(!h.state().panel.running());
    // Without boreholes: the line itself, said behind the depth.
    let mut h = open(&dir.join("tutorial-pylon.ohls"));
    pick(&mut h, PICK, "pad-footing");
    pick(&mut h, PICK, "gravel");
    click(&mut h, "Section");
    h.state_mut().show(Panel::Foundation);
    h.run_steps(3);
    edit(&mut h, 1);
    let at = handle(&mut h, "Topsoil down to", true);
    drag(&mut h, at, vec2(0.0, 20.0));
    let to = dir.join("Foundations/deeper.ohlgr");
    h.state_mut().panel.save_page_as(to.clone());
    h.run_steps(4);
    let text = std::fs::read_to_string(&to).unwrap();
    assert!(
        text.contains("# dragged in the Section, to be confirmed"),
        "{text}"
    );
}
