// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! A batch never makes one object of two, nor two of one ([`one_id`]):
//! what the same steps one after the other would refuse, it refuses whole.

use super::*;

/// The example with three structures standing free.
fn project(name: &str) -> Session {
    let mut line = Line::load(
        &Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../examples/synthetic-line/synthetic-line.ohl.json"),
    )
    .unwrap();
    for (id, x) in [("P1", 100.0), ("P2", 200.0), ("P3", 300.0)] {
        line.structures
            .push(ohl_line::Structure::new(id, [x, 5000.0, 0.0]));
    }
    let dir = crate::temp_dirs::removed_at_end(
        std::env::temp_dir().join(format!("ohl-session-{}-one-id-{name}", std::process::id())),
    );
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("p.ohl");
    std::fs::remove_file(&path).ok();
    let mut s = Session::open(&path).unwrap();
    s.import(&line, "ana").unwrap();
    s
}

fn rename_of(kind: Kind, from: &str, to: &str) -> Command {
    Command::Rename {
        kind,
        id: from.into(),
        new_id: to.into(),
    }
}

fn rename(from: &str, to: &str) -> Command {
    rename_of(Kind::Structure, from, to)
}

fn delete_of(kind: Kind, id: &str) -> Command {
    Command::Delete {
        kind,
        id: id.into(),
        confirm: true,
    }
}

fn delete(id: &str) -> Command {
    delete_of(Kind::Structure, id)
}

/// A structure `id` standing at `x`.
fn made(id: &str, x: f64) -> Command {
    let s = ohl_line::Structure::new(id, [x, 5000.0, 0.0]);
    put(Kind::Structure, id, &s)
}

fn batch(commands: Vec<Command>) -> Command {
    Command::Batch { commands }
}

fn system(from: &str, to: &str) -> Command {
    Command::RenameSystem {
        id: from.into(),
        new_id: to.into(),
    }
}

/// Structures: id and where they stand.
type Standing = Vec<(String, f64)>;

/// The free structures.
fn free(s: &Session) -> Standing {
    (s.line().structures.iter())
        .filter(|x| x.position[1] == 5000.0)
        .map(|x| (x.id.clone(), x.position[0]))
        .collect()
}

#[test]
fn a_batch_giving_an_id_twice_is_refused_whole() {
    let mut s = project("refused");
    let before = s.line().clone();
    let last = s.last_seq().unwrap();
    let both = "both given the id X: each needs an id of its own";
    let now_x = "given the id X earlier in the same change";
    let moved = || Command::MoveStructure {
        id: "P1".into(),
        position: [1.0, 5000.0, 0.0],
    };
    let cases: Vec<(Vec<Command>, Vec<&str>)> = vec![
        (
            vec![rename("P1", "X"), rename("P2", "X")],
            vec!["structures P1 and P2", both],
        ),
        // Wherever the steps are, however the id is typed, whatever else
        // the batch does.
        (
            vec![
                made("N", 900.0),
                batch(vec![rename("P1", "X")]),
                rename("P3", "Y"),
                batch(vec![batch(vec![rename("P2", " X ")])]),
            ],
            vec!["structures P1 and P2", both],
        ),
        (
            vec![
                rename_of(Kind::Section, "S1", "X"),
                rename_of(Kind::Section, "S2", "X"),
            ],
            vec!["sections S1 and S2", both],
        ),
        (
            vec![
                rename_of(Kind::Route, "main", "X"),
                rename_of(Kind::Route, "branch", "X"),
            ],
            vec!["routes main and branch", both],
        ),
        (
            vec![
                rename_of(Kind::Alignment, "main", "X"),
                rename_of(Kind::Alignment, "branch", "X"),
            ],
            vec!["alignments main and branch", both],
        ),
        // Onto one made before it.
        (
            vec![made("X", 900.0), rename("P1", "X")],
            vec!["structure P1 cannot have the id X: a new structure X is made"],
        ),
        // One object is not two.
        (
            vec![rename("P1", "X"), rename("P1", "Y")],
            vec!["no structure P1", now_x],
        ),
        (
            vec![system("ex220", "X"), system("ex220", "Y")],
            vec!["no system ex220", now_x],
        ),
        (
            vec![rename("P1", "X"), moved()],
            vec!["no structure P1", now_x],
        ),
        (
            vec![rename("P1", "X"), delete("P1")],
            vec!["no structure P1", now_x],
        ),
        // One deleted does not come back.
        (
            vec![delete("P1"), rename("P1", "X")],
            vec!["no structure P1: it is deleted earlier"],
        ),
        (
            vec![delete("P1"), moved()],
            vec!["no structure P1: it is deleted earlier"],
        ),
        (
            vec![delete("T5"), rename_of(Kind::Section, "S1", "X")],
            vec!["no section S1: it is deleted earlier"],
        ),
    ];
    for (commands, says) in cases {
        let what = format!("{commands:?}");
        let e = s.apply("ana", batch(commands)).unwrap_err().to_string();
        for part in says {
            assert!(e.contains(part), "{what}: {e}");
        }
        assert_eq!(*s.line(), before, "{what}");
        assert_eq!(s.last_seq().unwrap(), last, "{what}");
    }
}

