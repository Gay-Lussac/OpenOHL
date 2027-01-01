// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Apply of a table never makes one object of two: two rows left with one
//! id are named, and nothing is changed.

use super::objects::apply_table;
use super::*;
use crate::tables::{TableKind, TablePage};

/// The example with three free-standing structures and three of every other
/// kind with an id.
fn harness(name: &str) -> Harness<'static, App> {
    let model = synthetic_project_with(name, |line| {
        for (id, x) in [("P1", 100.0), ("P2", 200.0), ("P3", 300.0)] {
            let mut p = ohl_line::Structure::new(id, [x, 5000.0, 0.0]);
            p.description = format!("first {id}");
            line.structures.push(p);
        }
        for id in ["sysB", "sysC"] {
            let mut b = line.systems[0].clone();
            b.id = id.into();
            line.systems.push(b);
        }
        for id in ["J2", "J3"] {
            let mut j = line.jumpers[0].clone();
            j.id = id.into();
            line.jumpers.push(j);
        }
        line.routes.push(ohl_line::Route::new("third", "third"));
        (line.alignments).push(ohl_line::Alignment::new("third", "third", Vec::new()));
        for (id, system) in [("C1", "ex220"), ("C2", "sysB"), ("C3", "sysC")] {
            line.circuits.push(ohl_line::circuits::Circuit {
                id: id.into(),
                name: format!("circuit {id}"),
                system: Some(system.into()),
                description: String::new(),
            });
        }
    });
    let mut h = Harness::builder()
        .with_size(egui::vec2(1500.0, 950.0))
        .build_eframe(|_| App::with_model(model, None));
    h.run();
    h
}

type Pairs = &'static [(&'static str, &'static str)];

/// Fills table `kind`: rows given another id, rows added (one copied, given
/// an id).
fn fill(h: &mut Harness<'_, App>, kind: TableKind, renamed: Pairs, added: Pairs) {
    let r = h.state_mut().ready().unwrap();
    let rows = kind.rows(&r.model, r.case);
    let mut page = TablePage::default();
    for (key, to) in renamed {
        page.set(key, 0, to, key);
    }
    for (from, id) in added {
        let mut cells = rows.iter().find(|x| x.key == *from).unwrap().cells.clone();
        cells[0] = (*id).into();
        page.added.push(cells);
    }
    r.tables.insert(kind, page);
}

#[test]
fn two_rows_with_one_id_are_refused_naming_both() {
    use TableKind as T;
    let mut h = harness("tables-one-id");
    let two: [(T, &str, Pairs, &str); 7] = [
        (
            T::Structures,
            "structure",
            &[("P1", "X"), ("P2", "X")],
            "P3",
        ),
        (T::Sections, "section", &[("S1", "X"), ("S2", "X")], "S3"),
        (
            T::Jumpers,
            "jumper",
            &[("J-T3-branch", "X"), ("J2", "X")],
            "J3",
        ),
        (
            T::Routes,
            "route",
            &[("main", "X"), ("branch", "X")],
            "third",
        ),
        (
            T::Alignments,
            "alignment",
            &[("main", "X"), ("branch", "X")],
            "third",
        ),
        (
            T::Systems,
            "system",
            &[("ex220", "X"), ("sysB", "X")],
            "sysC",
        ),
        (T::Circuits, "circuit", &[("C1", "X"), ("C2", "X")], "C3"),
    ];
    for (kind, what, renamed, other) in two {
        let (a, b) = (renamed[0].0, renamed[1].0);
        let to_there: Pairs = Vec::leak(vec![(a, b)]);
        let one: Pairs = Vec::leak(vec![(a, "X")]);
        let new: Pairs = Vec::leak(vec![(b, "X")]);
        let news: Pairs = Vec::leak(vec![(a, "X"), (b, "X")]);
        let on_one_there: Pairs = Vec::leak(vec![(a, other)]);
        let cases = [
            (
                renamed,
                &[][..],
                format!("{what}s {a} and {b} are both given the id X"),
            ),
            (
                to_there,
                &[][..],
                format!("{what} {a} cannot have the id {b}: there is a {what} {b}"),
            ),
            (
                one,
                new,
                format!("{what} {a} and a new row are both given the id X"),
            ),
            (&[][..], news, "two new rows have the id X".to_owned()),
            (
                &[][..],
                on_one_there,
                format!("a new row has the id {other}: there is a {what} {other}"),
            ),
        ];
        for (renamed, added, says) in cases {
            let before = {
                let r = h.state_mut().ready().unwrap();
                r.model.session().unwrap().line().clone()
            };
            fill(&mut h, kind, renamed, added);
            // (Rows are listed in the line's order: the two named either
            // way round.)
            let e = apply_table(&mut h, kind, true).unwrap_err();
            let turned = says.replace(&format!("{a} and {b}"), &format!("{b} and {a}"));
            assert!(
                e.contains(&says) || e.contains(&turned),
                "{kind:?}: {e} ({says})"
            );
            let r = h.state_mut().ready().unwrap();
            assert_eq!(
                *r.model.session().unwrap().line(),
                before,
                "{kind:?}: {says}"
            );
        }
    }
}

