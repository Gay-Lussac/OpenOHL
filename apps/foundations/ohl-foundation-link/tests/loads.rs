// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The loads on the foundations against equilibrium by hand, on invented
//! structures: a load to the right pushes the foundation to the right, a
//! weight pushes it down, the feet on the side the load comes from are
//! pulled up.

use std::path::Path;

use ohl_foundation_link::{
    Ask, Behind, JointOptions, LoadTable, PlacedValues, SectionLibrary, default_budget,
    support_loads,
};
use ohl_foundation_model::loads::{CaseLoads, SupportLoads};
use ohl_structure_loads::{At, LoadRow, PlacedLink, Source};

fn ask<'a>(text: &'a str, sections: &'a SectionLibrary, table: Option<&'a LoadTable>) -> Ask<'a> {
    Ask {
        text,
        dir: None,
        sections,
        table,
        behind: None,
        made: None,
        extension: None,
        case: None,
        options: JointOptions::default(),
        stands: Default::default(),
        software: "test",
    }
}

fn solve(text: &str, table: Option<&LoadTable>, options: JointOptions) -> SupportLoads {
    let sections = SectionLibrary::default();
    let ask = Ask {
        options,
        ..ask(text, &sections, table)
    };
    support_loads(&ask, &default_budget()).unwrap()
}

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

fn near(a: [f64; 3], b: [f64; 3], tol: f64) {
    for k in 0..3 {
        assert!((a[k] - b[k]).abs() <= tol, "{a:?} against {b:?}");
    }
}

/// Four legs from (±2, ±2, 0) m to a top at (0, 0, 4) m.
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
id = "al"
point = [-2, 2, 0]
support = "pinned"
[[node]]
id = "ar"
point = [2, 2, 0]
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
nodes = ["al", "top"]
section = "s"
kind = "truss"
[[member]]
id = "4"
nodes = ["ar", "top"]
section = "s"
kind = "truss"
"#;

/// 40 kN to the right and 20 kN down at the top. By hand: 5 kN down on each
/// foot; the overturning 40 · 4 = 160 kN m over the 4 m between the feet
/// gives a pair of 40 kN, 20 kN per foot: up on the left, down on the right.
/// A leg pulls along itself, half its vertical part in x and in y: 15 / 2 to
/// the right on the left feet, 25 / 2 on the right ones, 40 kN in all.
#[test]
fn four_feet_in_equilibrium_by_hand() {
    let table = LoadTable {
        rows: vec![
            // (The table's vertical is down.)
            row("wind", "top", [40e3, 0.0, 20e3]),
            row("ahead", "top", [0.0, 40e3, 0.0]),
        ],
    };
    let l = solve(PYRAMID, Some(&table), JointOptions::default());
    assert_eq!(l.structure, "py");
    let at = |id: &str| l.feet.iter().position(|f| f.id == id).unwrap();
    assert_eq!(l.feet[at("bl")].position, [-2.0, -2.0, 0.0]);
    let wind = &l.cases[0];
    assert_eq!((wind.case.as_str(), wind.solve.as_str()), ("wind", ""));
    for left in ["bl", "al"] {
        let f = wind.feet[at(left)];
        assert!((f.force[0] - 7.5e3).abs() < 1.0, "{f:?}");
        assert!((f.uplift() - 15e3).abs() < 1.0, "{f:?}");
        assert_eq!(f.compression(), 0.0);
    }
    for right in ["br", "ar"] {
        let f = wind.feet[at(right)];
        assert!((f.force[0] - 12.5e3).abs() < 1.0, "{f:?}");
        assert!((f.compression() - 25e3).abs() < 1.0, "{f:?}");
    }
    near(wind.sum(), [40e3, 0.0, -20e3], 1e-3);
    // Ahead: the two feet behind are pulled up, those ahead pushed down.
    let ahead = &l.cases[1];
    assert!((ahead.feet[at("bl")].uplift() - 20e3).abs() < 1.0);
    assert!((ahead.feet[at("br")].uplift() - 20e3).abs() < 1.0);
    assert!((ahead.feet[at("al")].compression() - 20e3).abs() < 1.0);
    // The moments of the feet's forces about the origin are the loads'.
    for (c, [mx, my]) in [(wind, [0.0, 160e3]), (ahead, [-160e3, 0.0])] {
        let (mut x, mut y) = (0.0, 0.0);
        for (p, f) in l.feet.iter().zip(&c.feet) {
            let (r, f, m) = (p.position, f.force, f.moment);
            x += r[1] * f[2] - r[2] * f[1] + m[0];
            y += r[2] * f[0] - r[0] * f[2] + m[1];
        }
        assert!((x - mx).abs() < 1.0 && (y - my).abs() < 1.0, "{x} {y}");
    }
    assert!(wind.incomplete.is_empty() && l.failed.is_empty());
    // Read again as written.
    assert_eq!(SupportLoads::parse(&l.to_json().unwrap()).unwrap(), l);
}

