// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The section library typed in the window: new, edit, duplicate, delete;
//! the checks; undo and redo in order with the structure file's edits; a
//! member taking the new section. Every dimension here is invented.

use egui_kittest::kittest::Queryable;
use ohl_structure_edit::section_library::SectionDraft;

use crate::app::{Sheet, StructureApp};
use crate::layout::Panel;
use crate::section_editor::{Editing, NEW_FILE, section_choices};
use crate::tests::{copy_of, harness, menu};

/// A library file with a material, beside a copy of type-02.
const MATERIALS: &str = "format = \"ohl-sections\"\nversion = 1\ndefault_material = \"st\"\n\
    [[material]]\nid = \"st\"\nelasticity = \"210 GPa\"\ndensity = \"7850 kg/m3\"\n";

fn app(tag: &str, with_file: bool) -> (StructureApp, std::path::PathBuf) {
    let path = copy_of("type-02.ohls", tag);
    let sections = path.parent().unwrap().join("Sections");
    let _ = std::fs::remove_dir_all(&sections);
    if with_file {
        std::fs::create_dir_all(&sections).unwrap();
        std::fs::write(sections.join("a.ohlsec"), MATERIALS).unwrap();
    }
    let mut app = StructureApp::new(None);
    app.open(&path);
    (app, sections)
}

fn angle(file: &std::path::Path, id: &str, h: &str, t: &str) -> Editing {
    let mut draft = SectionDraft::new(id, "equal_angle");
    draft.dims.insert("h".into(), h.into());
    draft.dims.insert("t".into(), t.into());
    Editing {
        file: file.to_path_buf(),
        old: None,
        draft,
    }
}

#[test]
fn a_typed_section_is_saved_used_and_undone_in_order() {
    let (mut app, sections) = app("seclib-order", true);
    let file = sections.join("a.ohlsec");
    assert_eq!(app.section_target().unwrap(), file);
    // Equal angle 60 × 6: A = 684 mm², 684e-6 × 7850 = 5.369 kg/m.
    let ed = angle(&file, "L60", "60 mm", "6 mm");
    let check = app.check_draft(&ed);
    let s = check.section.as_ref().unwrap();
    assert!((s.properties().area - 684e-6).abs() < 1e-12);
    assert_eq!(check.density, Some(7850.0));
    assert!(check.warnings.is_empty(), "{:?}", check.warnings);
    app.save_section(&ed).unwrap();
    assert!(
        std::fs::read_to_string(&file)
            .unwrap()
            .contains("id = \"L60\"")
    );
    // Read again: the members may take it.
    assert!(app.loads.sections.section("L60").is_some());
    let doc = app.file.as_ref().unwrap().doc().clone();
    assert!(
        section_choices(&app.loads.sections, &doc)
            .iter()
            .any(|c| c.id == "L60")
    );
    // A member takes it: an edit of the structure file, after the
    // library's.
    app.file.as_mut().unwrap().edit("section of m1", |doc, _| {
        ohl_structure_edit::set_member_section(doc, "m1", Some("L60"))
    });
    assert_eq!(app.undo_name().as_deref(), Some("section of m1"));
    app.undo();
    assert_eq!(
        app.undo_name().as_deref(),
        Some("cross-section library: new cross-section L60")
    );
    app.undo();
    assert!(!std::fs::read_to_string(&file).unwrap().contains("L60"));
    assert!(app.loads.sections.section("L60").is_none());
    // Redo: the library first, then the member.
    assert_eq!(
        app.redo_name().as_deref(),
        Some("cross-section library: new cross-section L60")
    );
    app.redo();
    assert!(std::fs::read_to_string(&file).unwrap().contains("L60"));
    assert_eq!(app.redo_name().as_deref(), Some("section of m1"));
    app.redo();
    assert!(
        app.file
            .as_ref()
            .unwrap()
            .text()
            .contains("section = \"L60\"")
    );
    std::fs::remove_dir_all(sections.parent().unwrap()).unwrap();
}

