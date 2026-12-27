// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The window driven as a user would (egui_kittest).

use std::path::{Path, PathBuf};

use eframe::egui;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use ohl_structure_edit::Handle;

use crate::app::StructureApp;
use crate::layout::{Area, Panel};

/// A copy of example structure `name` in a folder of its own.
pub(crate) fn copy_of(name: &str, tag: &str) -> PathBuf {
    let from = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../examples/synthetic-line/Structures")
        .join(name);
    let dir = crate::temp_dirs::removed_at_end(
        std::env::temp_dir().join(format!("ohl-structure-{tag}-{}", std::process::id())),
    );
    std::fs::create_dir_all(&dir).unwrap();
    let to = dir.join(name);
    std::fs::copy(&from, &to).unwrap();
    to
}

pub(crate) fn harness(path: &Path) -> Harness<'static, StructureApp> {
    harness_steps(path, 4)
}

/// [`harness`] whose `run` allows `max_steps` frames to settle (the
/// default: 4) — for a panel whose background threads each ask for a
/// frame when done; the test waits for them before it steps.
pub(crate) fn harness_steps(path: &Path, max_steps: u64) -> Harness<'static, StructureApp> {
    let gpu = ohl_render::headless_device().is_ok();
    assert!(
        gpu || ohl_core::env::var_os("OHL_REQUIRE_GPU_TESTS").is_none(),
        "no GPU"
    );
    let mut builder = Harness::builder()
        .with_size(egui::vec2(1300.0, 900.0))
        .with_max_steps(max_steps);
    if gpu {
        builder = builder.wgpu();
    }
    let path = path.to_path_buf();
    let mut h = builder.build_eframe(move |cc| {
        let mut app = StructureApp::new(cc.wgpu_render_state.clone());
        app.open(&path);
        app
    });
    h.run();
    h
}

/// Every frame a test here draws is read: a note NOT ON THE SAFE SIDE, NOT
/// CHECKED or NOT ALL CHECKED in another colour than red fails it.
pub(crate) fn watch_colours(ctx: &egui::Context) {
    ctx.add_plugin(ohl_ui::painted::Watch { is_note });
}

/// Whether `text` is a note: not the class of a result with the number of its
/// parts (`ohl_structure_link::State::words`: "NOT ON THE SAFE SIDE (3), not
/// all checked (1)"), which has the colour of its class, violet.
fn is_note(text: &str) -> bool {
    let counted = text.split(", ").all(|part| {
        part.strip_suffix(')')
            .and_then(|p| p.split_once(" ("))
            .is_some_and(|(_, n)| n.chars().all(|c| c.is_ascii_digit()))
    });
    !counted && ohl_structure_link::state::is_warning(text)
}

/// Clicks the widget labelled `label`, scrolled into view first (the
/// Load case editor's parts may lie below a short panel's edge), and
/// settles ([`settle`]).
pub(crate) fn press(h: &mut Harness<'static, StructureApp>, label: &str) {
    h.get_by_label(label).scroll_to_me();
    settle(h);
    h.get_by_label(label).click();
    settle(h);
}

/// A thread of the application is working out something small beside the
/// window, and asks for a frame when it is done: whether the proposed body
/// stands, the angles to turn, the 3D view's solids, the quantities.
pub(crate) fn background_working(app: &StructureApp) -> bool {
    app.body_window.as_ref().is_some_and(|w| w.working())
        || app.steps.working()
        || app.solids.working()
        || app.quantities.counting()
}

/// Frames until the application rests: while a thread of
/// [`background_working`] is working, a frame each time it asks for one
/// (its answer taken), until two frames in a row start none (a thread
/// starts in the frame after an edit); then `run` to rest. Without it the
/// thread's frame came in the middle of a `run`, at a moment that depends
/// on the machine's load, and now and then ran it past its frames
/// ("max_steps exceeded", 2026-12-22). At most 30 s.
pub(crate) fn settle(h: &mut Harness<'static, StructureApp>) {
    let start = std::time::Instant::now();
    let mut idle = 0;
    while idle < 2 {
        h.step();
        if background_working(h.state()) {
            idle = 0;
            while !h.ctx.has_requested_repaint() && start.elapsed().as_secs() < 30 {
                std::thread::sleep(std::time::Duration::from_millis(5));
            }
        } else {
            idle += 1;
        }
        assert!(start.elapsed().as_secs() < 30, "still working after 30 s");
    }
    h.run();
}

