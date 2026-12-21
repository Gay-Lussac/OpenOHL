// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The structure types let go once a project is open and read again when
//! asked for (2026-12-21, [`crate::type_index`]).

use super::types_drawings::typed_project;
use super::*;

/// How many of `m`'s types are there, of those that can be let go.
fn there(m: &model::Model) -> (usize, usize) {
    m.types.as_ref().unwrap().0.there()
}

/// The project's types as its files hold them, read whole.
fn whole(m: &model::Model) -> ohl_structures::StructureLibrary {
    let dir = m.library_dir.as_ref().unwrap().join("structures");
    ohl_structures::StructureLibrary::load_dir(&dir).unwrap()
}

/// Lets every type go.
fn let_go(m: &mut model::Model) {
    let types = &mut m.types.as_mut().unwrap().0;
    *types = types.light();
}

/// Opened: every type let go, each one asked for whole and the same as in
/// its file; the rows of the lists those of the whole types; the line
/// placed again from its types let go (none kept merged) the same.
#[test]
fn the_types_are_let_go_when_the_project_is_open() {
    let mut m = typed_project("types-light");
    let_go(&mut m);
    let files = whole(&m);
    let n = files.len();
    assert_eq!(there(&m), (0, n));
    let index = crate::type_index::TypeIndex::of(&files, &m.types.as_ref().unwrap().1);
    assert_eq!(format!("{index:?}"), format!("{:?}", m.type_index));
    assert_eq!(m.type_index.len(), n);
    let (types, insulators) = m.types.as_ref().unwrap();
    let stored = m.session().unwrap().export();
    let placed = |t: &ohl_structures::StructureLibrary| {
        serde_json::to_string(&stored.resolve(t, insulators).unwrap()).unwrap()
    };
    assert_eq!(placed(types), placed(&files));
    for t in files.iter() {
        assert_eq!(types.get(&t.id), Some(t));
        assert_eq!(types.path(&t.id), files.path(&t.id));
    }
}

/// The lists of the types (the structure window and the picker opened from
/// it, place by station, the tables' cells, the calculation options) and
/// an edit elsewhere read no type; the picker reads the one it shows.
#[test]
fn the_lists_read_no_type() {
    let model = typed_project("types-lists");
    let mut h = Harness::builder()
        .with_size(egui::vec2(1500.0, 1000.0))
        .build_eframe(|_| App::with_model(model, None));
    h.run_steps(3);
    let r = h.state_mut().ready().unwrap();
    let_go(&mut r.model);
    let form = crate::editors::StructureForm::new_at(&r.model, [10.0, 20.0, 0.0]);
    assert!(form.structure_type.is_some());
    let rigid = crate::calc_level::rigid_from_files(&r.model.line, &r.model.type_index);
    let files = whole(&r.model);
    let as_the_types_say = r.model.line.structures.iter().filter(|s| {
        s.structure_type.as_deref().is_none_or(|t| {
            let t = files.get(t).unwrap();
            t.model.is_none() && !t.members_designed() && t.pole.is_none()
        })
    });
    assert_eq!(rigid.len(), as_the_types_say.count());
    crate::link_tool::links_made(&r.model);
    let mut p = crate::structure_picker::Picker::new("t", Some("type-02"), None, true, true);
    assert_eq!(p.shown_ids(&r.model, "").len(), files.len());
    assert_eq!(p.shown_ids(&r.model, "taller road"), ["ext-02"]);
    assert_eq!(there(&r.model).0, 0, "the lists alone");
    r.structure_picker = Some(p);
    h.run_steps(3);
    let r = h.state_mut().ready().unwrap();
    assert!(there(&r.model).0 <= 1, "{:?}", there(&r.model));
}

/// A type's file changed on the disk by another program while the type is
/// let go: what is read again is what the project holds, as when it was
/// opened; saved through the library, the project holds the new one, and
/// that one is read (and shown in the lists).
#[test]
fn a_type_let_go_is_read_as_the_project_holds_it() {
    use crate::library::{LibraryKind, PageAction};
    let model = typed_project("types-changed");
    let mut h = Harness::builder()
        .with_size(egui::vec2(1200.0, 800.0))
        .build_eframe(|_| App::with_model(model, None));
    h.run_steps(2);
    let r = h.state_mut().ready().unwrap();
    let_go(&mut r.model);
    let before = whole(&r.model).get("type-02").unwrap().clone();
    let path = r.model.types.as_ref().unwrap().0.path("type-02").unwrap();
    let path = path.to_path_buf();
    let text = std::fs::read_to_string(&path).unwrap();
    let new = text.replacen(
        "name = \"type-02 (2 structures, e.g. T2)\"",
        "name = \"Another name\"",
        1,
    );
    assert_ne!(new, text);
    std::fs::write(&path, &new).unwrap();
    let get = |r: &crate::app::Ready| {
        r.model
            .types
            .as_ref()
            .unwrap()
            .0
            .get("type-02")
            .unwrap()
            .clone()
    };
    assert_eq!(get(r), before);
    // The library page's save.
    r.library_saved(LibraryKind::StructureTypes, PageAction::Saved(path));
    let_go(&mut r.model);
    assert_eq!(get(r).name, "Another name");
    assert_eq!(
        r.model.type_index.get("type-02").unwrap().name,
        "Another name"
    );
    // Undone: the one before again.
    r.perform(crate::edit::Action::Undo);
    let_go(&mut r.model);
    assert_eq!(get(r), before);
}
