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
    // The libraries to start with stand by name before the invented examples.
    assert!(has(&h, "C50/60") && has(&h, "M24 class 8.8"));
    let example = "Solid bar 40 in a casing, hole 180 (invented)";
    last(&h, example).scroll_to_me();
    h.run_steps(4);
    click(&mut h, example);
    assert!(has(&h, "Invented, an example"));
    click(&mut h, "Take into the library");
    assert!(has(&h, "No foundation in this folder names it") || has(&h, "Named by"));
    click(&mut h, "Save");
    let file = "FoundationParts/foundation-parts.ohlfparts";
    let saved = text(&dir, file);
    assert!(saved.contains("example-pile-180") && saved.contains("Taken from the"));
    assert!(has(&h, "Saved: foundation-parts.ohlfparts"));
    last(&h, "Take all 13").scroll_to_me();
    h.run_steps(4);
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
    h.state_mut()
        .panel
        .save_page_as(dir.join("Foundations/in.ohlfo"));
    h.run_steps(3);
    let now = text(&dir, "Foundations/in.ohlfo");
    assert!(!now.contains("entry = \"example-concrete-25\""), "{now}");
    assert!(
        now.contains("25 MPa") && now.contains("example-concrete-25"),
        "{now}"
    );
    assert_eq!(text(&dir, NAMED), before);
}

/// The library in `folder` without the entries whose id is `out`, the text
/// `from` in it made `to`.
fn library_without(folder: &Path, out: &str, [from, to]: [&str; 2]) {
    let file = folder.join("example-parts.ohlfparts");
    let all = std::fs::read_to_string(&file).unwrap();
    let id = format!("id = \"{out}\"");
    let kept: Vec<&str> = all.split("\n[[").filter(|t| !t.contains(&id)).collect();
    std::fs::write(&file, kept.join("\n[[").replacen(from, to, 1)).unwrap();
}

/// A foundation of elsewhere used for a structure whose library lacks an entry
/// it names and has another one under the id of a second: asked, nothing
/// written before, nothing there replaced.
#[test]
fn entries_go_along_when_the_user_says_so() {
    // (Its path is in the picture.)
    let (place, dir) = match std::env::var_os("OHL_RENDER_PNG") {
        Some(_) => at_t2_in(folder_named("Example line")),
        None => at_t2("parts-carry"),
    };
    line_says(&place, ["pad-2.8", "gravel"]);
    let away = folder("parts-carry-from");
    let library = "Foundations/FoundationParts";
    let concrete = ["strength = \"25 MPa\"", "strength = \"20 MPa\""];
    library_without(&dir.join(library), "example-pile-180", concrete);
    let file = format!("{library}/example-parts.ohlfparts");
    let (before, names) = (text(&dir, &file), text(&away, NAMED));
    std::fs::remove_file(dir.join(NAMED)).unwrap();
    let mut h = open_at(place.clone());
    let picked = away.join(NAMED);
    h.state_mut().panel.pick_foundation(Some(picked));
    h.run_steps(4);
    click(&mut h, "Use for T2");
    h.run_steps(4);
    assert!(h.state().panel.asking() && has(&h, "Entries the foundation names"));
    assert!(has(&h, "micropile example-pile-180") && has(&h, "Bring it along"));
    assert!(has(&h, "there has another one with this id") && has(&h, "20 MPa"));
    assert!(is_disabled(&h, "Use it so"));
    screen_shot(&mut h, "foundation-carry");
    // Nothing yet, and nothing after Cancel.
    let nothing_written = || {
        assert_eq!(text(&dir, &file), before);
        assert!(!dir.join(NAMED).exists() && choice(&place).is_none());
    };
    nothing_written();
    click(&mut h, "Cancel");
    assert!(!h.state().panel.asking());
    nothing_written();
    // The one there stays, the other goes along under another id.
    click(&mut h, "Use for T2");
    h.run_steps(4);
    click(&mut h, "Bring it along under another id:");
    click(&mut h, "Use it so");
    h.run_steps(4);
    let now = text(&dir, &file);
    // (Each beside those of its kind, and all that was there as it was.)
    let entries =
        |t: &str| -> Vec<String> { t.split("\n[[").map(|e| e.trim_end().to_owned()).collect() };
    let (was, all) = (entries(&before), entries(&now));
    let (kept, added): (Vec<String>, Vec<String>) = all.into_iter().partition(|e| was.contains(e));
    assert_eq!(kept, was);
    assert_eq!(added.len(), 2, "{now}");
    let added = added.join("\n");
    assert!(added.contains("id = \"example-pile-180\""), "{added}");
    assert!(added.contains("id = \"example-concrete-25-2\"") && added.contains("25 MPa"));
    let there = names.replace(
        "entry = \"example-concrete-25\"",
        "entry = \"example-concrete-25-2\"",
    );
    assert_ne!(there, names);
    assert_eq!(text(&dir, NAMED), there);
    assert_eq!(text(&away, NAMED), names);
    let c = choice(&place).unwrap();
    assert!(c.stands_on.words().contains("pad-2.0-piles-named"));
    assert!(has(&h, "Into the library there: "));
    // The same foundation is there and its library has all: nothing asked.
    assert!(!h.state().panel.asking());
}

/// Saved to where no library is: the entries go along, or their values are
/// written in; with the library there, nothing is asked.
#[test]
fn saved_elsewhere_its_entries_are_asked_about() {
    let dir = folder("parts-saved");
    let mut h = open(&dir.join("tutorial-pylon.ohls"));
    pick(&mut h, PICK, "pad-on-named-micropiles");
    edit(&mut h, 0);
    let to = dir.join("away/deep/pad.ohlfo");
    std::fs::create_dir_all(to.parent().unwrap()).unwrap();
    h.state_mut().panel.save_page_as(to.clone());
    h.run_steps(4);
    assert!(has(&h, "Entries the foundation names") && !to.exists());
    // (Its concrete, the first asked about.)
    h.get_all_by_label("Write its values into the foundation, which names no entry then")
        .next()
        .unwrap()
        .click();
    h.run_steps(4);
    click(&mut h, "Save it so");
    h.run_steps(4);
    let library = "away/deep/FoundationParts/foundation-parts.ohlfparts";
    let (saved, library) = (text(&dir, "away/deep/pad.ohlfo"), text(&dir, library));
    assert!(saved.contains("entry = \"example-pile-180\"") && !saved.contains("concrete-25\"\n"));
    assert!(saved.contains("25 MPa"), "{saved}");
    assert!(library.contains("example-pile-180") && !library.contains("example-concrete-25"));
    assert!(has(&h, "into the library there: example-pile-180"));
    // Its library is there now.
    h.state_mut()
        .panel
        .save_page_as(dir.join("away/deep/again.ohlfo"));
    h.run_steps(4);
    assert!(!h.state().panel.asking() && dir.join("away/deep/again.ohlfo").exists());
}