/// Equipment of 8 kN on the top (2026-12-27): 2 kN more down on each foot, and
/// the same case without it beside, where the feet are pulled up the most.
#[test]
fn the_equipment_stands_on_the_foundations() {
    let table = LoadTable {
        rows: vec![row("wind", "top", [40e3, 0.0, 0.0])],
    };
    let text = format!(
        "version = 44\n{PYRAMID}[[equipment]]\njoint = \"top\"\nweight = \"8 kN\"\n\
         wind_area_across = \"0 m²\"\nwind_area_along = \"0 m²\"\n"
    );
    let bare = solve(PYRAMID, Some(&table), JointOptions::default());
    let l = solve(&text, Some(&table), JointOptions::default());
    assert_eq!((bare.cases.len(), l.cases.len()), (1, 2));
    let left = |c: &CaseLoads| {
        let k = l.feet.iter().position(|f| f.id == "bl").unwrap();
        c.feet[k].uplift()
    };
    assert!((left(&bare.cases[0]) - 20e3).abs() < 1.0);
    let mut both: Vec<f64> = l.cases.iter().map(left).collect();
    both.sort_by(f64::total_cmp);
    assert!((both[0] - 18e3).abs() < 1.0, "{both:?}");
    assert!((both[1] - 20e3).abs() < 1.0, "{both:?}");
    let without = l.cases.iter().find(|c| !c.solve.is_empty()).unwrap();
    assert!(without.solve.contains("equipment"), "{}", without.solve);
}

/// The place's own links of its points count, not the type's: 4 kN down at
/// A1, linked to the top 1 kN on each foot, linked by the place to the foot
/// bl all of it there.
#[test]
fn the_links_of_the_place_count() {
    // Upright over the foot bl a post held by two others: what hangs on it
    // goes into bl alone.
    let member = |to: &str| {
        format!(
            "[[member]]\nid = \"p{to}\"\nnodes = [\"{to}\", \"post\"]\nsection = \"s\"\nkind = \"truss\"\n"
        )
    };
    let text = format!(
        "{PYRAMID}\n[[node]]\nid = \"post\"\npoint = [-2, -2, 4]\nkind = \"attach\"\n{}{}{}\n\
         [[point]]\nlabel = \"A1\"\nnode = \"top\"\n",
        member("bl"),
        member("br"),
        member("al")
    );
    let table = LoadTable {
        rows: vec![LoadRow {
            at: At::Point,
            ..row("weight", "A1", [0.0, 0.0, 4e3])
        }],
    };
    let mut line = PlacedValues::pending("P1", "invented line", "py", "");
    let sections = SectionLibrary::default();
    let of = |line: &PlacedValues| {
        let behind = Behind {
            recipes: &[],
            line: Some(line),
        };
        let ask = Ask {
            behind: Some(behind),
            ..ask(&text, &sections, Some(&table))
        };
        let l = support_loads(&ask, &default_budget())?;
        let feet = l.feet.iter().zip(&l.cases[0].feet);
        Ok::<_, String>(
            feet.map(|(f, load)| (f.id.clone(), load.compression().round()))
                .collect::<std::collections::BTreeMap<_, _>>(),
        )
    };
    let by_type = of(&line).unwrap();
    assert_eq!(by_type.values().collect::<Vec<_>>(), [&1e3; 4]);
    line.links.push(PlacedLink {
        label: "A1".into(),
        joint: Some("post".into()),
        offset: [0.0; 3],
        unlinked: false,
    });
    let by_place = of(&line).unwrap();
    assert_eq!(by_place["bl"], 4e3);
    assert_eq!(by_place.values().sum::<f64>(), 4e3);
    // One that cannot be put in is refused, not left at the type's joint.
    line.links[0].joint = Some("gone".into());
    let why = of(&line).unwrap_err();
    assert!(why.contains("refused"), "{why}");
}

