// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use ohl_line::Line;

use super::*;
use crate::parts::{PartsLibrary, parts_bill};

fn ex() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/synthetic-line")
}

/// The typed example line, its text changed by `edit` first.
fn typed_line_with(edit: impl Fn(String) -> String) -> Line {
    let text = std::fs::read_to_string(ex().join("synthetic-line-typed.ohl.json")).unwrap();
    let line = Line::from_json(&edit(text)).unwrap();
    let types = ohl_structures::StructureLibrary::load_dir(&ex().join("Structures")).unwrap();
    line.resolve(&types, &ohl_structures::InsulatorLibrary::default())
        .unwrap()
}

fn example() -> PartsLibrary {
    PartsLibrary::load(&ex().join("parts.ohlparts")).unwrap()
}

fn structure<'a>(line: &'a mut Line, id: &str) -> &'a mut ohl_line::Structure {
    line.structures.iter_mut().find(|s| s.id == id).unwrap()
}

/// The as-built line: the example with T4 numbered `T4-old` (sections
/// too) and an old structure `T9` (type-02, no wires) that the plan
/// takes down.
fn as_built() -> Line {
    let mut line = typed_line_with(|t| t.replace("\"T4\"", "\"T4-old\""));
    let mut old = line
        .structures
        .iter()
        .find(|s| s.id == "T2")
        .unwrap()
        .clone();
    old.id = "T9".into();
    old.position = [150.0, -40.0, 500.0];
    line.structures.push(old);
    line
}

/// The planned line: the example with T2 moved 12 m, T3 of type-02, T4
/// 0.2 m off its old place (numbered T4, the as-built line's T4-old),
/// and a new T8 (type-02).
fn as_planned() -> Line {
    let mut line = typed_line_with(|t| t);
    structure(&mut line, "T2").position[0] += 12.0;
    structure(&mut line, "T3").structure_type = Some("type-02".into());
    structure(&mut line, "T4").position[1] += 0.2;
    let mut new = line
        .structures
        .iter()
        .find(|s| s.id == "T2")
        .unwrap()
        .clone();
    new.id = "T8".into();
    new.position = [470.0, 0.0, 500.0];
    line.structures.push(new);
    line
}

fn compare(planned: &Line, built: &Line, tol: Tolerance) -> (DifferenceBill, PartsBill, PartsBill) {
    let lib = example();
    let p = parts_bill(planned, &lib);
    let b = parts_bill(built, &lib);
    (difference(planned, &p, built, &b, "main", tol), p, b)
}

fn status_of(d: &DifferenceBill, id: &str) -> StructureStatus {
    d.structures
        .iter()
        .find(|s| s.structure == id)
        .unwrap_or_else(|| panic!("{id} not in {:?}", d.structures))
        .clone()
}

/// Per part: the quantities of the actions given.
fn sum(d: &DifferenceBill, actions: &[Action]) -> BTreeMap<String, f64> {
    let mut out = BTreeMap::new();
    for t in d.totals.iter().filter(|t| actions.contains(&t.action)) {
        *out.entry(t.part.clone()).or_insert(0.0) += t.quantity;
    }
    out
}

fn totals(b: &PartsBill) -> BTreeMap<String, f64> {
    b.totals
        .iter()
        .map(|t| (t.part.clone(), t.quantity))
        .collect()
}

fn close(a: &BTreeMap<String, f64>, b: &BTreeMap<String, f64>) {
    assert_eq!(
        a.keys().collect::<Vec<_>>(),
        b.keys().collect::<Vec<_>>(),
        "{a:?} {b:?}"
    );
    for (k, x) in a {
        assert!((x - b[k]).abs() < 1e-9, "{k}: {x} {}", b[k]);
    }
}

