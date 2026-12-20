// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The values kept as their compact text ([`crate::Json`], 2026-12-20):
//! what is saved, read again, merged and hashed is the same to the byte as
//! when they were kept as trees.

use super::*;
use crate::versions::{Choices, MAIN, MergeKind, canonical};
use std::path::PathBuf;

fn example() -> Line {
    Line::load(
        &Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../examples/synthetic-line/synthetic-line.ohl.json"),
    )
    .unwrap()
}

fn dir(name: &str) -> PathBuf {
    let d = crate::temp_dirs::removed_at_end(
        std::env::temp_dir().join(format!("ohl-json-{}-{name}", std::process::id())),
    );
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

/// A project file's object rows (line, kind, id, text) and revision
/// blobs (hash, bytes).
type Rows = (
    Vec<(String, String, String, String)>,
    Vec<(String, Vec<u8>)>,
);

/// Every object row and every revision blob of the project file at
/// `path`, as the file holds them (the bytes of each text).
fn rows_of(path: &Path) -> Rows {
    let conn = rusqlite::Connection::open(path).unwrap();
    let mut q = conn
        .prepare("SELECT line, kind, id, json FROM model_object ORDER BY line, kind, id")
        .unwrap();
    let rows = q
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))
        .unwrap()
        .map(Result::unwrap)
        .collect();
    let mut q = conn
        .prepare("SELECT hash, data FROM vc_blob ORDER BY hash")
        .unwrap();
    let blobs = q
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))
        .unwrap()
        .map(Result::unwrap)
        .collect();
    (rows, blobs)
}

/// A structure of the example with numbers whose texts are hard to give
/// back (a third, a tiny one, −0.0), put as a tree.
fn odd(s: &Session, id: &str) -> Command {
    let mut st = s.line().structure(id).unwrap().clone();
    st.position[2] += 1.0 / 3.0 + 2.5e-8;
    st.orientation_deg = -0.0;
    Command::Put {
        kind: Kind::Structure,
        id: id.into(),
        value: serde_json::to_value(&st).unwrap(),
        ord: None,
    }
}

/// A project edited, committed, branched, merged and saved: each row holds
/// the text written for its tree (what the trees wrote: `to_string`), each
/// kept text is its row's; read again and saved, the same rows and blobs to
/// the byte; the values read are the trees held before.
#[test]
fn a_project_saved_read_again_and_saved_is_the_same() {
    let d = dir("saved");
    let path = d.join("p.ohl");
    let mut s = Session::open(&path).unwrap();
    s.import(&example(), "ana").unwrap();
    s.commit("ana", "as imported").unwrap();
    s.create_branch("ana", "alt", None).unwrap();
    s.checkout("ana", "alt").unwrap();
    let c = odd(&s, "T6");
    s.apply("ana", c).unwrap();
    s.commit("ana", "T6 odd").unwrap();
    s.checkout("ana", MAIN).unwrap();
    let c = odd(&s, "T2");
    s.apply("ana", c).unwrap();
    s.commit("ana", "T2 odd").unwrap();
    let plan = s.merge_plan("alt", &Choices::new()).unwrap();
    assert_eq!(plan.kind, MergeKind::ThreeWay);
    assert!(plan.conflicts.is_empty(), "{:?}", plan.conflicts);
    s.merge("ana", "alt", None, &Choices::new()).unwrap();
    // Each value kept: its row's text, the text written for its tree.
    let trees: BTreeMap<(Kind, String), Value> = s
        .objects
        .iter()
        .map(|(k, o)| (k.clone(), o.value.value()))
        .collect();
    for (k, o) in &s.objects {
        assert_eq!(o.value.text(), trees[k].to_string(), "{k:?}");
        assert_eq!(o.value.text(), canonical(&trees[k]), "{k:?}");
    }
    let t6 = &trees[&(Kind::Structure, "T6".to_owned())];
    assert_eq!(
        t6["orientation_deg"].as_f64().unwrap().to_bits(),
        (-0.0f64).to_bits()
    );
    let line = s.line().clone();
    let a = d.join("a.ohl");
    s.copy_to(&a).unwrap();
    drop(s);
    let (rows, blobs) = rows_of(&a);
    for (line_name, kind, id, text) in &rows {
        let k = (Kind::parse(kind).unwrap(), id.clone());
        if line_name == MAIN {
            assert_eq!(*text, trees[&k].to_string(), "{k:?}");
        }
        let tree: Value = serde_json::from_str(text).unwrap();
        assert_eq!(*text, tree.to_string(), "{line_name} {k:?}");
    }
    // Read again: the same values and line; saved again, the same bytes.
    let s = Session::open(&a).unwrap();
    for (k, o) in &s.objects {
        assert_eq!(o.value.value(), trees[k], "{k:?}");
        assert!(o.value.is(&trees[k]));
    }
    assert_eq!(s.line(), &line);
    let b = d.join("b.ohl");
    s.copy_to(&b).unwrap();
    let (rows_b, blobs_b) = rows_of(&b);
    assert_eq!(rows, rows_b);
    assert_eq!(blobs, blobs_b);
    // The state and the revisions' hashes as the trees gave them.
    let state = s.working_state().unwrap();
    for (k, (_, v)) in &state.objects {
        assert_eq!(v.text(), canonical(&trees[k]));
    }
    assert!(s.status().unwrap().changes.is_empty());
}

/// A text read written otherwise (spaces, keys in another order: a
/// country server's database gives its own) is kept as the text written
/// for its tree, as the tree read from it was written before; a value
/// that is not JSON is refused as before.
#[test]
fn a_text_written_otherwise_is_kept_as_its_tree_writes_it() {
    let d = dir("otherwise");
    let path = d.join("p.ohl");
    let mut s = Session::open(&path).unwrap();
    s.import(&example(), "ana").unwrap();
    let key = (Kind::Structure, "T3".to_owned());
    let tree = s.objects[&key].value.value();
    let o = s.objects[&key].clone();
    let pretty = serde_json::to_string_pretty(&tree).unwrap();
    s.conn
        .write_object(MAIN, key.0, &key.1, Some((o.ord, o.version, &pretty)))
        .unwrap();
    drop(s);
    let s = Session::open(&path).unwrap();
    assert_eq!(s.objects[&key].value.text(), tree.to_string());
    assert_eq!(s.objects[&key].value.value(), tree);
    drop(s);
    let conn = rusqlite::Connection::open(&path).unwrap();
    conn.execute(
        "UPDATE model_object SET json = '{\"id\":' WHERE kind = 'structure' AND id = 'T3'",
        [],
    )
    .unwrap();
    drop(conn);
    assert!(Session::open(&path).is_err());
}