/// What is missing or did not solve stays in the file.
#[test]
fn a_missing_load_and_a_failed_case_are_kept() {
    let mut gap = row("gap", "top", [0.0; 3]);
    gap.missing = Some("no line value".into());
    let table = LoadTable {
        rows: vec![
            row("wind", "top", [40e3, 0.0, 0.0]),
            row("gap", "top", [40e3, 0.0, 0.0]),
            gap,
            row("lost", "nowhere", [1e3, 0.0, 0.0]),
        ],
    };
    let l = solve(PYRAMID, Some(&table), JointOptions::default());
    let case = |n: &str| l.cases.iter().find(|c| c.case == n);
    assert!(case("wind").unwrap().incomplete.is_empty());
    let gap = &case("gap").unwrap().incomplete;
    assert!(
        gap.iter().any(|m| m == "joint top: no line value"),
        "{gap:?}"
    );
    assert!(case("lost").is_none());
    assert_eq!(l.failed.len(), 1);
    assert!(l.failed[0].why.contains("nowhere"), "{:?}", l.failed);
    // None solved: an error, with why.
    let only = LoadTable {
        rows: vec![row("lost", "nowhere", [1e3, 0.0, 0.0])],
    };
    let sections = SectionLibrary::default();
    let e = support_loads(&ask(PYRAMID, &sections, Some(&only)), &default_budget()).unwrap_err();
    assert!(
        e.contains("no load case solved") && e.contains("nowhere"),
        "{e}"
    );
    // A case by a name no one has.
    let ask = Ask {
        case: Some("storm"),
        ..ask(PYRAMID, &sections, Some(&table))
    };
    let e = support_loads(&ask, &default_budget()).unwrap_err();
    assert!(e.contains("no load case \"storm\""), "{e}");
}

/// Two bars in line between two supports, one with bolts that slip 3 mm
/// (the joint options' own test structure: k = 210 MN/m each, P = 3kδ =
/// 1890 kN at the middle). With the slip the feet take 630 and 1260 kN,
/// without it 945 kN each; the envelope of the structure's results would
/// give 945 and 1260 kN, more than the load, and no equilibrium. (Two
/// sections: bars in line of the same one run through, without a joint.)
const SLIP: &str = r#"id = "J"
name = "joint options"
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
[[section]]
id = "t"
material = "steel"
area = "1000 mm2"
iy = "200 cm4"
iz = "200 cm4"
[[node]]
id = "a"
point = [0, 0, 0]
support = "pinned"
[[node]]
id = "b"
point = [1, 0, 0]
support = ["y", "z"]
[[node]]
id = "c"
point = [2, 0, 0]
support = "pinned"
[[member]]
id = "ab"
nodes = ["a", "b"]
section = "s"
kind = "truss"
design = { bolts = { count = 2, diameter = "16 mm", hole = "17.5 mm" } }
[[member]]
id = "bc"
nodes = ["b", "c"]
section = "t"
kind = "truss"
"#;

