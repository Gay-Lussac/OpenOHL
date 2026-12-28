// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

use std::path::Path;

use ohl_structures::{LibraryItem, StructureType};

use super::*;

/// An invented structure: a suspension point S (set 1), a strain point E
/// pulling ahead (set 2), two members, one nodal load.
const STRUCTURE: &str = r#"
id = "test"
name = "test"
kind = "lattice"

[[point]]
label = "S"
point = ["5 m", "0 m", "20 m"]

[[point]]
label = "E"
point = ["-5 m", "0 m", "20 m"]

[[wire]]
label = "WS"
set = 1

[[wire]]
label = "WE"
set = 2

[[string]]
label = "s1"
top = "S"
wire = "WS"
length = "2 m"

[[string]]
label = "s2"
top = "E"
wire = "WE"
length = "2 m"
strain = true
side = "ahead"

[[node]]
id = "a"
point = ["0 m", "0 m", "0 m"]

[[node]]
id = "b"
point = ["0 m", "0 m", "20 m"]

[[member]]
id = "m1"
nodes = ["a", "b"]

[[member]]
id = "m2"
nodes = ["b", "a"]

[[load]]
node = "b"
force = ["1 kN", "2 kN", "-3 kN"]
"#;

const RECIPES: &str = r#"
format = "ohl-structure-load-cases"
version = 1
name = "test cases"

[[load_case]]
name = "unbalanced"
description = "40 % of the largest tension, ahead"
line_case = "everyday"
strength = 0.9
self_weight = 1.1

[[load_case.load]]
what = "vertical"
factor = 1.35
points = "all"

[[load_case.load]]
what = "tension_max"
one_sided = "40 %"
side = "ahead"
sets = [1, 2]

[[load_case.load]]
value = "2 kN"
direction = "x"
points = ["S"]
note = "a value of the case"

[[load_case.load]]
what = "wire_wind"
phases = ["L1"]

[[load_case]]
name = "wind on the body"

[[load_case.load]]
pressure = "0.5 kPa"
direction = "-x"
members = "all"
"#;

fn structure() -> StructureType {
    StructureType::parse(Path::new("test.ohls"), STRUCTURE).unwrap()
}

fn line() -> LineValues {
    let v = |point: Option<&str>, set: Option<u32>, quantity, value| LineValue {
        case: "everyday".into(),
        point: point.map(str::to_owned),
        set,
        quantity,
        value,
    };
    LineValues {
        points: vec![
            LinePoint {
                label: "S".into(),
                sets: vec![1],
                phases: vec!["L1".into()],
                ..LinePoint::default()
            },
            LinePoint {
                label: "E".into(),
                sets: vec![2],
                phases: vec!["L2".into()],
                ..LinePoint::default()
            },
        ],
        values: vec![
            v(Some("S"), None, LineQuantity::Vertical, 10_000.0),
            v(Some("E"), None, LineQuantity::Vertical, 8_000.0),
            v(None, Some(1), LineQuantity::TensionBack, 20_000.0),
            v(None, Some(1), LineQuantity::TensionAhead, -25_000.0),
            v(None, Some(2), LineQuantity::TensionMax, 30_000.0),
        ],
        structure_wind: vec![CaseWind {
            case: "everyday".into(),
            pressure: 400.0,
            factor: 1.5,
            towards: Direction::Left,
            origin: String::new(),
            from_deg: None,
        }],
        moments: Vec::new(),
        strings_alone: Vec::new(),
    }
}

fn row<'a>(t: &'a LoadTable, case: &str, load: usize, label: &str) -> &'a LoadRow {
    t.rows
        .iter()
        .find(|r| r.case == case && r.load == Some(load) && r.label == label)
        .unwrap_or_else(|| panic!("{case} {load} {label}: {t:#?}"))
}