/// What the same steps do one after the other the batch still does, as one
/// step for Undo.
#[test]
fn a_batch_where_every_id_is_once_is_done() {
    let mut s = project("done");
    let before = s.line().clone();
    let at = |list: &[(&str, f64)]| -> Standing {
        list.iter().map(|(id, x)| ((*id).to_owned(), *x)).collect()
    };
    let cases: Vec<(Vec<Command>, Standing)> = vec![
        (
            vec![rename("P1", "X"), rename("P2", "Y")],
            at(&[("X", 100.0), ("Y", 200.0), ("P3", 300.0)]),
        ),
        // The one renamed changed under its new id (the tables' rows).
        (
            vec![rename("P1", "X"), made("X", 150.0)],
            at(&[("X", 150.0), ("P2", 200.0), ("P3", 300.0)]),
        ),
        // A new one under an id given up or deleted.
        (
            vec![rename("P1", "X"), made("P1", 900.0)],
            at(&[("X", 100.0), ("P2", 200.0), ("P3", 300.0), ("P1", 900.0)]),
        ),
        (
            vec![delete("P1"), made("P1", 900.0)],
            at(&[("P2", 200.0), ("P3", 300.0), ("P1", 900.0)]),
        ),
        // Made, then changed.
        (
            vec![made("X", 900.0), made("X", 950.0), delete("P1")],
            at(&[("P2", 200.0), ("P3", 300.0), ("X", 950.0)]),
        ),
        // Deleted twice is deleted.
        (
            vec![delete("P1"), delete("P1")],
            at(&[("P2", 200.0), ("P3", 300.0)]),
        ),
    ];
    for (commands, want) in cases {
        let what = format!("{commands:?}");
        s.apply("ana", batch(commands)).unwrap();
        assert_eq!(free(&s), want, "{what}");
        s.undo("ana").unwrap();
        assert_eq!(*s.line(), before, "{what}");
    }
}