/// Each status from the two lines, by hand: T8 new, T9 removed, T2 moved
/// 12 m, T3 type changed, T4 matched by place with T4-old (0.2 m, said),
/// T1, T5–T7 existing.
#[test]
fn statuses_by_hand() {
    let (d, _, _) = compare(&as_planned(), &as_built(), Tolerance::default());
    assert_eq!(status_of(&d, "T8").status, Status::New);
    assert_eq!(status_of(&d, "T9").status, Status::Removed);
    assert_eq!(status_of(&d, "T9").before.as_deref(), Some("type-02"));
    let t2 = status_of(&d, "T2");
    assert_eq!(t2.status, Status::Moved);
    assert!((t2.moved_m.unwrap() - 12.0).abs() < 1e-9);
    let t3 = status_of(&d, "T3");
    assert_eq!(t3.status, Status::TypeChanged);
    assert_eq!(
        (t3.before.as_deref(), t3.after.as_deref()),
        (Some("type-03"), Some("type-02"))
    );
    let t4 = status_of(&d, "T4");
    assert_eq!(t4.status, Status::Existing);
    assert_eq!(t4.matched_by, Some(MatchedBy::Place));
    assert_eq!(t4.compared.as_deref(), Some("T4-old"));
    assert!(d.notes.iter().any(|n| n.text
        == "T4: matched by place with T4-old of main (0.20 m apart): read as the same \
            structure, renumbered"));
    for id in ["T1", "T5", "T6", "T7"] {
        let s = status_of(&d, id);
        assert_eq!(s.status, Status::Existing, "{id}");
        assert_eq!(s.matched_by, Some(MatchedBy::Id));
    }
    assert_eq!(d.structures.len(), 9);
    // The planned line's structures in its order, then the removed one.
    assert_eq!(d.structures.last().unwrap().structure, "T9");
    assert_eq!(
        d.counts_text(),
        "1 new, 5 existing, 1 moved, 1 type changed, 1 removed"
    );
}

/// What is done with each part, by hand, and the sums: the planned
/// line's bill is what is kept, re-used and ordered; the as-built line's
/// what is kept, re-used and dismantled.
#[test]
fn actions_add_up_to_each_lines_bill() {
    let (d, p, b) = compare(&as_planned(), &as_built(), Tolerance::default());
    close(
        &sum(&d, &[Action::Keep, Action::Reuse, Action::Order]),
        &totals(&p),
    );
    close(
        &sum(&d, &[Action::Keep, Action::Reuse, Action::Dismantle]),
        &totals(&b),
    );
    let body = |a: Action| {
        d.totals
            .iter()
            .find(|t| t.action == a && t.part == "EX-BODY-02")
            .map(|t| (t.quantity, t.structures.clone()))
    };
    // Bodies of type 02: T8 and T3 ordered; T9 dismantled; T2 re-used;
    // T4 kept. T3's old body (type 03) dismantled.
    assert_eq!(
        body(Action::Order),
        Some((2.0, vec!["T3".into(), "T8".into()]))
    );
    assert_eq!(body(Action::Dismantle), Some((1.0, vec!["T9".into()])));
    assert_eq!(body(Action::Reuse), Some((1.0, vec!["T2".into()])));
    assert_eq!(body(Action::Keep), Some((1.0, vec!["T4".into()])));
    let old03 = d
        .totals
        .iter()
        .find(|t| t.action == Action::Dismantle && t.part == "EX-BODY-03")
        .unwrap();
    assert_eq!(old03.structures, vec!["T3"]);
    // Rows keep their source; a moved structure's rows are all re-used.
    assert!(
        d.rows
            .iter()
            .filter(|r| r.structure == "T2")
            .all(|r| r.action == Action::Reuse && r.status == Status::Moved)
    );
    assert!(d.rows.iter().any(|r| r.structure == "T3"
        && r.source == "structure type type-03"
        && r.action == Action::Dismantle));
    // Masses follow the quantities.
    for r in &d.rows {
        if r.part == "EX-BODY-02" {
            assert_eq!(r.mass_kg, Some(4200.0 * r.quantity));
        }
    }
    // Nothing of the lines' notes dropped: the as-built's marked.
    for n in &p.notes {
        assert!(d.notes.contains(n), "{n:?}");
    }
    for n in &b.notes {
        assert!(
            d.notes
                .iter()
                .any(|m| m.text == format!("main: {}", n.text))
        );
    }
}

/// An existing structure whose parts differ (the as-built library gave
/// it one danger sign more): the common part kept, the rest dismantled.
#[test]
fn existing_structure_keeps_what_both_give() {
    let line = typed_line_with(|t| t);
    let ours = example();
    let text = std::fs::read_to_string(ex().join("parts.ohlparts")).unwrap();
    let theirs_text = text.replacen(
        "[[structure_type]]\ntype = \"type-01\"\nitems = [",
        "[[structure_type]]\ntype = \"type-01\"\nitems = [\n  { part = \"EX-SIGN-DANGER\", \
         quantity = 1 },",
        1,
    );
    assert_ne!(theirs_text, text, "the example's type-01 list moved");
    let theirs = PartsLibrary::from_texts(&[("old.ohlparts".into(), theirs_text)]).unwrap();
    let p = parts_bill(&line, &ours);
    let b = parts_bill(&line, &theirs);
    let d = difference(&line, &p, &line, &b, "rev A", Tolerance::default());
    assert!(d.structures.iter().all(|s| s.status == Status::Existing));
    let dismantled: Vec<&StatusRow> = d
        .rows
        .iter()
        .filter(|r| r.action == Action::Dismantle)
        .collect();
    assert_eq!(dismantled.len(), 1, "{dismantled:?}");
    assert_eq!(dismantled[0].structure, "T1");
    assert_eq!(dismantled[0].part, "EX-SIGN-DANGER");
    assert_eq!(dismantled[0].quantity, 1.0);
    assert!(d.rows.iter().all(|r| r.action != Action::Order));
    assert_eq!(d.compared_library, vec!["old.ohlparts".to_owned()]);
}