#[test]
fn a_file_reads_with_units_and_refuses_typos() {
    let f = StructureLoadCases::parse(RECIPES).unwrap();
    let c = &f.cases[0];
    assert_eq!((c.strength, c.self_weight), (0.9, 1.1));
    assert_eq!(c.loads[1].one_sided, Some(0.4));
    assert_eq!(c.loads[2].value, Some(2000.0));
    assert_eq!(c.loads[2].direction, Some(Direction::Right));
    assert_eq!(f.cases[1].loads[0].pressure, Some(500.0));
    assert_eq!(f.cases[1].loads[0].members, Some(Pick::All));
    for (bad, says) in [
        (RECIPES.replace("factor = 1.35", "factr = 1.35"), "factr"),
        (
            RECIPES.replace("strength = 0.9", "strenght = 0.9"),
            "strenght",
        ),
        (
            RECIPES.replace("format = \"ohl-structure-load-cases\"", "format = \"x\""),
            "\"x\"",
        ),
        (RECIPES.replace("version = 1", "version = 9"), "newer"),
        (
            RECIPES.replace("direction = \"x\"", "direction = \"sideways\""),
            "sideways",
        ),
        (
            RECIPES.replace("direction = \"x\"\n", ""),
            "needs a direction",
        ),
        (
            RECIPES.replace("side = \"ahead\"\n", ""),
            "needs a direction or a side",
        ),
        (RECIPES.replace("\"40 %\"", "\"140 %\""), "one_sided"),
        (
            RECIPES.replace("points = \"all\"", "points = \"some\""),
            "\"some\"",
        ),
        (RECIPES.replace("points = \"all\"", ""), "say where"),
        (
            RECIPES.replace("members = \"all\"", "points = \"all\""),
            "needs members",
        ),
        (RECIPES.replace("wind on the body", "unbalanced"), "twice"),
        (
            RECIPES.replace("what = \"vertical\"", "what = \"vertcal\""),
            "vertcal",
        ),
    ] {
        let e = StructureLoadCases::parse(&bad).unwrap_err();
        assert!(e.contains(says), "{says}: {e}");
    }
}

#[test]
fn a_file_round_trips_through_toml_and_csv() {
    let f = StructureLoadCases::parse(RECIPES).unwrap();
    let text = f.to_toml();
    assert!(text.contains("value = \"2000 N\""), "{text}");
    assert!(text.contains("[[load_case.load]]"), "{text}");
    assert_eq!(StructureLoadCases::parse(&text).unwrap(), f);
    let mut cases = f.cases.clone();
    cases.push(LoadCaseRecipe::new("empty, with a comma"));
    cases[0].loads[2].note = "say \"hi\",\nover two lines".into();
    let csv = StructureLoadCases::cases_to_csv(&cases).unwrap();
    assert_eq!(StructureLoadCases::cases_from_csv(&csv).unwrap(), cases);
    // As tables in a structure file.
    let mut s = structure();
    s.load_cases = StructureLoadCases::to_tables(&f.cases);
    assert_eq!(StructureLoadCases::from_structure(&s).unwrap(), f.cases);
}

#[test]
fn embedded_tables_are_checked() {
    let mut s = structure();
    let mut t = StructureLoadCases::to_tables(&StructureLoadCases::parse(RECIPES).unwrap().cases);
    t[0].insert("typo_key".into(), 1.into());
    s.load_cases = t;
    let e = StructureLoadCases::from_structure(&s).unwrap_err();
    assert!(e.contains("typo_key"), "{e}");
    s.load_cases = vec![toml::toml! { name = "model" }];
    let e = StructureLoadCases::from_structure(&s).unwrap_err();
    assert!(e.contains("[[load]]"), "{e}");
}

#[test]
fn targets_have_their_sets_sides_and_phases() {
    let t = targets(&structure(), &line());
    assert_eq!(t.len(), 2);
    assert_eq!(
        (t[0].label.as_str(), t[0].sets.as_slice(), t[0].side),
        ("S", &[1][..], None)
    );
    assert_eq!(
        (t[1].label.as_str(), t[1].sets.as_slice(), t[1].side),
        ("E", &[2][..], Some(Side::Ahead))
    );
    assert_eq!(t[0].phases, ["L1"]);
    assert!(
        targets(&structure(), &LineValues::default())[0]
            .phases
            .is_empty()
    );
}

