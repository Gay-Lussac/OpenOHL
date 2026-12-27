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

/// The same end on a tension string.
fn on_a_tension_string() -> String {
    JUMPER_END.replace(
        r#""stiffness": 5e7}],"#,
        r#""stiffness": 5e7, "strain": true}],"#,
    )
}

/// The same end on a hinged post standing out from the structure, its brace
/// above it: it turns about the vertical through A2 and A3. `friction`: its
/// hinge holds it.
fn on_a_pivoting_post(friction: bool) -> String {
    let t2 = r#""points": [{"label": "A2", "position": [300, 1.5, 29]},
                {"label": "A3", "position": [300, 1.5, 30.5]}],
    "strings": [{"label": "P2", "top": "A2", "wire": "W2", "length": 1.5, "angle_deg": 90.0,
                 "direction_deg": 270.0, "weight": 300.0, "wind_area": @A@, "stiffness": 5e7,
                 "post": true, "hinged": true@F@},
                {"label": "B2", "top": "A3", "wire": "W2", "length": 2.1213203, "weight": 100.0,
                 "wind_area": @A@, "stiffness": 5e7}],
    "wires": [{"label": "W1", "position": [300, 0, 30], "set": 1},
              {"label": "W2", "position": [300, 3, 29], "set": 2}]"#;
    let f = if friction {
        r#", "hinge_friction_nm": 5000.0"#
    } else {
        ""
    };
    t2.replace("@F@", f)
}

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

/// `line` with a route going east through its structures.
fn on_a_route(mut line: Line) -> Line {
    for (id, x) in [("A", 0.0), ("B", 600.0)] {
        line.alignment_points
            .push(ohl_line::AlignmentPoint::free(id, [x, 0.0, 0.0]));
    }
    line.routes.push(ohl_line::Route::new("main", "main"));
    line.alignments.push(ohl_line::Alignment::new(
        "main",
        "main",
        vec!["A".into(), "B".into()],
    ));
    line.validate().unwrap();
    line
}

/// A load case giving every span 1.5 times the wind is the weather case with
/// 1.5 times the wind, at every holder: the same loads at the same points
/// (before 2026-12-26 not at a fixed post, before 2026-12-27 not at a string
/// or a hinged post holding only a jumper's end). And by hand: what a holder of
/// a jumper's end takes itself is 1.5 p·A for each of its members.
#[test]
fn a_rule_on_every_span_is_that_wind_on_every_holder() {
    let tension = on_a_tension_string();
    let (free, held) = (on_a_pivoting_post(false), on_a_pivoting_post(true));
    let ruled = |line: &Line, factor: f64, pressure: f64| {
        let mut w = weather();
        w[0].wind_pressure = ohl_core::units::Stress::from_pascals(pressure);
        let mut case = LoadCase::from_weather("wind");
        if factor != 1.0 {
            case.spans = vec![SpanRule {
                wind: factor,
                ..SpanRule::default()
            }];
        }
        let r = structure_loads(line, &library(), &w, &[case], &default_budget()).unwrap();
        assert!(r[0].failed.is_empty(), "{:?}", r[0].failed);
        r[0].loads.clone()
    };
    for (what, t1, t2, more, on_jumper) in [
        ("suspension string", FIXED, I_STRING, "", 0),
        ("tension string", DEAD_END, I_STRING, "", 0),
        ("V string", FIXED, V_STRING, "", 0),
        ("string under a V", FIXED, UNDER_A_V, "", 0),
        ("braced post", FIXED, BRACED_POST, "", 0),
        ("fixed post", FIXED, FIXED_POST, "", 0),
        ("jumper's end", FIXED, JUMPER_END, JUMPER, 1),
        ("jumper's end, tension", FIXED, &tension, JUMPER, 1),
        ("jumper's end, hinged post", FIXED, &free, JUMPER, 2),
        ("jumper's end, held hinge", FIXED, &held, JUMPER, 2),
    ] {
        let l = on_a_route(line(t1, t2, more, AREA));
        let (rule, wind) = (ruled(&l, 1.5, WIND), ruled(&l, 1.0, 1.5 * WIND));
        assert_eq!(rule.len(), wind.len(), "{what}");
        for (a, b) in rule.iter().zip(&wind) {
            assert_eq!((&a.structure, &a.point), (&b.structure, &b.point), "{what}");
            // (The rules are no part of the wire's history, the weather case
            // is: a few newtons of the spans' pull, none at a jumper's end.)
            let size = a.force.iter().map(|f| f * f).sum::<f64>().sqrt();
            let at_end = on_jumper > 0 && ["A2", "A3"].contains(&a.point.as_str());
            let near = 1e-6 + size * if at_end { 1e-6 } else { 1e-3 };
            for (x, y) in [(a.force, b.force), (a.couple, b.couple), (a.lever, b.lever)] {
                assert!(
                    (0..3).all(|k| (x[k] - y[k]).abs() < near),
                    "{what}: {a:?} {b:?}"
                );
            }
        }
        // (A post free to turn stands elsewhere without the wind on it, and
        // its jumper with it.)
        if on_jumper > 0 && t2 != free {
            let sum = |all: &[AttachmentLoad]| all.iter().map(|l| l.force[1]).sum::<f64>();
            let without = ruled(&on_a_route(line(t1, t2, more, 0.0)), 1.5, WIND);
            let added = (sum(&rule) - sum(&without)).abs();
            let by_hand = f64::from(on_jumper) * 1.5 * WIND * AREA;
            assert!(
                (added / by_hand - 1.0).abs() < 0.01,
                "{what}: {added} {by_hand}"
            );
        }
    }
}