/// Two unmatched structures of the as-built line within the tolerance of
/// one planned structure: ambiguous, not matched — new and removed, said.
#[test]
fn ambiguous_place_is_said_not_matched() {
    let planned = typed_line_with(|t| t);
    let mut built = planned.clone();
    let mut a = structure(&mut built, "T1").clone();
    built.structures.retain(|s| s.id != "T1");
    a.id = "A".into();
    a.position[0] += 0.1;
    let mut b = a.clone();
    b.id = "B".into();
    b.position[0] -= 0.2;
    built.structures.push(a);
    built.structures.push(b);
    let (d, _, _) = compare(&planned, &built, Tolerance::default());
    assert_eq!(status_of(&d, "T1").status, Status::New);
    assert_eq!(status_of(&d, "A").status, Status::Removed);
    assert_eq!(status_of(&d, "B").status, Status::Removed);
    assert!(
        d.notes.iter().any(|n| n.structure.as_deref() == Some("T1")
            && n.text
                .starts_with("T1: A and B of main stand within 0.5 m of it: not matched")),
        "{:?}",
        d.notes
    );
    // One further away than the tolerance: not matched, and nothing said.
    let tight = Tolerance {
        place_m: 0.05,
        angle_deg: 1.0,
    };
    let (d, _, _) = compare(&planned, &built, tight);
    assert!(d.notes.iter().all(|n| !n.text.contains("matched")));
    assert_eq!(status_of(&d, "T1").status, Status::New);
}

/// Turned by more than the angle tolerance: moved; by less: existing.
#[test]
fn turned_structure_is_moved() {
    let built = typed_line_with(|t| t);
    let mut planned = built.clone();
    structure(&mut planned, "T6").orientation_deg += 359.5;
    structure(&mut planned, "T7").orientation_deg += 2.0;
    let (d, _, _) = compare(&planned, &built, Tolerance::default());
    let t6 = status_of(&d, "T6");
    assert_eq!(t6.status, Status::Existing);
    assert!((t6.turned_deg.unwrap() + 0.5).abs() < 1e-9);
    assert_eq!(status_of(&d, "T7").status, Status::Moved);
}