#[test]
fn edits_duplicates_and_deletions_are_checked() {
    let (mut app, sections) = app("seclib-edit", true);
    let file = sections.join("a.ohlsec");
    app.save_section(&angle(&file, "L60", "60 mm", "6 mm"))
        .unwrap();
    // A second file: an id there is taken across the library.
    let other = sections.join("b.ohlsec");
    std::fs::write(
        &other,
        "[[section]]\nid = \"B\"\nshape = \"round_bar\"\nd = \"20 mm\"\n",
    )
    .unwrap();
    app.section_editor.forget_files();
    let e = app
        .check_draft(&angle(&file, "B", "60 mm", "6 mm"))
        .section
        .unwrap_err();
    assert!(e.contains("taken") && e.contains("b.ohlsec"), "{e}");
    // New, and renamed: both files named.
    let mut renamed = angle(&file, "B", "60 mm", "6 mm");
    renamed.old = Some("L60".into());
    for ed in [angle(&file, "B", "60 mm", "6 mm"), renamed] {
        let e = app.save_section(&ed).unwrap_err();
        assert!(e.contains("b.ohlsec: a.ohlsec cannot have it too"), "{e}");
    }
    // What is wrong with the dimensions, in the library's words.
    let e = app
        .check_draft(&angle(&file, "X", "60 mm", "61 mm"))
        .section
        .unwrap_err();
    assert!(e.contains("must not exceed a leg"), "{e}");
    // A material the library lacks: a warning, the section still reads.
    let mut ed = angle(&file, "X", "60 mm", "6 mm");
    ed.draft.material = "alloy".into();
    let c = app.check_draft(&ed);
    assert!(
        c.section.is_ok() && c.warnings[0].contains("alloy"),
        "{:?}",
        c.warnings
    );
    // Duplicate: a free id, the same dimensions; then edit it in place.
    let copy = app.duplicate_section(&file, "L60").unwrap();
    assert_eq!(copy.draft.id, "L60-copy");
    assert_eq!(copy.draft.dims["t"], "6 mm");
    app.save_section(&copy).unwrap();
    let mut thicker = copy.clone();
    thicker.old = Some("L60-copy".into());
    thicker.draft.id = "L60x8".into();
    thicker.draft.dims.insert("t".into(), "8 mm".into());
    app.save_section(&thicker).unwrap();
    let lib = ohl_sections::SectionLibrary::load(&sections).unwrap();
    let ids: Vec<&str> = lib.sections.iter().map(|s| s.id.as_str()).collect();
    assert_eq!(ids, ["L60", "L60x8", "B"]);
    // Delete, undone.
    app.delete_section(&file, "L60").unwrap();
    assert!(app.loads.sections.section("L60").is_none());
    app.undo();
    assert!(app.loads.sections.section("L60").is_some());
    // A file changed outside since: the undo says so and leaves it.
    std::fs::write(&file, MATERIALS).unwrap();
    app.undo();
    assert!(app.message.as_ref().unwrap().1, "{:?}", app.message);
    assert_eq!(std::fs::read_to_string(&file).unwrap(), MATERIALS);
    std::fs::remove_dir_all(sections.parent().unwrap()).unwrap();
}

#[test]
fn the_first_section_makes_the_library_file() {
    let (mut app, sections) = app("seclib-new", false);
    let target = app.section_target().unwrap();
    assert_eq!(target, sections.join(NEW_FILE));
    let ed = angle(&target, "L50", "50 mm", "5 mm");
    let c = app.check_draft(&ed);
    assert!(c.warnings[0].contains("no material"), "{:?}", c.warnings);
    app.save_section(&ed).unwrap();
    assert!(target.is_file());
    // Undone: the file it made goes again.
    app.undo();
    assert!(!target.exists());
    std::fs::remove_dir_all(sections.parent().unwrap()).unwrap();
}

/// The sheet in the window: Design › Sections & materials, Section
/// library, + New section opens the form.
#[test]
fn the_section_library_sheet_opens_a_form() {
    let path = copy_of("type-02.ohls", "seclib-ui");
    let sections = path.parent().unwrap().join("Sections");
    std::fs::create_dir_all(&sections).unwrap();
    std::fs::write(sections.join("a.ohlsec"), MATERIALS).unwrap();
    let mut h = harness(&path);
    menu(&mut h, "Design", "Cross-sections & materials");
    h.state_mut()
        .sheets
        .insert(Panel::SectionsMaterials, Sheet::Library);
    h.run();
    h.get_by_label("+ New cross-section").click();
    h.run();
    assert!(h.state().section_editor.editing.is_some());
    // Nothing typed yet: what is wrong is said; typed, the properties.
    assert!(
        h.query_all_by_value(ohl_structure_edit::section_library::NO_ID)
            .next()
            .is_some()
    );
    let file = sections.join("a.ohlsec");
    h.state_mut().section_editor.editing = Some(angle(&file, "L60", "60 mm", "6 mm"));
    h.run();
    h.get_by_label("Properties (computed as typed)");
    // (A value wrapped in the narrower left pane: its text runs match too.)
    assert!(h.query_all_by_value("5.369 kg/m").next().is_some());
    std::fs::remove_dir_all(path.parent().unwrap()).unwrap();
}

