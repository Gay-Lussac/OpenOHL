// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The library label of a string emptied in the Strings table: the string
//! keeps everything its entry gave it (2026-12-27). Every value INVENTED.

use super::strings_deleted_assembly::{POST, TWIN, assemblies, on_assemblies, placed, project};
use super::strings_given_here::{kept, numbers};
use super::*;

use crate::tables::{TableKind, TablePage};
use ohl_line::{InsulatorString, Structure};
use ohl_structures::{Freedom, RatingKind};

const K: TableKind = TableKind::Strings;

/// The stored line with `cells` (key, column, text) of the table applied.
fn applied(m: &model::Model, cells: &[(&str, &str, &str)]) -> Result<ohl_line::Line, String> {
    let mut page = TablePage::default();
    for (key, column, text) in cells {
        let row = page.edits.entry((*key).to_owned()).or_default();
        row.insert(K.column(column), (*text).to_owned());
    }
    let changes = K.changes(m, 0, &K.rows(m, 0), &page)?;
    let mut line = m.stored_line().unwrap().clone();
    for (_, c) in changes.commands {
        let ohl_session::Command::Put { id, value, .. } = c else {
            panic!("not a structure");
        };
        let s: Structure = serde_json::from_value(value).unwrap();
        *line.structures.iter_mut().find(|x| x.id == id).unwrap() = s;
    }
    Ok(line)
}

fn string<'a>(line: &'a ohl_line::Line, key: &str) -> &'a InsulatorString {
    let (id, label) = key.split_once('\t').unwrap();
    line.structure(id).unwrap().string(label).unwrap()
}

/// The seven strings' labels emptied at once, their weights changed with
/// them: field by field what they were, their shapes where they were.
#[test]
fn a_library_cell_emptied_keeps_all_its_entry_gave() {
    let m = project("table-label-emptied", &assemblies(), on_assemblies);
    let (types, library) = m.types.as_ref().unwrap();
    let mut cells = Vec::new();
    for s in &m.line.structures {
        for x in s.strings.iter().filter(|x| x.insulator.is_some()) {
            cells.push((
                format!("{}\t{}", s.id, x.label),
                format!("{}", x.weight + 50.0),
            ));
        }
    }
    assert_eq!(cells.len(), 7);
    let typed: Vec<(&str, &str, &str)> = cells
        .iter()
        .flat_map(|(key, w)| [(key.as_str(), "library label", ""), (key, "weight N", w)])
        .collect();
    let line = applied(&m, &typed)
        .unwrap()
        .resolve(types, library)
        .unwrap();
    for (key, _) in &cells {
        let (x, y) = (string(&m.line, key), string(&line, key));
        assert_eq!(y.insulator, None, "{key}");
        assert_eq!(y.weight, x.weight + 50.0, "{key}");
        assert_eq!(kept(y), kept(x), "{key}");
    }
    let (was, is) = (placed(&m.line, library), placed(&line, library));
    assert_eq!((was.len(), is.len()), (7, 7));
    for ((what, a), (now, b)) in was.iter().zip(&is) {
        assert_eq!((what, a.len()), (now, b.len()));
        for ((state, a), (now, b)) in a.iter().zip(b) {
            let ((kind, a), (then, b)) = (numbers(a), numbers(b));
            assert_eq!((state, kind, a.len()), (now, then, b.len()), "{what}");
            let near = a.iter().zip(&b).all(|(p, q)| (p - q).abs() < 1e-5);
            assert!(near, "{what}: {a:?} {b:?}");
        }
    }
}

/// Nothing else changed: its entry again, no value of the entry's its own.
/// Cells typed in the same row stand over what the entry gave; a rating
/// typed is no design value because the entry's are.
#[test]
fn cells_typed_with_the_label_emptied_stand() {
    let m = project("table-label-typed", &assemblies(), on_assemblies);
    let line = applied(&m, &[("T3\tS1", "library label", "")]).unwrap();
    let x = string(&line, "T3\tS1");
    assert_eq!(x.insulator.as_deref(), Some(TWIN));
    assert_eq!((x.max_load, x.shapes.len()), (None, 0));

    let key = "T3\tS1";
    let line = applied(
        &m,
        &[
            (key, "library label", ""),
            (key, "weight N", "1500"),
            (key, "max load N", "80000"),
            (key, "max swing °", ""),
        ],
    )
    .unwrap();
    let x = string(&line, key);
    assert_eq!((x.insulator.as_deref(), x.weight), (None, 1500.0));
    assert_eq!((x.max_load, x.max_swing_deg), (Some(80_000.0), None));
    assert_eq!(x.max_swing_across_deg, Some(52.0));
    assert_eq!(x.ratings, Some(RatingKind::FailingLoad));
    assert_eq!(x.shapes.len(), 4);
}

/// An entry with blocked shapes: refused in the words of the other places.
#[test]
fn a_library_cell_with_blocked_shapes_is_not_emptied() {
    let mut library = assemblies();
    library[1].volumes.twist = Freedom::Blocked;
    let m = project("table-label-blocked", &library, on_assemblies);
    let e = applied(&m, &[("T3\tS1", "library label", "")])
        .err()
        .unwrap();
    assert!(
        e.contains(TWIN)
            && e.contains("blocked (twist)")
            && e.contains("a string cannot keep that as its own"),
        "{e}"
    );
}

/// Another cell of a library post's row changed: its compression stays its
/// entry's (dimmed), a design value.
#[test]
fn a_library_posts_compression_stays_its_entrys() {
    let m = project("table-post-compression", &assemblies(), on_assemblies);
    let key = "T2\tS1";
    let rows = K.rows(&m, 0);
    let row = rows.iter().find(|r| r.key == key).unwrap();
    let c = K.column("compression N");
    assert_eq!((row.cells[c].as_str(), row.defaulted[c]), ("41000", true));
    let line = applied(&m, &[(key, "description", "changed")]).unwrap();
    let x = string(&line, key);
    assert_eq!((x.insulator.as_deref(), x.compression), (Some(POST), None));
    let (types, library) = m.types.as_ref().unwrap();
    let x = string(&m.line, key).clone();
    let line = line.resolve(types, library).unwrap();
    let y = string(&line, key);
    assert_eq!(y.compression, Some(41_000.0));
    assert_eq!(
        (y.ratings, x.ratings),
        (x.ratings, Some(RatingKind::DesignValue))
    );
}
