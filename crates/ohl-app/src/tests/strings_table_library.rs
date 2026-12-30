// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The library label of a string emptied in the Strings table: the string
//! keeps everything its entry gave it (2026-12-27). Every value INVENTED.

use super::strings_deleted_assembly::{
    DEAD_END, POST, TWIN, assemblies, on_assemblies, placed, project,
};
use super::strings_given_here::{kept, numbers};
use super::*;

use crate::tables::{TableKind, TablePage};
use ohl_line::{InsulatorString, Structure};
use ohl_structures::{Freedom, RatingKind};

const K: TableKind = TableKind::Strings;

/// The stored line with `cells` (key, column, text) of the table applied.
pub(super) fn applied(
    m: &model::Model,
    cells: &[(&str, &str, &str)],
) -> Result<ohl_line::Line, String> {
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

pub(super) fn string<'a>(line: &'a ohl_line::Line, key: &str) -> &'a InsulatorString {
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

/// Another entry chosen in the library cell: weight, wind area, stiffness,
/// length and clamp are its own, nothing the old entry gave stays; the
/// string's own values and shapes do. (2026-12-27: the old entry's weight
/// and wind area stood over the new one's.)
#[test]
fn another_library_entry_gives_its_own_values() {
    let mut library = assemblies();
    // The suspension entry another in every value a string takes.
    let a = &mut library[1];
    a.length = ohl_core::units::Length::from_meters(2.75);
    a.weight = ohl_core::units::Force::from_newtons(640.0);
    a.wind_area = ohl_core::units::Area::from_square_meters(0.41);
    a.axial_stiffness = ohl_core::units::Force::from_newtons(1.7e7);
    a.max_load = Some(ohl_core::units::Force::from_newtons(88_000.0));
    let m = project("table-other-entry", &library, |line| {
        on_assemblies(line);
        // The post's string with its entry's values as its own, as other
        // windows leave them.
        let s = line.structures.iter_mut().find(|s| s.id == "T2").unwrap();
        let x = s.strings.iter_mut().find(|x| x.label == "S1").unwrap();
        x.weight = 1235.0;
        x.wind_area = 0.62;
        x.stiffness = Some(3.0e7);
        x.max_load = Some(123_000.0);
        x.compression = Some(41_000.0);
        x.cantilever_load = Some(9_100.0);
        x.ice_diameter = Some(0.22);
        x.ratings = Some(RatingKind::DesignValue);
        x.post = true;
    });
    let (types, insulators) = m.types.as_ref().unwrap();
    // As it is in the line once applied, placed.
    let placed = |mut line: ohl_line::Line| {
        line.place_strings().unwrap();
        line.resolve(types, insulators).unwrap()
    };
    let key = "T2\tS1";
    let line = placed(applied(&m, &[(key, "library label", TWIN)]).unwrap());
    let x = string(&line, key);
    assert_eq!(x.insulator.as_deref(), Some(TWIN));
    assert_eq!((x.weight, x.wind_area), (640.0, 0.41));
    assert_eq!(x.stiffness, Some(1.7e7));
    assert_eq!((x.max_load, x.compression), (Some(88_000.0), None));
    assert_eq!(
        (x.post, x.cantilever_load, x.ice_diameter),
        (false, None, None)
    );
    assert_eq!(x.max_swing_across_deg, Some(52.0));
    let s = line.structure("T2").unwrap();
    let long = s.string_length(x).unwrap();
    assert!((long - 2.75).abs() < 1e-9, "{long}");
    // Turned as it was.
    let was = string(&m.line, key);
    assert!((x.angle_deg - was.angle_deg).abs() < 1e-6);

    // Its own rating and shape stand; a strain entry sets the clamp; what is
    // typed in the row stands.
    let key = "T2\tS11";
    let line = placed(
        applied(
            &m,
            &[(key, "library label", DEAD_END), (key, "weight N", "999")],
        )
        .unwrap(),
    );
    let x = string(&line, key);
    assert_eq!((x.strain, x.post, x.weight), (true, false, 999.0));
    assert_eq!((x.compression, x.shapes.len()), (Some(17_000.0), 1));
    assert_eq!((x.exit_angle_deg, x.wind_area), (None, 0.62));
    assert_eq!(x.ratings, Some(RatingKind::FailingLoad));

    // The first entry of a string that had none.
    let key = "T1\tS1";
    assert_eq!(string(&m.line, key).insulator, None);
    let line = placed(applied(&m, &[(key, "library label", TWIN)]).unwrap());
    assert_eq!(string(&line, key).weight, 640.0);
}

/// The same on a string its structure type gives: it stays in its direction.
#[test]
fn another_entry_of_a_types_string_keeps_its_direction() {
    let mut m = super::types_drawings::typed_project("table-type-other-entry");
    let [_, _, dead_end, _] = assemblies();
    let (_, library) = m.types.as_mut().unwrap();
    library
        .insert(std::path::Path::new("a-dead-end.ohli"), dead_end)
        .unwrap();
    let (types, library) = m.types.as_ref().unwrap();
    // A dead end: level, not hanging.
    let (key, was) = m
        .line
        .structures
        .iter()
        .flat_map(|s| s.strings.iter().map(move |x| (s, x)))
        .filter(|(s, x)| x.strain && s.strings_to(&x.wire).count() == 1)
        .map(|(s, x)| (format!("{}\t{}", s.id, x.label), x.clone()))
        .next()
        .unwrap();
    assert!(was.angle_deg > 45.0, "{was:?}");
    let mut line = applied(&m, &[(&key, "library label", DEAD_END)]).unwrap();
    line.place_strings().unwrap();
    let line = line.resolve(types, library).unwrap();
    let x = string(&line, &key);
    let turned = (x.angle_deg - was.angle_deg).abs() + (x.direction_deg - was.direction_deg).abs();
    assert!(turned < 1e-6, "{x:?} {was:?}");
    assert_eq!((x.length, x.weight, x.strain), (3.5, 1236.0, true));
}