/// Clicks menu `top`, then its entry `entry`.
pub(crate) fn menu(h: &mut Harness<'static, StructureApp>, top: &str, entry: &str) {
    menu_path(h, &[top, entry]);
}

/// Clicks menu `path[0]`, hovers its submenus `path[1..n-1]` (opened by
/// hovering), then clicks the last entry.
pub(crate) fn menu_path(h: &mut Harness<'static, StructureApp>, path: &[&str]) {
    let (last, rest) = path.split_last().expect("a menu path");
    let (top, submenus) = rest.split_first().expect("a menu and an entry");
    h.get_by_label(top).click();
    h.run();
    for s in submenus {
        menu_entry(h, s).hover();
        h.run();
        h.run();
    }
    menu_entry(h, last).click();
    h.run();
}

/// A menu entry by its text: its accessible name is the text, or the
/// text followed by its shortcut or a submenu's arrow; the first such
/// (the open menus come before the panels, whose buttons may share it).
pub(crate) fn menu_entry<'h>(
    h: &'h Harness<'static, StructureApp>,
    text: &'h str,
) -> egui_kittest::Node<'h> {
    use egui_kittest::kittest::NodeT;
    let spaced = format!("{text} ");
    h.query_all_by_label_contains(text)
        .find(|n| {
            n.accesskit_node()
                .label()
                .is_some_and(|l| l == text || l.starts_with(&spaced))
        })
        .unwrap_or_else(|| panic!("no menu entry {text:?}"))
}

/// A full design opens on the Design panels with its level; a joint added
/// (Body) is one undo step, undone with Ctrl+Z, made again with Redo, and
/// Save writes it to the file.
#[test]
fn a_structure_is_edited_undone_and_saved() {
    let path = copy_of("type-02.ohls", "edit");
    let mut h = harness(&path);
    h.get_by_label("Level 3 — full design");
    assert_eq!(h.state().area, Area::Design);
    assert_eq!(h.state_mut().focused(), Some(Panel::Supports));
    // The X-braces cross without a joint: advice, not a lack — nothing
    // blocks a calculation, but nothing is calculated either, and the
    // header says so, with the step to go on with; the advice is at the
    // end of the Design steps.
    h.get_by_label("not calculated");
    h.get_by_label_contains("Next: ");
    h.state_mut().focus(Panel::Level);
    h.run();
    h.get_by_label("Worth a look (40)");
    menu(&mut h, "Body", "Joints");
    assert_eq!(h.state().area, Area::Body);
    h.state_mut().selected = vec![Handle::Joint("A1".into())];
    h.run();
    h.get_by_label("Add a joint").click();
    h.run();
    let text = h.state().file.as_ref().unwrap().text();
    assert!(
        text.contains("point = [\"6.000 m\", \"0.000 m\", \"31.000 m\"]"),
        "{text}"
    );
    assert!(h.state().dirty());
    h.get_by_label("* unsaved");
    // Ctrl+Z: back to the file as it was.
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::Z);
    h.run();
    assert!(!h.state().dirty());
    // Redo, then Save.
    h.get_by_label("Redo").click();
    h.run();
    assert!(h.state().dirty());
    h.get_by_label("Save").click();
    h.run();
    assert!(!h.state().dirty());
    let saved = std::fs::read_to_string(&path).unwrap();
    assert!(saved.contains("31.000 m"), "{saved}");
    // Comments stay.
    assert!(saved.contains("# The structure (invented, NOT a real design)"));
    std::fs::remove_dir_all(path.parent().unwrap()).ok();
}

