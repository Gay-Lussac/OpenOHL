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
    // Shown: the totals, the mass and the notes, these whole once opened.
    assert!(h.query_by_label("EX-BODY-02").is_some());
    assert!(h.query_by_label_contains("Mass: ").is_some());
    note_colours::open_every_note(&mut h);
    assert!(
        h.query_by_label(
            "T7: structure type type-06 not in the parts library: its body not counted"
        )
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

/// The typed example as a project with the parts library, kept as built
/// on the main line (with an old structure T9 of type 02 that the plan
/// takes down) and as planned on the project line `planned`, worked on:
/// T2 moved 12 m along, T4 of type 01 instead of 02, T9 removed and a new
/// T8 (type 02) put up. Everything INVENTED.
pub(super) fn project_with_status(name: &str) -> model::Model {
    use ohl_session::{Command, Kind};
    let mut m = super::types_drawings::typed_project_edited(
        name,
        |structures| {
            let ex = root().join("examples/synthetic-line/parts.ohlparts");
            std::fs::copy(ex, structures.parent().unwrap().join("parts.ohlparts")).unwrap();
        },
        |line| {
            let mut old = line.structure("T2").unwrap().clone();
            old.id = "T9".into();
            old.position = [150.0, -60.0, 502.0];
            line.structures.push(old);
        },
    );
    let session = &mut m.editing.as_mut().unwrap().session;
    session.create_line("tester", "planned", "main").unwrap();
    session
        .with_line("planned", |s| {
            let line = s.export();
            let mut t2 = line.structure("T2").unwrap().position;
            t2[0] += 12.0;
            s.apply(
                "tester",
                Command::MoveStructure {
                    id: "T2".into(),
                    position: t2,
                },
            )?;
            let mut t4 = line.structure("T4").unwrap().clone();
            t4.structure_type = Some("type-01".into());
            let mut t8 = line.structure("T2").unwrap().clone();
            t8.id = "T8".into();
            t8.position = [470.0, 40.0, 503.0];
            for one in [t4, t8] {
                s.apply(
                    "tester",
                    Command::Put {
                        kind: Kind::Structure,
                        id: one.id.clone(),
                        value: serde_json::to_value(&one).unwrap(),
                        ord: None,
                    },
                )?;
            }
            s.apply(
                "tester",
                Command::Delete {
                    kind: Kind::Structure,
                    id: "T9".into(),
                    confirm: true,
                },
            )?;
            Ok(())
        })
        .unwrap();
    m.switch_line("planned").unwrap();
    // The line worked on solved, as the other tests' projects are.
    solved_all(m)
}

/// Compared with the main line (as built): each structure's status and
/// what is done with each part, from the two project lines as they are; a
/// bill per status; the statuses table; a line that cannot be read said.
#[test]
fn the_parts_window_compares_with_another_project_line() {
    use ohl_bom::parts_status::{Action, Status};
    let m = project_with_status("parts-status");
    assert_eq!(m.project_line(), "planned");
    let mut h = app(m);
    {
        let r = h.state_mut().ready().unwrap();
        r.parts.against = Some("main".into());
        r.parts.open(&r.model);
        assert!(
            r.parts
                .compared_note
                .starts_with("Compared with branch main in "),
            "{}",
            r.parts.compared_note
        );
        let d = r.parts.shown_difference().expect("compared");
        let status = |id: &str| {
            d.structures
                .iter()
                .find(|s| s.structure == id)
                .unwrap()
                .status
        };
        assert_eq!(status("T8"), Status::New);
        assert_eq!(status("T9"), Status::Removed);
        assert_eq!(status("T2"), Status::Moved);
        assert_eq!(status("T4"), Status::TypeChanged);
        for id in ["T1", "T3", "T5", "T6", "T7"] {
            assert_eq!(status(id), Status::Existing, "{id}");
        }
        let total = |a: Action, p: &str| {
            d.totals
                .iter()
                .find(|t| t.action == a && t.part == p)
                .map(|t| t.quantity)
        };
        assert_eq!(total(Action::Order, "EX-BODY-01"), Some(1.0));
        assert_eq!(total(Action::Dismantle, "EX-BODY-02"), Some(2.0));
        assert_eq!(total(Action::Reuse, "EX-BODY-02"), Some(1.0));
        assert_eq!(total(Action::Order, "EX-BODY-02"), Some(1.0));
    }
    h.run();
    h.run();
    assert!(h.query_by_label_contains("re-use").is_some());
    assert!(
        h.query_by_label_contains("1 new, 5 existing, 1 moved, 1 type changed, 1 removed")
            .is_some()
    );
    // A bill per status; the statuses table.
    {
        let r = h.state_mut().ready().unwrap();
        r.parts.status = Some(Status::Removed);
        r.parts.make(&r.model);
        let d = r.parts.shown_difference().unwrap();
        assert_eq!(d.structures.len(), 1);
        assert!(d.totals.iter().all(|t| t.action == Action::Dismantle));
        r.parts.status = None;
        r.parts.per_structure = true;
        r.parts.make(&r.model);
    }
    h.run();
    h.run();
    assert!(h.query_by_label("type changed").is_some());
    assert!(h.query_by_label("Matched by").is_some());
    // A line or tag that cannot be read: said, no difference shown as if
    // made.
    {
        let r = h.state_mut().ready().unwrap();
        r.parts.against = Some("no-such-line".into());
        r.parts.make(&r.model);
        assert!(matches!(r.parts.difference, Some(Err(_))));
        assert!(r.parts.shown_difference().is_none());
    }
    h.run();
    assert!(
        h.query_by_label_contains("Not compared: no-such-line")
            .is_some()
    );
}

/// Compared with a tag, a route on a release of its own of a structure type
/// (2026-12-31; before, the tag's line took the model's: material to order and
/// to take down where nothing changed): the line as tagged, every structure
/// existing and no part to do anything with.
#[test]
fn the_parts_window_compares_with_a_tag_as_its_routes_read_it() {
    use ohl_bom::parts_status::{Action, Status};
    let m = project_with_parts("parts-tag-route-types");
    let sources = m.sources.clone();
    drop(m);
    let mut s = ohl_session::Session::open(&sources.file).unwrap();
    let file = "type-05.ohls";
    let text =
        std::fs::read_to_string(root().join("examples/synthetic-line/Structures").join(file))
            .unwrap();
    // (A second string beside the first one: INVENTED.)
    let string = "[[string]]\nlabel = \"S1\"\ntop = \"A1\"\nwire = \"W1\"\n\
                  length = \"3.500 m\"\nweight = \"900.0 N\"\n";
    assert!(text.contains(string), "{text}");
    let two = format!("{string}\n{}", string.replace("S1", "S2"));
    let entry = ohl_session::country::RouteEntry {
        kind: "structures".into(),
        file: file.into(),
        entry: "type-05".into(),
        version: "0123456789abcdef".into(),
        text: text.replace(string, &two),
        routes: vec!["branch".into()],
    };
    let entries = [(entry.id(), Some(entry.clone()))];
    s.library_pins_update_with("tester", &[], &entries, &Default::default(), "pinned")
        .unwrap()
        .unwrap();
    s.commit("tester", "as tagged").unwrap();
    s.tag("tester", "issued", None, "").unwrap();
    // A branch with a file of its own, its route on another release: one
    // string there.
    s.create_line("tester", "variant", "main").unwrap();
    s.select_line("variant").unwrap();
    let other = ohl_session::country::RouteEntry {
        version: "fedcba9876543210".into(),
        text: text.clone(),
        ..entry.clone()
    };
    let entries = [(entry.id(), None), (other.id(), Some(other))];
    s.library_pins_update_with("tester", &[], &entries, &Default::default(), "pinned")
        .unwrap()
        .unwrap();
    let files = s.library_files("structures").unwrap();
    let (name, file) = files.iter().find(|(n, _)| n != "type-05.ohls").unwrap();
    let file = format!("{file}\n# the variant's\n");
    s.put_library_file("tester", "structures", name, &file)
        .unwrap();
    s.select_line("main").unwrap();
    drop(s);
    let m = solved_all(model::load(sources, &|_| {}).unwrap());
    assert_eq!(m.line.structure("T6").unwrap().strings.len(), 2);
    let mut h = app(m);
    let r = h.state_mut().ready().unwrap();
    r.parts.against = Some("issued".into());
    r.parts.open(&r.model);
    let d = r.parts.shown_difference().expect("compared");
    assert!(d.structures.iter().all(|s| s.status == Status::Existing));
    let changed: Vec<_> = (d.totals.iter())
        .filter(|t| matches!(t.action, Action::Order | Action::Dismantle))
        .collect();
    assert!(changed.is_empty(), "{changed:?}");
    let note = &r.parts.compared_note;
    assert!(
        note.contains("a release changed since is not compared"),
        "{note}"
    );
    // With the branch: the string more is to order (its four parts), and
    // nothing else.
    r.parts.against = Some("variant".into());
    r.parts.open(&r.model);
    let d = r.parts.shown_difference().expect("compared");
    let changed: Vec<_> = (d.totals.iter())
        .filter(|t| matches!(t.action, Action::Order | Action::Dismantle))
        .map(|t| (t.action, t.quantity))
        .collect();
    assert_eq!(changed, [(Action::Order, 1.0); 4], "{d:?}");
    // On a sheet, not shown beside the line (2026-12-31; before, with this
    // line's library files, its structures without their types).
    let model = &r.model;
    let c = &model.cases[0];
    let cases = [(c.case.name.clone(), c.shapes.clone(), c.jumpers.clone())];
    let choice = crate::sheet_ui::VersionChoice {
        line: "variant".into(),
        ..Default::default()
    };
    let drawn = |model: &model::Model| {
        crate::drawings::version_of(model, &choice, &cases, &mut Vec::new()).unwrap()
    };
    let sheet = drawn(model);
    assert_eq!(sheet.line.structure("T6").unwrap().strings.len(), 1);
    // Shown beside the line, it is read the same way.
    r.model.show_line("variant").unwrap();
    let shown = &r.model.other_lines[0].line;
    assert_eq!(shown.structure("T6").unwrap().strings.len(), 1);
}

/// The material per structure in the Reports window: the bill of the
/// parts window, structure by structure; out of date when the parts library
/// is written again; its picture for the guide.
#[test]
fn the_material_report_is_the_window_s_bill() {
    let m = project_with_parts("material-report");
    let bill = {
        let (library, _) = crate::parts_bill::library(&m).unwrap();
        ohl_bom::parts::parts_bill(&m.line, &library)
    };
    let mut h = app(m);
    {
        let r = h.state_mut().ready().unwrap();
        r.reports.show(&r.model, 0);
        r.reports.kind = crate::reports::Kind::Material;
    }
    h.run();
    h.get_by_label("Each structure on its own page");
    h.get_by_label("Run").click();
    run_until(&mut h, |a| {
        let r = a.ready().unwrap();
        r.reports.job.result.is_some() && !r.reports.job.running()
    });
    h.run_steps(10);
    if let Some(dir) = ohl_core::env::var_os("OHL_RENDER_PNG")
        && let Ok(image) = h.render()
    {
        let path = std::path::PathBuf::from(dir).join("reports-material.png");
        crate::write_png(&path, image.width(), image.height(), image.as_raw()).unwrap();
    }
    let r = h.state_mut().ready().unwrap();
    let made = r.reports.job.result.as_ref().unwrap().as_ref().unwrap();
    assert_eq!(made.table.rows.len(), bill.per_structure().len());
    for (row, (structure, total)) in made.table.rows.iter().zip(bill.per_structure()) {
        assert_eq!((&row.0[0], &row.0[4]), (&structure, &total.part));
        assert_eq!(row.0[6], ohl_bom::parts::quantity_text(total.quantity));
    }
    assert!(
        made.not_safe
            .iter()
            .any(|n| n.starts_with("NOT COUNTED — T7"))
    );
    let checks = crate::reports::Checks::default();
    assert_eq!(r.reports.out_of_date(&r.model, &checks), None);
    let file = &LibraryKind::Parts.files(&r.model.sources)[0];
    std::fs::File::options()
        .append(true)
        .open(file)
        .unwrap()
        .set_modified(std::time::SystemTime::now() + std::time::Duration::from_secs(5))
        .unwrap();
    let said = r.reports.out_of_date(&r.model, &checks).unwrap();
    assert!(said.contains("the parts library"), "{said}");
}

/// The project's notes: written in the Reports window, kept with one change
/// that one undo takes back, on the first page of a report; read-only
/// users see them. Its picture for the guide.
#[test]
fn the_projects_notes_are_written_in_the_reports_window() {
    let m = project_with_parts("project-notes");
    let mut h = app(m);
    {
        let r = h.state_mut().ready().unwrap();
        r.reports.show(&r.model, 0);
        r.reports.kind = crate::reports::Kind::Alignments;
    }
    h.run();
    let text = "Client: Example Grid (invented)\n\n- Ice: zone 2 of the criteria";
    h.get_by_role(egui::accesskit::Role::MultilineTextInput)
        .focus();
    h.run();
    h.get_by_role(egui::accesskit::Role::MultilineTextInput)
        .type_text(text);
    h.run();
    let printed = |a: &mut App| {
        let r = a.ready().unwrap();
        r.reports.notes.printed(&r.model)
    };
    assert_eq!(printed(h.state_mut()), "", "a draft is not printed");
    if let Some(dir) = ohl_core::env::var_os("OHL_RENDER_PNG")
        && let Ok(image) = h.render()
    {
        let path = std::path::PathBuf::from(dir).join("reports-notes.png");
        crate::write_png(&path, image.width(), image.height(), image.as_raw()).unwrap();
    }
    h.get_by_label("Keep in the project").click();
    h.run();
    h.run();
    assert_eq!(printed(h.state_mut()), text);
    let r = h.state_mut().ready().unwrap();
    assert!(
        r.model
            .editing
            .as_ref()
            .is_ok_and(|e| { e.session.library_files("project-notes").unwrap().len() == 1 })
    );
    let e = r.model.editing.as_mut().unwrap();
    let user = e.user.clone();
    e.session.undo(&user).unwrap();
    assert_eq!(printed(h.state_mut()), "");
}

/// Two reports added to one document in the Reports window: in their
/// order, moved, removed; what changed since said in it, NOT CHECKED. Its
/// picture for the guide.
#[test]
fn several_reports_are_put_into_one_document() {
    use crate::reports::Kind;
    let mut h = app(project_with_parts("several-reports"));
    {
        let r = h.state_mut().ready().unwrap();
        r.reports.show(&r.model, 0);
    }
    for kind in [Kind::Alignments, Kind::Material] {
        h.state_mut().ready().unwrap().reports.kind = kind;
        h.run();
        // (This run's answer: the one before stays until it is there.)
        let before = h.state_mut().ready().unwrap().reports.job.generation;
        h.get_by_label("Run").click();
        run_until(&mut h, |a| {
            a.ready().unwrap().reports.job.generation > before
        });
        h.run_steps(10);
        h.get_by_label("Add to the document").click();
        h.run();
        h.run();
    }
    h.get_by_label("Document of 2 reports");
    if let Some(dir) = ohl_core::env::var_os("OHL_RENDER_PNG")
        && let Ok(image) = h.render()
    {
        let path = std::path::PathBuf::from(dir).join("reports-several.png");
        crate::write_png(&path, image.width(), image.height(), image.as_raw()).unwrap();
    }
    let page = |a: &mut App| {
        let r = a.ready().unwrap();
        let none = crate::reports::Checks::default();
        r.reports.document(&r.model, &none).html()
    };
    let html = page(h.state_mut());
    assert!(html.contains("id=\"part-1\">1 Alignment points"), "{html}");
    assert!(html.contains("id=\"part-2\">2 Material per structure"));
    assert!(!html.contains("NOT CHECKED — out of date"));
    // The parts library written again: the material's part is said.
    let parts = {
        let r = h.state_mut().ready().unwrap();
        crate::library::LibraryKind::Parts.files(&r.model.sources)
    };
    let text = std::fs::read_to_string(&parts[0]).unwrap();
    std::thread::sleep(std::time::Duration::from_millis(20));
    std::fs::write(&parts[0], format!("{text}\n")).unwrap();
    let html = page(h.state_mut());
    assert_eq!(html.matches("NOT CHECKED — out of date").count(), 1);
    assert!(html.contains("the files it reads changed since"));
    h.run();
    h.get_by_label_contains("Out of date: the files it reads changed since");
    // The second first, then the first out.
    let ups: Vec<_> = h.get_all_by_label("Up").collect();
    ups[1].click();
    h.run();
    assert!(page(h.state_mut()).contains("id=\"part-1\">1 Material per structure"));
    let removes: Vec<_> = h.get_all_by_label("Remove").collect();
    removes[0].click();
    h.run();
    h.get_by_label("Document of 1 report");
    h.get_by_label("Empty it").click();
    h.run();
    h.run();
    assert!(h.query_by_label_contains("Document of").is_none());
}

/// The Columns menu of a report: a tick leaves the menu open, the column
/// goes from the table and the page, and stays out of the next one made.
/// Its picture for the guide.
#[test]
fn the_columns_of_a_report_are_chosen() {
    let mut h = app(project_with_parts("report-columns"));
    {
        let r = h.state_mut().ready().unwrap();
        r.reports.show(&r.model, 0);
        r.reports.kind = crate::reports::Kind::Alignments;
    }
    h.run();
    h.get_by_label("Run").click();
    run_until(&mut h, |a| {
        let r = a.ready().unwrap();
        r.reports.job.result.is_some() && !r.reports.job.running()
    });
    h.run_steps(10);
    let name = {
        let r = h.state_mut().ready().unwrap();
        let m = r.reports.job.result.as_ref().unwrap().as_ref().unwrap();
        m.document.columns()[1].to_owned()
    };
    h.get_by_label("Columns").click();
    h.run();
    h.get_by_role_and_label(egui::accesskit::Role::CheckBox, &name)
        .click();
    h.run();
    h.run();
    // Still open, and said.
    h.get_by_role_and_label(egui::accesskit::Role::CheckBox, &name);
    h.get_by_label("1 left out");
    if let Some(dir) = ohl_core::env::var_os("OHL_RENDER_PNG")
        && let Ok(image) = h.render()
    {
        let path = std::path::PathBuf::from(dir).join("reports-columns.png");
        crate::write_png(&path, image.width(), image.height(), image.as_raw()).unwrap();
    }
    h.get_by_label("Show all");
    let r = h.state_mut().ready().unwrap();
    let none = crate::reports::Checks::default();
    r.reports.add_shown(&r.model, &none);
    let html = r.reports.document(&r.model, &none).html();
    assert!(
        html.contains(&format!("Columns left out: {name}")),
        "{html}"
    );
}
