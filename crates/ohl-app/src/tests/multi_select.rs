// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Several objects selected (decided 2026-10-27): Shift+click adds,
//! Cmd/Ctrl+click adds or takes out, in the views and the tables; all
//! highlighted; Properties says how many; Delete deletes them all in one
//! command; Escape clears.

use super::session_edits::{click_at, press, synthetic_project, synthetic_project_with};
use super::*;

/// A click in the plan on structure `id` (the plan centred on it) with
/// `modifiers` held.
fn click_structure(h: &mut Harness<'_, App>, id: &str, modifiers: egui::Modifiers) {
    let at = {
        let r = h.state_mut().ready().unwrap();
        let p = r.model.line.structure(id).unwrap().position;
        r.plan.centre_on(p);
        r.plan.drawn.unwrap().center()
    };
    h.run();
    h.input_mut()
        .events
        .push(egui::Event::ModifiersChanged(modifiers));
    click_at(h, at, egui::PointerButton::Primary);
    h.input_mut()
        .events
        .push(egui::Event::ModifiersChanged(egui::Modifiers::NONE));
    h.run();
}

fn selected(h: &mut Harness<'_, App>) -> (Selection, Vec<Selection>) {
    let r = h.state_mut().ready().unwrap();
    (r.selection.clone(), r.model.selected_also.clone())
}

fn st(id: &str) -> Selection {
    Selection::Structure(id.into())
}

/// In the plan: a click selects one; Shift+click adds (the last clicked
/// is the selection, in Properties with "2 selected"); both highlighted
/// (the 3D selection layer covers both, the tables' rows); Cmd/Ctrl+click
/// takes one out and adds it again; a plain click makes one the only one;
/// Escape clears.
#[test]
fn shift_and_command_click_add_and_toggle() {
    let model = synthetic_project("multi-select");
    let mut h = Harness::builder()
        .with_size(egui::vec2(1400.0, 900.0))
        .build_eframe(|_| App::with_model(model, None));
    h.run();
    h.state_mut().show_tab(crate::app::Tab::Plan);
    h.run();
    click_structure(&mut h, "T3", egui::Modifiers::NONE);
    assert_eq!(selected(&mut h), (st("T3"), vec![]));
    click_structure(&mut h, "T4", egui::Modifiers::SHIFT);
    assert_eq!(selected(&mut h), (st("T4"), vec![st("T3")]));
    h.get_by_label_contains("2 selected");
    // Both highlighted: the 3D view's selection layer reaches both, the
    // tables' rows of both are marked.
    {
        let r = h.state_mut().ready().unwrap();
        let line = &r.model.line;
        let (a, b) = (
            line.structure("T3").unwrap().position,
            line.structure("T4").unwrap().position,
        );
        let layer = crate::scene::layer(
            &r.model,
            crate::scene::Layer::Selection,
            r.case,
            &r.selection,
        );
        let bounds = layer.bounds().unwrap();
        assert!(bounds.max[0] - bounds.min[0] >= (a[0] - b[0]).abs() - 1e-6);
        assert!(bounds.max[1] - bounds.min[1] >= (a[1] - b[1]).abs() - 1e-6);
        for id in ["T3", "T4"] {
            assert!(crate::selection::is_selected(
                &r.selection,
                &r.model,
                &st(id)
            ));
        }
        assert!(!crate::selection::is_selected(
            &r.selection,
            &r.model,
            &st("T5")
        ));
    }
    // Cmd/Ctrl+click: T3 out, then in again (the last clicked).
    click_structure(&mut h, "T3", egui::Modifiers::COMMAND);
    assert_eq!(selected(&mut h), (st("T4"), vec![]));
    click_structure(&mut h, "T3", egui::Modifiers::COMMAND);
    assert_eq!(selected(&mut h), (st("T3"), vec![st("T4")]));
    // Cmd/Ctrl+click on the selection itself: the other one follows.
    click_structure(&mut h, "T3", egui::Modifiers::COMMAND);
    assert_eq!(selected(&mut h), (st("T4"), vec![]));
    click_structure(&mut h, "T5", egui::Modifiers::SHIFT);
    // A plain click: only that one.
    click_structure(&mut h, "T2", egui::Modifiers::NONE);
    assert_eq!(selected(&mut h), (st("T2"), vec![]));
    click_structure(&mut h, "T3", egui::Modifiers::SHIFT);
    assert_eq!(selected(&mut h).1.len(), 1);
    press(&mut h, egui::Key::Escape, egui::Modifiers::NONE);
    assert_eq!(selected(&mut h), (Selection::None, vec![]));
}

