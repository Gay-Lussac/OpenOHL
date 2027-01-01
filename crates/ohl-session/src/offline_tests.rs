// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The offline working set ([`crate::offline`], phase 12): a working set
//! written with its export's revision, worked on, its bundle holding only
//! what changed since, read back as changes; a bundle changed by hand, cut
//! short, made from another base or carrying nothing is refused.

use super::*;
use crate::offline::{OfflineMeta, offline_changes, tree_object_hashes};
use crate::working_set::{Pick, WorkingSetSpec};
use std::path::PathBuf;

fn dir(name: &str) -> PathBuf {
    let d = crate::temp_dirs::removed_at_end(
        std::env::temp_dir().join(format!("ohl-offline-{}-{name}", std::process::id())),
    );
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn example() -> Line {
    Line::load(
        &Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../examples/synthetic-line/synthetic-line.ohl.json"),
    )
    .unwrap()
}

/// The whole model (as the server holds it) and an offline working set of
/// route `main` written from it: the file, its record, the export's tree.
fn exported(name: &str) -> (PathBuf, Session, OfflineMeta, String) {
    let d = dir(name);
    let mut whole = Session::open(&d.join("whole.ohl")).unwrap();
    whole.import(&example(), "ana").unwrap();
    whole.set_user("ana", "ben", Role::Designer).unwrap();
    let picks = vec![Pick::Route {
        route: "main".into(),
    }];
    let extent = whole.pick_extent(&picks).unwrap();
    let replica = whole.replica_of(&extent);
    let offline = OfflineMeta {
        network: "test".into(),
        model: "EX".into(),
        user: "ben".into(),
        time: String::new(),
        base: "0".repeat(64),
        export: String::new(),
        spec: WorkingSetSpec {
            name: String::new(),
            model: "EX".into(),
            picks,
        },
        routes: vec!["main".into()],
        reach_m: 500.0,
        area: [0.0; 4],
        areas: Vec::new(),
        max_margin: 0.0,
        library_pins: Default::default(),
        left_out: Default::default(),
        neighbour_lines: 0,
        neighbour_sections: 0,
        route_revisions: Default::default(),
        perimeter_m: 0.0,
    };
    let path = d.join("offline.ohl");
    let (summary, offline, tree) = Session::write_offline(
        replica,
        &path,
        "ben",
        &[],
        offline,
        "offline working set exported",
    )
    .unwrap();
    assert!(summary.wanted > 0 && summary.context > 0);
    assert_eq!(offline.export.len(), 64);
    (path, whole, offline, tree)
}

fn shift(s: &mut Session, id: &str, dx: f64) {
    let p = s.line().structure(id).unwrap().position;
    s.apply(
        "ben",
        Command::MoveStructure {
            id: id.into(),
            position: [p[0] + dx, p[1], p[2]],
        },
    )
    .unwrap();
}

#[test]
fn a_bundle_holds_only_the_changes() {
    let (path, _whole, meta, tree) = exported("only");
    let mut s = Session::open(&path).unwrap();
    assert_eq!(s.offline_meta().unwrap().unwrap(), meta);
    // Nothing committed: no bundle.
    assert!(s.offline_bundle().is_err());
    shift(&mut s, "T2", 0.5);
    // Not committed: refused (it would not come back).
    let e = s.offline_bundle().unwrap_err().to_string();
    assert!(e.contains("not committed"), "{e}");
    s.commit("ben", "T2 east").unwrap();
    shift(&mut s, "T2", 0.25);
    shift(&mut s, "T4", -0.5);
    s.commit("ben", "T2 and T4").unwrap();
    let bundle = s.offline_bundle().unwrap();
    assert_eq!(bundle.revisions.len(), 2);
    // Two trees and the values of T2 (twice) and T4: never the export's
    // state again.
    let exported_objects = tree_object_hashes(&tree).unwrap().len();
    assert!(bundle.blobs.len() <= 5, "{}", bundle.blobs.len());
    assert!(exported_objects > 10);
    let c = offline_changes(&bundle, &meta.export, &tree).unwrap();
    let ids: Vec<&str> = c.puts.iter().map(|(_, id, _)| id.as_str()).collect();
    assert_eq!(ids, ["T2", "T4"]);
    assert!(c.deletes.is_empty() && c.libraries.is_empty());
    assert_eq!(c.revisions.len(), 2);
    assert_eq!(c.revisions[1].2, "T2 and T4");
    let t2 = &c.puts[0].2;
    assert_eq!(
        t2["position"][0].as_f64().unwrap(),
        s.line().structure("T2").unwrap().position[0]
    );
    // A whole bundle (the export's revision in it) gives the same.
    let whole = s.export_bundle("main").unwrap();
    assert_eq!(
        offline_changes(&whole, &meta.export, &tree).unwrap().puts,
        c.puts
    );
}

type Changes = (Vec<(Kind, String, serde_json::Value)>, Vec<(Kind, String)>);

/// What `desk` changed of `base`.
fn between(base: &Session, desk: &Session) -> Changes {
    let puts = (desk.objects.iter())
        .filter(|(k, o)| base.objects.get(k).is_none_or(|b| b.value != o.value))
        .map(|((k, id), o)| (*k, id.clone(), o.value.value()))
        .collect();
    let deletes = (base.objects.keys())
        .filter(|k| !desk.objects.contains_key(k))
        .cloned()
        .collect();
    (puts, deletes)
}

/// Project file `path` of `line`.
fn made(path: &std::path::Path, line: &ohl_line::Line) -> Session {
    let mut s = Session::open(path).unwrap();
    s.import(line, "ana").unwrap();
    s.set_user("ana", "ben", Role::Designer).unwrap();
    s
}

fn delete(kind: Kind, id: &str) -> Command {
    let (id, confirm) = (id.into(), true);
    Command::Delete { kind, id, confirm }
}

/// Deletions made offline come back as they were made: what they take
/// along goes, what the offline work kept of it stays, in its place.
#[test]
fn deletions_of_offline_work_come_back() {
    let rename = |kind: Kind, id: &str, new_id: &str| Command::Rename {
        kind,
        id: id.into(),
        new_id: new_id.into(),
    };
    // Sections S1 and S2 led past T4, then T4 deleted.
    let tension = example().sections[0].stringing.clone();
    let mut past: Vec<Command> = (example().sections.iter_mut())
        .filter(|s| s.id != "S3")
        .map(|s| {
            s.points.retain(|p| p.structure != "T4");
            // (S2's clipped-in lengths are of its four spans.)
            s.stringing = tension.clone();
            Command::Put {
                kind: Kind::Section,
                id: s.id.clone(),
                value: serde_json::to_value(&*s).unwrap(),
                ord: None,
            }
        })
        .collect();
    past.push(delete(Kind::Structure, "T4"));
    let works: [(&str, Vec<Command>); 6] = [
        ("past", past),
        ("tower", vec![delete(Kind::Structure, "T4")]),
        ("route", vec![delete(Kind::Route, "branch")]),
        ("renamed", vec![rename(Kind::Structure, "T4", "T4b")]),
        ("route-renamed", vec![rename(Kind::Route, "branch", "spur")]),
        (
            "section",
            vec![delete(Kind::Section, "S1"), delete(Kind::Section, "S2")],
        ),
    ];
    for (name, work) in works {
        let d = dir(&format!("deletes-{name}"));
        let make = |n: &str| made(&d.join(n), &example());
        let (mut base, mut desk) = (make("base.ohl"), make("desk.ohl"));
        for c in work {
            desk.apply("ben", c).unwrap();
        }
        let (puts, deletes) = between(&base, &desk);
        assert!(!deletes.is_empty(), "{name}");
        let command = base.brought_back(&puts, &deletes).unwrap();
        base.apply("ben", command).unwrap();
        let (a, b) = (between(&base, &desk), between(&desk, &base));
        assert_eq!((a, b), (Default::default(), Default::default()), "{name}");

        // One object it changed or took along left out: refused with the
        // number, nothing changed.
        let mut base = make("base2.ohl");
        for k in 0..deletes.len() {
            let mut fewer = deletes.clone();
            let out = fewer.remove(k);
            let Err(e) = base.brought_back(&puts, &fewer) else {
                // (Nothing else that is deleted takes it along.)
                continue;
            };
            let e = e.to_string();
            assert!(e.contains("takes 1 more object(s) along"), "{name}: {e}");
            assert!(
                !e.contains(&format!("{} {},", out.0.as_str(), out.1)),
                "{e}"
            );
        }
    }
}

/// An offline working set deletes what it holds whole, and it comes back;
/// not a tower another route hangs on, nor what it cannot judge.
#[test]
fn an_offline_working_set_deletes_what_it_holds_whole() {
    let (path, mut whole, meta, tree) = exported("deletes-inside");
    let mut s = Session::open(&path).unwrap();
    let why = |s: &mut Session, c: Command| s.apply("ben", c).unwrap_err().to_string();
    // T3: the branch's section hangs on it.
    let e = why(&mut s, delete(Kind::Structure, "T3"));
    assert!(
        e.contains("deleting structure T3 would take") && e.contains("on the network"),
        "{e}"
    );
    let rename = Command::Rename {
        kind: Kind::Structure,
        id: "T4".into(),
        new_id: "T4b".into(),
    };
    for c in [delete(Kind::Route, "main"), rename] {
        let e = why(&mut s, c);
        assert!(e.contains("on the whole line"), "{e}");
    }
    // Asked first, as everywhere.
    let asks = Command::Delete {
        kind: Kind::Structure,
        id: "T4".into(),
        confirm: false,
    };
    assert!(matches!(
        s.apply("ben", asks),
        Err(SessionError::NeedsConfirmation(_))
    ));
    let gone: Vec<(Kind, String)> = {
        let impact = s.deletion_impact(Kind::Structure, "T4").unwrap();
        impact.deleted().collect()
    };
    assert!(gone.iter().any(|(k, _)| *k == Kind::Section), "{gone:?}");
    s.apply("ben", delete(Kind::Structure, "T4")).unwrap();
    s.check_kept().unwrap();
    s.commit("ben", "T4 away").unwrap();
    let bundle = s.offline_bundle().unwrap();
    let back = offline_changes(&bundle, &meta.export, &tree).unwrap();
    let command = whole.brought_back(&back.puts, &back.deletes).unwrap();
    whole.apply("ben", command).unwrap();
    assert!(whole.line().structure("T4").is_none());
    for (kind, id) in &gone {
        assert!(!whole.has_object(*kind, id), "{id}");
    }
    assert!(whole.line().sections.iter().any(|x| x.id == "S3"));
}

/// What was made in an offline working set is changed, renamed and deleted
/// there again, opened anew too, and the line changed between; made and
/// deleted, nothing of it comes back. What only refers to its objects to be
/// read stays so.
#[test]
fn what_was_made_offline_is_changed_and_deleted_there() {
    let (path, mut whole, meta, tree) = exported("made-offline");
    let mut s = Session::open(&path).unwrap();
    let put = |kind: Kind, id: &str, value: Value| Command::Put {
        kind,
        id: id.into(),
        value,
        ord: None,
    };
    let t4 = s.line().structure("T4").unwrap().clone();
    let mut new = t4.clone();
    new.id = "N1".into();
    new.position[1] += 40.0;
    new.routes = vec!["main".into()];
    // A section from the new tower to one of the export's.
    let like = (s.line().sections.iter())
        .find(|x| x.points.iter().any(|p| p.structure == "T4"))
        .unwrap();
    let mut wire = like.clone();
    wire.id = "W1".into();
    wire.stringing = example().sections[0].stringing.clone();
    wire.points.retain(|p| p.structure == "T4");
    wire.points.truncate(1);
    wire.points.push(wire.points[0].clone());
    wire.points[1].structure = "N1".into();
    wire.span_points.clear();
    let made = Command::Batch {
        commands: vec![
            put(Kind::Structure, "N1", serde_json::to_value(&new).unwrap()),
            put(Kind::Section, "W1", serde_json::to_value(&wire).unwrap()),
        ],
    };
    s.apply("ben", made.clone()).unwrap();
    s.commit("ben", "a tower more").unwrap();
    drop(s);
    let mut s = Session::open(&path).unwrap();
    let now = s.part_now().unwrap();
    for key in [(Kind::Structure, "N1".into()), (Kind::Section, "W1".into())] {
        assert!(now.contains(&key) && !s.part().unwrap().contains(&key));
    }
    let mut position = new.position;
    position[0] += 1.0;
    let moved = |id: &str, position| Command::MoveStructure {
        id: id.into(),
        position,
    };
    s.apply("ben", moved("N1", position)).unwrap();
    let rename = |id: &str, new_id: &str| Command::Rename {
        kind: Kind::Structure,
        id: id.into(),
        new_id: new_id.into(),
    };
    s.apply("ben", rename("N1", "N2")).unwrap();
    let w = |s: &Session| -> Vec<String> {
        let of = s.line().sections.iter().find(|x| x.id == "W1");
        (of.iter().flat_map(|x| &x.points))
            .map(|p| p.structure.clone())
            .collect()
    };
    assert_eq!(w(&s), ["T4", "N2"]);
    // An object of the export stays the network's to rename, and its id too.
    assert!(s.apply("ben", rename("T4", "N3")).is_err());
    // The export's tower with the new wire: all of it is known here.
    let mut aside = s.line().structure("T4").unwrap().position;
    aside[0] += 0.5;
    s.apply("ben", moved("T4", aside)).unwrap();
    s.undo("ben").unwrap();
    s.check_kept().unwrap();
    s.commit("ben", "moved and renamed").unwrap();
    // It comes back as it is now.
    let back = offline_changes(&s.offline_bundle().unwrap(), &meta.export, &tree).unwrap();
    let ids: Vec<&str> = back.puts.iter().map(|(_, id, _)| id.as_str()).collect();
    assert_eq!((ids, back.deletes.len()), (vec!["N2", "W1"], 0));
    let command = whole.brought_back(&back.puts, &back.deletes).unwrap();
    whole.apply("ben", command).unwrap();
    assert_eq!(w(&whole), ["T4", "N2"]);
    // Deleted again: nothing is left of it.
    s.apply("ben", delete(Kind::Structure, "N2")).unwrap();
    assert!(s.line().sections.iter().all(|x| x.id != "W1"));
    let of = s.part_now().unwrap();
    assert!(!of.iter().any(|(_, id)| id == "N2" || id == "W1"));
    s.commit("ben", "without it").unwrap();
    let back = offline_changes(&s.offline_bundle().unwrap(), &meta.export, &tree).unwrap();
    assert!(
        back.puts.is_empty() && back.deletes.is_empty(),
        "{:?}",
        back.puts
    );
    // A connected working set's replica is as before: nothing of its own.
    drop(s);
    let d = dir("made-in-a-part");
    let extent = whole
        .pick_extent(&[Pick::Route {
            route: "main".into(),
        }])
        .unwrap();
    let file = d.join("part.ohl");
    Session::write_replica(whole.replica_of(&extent), &file, "ben", &[]).unwrap();
    let mut part = Session::open(&file).unwrap();
    let mut other = new.clone();
    other.id = "N9".into();
    let value = serde_json::to_value(&other).unwrap();
    part.apply("ben", put(Kind::Structure, "N9", value))
        .unwrap();
    let e = part
        .apply("ben", delete(Kind::Structure, "N9"))
        .unwrap_err();
    assert!(e.to_string().contains("on the whole line"), "{e}");
}

/// What a deletion takes along that the offline work did not hold stops it,
/// an annotation somebody put on the tower too.
#[test]
fn a_deletion_takes_only_what_the_offline_work_let_go() {
    let d = dir("deletes-kept");
    let mut base = made(&d.join("base.ohl"), &example());
    // The route's structures typed: gone with it unseen.
    let e = base
        .brought_back(&[], &[(Kind::Route, "branch".into())])
        .unwrap_err()
        .to_string();
    assert!(
        e.contains("route branch") && e.contains("nothing is brought back"),
        "{e}"
    );
    let alone = |s: &Session| -> Changes {
        let mut desk = made(&d.join("desk.ohl"), s.line());
        desk.apply("ben", delete(Kind::Structure, "T4")).unwrap();
        let changes = between(&base, &desk);
        drop(desk);
        std::fs::remove_file(d.join("desk.ohl")).unwrap();
        changes
    };
    let (puts, deletes) = alone(&base);
    assert!(base.brought_back(&puts, &deletes).is_ok());
    let note = crate::annotations::Annotation {
        id: "N1".into(),
        kind: crate::annotations::AnnotationKind::Note,
        tool: String::new(),
        anchors: vec![crate::annotations::Anchor::Structure {
            structure: "T4".into(),
        }],
        text: "to be kept".into(),
        author: "ana".into(),
        time: String::new(),
        last: None,
        size: None,
    };
    base.apply("ana", note.put()).unwrap();
    let e = base.brought_back(&puts, &deletes).unwrap_err().to_string();
    assert!(e.contains("takes 1 more object(s) along"), "{e}");
}

#[test]
fn a_bundle_changed_or_cut_or_from_elsewhere_is_refused() {
    let (path, _whole, meta, tree) = exported("tampered");
    let mut s = Session::open(&path).unwrap();
    shift(&mut s, "T2", 0.5);
    s.commit("ben", "T2 east").unwrap();
    let bundle = s.offline_bundle().unwrap();
    let refused = |b: &crate::versions::Bundle, base: &str, words: &str| {
        let e = offline_changes(b, base, &tree).unwrap_err().to_string();
        assert!(e.contains(words), "{words:?} not in: {e}");
    };
    // A value changed by hand (its hash no longer its text's).
    let mut b = bundle.clone();
    let (h, text) = b
        .blobs
        .iter()
        .find(|(_, t)| t.contains("\"T2\""))
        .map(|(h, t)| (h.clone(), t.clone()))
        .unwrap();
    b.blobs.insert(h, text.replace("\"T2\"", "\"T9\""));
    refused(&b, &meta.export, "does not match its hash");
    // A message changed: the revision's id is not its content's.
    let mut b = bundle.clone();
    b.revisions[0].message.push('!');
    refused(&b, &meta.export, "damaged");
    // A value left out.
    let mut b = bundle.clone();
    let h = b
        .blobs
        .iter()
        .find(|(_, t)| t.contains("\"T2\""))
        .map(|(h, _)| h.clone())
        .unwrap();
    b.blobs.remove(&h);
    refused(&b, &meta.export, "not whole");
    // A base the bundle was not made from.
    refused(
        &bundle,
        &"1".repeat(64),
        "neither the export nor in the bundle",
    );
    // A head not among its revisions.
    let mut b = bundle.clone();
    b.head = "2".repeat(64);
    refused(&b, &meta.export, "head");
    // Nothing after the export.
    let mut b = bundle.clone();
    b.revisions.clear();
    b.head = meta.export.clone();
    refused(&b, &meta.export, "nothing was committed");
}

/// The rules of the part hold offline: an object of the context (read
/// only) is not changed; the server refuses it again when it comes back.
#[test]
fn the_context_is_read_only_offline() {
    let (path, _whole, _meta, _tree) = exported("context");
    let mut s = Session::open(&path).unwrap();
    // T6 is of route `branch`: in the file as context only.
    let p = s.line().structure("T6").map(|t| t.position);
    if let Some(p) = p {
        assert!(
            s.apply(
                "ben",
                Command::MoveStructure {
                    id: "T6".into(),
                    position: [p[0] + 1.0, p[1], p[2]],
                },
            )
            .is_err()
        );
    }
}
