// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The load cases a design-code plugin makes for a placed structure
//! (`ohl_structure_link::made_cases`, 2026-12-22): what it is sent of the
//! synthetic example line, its answer as load cases of the structure, whose
//! forces at the points are worked out by hand from the line's values, and
//! the file they are kept in. The "answers" here are invented.

use std::path::{Path, PathBuf};

use ohl_line::Line;
use ohl_loads::LoadCases;
use ohl_plugins::structure_load_cases as plugin;
use ohl_structure_link::made_cases::{self, MadeBy, MadeCases, MadeEntries, Stand};
use ohl_structure_link::{
    SectionLibrary, placed_values_with, structure_case_loads, structure_cases,
};
use ohl_structure_loads::{
    LinePoint, LineQuantity, LineValue, PlacedValues, SpanSide, bare_notes, evaluate,
};
use ohl_structures::{LibraryItem, StructureLibrary, StructureType};

fn ex() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../examples/synthetic-line")
}

/// T2's values in "calm" and "ice", and its type.
fn placed() -> (PlacedValues, StructureType) {
    let types = StructureLibrary::load_dir(&ex().join("Structures")).unwrap();
    let mut line = Line::load(&ex().join("synthetic-line-typed.ohl.json"))
        .unwrap()
        .resolve(&types, &ohl_structures::InsulatorLibrary::default())
        .unwrap();
    line.creep_stretch.creep_case = Some("everyday".into());
    let library = ohl_cables::Library::load(&ex().join("../../libraries/cables")).unwrap();
    let weather = ohl_weather::WeatherCases::load(&ex().join("weather-cases.ohlwc"))
        .unwrap()
        .cases;
    let lc = LoadCases::parse(
        "format = \"ohl-load-cases\"\nversion = 4\n\
         [[case]]\nname = \"calm\"\nweather = \"everyday\"\n\
         [[case]]\nname = \"storm\"\nweather = \"high wind\"\n",
    )
    .unwrap()
    .cases;
    let loads = structure_case_loads(
        &line,
        &library,
        structure_cases(&weather, &lc),
        &ohl_wirefe::default_fe_budget(),
    )
    .unwrap();
    let v = placed_values_with(&loads, &line, "T2", "synthetic");
    let t = types.get(&v.structure_type).unwrap().clone();
    (v, t)
}

fn sent(v: &PlacedValues, t: &StructureType) -> plugin::PlacedStructure {
    made_cases::sent(
        t,
        &ex().join("Structures"),
        &SectionLibrary::default(),
        v,
        None,
    )
    .unwrap()
}

/// A case: every set in `line_case`, factor 1.5.
fn case(s: &plugin::PlacedStructure, name: &str, line_case: &str) -> plugin::LoadCase {
    let mut sets: Vec<u32> = s.ends.iter().map(|e| e.set).collect();
    sets.sort_unstable();
    sets.dedup();
    plugin::LoadCase {
        name: name.into(),
        clause: "7.1".into(),
        groups: Vec::new(),
        sentence: "An invented case.".into(),
        stage: None,
        twin_of: None,
        states: sets
            .into_iter()
            .map(|set| plugin::SetState {
                set,
                line_case: line_case.into(),
            })
            .collect(),
        pulls: Vec::new(),
        winds: Vec::new(),
        points: Vec::new(),
        factor: 1.5,
        factor_from: "7.9".into(),
        notes: Vec::new(),
    }
}

fn by() -> MadeBy {
    MadeBy {
        plugin: "example".into(),
        version: "0.1.0".into(),
        hash: "00".into(),
        code: "Example rules".into(),
    }
}

/// What is sent: every wire end with its pulls in both cases, the points
/// with a wire only, a height at least the highest wire's.
#[test]
fn the_plugin_gets_the_structure_as_the_line_has_it() {
    let (v, t) = placed();
    let s = sent(&v, &t);
    assert_eq!((s.id.as_str(), s.ends.len()), ("T2", v.wire_ends.len()));
    assert_eq!(s.line_cases, ["calm", "storm"]);
    assert!(s.ends.iter().all(|e| e.pulls.len() == 2), "{:?}", s.ends);
    let highest = s.ends.iter().map(|e| e.at.2).fold(0.0, f64::max);
    assert!(s.height >= highest, "{} {highest}", s.height);
    for p in &s.points {
        assert!(!p.sets.is_empty());
        assert!(p.sets.iter().all(|x| s.ends.iter().any(|e| e.set == *x)));
    }
    // An older file: nothing to make cases from, said.
    let old = PlacedValues {
        wire_ends: Vec::new(),
        ..v
    };
    let e = made_cases::sent(&t, &ex(), &SectionLibrary::default(), &old, None).unwrap_err();
    assert_eq!(e, made_cases::NO_WIRE_ENDS);
}