/// In a table: Shift+⤴ adds the row's object, ⤴ alone selects only it.
#[test]
fn shift_click_in_a_table_adds() {
    let model = synthetic_project("multi-select-table");
    let mut h = Harness::builder()
        .with_size(egui::vec2(1400.0, 900.0))
        .build_eframe(|_| App::with_model(model, None));
    h.run();
    h.state_mut()
        .dock()
        .push_to_focused_leaf(crate::app::Tab::Table(crate::tables::TableKind::Structures));
    h.run();
    h.get_all_by_label("⤴").next().unwrap().click();
    h.run();
    let first = selected(&mut h).0;
    assert!(matches!(first, Selection::Structure(_)), "{first:?}");
    h.input_mut()
        .events
        .push(egui::Event::ModifiersChanged(egui::Modifiers::SHIFT));
    h.get_all_by_label("⤴").nth(1).unwrap().click();
    h.run();
    h.input_mut()
        .events
        .push(egui::Event::ModifiersChanged(egui::Modifiers::NONE));
    h.run();
    let (now, also) = selected(&mut h);
    assert_ne!(now, first);
    assert_eq!(also, vec![first.clone()]);
    h.get_all_by_label("⤴").nth(2).unwrap().click();
    h.run();
    assert!(selected(&mut h).1.is_empty());
}

/// ⤴ on a Conductor paths row selects the whole path — every span of
/// its sections and its jumpers — and on a Circuits row those of all its
/// paths (decided 2026-12-11: before, the first section's first span
/// only); the views are widened to show them all; Shift+⤴ adds a path,
/// Cmd/Ctrl+⤴ on it takes it out again.
#[test]
fn a_path_row_selects_the_whole_path() {
    let model = synthetic_project("multi-select-path");
    let mut h = Harness::builder()
        .with_size(egui::vec2(1400.0, 900.0))
        .build_eframe(|_| App::with_model(model, None));
    h.run();
    h.state_mut().show_tab(crate::app::Tab::Plan);
    h.run();
    let all = |h: &mut Harness<'_, App>| {
        let (s, mut also) = selected(h);
        also.insert(0, s);
        also
    };
    // What each path is: its sections' spans and its jumpers.
    let (paths, circuits) = {
        let r = h.state_mut().ready().unwrap();
        let line = &r.model.line;
        let want = |c: &ohl_line::electrical::Circuit| -> Vec<Selection> {
            c.sections
                .iter()
                .flat_map(|id| {
                    let n = line.section_by_id(id).unwrap().points.len() - 1;
                    (0..n).map(|span| Selection::Span {
                        section: id.clone(),
                        span,
                    })
                })
                .chain(c.jumpers.iter().map(|j| Selection::Jumper(j.clone())))
                .collect()
        };
        let paths: Vec<Vec<Selection>> = ohl_line::electrical::circuits(line)
            .iter()
            .map(want)
            .collect();
        let circuits: Vec<String> = line.circuits.iter().map(|c| c.name.clone()).collect();
        (paths, circuits)
    };
    let p1 = &paths[0];
    assert!(p1.len() > 2, "{p1:?}");
    assert!(
        paths
            .iter()
            .any(|p| p.iter().any(|s| matches!(s, Selection::Jumper(_)))),
        "a path with a jumper"
    );
    h.state_mut()
        .dock()
        .push_to_focused_leaf(crate::app::Tab::Table(
            crate::tables::TableKind::ConductorPaths,
        ));
    h.run();
    h.get_all_by_label("⤴").next().unwrap().click();
    h.run();
    assert_eq!(&all(&mut h), p1);
    // Every one of them highlighted; the plan shows them all.
    {
        let r = h.state_mut().ready().unwrap();
        for s in p1 {
            assert!(crate::selection::is_selected(&r.selection, &r.model, s));
        }
        let [lo, hi] = crate::selection::extent(&r.model, r.case, p1.iter()).unwrap();
        let c = r.plan.centre().unwrap();
        assert!((c[0] - 0.5 * (lo[0] + hi[0])).abs() < 1e-6, "{c:?}");
        assert!((c[1] - 0.5 * (lo[1] + hi[1])).abs() < 1e-6, "{c:?}");
        let drawn = r.plan.drawn.unwrap();
        let shown = f64::from(drawn.width()) / r.plan.scale();
        assert!(shown >= hi[0] - lo[0], "{shown} m shown");
        if let Some(cam) = r.view3d.camera.as_ref() {
            assert!(cam.distance >= ohl_core::geometry::vec3::dist(lo, hi));
        }
    }
    // Shift+⤴ on the second path adds it; Cmd/Ctrl+⤴ takes it out again.
    for (modifiers, n) in [
        (egui::Modifiers::SHIFT, p1.len() + paths[1].len()),
        (egui::Modifiers::COMMAND, p1.len()),
    ] {
        h.input_mut()
            .events
            .push(egui::Event::ModifiersChanged(modifiers));
        h.get_all_by_label("⤴").nth(1).unwrap().click();
        h.run();
        h.input_mut()
            .events
            .push(egui::Event::ModifiersChanged(egui::Modifiers::NONE));
        h.run();
        assert_eq!(all(&mut h).len(), n, "{modifiers:?}");
    }
    // A circuit's row: every path of it.
    assert!(!circuits.is_empty());
    h.state_mut()
        .dock()
        .push_to_focused_leaf(crate::app::Tab::Table(crate::tables::TableKind::Circuits));
    h.run();
    h.get_all_by_label("⤴").next().unwrap().click();
    h.run();
    let got = all(&mut h);
    let line = h.state_mut().ready().unwrap().model.line.clone();
    let want: Vec<Selection> = ohl_line::electrical::circuits(&line)
        .iter()
        .zip(&paths)
        .filter(|(c, _)| {
            c.sections
                .iter()
                .any(|id| line.section_by_id(id).unwrap().circuit_name == circuits[0])
        })
        .flat_map(|(_, p)| p.iter().cloned())
        .collect();
    assert!(want.len() > p1.len(), "{} paths' worth", want.len());
    assert_eq!(got, want);
}