#[test]
fn recipes_give_the_hand_values() {
    let f = StructureLoadCases::parse(RECIPES).unwrap();
    let t = evaluate(&f.cases, &structure(), &line());
    // 1.35 × vertical, at both points, from the line.
    assert_eq!(row(&t, "unbalanced", 1, "S").force, [0.0, 0.0, 13_500.0]);
    assert_eq!(row(&t, "unbalanced", 1, "E").force, [0.0, 0.0, 10_800.0]);
    assert_eq!(row(&t, "unbalanced", 1, "S").source, Source::Line);
    // 40 % of the largest tension, ahead: S from its set's back and
    // ahead tensions (25 kN), E its own (30 kN).
    assert_eq!(row(&t, "unbalanced", 2, "S").force, [0.0, 10_000.0, 0.0]);
    assert_eq!(row(&t, "unbalanced", 2, "E").force, [0.0, 12_000.0, 0.0]);
    // A value of the case.
    let r = row(&t, "unbalanced", 3, "S");
    assert_eq!((r.force, r.source), ([2000.0, 0.0, 0.0], Source::Recipe));
    // Phase L1 (S) has no wind value.
    let r = row(&t, "unbalanced", 4, "S");
    assert_eq!(
        r.missing.as_deref(),
        Some("no line value: wire_wind in \"everyday\"")
    );
    assert_eq!(r.force, [0.0; 3]);
    // No areas: the surface load is marked.
    assert_eq!(
        row(&t, "wind on the body", 1, "m1").missing.as_deref(),
        Some("no area")
    );
    // With areas: 500 Pa × area, towards −x.
    let areas = |id: &str| (id == "m1").then_some(2.0);
    let t2 = evaluate_with_areas(&f.cases, &structure(), &line(), &areas);
    assert_eq!(
        row(&t2, "wind on the body", 1, "m1").force,
        [-1000.0, 0.0, 0.0]
    );
    assert_eq!(
        row(&t2, "wind on the body", 1, "m2").missing.as_deref(),
        Some("no area")
    );
    // [[load]] as case "model": z up becomes vertical down.
    let m = row(&t, MODEL_CASE, 1, "b");
    assert_eq!(
        (m.at, m.force, m.source),
        (At::Joint, [1000.0, 2000.0, 3000.0], Source::Typed)
    );
    // Totals per place.
    let tot = t.totals();
    assert_eq!(
        tot[&("unbalanced".into(), At::Point, "S".into())],
        [2000.0, 10_000.0, 13_500.0]
    );
}

#[test]
fn a_structure_alone_has_rows_without_line_values() {
    let f = StructureLoadCases::parse(RECIPES).unwrap();
    let t = evaluate(&f.cases, &structure(), &LineValues::default());
    assert!(
        row(&t, "unbalanced", 1, "S")
            .missing
            .as_deref()
            .unwrap()
            .starts_with("no line value")
    );
    // The phase is not known without the line.
    let r = t.case("unbalanced").find(|r| r.load == Some(4)).unwrap();
    assert_eq!(r.label, "");
    assert!(
        r.missing
            .as_deref()
            .unwrap()
            .contains("phases come from the line")
    );
    // A value of the case needs no line.
    assert!(row(&t, "unbalanced", 3, "S").missing.is_none());
    assert_eq!(t.cases(), ["unbalanced", "wind on the body", MODEL_CASE]);
}

#[test]
fn typed_values_are_kept_and_marked() {
    let f = StructureLoadCases::parse(RECIPES).unwrap();
    let mut t = evaluate(&f.cases, &structure(), &line());
    let typed = vec![
        Override {
            case: "unbalanced".into(),
            load: Some(1),
            at: At::Point,
            label: "S".into(),
            force: [0.0, 0.0, 15_000.0],
        },
        Override {
            case: "client".into(),
            load: None,
            at: At::Point,
            label: "E".into(),
            force: [1.0, 2.0, 3.0],
        },
    ];
    t.apply(&typed);
    let r = row(&t, "unbalanced", 1, "S");
    assert_eq!(r.force, [0.0, 0.0, 15_000.0]);
    assert_eq!(r.source, Source::Typed);
    assert_eq!(r.evaluated, Some([0.0, 0.0, 13_500.0]));
    assert_eq!(t.case("client").count(), 1);
    assert_eq!(t.overrides(), typed);
    // Evaluated again from the recipes, the typed values come back.
    let mut again = evaluate(&f.cases, &structure(), &line());
    again.apply(&t.overrides());
    assert_eq!(again, t);
}