/// A jumper between two wire points of T2, through a string beside it.
const JUMPER_THROUGH: &str = r#""points": [{"label": "A2", "position": [300, 1.5, 31]}],
    "strings": [{"label": "S2", "top": "A2", "wire": "W3", "length": 2.0, "weight": 300.0,
                 "wind_area": @A@, "stiffness": 5e7}],
    "wires": [{"label": "W1", "position": [300, 0, 30], "set": 1},
              {"label": "W2", "position": [300, 3, 30], "set": 2},
              {"label": "W3", "position": [300, 1.5, 29]}]"#;

/// On a line without an alignment the structure gives the direction of the
/// wind on every holder of a jumper, as on a fixed post (before 2026-12-27
/// none on a hinged post at a jumper's end, nor on a string a jumper passes
/// through): what it takes across is what it takes with an alignment along
/// the structure's ahead axis, and by hand p·A, from either side. A wind at
/// an angle has no line to be measured from there: across, too.
#[test]
fn without_an_alignment_the_structure_gives_the_winds_direction() {
    let held = on_a_pivoting_post(true);
    let of = |t2: &str, area: f64| {
        let mut l = line(FIXED, t2, JUMPER, area);
        if t2 == JUMPER_THROUGH {
            l.jumpers[0].sag = None;
            l.jumpers[0].length = Some(4.2);
            l.jumpers[0].edit_supports(|c| c.push(ohl_line::JumperClamp::new("W3", 0.5)));
            // (The estimate of what a jumper puts on its ends leaves out what
            // its strings' wind adds to them.)
            l.solver.jumper_loads = ohl_line::JumperLoads::Pull;
            l.validate().unwrap();
        }
        l
    };
    let sum = |line: &Line, w: &WeatherCase| {
        let case = LoadCase::from_weather("wind");
        let w = std::slice::from_ref(w);
        let r = structure_loads(line, &library(), w, &[case], &default_budget()).unwrap();
        assert!(r[0].failed.is_empty(), "{:?}", r[0].failed);
        r[0].loads.iter().map(|l| l.force[1]).sum::<f64>()
    };
    for (what, t2, members) in [
        ("string at an end", JUMPER_END, 1.0),
        ("hinged post at an end", &held, 2.0),
        ("string passed through", JUMPER_THROUGH, 1.0),
    ] {
        let added = |route: bool, w: &WeatherCase| {
            let [with, without] = [AREA, 0.0].map(|a| {
                let l = of(t2, a);
                sum(&if route { on_a_route(l) } else { l }, w)
            });
            with - without
        };
        for (side, sign) in [
            (ohl_weather::WindSide::Right, 1.0),
            (ohl_weather::WindSide::Left, -1.0),
        ] {
            let mut w = weather().remove(0);
            w.wind_from = side;
            let (route, none) = (added(true, &w), added(false, &w));
            let by_hand = sign * members * WIND * AREA;
            assert!(
                (route / by_hand - 1.0).abs() < 0.01 && (none / by_hand - 1.0).abs() < 0.01,
                "{what}, {side:?}: with a route {route}, without {none}, by hand {by_hand}"
            );
            w.wind_direction = Some(ohl_weather::WindDirection::Angle(45.0));
            let angled = added(false, &w);
            assert!(
                (angled / by_hand - 1.0).abs() < 0.01,
                "{what}, at an angle: {angled}, by hand {by_hand}"
            );
        }
    }
}