/// ⤴ on a Sections row selects every span of the section, on a Strings
/// row every wire point the string holds, on an Alignments row every
/// point of the alignment (2026-12-12, completing the decision of
/// 2026-12-11: before, the first span, set or point only).
#[test]
fn a_group_row_selects_all_of_it() {
    use crate::tables::TableKind;
    // A string hung from T3's first wire point: it holds two (a chain).
    let model = synthetic_project_with("multi-select-group", |line| {
        let t3 = line.structures.iter_mut().find(|s| s.id == "T3").unwrap();
        let w = t3.wire_at_set(1).unwrap().clone();
        t3.wires.push(ohl_line::WirePoint {
            label: "W9".into(),
            position: [w.position[0], w.position[1], w.position[2] - 1.0],
            set: Some(9),
            ..Default::default()
        });
        t3.strings.push(ohl_line::InsulatorString {
            label: "S9".into(),
            top: w.label.clone(),
            wire: "W9".into(),
            length: 1.0,
            ..Default::default()
        });
    });
    let mut h = Harness::builder()
        .with_size(egui::vec2(1400.0, 900.0))
        .build_eframe(|_| App::with_model(model, None));
    h.run();
    h.state_mut().show_tab(crate::app::Tab::Plan);
    h.run();
    let line = h.state_mut().ready().unwrap().model.line.clone();
    // Each table's first row with more than one, what it should select.
    let section = line.sections.iter().find(|s| s.points.len() > 2).unwrap();
    let spans: Vec<Selection> = (0..section.points.len() - 1)
        .map(|span| Selection::Span {
            section: section.id.clone(),
            span,
        })
        .collect();
    let (string_key, wire_points) = line
        .structures
        .iter()
        .flat_map(|s| {
            s.strings.iter().map(move |x| {
                let sets: Vec<Selection> = s
                    .component(&x.wire)
                    .wires
                    .iter()
                    .filter_map(|&i| s.wires[i].set)
                    .map(|set| Selection::Attachment {
                        structure: s.id.clone(),
                        set,
                    })
                    .collect();
                (format!("{}\t{}", s.id, x.label), sets)
            })
        })
        .find(|(_, sets)| sets.len() > 1)
        .expect("a string holding two wire points");
    let alignment = line.alignments.iter().find(|a| a.points.len() > 1).unwrap();
    let points: Vec<Selection> = alignment
        .points
        .iter()
        .map(|p| Selection::AlignmentPoint { id: p.clone() })
        .collect();
    for (kind, key, want) in [
        (TableKind::Sections, section.id.clone(), spans),
        (TableKind::Strings, string_key, wire_points),
        (TableKind::Alignments, alignment.id.clone(), points),
    ] {
        let n = {
            let r = h.state_mut().ready().unwrap();
            r.go_to(Selection::None);
            kind.rows(&r.model, r.case)
                .iter()
                .position(|row| row.key == key)
                .unwrap()
        };
        h.state_mut()
            .dock()
            .push_to_focused_leaf(crate::app::Tab::Table(kind));
        h.run();
        h.get_all_by_label("⤴").nth(n).unwrap().click();
        h.run();
        let (s, mut also) = selected(&mut h);
        also.insert(0, s);
        assert_eq!(also, want, "{kind:?}");
    }
}

