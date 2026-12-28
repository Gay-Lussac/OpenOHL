// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! What hangs without a wire set in load cases whose line forces name sets,
//! against values worked out by hand. Every value is invented.

use std::path::Path;

use ohl_structures::{LibraryItem, StructureType};

use super::bare_points::{HUNG, LARGEST, NOT_HUNG, NOT_SENT, SHARED, WITH_WIRES};
use super::*;

/// A1 carries set 1, A2 set 2, A3 a string of 5 kN without a wire.
const STRUCTURE: &str = r#"
format = "ohl-structure"
version = 8
id = "test"
name = "test"
kind = "lattice"
[[point]]
label = "A1"
point = ["5 m", "0 m", "20 m"]
[[point]]
label = "A2"
point = ["-5 m", "0 m", "20 m"]
[[point]]
label = "A3"
point = ["4 m", "0 m", "15 m"]
[[wire]]
label = "W3"
[[string]]
label = "S3"
top = "A3"
wire = "W3"
length = "3 m"
weight = "5000 N"
"#;

fn structure() -> StructureType {
    StructureType::parse(Path::new("test.ohls"), STRUCTURE).unwrap()
}

/// The line's values (N; transverse, longitudinal, vertical): at A1 and A2 as
/// solved, at A3 the string's 5 kN, 400 N of wind on it in "wind".
fn line() -> LineValues {
    use LineQuantity as Q;
    let mut values = Vec::new();
    for (case, point, f) in [
        ("wind", "A1", [3000.0, 0.0, 9000.0]),
        ("wind", "A2", [3000.0, 0.0, 9000.0]),
        ("wind", "A3", [400.0, 0.0, 5000.0]),
        ("calm", "A1", [0.0, 0.0, 8000.0]),
        ("calm", "A2", [0.0, 0.0, 8000.0]),
        ("calm", "A3", [0.0, 0.0, 5000.0]),
    ] {
        for (quantity, value) in [Q::Transverse, Q::Longitudinal, Q::Vertical]
            .into_iter()
            .zip(f)
        {
            values.push(LineValue {
                case: case.into(),
                point: Some(point.into()),
                set: None,
                quantity,
                value,
            });
        }
    }
    LineValues {
        points: [("A1", vec![1]), ("A2", vec![2]), ("A3", vec![])]
            .map(|(label, sets)| LinePoint {
                label: label.into(),
                sets,
                phases: Vec::new(),
                ..LinePoint::default()
            })
            .to_vec(),
        values,
        ..LineValues::default()
    }
}

/// Line forces of one set, the same factor on each axis.
fn of_set(result: &str, set: u32, factor: f64) -> LineForces {
    LineForces {
        sets: vec![set],
        vertical: factor,
        transverse: factor,
        longitudinal: factor,
        ..LineForces::new(result)
    }
}

fn case(tables: Vec<LineForces>) -> LoadCaseRecipe {
    let mut c = LoadCaseRecipe::new("c");
    c.line = tables;
    c.check().unwrap();
    c
}

fn table(c: &LoadCaseRecipe, line: &LineValues) -> LoadTable {
    evaluate(std::slice::from_ref(c), &structure(), line)
}

/// The one row at A3.
fn a3(t: &LoadTable) -> LoadRow {
    let rows: Vec<&LoadRow> = t.rows.iter().filter(|r| r.label == "A3").collect();
    assert_eq!(rows.len(), 1, "{rows:?}");
    rows[0].clone()
}

/// As the cases a design code's plugin makes: every set in a table, one
/// factor. The point is taken once, with that factor; the other rows stay.
#[test]
fn a_point_without_a_set_is_taken_once() {
    let c = case(vec![of_set("wind", 1, 1.4), of_set("wind", 2, 1.4)]);
    let t = table(&c, &line());
    let r = a3(&t);
    assert_eq!(r.force, [1.4 * 400.0, 0.0, 1.4 * 5000.0]);
    assert!(r.missing.is_none() && !r.note.contains("NOT ON"), "{r:?}");
    assert!(r.note.contains("taken once"), "{}", r.note);
    assert!(bare_notes(&t, "c").is_empty());
    assert_eq!(t.rows.len(), 3, "{:?}", t.rows);
    // As in a table of every point.
    let every = LineForces {
        sets: Vec::new(),
        ..of_set("wind", 1, 1.4)
    };
    assert_eq!(
        a3(&table(&case(vec![every.clone()]), &line())).force,
        r.force
    );
    // One table of every point beside others: from that one alone, as before.
    let c = case(vec![every, of_set("calm", 2, 0.9)]);
    assert_eq!(a3(&table(&c, &line())).force, r.force);
    // Turned off in one of them: off.
    let mut c = case(vec![of_set("wind", 1, 1.4), of_set("wind", 2, 1.4)]);
    c.line[1].off.push("A3".into());
    let r = a3(&table(&c, &line()));
    assert!(r.force == [0.0; 3] && r.note.starts_with("off"), "{r:?}");
}