/// Materials typed (roadmap U5): listed, a new one saved from the form
/// (the library read again, one undo step), renamed with the sections
/// naming it following, refused to delete while a section names it.
#[test]
fn materials_are_typed_in_the_library_sheet() {
    use ohl_structure_edit::section_library::MaterialDraft;
    let path = copy_of("type-02.ohls", "seclib-materials");
    let sections = path.parent().unwrap().join("Sections");
    std::fs::create_dir_all(&sections).unwrap();
    let file = sections.join("a.ohlsec");
    std::fs::write(&file, MATERIALS).unwrap();
    let mut h = harness(&path);
    menu(&mut h, "Design", "Cross-sections & materials");
    h.state_mut()
        .sheets
        .insert(Panel::SectionsMaterials, Sheet::Library);
    h.run();
    h.get_by_label("210 GPa");
    // Below the sections: scrolled to first.
    h.get_by_label("+ New material").scroll_to_me();
    h.run();
    h.get_by_label("+ New material").click();
    h.run();
    let (f, old, _) = h.state().section_editor.material.clone().unwrap();
    assert_eq!((f, old), (file.clone(), None));
    // Typed (invented values): saved with the form's button.
    let mut d = MaterialDraft {
        id: "alu".into(),
        ..Default::default()
    };
    d.values.insert("elasticity".into(), "70 GPa".into());
    d.values.insert("density".into(), "2700 kg/m3".into());
    h.state_mut().section_editor.material = Some((file.clone(), None, d.clone()));
    h.run();
    // The form's Save (the window has a Save of its own too).
    h.state_mut().save_material(&file, None, &d).unwrap();
    h.state_mut().section_editor.material = None;
    h.run();
    h.get_by_label("70 GPa");
    assert!(h.state().loads.sections.material("alu").is_some());
    assert_eq!(
        h.state().undo_name().as_deref(),
        Some("cross-section library: new material alu")
    );
    // The default material renamed: the file's default follows.
    let app = h.state_mut();
    let mut st = MaterialDraft::read(
        &std::fs::read_to_string(&file).unwrap().parse().unwrap(),
        "st",
    )
    .unwrap();
    st.id = "steel".into();
    app.save_material(&file, Some("st"), &st).unwrap();
    // An id of another file: refused, new and renamed, both files named;
    // nothing written, the library still reads.
    let other = sections.join("b.ohlsec");
    std::fs::write(&other, MATERIALS).unwrap();
    let before = std::fs::read_to_string(&file).unwrap();
    st.id = "st".into();
    for old in [None, Some("steel")] {
        let e = app.save_material(&file, old, &st).unwrap_err();
        assert!(
            e.contains("taken by a material of b.ohlsec") && e.contains("a.ohlsec cannot"),
            "{e}"
        );
    }
    assert_eq!(std::fs::read_to_string(&file).unwrap(), before);
    ohl_sections::SectionLibrary::load(&sections).unwrap();
    std::fs::remove_file(&other).unwrap();
    let text = std::fs::read_to_string(&file).unwrap();
    assert!(text.contains("default_material = \"steel\""), "{text}");
    assert!(app.delete_material(&file, "steel").is_err());
    app.delete_material(&file, "alu").unwrap();
    app.undo();
    assert!(app.loads.sections.material("alu").is_some());
    std::fs::remove_dir_all(path.parent().unwrap()).unwrap();
}