/// Delete selected with several: one command for all (one undo brings
/// them back), with the confirmation of what they take with them.
#[test]
fn delete_selected_deletes_all_in_one_command() {
    let model = synthetic_project("multi-select-delete");
    let mut h = Harness::builder()
        .with_size(egui::vec2(1400.0, 900.0))
        .build_eframe(|_| App::with_model(model, None));
    h.run();
    {
        let r = h.state_mut().ready().unwrap();
        r.go_to(st("T6"));
        r.select_more(st("T7"), false);
        r.delete_selected();
        // T6 and T7 take the branch's section with them: asked first.
        assert!(r.confirm.is_some(), "a confirmation");
        assert!(r.model.line.structure("T6").is_some());
        let (impacts, action) = r.confirm.take().unwrap();
        // What each of the two takes is listed; the section of both once.
        let of: Vec<&str> = impacts.iter().map(|i| i.id.as_str()).collect();
        assert_eq!(of, ["T7", "T6"], "{impacts:?}");
        assert!(!impacts[0].sections.is_empty(), "{impacts:?}");
        assert!(!impacts[1].attachments.is_empty(), "{impacts:?}");
        let all: Vec<&String> = impacts.iter().flat_map(|i| &i.sections).collect();
        let once: std::collections::BTreeSet<&String> = all.iter().copied().collect();
        assert_eq!(all.len(), once.len(), "{impacts:?}");
        assert!(r.perform(action), "{:?}", r.status);
        assert!(r.model.line.structure("T6").is_none());
        assert!(r.model.line.structure("T7").is_none());
        assert_eq!(r.selection, Selection::None);
        assert!(r.model.selected_also.is_empty());
        r.perform(crate::edit::Action::Undo);
        assert!(r.model.line.structure("T6").is_some());
        assert!(r.model.line.structure("T7").is_some());
    }
}

/// The example with points on a jumper and on a section, a jumper with a
/// point of its own tapped on each, and a spacer.
fn with_parts(line: &mut ohl_line::Line) {
    let clamp = || Some(ohl_line::LineObject::clamp(20.0));
    for (k, points) in [(0, ["A", "B", "C"].as_slice()), (1, &["A"])] {
        for (i, label) in points.iter().enumerate() {
            line.sections[k].span_points.push(ohl_line::SpanPoint {
                label: (*label).into(),
                span: 0,
                at: ohl_line::SpanPlace::at_fraction(0.3 + 0.2 * i as f64),
                description: String::new(),
                object: clamp(),
            });
        }
    }
    let end = |section: &str| ohl_line::SpanPointRef {
        section: section.into(),
        point: "A".into(),
    };
    line.spacers.push(ohl_line::Spacer {
        id: "SP".into(),
        a: end("S1"),
        b: end("S2"),
        compression: Some(10_000.0),
        ..Default::default()
    });
    let along = |label: &str, at: f64| ohl_line::JumperPoint {
        label: label.into(),
        at: ohl_line::JumperPlace::Fraction(at),
        description: String::new(),
        object: clamp(),
    };
    let host = &mut line.jumpers[0];
    host.points = vec![along("A", 0.3), along("B", 0.5), along("C", 0.7)];
    let mut tapped = host.clone();
    tapped.points = vec![along("A", 0.5)];
    tapped.set_supports(Vec::new());
    tapped.set_support(None);
    tapped.sag = None;
    tapped.length = Some(12.0);
    for (id, on) in [
        (
            "K",
            ohl_line::Tap::Jumper {
                jumper: host.id.clone(),
                point: "A".into(),
            },
        ),
        (
            "L",
            ohl_line::Tap::Span(ohl_line::SpanPointRef {
                section: "S1".into(),
                point: "B".into(),
            }),
        ),
    ] {
        let mut j = tapped.clone();
        j.id = id.into();
        j.from = ohl_line::JumperEnd::tap(on);
        line.jumpers.push(j);
    }
}