#[test]
fn both_solves_of_the_joint_options_each_in_equilibrium() {
    const P: f64 = 1890e3;
    let table = LoadTable {
        rows: vec![row("pull", "b", [P, 0.0, 0.0])],
    };
    let l = solve(
        SLIP,
        Some(&table),
        JointOptions {
            end_releases: false,
            bolt_slip: true,
        },
    );
    let solves: Vec<&str> = l.cases.iter().map(|c| c.solve.as_str()).collect();
    assert_eq!(
        solves,
        ["with the joint options", "without the joint options"]
    );
    let x = |c: &CaseLoads, id: &str| {
        let k = l.feet.iter().position(|f| f.id == id).unwrap();
        c.feet[k].force[0]
    };
    for (c, [a, b]) in l.cases.iter().zip([[630e3, 1260e3], [945e3, 945e3]]) {
        assert!((x(c, "a") - a).abs() < 1e-3 * P, "{c:?}");
        assert!((x(c, "c") - b).abs() < 1e-3 * P, "{c:?}");
        assert!((c.sum()[0] - P).abs() < 1e-3 * P, "{:?}", c.sum());
    }
    // One solve without the options, and no name to it.
    let one = solve(SLIP, Some(&table), JointOptions::default());
    assert_eq!(one.cases.len(), 1);
    assert_eq!(one.cases[0].title(), "pull");
}

/// An invented solid pole, 300 mm all along, 10 m high, 600 kg/m³; at its
/// top, 1 m to the right of its axis, 2 kN to the right, 1 kN ahead and 3
/// kN down; its feet at z = −1 m.
fn pole(more: &str) -> String {
    format!(
        r#"format = "ohl-structure"
version = 23
id = "p"
name = "p"
kind = "pole"
foot = "-1 m"
[[point]]
label = "A1"
point = ["1 m", "0 m", "9 m"]
[pole]
material = "wood"
wall = "solid"
fibre_stress = "40 MPa"
density = "600 kg/m3"
{more}
[[pole.outline]]
z = "-1 m"
diameter = "300 mm"
[[pole.outline]]
z = "9 m"
diameter = "300 mm"
[[load_case]]
name = "top"
[[load_case.structure.point]]
value = "2000 N"
direction = "x"
points = ["A1"]
[[load_case.structure.point]]
value = "1000 N"
direction = "y"
points = ["A1"]
[[load_case.structure.point]]
value = "3000 N"
direction = "-z"
points = ["A1"]
"#
    )
}