/// A bill per status, per route and per structure; the exports.
#[test]
fn per_status_route_and_exports() {
    let (d, p, _) = compare(&as_planned(), &as_built(), Tolerance::default());
    let new = d.only_statuses(&[Status::New]);
    assert_eq!(new.scope, "line, new");
    assert_eq!(new.structures.len(), 1);
    assert!(new.rows.iter().all(|r| r.structure == "T8"));
    assert!(new.totals.iter().all(|t| t.action == Action::Order));
    let removed = d.only_statuses(&[Status::Removed, Status::TypeChanged]);
    assert_eq!(
        removed
            .structures
            .iter()
            .map(|s| s.structure.as_str())
            .collect::<Vec<_>>(),
        vec!["T3", "T9"]
    );
    // The T4 note (matched by place) stays with T4.
    let t4 = d.for_structures(&["T4-old".to_owned()]);
    assert_eq!(t4.structures.len(), 1);
    assert!(t4.notes.iter().any(|n| n.text.contains("T4-old")));
    let branch = d.for_route("branch");
    assert!(!branch.structures.is_empty());
    assert!(
        branch
            .structures
            .iter()
            .all(|s| s.routes.iter().any(|r| r == "branch"))
    );
    assert_eq!(Status::parse("type changed"), Some(Status::TypeChanged));
    assert_eq!(Status::parse("type-changed"), Some(Status::TypeChanged));
    assert_eq!(Status::parse("gone"), None);
    // CSVs: headers, one line per row and total, notes last.
    let rows = d.rows_csv();
    let mut lines = rows.lines();
    assert!(
        lines
            .next()
            .unwrap()
            .starts_with(&format!("{},key:", DifferenceBill::ROWS_HEADER))
    );
    assert!(rows.contains("\nT8,,new,order,"));
    assert!(rows.contains("\nT4,T4-old,existing,keep,"));
    assert_eq!(
        d.totals_csv()
            .lines()
            .filter(|l| !l.starts_with('#') && !l.starts_with("\"#"))
            .count(),
        d.totals.len() + 1
    );
    let st = d.structures_csv();
    assert!(
        st.contains("\nT2,,moved,id,12.00,0.0,type-02,type-02,main\n"),
        "{st}"
    );
    assert!(st.contains("\nT9,,removed,,,,type-02,,"), "{st}");
    // The exchange file: version 2, the planned bill as in version 1 and
    // the comparison beside it.
    let json = serde_json::to_value(p.exchange_with(Some(&d))).unwrap();
    assert_eq!(json["version"], 2);
    assert_eq!(json["totals"], serde_json::to_value(&p.totals).unwrap());
    assert_eq!(json["compared"]["with"], "main");
    assert_eq!(json["compared"]["tolerance_m"], 0.5);
    assert_eq!(json["compared"]["structures"][0]["status"], "existing");
    assert!(
        json["compared"]["totals"]
            .as_array()
            .unwrap()
            .iter()
            .any(|t| t["action"] == "reuse")
    );
    let plain = serde_json::to_value(p.exchange()).unwrap();
    assert!(plain.get("compared").is_none());
    assert!(d.text().contains("re-use:\n"));
    assert!(
        Tolerance {
            place_m: -1.0,
            angle_deg: 1.0
        }
        .check()
        .is_err()
    );
}

/// Several hundred structures (made here, nothing real): 800 of type 02
/// every 300 m, the plan renumbering every structure (each matched by
/// place: the most work the matching does), turning every tenth by 5°,
/// changing every seventh's type, dropping the last 20 and adding 30. The
/// time of the comparison is printed (`--nocapture`); the bills' sums
/// hold.
#[test]
fn several_hundred_structures() {
    let base = typed_line_with(|t| t);
    let proto = base
        .structures
        .iter()
        .find(|s| s.id == "T2")
        .unwrap()
        .clone();
    let mut built = base.clone();
    built.sections.clear();
    built.structures = (0..800)
        .map(|k| {
            let mut s = proto.clone();
            s.id = format!("S{k}");
            s.position = [300.0 * k as f64, 0.0, 500.0];
            s
        })
        .collect();
    let mut planned = built.clone();
    planned.structures.truncate(780);
    for (k, s) in planned.structures.iter_mut().enumerate() {
        s.id = format!("P{k}");
        if k % 10 == 0 {
            s.orientation_deg += 5.0;
        }
        if k % 7 == 0 {
            s.structure_type = Some("type-03".into());
        }
    }
    for k in 0..30 {
        let mut s = proto.clone();
        s.id = format!("N{k}");
        s.position = [300.0 * k as f64 + 150.0, 0.0, 500.0];
        planned.structures.push(s);
    }
    let lib = example();
    let started = std::time::Instant::now();
    let p = parts_bill(&planned, &lib);
    let b = parts_bill(&built, &lib);
    let bills = started.elapsed();
    let d = difference(&planned, &p, &built, &b, "main", Tolerance::default());
    let compared = started.elapsed() - bills;
    eprintln!(
        "several hundred structures: two bills {bills:.2?}, difference {compared:.2?} ({} rows)",
        d.rows.len()
    );
    let counts: BTreeMap<Status, usize> = d.counts().into_iter().collect();
    assert_eq!(counts[&Status::New], 30);
    assert_eq!(counts[&Status::Removed], 20);
    // Of 780 matched: every 7th type changed (112), of the rest every
    // 10th turned (78 less the 12 that are also a 7th: 66), else existing.
    assert_eq!(counts[&Status::TypeChanged], 112);
    assert_eq!(counts[&Status::Moved], 66);
    assert_eq!(counts[&Status::Existing], 780 - 112 - 66);
    close(
        &sum(&d, &[Action::Keep, Action::Reuse, Action::Order]),
        &totals(&p),
    );
    close(
        &sum(&d, &[Action::Keep, Action::Reuse, Action::Dismantle]),
        &totals(&b),
    );
    assert_eq!(
        d.notes
            .iter()
            .filter(|n| n.text.contains("matched by place"))
            .count(),
        780
    );
}
