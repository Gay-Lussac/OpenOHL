// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Merges where a side numbered the structures on ([`crate::renumbered`]).

use super::*;
use crate::versions::{Choices, Side};

/// A project of the example line with a revision, and a branch `alt` there.
fn with_branch(name: &str) -> Session {
    let dir = crate::temp_dirs::removed_at_end(
        std::env::temp_dir().join(format!("ohl-renumbered-{}-{name}", std::process::id())),
    );
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("p.ohl");
    std::fs::remove_file(&path).ok();
    let line = Line::load(
        &Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../examples/synthetic-line/synthetic-line.ohl.json"),
    )
    .unwrap();
    let mut s = Session::open(&path).unwrap();
    s.import(&line, "ana").unwrap();
    s.commit("ana", "as imported").unwrap();
    s.create_branch("ana", "alt", None).unwrap();
    s
}

fn rename(s: &mut Session, id: &str, new_id: &str) {
    s.apply(
        "ana",
        Command::Rename {
            kind: Kind::Structure,
            id: id.into(),
            new_id: new_id.into(),
        },
    )
    .unwrap();
}

/// Something said of T7.
fn change_t7(s: &mut Session) {
    let mut value = s.objects[&(Kind::Structure, "T7".to_owned())].value.value();
    value["description"] = "seen on site".into();
    s.apply(
        "ana",
        Command::Put {
            kind: Kind::Structure,
            id: "T7".into(),
            value,
            ord: None,
        },
    )
    .unwrap();
}

/// The structures by id: where each stands and what is said of it.
fn structures(s: &Session) -> Vec<(String, [f64; 3], String)> {
    (s.line().structures.iter())
        .map(|t| (t.id.clone(), t.position, t.description.clone()))
        .collect()
}

/// The pylons numbered on by one here, one of them changed on the branch:
/// the change is the pylon's, whatever its number is now. By id it went to
/// the pylon called T7 now, without a word. Either way round.
#[test]
fn a_change_follows_its_pylon_when_the_numbers_moved_on() {
    for renumbered_here in [true, false] {
        let mut s = with_branch(if renumbered_here { "on-a" } else { "on-b" });
        let at = |s: &Session, id: &str| s.line().structure(id).unwrap().position;
        let (t6, t7) = (at(&s, "T6"), at(&s, "T7"));
        let count = s.line().structures.len();
        let sections = s.line().sections.clone();
        for (line, renumber) in [("main", renumbered_here), ("alt", !renumbered_here)] {
            s.checkout("ana", line).unwrap();
            if renumber {
                rename(&mut s, "T7", "T7X");
                rename(&mut s, "T6", "T7");
            } else {
                change_t7(&mut s);
            }
            s.commit("ana", "changed").unwrap();
        }
        s.checkout("ana", "main").unwrap();
        let plan = s.merge_plan("alt", &Choices::new()).unwrap();
        assert!(plan.conflicts.is_empty(), "{:?}", plan.conflicts);
        s.merge("ana", "alt", None, &Choices::new()).unwrap();
        assert_eq!(s.line().structures.len(), count);
        assert_eq!((at(&s, "T7"), at(&s, "T7X")), (t6, t7));
        for (id, _, said) in structures(&s) {
            let expected = if id == "T7X" { "seen on site" } else { "" };
            assert_eq!(said, expected, "{id}");
        }
        // The wires hang where they hung.
        for (was, now) in sections.iter().zip(&s.line().sections) {
            for (a, b) in was.points.iter().zip(&now.points) {
                let new = match a.structure.as_str() {
                    "T6" => "T7",
                    "T7" => "T7X",
                    other => other,
                };
                assert_eq!((new, a.set), (b.structure.as_str(), b.set));
            }
        }
    }
}

/// One pylon given another number on each branch: one question, about the
/// pylon, and one pylon after it. Before: two pylons at one place.
#[test]
fn one_pylon_renamed_on_both_sides_is_a_choice() {
    for (side, id) in [(Side::Ours, "T6A"), (Side::Theirs, "T6B")] {
        let mut s = with_branch(&format!("two-{id}"));
        let at = s.line().structure("T6").unwrap().position;
        let count = s.line().structures.len();
        for (line, new) in [("main", "T6A"), ("alt", "T6B")] {
            s.checkout("ana", line).unwrap();
            rename(&mut s, "T6", new);
            s.commit("ana", "renamed").unwrap();
        }
        s.checkout("ana", "main").unwrap();
        let plan = s.merge_plan("alt", &Choices::new()).unwrap();
        let keys: Vec<&str> = plan.conflicts.iter().map(|c| c.key.as_str()).collect();
        assert_eq!(keys, ["structure:T6/id"]);
        assert!(s.merge("ana", "alt", None, &Choices::new()).is_err());
        let choices: Choices = [("structure:T6/id".to_owned(), side)].into();
        s.merge("ana", "alt", None, &choices).unwrap();
        assert_eq!(s.line().structures.len(), count);
        let there: Vec<String> = (s.line().structures.iter())
            .filter(|t| t.position == at)
            .map(|t| t.id.clone())
            .collect();
        assert_eq!(there, [id]);
    }
}

/// Each side gives the number T9 to a pylon of its own: ours keeps it, the
/// other comes in under a free one, and it is said.
#[test]
fn one_number_given_to_two_pylons_is_said() {
    let mut s = with_branch("same-number");
    let count = s.line().structures.len();
    let at = |s: &Session, id: &str| s.line().structure(id).unwrap().position;
    let (t5, t6) = (at(&s, "T5"), at(&s, "T6"));
    // (T6 → T7 with T7 → T7X makes the numbers move on.)
    for (line, names) in [
        (
            "main",
            [("T5", "T90"), ("T7", "T7X"), ("T6", "T7")].as_slice(),
        ),
        ("alt", [("T6", "T90")].as_slice()),
    ] {
        s.checkout("ana", line).unwrap();
        for (id, new) in names {
            rename(&mut s, id, new);
        }
        s.commit("ana", "renamed").unwrap();
    }
    s.checkout("ana", "main").unwrap();
    // T6 is T7 here and T90 there: theirs is chosen.
    let choices: Choices = [("structure:T6/id".to_owned(), Side::Theirs)].into();
    let plan = s.merge_plan("alt", &choices).unwrap();
    let beside: Vec<Option<&str>> = (plan.conflicts.iter())
        .map(|c| c.keep_both.as_deref())
        .collect();
    assert!(beside.contains(&Some("T90 (2)")), "{:?}", plan.conflicts);
    s.merge("ana", "alt", None, &choices).unwrap();
    assert_eq!(s.line().structures.len(), count);
    let mut both = [at(&s, "T90"), at(&s, "T90 (2)")];
    both.sort_by(|a, b| a[0].total_cmp(&b[0]));
    let mut were = [t5, t6];
    were.sort_by(|a, b| a[0].total_cmp(&b[0]));
    assert_eq!(both, were);
}
