// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The library of foundation parts driven as a user would: an example taken
//! into an empty library and saved, a foundation that names entries with its
//! rows *Entry*, an own value beside an entry's, the values written in.

use super::*;

const NAMED: &str = "Foundations/pad-on-named-micropiles.ohlfo";

fn text(dir: &Path, file: &str) -> String {
    std::fs::read_to_string(dir.join(file)).unwrap()
}

#[test]
fn an_example_is_taken_into_an_empty_library() {
    let dir = folder("parts-empty");
    std::fs::remove_dir_all(dir.join("Foundations/FoundationParts")).unwrap();
    let mut h = open(&dir.join("tutorial-pylon.ohls"));
    h.state_mut().open_parts(&dir, None);
    h.run_steps(4);
    assert!(has(&h, "Pick an entry on the left") && has(&h, "none yet"));
    // The classes of the standard, of the plugin that comes with OpenOHL.
    assert!(has(&h, "Plugin sia263") && has(&h, "C30/37"));
    click(&mut h, "Solid bar 40 in a casing, hole 180 (invented)");
    assert!(has(&h, "Invented, an example"));
    click(&mut h, "Take into the library");
    assert!(has(&h, "No foundation in this folder names it") || has(&h, "Named by"));
    click(&mut h, "Save");
    let file = "FoundationParts/foundation-parts.ohlfparts";
    let saved = text(&dir, file);
    assert!(saved.contains("example-pile-180") && saved.contains("Taken from the"));
    assert!(has(&h, "Saved: foundation-parts.ohlfparts"));
    click(&mut h, "Take all 13");
    h.run_steps(4);
    assert_eq!(h.state().parts.unsaved(), ["foundation-parts.ohlfparts"]);
    click(&mut h, "Undo");
    click(&mut h, "Back");
    assert!(!h.state().parts_shown && has(&h, "Check by"));
}

#[test]
fn a_foundation_names_entries_and_takes_their_values_in() {
    let dir = folder("parts-named");
    let before = text(&dir, NAMED);
    let mut h = open(&dir.join("tutorial-pylon.ohls"));
    pick(&mut h, PICK, "pad-on-named-micropiles");
    edit(&mut h, 0);
    let last_library = |h: &mut Harness<'static, FoundationsApp>| {
        last(h, "Library\u{2026}").scroll_to_me();
        h.run_steps(4);
    };
    last_library(&mut h);
    screen_shot(&mut h, "foundation-entry");
    // The entry it names, in the library.
    click(&mut h, "Library\u{2026}");
    assert!(h.state().parts_shown);
    assert!(has(&h, "Named by pad-on-named-micropiles"));
    let dir_shown = h.state().parts.dir().unwrap().canonicalize().unwrap();
    assert_eq!(dir_shown, dir.join("Foundations").canonicalize().unwrap());
    h.state_mut().parts.show("example-pile-180");
    h.run_steps(4);
    assert!(has(&h, "hole 180 mm, filled with grout"));
    screen_shot(&mut h, "foundation-parts");
    click(&mut h, "Back");
    // Its concrete written in: the same foundation without the name.
    last_library(&mut h);
    let last_named = h.query_all_by_label("Write the values in").last().unwrap();
    last_named.click();
    h.run_steps(4);
    h.state_mut().panel.save_page_as(dir.join("in.ohlfo"));
    h.run_steps(3);
    let now = text(&dir, "in.ohlfo");
    assert!(!now.contains("entry = \"example-concrete-25\""), "{now}");
    assert!(
        now.contains("25 MPa") && now.contains("example-concrete-25"),
        "{now}"
    );
    assert_eq!(text(&dir, NAMED), before);
}