/// Every wire whole: the line's own forces × 1.5 at every point. No wire
/// pulls: the forces less every pull, × 1.5. One wire at 40 %: 1.5 · 0.4 ·
/// its pull more at its point.
#[test]
fn the_forces_at_the_points_by_hand() {
    let (v, t) = placed();
    let s = sent(&v, &t);
    let whole = plugin::LoadCase {
        pulls: (0..s.ends.len() as u32)
            .map(|end| plugin::WirePull {
                end,
                share: 1.0,
                direction: None,
            })
            .collect(),
        ..case(&s, "whole", "storm")
    };
    let none = case(&s, "none", "storm");
    let (k, e) = s
        .ends
        .iter()
        .enumerate()
        .find(|(_, e)| e.points.len() == 1)
        .unwrap();
    let one = plugin::LoadCase {
        pulls: vec![plugin::WirePull {
            end: k as u32,
            share: 0.4,
            direction: None,
        }],
        ..case(&s, "one", "storm")
    };
    let recipes: Vec<_> = [&whole, &none, &one]
        .map(|c| made_cases::recipe("Example rules", &s, c))
        .into();
    for r in &recipes {
        r.check().unwrap();
    }
    assert!(recipes[0].pulls.is_empty(), "{:?}", recipes[0].pulls);
    let table = evaluate(&recipes, &t, &v.values);
    let missing: Vec<_> = table.missing().collect();
    assert!(missing.is_empty(), "{missing:?}");
    let at = |case: &str, label: &str| {
        table
            .rows
            .iter()
            .find(|r| r.case == case && r.label == label)
            .unwrap()
            .force
    };
    let mut seen = 0;
    for p in &s.points {
        let q = |q| v.values.get("storm", &p.label, &p.sets, q).unwrap();
        let line = [
            q(LineQuantity::Transverse),
            q(LineQuantity::Longitudinal),
            q(LineQuantity::Vertical),
        ];
        let pulls = [
            q(LineQuantity::PullBackTransverse) + q(LineQuantity::PullAheadTransverse),
            q(LineQuantity::PullBackLongitudinal) + q(LineQuantity::PullAheadLongitudinal),
        ];
        let (w, n) = (at("whole", &p.label), at("none", &p.label));
        for i in 0..3 {
            assert!((w[i] - 1.5 * line[i]).abs() < 1e-6, "{w:?} {line:?}");
            let left = line[i] - if i < 2 { pulls[i] } else { 0.0 };
            assert!((n[i] - 1.5 * left).abs() < 1e-6, "{n:?} {left}");
        }
        if *e.points == [p.label.clone()] {
            let o = at("one", &p.label);
            let pull = e.pulls.iter().find(|x| x.line_case == "storm").unwrap();
            let (x, y) = pull.force;
            assert!((o[0] - n[0] - 0.6 * x).abs() < 1e-6, "{o:?} {n:?} {x}");
            assert!((o[1] - n[1] - 0.6 * y).abs() < 1e-6, "{o:?} {n:?} {y}");
            seen += 1;
        }
    }
    assert_eq!(seen, 1);
}

/// A string without a wire at a point of its own: once in every case, times
/// its factor; the plugin is not sent the point (it holds no wire).
#[test]
fn what_hangs_without_a_wire_is_in_every_case_once() {
    let (mut v, _) = placed();
    let path = ex().join("Structures/type-02.ohls");
    let text = std::fs::read_to_string(&path).unwrap()
        + "\n[[point]]\nlabel = \"AX\"\nnode = \"A1\"\n[[wire]]\nlabel = \"WX\"\n\
           [[string]]\nlabel = \"SX\"\ntop = \"AX\"\nwire = \"WX\"\nlength = \"3 m\"\n\
           weight = \"5000 N\"\n";
    let t = StructureType::parse(&path, &text).unwrap();
    v.values.points.push(LinePoint {
        label: "AX".into(),
        sets: Vec::new(),
        phases: Vec::new(),
    });
    for (case, wind) in [("calm", 0.0), ("storm", 120.0)] {
        for (quantity, value) in [
            (LineQuantity::Transverse, wind),
            (LineQuantity::Longitudinal, 0.0),
            (LineQuantity::Vertical, 5000.0),
        ] {
            v.values.values.push(LineValue {
                case: case.into(),
                point: Some("AX".into()),
                set: None,
                quantity,
                value,
            });
        }
    }
    let s = sent(&v, &t);
    assert!(s.points.iter().all(|p| p.label != "AX"), "{:?}", s.points);
    let mut two = case(&s, "two weathers", "storm");
    two.states[0].line_case = "calm".into();
    let made = [case(&s, "one weather", "storm"), two];
    let recipes: Vec<_> = made
        .iter()
        .map(|c| made_cases::recipe("Example rules", &s, c))
        .collect();
    let table = evaluate(&recipes, &t, &v.values);
    for (name, notes) in [("one weather", 0), ("two weathers", 1)] {
        let rows: Vec<_> = table.case(name).filter(|r| r.label == "AX").collect();
        assert_eq!(rows.len(), 1, "{rows:?}");
        assert_eq!(rows[0].force, [180.0, 0.0, 7500.0]);
        assert_eq!(bare_notes(&table, name).len(), notes, "{}", rows[0].note);
    }
}