/// Sets in different line results: the forces of the one where they are
/// largest, said, whichever comes first.
#[test]
fn of_several_results_the_largest() {
    for turned in [false, true] {
        let mut tables = vec![of_set("calm", 1, 1.4), of_set("wind", 2, 1.4)];
        if turned {
            tables.reverse();
        }
        let t = table(&case(tables), &line());
        let r = a3(&t);
        assert_eq!(r.force, [1.4 * 400.0, 0.0, 1.4 * 5000.0]);
        assert!(
            r.note.contains("other forces there in calm") && r.note.contains(LARGEST),
            "{}",
            r.note
        );
        let said = bare_notes(&t, "c");
        assert!(
            said.len() == 1
                && said[0].starts_with("NOT ON THE SAFE SIDE")
                && said[0].contains("A3"),
            "{said:?}"
        );
    }
}

/// Different factors on the sets: the case's own on the structure's weight
/// and on the wind on its body; without them the largest, said.
#[test]
fn of_different_factors_the_one_on_no_wire() {
    let mut c = case(vec![of_set("wind", 1, 1.3), of_set("wind", 2, 0.9)]);
    let t = table(&c, &line());
    let r = a3(&t);
    assert_eq!(r.force, [1.3 * 400.0, 0.0, 1.3 * 5000.0]);
    assert!(
        r.note.contains("vertical factors 0.9 and 1.3") && r.note.contains(LARGEST),
        "{}",
        r.note
    );
    let wind = BodyWindLoad {
        pressure: Some(500.0),
        factor: 1.5,
        ..BodyWindLoad::new(WindFrom::Left)
    };
    c.structure = Some(OwnLoads {
        self_weight: Some(1.35),
        wind: vec![wind],
        ..OwnLoads::default()
    });
    c.check().unwrap();
    let r = a3(&table(&c, &line()));
    assert_eq!(r.force, [1.5 * 400.0, 0.0, 1.35 * 5000.0]);
    assert!(!r.note.contains("NOT ON"), "{}", r.note);
}

/// The line sent nothing there, or something the structure has no point for:
/// said, never left out in silence.
#[test]
fn what_cannot_be_counted_is_said() {
    let mut old = line();
    old.points.pop();
    old.values.retain(|v| v.point.as_deref() != Some("A3"));
    for tables in [
        vec![of_set("wind", 1, 1.4), of_set("wind", 2, 1.4)],
        vec![LineForces::new("wind")],
    ] {
        let t = table(&case(tables), &old);
        let r = a3(&t);
        assert!(r.force == [0.0; 3] && r.missing.is_none(), "{r:?}");
        assert!(r.note.starts_with("S3 there; NOT ON"), "{}", r.note);
        let said = bare_notes(&t, "c");
        assert!(said.len() == 1 && said[0].contains(NOT_SENT), "{said:?}");
    }
    // (A case of which the line sent nothing at all: its other rows say so.)
    let t = table(&case(vec![LineForces::new("another")]), &old);
    assert!(t.rows.iter().all(|r| r.label != "A3"), "{:?}", t.rows);

    let mut own = line();
    own.points[2].label = "W9".into();
    for v in &mut own.values {
        if v.point.as_deref() == Some("A3") {
            v.point = Some("W9".into());
        }
    }
    let t = table(&case(vec![of_set("wind", 1, 1.4)]), &own);
    let r = t.rows.iter().find(|r| r.label == "W9").unwrap();
    let why = r.missing.as_ref().unwrap();
    assert!(why.contains("a string or a counterweight at W9"), "{why}");
}

