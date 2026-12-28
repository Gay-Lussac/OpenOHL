// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! One wire's own pull (`[[load_case.pull]]`) and the pressure that
//! includes the shape in the file (`.ohlslc` version 5, 2026-12-22), against
//! values worked out by hand. Every value is invented.

use std::path::Path;

use ohl_structures::{LibraryItem, StructureType};

use super::*;

/// A1 carries set 1, A2 the sets 2 and 102 (dead-ended, one a side).
const STRUCTURE: &str = r#"
id = "test"
name = "test"
kind = "lattice"

[[point]]
label = "A1"
point = ["5 m", "0 m", "20 m"]

[[point]]
label = "A2"
point = ["-5 m", "0 m", "20 m"]
"#;

fn structure() -> StructureType {
    StructureType::parse(Path::new("test.ohls"), STRUCTURE).unwrap()
}

/// The line's values in "wind" (N; transverse, longitudinal, vertical, then
/// the pulls back T, L and ahead T, L):
///
/// - A1: sent (200, 500, 1000), back (0, −20000), ahead (0, 20500);
/// - A2: sent (6000, −2000, 2000); set 2 back (0, −10000), set 102 ahead
///   (6000, 8000): a wire leaving at atan2(8, 6) = 53.13°, pull 10 kN.
fn line() -> LineValues {
    use LineQuantity as Q;
    let quantities = [
        Q::Transverse,
        Q::Longitudinal,
        Q::Vertical,
        Q::PullBackTransverse,
        Q::PullBackLongitudinal,
        Q::PullAheadTransverse,
        Q::PullAheadLongitudinal,
    ];
    let mut values = Vec::new();
    let mut add = |point: &str, set: Option<u32>, from: usize, f: &[f64]| {
        for (q, v) in quantities[from..].iter().zip(f) {
            values.push(LineValue {
                case: "wind".into(),
                point: Some(point.into()),
                set,
                quantity: *q,
                value: *v,
            });
        }
    };
    add(
        "A1",
        None,
        0,
        &[200.0, 500.0, 1000.0, 0.0, -20_000.0, 0.0, 20_500.0],
    );
    add(
        "A2",
        None,
        0,
        &[6000.0, -2000.0, 2000.0, 0.0, -10_000.0, 6000.0, 8000.0],
    );
    add("A2", Some(2), 3, &[0.0, -10_000.0, 0.0, 0.0]);
    add("A2", Some(102), 3, &[0.0, 0.0, 6000.0, 8000.0]);
    LineValues {
        points: [("A1", vec![1]), ("A2", vec![2, 102])]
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

fn pull(set: u32, side: SpanSide, share: f64, direction: Option<f64>) -> WirePull {
    WirePull {
        set,
        side,
        share,
        direction,
        by: "Example rules 1.2".into(),
    }
}

fn case(pulls: Vec<WirePull>) -> LoadCaseRecipe {
    let mut c = LoadCaseRecipe::new("c");
    c.line.push(LineForces::new("wind"));
    c.pulls = pulls;
    c
}

fn forces(c: &LoadCaseRecipe) -> [[f64; 3]; 2] {
    c.check().unwrap();
    let t = evaluate(std::slice::from_ref(c), &structure(), &line());
    let missing: Vec<_> = t.missing().collect();
    assert!(missing.is_empty(), "{missing:?}");
    ["A1", "A2"].map(|l| t.rows.iter().find(|r| r.label == l).unwrap().force)
}

fn close(a: [f64; 3], b: [f64; 3]) {
    for k in 0..3 {
        assert!((a[k] - b[k]).abs() < 1e-8, "{a:?} {b:?}");
    }
}

/// By hand, force = sent + share · turned pull − pull:
///
/// - set 1 ahead at 50 %: L = 500 − 0.5·20500 = −9750;
/// - set 102 ahead at 40 % towards the left: T = 6000 + 0.4·(−10000) −
///   6000 = −4000, L = −2000 − 8000 = −10000;
/// - with the vertical, transverse and longitudinal factors 1.4: all × 1.4.
#[test]
fn shares_and_directions_by_hand() {
    let mut c = case(vec![
        pull(1, SpanSide::Ahead, 0.5, None),
        pull(102, SpanSide::Ahead, 0.4, Some(180.0)),
    ]);
    let [a, b] = forces(&c);
    close(a, [200.0, -9750.0, 1000.0]);
    close(b, [-4000.0, -10_000.0, 2000.0]);
    let l = &mut c.line[0];
    (l.vertical, l.transverse, l.longitudinal) = (1.4, 1.4, 1.4);
    let [_, b] = forces(&c);
    close(b, [-5600.0, -14_000.0, 2800.0]);
    let words = describe(&c);
    assert!(
        words.contains(
            "set 1 ahead: 50 % of its pull; set 102 ahead: 40 % of its pull towards 180°"
        ),
        "{words}"
    );
}

/// The whole pull at right angles to the wire, to its right: (8000, −6000)
/// in place of (6000, 8000).
#[test]
fn a_pull_turned_at_right_angles_keeps_its_size() {
    let along = 8.0f64.atan2(6.0).to_degrees();
    let [_, b] = forces(&case(vec![pull(
        102,
        SpanSide::Ahead,
        1.0,
        Some(along - 90.0),
    )]));
    close(b, [8000.0, -16_000.0, 2000.0]);
}

/// The pulls sum to what the line gives: every wire named with its whole
/// pull is the case without them, bit for bit; every wire with none leaves
/// the force sent less every pull (the wind across, the weight).
#[test]
fn the_pulls_sum_to_what_the_line_gives() {
    let wires = [
        (1, SpanSide::Back),
        (1, SpanSide::Ahead),
        (2, SpanSide::Back),
        (102, SpanSide::Ahead),
    ];
    let all = |share: f64| wires.map(|(s, side)| pull(s, side, share, None)).to_vec();
    let bits = |f: [[f64; 3]; 2]| f.map(|x| x.map(f64::to_bits));
    let plain = forces(&case(Vec::new()));
    assert_eq!(bits(forces(&case(all(1.0)))), bits(plain));
    let [a, b] = forces(&case(all(0.0)));
    close(a, [200.0, 0.0, 1000.0]);
    close(b, [0.0, 0.0, 2000.0]);
    // Its own part, one wire after the other, makes up the difference.
    let mut sum = [a, b];
    for (s, side) in wires {
        let mut p = all(0.0);
        p.iter_mut()
            .find(|q| q.set == s && q.side == side)
            .unwrap()
            .share = 1.0;
        let one = forces(&case(p));
        for k in 0..2 {
            for i in 0..3 {
                sum[k][i] += one[k][i] - [a, b][k][i];
            }
        }
    }
    for k in 0..2 {
        close(sum[k], plain[k]);
    }
}

/// A wire that is not there never runs as if it were.
#[test]
fn a_wire_that_is_not_there_is_said() {
    let why = |p: WirePull| {
        let t = evaluate(&[case(vec![p])], &structure(), &line());
        let m: Vec<String> = t.missing().filter_map(|r| r.missing.clone()).collect();
        m.join("; ")
    };
    let e = why(pull(7, SpanSide::Back, 0.0, None));
    assert!(e.contains("no point of the structure holds the set"), "{e}");
    let e = why(pull(2, SpanSide::Ahead, 0.0, None));
    assert!(e.contains("no pull on that side"), "{e}");
    // An older line-values file without the sets' parts.
    let mut old = line();
    old.values.retain(|v| v.set.is_none());
    let t = evaluate(
        &[case(vec![pull(2, SpanSide::Back, 0.0, None)])],
        &structure(),
        &old,
    );
    let r = t.rows.iter().find(|r| r.label == "A2").unwrap();
    assert!(r.missing.as_ref().unwrap().contains("version 7"), "{r:?}");
}

/// The line hangs a wire where the structure file has no point (a wire of
/// the placed structure's own): every case taking the line's forces there
/// says that they are left out, also without a pull of that wire; one taking
/// other sets only, or a result without a load there, does not.
#[test]
fn a_wire_the_structure_file_has_no_point_for_is_said() {
    let mut line = line();
    line.points.push(LinePoint {
        label: "W9".into(),
        sets: vec![9],
        phases: Vec::new(),
        ..LinePoint::default()
    });
    line.values.push(LineValue {
        case: "wind".into(),
        point: Some("W9".into()),
        set: None,
        quantity: LineQuantity::Vertical,
        value: 700.0,
    });
    let said = |c: LoadCaseRecipe, line: &LineValues| {
        let t = evaluate(&[c], &structure(), line);
        let m: Vec<String> = (t.missing())
            .map(|r| format!("{}: {}", r.label, r.missing.clone().unwrap()))
            .collect();
        m
    };
    let m = said(case(Vec::new()), &line);
    assert_eq!(m.len(), 1, "{m:?}");
    assert!(m[0].starts_with("W9: the line has a wire at W9 (set 9)"));
    let mut of = case(Vec::new());
    of.line[0].sets = vec![1, 9];
    assert_eq!(said(of.clone(), &line).len(), 1);
    of.line[0].sets = vec![1, 2];
    assert!(said(of, &line).is_empty());
    line.values.last_mut().unwrap().value = 0.0;
    assert!(said(case(Vec::new()), &line).is_empty());
}

/// A strain type at the end of a line: its point A2 has the sets 2 and 102,
/// the line only a wire of set 102, whose pull is then the point's. Without
/// that pull the wire's weight and the wind on it stay: sent (6000, 8000,
/// 1500) less (6000, 8000). Before, the whole row was left out as a value
/// not sent.
#[test]
fn a_strain_point_wired_to_one_side() {
    let two = STRUCTURE.to_owned()
        + r#"
[[wire]]
label = "W2"
set = 2
[[wire]]
label = "W102"
set = 102
[[string]]
label = "S2"
top = "A2"
wire = "W2"
length = "2 m"
strain = true
angle = "90 deg"
direction = "180 deg"
[[string]]
label = "S102"
top = "A2"
wire = "W102"
length = "2 m"
strain = true
angle = "90 deg"
direction = "0 deg"
"#;
    let two = StructureType::parse(Path::new("two.ohls"), &two).unwrap();
    let mut line = line();
    line.points[1].sets = vec![102];
    line.values
        .retain(|v| v.point.as_deref() == Some("A1") || v.set.is_none());
    let sent = [6000.0, 8000.0, 1500.0, 0.0, 0.0, 6000.0, 8000.0];
    let at_a2 = line
        .values
        .iter_mut()
        .filter(|v| v.point.as_deref() == Some("A2"));
    for (v, x) in at_a2.zip(sent) {
        v.value = x;
    }
    assert_eq!(targets(&two, &line)[1].sets, [2, 102]);
    let at = |c: &LoadCaseRecipe| {
        let t = evaluate(std::slice::from_ref(c), &two, &line);
        let r = t.rows.iter().find(|r| r.label == "A2").unwrap();
        (r.force, r.missing.clone())
    };
    let ahead = |share| case(vec![pull(102, SpanSide::Ahead, share, None)]);
    let (f, missing) = at(&ahead(0.0));
    assert_eq!(missing, None);
    close(f, [0.0, 0.0, 1500.0]);
    let (f, missing) = at(&ahead(0.5));
    assert_eq!(missing, None);
    close(f, [3000.0, 4000.0, 1500.0]);
    // The same by the shares of that set's line forces.
    let mut c = case(Vec::new());
    (c.line[0].sets, c.line[0].ahead) = (vec![102], Some(50.0));
    let (f, missing) = at(&c);
    assert_eq!(missing, None);
    close(f, [3000.0, 4000.0, 1500.0]);
    // A wire the line does not have there is not taken for the other one.
    let (_, missing) = at(&case(vec![pull(2, SpanSide::Back, 0.0, None)]));
    assert!(missing.unwrap().contains("set 2"));
}

/// Whose assumption it is: a design code's is named, the case's own marked.
#[test]
fn an_assumption_of_the_case_is_marked() {
    let note = |p: WirePull| {
        let t = evaluate(&[case(vec![p])], &structure(), &line());
        t.rows
            .iter()
            .find(|r| r.label == "A1")
            .unwrap()
            .note
            .clone()
    };
    let by = note(pull(1, SpanSide::Back, 0.0, None));
    assert!(
        by.contains("no pull: set 1 back (by Example rules 1.2"),
        "{by}"
    );
    assert!(!by.contains("NOT ON THE SAFE SIDE"), "{by}");
    let own = note(WirePull {
        by: String::new(),
        ..pull(1, SpanSide::Back, 0.0, None)
    });
    assert!(own.contains(SPAN_SHARE_ASSUMPTION), "{own}");
    assert!(own.contains("NOT ON THE SAFE SIDE"), "{own}");
}

const FILE: &str = r#"
format = "ohl-structure-load-cases"
version = 5

[[load_case]]
name = "one wire"

[[load_case.line]]
result = "wind"

[[load_case.pull]]
set = 102
side = "ahead"
share = "50 %"
direction = 37.5
by = "Example rules 1.2"

[[load_case.structure.wind]]
from = "left"
pressure = "500 Pa"
includes_shape = true
lee = 0.7
above = { height = "80 m", pressure = "700 Pa" }
"#;

/// The keys read, written back and read the same; a file without them stays
/// at the version it had; bad values refused with the reason.
#[test]
fn the_file_holds_them_at_version_5() {
    let f = StructureLoadCases::parse(FILE).unwrap();
    let c = &f.cases[0];
    assert_eq!((c.pulls[0].share, c.pulls[0].direction), (0.5, Some(37.5)));
    let w = &c.structure.as_ref().unwrap().wind[0];
    assert!(w.includes_shape);
    assert_eq!((w.lee, w.above.unwrap().height), (0.7, 80.0));
    assert_eq!(w.largest_pressure(), Some(700.0));
    let again = StructureLoadCases::new("", f.cases.clone());
    assert_eq!(again.version, Some(5));
    let text = toml::to_string(&again).unwrap();
    assert_eq!(StructureLoadCases::parse(&text).unwrap().cases, f.cases);

    let mut plain = f.cases[0].clone();
    plain.pulls.clear();
    let w = &mut plain.structure.as_mut().unwrap().wind[0];
    (w.includes_shape, w.lee, w.above) = (false, 1.0, None);
    assert_eq!(written_version(&[plain.clone()]), 3);
    let text = plain.to_toml();
    for key in ["pull", "includes_shape", "lee", "above"] {
        assert!(!text.contains(key), "{text}");
    }

    let refused = |from: &str, to: &str, why: &str| {
        let e = StructureLoadCases::parse(&FILE.replacen(from, to, 1)).unwrap_err();
        assert!(e.contains(why), "{e}");
    };
    refused("\"50 %\"", "1.5", "0 to 1");
    refused("\"50 %\"", "-0.1", "0 to 1");
    refused("lee = 0.7", "lee = 1.2", "lee 1.2");
    refused("includes_shape = true", "", "includes_shape = true");
    refused(
        "result = \"wind\"",
        "result = \"wind\"\nahead = 50.0",
        "not both",
    );
    refused(
        "[[load_case.line]]\nresult = \"wind\"",
        "",
        "needs [[load_case.line]]",
    );
    let twice = FILE.replacen(
        "[[load_case.structure.wind]]",
        "[[load_case.pull]]\nset = 102\nside = \"ahead\"\n\n[[load_case.structure.wind]]",
        1,
    );
    let e = StructureLoadCases::parse(&twice).unwrap_err();
    assert!(e.contains("given twice"), "{e}");
}
