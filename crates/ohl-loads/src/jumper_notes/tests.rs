// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! What the notes on the jumpers' loads name, and what they do not. Every line
//! here is INVENTED.

use super::*;
use ohl_line::{JumperClamp, JumperEnd, JumperSupport};

/// T2 between T1 and T3: S passes on a suspension string (set 1), A ends and
/// B begins on tension strings (sets 2, 3), set 5 is fixed to the structure,
/// set 6 on a fixed post; W4 on a string, W5 below the clamp of set 1. A
/// jumper J between sets 5 and 6.
fn line() -> Line {
    let end = |id: &str, x: f64| {
        format!(
            r#"{{"id": "{id}", "position": [{x}, 0, 0], "orientation_deg": -90,
                "wires": [{{"label": "W1", "position": [{x}, 0, 30], "set": 1}},
                          {{"label": "W2", "position": [{x}, 8, 30], "set": 2}},
                          {{"label": "W3", "position": [{x}, 8, 30], "set": 3}}]}}"#
        )
    };
    let section = |id: &str, on: &[(&str, u32)]| {
        let on: Vec<String> = (on.iter())
            .map(|(s, set)| format!(r#"{{"structure": "{s}", "set": {set}}}"#))
            .collect();
        format!(
            r#"{{"id": "{id}", "cable": "acsr-drake-26-7", "bundle": 1, "points": [{}],
                "stringing": {{"kind": "tension", "horizontal_tension": 20000.0,
                               "temperature": 15.0}}}}"#,
            on.join(",")
        )
    };
    let json = format!(
        r#"{{"format": "ohl-line", "version": 17, "name": "notes", "crs": "local",
          "structures": [{}, {{"id": "T2", "position": [300, 0, 0], "orientation_deg": -90,
            "points": [{{"label": "A1", "position": [300, 0, 33]}},
                       {{"label": "A2", "position": [299, 8, 30]}},
                       {{"label": "A3", "position": [301, 8, 30]}},
                       {{"label": "A4", "position": [300, 8, 30.6]}},
                       {{"label": "A6", "position": [303, 8, 28.4]}}],
            "strings": [
              {{"label": "S1", "top": "A1", "wire": "W1", "weight": 810, "wind_area": 0.8,
                "stiffness": 5e7}},
              {{"label": "S2", "top": "A2", "wire": "W2", "weight": 410, "wind_area": 0.8,
                "stiffness": 5e7, "strain": true, "length": 3.0}},
              {{"label": "S3", "top": "A3", "wire": "W3", "weight": 520, "wind_area": 0.8,
                "stiffness": 5e7, "strain": true, "length": 3.0}},
              {{"label": "S4", "top": "A4", "wire": "W4", "weight": 350, "wind_area": 0.8,
                "stiffness": 5e7}},
              {{"label": "S5", "top": "W1", "wire": "W5", "weight": 240, "wind_area": 0.8,
                "stiffness": 5e7}},
              {{"label": "P6", "top": "A6", "wire": "P6", "weight": 450, "wind_area": 0.8,
                "stiffness": 5e7, "post": true}}],
            "wires": [{{"label": "W1", "position": [300, 0, 30], "set": 1}},
                      {{"label": "W2", "position": [296, 8, 30], "set": 2}},
                      {{"label": "W3", "position": [304, 8, 30], "set": 3}},
                      {{"label": "P5", "position": [297, 8, 30], "set": 5}},
                      {{"label": "P6", "position": [303, 8, 30], "set": 6}},
                      {{"label": "W4", "position": [300, 8, 28.6]}},
                      {{"label": "W5", "position": [300, 0, 28.6]}}]}}, {}],
          "jumpers": [{{"id": "J", "cable": "acsr-drake-26-7", "length": 7.2,
            "temperature": 10.0, "bending_stiffness": 0.0,
            "from": {{"structure": "T2", "set": 5}}, "to": {{"structure": "T2", "set": 6}}}}],
          "sections": [{}, {}, {}]}}"#,
        end("T1", 0.0),
        end("T3", 600.0),
        section("S", &[("T1", 1), ("T2", 1), ("T3", 1)]),
        section("A", &[("T1", 2), ("T2", 2)]),
        section("B", &[("T2", 3), ("T3", 3)]),
    );
    let line = Line::from_json(&json).unwrap_or_else(|e| panic!("{e}: {json}"));
    line.validate().unwrap_or_else(|e| panic!("{e}: {json}"));
    line
}

