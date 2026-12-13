// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Material management, part 1 (roadmap O31, 2026-12-13): the parts
//! library kept in the project (kind `parts`), its page under Libraries
//! with its four lists, and Plans & sheets › Bill of materials › Parts.
//! Every part is INVENTED (the synthetic example line).

use super::types_drawings::typed_project_with;
use super::*;
use crate::library::LibraryKind;

fn app(model: model::Model) -> Harness<'static, App> {
    let mut h = Harness::builder()
        .with_size(egui::vec2(1500.0, 1000.0))
        .build_eframe(|_| App::with_model(model, None));
    h.run();
    h
}

/// The typed example as a project, the example parts library next to it
/// (copied into the project when it opens).
pub(super) fn project_with_parts(name: &str) -> model::Model {
    typed_project_with(name, |structures| {
        let ex = root().join("examples/synthetic-line/parts.ohlparts");
        std::fs::copy(ex, structures.parent().unwrap().join("parts.ohlparts")).unwrap();
    })
}

/// The project keeps the library (kind `parts`) and reads its working
/// copy; the window makes the bill from it — per part over the line, a
/// route's, per structure — and says the types the library does not list.
#[test]
fn the_parts_window_makes_the_bill_from_the_project_s_library() {
    let m = project_with_parts("parts-window");
    let at = m.sources.parts.clone().expect("the project's parts folder");
    assert!(at.join("parts.ohlparts").is_file(), "{}", at.display());
    let session = ohl_session::Session::open(&m.sources.file).unwrap();
    let kept = session.library_files(ohl_bom::parts::KIND).unwrap();
    assert_eq!(kept.len(), 1);
    assert_eq!(kept[0].0, "parts.ohlparts");
    drop(session);
    let mut h = app(m);
    h.get_by_label("Plans & sheets").click();
    h.run();
    h.get_by_label_contains("Bill of materials").hover();
    h.run();
    h.get_by_label("Parts…").click();
    h.run();
    h.run();
    {
        let r = h.state_mut().ready().unwrap();
        assert!(r.parts.open);
        assert_eq!(r.parts.from, "parts.ohlparts (the project's)");
        let bill = r.parts.shown().expect("a bill");
        let body = bill.totals.iter().find(|t| t.part == "EX-BODY-02").unwrap();
        assert_eq!(body.quantity, 2.0);
        assert_eq!(bill.scope, "line");
        assert_eq!(bill.notes.len(), 3, "{:?}", bill.notes);
    }
    // Shown: the totals, the mass and the notes.
    assert!(h.query_by_label("EX-BODY-02").is_some());
    assert!(h.query_by_label_contains("Mass: ").is_some());
    assert!(
        h.query_by_label_contains("T7: structure type type-06 not in the parts library")
            .is_some()
    );
    // A route's bill: its structures only.
    {
        let r = h.state_mut().ready().unwrap();
        r.parts.route = Some("branch".into());
        r.parts.make(&r.model);
        let routes = r.model.line.structure_routes();
        let bill = r.parts.shown().unwrap();
        assert_eq!(bill.scope, "route branch");
        assert!(
            bill.rows
                .iter()
                .all(|row| routes[&row.structure].iter().any(|x| x == "branch"))
        );
        r.parts.per_structure = true;
    }
    h.run();
    h.run();
    assert!(h.query_by_label("Structure").is_some());
    // Made again: from the model as it is, not out of date.
    {
        let r = h.state_mut().ready().unwrap();
        r.parts.route = None;
        r.parts.make(&r.model);
        assert!(r.parts.out_of_date(&r.model).is_none());
    }
}

/// Libraries › Parts: the project's file, its four lists (parts,
/// assemblies, structure types, insulators), each searchable; an item
/// added to a list reads.
#[test]
fn the_parts_library_page_shows_its_four_lists() {
    let mut h = app(project_with_parts("parts-library"));
    h.state_mut().ready().unwrap().open_page =
        Some((crate::app::Tab::Library(LibraryKind::Parts), None));
    h.run();
    h.run();
    {
        let r = h.state_mut().ready().unwrap();
        let page = &r.libraries[&LibraryKind::Parts];
        assert!(page.error.is_none(), "{:?}", page.error);
        assert!(
            page.file
                .as_ref()
                .is_some_and(|f| f.ends_with("parts.ohlparts"))
        );
    }
    assert!(
        h.query_by_label_contains("EX-BODY-01 — Lattice body")
            .is_some()
    );
    h.get_by_label("Assemblies").click();
    h.run();
    h.run();
    assert_eq!(
        h.state_mut().ready().unwrap().libraries[&LibraryKind::Parts].list,
        1
    );
    assert!(
        h.query_by_label_contains("EX-EARTHING — Earthing of one structure")
            .is_some()
    );
    assert!(h.query_by_label_contains("EX-BODY-01").is_none());
    h.get_by_label("Structure types").click();
    h.run();
    h.run();
    assert!(h.query_by_label("type-03").is_some());
    h.get_by_label("Add").click();
    h.run();
    h.run();
    let r = h.state_mut().ready().unwrap();
    let page = r.libraries.get_mut(&LibraryKind::Parts).unwrap();
    assert!(page.error.is_none(), "{:?}", page.error);
    let text = page.text().unwrap();
    assert!(text.contains("[[structure_type]]\ntype = \"new"), "{text}");
    assert!(ohl_bom::parts::PartsFile::parse(&text).is_ok());
}