/// What a step only takes along stays deleted when an earlier step deleted
/// it, and deleting it again is no fault.
#[test]
fn what_is_deleted_is_not_brought_back_by_another_step() {
    let mut s = project("along");
    let before = s.line().clone();
    // The sections T5 takes with it name T1, which gets another id.
    s.apply("ana", batch(vec![delete("T5"), rename("T1", "X")]))
        .unwrap();
    let sections: Vec<&str> = s.line().sections.iter().map(|x| x.id.as_str()).collect();
    assert_eq!(sections, ["S3"]);
    assert!(s.line().structure("X").is_some());
    s.undo("ana").unwrap();
    assert_eq!(*s.line(), before);
    // The section alone.
    s.apply(
        "ana",
        batch(vec![delete_of(Kind::Section, "S1"), rename("T1", "X")]),
    )
    .unwrap();
    assert!(s.line().sections.iter().all(|x| x.id != "S1"));
    s.undo("ana").unwrap();
    assert_eq!(*s.line(), before);
    // The point a structure is tied to, then the structure.
    let p = (before.alignment_points.iter())
        .find(|p| p.structure.is_some())
        .unwrap()
        .clone();
    let tied = p.structure.unwrap();
    s.apply(
        "ana",
        batch(vec![delete_of(Kind::AlignmentPoint, &p.id), delete(&tied)]),
    )
    .unwrap();
    assert!(s.line().alignment_points.iter().all(|x| x.id != p.id));
    assert!(s.line().structure(&tied).is_none());
    s.undo("ana").unwrap();
    assert_eq!(*s.line(), before);
    // A jumper its structure takes along anyway.
    s.apply(
        "ana",
        batch(vec![delete("T3"), delete_of(Kind::Jumper, "J-T3-branch")]),
    )
    .unwrap();
    assert!(s.line().jumpers.is_empty());
    s.undo("ana").unwrap();
    assert_eq!(*s.line(), before);
}

/// Deletions of one batch that change the same object: each works on what
/// the ones before it left, as one after the other.
#[test]
fn deletions_on_one_object_add_up() {
    let mut s = project("add-up");
    // P1 on both routes.
    let mut p1 = s.line().structure("P1").unwrap().clone();
    p1.routes = vec!["main".into(), "branch".into()];
    s.apply("ana", put(Kind::Structure, "P1", &p1)).unwrap();
    let before = s.line().clone();
    let set = |set: u32| Command::DeleteAttachment {
        structure: "T4".into(),
        set,
        phase: None,
        confirm: true,
    };
    let point = |id: &str| delete_of(Kind::AlignmentPoint, id);
    let steps = |s: &mut Session, commands: Vec<Command>| -> Line {
        for c in commands {
            s.apply("ana", c).unwrap();
        }
        s.line().clone()
    };
    // The point under T3 tied to P2 (the pylon replaced), then T3 deleted.
    let mut tied = (before.alignment_points.iter())
        .find(|p| p.structure.as_deref() == Some("T3"))
        .unwrap()
        .clone();
    // The point described, its pylon then deleted: free, the words kept.
    let mut described = tied.clone();
    described.description = "corner".into();
    tied.structure = Some("P2".into());
    tied.position = before.structure("P2").unwrap().position;
    // An alignment without its first point, then the last deleted.
    let mut shorter = before.alignments[0].clone();
    shorter.points.remove(0);
    let last = shorter.points.last().unwrap().clone();
    let first = before.alignments[0].points[0].clone();
    let cases: Vec<Vec<Command>> = vec![
        vec![set(1), set(11)],
        vec![set(11), set(1)],
        vec![point(&first), point(&last)],
        vec![
            delete_of(Kind::Route, "main"),
            delete_of(Kind::Route, "branch"),
        ],
        vec![put(Kind::AlignmentPoint, &tied.id, &tied), delete("T3")],
        vec![
            put(Kind::AlignmentPoint, &described.id, &described),
            delete("T3"),
        ],
        vec![put(Kind::Alignment, &shorter.id, &shorter), point(&last)],
    ];
    for commands in cases {
        let what = format!("{commands:?}");
        let mut one_by_one = project("add-up-steps");
        one_by_one
            .apply("ana", put(Kind::Structure, "P1", &p1))
            .unwrap();
        let want = steps(&mut one_by_one, commands.clone());
        s.apply("ana", batch(commands))
            .unwrap_or_else(|e| panic!("{what}: {e}"));
        assert_eq!(*s.line(), want, "{what}");
        s.undo("ana").unwrap();
        assert_eq!(*s.line(), before, "{what}: undone");
    }
}