fn at(set: u32) -> JumperEnd {
    JumperEnd::Wire(SectionPoint::new("T2", set))
}

fn through(line: &mut Line, wire: &str) {
    line.jumpers[0].edit_supports(|c| c.push(JumperClamp::new(wire, 0.5)));
}

fn note(line: &Line) -> Option<String> {
    estimate_note(line, &|_| true)
}

/// Between a point fixed to the structure and a fixed post's top, through
/// nothing: nothing to say.
#[test]
fn a_jumper_on_fixed_points_has_no_note() {
    let mut line = line();
    assert_eq!(note(&line), None);
    assert_eq!(fixed_point_note(&line), None);
    line.jumpers.clear();
    assert_eq!(note(&line), None);
}

/// The clamps on strings a jumper really hangs on, by the kind of string, each
/// with its jumpers; those of a structure that is not asked for left out.
#[test]
fn the_clamps_on_strings_with_a_jumper_are_named() {
    let mut line = line();
    (line.jumpers[0].from, line.jumpers[0].to) = (at(2), at(3));
    let mut second = line.jumpers[0].clone();
    second.id = "K".into();
    (second.from, second.to) = (at(1), at(3));
    line.jumpers.push(second);
    let said = note(&line).unwrap();
    assert!(said.starts_with("NOT ON THE SAFE SIDE where"), "{said}");
    assert!(said.contains("3 %): T2 set 1 (K); on tension"), "{said}");
    assert!(
        said.contains("1 kN): T2 set 2 (J), T2 set 3 (J, K)"),
        "{said}"
    );
    assert_eq!(estimate_note(&line, &|s| s == "T1"), None);
    // With their own pull there is nothing left out.
    line.solver.jumper_loads = JumperLoads::Pull;
    assert_eq!(note(&line), None);
}

/// A jumper led through a string of its own has nothing left out: what the
/// string does not take is in the loads at its ends. Below a section's clamp
/// that clamp is named.
#[test]
fn a_jumper_through_a_string_is_named_for_a_clamp_above_only() {
    let mut own = line();
    through(&mut own, "W4");
    assert_eq!(note(&own), None);
    let mut below = line();
    through(&mut below, "W5");
    let said = note(&below).unwrap();
    assert!(said.ends_with("3 %): T2 set 1 (J)"), "{said}");
}

/// Ten clamps are named, the others counted.
#[test]
fn a_long_list_is_cut_and_counted() {
    let names = |n: usize| list((0..n).map(|k| format!("J{k}")).collect());
    assert!(names(10).ends_with("J8, J9"));
    assert!(names(13).ends_with("J9, and 3 more"));
}

/// A string given by coordinates: said with either way of taking the jumpers'
/// loads. And it is so: what it holds reaches no structure.
#[test]
fn a_string_of_no_structure_is_said_and_its_pull_is_missing() {
    let library = ohl_cables::Library::load(
        &std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../libraries/cables"),
    )
    .unwrap();
    let weather =
        ohl_weather::WeatherCases::parse("[[case]]\nname = \"still\"\ntemperature = \"10 °C\"\n")
            .unwrap()
            .cases;
    let run = |line: &Line| {
        let cases = [crate::LoadCase::from_weather("still")];
        let budget = crate::default_budget();
        let mut r = crate::structure_loads(line, &library, &weather, &cases, &budget).unwrap();
        assert!(r[0].failed.is_empty(), "{:?}", r[0].failed);
        r.remove(0)
    };
    let down = |r: &crate::CaseLoads| -r.loads.iter().map(|l| l.force[2]).sum::<f64>();
    let free = line();
    let mut held = line();
    held.jumpers[0].set_support(Some(JumperSupport {
        point: [300.0, 8.0, 30.6],
        length: 2.0,
        weight: 300.0,
        fraction: 0.5,
    }));
    held.validate().unwrap();
    for loads in JumperLoads::ALL {
        held.solver.jumper_loads = loads;
        let r = run(&held);
        let said = fixed_point_note(&held).unwrap();
        assert!(said.ends_with("held there: J"), "{said}");
        assert_eq!(r.notes.iter().filter(|n| **n == said).count(), 1);
        let (with, without) = (down(&r), down(&run(&free)));
        assert!(with < without - 20.0, "{with} N, free {without} N");
    }
}

