// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The steel inside a foundation, defined as a user would.

use super::*;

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
    click(&mut h, "Add: Bars of the pad");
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
    // One step a click.
    click(&mut h, "Undo");
    assert_eq!(written(&mut h, &dir).matches("150 mm").count(), 2);
    for _ in 0..6 {
        click(&mut h, "Undo");
    }
    assert_eq!(written(&mut h, &dir), before);
}

/// Bars that do not fit, a stub longer than its concrete: refused at
/// the field.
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
}