/// Two rows given two ids: both there after, in one step for Undo.
#[test]
fn two_rows_with_two_ids_are_applied() {
    let mut h = harness("tables-two-ids");
    let count = |h: &mut Harness<'_, App>| {
        let r = h.state_mut().ready().unwrap();
        let line = r.model.session().unwrap().line();
        let has = |id: &str| line.structure(id).is_some();
        (
            line.structures.len(),
            has("X"),
            has("Y"),
            has("Z"),
            has("P1"),
        )
    };
    let (n, ..) = count(&mut h);
    fill(
        &mut h,
        TableKind::Structures,
        &[("P1", "X"), ("P2", "Y")],
        &[("P3", "Z")],
    );
    apply_table(&mut h, TableKind::Structures, true).unwrap();
    assert_eq!(count(&mut h), (n + 1, true, true, true, false));
    h.state_mut().ready().unwrap().model.undo().unwrap();
    assert_eq!(count(&mut h), (n, false, false, false, true));
}

/// A gap closed and two ids exchanged in one Apply, whatever the order of
/// the rows, with other cells of the same rows changed: one step for Undo.
#[test]
fn ids_are_handed_on_in_one_apply() {
    let mut h = harness("tables-handed-on");
    let kind = TableKind::Structures;
    let standing = |h: &mut Harness<'_, App>| -> Vec<(String, f64, String)> {
        let r = h.state_mut().ready().unwrap();
        (r.model.session().unwrap().line().structures.iter())
            .filter(|s| s.position[1] == 5000.0)
            .map(|s| (s.id.clone(), s.position[0], s.description.clone()))
            .collect()
    };
    let before = standing(&mut h);
    let of = |list: &[(&str, f64, &str)]| -> Vec<(String, f64, String)> {
        (list.iter())
            .map(|(id, x, d)| ((*id).to_owned(), *x, (*d).to_owned()))
            .collect()
    };
    fill(&mut h, kind, &[("P2", "P1"), ("P3", "P2")], &[]);
    let east = kind
        .columns()
        .iter()
        .position(|c| c.0.starts_with("E"))
        .unwrap();
    {
        let r = h.state_mut().ready().unwrap();
        let page = r.tables.get_mut(&kind).unwrap();
        page.deleted.insert("P1".into());
        page.set("P3", east, "350", "300");
    }
    apply_table(&mut h, kind, true).unwrap();
    let want = of(&[("P1", 200.0, "first P2"), ("P2", 350.0, "first P3")]);
    assert_eq!(standing(&mut h), want);
    h.state_mut().ready().unwrap().model.undo().unwrap();
    assert_eq!(standing(&mut h), before);
    // Three in a ring.
    let ring: Pairs = &[("P1", "P2"), ("P2", "P3"), ("P3", "P1")];
    fill(&mut h, kind, ring, &[]);
    apply_table(&mut h, kind, true).unwrap();
    let want = of(&[
        ("P2", 100.0, "first P1"),
        ("P3", 200.0, "first P2"),
        ("P1", 300.0, "first P3"),
    ]);
    assert_eq!(standing(&mut h), want);
    h.state_mut().ready().unwrap().model.undo().unwrap();
    assert_eq!(standing(&mut h), before);
}

/// A new alignment point typed on two rows: at one place it is one point on
/// both alignments; at two places it is refused.
#[test]
fn a_new_point_is_at_one_place() {
    let mut h = harness("tables-one-point");
    let kind = TableKind::AlignmentPoints;
    let row = |alignment: &str, east: &str| -> Vec<String> {
        let mut cells = vec![String::new(); kind.columns().len()];
        cells[0] = alignment.into();
        cells[2] = "NEW".into();
        cells[3] = east.into();
        cells[4] = "5000".into();
        cells[5] = "0".into();
        cells
    };
    for (second, done) in [("960", false), ("950", true)] {
        let mut page = TablePage::default();
        page.added = vec![row("main", "950"), row("branch", second)];
        h.state_mut().ready().unwrap().tables.insert(kind, page);
        let out = apply_table(&mut h, kind, true);
        let r = h.state_mut().ready().unwrap();
        let there = (r.model.session().unwrap().line())
            .alignment_point("NEW")
            .is_some();
        assert_eq!(there, done, "{out:?}");
        match out {
            Ok(()) => assert!(done),
            Err(e) => assert!(
                e.contains("the new point NEW is given at two places"),
                "{e}"
            ),
        }
    }
}
