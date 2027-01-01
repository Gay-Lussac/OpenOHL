// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The loads typed and the load cases made for one structure go where the
//! structure goes: renamed with it (also in a chain and in a swap of two
//! names), deleted with it, brought back by one undo, and never taken by
//! the next structure of the name. Every number is INVENTED (the synthetic
//! example line).

use std::path::Path;

use ohl_line::Line;
use ohl_session::collab::Grant;
use ohl_session::versions::Choices;
use ohl_session::{Command, Kind, Role, Session};

#[path = "../../../tools/test_temp_dirs.rs"]
mod temp_dirs;

fn project(name: &str) -> Session {
    let dir = temp_dirs::removed_at_end(
        std::env::temp_dir().join(format!("ohl-loads-follow-{}-{name}", std::process::id())),
    );
    std::fs::create_dir_all(&dir).unwrap();
    let line = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../examples/synthetic-line/synthetic-line.ohl.json");
    let mut s = Session::open(&dir.join("p.ohl")).unwrap();
    s.import(&Line::load(&line).unwrap(), "ana").unwrap();
    s
}

/// A table of loads with force `n`; of `id`, where given.
fn table(n: u32, id: Option<&str>) -> String {
    match id {
        Some(id) => format!("case,transverse,structure\nwind,{n},{id}\n"),
        None => format!("case,transverse\nwind,{n}\n"),
    }
}

fn keep(s: &mut Session, name: &str, text: &str) {
    s.put_library_file("ana", "loads", name, text).unwrap();
}

/// The files of loads, by name.
fn files(s: &Session) -> Vec<(String, String)> {
    s.library_files("loads").unwrap()
}

fn text(s: &Session, name: &str) -> Option<String> {
    files(s).into_iter().find(|f| f.0 == name).map(|f| f.1)
}

fn rename(id: &str, to: &str) -> Command {
    Command::Rename {
        kind: Kind::Structure,
        id: id.into(),
        new_id: to.into(),
    }
}

#[test]
fn a_chain_and_a_swap_of_names_keep_every_structures_loads() {
    let mut s = project("chain");
    keep(&mut s, "a.T2.loads.csv", &table(2, Some("T2")));
    // One of before 2026-12-24: it does not say whose it is.
    keep(&mut s, "a.T3.loads.csv", &table(3, None));
    keep(
        &mut s,
        "a.T3.made-cases.toml",
        "format = \"x\"\nstructure = \"T3\" # whose\n",
    );
    keep(&mut s, "a.loads.csv", &table(9, None));
    let before = files(&s);
    // T3 to T9, T2 to T3.
    s.apply("ana", rename("T3", "T9")).unwrap();
    let one = files(&s);
    s.apply("ana", rename("T2", "T3")).unwrap();
    assert_eq!(text(&s, "a.T9.loads.csv").unwrap(), table(3, Some("T9")));
    assert_eq!(text(&s, "a.T3.loads.csv").unwrap(), table(2, Some("T3")));
    assert_eq!(text(&s, "a.T2.loads.csv"), None);
    let made = text(&s, "a.T9.made-cases.toml").unwrap();
    assert!(made.contains("structure = \"T9\""), "{made}");
    assert_eq!(text(&s, "a.T3.made-cases.toml"), None);
    // The type's own loads are nobody's of the line.
    assert_eq!(text(&s, "a.loads.csv").unwrap(), table(9, None));
    // Swapped back through a third name.
    for (from, to) in [("T3", "tmp"), ("T9", "T3"), ("tmp", "T9")] {
        s.apply("ana", rename(from, to)).unwrap();
    }
    assert_eq!(text(&s, "a.T9.loads.csv").unwrap(), table(2, Some("T9")));
    assert_eq!(text(&s, "a.T3.loads.csv").unwrap(), table(3, Some("T3")));
    assert_eq!(files(&s).len(), 4);
    // Each rename is one undo.
    for _ in 0..4 {
        s.undo("ana").unwrap();
    }
    assert_eq!(files(&s), one);
    s.undo("ana").unwrap();
    assert_eq!(files(&s), before);
    assert!(s.line().structure("T3").is_some());
    s.redo("ana").unwrap();
    assert_eq!(files(&s), one);
}

#[test]
fn a_deleted_structures_loads_go_with_it_and_a_new_one_starts_without() {
    let mut s = project("delete");
    keep(&mut s, "a.T3.loads.csv", &table(3, Some("T3")));
    let t3 = serde_json::to_value(s.line().structure("T3").unwrap()).unwrap();
    let before = files(&s);
    let a = s
        .apply(
            "ana",
            Command::DeleteStructure {
                id: "T3".into(),
                confirm: true,
            },
        )
        .unwrap();
    assert!(files(&s).is_empty());
    assert!(a.notice.unwrap().contains("a.T3.loads.csv"));
    s.undo("ana").unwrap();
    assert_eq!(files(&s), before);
    s.redo("ana").unwrap();
    // One left under the name all the same (an older project): the new T3
    // does not take it, and that is said.
    keep(&mut s, "a.T3.loads.csv", &table(3, None));
    let put = Command::Put {
        kind: Kind::Structure,
        id: "T3".into(),
        value: t3,
        ord: None,
    };
    let a = s.apply("ana", put).unwrap();
    assert!(a.notice.unwrap().contains("a.T3.loads.csv"));
    assert!(files(&s).is_empty());
}