/// The structure loads carry the notes; those of a line without such jumpers
/// have none of them.
#[test]
fn the_structure_loads_say_it_once_per_case() {
    let library = ohl_cables::Library::load(
        &std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../libraries/cables"),
    )
    .unwrap();
    let weather =
        ohl_weather::WeatherCases::parse("[[case]]\nname = \"still\"\ntemperature = \"10 °C\"\n")
            .unwrap()
            .cases;
    let notes = |line: &Line| {
        let cases = [crate::LoadCase::from_weather("still")];
        let budget = crate::default_budget();
        let r = crate::structure_loads(line, &library, &weather, &cases, &budget).unwrap();
        let of = |n: &&String| n.contains("are estimated; on the");
        r[0].notes.iter().filter(of).count()
    };
    let mut on = line();
    assert_eq!(notes(&on), 0);
    on.jumpers[0].from = at(2);
    assert_eq!(notes(&on), 1);
}

/// Of a distance: the clamps of the sections and structures asked for alone,
/// with what is left out, which way it is unsafe and what makes it safe.
/// Nothing of what is missing at a jumper's ends: no wire hangs elsewhere for
/// it between two points fixed to the structure.
#[test]
fn a_distance_names_the_clamps_looked_at() {
    let mut line = line();
    let of = |l: &Line, on: &dyn Fn(&str, &str) -> bool| wire_note(l, Computed::Distance, on);
    through(&mut line, "W4");
    assert_eq!(of(&line, &|_, _| true), None);
    (line.jumpers[0].from, line.jumpers[0].to) = (at(1), at(2));
    let both = of(&line, &|_, _| true).unwrap();
    for words in [
        "NOT ON THE SAFE SIDE for a distance",
        "Left out: ",
        "Unsafe: ",
        "Safe: \"The jumper's own pull\"",
        "Calculation options). On suspension strings (in a trial ",
        "): T2 set 1 (J); on tension strings (in a trial ",
        "): T2 set 2 (J)",
    ] {
        assert!(both.contains(words), "{words}: {both}");
    }
    let one = of(&line, &|section, _| section == "A").unwrap();
    assert!(one.contains("Calculation options). On tension"), "{one}");
    assert!(!one.contains("T2 set 1"), "{one}");
    assert_eq!(of(&line, &|section, _| section == "B"), None);
    assert_eq!(of(&line, &|_, structure| structure == "T3"), None);
    line.solver.jumper_loads = JumperLoads::Pull;
    assert_eq!(of(&line, &|_, _| true), None);
}

/// Each result says in its own words what is left out, why it can be unsafe and
/// what makes it safe, on the same clamps.
#[test]
fn every_result_says_it_in_its_own_words() {
    let mut line = line();
    (line.jumpers[0].from, line.jumpers[0].to) = (at(1), at(2));
    let mut said = Vec::new();
    for (of, words) in [
        (Computed::Distance, "a distance to the wires"),
        (Computed::Measured, "what is measured"),
        (Computed::Field, "the field is larger than shown below"),
        (Computed::Gradient, "the gradient at the wires"),
        (Computed::Tension, "a wire can pull harder than computed"),
        (Computed::Stringing, "harder than the rules allow"),
        (Computed::TemperatureLimit, "the real limit be lower"),
        (Computed::Wires, "the sags, heights and tensions"),
        (Computed::Angles, "a wire can leave its point steeper"),
        (
            Computed::Spans,
            "the least smaller, with its strings lifted",
        ),
        (
            Computed::Parameters,
            "Simplification, either way, of the line parameters",
        ),
    ] {
        let n = wire_note(&line, of, &|_, _| true).unwrap();
        // (The line parameters have no safe side.)
        let marks = match of {
            Computed::Parameters => ["Simplification, either way, of ", "Effect: ", "Exact: "],
            _ => ["NOT ON THE SAFE SIDE for ", "Unsafe: ", "Safe: "],
        };
        for w in marks.into_iter().chain([
            words,
            "Left out: ",
            "\"The jumper's own pull\" (Project › Criteria › Calculation options)",
            "): T2 set 1 (J); on tension strings (in a trial ",
            "): T2 set 2 (J)",
        ]) {
            assert!(n.contains(w), "{w}: {n}");
        }
        assert!(!said.contains(&n), "{n}");
        said.push(n);
    }
    // With their own pull nothing is left out, but of what is found by solving
    // each section alone, which takes the estimate all the same.
    line.solver.jumper_loads = JumperLoads::Pull;
    let own = |of| wire_note(&line, of, &|_, _| true);
    assert_eq!(own(Computed::Field), None);
    assert_eq!(own(Computed::Stringing).as_ref(), Some(&said[5]));
    assert_eq!(own(Computed::TemperatureLimit).as_ref(), Some(&said[6]));
}