/// Whether `of` is in the line.
fn is_there(line: &ohl_line::Line, of: &Selection) -> bool {
    match of {
        Selection::Structure(id) => line.structure(id).is_some(),
        Selection::Jumper(id) => line.jumpers.iter().any(|j| &j.id == id),
        Selection::Spacer(id) => line.spacers.iter().any(|s| &s.id == id),
        Selection::Span { section, .. } => line.sections.iter().any(|s| &s.id == section),
        Selection::JumperPoint { jumper, label } => (line.jumpers.iter())
            .any(|j| &j.id == jumper && j.points.iter().any(|p| &p.label == label)),
        Selection::SpanPoint { section, label } => (line.sections.iter())
            .any(|s| &s.id == section && s.span_points.iter().any(|p| &p.label == label)),
        Selection::Attachment { structure, set } => {
            (line.structure(structure)).is_some_and(|s| s.wire_at_set(*set).is_some())
        }
        Selection::String { structure, label } => {
            (line.structure(structure)).is_some_and(|s| s.string(label).is_some())
        }
        Selection::AlignmentPoint { id } => line.alignment_point(id).is_some(),
        _ => panic!("{of:?}"),
    }
}

/// Delete selected deletes every one selected, a part together with what it
/// is on too, and nothing else than what they take with them; one Undo has
/// all of it again.
#[test]
fn delete_selected_leaves_none_of_them() {
    let jumper = |id: &str| Selection::Jumper(id.into());
    let on_jumper = |id: &str, label: &str| Selection::JumperPoint {
        jumper: id.into(),
        label: label.into(),
    };
    let on_span = |id: &str, label: &str| Selection::SpanPoint {
        section: id.into(),
        label: label.into(),
    };
    let section = |id: &str| Selection::Span {
        section: id.into(),
        span: 0,
    };
    let wire = |id: &str, set: u32| Selection::Attachment {
        structure: id.into(),
        set,
    };
    let string = |id: &str, label: &str| Selection::String {
        structure: id.into(),
        label: label.into(),
    };
    let point = |id: &str| Selection::AlignmentPoint { id: id.into() };
    let host = "J-T3-branch";
    // What is selected, and what of the rest stays.
    let cases: Vec<(Vec<Selection>, Vec<Selection>)> = vec![
        (
            vec![jumper(host), on_jumper(host, "B")],
            vec![jumper("L"), section("S1")],
        ),
        (
            vec![on_jumper(host, "B"), on_jumper(host, "C")],
            vec![jumper(host), on_jumper(host, "A"), jumper("K")],
        ),
        // A point takes the jumper tapped on it, whose own point is selected.
        (
            vec![on_jumper(host, "A"), on_jumper("K", "A"), jumper("K")],
            vec![jumper(host), on_jumper(host, "B"), jumper("L")],
        ),
        (
            vec![
                on_jumper(host, "A"),
                on_jumper(host, "B"),
                on_jumper("L", "A"),
            ],
            vec![jumper(host), on_jumper(host, "C"), jumper("L")],
        ),
        (
            vec![section("S1"), on_span("S1", "C")],
            vec![section("S2"), section("S3")],
        ),
        (
            vec![on_span("S1", "A"), on_span("S1", "B"), on_span("S2", "A")],
            vec![section("S1"), on_span("S1", "C"), jumper(host)],
        ),
        (
            vec![on_span("S1", "B"), on_jumper("L", "A"), jumper("L")],
            vec![
                section("S1"),
                on_span("S1", "A"),
                Selection::Spacer("SP".into()),
            ],
        ),
        (
            vec![
                Selection::Spacer("SP".into()),
                on_span("S1", "A"),
                section("S2"),
            ],
            vec![section("S1"), on_span("S1", "B"), jumper("L")],
        ),
        // Wire points of one structure, with the structure and without.
        (
            vec![wire("T4", 1), wire("T4", 11)],
            vec![st("T4"), section("S3")],
        ),
        (
            vec![wire("T4", 1), wire("T4", 11), wire("T3", 2), wire("T3", 1)],
            vec![st("T4"), st("T3"), wire("T3", 11)],
        ),
        (vec![wire("T4", 1), st("T4")], vec![st("T3"), section("S3")]),
        (
            vec![string("T4", "S1"), string("T4", "S11"), wire("T3", 2)],
            vec![st("T4"), wire("T3", 11)],
        ),
        // Points of one alignment, the structure one of them is tied to.
        (vec![point("P1"), point("P3")], vec![point("P2"), st("T3")]),
        (
            vec![point("P2"), st("T3"), point("P1")],
            vec![point("P3"), st("T4")],
        ),
        (
            vec![
                st("T3"),
                on_jumper(host, "B"),
                on_span("S1", "C"),
                jumper("K"),
            ],
            vec![st("T1"), st("T6")],
        ),
    ];
    let model = synthetic_project_with("multi-select-parts", with_parts);
    let mut h = Harness::builder()
        .with_size(egui::vec2(1400.0, 900.0))
        .build_eframe(|_| App::with_model(model, None));
    h.run();
    let r = h.state_mut().ready().unwrap();
    let before = r.model.session().unwrap().line().clone();
    let mut faults = Vec::new();
    for (selected, stay) in cases {
        for one in selected.iter().chain(&stay) {
            assert!(is_there(&before, one), "{one:?}");
        }
        for turned in [false, true] {
            let mut list = selected.clone();
            if turned {
                list.reverse();
            }
            let what = format!("{list:?}");
            let Ok(action) = crate::app::delete_all_action(&r.model.line, &list) else {
                panic!("{what}");
            };
            let done = r.perform(action);
            let done = match r.confirm.take() {
                Some((_, action)) => r.perform(action),
                None => done,
            };
            if !done {
                faults.push(format!("{what}: refused: {:?}", r.status));
                continue;
            }
            let line = r.model.session().unwrap().line().clone();
            for one in &list {
                if is_there(&line, one) {
                    faults.push(format!("{what}: {one:?} is still there"));
                }
            }
            for one in &stay {
                if !is_there(&line, one) {
                    faults.push(format!("{what}: {one:?} is gone too"));
                }
            }
            r.model.undo().unwrap();
            let back = r.model.session().unwrap().line();
            assert_eq!(*back, before, "{what}: undone");
        }
    }
    assert!(faults.is_empty(), "{}", faults.join("\n"));
}

/// The rule itself: add, the same again, toggle out (the selection: the
/// last of the others follows), a click on nothing.
#[test]
fn multi_click_rules() {
    use crate::selection::multi_click;
    let (mut s, mut also) = (Selection::None, Vec::new());
    multi_click(&mut s, &mut also, st("A"), false);
    assert_eq!((s.clone(), also.clone()), (st("A"), vec![]));
    multi_click(&mut s, &mut also, st("B"), false);
    multi_click(&mut s, &mut also, st("B"), false);
    assert_eq!((s.clone(), also.clone()), (st("B"), vec![st("A")]));
    multi_click(&mut s, &mut also, Selection::None, true);
    assert_eq!((s.clone(), also.clone()), (st("B"), vec![st("A")]));
    multi_click(&mut s, &mut also, st("B"), true);
    assert_eq!((s.clone(), also.clone()), (st("A"), vec![]));
    multi_click(&mut s, &mut also, st("A"), true);
    assert_eq!((s, also), (Selection::None, vec![]));
}