/// Typed values that land on no row (2026-11-14): typed over a row whose
/// case was renamed since, or of a case that is gone, they are not run as a
/// case of their own (the real case would run without them); they are
/// given back, to be moved. Those of a case made to hold typed values land.
#[test]
fn typed_values_on_no_row_are_kept_apart() {
    let f = StructureLoadCases::parse(RECIPES).unwrap();
    let evaluated = evaluate(&f.cases, &structure(), &line());
    let typed = vec![
        Override {
            case: "unbalanced".into(),
            load: Some(1),
            at: At::Point,
            label: "S".into(),
            force: [0.0, 0.0, 15_000.0],
        },
        // Typed when the case was called "unbalanced (old)".
        Override {
            case: "unbalanced (old)".into(),
            load: Some(1),
            at: At::Point,
            label: "S".into(),
            force: [0.0, 0.0, 20_000.0],
        },
        Override {
            case: "client".into(),
            load: None,
            at: At::Point,
            label: "E".into(),
            force: [1.0, 2.0, 3.0],
        },
    ];
    let mut t = evaluated.clone();
    let stray = t.apply_landing(&typed, &[]);
    assert_eq!(stray, typed[1..]);
    assert_eq!(row(&t, "unbalanced", 1, "S").force, [0.0, 0.0, 15_000.0]);
    assert!(t.case("unbalanced (old)").next().is_none(), "not run");
    assert!(t.case("client").next().is_none(), "not run");
    // "client" made a case of typed values: its value lands.
    let mut t = evaluated.clone();
    let stray = t.apply_landing(&typed, &["client"]);
    assert_eq!(stray, typed[1..2]);
    assert_eq!(t.case("client").count(), 1);
}

#[test]
fn the_table_round_trips_through_csv_and_json() {
    let f = StructureLoadCases::parse(RECIPES).unwrap();
    let mut t = evaluate(&f.cases, &structure(), &line());
    t.apply(&[Override {
        case: "unbalanced".into(),
        load: Some(2),
        at: At::Point,
        label: "E".into(),
        force: [0.1, 1.0 / 3.0, -2.5e-7],
    }]);
    t.rows[0].note = "a, \"quoted\" note".into();
    let csv = t.to_csv();
    assert_eq!(LoadTable::from_csv(&csv).unwrap(), t);
    let json = serde_json::to_string(&t).unwrap();
    assert_eq!(serde_json::from_str::<LoadTable>(&json).unwrap(), t);
    let lv = line();
    let json = serde_json::to_string(&lv).unwrap();
    assert_eq!(serde_json::from_str::<LineValues>(&json).unwrap(), lv);
    // Columns missing, unknown, or a value not read.
    for (bad, says) in [
        ("case,load\n", "no column"),
        (
            &*csv.replacen("note", "note,notes", 1),
            "unknown column \"notes\"",
        ),
        (&*csv.replacen(",point,", ",pt,", 1), "row 2"),
    ] {
        let e = LoadTable::from_csv(bad).unwrap_err();
        assert!(e.contains(says), "{says}: {e}");
    }
}

#[test]
fn a_table_read_back_types_only_what_differs() {
    let f = StructureLoadCases::parse(RECIPES).unwrap();
    let evaluated = evaluate(&f.cases, &structure(), &line());
    // As evaluated: nothing typed.
    assert!(evaluated.overrides_over(&evaluated).is_empty());
    let typed = vec![
        Override {
            case: "unbalanced".into(),
            load: Some(1),
            at: At::Point,
            label: "S".into(),
            force: [0.0, 0.0, 15_000.0],
        },
        Override {
            case: "client".into(),
            load: None,
            at: At::Point,
            label: "E".into(),
            force: [1.0, 2.0, 3.0],
        },
        // Over the model case's row.
        Override {
            case: MODEL_CASE.into(),
            load: Some(1),
            at: At::Joint,
            label: "b".into(),
            force: [1.0, 0.0, 0.0],
        },
    ];
    let mut t = evaluated.clone();
    t.apply(&typed);
    // Written as CSV and read back: the same overrides, the same table.
    let back = LoadTable::from_csv(&t.to_csv()).unwrap();
    let mut over = back.overrides_over(&evaluated);
    over.sort_by(|a, b| a.case.cmp(&b.case));
    let mut want = typed.clone();
    want.sort_by(|a, b| a.case.cmp(&b.case));
    assert_eq!(over, want);
    let mut again = evaluated.clone();
    again.apply(&back.overrides_over(&evaluated));
    assert_eq!(again, t);
    // Kept as a table of typed rows.
    let kept = Override::table(&typed);
    assert!(kept.rows.iter().all(|r| r.source == Source::Typed));
    let read: Vec<Override> = LoadTable::from_csv(&kept.to_csv())
        .unwrap()
        .rows
        .iter()
        .map(Override::of)
        .collect();
    assert_eq!(read, typed);
}

