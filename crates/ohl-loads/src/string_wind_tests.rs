// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! What the strings add to the structures' loads: the whole wind on them,
//! whatever they hold (2026-12-24: half of it was left out before), and a
//! string whose assembly the library does not have (refused).

use std::path::Path;

use super::*;

/// The strings' area in the tests, m², and the wind, Pa.
const AREA: f64 = 0.8;
const WIND: f64 = 500.0;

fn library() -> ohl_cables::Library {
    ohl_cables::Library::load(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../libraries/cables"))
        .unwrap()
}

fn weather() -> Vec<WeatherCase> {
    ohl_weather::WeatherCases::parse(
        "[[case]]\nname = \"wind\"\ntemperature = \"10 °C\"\nwind_pressure = \"500 Pa\"\n",
    )
    .unwrap()
    .cases
}

/// Three structures 300 m apart; `t1` and `t2` the points, strings and
/// wires of the first two (`@A@` in them: each string's wind area), `more`
/// further keys of the line.
fn line(t1: &str, t2: &str, more: &str, area: f64) -> Line {
    let json = format!(
        r#"{{"format": "ohl-line", "version": 17, "name": "strings", "crs": "local",
          "structures": [
            {{"id": "T1", "position": [0, 0, 0], "orientation_deg": -90, {t1}}},
            {{"id": "T2", "position": [300, 0, 0], "orientation_deg": -90, {t2}}},
            {{"id": "T3", "position": [600, 0, 0], "orientation_deg": -90,
             "wires": [{{"label": "W1", "position": [600, 0, 30], "set": 1}}]}}],
          {more}
          "sections": [{{"id": "S", "cable": "acsr-drake-26-7", "bundle": 1,
            "points": [{{"structure": "T1", "set": 1}}, {{"structure": "T2", "set": 1}},
                       {{"structure": "T3", "set": 1}}],
            "stringing": {{"kind": "tension", "horizontal_tension": 20000.0,
                           "temperature": 15.0}}}}]}}"#
    )
    .replace("@A@", &area.to_string());
    let line = Line::from_json(&json).unwrap();
    line.validate().unwrap();
    line
}

const FIXED: &str = r#""wires": [{"label": "W1", "position": [0, 0, 30], "set": 1}]"#;
const I_STRING: &str = r#""points": [{"label": "A1", "position": [300, 0, 33]}],
    "strings": [{"label": "S1", "top": "A1", "wire": "W1", "length": 3.0, "weight": 800.0,
                 "wind_area": @A@, "stiffness": 5e7}],
    "wires": [{"label": "W1", "position": [300, 0, 30], "set": 1}]"#;
const DEAD_END: &str = r#""points": [{"label": "A1", "position": [0, 0, 30]}],
    "strings": [{"label": "S1", "top": "A1", "wire": "W1", "length": 3.0, "weight": 800.0,
                 "wind_area": @A@, "stiffness": 5e7, "strain": true}],
    "wires": [{"label": "W1", "position": [3, 0, 30], "set": 1}]"#;
const V_STRING: &str = r#""points": [{"label": "A1", "position": [300, 3, 33]},
                {"label": "A2", "position": [300, -3, 33]}],
    "strings": [{"label": "S1", "top": "A1", "wire": "W1", "length": 4.2426407, "weight": 400.0,
                 "wind_area": @A@, "stiffness": 5e7},
                {"label": "S2", "top": "A2", "wire": "W1", "length": 4.2426407, "weight": 400.0,
                 "wind_area": @A@, "stiffness": 5e7}],
    "wires": [{"label": "W1", "position": [300, 0, 30], "set": 1}]"#;
const UNDER_A_V: &str = r#""points": [{"label": "A1", "position": [300, 3, 35]},
                {"label": "A2", "position": [300, -3, 35]}],
    "strings": [{"label": "S1", "top": "A1", "wire": "J", "length": 4.2426407, "weight": 400.0,
                 "wind_area": @A@, "stiffness": 5e7},
                {"label": "S2", "top": "A2", "wire": "J", "length": 4.2426407, "weight": 400.0,
                 "wind_area": @A@, "stiffness": 5e7},
                {"label": "S3", "top": "J", "wire": "W1", "length": 2.0, "weight": 300.0,
                 "wind_area": @A@, "stiffness": 5e7}],
    "wires": [{"label": "J", "position": [300, 0, 32]},
              {"label": "W1", "position": [300, 0, 30], "set": 1}]"#;
const BRACED_POST: &str = r#""points": [{"label": "A1", "position": [300, 1.5, 30]},
                {"label": "A2", "position": [300, 1.5, 31.5]}],
    "strings": [{"label": "P1", "top": "A1", "wire": "W1", "length": 1.5, "angle_deg": 90.0,
                 "direction_deg": 90.0, "weight": 450.0,
                 "wind_area": @A@, "stiffness": 5e7, "post": true, "hinged": true},
                {"label": "B1", "top": "A2", "wire": "W1", "length": 2.1213203, "weight": 100.0,
                 "wind_area": @A@, "stiffness": 5e7}],
    "wires": [{"label": "W1", "position": [300, 0, 30], "set": 1}]"#;