/// A structure P beside T2 that holds only the far end of T2's jumper on its
/// string: no span passes through it, so a load case's rules, relative to
/// each structure's own spans, do not reach it — its loads are those without
/// them, bit for bit — and the case's notes say so, naming it.
#[test]
fn a_structure_no_span_passes_through_is_named() {
    let bare = FIXED.replace("[0, 0, 30]", "[300, 0, 30]");
    let mut l = line(FIXED, &bare, "", AREA);
    let other = line(FIXED, JUMPER_END, JUMPER, AREA);
    let mut p = other.structures[1].clone();
    p.id = "P".into();
    p.wires.retain(|w| w.label == "W2");
    l.structures.push(p);
    let mut j = other.jumpers[0].clone();
    j.to = ohl_line::JumperEnd::Wire(ohl_line::SectionPoint::new("P", 2));
    l.jumpers.push(j);
    l.validate().unwrap();
    let of = |line: &Line, factor: f64, pressure: f64| {
        let mut w = weather();
        w[0].wind_pressure = ohl_core::units::Stress::from_pascals(pressure);
        let mut case = LoadCase::from_weather("wind");
        case.spans = vec![SpanRule {
            wind: factor,
            ..SpanRule::default()
        }];
        let mut r = structure_loads(line, &library(), &w, &[case], &default_budget()).unwrap();
        assert!(r[0].failed.is_empty(), "{:?}", r[0].failed);
        r.remove(0)
    };
    let at = |r: &CaseLoads, id: &str| -> Vec<Point> {
        let of = r.loads.iter().filter(|a| a.structure == id);
        of.map(|a| a.force).collect()
    };
    let (none, rule) = (of(&l, 1.0, WIND), of(&l, 1.5, WIND));
    let wind = of(&l, 1.0, 1.5 * WIND);
    assert!(!at(&none, "P").is_empty());
    assert_eq!(at(&rule, "P"), at(&none, "P"));
    assert_ne!(at(&wind, "P"), at(&none, "P"));
    assert_ne!(at(&rule, "T2"), at(&none, "T2"));
    let said = |r: &CaseLoads| -> Vec<String> {
        let notes = r
            .notes
            .iter()
            .filter(|n| n.contains("no span passes through"));
        notes.cloned().collect()
    };
    let note = said(&rule);
    assert_eq!(note.len(), 1, "{note:?}");
    for words in [
        "NOT ON THE SAFE SIDE",
        "(P)",
        "left out",
        "unsafe",
        "makes it safe",
    ] {
        assert!(note[0].contains(words), "{words}: {}", note[0]);
    }
    assert!(said(&none).is_empty(), "rules that change nothing");
    // Every structure with a span through it: nothing to say.
    assert!(said(&of(&other, 1.5, WIND)).is_empty());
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