/// A line-values file of version 1 (no sources) still reads, every case a
/// load case; version 2 marks the weather cases sent on their own and
/// reads back the same.
#[test]
fn line_values_files_mark_the_source_of_each_case() {
    let v1 = r#"{"format": "ohl-structure-line-values", "version": 1, "structure": "T2",
        "cases": ["everyday", "wind"]}"#;
    let old = PlacedValues::parse(v1).unwrap();
    assert!(old.sources.is_empty());
    assert_eq!(old.source("wind"), CaseSource::LoadCase);
    let mut new = PlacedValues::pending("T2", "line", "type-02", "");
    new.cases = vec!["wind".into(), "weather: glaze ice".into()];
    new.sources = vec![CaseSource::LoadCase, CaseSource::WeatherCase];
    let text = new.to_json();
    assert!(text.contains("\"version\": 6"), "{text}");
    assert!(text.contains("\"weather_case\""), "{text}");
    // Nothing missing: no `missing` written.
    assert!(!text.contains("missing"), "{text}");
    let read = PlacedValues::parse(&text).unwrap();
    assert_eq!(read, new);
    assert_eq!(read.source("weather: glaze ice"), CaseSource::WeatherCase);
    assert_eq!(read.source("wind").label(), "load case");
    // The next version after the one written is the newer.
    let newer = text.replace(
        "\"version\": 6",
        &format!("\"version\": {}", LINE_VALUES_FILE_VERSION + 1),
    );
    assert!(PlacedValues::parse(&newer).unwrap_err().contains("newer"));
}

/// Version 3: per case the sections and jumpers at the structure that did
/// not solve; a case with some is incomplete, the others not; a version 2
/// file has none.
#[test]
fn line_values_files_carry_the_wires_missing_per_case() {
    let v2 = r#"{"format": "ohl-structure-line-values", "version": 2, "structure": "T2",
        "cases": ["everyday", "ice"], "sources": ["load_case", "load_case"]}"#;
    let old = PlacedValues::parse(v2).unwrap();
    assert!(old.missing.is_empty());
    assert_eq!(old.incomplete("ice"), None);
    let mut new = PlacedValues::pending("T2", "line", "type-02", "");
    new.cases = vec!["everyday".into(), "ice".into()];
    new.missing = vec![MissingWire {
        case: "ice".into(),
        kind: "section".into(),
        id: "S12".into(),
        reason: "did not converge".into(),
    }];
    let text = new.to_json();
    assert!(text.contains("\"missing\""), "{text}");
    let read = PlacedValues::parse(&text).unwrap();
    assert_eq!(read, new);
    assert_eq!(
        read.incomplete("ice").as_deref(),
        Some("incomplete: S12 not solved")
    );
    assert_eq!(read.incomplete("everyday"), None);
    assert_eq!(read.incomplete_cases(), ["ice"]);
    assert_eq!(
        read.missing[0].describe(),
        "section S12 not solved (did not converge)"
    );
}

