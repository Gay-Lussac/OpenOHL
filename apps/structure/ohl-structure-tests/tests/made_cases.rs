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
use ohl_structure_link::made_cases::{
    self, MADE_CASES_FILE_VERSION, MadeBy, MadeCases, MadeEntries, MadeStage, Stand, StringsHung,
};
use ohl_structure_link::placed_loads::{LoadsFrom, PlacedLoads};
use ohl_structure_link::{
    RunInput, SectionAreas, SectionLibrary, StructureRun, analyse_structure, cases_to_run,
    placed_values_with, structure_case_loads, structure_cases,
};
use ohl_structure_loads::{
    LinePoint, LineQuantity, LineValue, LoadCaseRecipe, LoadRow, MODEL_CASE, NOT_HUNG, Override,
    PlacedValues, SpanSide, Unstrung, bare_notes, evaluate, evaluate_with_areas,
};
use ohl_structures::{LibraryItem, StructureLibrary, StructureType};

fn ex() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../examples/synthetic-line")
}

/// T2's values in "calm" and "storm", and its type.
fn placed() -> (PlacedValues, StructureType) {
    placed_with("")
}

/// [`placed`] in further line cases (TOML) too; with some, 0.8 m² for the wind
/// on each of T2's strings.
fn placed_with(more: &str) -> (PlacedValues, StructureType) {
    placed_of(more, None)
}