/// The library's files are read when they changed, not every second
/// (2026-11-10): after a second the folder is looked at, and the files
/// read again only when one is new, gone, or has another time or length
/// on disk — or was changed too shortly before for its time to tell; a
/// change made in the window is read at once. Their documents are parsed
/// once; nothing is copied for the sheet.
#[test]
fn library_files_are_read_when_they_changed() {
    use crate::section_editor::FILES_READ;
    let (mut app, sections) = app("seclib-kept", true);
    let read = || FILES_READ.with(std::cell::Cell::get);
    let texts = |app: &mut StructureApp| -> Vec<String> {
        let files = app.section_editor.files(&sections);
        files.iter().map(|f| f.text.clone()).collect()
    };
    let on_disk = |names: &[&str]| -> Vec<String> {
        names
            .iter()
            .map(|n| std::fs::read_to_string(sections.join(n)).unwrap())
            .collect()
    };
    app.section_editor.forget_files();
    let before = read();
    let first = app.section_editor.files(&sections);
    for _ in 0..4 {
        // Within the second: the same files, shared.
        assert!(std::sync::Arc::ptr_eq(
            &first,
            &app.section_editor.files(&sections)
        ));
    }
    assert_eq!(read(), before + 1);
    assert_eq!(texts(&mut app), on_disk(&["a.ohlsec"]));
    // A second later, the file written only just before: read again
    // (its time on disk may not tell a second change yet).
    app.section_editor.later(false);
    assert_eq!(texts(&mut app), on_disk(&["a.ohlsec"]));
    assert_eq!(read(), before + 2);
    // Later still, nothing changed: looked at, not read.
    for _ in 0..3 {
        app.section_editor.later(true);
        let kept = app.section_editor.files(&sections);
        assert!(std::sync::Arc::ptr_eq(
            &kept,
            &app.section_editor.files(&sections)
        ));
        // Parsed once: the same document each time.
        assert!(std::ptr::eq(
            kept[0].doc().unwrap(),
            app.section_editor.files(&sections)[0].doc().unwrap()
        ));
    }
    assert_eq!(read(), before + 2);
    // Changed by another program: seen at the next look, not before it.
    std::fs::write(
        sections.join("a.ohlsec"),
        format!("{MATERIALS}# changed elsewhere\n"),
    )
    .unwrap();
    assert_ne!(texts(&mut app), on_disk(&["a.ohlsec"]));
    app.section_editor.later(true);
    assert_eq!(texts(&mut app), on_disk(&["a.ohlsec"]));
    assert_eq!(read(), before + 3);
    // A file more, then one less.
    std::fs::write(
        sections.join("b.ohlsec"),
        "[[section]]\nid = \"B\"\nshape = \"round_bar\"\nd = \"20 mm\"\n",
    )
    .unwrap();
    app.section_editor.later(true);
    assert_eq!(texts(&mut app), on_disk(&["a.ohlsec", "b.ohlsec"]));
    assert_eq!(read(), before + 4);
    std::fs::remove_file(sections.join("b.ohlsec")).unwrap();
    app.section_editor.later(true);
    assert_eq!(texts(&mut app), on_disk(&["a.ohlsec"]));
    assert_eq!(read(), before + 5);
    // A change made here: read at once.
    let file = sections.join("a.ohlsec");
    app.save_section(&angle(&file, "L60", "60 mm", "6 mm"))
        .unwrap();
    assert_eq!(texts(&mut app), on_disk(&["a.ohlsec"]));
    assert!(texts(&mut app)[0].contains("L60"));
    std::fs::remove_dir_all(sections.parent().unwrap()).unwrap();
}

/// The section ids members choose from are listed once per revision of
/// the structure file and stamp of the libraries (2026-11-10), and are
/// the list made directly.
#[test]
fn section_choices_are_listed_once_per_revision() {
    use crate::section_editor::CHOICES_MADE;
    let (mut app, sections) = app("seclib-choices", true);
    let file = sections.join("a.ohlsec");
    let made = || CHOICES_MADE.with(std::cell::Cell::get);
    let ask = |app: &mut StructureApp| {
        let f = app.file.as_ref().unwrap();
        let ids = app.section_editor.choices(
            (f.revision(), app.libs_stamp),
            &app.loads.sections,
            f.doc(),
        );
        assert_eq!(*ids, *section_choices(&app.loads.sections, f.doc()));
        ids
    };
    let before = made();
    let first = ask(&mut app);
    for _ in 0..4 {
        assert!(std::sync::Arc::ptr_eq(&first, &ask(&mut app)));
    }
    assert_eq!(made(), before + 1);
    // The library changed: listed again, with the new section.
    app.save_section(&angle(&file, "L60", "60 mm", "6 mm"))
        .unwrap();
    assert!(ask(&mut app).iter().any(|c| c.id == "L60"));
    assert!(!first.iter().any(|c| c.id == "L60"));
    ask(&mut app);
    assert_eq!(made(), before + 2);
    // The structure file changed: listed again.
    app.file.as_mut().unwrap().edit("section of m1", |doc, _| {
        ohl_structure_edit::set_member_section(doc, "m1", Some("L60"))
    });
    ask(&mut app);
    ask(&mut app);
    assert_eq!(made(), before + 3);
    // Undone: another revision, listed again.
    app.undo();
    ask(&mut app);
    assert_eq!(made(), before + 4);
    std::fs::remove_dir_all(sections.parent().unwrap()).unwrap();
}

