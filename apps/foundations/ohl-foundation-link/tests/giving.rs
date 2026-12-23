// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Invented structures on feet that have moved: what comes out holds in
//! equilibrium and fits together, and the loads on feet that have not moved
//! stay beside.

use ohl_foundation_link::stands::{CREEP, RESISTANCE_LEFT, WIRES};
use ohl_foundation_link::{
    Ask, FootMovements, JointOptions, LoadTable, SectionLibrary, Stands, default_budget,
    support_loads,
};
use ohl_foundation_model::loads::{CaseLoads, SupportLoads};
use ohl_structure_loads::{At, LoadRow, Source};

fn row(case: &str, joint: &str, force: [f64; 3]) -> LoadRow {
    LoadRow {
        case: case.into(),
        load: None,
        at: At::Joint,
        label: joint.into(),
        force,
        source: Source::Typed,
        evaluated: None,
        missing: None,
        note: String::new(),
        area: None,
        moment: [0.0; 3],
    }
}

const AREA: f64 = 1000e-6;
const E: f64 = 210e9;

/// Four hinged legs from (±2, ±2, 0) m to a top at (0, 0, 4) m.
const PYRAMID: &str = r#"id = "py"
name = "pyramid (invented)"
kind = "lattice"
[analysis]
nonlinear = false
self_weight = false
capacity = "simple"
[[material]]
id = "steel"
elasticity = "210 GPa"
yield = "200 MPa"
[[section]]
id = "s"
material = "steel"
area = "1000 mm2"
iy = "200 cm4"
iz = "200 cm4"
[[node]]
id = "bl"
point = [-2, -2, 0]
support = "pinned"
[[node]]
id = "br"
point = [2, -2, 0]
support = "pinned"
[[node]]
id = "ar"
point = [2, 2, 0]
support = "pinned"
[[node]]
id = "al"
point = [-2, 2, 0]
support = "pinned"
[[node]]
id = "top"
point = [0, 0, 4]
[[member]]
id = "1"
nodes = ["bl", "top"]
section = "s"
kind = "truss"
[[member]]
id = "2"
nodes = ["br", "top"]
section = "s"
kind = "truss"
[[member]]
id = "3"
nodes = ["ar", "top"]
section = "s"
kind = "truss"
[[member]]
id = "4"
nodes = ["al", "top"]
section = "s"
kind = "truss"
"#;

/// An invented solid pole, 300 mm all along, 10 m high; at its top 3 kN to
/// the right and 20 kN down.
const POLE: &str = r#"format = "ohl-structure"
version = 23
id = "p"
name = "pole (invented)"
kind = "pole"
foot = "0 m"
[[point]]
label = "A1"
point = ["0 m", "0 m", "10 m"]
[pole]
material = "wood"
wall = "solid"
fibre_stress = "40 MPa"
density = "600 kg/m3"
[[pole.outline]]
z = "0 m"
diameter = "300 mm"
[[pole.outline]]
z = "10 m"
diameter = "300 mm"
[[load_case]]
name = "wind"
[[load_case.structure.point]]
value = "3 kN"
direction = "x"
points = ["A1"]
[[load_case.structure.point]]
value = "20 kN"
direction = "-z"
points = ["A1"]
"#;

fn solve(
    text: &str,
    rows: Option<Vec<LoadRow>>,
    moved: Option<&FootMovements>,
) -> Result<SupportLoads, String> {
    let sections = SectionLibrary::default();
    let table = rows.map(|rows| LoadTable { rows });
    let ask = Ask {
        text,
        dir: None,
        sections: &sections,
        table: table.as_ref(),
        behind: None,
        made: None,
        extension: None,
        case: None,
        options: JointOptions::default(),
        stands: Stands { moved },
        software: "test",
    };
    support_loads(&ask, &default_budget())
}

fn moved(text: &str) -> FootMovements {
    let head = "format = \"ohl-foot-movements\"\nversion = 1\n";
    FootMovements::parse(&format!("{head}{text}")).unwrap()
}

/// 60 kN to the right and 200 kN down at the top (a table's vertical is
/// down): two feet are pulled a little less than they are pressed.
fn wind() -> Vec<LoadRow> {
    vec![row("wind", "top", [60e3, 10e3, 200e3])]
}

fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    (0..3).map(|k| a[k] * b[k]).sum()
}

/// Whether the legs, stretched by their forces, meet at one top when the
/// feet stand where `d` puts them: three of them say where it is, the fourth
/// has to agree. m.
fn gap(l: &SupportLoads, c: &CaseLoads, d: &[[f64; 3]]) -> f64 {
    let mut rows = Vec::new();
    for (k, f) in l.feet.iter().enumerate() {
        let to = [0, 1, 2].map(|i| [0.0, 0.0, 4.0][i] - f.position[i]);
        let long = dot(to, to).sqrt();
        let u = to.map(|v| v / long);
        // (A leg that pulls pulls its foot towards the top.)
        let n = dot(c.feet[k].force, u);
        rows.push((u, n * long / (E * AREA) + dot(d[k], u)));
    }
    // With the feet round the base the legs' directions add up as
    // u1 − u2 + u3 − u4 = 0, and so has the right side to.
    (rows.iter().zip([1.0, -1.0, 1.0, -1.0]))
        .map(|(r, s)| s * r.1)
        .sum()
}