/// A stick figure: level 1, "not complete", and the next step as a button
/// that leads to the Generators; the Design steps list the same step.
#[test]
fn the_header_names_the_next_step() {
    let path = copy_of("type-01.ohls", "level");
    let mut h = harness(&path);
    h.get_by_label("Level 1 — stick figure");
    h.get_by_label("not complete").click();
    h.run();
    assert_eq!(h.state_mut().focused(), Some(Panel::Level));
    h.get_by_label("2. Body");
    assert!(
        h.query_all_by_label_contains("no member yet")
            .next()
            .is_some()
    );
    h.get_by_label("Next: Propose the body…").click();
    h.run_steps(3);
    assert!(h.state().body_window.is_some());
    h.key_press(egui::Key::Escape);
    h.run_steps(3);
    assert!(h.state().body_window.is_none());
    // The placeholders say what comes.
    menu(&mut h, "Results", "FE results");
    assert_eq!(h.state().area, Area::Results);
    h.get_by_label_contains("Results need level 3");
    std::fs::remove_dir_all(path.parent().unwrap()).ok();
}

/// Closing with unsaved changes asks first; Cancel keeps the window and
/// the changes.
#[test]
fn closing_with_changes_asks_first() {
    let path = copy_of("type-01.ohls", "close");
    let mut h = harness(&path);
    h.get_by_label("Add a point").click();
    h.run();
    assert!(h.state().dirty());
    h.state_mut().closing = true;
    h.run();
    h.get_by_label("Save and close");
    h.get_by_label("Close without saving");
    h.get_by_label("Cancel").click();
    h.run();
    assert!(!h.state().closing && h.state().dirty());
    std::fs::remove_dir_all(path.parent().unwrap()).ok();
}

/// What another program wrote in the file since it was opened is not written
/// over unasked (2026-12-24: it was, without a word); Save and close asks it
/// too, and closes once saved.
#[test]
fn a_file_written_meanwhile_is_never_written_over_unasked() {
    let path = copy_of("type-01.ohls", "meanwhile");
    let mut h = harness(&path);
    h.get_by_label("Add a point").click();
    h.run();
    let mine = h.state().file.as_ref().unwrap().text();
    let says = || std::fs::read_to_string(&path).unwrap();
    let theirs = format!("{}\n# theirs\n", says());
    std::fs::write(&path, &theirs).unwrap();
    let asked = |h: &mut Harness<'static, StructureApp>| {
        assert!(!h.state_mut().save(None));
        h.run();
        assert!(h.state().changed.is_some() && h.state().dirty());
        assert_eq!(std::fs::read_to_string(&path).unwrap(), theirs);
    };
    asked(&mut h);
    h.get_by_label_contains("was written by another program");
    let window = crate::help_ui_tests::window_rect(&h, "The file changed");
    crate::help_ui_tests::shot(&mut h, "file-changed", window.map(|r| r.expand(8.0)));
    // Escape and Cancel: nothing done.
    h.key_press(egui::Key::Escape);
    h.run();
    assert!(h.state().changed.is_none());
    asked(&mut h);
    h.get_by_label("Cancel").click();
    h.run();
    assert!(h.state().changed.is_none());
    // Theirs taken; undone, mine is back and not saved.
    asked(&mut h);
    h.get_by_label("Take the file's").click();
    h.run();
    let text = |h: &Harness<'static, StructureApp>| h.state().file.as_ref().unwrap().text();
    assert_eq!((text(&h), h.state().dirty()), (theirs.clone(), false));
    h.state_mut().undo();
    assert_eq!(text(&h), mine);
    // Save and close.
    std::fs::write(&path, says() + "# again\n").unwrap();
    h.state_mut().closing = true;
    h.run();
    h.get_by_label("Save and close").click();
    h.run();
    assert!(!h.state().closing);
    assert!(h.state().changed.as_ref().is_some_and(|c| c.close));
    h.get_by_label("Overwrite").click();
    h.run();
    assert_eq!(says(), mine);
    assert!(h.state().changed.is_none() && !h.state().dirty());
    // Gone: said, and written again only when asked.
    h.state_mut().undo();
    std::fs::remove_file(&path).unwrap();
    assert!(!h.state_mut().save(None));
    h.run_steps(4);
    assert!(h.query_by_label("Take the file's").is_none());
    h.get_by_label("Write it anew").click();
    h.run_steps(4);
    assert!(path.is_file());
}