/// A point whose wires are in no table of the case (a circuit not strung
/// yet): said in the row and the result; off where turned off.
#[test]
fn a_point_with_no_wire_of_the_case_is_said() {
    let mut c = case(vec![of_set("wind", 1, 1.4)]);
    let t = table(&c, &line());
    let a2: Vec<_> = t.rows.iter().filter(|r| r.label == "A2").collect();
    assert_eq!(a2.len(), 1, "{a2:?}");
    assert!(a2[0].force == [0.0; 3] && a2[0].missing.is_none(), "{a2:?}");
    assert!(a2[0].note.contains(WITH_WIRES), "{}", a2[0].note);
    // (Nor what a jumper of set 2 has in A3's sum.)
    let said = bare_notes(&t, "c");
    assert!(said.len() == 2 && said[0].contains(" at A2 "), "{said:?}");
    assert!(said[1].contains(" at A3:"), "{said:?}");
    c.line[0].off.extend(["A2".into(), "A3".into()]);
    let t = table(&c, &line());
    assert!(bare_notes(&t, "c").is_empty());
    let a2 = t.rows.iter().find(|r| r.label == "A2").unwrap();
    assert!(a2.note.starts_with("off"), "{}", a2.note);
}

/// With what hangs there alone sent (900 N of string, 70 N of wind on it, a
/// post's moment): taken once with the case's factor, nothing of the wire;
/// off where turned off; a point with one of its wires in the case as sent.
#[test]
fn a_point_with_no_wire_of_the_case_has_its_strings() {
    let mut line = with_strings_alone();
    let at = |t: &LoadTable, label: &str| {
        let rows: Vec<_> = t.rows.iter().filter(|r| r.label == label).collect();
        assert_eq!(rows.len(), 1, "{label}: {rows:?}");
        rows[0].clone()
    };
    let mut c = case(vec![of_set("wind", 1, 1.4)]);
    let t = table(&c, &line);
    let a2 = at(&t, "A2");
    assert_eq!(a2.force, [1.4 * 70.0, 0.0, 1.4 * 900.0]);
    assert_eq!(a2.moment, [0.0, 1400.0, 0.0]);
    assert!(
        a2.note.contains("strings and counterweights alone"),
        "{}",
        a2.note
    );
    // Nobody said that they hang there: counted, and said.
    let said = bare_notes(&t, "c");
    assert!(said.len() == 1 && said[0].contains(HUNG), "{said:?}");
    assert!(said[0].contains(" at A2 without a wire"), "{said:?}");
    // Said that they do: the same without the remark. That they do not: off.
    // Of another wire: they hang.
    for (sets, hung, force) in [
        (vec![2], true, a2.force),
        (vec![2], false, [0.0; 3]),
        (vec![7], false, a2.force),
    ] {
        let mut known = c.clone();
        known.unstrung = Some(Unstrung { sets, hung });
        let t = table(&known, &line);
        let row = at(&t, "A2");
        assert_eq!(row.force, force);
        assert_eq!(row.note.starts_with(NOT_HUNG), force == [0.0; 3]);
        assert!(bare_notes(&t, "c").is_empty(), "{:?}", bare_notes(&t, "c"));
        assert_eq!(at(&t, "A1"), at(&table(&c, &line), "A1"));
    }
    // The wire's own point and the one without a wire: as before, once.
    assert_eq!(at(&t, "A1").force, [1.4 * 3000.0, 0.0, 1.4 * 9000.0]);
    assert_eq!(at(&t, "A3").force, [1.4 * 400.0, 0.0, 1.4 * 5000.0]);
    // Every set named (a broken wire's too): nothing alone.
    let both = case(vec![of_set("wind", 1, 1.4), of_set("wind", 2, 1.4)]);
    let whole = table(&both, &line);
    assert_eq!(at(&whole, "A2").force, [1.4 * 3000.0, 0.0, 1.4 * 9000.0]);
    // A second wire at A2, that one in the case: the line's sum as it is.
    let mut two = line.clone();
    two.points[1].sets = vec![1, 2];
    let sum = at(&table(&c, &two), "A2");
    assert_eq!(sum.force, [1.4 * 3000.0, 0.0, 1.4 * 9000.0]);
    assert!(sum.note.contains(SHARED), "{}", sum.note);
    let said = bare_notes(&table(&c, &two), "c");
    assert!(
        said.len() == 1 && said[0].starts_with("NOT ON THE SAFE SIDE: what hangs at A2: "),
        "{said:?}"
    );
    assert!(bare_notes(&table(&both, &two), "c").is_empty());
    // Turned off; nothing hanging there: no row.
    c.line[0].off.push("A2".into());
    assert!(at(&table(&c, &line), "A2").note.starts_with("off"));
    c.line[0].off.clear();
    for s in line.strings_alone.iter_mut().filter(|s| s.point == "A2") {
        (s.force, s.moment) = ([0.0; 3], None);
    }
    assert!(table(&c, &line).rows.iter().all(|r| r.label != "A2"));
}