/// One foot settled by 20 mm: the legs strained as they have to be; both
/// solves stay, and what has to be said is.
#[test]
fn a_foot_that_has_settled() {
    let slip =
        moved("[movements]\n[[movements.feet]]\njoint = \"br\"\ntranslation = [0, 0, -0.02]\n");
    let l = solve(PYRAMID, Some(wind()), Some(&slip)).unwrap();
    let solves: Vec<&str> = l.cases.iter().map(|c| c.solve.as_str()).collect();
    assert_eq!(solves, ["on its moved feet", "without the foot movements"]);
    let at = |f: &str| l.feet.iter().position(|g| g.id == f).unwrap();
    let mut d = [[0.0; 3]; 4];
    d[at("br")][2] = -0.02;
    assert!(gap(&l, &l.cases[0], &d).abs() < 1e-9);
    assert!(gap(&l, &l.cases[1], &[[0.0; 3]; 4]).abs() < 1e-9);
    // The settled foot is let off, its neighbours take more.
    let push = |c: usize, f: &str| -l.cases[c].feet[at(f)].force[2];
    assert!(push(0, "br") < push(1, "br") - 1e5 && push(0, "bl") > push(1, "bl") + 1e5);
    let said = l.notes.join("\n");
    for s in [RESISTANCE_LEFT, CREEP, WIRES] {
        assert!(said.contains(s), "{s}");
    }
}

#[test]
fn what_the_movements_are_counted_from() {
    let feet = "[movements]\n[[movements.feet]]\njoint = \"br\"\ntranslation = [0, 0, -0.02]\n";
    let fitted = moved(&format!("since = \"bolting\"\n{feet}"));
    assert_eq!(fitted.of_the_steel(), None);
    let l = solve(PYRAMID, Some(wind()), Some(&fitted)).unwrap();
    let none = solve(PYRAMID, Some(wind()), None).unwrap();
    assert_eq!(l.cases, none.cases);
    assert!(l.notes.iter().any(|n| n.contains("was fitted to them")));
    let later = moved(&format!("since = \"first_survey\"\n{feet}"));
    let l = solve(PYRAMID, Some(wind()), Some(&later)).unwrap();
    let said = |t: &str| l.notes.iter().any(|n| n.starts_with(t));
    assert!(said(
        "NOT ON THE SAFE SIDE: the feet's movements are counted from a first survey"
    ));
}

/// Measured on the concrete 0.5 m under the steel, the foundation tilted by
/// 1° to the right: the steel has moved by 0.5 m · tan 1° more to the right.
#[test]
fn measured_on_the_concrete() {
    let m = moved(
        "[movements]\n[[movements.feet]]\njoint = \"a\"\ntranslation = [0.01, 0, 0]\n\
         tilt_deg = [1.0, 0.0]\n[[measured_at]]\njoint = \"a\"\npoint = [0, 0, -0.5]\n",
    );
    let steel = m.of_the_steel().unwrap();
    let t = steel.feet[0].translation;
    assert!(
        (t[0] - 0.01 - 0.5 * 1.0_f64.to_radians()).abs() < 1e-9,
        "{t:?}"
    );
    // And back into a file and out again.
    assert_eq!(FootMovements::parse(&m.to_toml().unwrap()).unwrap(), m);
}

#[test]
fn what_cannot_be_measured_is_refused_at_its_key() {
    let at = |text: &str| -> Vec<String> {
        let head = "format = \"ohl-foot-movements\"\nversion = 1\n";
        let m: FootMovements = toml::from_str(&format!("{head}{text}")).unwrap();
        assert!(FootMovements::parse(&format!("{head}{text}")).is_err());
        m.problems().into_iter().map(|p| p.at).collect()
    };
    assert_eq!(at("[movements]\n"), ["movements.feet"]);
    let twice =
        "[movements]\n[[movements.feet]]\njoint = \"a\"\n[[movements.feet]]\njoint = \"a\"\n";
    assert_eq!(at(twice), ["movements.feet.1.joint"]);
    let other = "[movements]\n[[movements.feet]]\njoint = \"all\"\n[[measured_at]]\n\
                 joint = \"b\"\npoint = [0, 0, 0]\n[[measured_at]]\njoint = \"all\"\n\
                 point = [0, 0, 0]\n";
    assert_eq!(at(other), ["measured_at.0.joint", "measured_at.1.joint"]);
    // A foot the structure does not have is no foot that did not move.
    let slip =
        moved("[movements]\n[[movements.feet]]\njoint = \"x\"\ntranslation = [0, 0, -0.02]\n");
    let e = solve(PYRAMID, Some(wind()), Some(&slip)).unwrap_err();
    assert!(e.contains("foot x, which is not there"), "{e}");
}

/// A pole leaning as measured gets the loads leaning and upright (its load
/// at the top at a lever of 10 m · tan 1°).
#[test]
fn a_pole_that_was_measured_to_lean() {
    let slip = moved("[movements]\n[[movements.feet]]\njoint = \"base\"\ntilt_deg = [1.0, 0.0]\n");
    let l = solve(POLE, None, Some(&slip)).unwrap();
    let my = |k: usize| l.cases[k].feet[0].moment[1];
    let solves: Vec<&str> = l.cases.iter().map(|c| c.solve.as_str()).collect();
    assert_eq!(solves, ["on its moved feet", "without the foot movements"]);
    let more = my(0) - my(1);
    let lever = 20e3 * 10.0 * 1.0_f64.to_radians();
    assert!(
        more > 0.95 * lever && more < 1.2 * lever,
        "{more} against {lever}"
    );
}