/// Measured on a span: the clamps at its two ends, of its section alone; on a
/// jumper: those it hangs on, or the jumper it is tapped to.
#[test]
fn a_measurement_names_the_clamps_where_it_was_made() {
    let mut line = line();
    (line.jumpers[0].from, line.jumpers[0].to) = (at(1), at(2));
    let mut second = line.jumpers[0].clone();
    second.id = "K".into();
    (second.from, second.to) = (at(3), at(5));
    line.jumpers.push(second.clone());
    second.id = "L".into();
    second.from = JumperEnd::Tap {
        tap: Tap::Jumper {
            jumper: "K".into(),
            point: "Q".into(),
        },
    };
    line.jumpers.push(second);
    let of = |spans: &[(&str, [&str; 2])], jumpers: &[&str]| -> Vec<u32> {
        let said = measured_note(&line, spans, jumpers).unwrap_or_default();
        let named = |set: &u32| said.contains(&format!("T2 set {set} ("));
        [1, 2, 3].into_iter().filter(named).collect()
    };
    assert_eq!(of(&[("S", ["T1", "T2"])], &[]), [1]);
    assert_eq!(of(&[("S", ["T1", "T1"])], &[]), [0; 0]);
    assert_eq!(of(&[("A", ["T1", "T2"]), ("B", ["T2", "T3"])], &[]), [2, 3]);
    assert_eq!(of(&[], &["J"]), [1, 2]);
    assert_eq!(of(&[], &["K"]), [3]);
    assert_eq!(of(&[], &["L"]), [3]);
    assert_eq!(of(&[("S", ["T2", "T3"])], &["K"]), [1, 3]);
    assert_eq!(of(&[], &["gone"]), [0; 0]);
    assert_eq!(of(&[], &[]), [0; 0]);
}

/// The weight spans name the clamps, of the sections taken only; what a string
/// along a jumper does not take is in them, with nothing said.
#[test]
fn the_weight_spans_name_the_clamps() {
    let mut line = line();
    (line.jumpers[0].from, line.jumpers[0].to) = (at(1), at(2));
    let all = |line: &Line| wire_note(line, Computed::Spans, &|_, _| true);
    let clamps = all(&line).unwrap();
    assert!(
        clamps.contains("the weight spans at the clamps below"),
        "{clamps}"
    );
    through(&mut line, "C");
    assert_eq!(all(&line), Some(clamps));
    assert_eq!(wire_note(&line, Computed::Spans, &|_, _| false), None);
    line.solver.jumper_loads = JumperLoads::Pull;
    assert_eq!(all(&line), None);
}

/// A jumper on another jumper is named with the one it hangs on; without one,
/// and with a rigid one, nothing is said.
#[test]
fn a_jumper_on_a_jumper_is_named() {
    let json = |rigid: bool| {
        let given = if rigid {
            r#""rigid": true"#
        } else {
            r#""length": 5"#
        };
        format!(
            r#"{{"format": "ohl-line", "version": 28, "name": "t", "crs": "local",
              "structures": [{{"id": "T", "position": [0, 0, 0], "wires": [
                {{"label": "a", "position": [-2, 0, 30], "set": 1}},
                {{"label": "b", "position": [2, 0, 30], "set": 2}},
                {{"label": "c", "position": [0, 3, 27], "set": 3}}]}}],
              "sections": [], "jumpers": [
                {{"id": "J1", "cable": "x", "length": 5, "from": {{"structure": "T", "set": 1}},
                  "to": {{"structure": "T", "set": 2}},
                  "points": [{{"label": "M", "at": {{"fraction": 0.5}},
                    "object": {{"kind": "clamp", "weight": 10}}}}]}},
                {{"id": "J2", "cable": "x", {given},
                  "from": {{"tap": {{"jumper": {{"jumper": "J1", "point": "M"}}}}}},
                  "to": {{"structure": "T", "set": 3}}}}]}}"#
        )
    };
    let mut line = Line::from_json(&json(false)).unwrap();
    let note = on_jumper_note(&line).unwrap();
    assert!(
        note.starts_with("NOT ON THE SAFE SIDE") && note.ends_with("J1 (J2)"),
        "{note}"
    );
    line.jumpers.pop();
    assert_eq!(on_jumper_note(&line), None);
    let rigid = Line::from_json(&json(true)).unwrap();
    assert_eq!(on_jumper_note(&rigid), None);
}