/// [`line`] with what hangs at each point without the wires.
fn with_strings_alone() -> LineValues {
    let mut line = line();
    for (case, wind) in [("wind", 70.0), ("calm", 0.0)] {
        for (point, down) in [("A1", 800.0), ("A2", 900.0), ("A3", 5000.0)] {
            line.strings_alone.push(StringsAlone {
                case: case.into(),
                point: point.into(),
                force: [
                    if point == "A3" {
                        wind * 40.0 / 7.0
                    } else {
                        wind
                    },
                    0.0,
                    down,
                ],
                moment: (point == "A2").then(|| PointMoments {
                    case: case.into(),
                    point: point.into(),
                    from_vertical: [0.0, 1000.0, 0.0],
                    ..PointMoments::default()
                }),
            });
        }
    }
    line
}

/// A3 holds jumpers: of wires in the case (its whole load), of ones that are
/// not (its string alone), of both, or of nobody knows which (whole, said).
/// The same where only a jumper ends on a point's wire set.
#[test]
fn a_jumper_goes_with_the_wires_it_joins() {
    let c = case(vec![of_set("wind", 1, 1.4)]);
    let both = case(vec![of_set("wind", 1, 1.4), of_set("wind", 2, 1.4)]);
    let mut line = with_strings_alone();
    // 1.1 kN of jumper beside the string's 5 kN.
    for v in line.values.iter_mut() {
        if v.point.as_deref() == Some("A3") && v.quantity == LineQuantity::Vertical {
            v.value += 1100.0;
        }
    }
    let (whole, alone) = (1.4 * 6100.0, 1.4 * 5000.0);
    for (jumpers, down, said) in [
        (vec![vec![1]], whole, false),
        (vec![vec![2]], alone, false),
        (vec![vec![1, 2]], alone, false),
        (vec![vec![1], vec![2]], whole, true),
        (vec![vec![]], whole, true),
        // (Values of before the jumpers were sent.)
        (vec![], whole, true),
    ] {
        line.points[2].jumpers = jumpers.clone();
        let t = table(&c, &line);
        assert_eq!(a3(&t).force[2], down, "{jumpers:?}");
        let notes = bare_notes(&t, "c");
        // (A2 holds a wire that is not in the case: its strings always.)
        assert_eq!(notes.len(), 1 + usize::from(said), "{jumpers:?}: {notes:?}");
        let hung = notes.iter().find(|n| n.contains(HUNG)).unwrap();
        assert_eq!(hung.contains("A3"), down == alone, "{jumpers:?}: {hung}");
        assert_eq!(notes.iter().any(|n| n.contains(SHARED)), said, "{notes:?}");
        assert_eq!(a3(&t).note.contains(SHARED), said, "{jumpers:?}");
        let t = table(&both, &line);
        assert_eq!(a3(&t).force[2], whole, "{jumpers:?}");
        assert!(bare_notes(&t, "c").is_empty(), "{jumpers:?}");
    }
    // A1's wire strung, the jumper from it to set 2 is not: its part is in
    // the sum there.
    line.points[2].jumpers = vec![vec![1, 2]];
    line.points[0].jumpers = vec![vec![1, 2]];
    let mut known = c.clone();
    known.unstrung = Some(Unstrung {
        sets: vec![2],
        hung: false,
    });
    let t = table(&known, &line);
    assert!(a3(&t).note.starts_with(NOT_HUNG), "{}", a3(&t).note);
    let said = bare_notes(&t, "c");
    assert!(said.len() == 1 && said[0].contains(" at A1:"), "{said:?}");
    // At A2 a jumper of the strung wire ends on set 5, which has no wire.
    line.points[0].jumpers.clear();
    (line.points[1].sets, line.points[1].jumper_ends) = (vec![5], vec![5]);
    line.points[1].jumpers = vec![vec![1]];
    let t = table(&c, &line);
    let a2 = t.rows.iter().find(|r| r.label == "A2").unwrap();
    assert_eq!(a2.force, [1.4 * 3000.0, 0.0, 1.4 * 9000.0]);
    let said = bare_notes(&t, "c");
    assert!(!said.iter().any(|n| n.contains("A2")), "{said:?}");
}