const FIXED_POST: &str = r#""points": [{"label": "A1", "position": [300, 0, 28.4]}],
    "strings": [{"label": "P1", "top": "A1", "wire": "W1", "length": 1.6, "angle_deg": 180.0,
                 "weight": 450.0, "wind_area": @A@, "post": true}],
    "wires": [{"label": "W1", "position": [300, 0, 30], "set": 1}]"#;
/// Beside the conductor, a string that holds only an end of jumper J.
const JUMPER_END: &str = r#""points": [{"label": "A2", "position": [300, 3, 31]}],
    "strings": [{"label": "S2", "top": "A2", "wire": "W2", "length": 2.0, "weight": 300.0,
                 "wind_area": @A@, "stiffness": 5e7}],
    "wires": [{"label": "W1", "position": [300, 0, 30], "set": 1},
              {"label": "W2", "position": [300, 3, 29], "set": 2}]"#;
const JUMPER: &str = r#""jumpers": [{"id": "J", "cable": "acsr-drake-26-7",
      "from": {"structure": "T2", "set": 1}, "to": {"structure": "T2", "set": 2},
      "sag": 0.5, "temperature": 15.0, "bending_stiffness": 0.0}],"#;

/// The force across the line on all structures together, N (with
/// `broken`: that span of the section broken).
fn across(line: &Line, broken: Option<usize>) -> f64 {
    let mut case = LoadCase::from_weather("wind");
    case.broken = broken.map(|span| BrokenWire {
        section: "S".into(),
        span: BrokenSpan::One(span),
        set: None,
        subconductors: None,
    });
    let r = structure_loads(line, &library(), &weather(), &[case], &default_budget()).unwrap();
    assert!(r[0].failed.is_empty(), "{:?}", r[0].failed);
    r[0].loads.iter().map(|l| l.force[1]).sum()
}

/// The structures together take the wind on the wires and the whole wind on
/// the strings: strings of an area give p·A more than strings without one,
/// for every kind of holder. (The swung wires take a little more or less
/// wind than the ones swung less: 1 % of the strings' at most.)
#[test]
fn the_whole_wind_on_the_strings_reaches_the_structures() {
    let of = [
        ("suspension string", FIXED, I_STRING, "", 1, None),
        ("tension string", DEAD_END, I_STRING, "", 2, None),
        ("V string", FIXED, V_STRING, "", 2, None),
        ("string under a V", FIXED, UNDER_A_V, "", 3, None),
        ("braced post", FIXED, BRACED_POST, "", 2, None),
        ("fixed post", FIXED, FIXED_POST, "", 1, None),
        ("jumper's end", FIXED, JUMPER_END, JUMPER, 1, None),
        ("next to a break", DEAD_END, I_STRING, "", 2, Some(1)),
    ];
    for (what, t1, t2, more, strings, broken) in of {
        let with = across(&line(t1, t2, more, AREA), broken);
        let without = across(&line(t1, t2, more, 0.0), broken);
        let expected = f64::from(strings) * WIND * AREA;
        let added = (with - without).abs();
        assert!(
            (added / expected - 1.0).abs() < 0.01,
            "{what}: {added} N, not {expected} N"
        );
    }
}

/// A string that names an assembly the library does not have (B22 of the
/// review, 2026-12-24): what it holds is refused, naming the string, the
/// structure and the assembly; the other section is solved as before, the
/// line stays valid; the string's own weight and wind area are enough.
#[test]
fn a_string_without_its_assembly_is_refused() {
    let named = I_STRING.replace(
        r#""weight": 800.0,
                 "wind_area": @A@, "stiffness": 5e7"#,
        r#""insulator": "not-there""#,
    );
    assert!(named.contains("not-there"));
    let mut line = line(FIXED, &named, "", AREA);
    // A second section beside, on wire points of their own.
    for s in &mut line.structures {
        let mut w = s.wires[0].clone();
        w.label = "W9".into();
        w.set = Some(9);
        w.position[1] += 8.0;
        s.wires.push(w);
    }
    let mut other = line.sections[0].clone();
    other.id = "S9".into();
    for p in &mut other.points {
        p.set = 9;
    }
    line.sections.push(other);
    line.validate().unwrap();
    let cases = [LoadCase::from_weather("wind")];
    let r = structure_loads(&line, &library(), &weather(), &cases, &default_budget()).unwrap();
    assert_eq!(r[0].failed.len(), 1, "{:?}", r[0].failed);
    for word in ["S1", "T2", "not-there", "Add the assembly"] {
        assert!(r[0].failed[0].contains(word), "{word}: {}", r[0].failed[0]);
    }
    assert!(
        r[0].missing
            .iter()
            .any(|m| m.structure == "T2" && m.id == "S")
    );
    assert!(r[0].loads.iter().any(|l| l.sections == ["S9"]));
    let string = &mut line.structures[1].strings[0];
    (string.weight, string.wind_area) = (800.0, AREA);
    let r = structure_loads(&line, &library(), &weather(), &cases, &default_budget()).unwrap();
    assert!(r[0].failed.is_empty(), "{:?}", r[0].failed);
}