/// The line case's wind on the structure body as a surface load
/// (`structure_wind`, `structure_wind_factored`): invented values, the
/// line's case "everyday" giving 400 Pa × 1.5 to −x; member m1 of 2 m²:
/// 400 × 2 = 800 N unfactored, 400 × 1.5 × 2 = 1 200 N factored, towards
/// −x unless the load gives a direction; a line case without it is "no
/// line value"; the file is written at version 2 only with such a load.
#[test]
fn the_line_cases_wind_on_the_body_is_a_surface_load() {
    let text = r#"
[[load_case]]
name = "body wind"
line_case = "everyday"

[[load_case.load]]
what = "structure_wind_factored"
members = "all"

[[load_case.load]]
what = "structure_wind"
direction = "x"
members = ["m1"]

[[load_case.load]]
what = "structure_wind"
line_case = "wind"
members = ["m1"]
"#;
    let f = StructureLoadCases::parse(text).unwrap();
    let areas = |id: &str| (id == "m1").then_some(2.0);
    let t = evaluate_with_areas(&f.cases, &structure(), &line(), &areas);
    let r = row(&t, "body wind", 1, "m1");
    assert_eq!((r.force, r.source), ([-1200.0, 0.0, 0.0], Source::Line));
    assert_eq!(r.area, Some(2.0));
    // On the bare area, no drag factor: said not on the safe side.
    assert!(
        r.note
            .contains("NOT ON THE SAFE SIDE: the pressure on the member's area without a drag"),
        "{}",
        r.note
    );
    assert_eq!(
        row(&t, "body wind", 1, "m2").missing.as_deref(),
        Some("no area")
    );
    assert_eq!(row(&t, "body wind", 2, "m1").force, [800.0, 0.0, 0.0]);
    assert_eq!(
        row(&t, "body wind", 3, "m1").missing.as_deref(),
        Some("no line value: structure_wind in \"wind\"")
    );
    // Without the line (a structure on its own): no line value.
    let alone = evaluate_with_areas(&f.cases, &structure(), &LineValues::default(), &areas);
    assert!(
        row(&alone, "body wind", 1, "m1")
            .missing
            .as_deref()
            .is_some_and(|m| m.starts_with("no line value: structure_wind_factored"))
    );
    // Resolved for the run: the line's pressure and direction written in.
    let resolved = resolve_line_pressures(&f.cases, &line());
    let l = &resolved[0].loads;
    assert_eq!(
        (l[0].what, l[0].pressure, l[0].direction),
        (None, Some(600.0), Some(Direction::Left))
    );
    assert_eq!(
        (l[1].pressure, l[1].direction),
        (Some(400.0), Some(Direction::Right))
    );
    assert_eq!(l[2], f.cases[0].loads[2], "no value: left as it is");
    // Version 2 only with such a load.
    assert_eq!(
        StructureLoadCases::new("x", f.cases.clone()).version,
        Some(2)
    );
    let plain = StructureLoadCases::parse(RECIPES).unwrap();
    assert_eq!(StructureLoadCases::new("x", plain.cases).version, Some(1));
    // A pressure of the line needs members, and only members.
    for (bad, says) in [
        (
            text.replace("members = \"all\"", "points = \"all\""),
            "needs members",
        ),
        (
            text.replace("what = \"structure_wind_factored\"", "what = \"vertical\""),
            "members take a pressure or structure_wind",
        ),
    ] {
        let e = StructureLoadCases::parse(&bad).unwrap_err();
        assert!(e.contains(says), "{says}: {e}");
    }
}

/// Version 4 of the line-values file: the structure wind per case read
/// back the same; a version 3 file has none.
#[test]
fn line_values_files_carry_the_structure_wind() {
    let v3 = r#"{"format": "ohl-structure-line-values", "version": 3, "structure": "T2",
        "cases": ["everyday"], "values": {"points": [], "values": []}}"#;
    let old = PlacedValues::parse(v3).unwrap();
    assert!(old.values.structure_wind.is_empty());
    let mut new = PlacedValues::pending("T2", "line", "type-02", "");
    new.cases = vec!["everyday".into()];
    new.values = line();
    new.values.structure_wind[0].origin = "the load case's own pressure".into();
    let text = new.to_json();
    assert!(text.contains("\"structure_wind\""), "{text}");
    assert!(text.contains("\"towards\": \"-x\""), "{text}");
    assert_eq!(PlacedValues::parse(&text).unwrap(), new);
}

/// Version 9 (2026-11-15): the placed structure's own links of its
/// attachment points go with its values; a file is written at 9 only
/// with links, read back the same; what changed between two readings in
/// words.
#[test]
fn the_placed_structures_links_go_with_its_values() {
    let mut v = PlacedValues::pending("T7", "line", "type-02", "");
    assert_eq!(
        v.needed_version(),
        LINE_VALUES_FILE_VERSION_WITHOUT_SET_PARTS
    );
    assert!(!v.to_json().contains("links"));
    let moved = PlacedLink {
        label: "A1".into(),
        joint: Some("42Y".into()),
        offset: [0.0; 3],
        unlinked: false,
    };
    v.links = vec![moved.clone()];
    let v = v.at_needed_version();
    assert_eq!(v.version, 9);
    let text = v.to_json();
    assert!(text.contains("\"links\""), "{text}");
    assert_eq!(PlacedValues::parse(&text).unwrap(), v);
    assert_eq!(
        links_changed("T7", &[], &v.links),
        ["T7: point A1 linked to joint 42Y"]
    );
    assert!(links_changed("T7", &v.links, &v.links).is_empty());
    let alone = PlacedLink {
        label: "A1".into(),
        joint: None,
        offset: [0.0; 3],
        unlinked: true,
    };
    assert_eq!(
        links_changed("T7", std::slice::from_ref(&moved), &[alone]),
        ["T7: point A1 unlinked"]
    );
    assert_eq!(
        links_changed("T7", &[moved], &[]),
        ["T7: point A1 linked as its type links it again"]
    );
}