#[test]
fn a_file_that_can_be_of_two_is_nobodys() {
    let mut s = project("two");
    s.apply("ana", rename("T2", "T1/2")).unwrap();
    s.apply("ana", rename("T3", "T1.2")).unwrap();
    keep(&mut s, "a.T1_2.loads.csv", &table(1, None));
    let before = files(&s);
    let a = s.apply("ana", rename("T1/2", "N7")).unwrap();
    let said = a.notice.unwrap();
    assert!(said.contains("T1/2") && said.contains("T1.2"), "{said}");
    // Neither N7 nor T1.2 has it, and it is still there.
    assert_eq!(
        files(&s),
        [("a.T1_2.of-two.loads.csv".into(), table(1, None))]
    );
    s.undo("ana").unwrap();
    assert_eq!(files(&s), before);
    // One whose name a new structure would share says from then on whose it
    // is.
    let mut s = project("shared");
    s.apply("ana", rename("T2", "T1/2")).unwrap();
    keep(&mut s, "a.T1_2.loads.csv", &table(1, None));
    s.apply("ana", rename("T3", "T1.2")).unwrap();
    let f = files(&s);
    assert_eq!(f.len(), 1);
    assert!(f[0].0.starts_with("a.T1_2+"), "{}", f[0].0);
    assert_eq!(f[0].1, table(1, Some("T1/2")));
}

/// Who may rename a structure needs no right on the libraries for its own
/// files; any other library file they still may not change.
#[test]
fn the_right_to_a_structure_is_enough_for_its_loads() {
    let mut s = project("rights");
    keep(&mut s, "a.T3.loads.csv", &table(3, Some("T3")));
    s.set_user("ana", "ben", Role::Designer).unwrap();
    s.grant(
        "ana",
        &Grant {
            subject: "ben".into(),
            kinds: ["structure", "section", "jumper", "alignment_point"]
                .map(String::from)
                .to_vec(),
            ..Grant::default()
        },
    )
    .unwrap();
    s.apply("ben", rename("T3", "T9")).unwrap();
    assert!(text(&s, "a.T9.loads.csv").is_some());
    s.undo("ben").unwrap();
    assert!(text(&s, "a.T3.loads.csv").is_some());
    let e = s
        .put_library_file("ben", "loads", "a.T3.loads.csv", &table(4, Some("T3")))
        .unwrap_err();
    assert!(e.to_string().contains("library"), "{e}");
    // Not in the shadow of a rename either.
    let both = Command::Batch {
        commands: vec![
            rename("T3", "T9"),
            Command::Put {
                kind: Kind::Library,
                id: "loads/a.T9.loads.csv".into(),
                value: serde_json::json!({
                    "id": "loads/a.T9.loads.csv",
                    "kind": "loads",
                    "name": "a.T9.loads.csv",
                    "text": table(0, Some("T9")),
                }),
                ord: None,
            },
        ],
    };
    assert!(s.apply("ben", both).is_err());
}

/// One branch renames the structure, the other types loads for it under the
/// old name: after the merge no structure has them, and the plan says so.
#[test]
fn a_merge_says_which_loads_have_no_structure() {
    let mut s = project("merge");
    s.commit("ana", "start").unwrap();
    s.create_branch("ana", "renamed", None).unwrap();
    keep(&mut s, "a.T3.loads.csv", &table(3, Some("T3")));
    s.commit("ana", "loads for T3").unwrap();
    s.checkout("ana", "renamed").unwrap();
    s.apply("ana", rename("T3", "T9")).unwrap();
    s.commit("ana", "T3 is T9").unwrap();
    s.checkout("ana", "main").unwrap();
    let plan = s.merge_plan("renamed", &Choices::default()).unwrap();
    assert!(plan.unresolved().is_empty());
    let said = plan.notes.join("\n");
    assert!(
        said.contains("a.T3.loads.csv") && said.contains("structure T3"),
        "{said}"
    );
}

/// The same chain in one step: every structure's loads are where they are
/// after the renames one after the other.
#[test]
fn a_chain_in_one_step_keeps_every_structures_loads() {
    let chain = || {
        let gone = Command::DeleteStructure {
            id: "T5".into(),
            confirm: true,
        };
        vec![gone, rename("T4", "T5"), rename("T3", "T4")]
    };
    let swap = || vec![rename("T1", "tmp"), rename("T2", "T1"), rename("tmp", "T2")];
    for (k, commands) in [chain(), swap()].into_iter().enumerate() {
        let made = |name: &str| {
            let mut s = project(&format!("{name}-{k}"));
            for (n, id) in (1..).zip(["T1", "T2", "T3", "T4", "T5"]) {
                keep(&mut s, &format!("a.{id}.loads.csv"), &table(n, Some(id)));
            }
            s
        };
        let mut steps = made("one-by-one");
        for c in commands.clone() {
            steps.apply("ana", c).unwrap();
        }
        let mut s = made("one-step");
        let before = files(&s);
        s.apply("ana", Command::Batch { commands }).unwrap();
        assert_eq!(files(&s), files(&steps), "{k}");
        s.undo("ana").unwrap();
        assert_eq!(files(&s), before, "{k}");
    }
}