/// [`placed_with`] with `t2` in place of T2's type of the examples.
fn placed_of(more: &str, t2: Option<&StructureType>) -> (PlacedValues, StructureType) {
    let all = StructureLibrary::load_dir(&ex().join("Structures")).unwrap();
    let mut types = StructureLibrary::default();
    for t in all.iter() {
        let own = t2.filter(|x| x.id == t.id).unwrap_or(t);
        types.insert(all.path(&t.id).unwrap(), own.clone()).unwrap();
    }
    let mut line = Line::load(&ex().join("synthetic-line-typed.ohl.json"))
        .unwrap()
        .resolve(&types, &ohl_structures::InsulatorLibrary::default())
        .unwrap();
    line.creep_stretch.creep_case = Some("everyday".into());
    let t2 = line.structures.iter_mut().find(|s| s.id == "T2").unwrap();
    for x in t2.strings.iter_mut().filter(|_| !more.is_empty()) {
        x.wind_area = 0.8;
    }
    let library = ohl_cables::Library::load(&ex().join("../../libraries/cables")).unwrap();
    let weather = ohl_weather::WeatherCases::load(&ex().join("weather-cases.ohlwc"))
        .unwrap()
        .cases;
    let lc = LoadCases::parse(&format!(
        "format = \"ohl-load-cases\"\nversion = 4\n\
         [[case]]\nname = \"calm\"\nweather = \"everyday\"\n\
         [[case]]\nname = \"storm\"\nweather = \"high wind\"\n{more}"
    ))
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
        ..LinePoint::default()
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

/// The circuit of set 11 not strung yet: its string is on the structure with
/// its own weight and wind, once, nothing of its wire. All points together
/// have what the line itself has with that conductor removed; with a broken
/// wire, where every set is in the case, what it has with both.
#[test]
fn a_circuit_not_strung_yet_leaves_its_strings_once() {
    let removed = "[[case]]\nname = \"S2 not strung\"\nweather = \"high wind\"\n\
                   [[case.removed]]\nsection = \"S2\"\n";
    let (mut v, t) = placed_with(removed);
    let s = sent(&v, &t);
    let pulls = |but: Option<u32>| -> Vec<plugin::WirePull> {
        (0..s.ends.len() as u32)
            .filter(|end| Some(*end) != but)
            .map(|end| plugin::WirePull {
                end,
                share: 1.0,
                direction: None,
            })
            .collect()
    };
    let mut stage = plugin::LoadCase {
        stage: Some("S1 strung".into()),
        pulls: pulls(None),
        ..case(&s, "stage", "storm")
    };
    stage.states.retain(|x| x.set == 1);
    let last = s.ends.iter().rposition(|e| e.set == 11).unwrap() as u32;
    let broken = plugin::LoadCase {
        pulls: pulls(Some(last)),
        ..case(&s, "broken", "storm")
    };
    let recipes = [&stage, &broken].map(|c| made_cases::recipe("Example rules", &s, c));
    let table = evaluate(&recipes, &t, &v.values);
    // The line's own sum over T2's points × 1.5: across, along, down.
    let line = |case: &str| {
        [
            LineQuantity::Transverse,
            LineQuantity::Longitudinal,
            LineQuantity::Vertical,
        ]
        .map(|q| {
            let here = v.values.values.iter();
            let of = here.filter(|x| x.case == case && x.quantity == q && x.set.is_none());
            1.5 * of.map(|x| x.value).sum::<f64>()
        })
    };
    let at_points = |case: &str| -> Vec<LoadRow> {
        (table.case(case))
            .filter(|r| ["A1", "A11"].contains(&r.label.as_str()))
            .cloned()
            .collect()
    };
    let sum = |case: &str| {
        let rows = at_points(case);
        assert_eq!(rows.len(), 2, "{rows:?}");
        assert!(rows.iter().all(|r| r.missing.is_none()), "{rows:?}");
        [0, 1, 2].map(|k| rows.iter().map(|r| r.force[k]).sum::<f64>())
    };
    let near = |a: [f64; 3], b: [f64; 3]| a.iter().zip(b).all(|(a, b)| (a - b).abs() < 0.01);
    let (now, whole) = (sum("stage"), line("S2 not strung"));
    assert!(near(now, whole), "{now:?} {whole:?}");
    // The string S11 weighs 900 N.
    let own = (at_points("stage").into_iter())
        .find(|r| r.label == "A11")
        .unwrap();
    assert!((own.force[2] - 1.5 * 900.0).abs() < 1e-6, "{own:?}");
    // The high wind, 600 Pa, on its 0.8 m².
    assert!(
        (own.force[0].abs() - 1.5 * 600.0 * 0.8).abs() < 1e-6,
        "{own:?}"
    );
    // (Not made by a stage's entry: nobody said that its string hangs.)
    let said = bare_notes(&table, "stage");
    assert!(
        said.len() == 1 && said[0].contains("hung already"),
        "{said:?}"
    );
    // The broken wire: everything down and across of both, once.
    let (now, whole) = (sum("broken"), line("storm"));
    assert!((now[2] - whole[2]).abs() < 0.01, "{now:?} {whole:?}");
    assert!(
        at_points("broken")
            .iter()
            .all(|r| !r.note.contains("alone"))
    );
    assert_eq!(v.version, ohl_structure_loads::LINE_VALUES_FILE_VERSION);
    assert_eq!(PlacedValues::parse(&v.to_json()).unwrap(), v);

    // From an older file: left out, and said.
    v.values.strings_alone.clear();
    let table = evaluate(&recipes, &t, &v.values);
    let said = bare_notes(&table, "stage");
    assert!(said.len() == 1 && said[0].contains(" at A11 "), "{said:?}");
    assert!(bare_notes(&table, "broken").is_empty());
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
    let now = format!("version = {MADE_CASES_FILE_VERSION}");
    let newer = text.replacen(&now, "version = 99", 1);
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

/// The entries with one stage, set 1 strung.
fn one_stage(strings: StringsHung) -> MadeEntries {
    MadeEntries {
        kind: "suspension".into(),
        stages: vec![MadeStage {
            name: "S1".into(),
            sets: vec![1],
            strings,
        }],
        ..MadeEntries::default()
    }
}

/// A plugin's answer of two cases for the stage S1, the second the first's
/// twin, and one with every wire.
fn staged(s: &plugin::PlacedStructure) -> plugin::Made {
    let stage = |name: &str, twin: Option<&str>| {
        let mut c = plugin::LoadCase {
            stage: Some("S1".into()),
            twin_of: twin.map(str::to_owned),
            ..case(s, name, "storm")
        };
        c.states.retain(|x| x.set == 1);
        c
    };
    plugin::Made {
        cases: vec![
            stage("7.1, S1", None),
            stage("7.1, S1, twin", Some("7.1, S1")),
            case(s, "7.1", "storm"),
        ],
        notes: Vec::new(),
        replaces: Vec::new(),
    }
}

/// Whether the strings of the wires not strung yet hang in a stage: not known,
/// every case of it both ways, each with its twin, the way in the names; said,
/// that way alone. The case with every wire is made once. In a file as here;
/// one of before it was asked counts as not known and is to be made again.
#[test]
fn a_stage_is_made_with_the_strings_and_without() {
    let (v, t) = placed();
    let s = sent(&v, &t);
    let make = |strings| made_cases::made(by(), one_stage(strings), &s, &staged(&s));
    let names = |m: &MadeCases| -> Vec<(String, Option<String>)> {
        (m.cases.iter())
            .map(|c| (c.recipe.name.clone(), c.twin_of.clone()))
            .collect()
    };
    let two = |way: &str| {
        let first = format!("7.1, S1, strings {way}");
        [
            (first.clone(), None),
            (format!("7.1, S1, twin, strings {way}"), Some(first)),
        ]
    };
    let whole = [("7.1".to_owned(), None)];
    let both = make(StringsHung::default());
    assert_eq!(
        names(&both),
        [&two("hung")[..], &two("not hung")[..], &whole[..]].concat()
    );
    for (strings, way) in [
        (StringsHung::Hung, "hung"),
        (StringsHung::NotHung, "not hung"),
    ] {
        let one = make(strings);
        assert_eq!(names(&one), [&two(way)[..], &whole[..]].concat());
    }
    let recipes: Vec<_> = both.cases.iter().map(|c| c.recipe.clone()).collect();
    let table = evaluate(&recipes, &t, &v.values);
    let at = |case: &str| {
        let r = table.case(case).find(|r| r.label == "A11");
        r.unwrap().clone()
    };
    assert!((at("7.1, S1, strings hung").force[2] - 1.5 * 900.0).abs() < 1e-6);
    let off = at("7.1, S1, strings not hung");
    assert!(
        off.force == [0.0; 3] && off.note.starts_with(NOT_HUNG),
        "{off:?}"
    );
    for r in &recipes {
        assert!(bare_notes(&table, &r.name).is_empty(), "{}", r.name);
    }
    // One wire not strung: all or none is everything. Two: some of their
    // strings hung is not covered, said once; not where the user said which.
    assert!(both.notes.is_empty(), "{:?}", both.notes);
    let mut none_strung = staged(&s);
    for c in none_strung.cases.iter_mut().filter(|c| c.stage.is_some()) {
        c.states.clear();
    }
    for (strings, said) in [(StringsHung::NotKnown, 1), (StringsHung::NotHung, 0)] {
        let mut entries = one_stage(strings);
        entries.stages[0].sets.clear();
        let m = made_cases::made(by(), entries, &s, &none_strung);
        assert_eq!(m.notes.len(), said, "{:?}", m.notes);
        assert!((m.notes.iter()).all(|n| n.contains("SAFE SIDE: building stages S1: ")));
    }
    // Without the factor too, as the foundations take them.
    let bare = both.cases[2].without_factor();
    let not_strung = Unstrung {
        sets: vec![11],
        hung: false,
    };
    assert_eq!(bare.unstrung, Some(not_strung));

    let text = both.to_toml().unwrap();
    assert!(text.contains("version = 3") && text.contains("strings = \"not_known\""));
    assert_eq!(MadeCases::parse(&text).unwrap(), both);
    assert_eq!(both.stand(&s, Ok(&by())), Stand::Current);
    // As written before: without the word, and one case where two are now.
    let old = text
        .replacen("version = 3", "version = 2", 1)
        .replace("strings = \"not_known\"\n", "");
    let old = MadeCases::parse(&old).unwrap();
    assert_eq!(old.entries.stages[0].strings, StringsHung::NotKnown);
    assert_eq!(old.stand(&s, Ok(&by())), Stand::Before);
    assert!(old.stand(&s, Ok(&by())).why().unwrap().contains("strings"));
}

/// What was typed over a case made one way before, or turned off by hand,
/// stays on both ways: a wire's point typed over in both, the strings at A11
/// turned off (0 typed) in both, another load typed there where they hang.
#[test]
fn what_was_typed_over_a_stage_stays() {
    let (v, t) = placed();
    let s = sent(&v, &t);
    let m = made_cases::made(by(), one_stage(StringsHung::NotKnown), &s, &staged(&s));
    let typed = |label: &str, force| Override {
        case: "7.1, S1".into(),
        load: Some(1001),
        at: ohl_structure_loads::At::Point,
        label: label.into(),
        force,
    };
    let sections = SectionLibrary::default();
    let dir = ex().join("Structures");
    let text = std::fs::read_to_string(dir.join("type-02.ohls")).unwrap();
    let loads = |typed: &[Override]| {
        PlacedLoads::of(&LoadsFrom {
            structure: &t,
            text: &text,
            dir: Some(&dir),
            sections: &sections,
            line: &v.values,
            info: Some(&v),
            made: Some(&m),
            made_is_current: true,
            typed,
        })
    };
    let of = |l: &PlacedLoads, way: &str, label: &str| {
        let name = format!("7.1, S1, strings {way}");
        let r = (l.table.case(&name)).find(|r| r.label == label && r.load == Some(1001));
        r.unwrap().force
    };
    for (at_a11, hung) in [([0.0; 3], [0.0; 3]), ([0.0, 0.0, 77.0], [0.0, 0.0, 77.0])] {
        let given = [typed("A1", [1.0, 2.0, 3.0]), typed("A11", at_a11)];
        let l = loads(&given);
        assert!(l.stray.is_empty(), "{:?}", l.stray);
        assert_eq!(of(&l, "hung", "A1"), [1.0, 2.0, 3.0]);
        assert_eq!(of(&l, "not hung", "A1"), [1.0, 2.0, 3.0]);
        assert_eq!(of(&l, "hung", "A11"), hung);
        assert_eq!(of(&l, "not hung", "A11"), [0.0; 3]);
        // Kept so, and the same again.
        assert_eq!(l.typed.len(), 3, "{:?}", l.typed);
        assert_eq!(loads(&l.typed).typed, l.typed);
    }
}

/// `recipes` run on `t` (its file `text`).
fn run(
    v: &PlacedValues,
    t: &StructureType,
    text: &str,
    recipes: &[LoadCaseRecipe],
) -> StructureRun {
    let (dir, sections) = (ex().join("Structures"), SectionLibrary::default());
    let areas = SectionAreas::new(t, text, Some(&dir), &sections);
    let table = evaluate_with_areas(recipes, t, &v.values, &areas);
    let cases = cases_to_run(&table, recipes, None);
    let input = RunInput {
        structure: t,
        text,
        dir: Some(&dir),
        sections: &sections,
        table: &table,
        recipes,
        cases: &cases,
        extension: None,
        bolts: None,
        feet: None,
        legs: None,
    };
    analyse_structure(&input, &ohl_structures_fe::default_budget()).unwrap()
}

/// The largest usage of each load case of `run`, the model's own loads left
/// out.
fn usages(run: &StructureRun) -> Vec<(String, f64)> {
    (run.cases.iter())
        .filter(|c| c.name != MODEL_CASE)
        .map(|c| {
            let members = &c.fe.as_ref().unwrap().as_ref().unwrap().members;
            let most = members.iter().filter_map(|m| m.usage).fold(0.0, f64::max);
            (c.name.clone(), most)
        })
        .collect()
}

/// T2 with strings of 5 kN, the circuit of set 1 strung, the high wind towards
/// it, every load times 1.5: 30.9 % with the other circuit's strings, 31.3 %
/// without them. Not known, the result is the worse one: 31.3 %.
#[test]
fn not_known_gives_the_worse_of_both() {
    let file = ex().join("Structures/type-02.ohls");
    let text = std::fs::read_to_string(&file).unwrap();
    assert_eq!(text.matches("weight = \"900.0 N\"").count(), 2);
    let text = text.replace("weight = \"900.0 N\"", "weight = \"5000 N\"");
    let t = StructureType::parse(&file, &text).unwrap();
    let left = "[[case]]\nname = \"left\"\nweather = \"high wind\"\nwind_from = \"left\"\n\
                vertical = 1.5\ntransverse = 1.5\nlongitudinal = 1.5\n";
    let (v, _) = placed_of(left, Some(&t));
    let s = sent(&v, &t);
    // As the line's own case has the wind on the body.
    let own = v.library_cases.iter().find(|c| c.name == "left").unwrap();
    let own = own.structure.clone().unwrap();
    let made = |strings| {
        let mut answer = staged(&s);
        answer.cases.truncate(1);
        for x in &mut answer.cases[0].states {
            x.line_case = "left".into();
        }
        answer.cases[0].pulls = (0..s.ends.len() as u32)
            .filter(|k| s.ends[*k as usize].set == 1)
            .map(|end| plugin::WirePull {
                end,
                share: 1.0,
                direction: None,
            })
            .collect();
        let m = made_cases::made(by(), one_stage(strings), &s, &answer);
        let mut recipes = m.recipes(&[]);
        for r in &mut recipes {
            r.structure = Some(own.clone());
        }
        usages(&run(&v, &t, &text, &recipes))
    };
    let near = |a: f64, b: f64| (a - b).abs() < 0.0005;
    let (with, without) = (made(StringsHung::Hung), made(StringsHung::NotHung));
    assert!(with.len() == 1 && near(with[0].1, 0.309), "{with:?}");
    assert!(
        without.len() == 1 && near(without[0].1, 0.313),
        "{without:?}"
    );
    let both = made(StringsHung::NotKnown);
    assert_eq!(both, [with, without].concat());
    let worst = both.iter().map(|c| c.1).fold(0.0, f64::max);
    assert!(near(worst, 0.313), "{both:?}");
}

/// The example plugin's own load cases with a building stage, from the line to
/// the members: asked for, kept in the file, read back and run. Each case of
/// the stage has the strings of the circuit not strung in one of its two ways
/// and nothing of its wire; the run names both, and none says NOT ON THE SAFE
/// SIDE of them.
#[test]
fn a_plugins_building_stage_from_the_line_to_the_members() {
    const NAME: &str = "structure-load-cases-example";
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../plugins/examples")
        .join(NAME);
    if !(ohl_plugins::Manifest::load(&dir).unwrap().entry_path()).is_file() {
        assert!(
            ohl_core::env::var_os("OHL_REQUIRE_PLUGIN_TESTS").is_none(),
            "plugin not built: {NAME}"
        );
        eprintln!("skipping: {NAME} not built");
        return;
    }
    let host = ohl_structure_link::plugin_check::host().unwrap();
    let (offers, problems) = made_cases::offers(host, &[(NAME.into(), dir)]);
    assert!(problems.is_empty(), "{problems:?}");
    // (With the wind on the strings.)
    let (v, t) = placed_with("[[case]]\nname = \"more\"\nweather = \"everyday\"\n");
    let s = sent(&v, &t);
    let first = made_cases::ask(host, &offers[0], &s, None);
    let mut entries = first.entries.clone();
    entries.stages = one_stage(StringsHung::NotKnown).stages;
    let one_by_one = first.made.unwrap().cases.len();
    let m = made_cases::make(host, &offers[0], &s, &entries).unwrap();
    // Three line cases, two winds, two ways.
    assert_eq!(m.cases.len(), one_by_one + 3 * 2 * 2);
    let m = MadeCases::parse(&m.to_toml().unwrap()).unwrap();
    let recipes = m.recipes(&[]);
    let table = evaluate(&recipes, &t, &v.values);
    let of_stage: Vec<_> = m.cases.iter().filter(|c| c.stage.is_some()).collect();
    assert_eq!(of_stage.len(), 12);
    for c in of_stage {
        let rows: Vec<_> = (table.case(&c.recipe.name))
            .filter(|r| r.label == "A11")
            .collect();
        assert_eq!(rows.len(), 1, "{rows:?}");
        let hung = c.unstrung.as_ref().unwrap().hung;
        let name = &c.recipe.name;
        assert!(name.ends_with(if hung {
            ", S1, strings hung"
        } else {
            ", S1, strings not hung"
        }));
        let down = if hung { 900.0 * c.factor } else { 0.0 };
        assert!((rows[0].force[2] - down).abs() < 1e-6, "{rows:?}");
        assert!(bare_notes(&table, name).is_empty());
    }
    let text = std::fs::read_to_string(ex().join("Structures/type-02.ohls")).unwrap();
    let mut done = run(&v, &t, &text, &recipes);
    m.say_in(&mut done);
    let found = usages(&done);
    assert_eq!(found.len(), m.cases.len());
    assert!(
        found.iter().all(|c| c.1 > 0.0 && c.1.is_finite()),
        "{found:?}"
    );
    let mut hung = found.iter().filter(|c| c.0.ends_with("strings hung"));
    let without = |n: &str| {
        let name = n.replace("strings hung", "strings not hung");
        found.iter().find(|c| c.0 == name).unwrap().1
    };
    assert!(
        hung.any(|c| (c.1 - without(&c.0)).abs() > 1e-6),
        "{found:?}"
    );
}