/// The winds from where they come, a point load on its axes, the factor on
/// each; without the factor every load is the plugin's own.
#[test]
fn the_factor_is_on_every_load_and_comes_off() {
    let (v, t) = placed();
    let s = sent(&v, &t);
    let c = plugin::LoadCase {
        winds: vec![plugin::BodyWind {
            towards: (0.6, 0.8),
            pressure: 800.0,
            includes_shape: true,
            lee: 0.9,
            above: Some((30.0, 900.0)),
        }],
        points: vec![plugin::PointLoad {
            point: s.points[0].label.clone(),
            force: (-100.0, 40.0, 0.0),
            what: "invented".into(),
        }],
        ..case(&s, "c", "calm")
    };
    let answer = plugin::Made {
        cases: vec![c],
        notes: vec!["NOT ON THE SAFE SIDE: invented".into()],
        replaces: vec!["calm".into()],
    };
    let m = made_cases::made(by(), MadeEntries::default(), &s, &answer);
    let own = m.cases[0].recipe.structure.clone().unwrap();
    assert_eq!(own.self_weight, Some(1.5));
    let w = &own.wind[0];
    // Blowing towards (0.6, 0.8): from the opposite, 180° + 53.13°.
    let from = 180.0 + 0.8f64.atan2(0.6).to_degrees();
    assert!((w.from.degrees() - from).abs() < 1e-6, "{:?}", w.from);
    assert_eq!((w.pressure, w.factor, w.lee), (Some(800.0), 1.5, 0.9));
    assert_eq!(w.above.unwrap().pressure, 900.0);
    let loads: Vec<(f64, &str)> = own
        .point
        .iter()
        .map(|p| (p.value, p.direction.as_str()))
        .collect();
    assert!(
        (loads[0].0 - 150.0).abs() < 1e-9 && loads[0].1 == "-x",
        "{loads:?}"
    );
    assert!(
        (loads[1].0 - 60.0).abs() < 1e-9 && loads[1].1 == "y",
        "{loads:?}"
    );
    let plain = m.cases[0].without_factor();
    assert!(
        plain
            .line
            .iter()
            .all(|l| l.vertical == 1.0 && l.longitudinal == 1.0)
    );
    let own = plain.structure.unwrap();
    assert_eq!((own.self_weight, own.wind[0].factor), (Some(1.0), 1.0));
    assert!((own.point[0].value - 100.0).abs() < 1e-9);

    // The file: read back the same; a newer one refused; the line changed
    // is seen.
    let text = m.to_toml().unwrap();
    assert_eq!(MadeCases::parse(&text).unwrap(), m, "{text}");
    let newer = text.replacen("version = 2", "version = 3", 1);
    assert!(MadeCases::parse(&newer).unwrap_err().contains("newer"));
    let here = m.made_by.clone();
    assert_eq!(m.stand(&s, Ok(&here)), Stand::Current);
    let mut other = s.clone();
    other.ends[0].pulls[0].force.0 += 1.0;
    assert_eq!(m.stand(&other, Ok(&here)), Stand::OtherState);
    // The same line, another build of the plugin (2026-12-24): not current;
    // no plugin here: nobody can tell, said so.
    let built = MadeBy {
        hash: "another".into(),
        ..here.clone()
    };
    let stand = m.stand(&s, Ok(&built));
    assert!(matches!(&stand, Stand::OtherBuild(w) if w.contains("another build of it")));
    let gone = MadeBy::found(&here.plugin, &[]).unwrap_err();
    let why = m.stand(&s, Err(&gone)).why().unwrap();
    assert!(
        why.contains("cannot be known") && why.contains("not in use here"),
        "{why}"
    );
    assert_eq!(m.recipes(&["c".into()])[0].name, "c (made)");
    assert!(m.case("c (made)").is_some());
    assert_eq!(v.wire_ends[0].side, SpanSide::Back);
}
