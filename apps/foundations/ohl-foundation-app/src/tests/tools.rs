// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The tools a foundation is built with in the drawings, used with the
//! pointer as in the window.

use egui::{Event, Key, Modifiers, PointerButton, Pos2, Vec2, vec2};

use super::*;

fn button(h: &mut Harness<'static, FoundationsApp>, pos: Pos2, pressed: bool) {
    h.event(Event::PointerButton {
        pos,
        button: PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    });
    h.run_steps(2);
}

fn go(h: &mut Harness<'static, FoundationsApp>, to: Pos2) {
    h.event(Event::PointerMoved(to));
    h.run_steps(2);
}

/// The button pressed at `from` and drawn `by` px away, still down.
fn draw(h: &mut Harness<'static, FoundationsApp>, from: Pos2, by: Vec2) {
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
fn click_at(h: &mut Harness<'static, FoundationsApp>, pos: Pos2) {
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
fn handle(h: &mut Harness<'static, FoundationsApp>, name: &str, section: bool) -> Pos2 {
    let at = |h: &Harness<'static, FoundationsApp>| h.state().panel.handle_at(name, section);
    let first = at(h).unwrap_or_else(|| panic!("no handle {name:?}"));
    // (Those of the foot nearest to the pointer are shown.)
    go(h, first);
    at(h).unwrap()
}

/// A length typed in a field, m.
fn metres(h: &Harness<'static, FoundationsApp>, label: &str) -> f64 {
    let text = says(h, label, 0);
    let number = text.strip_suffix(" m").unwrap_or_else(|| panic!("{text}"));
    number.parse().unwrap()
}

fn key(h: &mut Harness<'static, FoundationsApp>, modifiers: Modifiers, key: Key) {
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