/// Every id has a file name of its own, also where a disk does not tell
/// capitals apart; an id of capitals, digits and `-` keeps the name it had.
#[test]
fn every_id_has_a_file_name_of_its_own() {
    use crate::{file_part, named_alike, older_file_part};
    let ids = [
        "T1/2",
        "T1.2",
        "T1_2",
        "T1 2",
        "T1\u{b7}2",
        "T12",
        "T1-2",
        "\u{3a0}1",
        "\u{394}1",
        "_1",
        "t12",
        "T1/2 ",
        "",
        "Tour-\u{e9}1",
        "Tour-\u{e8}1",
        "a",
        "A",
    ];
    let mut names: Vec<String> = ids
        .iter()
        .map(|id| file_part(id).to_ascii_lowercase())
        .collect();
    names.sort();
    names.dedup();
    assert_eq!(names.len(), ids.len(), "{names:?}");
    // The usual ones as before, the others readable.
    assert_eq!(file_part("T2"), "T2");
    assert_eq!(file_part("T1-2"), "T1-2");
    assert!(file_part("T1/2").starts_with("T1_2+"));
    assert!(file_part("north-T2").starts_with("north-T2+"));
    let long = "T".repeat(5000);
    assert!(file_part(&long).len() < 80);
    // Which of them shared one before.
    assert_eq!(older_file_part("T1/2"), older_file_part("T1.2"));
    assert_eq!(
        named_alike("T1/2", ids),
        ["T1.2", "T1_2", "T1 2", "T1\u{b7}2"]
    );
    assert_eq!(named_alike("T12", ids), ["t12"]);
    assert!(named_alike("T1-2", ids).is_empty());
}

/// A file of typed loads says whose they are; a table without the column
/// says nothing, one of two structures is refused.
#[test]
fn a_table_of_typed_loads_says_whose_it_is() {
    let typed = [Override {
        case: "wind".into(),
        load: None,
        at: At::Point,
        label: "A1".into(),
        force: [1.0, 2.0, 3.0],
    }];
    let table = Override::table(&typed);
    let text = table.to_csv_of("T1, \"2\"");
    assert_eq!(LoadTable::csv_of(&text).unwrap().unwrap(), "T1, \"2\"");
    assert_eq!(LoadTable::from_csv(&text).unwrap(), table);
    assert_eq!(LoadTable::csv_of(&table.to_csv()), Ok(None));
    let row = text.lines().nth(1).unwrap().replace("T1", "T9");
    let two = format!("{text}{row}\n");
    assert!(LoadTable::csv_of(&two).unwrap_err().contains("two"));
}

/// A quotation mark left open in the first row took the two rows after it
/// into one note: 3 loads read as 1, unsaid. And a comma as the decimal sign
/// moves the values of its row by one.
#[test]
fn a_csv_that_cannot_be_read_as_it_stands_is_refused() {
    let head = "case,load,at,label,transverse,longitudinal,vertical,source,\
                evaluated_transverse,evaluated_longitudinal,evaluated_vertical,missing,note";
    let row = |v: &str, note: &str| format!("wind,,point,A,{v},0,-500,typed,,,,,{note}\n");
    let good = format!("{head}\n{0}{0}{0}", row("1000", "\"a, b\""));
    assert_eq!(LoadTable::from_csv(&good).unwrap().rows.len(), 3);
    let open = format!(
        "{head}\n{}{1}{1}",
        row("1000", "\"as typed"),
        row("1000", "")
    );
    let why = LoadTable::from_csv(&open).unwrap_err();
    assert!(why.contains("line 2: a quotation mark"), "{why}");
    let comma = format!("{head}\n{}", row("1,5", "as typed"));
    let why = LoadTable::from_csv(&comma).unwrap_err();
    assert!(why.contains("row 2: 14 values for 13 columns"), "{why}");
    // (Empty columns after the last, as a spreadsheet writes them.)
    let wide = format!("{head}\n{}", row("1000", ",,"));
    assert_eq!(LoadTable::from_csv(&wide).unwrap().rows.len(), 1);
}