/// The same profiles in another steel: a whole file ticked, the steel
/// chosen, written as one file with each profile's entry by its thickness;
/// one step of the undo; done again, everything is there and nothing is
/// doubled; one ticked in the list; Escape closes the form.
#[test]
fn the_same_profiles_in_another_steel() {
    let path = copy_of("type-02.ohls", "seclib-steel");
    let sections = path.parent().unwrap().join("Sections");
    std::fs::create_dir_all(&sections).unwrap();
    let shipped = ohl_core::files::shipped_library("start/sections");
    for f in ["european-steels.ohlsec", "european-equal-angles.ohlsec"] {
        std::fs::copy(shipped.join(f), sections.join(f)).unwrap();
    }
    // A bar thicker than any entry, of a steel whose range is not known.
    let own = "format = \"ohl-sections\"\nversion = 1\n[[material]]\nid = \"my-steel\"\n\
        elasticity = \"210 GPa\"\nyield = \"300 MPa\"\n[[section]]\nid = \"BAR60\"\n\
        shape = \"round_bar\"\nd = \"60 mm\"\nmaterial = \"my-steel\"\n";
    std::fs::write(sections.join("own.ohlsec"), own).unwrap();
    let mut h = harness(&path);
    menu(&mut h, "Design", "Cross-sections & materials");
    h.state_mut()
        .sheets
        .insert(Panel::SectionsMaterials, Sheet::Library);
    h.run();
    h.get_by_label("Same profiles in another steel\u{2026}")
        .click();
    h.run_steps(3);
    h.get_by_label("0 ticked. Tick the cross-sections to copy.");
    h.get_by_label("european-equal-angles.ohlsec (55)").click();
    h.run_steps(3);
    h.get_by_label("own.ohlsec (1)").click();
    h.run_steps(3);
    h.get_by_label("56 ticked. Choose the steel.");
    // (The list of steels is a drop-down.)
    h.state_mut().section_editor.steel.as_mut().unwrap().steel = "s235".into();
    h.run_steps(3);
    h.get_by_label("up to 16 mm, fy 235 MPa");
    h.get_by_label("Not copied: 1");
    h.get_by_label("BAR60: 60 mm thick: s235 is given up to 40 mm only");
    crate::start_ui_tests::screen(&mut h, "same-profiles-in-another-steel");
    h.get_by_label("Write the copies").click();
    h.run_steps(3);
    // (All from one file, the bar being refused: that file's name.)
    let made = sections.join("european-equal-angles-s235.ohlsec");
    assert!(made.is_file());
    let lib = &h.state().loads.sections;
    let of = |id: &str| lib.section(id).unwrap().material.clone().unwrap();
    assert_eq!(
        (of("L100x10-s235").as_str(), of("L200x18-s235").as_str()),
        ("s235-t16", "s235-t40")
    );
    assert_eq!(lib.sections.len(), 55 + 1 + 55);
    assert!(h.state().section_editor.steel.is_none());
    assert_eq!(
        h.state().undo_name().as_deref(),
        Some("cross-section library: 55 cross-sections in s235")
    );
    // One step back and again.
    h.state_mut().undo();
    assert!(!made.exists());
    assert_eq!(h.state().loads.sections.sections.len(), 56);
    h.state_mut().redo();
    assert_eq!(h.state().loads.sections.sections.len(), 111);
    // Again: all are there.
    use crate::steel_copies::SteelCopies;
    let mut ask = SteelCopies {
        steel: "s235".into(),
        ticked: ["L100x10".to_owned()].into(),
        ..SteelCopies::default()
    };
    let text = std::fs::read_to_string(&made).unwrap();
    assert!(h.state_mut().write_steel_copies(&ask).is_err());
    assert_eq!(std::fs::read_to_string(&made).unwrap(), text);
    // Into a steel whose range is typed; without it nothing is written.
    ask.steel = "my-steel".into();
    assert!(h.state_mut().write_steel_copies(&ask).is_err());
    ask.typed.insert("my-steel".into(), "9 mm".into());
    assert!(h.state_mut().write_steel_copies(&ask).is_err(), "10 mm");
    ask.typed.insert("my-steel".into(), "10".into());
    let said = h.state_mut().write_steel_copies(&ask).unwrap();
    assert_eq!(
        said,
        "1 cross-section in my-steel written into european-equal-angles-my-steel.ohlsec"
    );
    assert!(
        h.state()
            .loads
            .sections
            .section("L100x10-my-steel")
            .is_some()
    );
    // Escape: closed, nothing written.
    h.run_steps(2);
    h.get_by_label("Same profiles in another steel\u{2026}")
        .click();
    h.run_steps(3);
    assert!(h.state().section_editor.steel.is_some());
    h.key_press(eframe::egui::Key::Escape);
    h.run_steps(3);
    assert!(h.state().section_editor.steel.is_none());
    std::fs::remove_dir_all(path.parent().unwrap()).unwrap();
}