#[test]
fn a_pole_s_foot_by_hand() {
    let l = solve(&pole(""), None, JointOptions::default());
    assert_eq!(l.feet.len(), 1);
    assert_eq!(l.feet[0].position, [0.0, 0.0, -1.0]);
    assert_eq!(l.feet[0].diameter, Some(0.3));
    assert_eq!(l.feet[0].bending_stiffness, None);
    let c = &l.cases[0];
    let f = c.feet[0];
    let weight = std::f64::consts::FRAC_PI_4 * 0.09 * 10.0 * 600.0 * 9.80665;
    near(f.force, [2e3, 1e3, -3e3 - weight], 1e-6 * weight);
    // Mx = −10 · 1; My = 10 · 2 + 1 · 3; Mz = 1 · 1 kN m.
    near(f.moment, [-10e3, 23e3, 1e3], 1e-6);
    // No elasticity: first order, said.
    let said = |l: &SupportLoads, w: &str| {
        l.notes
            .iter()
            .chain(&l.cases[0].notes)
            .any(|n| n.starts_with("NOT ON THE SAFE SIDE") && n.contains(w))
    };
    assert!(said(&l, "P-Delta"), "{:?} {:?}", l.notes, c.notes);
    // With one: the bending larger by the lean, and the torsion.
    let e = solve(
        &pole("elasticity = \"9 GPa\""),
        None,
        JointOptions::default(),
    );
    // Its stiffness, known now: E π D⁴/64.
    let ei = 9e9 * std::f64::consts::PI * 0.3f64.powi(4) / 64.0;
    assert!((e.feet[0].bending_stiffness.unwrap() / ei - 1.0).abs() < 1e-12);
    let m = e.cases[0].feet[0].moment;
    // Each way its own (2026-12-24). Across y a load of 1 kN at the top:
    // tan(kL)/kL, k² = P/EI, with the 3 kN alone and with the shaft's
    // weight up there too; the arm's moment (1/cos kL) adds more.
    let alone = |p: f64| {
        let kl = 10.0 * (p / ei).sqrt();
        kl.tan() / kl
    };
    let (x, y) = (m[0] / -10e3, m[1] / 23e3);
    assert!(alone(3e3) < x && x < alone(3e3 + weight), "{x}");
    assert!(x < y && y < x + 0.01, "{x} {y}");
    // The torsion (2026-12-24): what the pulls move the top by goes along
    // them and twists nothing; the 3 kN on the arm move it e (1/cos kL − 1),
    // e = 3 kN m/P, to the right, 43 to 46 mm, and 1 kN ahead there twists
    // the foot by that much more than its 1 kN m.
    let more = |p: f64| 1e3 * 3e3 / p * (1.0 / (10.0 * (p / ei).sqrt()).cos() - 1.0);
    let twist = m[2] - 1e3;
    assert!((more(3e3) - 43.4).abs() < 0.1, "{}", more(3e3));
    assert!(more(3e3) < twist && twist < more(3e3 + weight), "{twist}");
    assert!(
        c.notes
            .iter()
            .all(|n| !n.contains("the twist at the ground line"))
    );
    let words = "the twist at the ground line 1.04 kN m with the pole bent under its loads, \
                 1.00 kN m straight";
    assert!(
        e.cases[0].notes.iter().any(|n| n == words),
        "{:?}",
        e.cases[0].notes
    );
    assert!(!said(&e, "no elasticity"));
    // Feet that do not move: said.
    assert!(said(&e, "feet that do not move"));
}

#[test]
fn a_pole_on_an_extension_is_refused_and_the_example_solves() {
    let sections = SectionLibrary::default();
    let text = pole("").replace(
        "[pole]\n",
        "[[extension]]\nname = \"+3\"\ndz = \"3 m\"\n[pole]\n",
    );
    let ask3 = Ask {
        extension: Some("+3"),
        ..ask(&text, &sections, None)
    };
    let e = support_loads(&ask3, &default_budget()).unwrap_err();
    assert!(e.contains("on an extension"), "{e}");
    // The tutorial's pole, as an example writes it.
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../examples/tutorial-structures");
    let text = std::fs::read_to_string(dir.join("tutorial-pole.ohls")).unwrap();
    let lib = SectionLibrary::load(&dir.join("Sections")).unwrap();
    let ask = Ask {
        dir: Some(&dir),
        ..ask(&text, &lib, None)
    };
    let l = support_loads(&ask, &default_budget()).unwrap();
    assert!(l.failed.is_empty(), "{:?}", l.failed);
    let wind = l
        .cases
        .iter()
        .find(|c| c.case == "Wind, from the left")
        .unwrap();
    let f = wind.feet[0];
    // Blown to the right: pushed right, turned about +y; 3 × 1.71 kN and
    // the wind on the shaft.
    assert!(f.force[0] > 3.0 * 1710.0 && f.moment[1] > 0.0, "{f:?}");
    assert!(f.compression() > 3.0 * 1200.0, "{f:?}");
}

