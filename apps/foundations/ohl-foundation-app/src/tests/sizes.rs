// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The three usual foundations of a pylon and the block of a pole: every size
//! changed in the table and dragged in the 3D view, one by one, and the type
//! itself in both places.

use egui::{Key, Modifiers, vec2};
use ohl_foundation_ui::TYPE;

use super::steel::problems;
use super::tools::{draw, go, handle, metres};
use super::*;

/// A size: its field in the table, its square in the 3D view, and what is
/// typed for it, m.
type Size = (&'static str, &'static str, f64);

const CHIMNEY: [Size; 2] = [
    ("Its side", "Side of the chimney", 0.9),
    ("Above ground", "Above ground", 0.5),
];
const BEAMS: [Size; 5] = [
    ("Width of a beam", "Width of a beam", 2.8),
    ("Its height", "Height of a beam", 1.25),
    ("Its underside", "Underside of the beams", 3.3),
    ("Corner across the line", "Corner across the line", 3.1),
    ("Corner along the line", "Corner along the line", 3.2),
];
const OF_PAD: [Size; 4] = [
    ("Pad across the line", "Pad across the line", 3.1),
    ("Pad along the line", "Pad along the line", 3.0),
    ("Height of the pad", "Height of the pad", 0.9),
    ("Depth", "Depth", 2.7),
];
const BLOCK: [Size; 4] = [
    ("Across the line", "Across the line", 2.6),
    ("Along the line", "Along the line", 2.7),
    ("Depth", "Depth", 2.9),
    ("Above ground", "Above ground", 0.4),
];

/// Each of `sizes` of `name` typed, then dragged, then as it was.
fn each_of(structure: &str, name: &str, sizes: &[Size], half: f64) {
    let dir = folder(&format!("sizes-{name}"));
    let mut h = open(&dir.join(structure));
    pick(&mut h, PICK, name);
    edit(&mut h, 0);
    let corner =
        |h: &Harness<'static, FoundationsApp>| h.query_all_by_label("Wider corner").count();
    if corner(&h) > 0 {
        click(&mut h, "Wider corner");
    }
    look_at_the_feet(&mut h, half);
    for (field, square, wanted) in sizes {
        let before = metres(&h, field);
        typed(&mut h, field, 0, &format!("{wanted} m"));
        assert!((metres(&h, field) - wanted).abs() < 1e-9, "{name}: {field}");
        assert!(!has(&h, "Cannot be: "), "{name}: {field}");
        let drawn = h.state_mut().foundation_drawn().is_some();
        assert!(drawn, "{name}: {field}");
        // Dragged from there, whichever way it goes on the screen.
        if ohl_render::headless_device().is_ok() {
            let moved = [
                vec2(30.0, 0.0),
                vec2(0.0, 30.0),
                vec2(0.0, -30.0),
                vec2(-30.0, 0.0),
            ]
            .into_iter()
            .any(|by| {
                let at = handle(&mut h, square, false);
                draw(&mut h, at, by);
                let there = metres(&h, field);
                key_up(&mut h, at + by);
                let changed = (there - wanted).abs() > 0.04;
                assert!((metres(&h, field) - there).abs() < 1e-9, "it stays");
                if changed {
                    super::tools::key(&mut h, Modifiers::COMMAND, Key::Z);
                }
                changed
            });
            assert!(moved, "{name}: {square} cannot be dragged");
            assert!((metres(&h, field) - wanted).abs() < 1e-9, "one step back");
        }
        super::tools::key(&mut h, Modifiers::COMMAND, Key::Z);
        assert!((metres(&h, field) - before).abs() < 1e-9, "{name}: {field}");
    }
}

fn key_up(h: &mut Harness<'static, FoundationsApp>, at: egui::Pos2) {
    super::tools::button(h, at, false);
    go(h, at);
}

#[test]
fn every_size_of_a_pad_typed_and_dragged() {
    let sizes = [&OF_PAD[..], &CHIMNEY].concat();
    each_of("tutorial-pylon.ohls", "pad-footing", &sizes, 3.0);
}