/// What of the forces is from the structure's own weight, by hand. A leg of
/// the pyramid is √24 m long and weighs W = 7850 · 10⁻³ · √24 · g; half of
/// it hangs at the top, and its leg pushes the foot out by half of that
/// half: W / 4 in x and in y, W down.
#[test]
fn the_part_of_the_structure_s_own_weight_by_hand() {
    let heavy = |text: &str| {
        text.replace("self_weight = false", "self_weight = true")
            .replace(
                "yield = \"200 MPa\"\n",
                "yield = \"200 MPa\"\ndensity = \"7850 kg/m3\"\n",
            )
    };
    let table = LoadTable {
        rows: vec![row("wind", "top", [40e3, 0.0, 20e3])],
    };
    let l = solve(&heavy(PYRAMID), Some(&table), JointOptions::default());
    assert_eq!(l.cases.len(), 1);
    let w = 7850.0 * 1e-3 * 24f64.sqrt() * 9.80665;
    let c = &l.cases[0];
    let k = l.feet.iter().position(|f| f.id == "br").unwrap();
    near(c.of_weight[k].force, [w / 4.0, -w / 4.0, -w], 1e-6 * w);
    // The rest is the wind's, as without the weight (above): 25 kN down, half of
    // it in x and in y, the way the leg pushes.
    let rest = c.factored(1.0, 0.0).unwrap()[k];
    near(rest.force, [12.5e3, -12.5e3, -25e3], 1.0);
    // The structure solved without its weight: not known, said.
    let light = solve(PYRAMID, Some(&table), JointOptions::default());
    assert!(light.cases[0].of_weight.is_empty());
    assert!(
        light
            .notes
            .iter()
            .any(|n| n.contains("own weight is not known"))
    );
    assert!(
        !l.notes
            .iter()
            .any(|n| n.contains("own weight is not known"))
    );
    // Each solve of the joint options with its own.
    let table = LoadTable {
        rows: vec![row("pull", "b", [1890e3, 0.0, 0.0])],
    };
    let options = JointOptions {
        end_releases: false,
        bolt_slip: true,
    };
    let both = solve(&heavy(SLIP), Some(&table), options);
    assert_eq!(both.cases.len(), 2);
    for c in &both.cases {
        let down: f64 = c.of_weight.iter().map(|f| -f.force[2]).sum();
        let of = 7850.0 * 1e-3 * 2.0 * 9.80665;
        assert!((down - of).abs() < 1e-6 * of, "{down} {of}");
    }
}

/// Two cases with another factor on the pole's own weight: each its own.
#[test]
fn the_part_of_a_pole_s_own_weight_has_the_case_s_factor() {
    let more = "[[load_case]]\nname = \"light\"\nself_weight = 0.9\n\
                [[load_case.structure.point]]\nvalue = \"2000 N\"\ndirection = \"x\"\n\
                points = [\"A1\"]\n";
    let l = solve(&(pole("") + more), None, JointOptions::default());
    let weight = std::f64::consts::FRAC_PI_4 * 0.09 * 10.0 * 600.0 * 9.80665;
    assert_eq!(l.cases.len(), 2);
    for (c, factor) in l.cases.iter().zip([1.0, 0.9]) {
        near(
            c.of_weight[0].force,
            [0.0, 0.0, -factor * weight],
            1e-6 * weight,
        );
        near(c.of_weight[0].moment, [0.0; 3], 1e-9);
    }
}

/// What a case of the line says of a jumper whose own pull its loads lack is
/// said with the loads on the feet in that case (2026-12-29).
#[test]
fn a_jumpers_missing_pull_is_said_with_the_loads_on_the_feet() {
    const SAID: &str = "NOT ON THE SAFE SIDE for the loads at the ends of the jumpers below: J";
    let mut recipe = ohl_structure_loads::LoadCaseRecipe::new("wind");
    recipe.description = format!("invented\n{SAID}\nmore");
    let table = LoadTable {
        rows: vec![
            row("wind", "top", [0.0, 0.0, 4e3]),
            row("calm", "top", [0.0, 0.0, 4e3]),
        ],
    };
    let sections = SectionLibrary::default();
    let behind = Behind {
        recipes: &[recipe],
        line: None,
    };
    let ask = Ask {
        behind: Some(behind),
        ..ask(PYRAMID, &sections, Some(&table))
    };
    let l = support_loads(&ask, &default_budget()).unwrap();
    assert_eq!(l.cases.len(), 2);
    for c in &l.cases {
        let n = c.notes.iter().filter(|n| *n == SAID).count();
        assert_eq!(
            n,
            usize::from(c.case == "wind"),
            "{}: {:?}",
            c.case,
            c.notes
        );
    }
}