#[test]
fn every_size_of_feet_tied_two_by_two_typed_and_dragged() {
    let sizes = [&BEAMS[..], &CHIMNEY].concat();
    each_of("tutorial-pylon.ohls", "paired-feet", &sizes, 3.0);
}

#[test]
fn every_size_of_all_four_tied_typed_and_dragged() {
    let sizes = [&BEAMS[..], &CHIMNEY].concat();
    each_of("tutorial-pylon.ohls", "closed-frame", &sizes, 3.0);
}

#[test]
fn every_size_of_a_block_typed_and_dragged() {
    each_of("tutorial-pole.ohls", "block", &BLOCK, 2.0);
}

/// A field typed in and not left follows a drag (which is no click), and
/// Escape takes back the drag, not what was typed.
#[test]
fn a_field_typed_in_follows_the_drag() {
    const WIDTH: &str = "Pad across the line";
    if ohl_render::headless_device().is_err() {
        eprintln!("skipping: no GPU");
        return;
    }
    let mut h = open(&folder("typed-dragged").join("tutorial-pylon.ohls"));
    pick(&mut h, PICK, "pad-footing");
    edit(&mut h, 0);
    look_at_the_feet(&mut h, 3.0);
    typed(&mut h, WIDTH, 0, "3.1 m");
    let at = handle(&mut h, WIDTH, false);
    draw(&mut h, at, vec2(30.0, 0.0));
    assert!((metres(&h, WIDTH) - 3.1).abs() > 0.1, "the field follows");
    super::tools::key(&mut h, Modifiers::NONE, Key::Escape);
    assert_eq!(says(&h, WIDTH, 0), "3.1 m");
    key_up(&mut h, at + vec2(30.0, 0.0));
    assert_eq!(says(&h, WIDTH, 0), "3.1 m");
    super::tools::key(&mut h, Modifiers::COMMAND, Key::Z);
    assert_eq!(says(&h, WIDTH, 0), "2.8 m");
}

/// Which feet are tied, on the page and over the 3D view: the sizes stay, and
/// each is one step.
#[test]
fn the_type_is_changed_in_both_places() {
    let dir = folder("types");
    let mut h = open(&dir.join("tutorial-pylon.ohls"));
    pick(&mut h, PICK, "pad-footing");
    edit(&mut h, 0);
    typed(&mut h, "Height of the pad", 0, "0.9");
    choose(&mut h, TYPE, "Feet tied two by two, across the line");
    for (field, m) in [
        ("Width of a beam", 2.8),
        ("Its height", 0.9),
        ("Its underside", 2.5),
        ("Its side", 0.6),
    ] {
        assert!((metres(&h, field) - m).abs() < 1e-9, "{field}");
    }
    assert!(!is_ticked(&h, "Wider corner"));
    typed(&mut h, "Its underside", 0, "3");
    // Over the 3D view.
    let over = |h: &mut Harness<'static, FoundationsApp>, to: &str| {
        h.query_all_by_role_and_label(egui::accesskit::Role::Button, TYPE)
            .next()
            .unwrap()
            .click();
        h.run_steps(4);
        last(h, to).click();
        h.run_steps(4);
    };
    over(&mut h, "All four feet tied");
    assert!((metres(&h, "Its underside") - 3.0).abs() < 1e-9);
    over(&mut h, "One footing for each foot");
    assert!((metres(&h, "Depth") - 3.0).abs() < 1e-9);
    assert!((metres(&h, "Height of the pad") - 0.9).abs() < 1e-9);
    assert!(!has(&h, "Beams from foot to foot"));
    // Back step by step.
    super::tools::key(&mut h, Modifiers::COMMAND, Key::Z);
    assert!(has(&h, "Beams from foot to foot"));
    for _ in 0..4 {
        super::tools::key(&mut h, Modifiers::COMMAND, Key::Z);
    }
    assert!(is_disabled(&h, "Undo"));
    let text = std::fs::read_to_string(dir.join(PAD)).unwrap();
    assert!(problems(&text).is_empty());
}
