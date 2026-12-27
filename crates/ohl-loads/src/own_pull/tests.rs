// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The jumpers named, those not, and how near the size said is to what is
//! really missing. Every line here is INVENTED.

use super::*;
use crate::LoadCase;

fn library() -> ohl_cables::Library {
    ohl_cables::Library::load(
        &std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../libraries/cables"),
    )
    .unwrap()
}

/// A jumper of `length` m from a point fixed to the structure (W5, set 5) to
/// the top of a post (W4, set 4), 3.354 m apart, given as `post` (`fixed`: on
/// one foot; else hinged, with one brace: it turns).
fn line(length: f64, hinged: bool) -> Line {
    let (kind, brace) = if hinged {
        (
            r#""length": 1.5, "hinged": true, "#,
            r#", {"label": "B4", "top": "A5", "wire": "W4", "length": 1.5, "weight": 100,
                "wind_area": 0.1, "stiffness": 5e7}"#,
        )
    } else {
        (r#""length": 1.5, "#, "")
    };
    let json = format!(
        r#"{{"format": "ohl-line", "version": 17, "name": "taut", "crs": "local",
          "structures": [{{"id": "T2", "position": [0, 0, 0], "orientation_deg": -90,
            "points": [{{"label": "A4", "position": [0, 2, 27]}},
                       {{"label": "A5", "position": [0, 3.5, 28.5]}}],
            "strings": [{{"label": "P4", "top": "A4", "wire": "W4", {kind}
                "angle_deg": 180, "weight": 300, "wind_area": 0.2, "stiffness": 5e7,
                "post": true}}{brace}],
            "wires": [{{"label": "W4", "position": [0, 2, 28.5], "set": 4}},
                      {{"label": "W5", "position": [-3, 2, 30], "set": 5}}]}}],
          "sections": [],
          "jumpers": [{{"id": "J", "cable": "acsr-drake-26-7", "length": {length},
            "temperature": 10.0,
            "from": {{"structure": "T2", "set": 5}}, "to": {{"structure": "T2", "set": 4}}}}]}}"#
    );
    let line = Line::from_json(&json).unwrap_or_else(|e| panic!("{e}: {json}"));
    line.validate().unwrap_or_else(|e| panic!("{e}: {json}"));
    line
}

fn weather() -> Vec<WeatherCase> {
    let text = "[[case]]\nname = \"still\"\ntemperature = \"10 °C\"\n\n\
                [[case]]\nname = \"cold\"\ntemperature = \"-20 °C\"\n";
    ohl_weather::WeatherCases::parse(text).unwrap().cases
}

fn loads(line: &Line, cases: &[&str]) -> Vec<CaseLoads> {
    let cases: Vec<LoadCase> = cases.iter().map(|c| LoadCase::from_weather(c)).collect();
    let budget = crate::default_budget();
    let r = crate::structure_loads(line, &library(), &weather(), &cases, &budget).unwrap();
    for c in &r {
        assert!(c.failed.is_empty(), "{:?}", c.failed);
    }
    r
}

/// The note, once in every case of `r` and the same in all.
fn said(r: &[CaseLoads]) -> Option<String> {
    let of =
        |c: &CaseLoads| -> Vec<String> { c.notes.iter().filter(|n| is_note(n)).cloned().collect() };
    let first = of(&r[0]);
    assert!(first.len() <= 1, "{first:?}");
    assert!(r.iter().all(|c| of(c) == first));
    first.into_iter().next()
}

/// How far the force at `point` is off with the estimate, N.
fn missing(line: &Line, point: &str) -> f64 {
    let at = |how| {
        let mut line = line.clone();
        line.solver.jumper_loads = how;
        let r = loads(&line, &["still"]);
        let at = r[0].loads.iter().filter(|l| l.point == point);
        at.fold([0.0; 3], |f, l| [0, 1, 2].map(|k| f[k] + l.force[k]))
    };
    let (own, estimate) = (at(JumperLoads::Pull), at(JumperLoads::Estimate));
    (0..3)
        .map(|k| (own[k] - estimate[k]).powi(2))
        .sum::<f64>()
        .sqrt()
}

/// Jumpers between ends 3.354 m apart: 3.35 m of wire (taut), 3.36 m (nearly)
/// and 3.6 m (slack). All are named; the first two with the force that is
/// missing, the taut one's as by hand (T = EA (c − L)/L), both as the loads with
/// the own pull have it.
#[test]
fn a_taut_and_a_nearly_taut_jumper_are_named_with_their_size() {
    let c: f64 = 3.0_f64.hypot(1.5);
    let library = library();
    let cable = library.get("acsr-drake-26-7").unwrap();
    let by_hand = cable.axial_stiffness().si() * (c - 3.35) / 3.35;
    for (length, by_hand) in [(3.35, Some(by_hand)), (3.36, None)] {
        let line = line(length, false);
        let r = loads(&line, &["still"]);
        let note = said(&r).unwrap();
        for words in ["NOT ON THE SAFE SIDE", "Left out: ", "Unsafe: ", "Safe: "] {
            assert!(note.contains(words), "{words}: {note}");
        }
        assert!(note.contains("\"The jumper's own pull\""), "{note}");
        let size = r[0].own_pull.sizes[&("T2".to_owned(), "J".to_owned())].clone();
        let words = format!("J: {:.1} kN", size.missing / 1e3);
        assert!(note.contains(&words), "{note}");
        // (Its short line reads the numbers from these words.)
        let short = ohl_document::notes::short(&note);
        let begins = "Jumper pull missing in the loads: 1 jumper, up to ";
        assert!(short.starts_with(begins), "{short}");
        let real = missing(&line, "W5").max(missing(&line, "A4"));
        if let Some(t) = by_hand {
            assert!((size.missing / t - 1.0).abs() < 0.01, "{size:?} {t}");
        }
        assert!((size.missing / real - 1.0).abs() < 1e-3, "{size:?} {real}");
    }
    // Slack: named without a size, less than 1 kN is missing.
    let line = line(3.6, false);
    let note = said(&loads(&line, &["still"])).unwrap();
    assert!(note.ends_with("Calculation options). J"), "{note}");
    let real = missing(&line, "W5");
    assert!((100.0..SAID_FROM).contains(&real), "{real}");
}

/// No size, but why: 3.34 m of wire, which would pull 146 kN by hand where it
/// holds 139 kN, and 3 m (thousands of kN); a wire typed a thousand times too
/// long; one that does not solve. In the first case each is so in.
#[test]
fn a_jumper_that_is_no_real_wire_is_named_without_a_size() {
    let of = |line: &Line| {
        let mut size = OwnPull::default();
        for w in weather() {
            size.add(line, &library(), &w, &w.name, std::iter::empty());
        }
        assert!(size.sizes.is_empty(), "{size:?}");
        let said = note(line, &size, &|_| true).unwrap();
        assert!(said.contains("Without a size: J (in \"still\": "), "{said}");
        assert!(!said.contains("Also: "), "{said}");
        assert!(note(line, &size, &|s| s != "T2").is_none());
        said
    };
    for length in [3.34, 3.0] {
        let said = of(&line(length, false));
        assert!(said.contains("rated strength, 139 kN"), "{said}");
        let short = ohl_document::notes::short(&said);
        assert!(
            short.ends_with("1 jumper; 1 more than its wire holds"),
            "{short}"
        );
    }
    let said = of(&line(3000.0, false));
    assert!(said.contains("No real wire does"), "{said}");
    // Its ends above each other.
    let mut above = line(3.36, false);
    above.structures[0].wires[1].position = [0.0, 2.0, 31.0];
    let said = of(&above);
    assert!(said.contains("less than 0.1 m apart"), "{said}");
}

/// Shorter when cold: the size of the worst case, in the words of every one;
/// said again over the cases together where each was computed alone.
#[test]
fn every_case_says_the_largest_of_all() {
    let line = line(3.36, false);
    let together = loads(&line, &["still", "cold"]);
    let note = said(&together).unwrap();
    assert!(note.contains("cold\")"), "{note}");
    let mut alone = loads(&line, &["still"]);
    alone.extend(loads(&line, &["cold"]));
    assert_ne!(alone[0].notes, alone[1].notes);
    say(&line, alone.iter_mut());
    assert_eq!(said(&alone).unwrap(), note);
}

/// Nothing is missing with the own pull, of a riser, of a rigid jumper, and at
/// a post that turns with its jumpers.
#[test]
fn a_jumper_with_its_own_pull_is_not_named() {
    let named = |line: &Line| note(line, &OwnPull::default(), &|_| true);
    let own = line(3.36, false);
    assert!(named(&own).is_some());
    let mut other = own.clone();
    other.solver.jumper_loads = JumperLoads::Pull;
    assert_eq!(named(&other), None);
    assert_eq!(said(&loads(&other, &["still"])), None);
    let mut other = own.clone();
    other.jumpers[0].rigid = true;
    assert_eq!(named(&other), None);
    let mut other = own.clone();
    (other.jumpers[0].length, other.jumpers[0].tension) = (None, Some(500.0));
    assert_eq!(named(&other), None);
    assert_eq!(note(&own, &OwnPull::default(), &|s| s == "T9"), None);
    // On a turning post: at its other end too.
    let turning = line(3.6, true);
    assert!(estimated(&turning, &|_| true).is_empty());
    assert_eq!(said(&loads(&turning, &["still"])), None);
    let fixed = estimated(&own, &|_| true);
    assert_eq!(fixed[0].2.len(), 2);
}

/// A jumper of `length` m between the clamps of two sections at T2, 4 m apart:
/// fixed to it, or `hanging` on strain strings.
fn between(hanging: bool, length: f64) -> Line {
    let string = |k: usize, x: f64, top: f64| {
        format!(
            r#"{{"label": "S{k}", "top": "A{k}", "wire": "W{k}", "weight": 400,
                "wind_area": 0.5, "stiffness": 5e7, "strain": true, "length": {}}}"#,
            (top - x).abs()
        )
    };
    let strings = if hanging {
        format!("{}, {}", string(2, -2.0, -0.5), string(3, 2.0, 0.5))
    } else {
        String::new()
    };
    let end = |id: &str, x: f64, set: u32| {
        format!(
            r#"{{"id": "{id}", "position": [{x}, 0, 0], "orientation_deg": -90,
                "wires": [{{"label": "W1", "position": [{x}, 0, 30], "set": {set}}}]}}"#
        )
    };
    let section = |id: &str, a: (&str, u32), b: (&str, u32)| {
        format!(
            r#"{{"id": "{id}", "cable": "acsr-drake-26-7", "bundle": 1,
                "points": [{{"structure": "{}", "set": {}}}, {{"structure": "{}", "set": {}}}],
                "stringing": {{"kind": "tension", "horizontal_tension": 20000.0,
                               "temperature": 10.0}}}}"#,
            a.0, a.1, b.0, b.1
        )
    };
    let json = format!(
        r#"{{"format": "ohl-line", "version": 17, "name": "between", "crs": "local",
          "structures": [{}, {{"id": "T2", "position": [0, 0, 0], "orientation_deg": -90,
            "points": [{{"label": "A2", "position": [-0.5, 0, 30]}},
                       {{"label": "A3", "position": [0.5, 0, 30]}}],
            "strings": [{strings}],
            "wires": [{{"label": "W2", "position": [-2, 0, 30], "set": 2}},
                      {{"label": "W3", "position": [2, 0, 30], "set": 3}}]}}, {}],
          "sections": [{}, {}],
          "jumpers": [{{"id": "J", "cable": "acsr-drake-26-7", "length": {length},
            "temperature": 10.0,
            "from": {{"structure": "T2", "set": 2}},
            "to": {{"structure": "T2", "set": 3}}}}]}}"#,
        end("T1", -300.0, 1),
        end("T3", 300.0, 1),
        section("A", ("T1", 1), ("T2", 2)),
        section("B", ("T2", 3), ("T3", 1)),
    );
    let line = Line::from_json(&json).unwrap_or_else(|e| panic!("{e}: {json}"));
    line.validate().unwrap_or_else(|e| panic!("{e}: {json}"));
    line
}

/// On a section's clamp: named where that is fixed; where it hangs on strings
/// only a nearly taut jumper is, and a taut one, whose pull the clamps have,
/// is not.
#[test]
fn a_jumper_between_sections_is_named_where_its_pull_is_missing() {
    let made = |hanging, length| said(&loads(&between(hanging, length), &["still"]));
    // Hanging: an ordinary jumper is named by the other note alone.
    assert_eq!(made(true, 6.0), None);
    // The strings are drawn hanging down, the ends 1 m apart: those of the
    // solved line, 3.98 m apart, say how taut it is.
    let near = made(true, 3.9991).unwrap();
    assert!(
        near.contains("Missing at an end") && near.contains("J: "),
        "{near}"
    );
    assert_eq!(made(true, 3.96), None);
    // Fixed to the structure: always named, a taut one without a size.
    let slack = made(false, 6.0).unwrap();
    assert!(slack.ends_with(". J"), "{slack}");
    let near = made(false, 4.002).unwrap();
    assert!(
        near.contains("Missing at an end") && near.contains("J: "),
        "{near}"
    );
}

/// A taut jumper from a section's clamp to a point fixed to the structure where
/// none ends. Its pull is at both ends or at neither: what it puts on the
/// structure in all is its weight. Alone, the sections are solved without it:
/// named with its size. Beside one taut between two sections' clamps they are
/// solved with the pull of both: not named.
#[test]
fn a_taut_jumper_pulls_at_both_ends_or_at_neither() {
    let library = library();
    let weight = library.get("acsr-drake-26-7").unwrap().weight().si();
    let all = |line: &Line| {
        let r = loads(line, &["still"]);
        let on = r[0].loads.iter().filter(|l| l.structure == "T2");
        on.fold([0.0; 3], |a, l| [0, 1, 2].map(|k| a[k] + l.force[k]))
    };
    let mut alone = between(false, 3.99);
    alone.sections.truncate(1);
    let mut beside = between(false, 3.99);
    beside.structures[1].wires.push(ohl_line::WirePoint {
        description: Default::default(),
        label: "W4".into(),
        position: [-2.0, 4.0, 30.0],
        set: Some(4),
        weight: 0.0,
    });
    let mut second = beside.jumpers[0].clone();
    second.id = "K".into();
    second.to = JumperEnd::Wire(SectionPoint::new("T2", 4));
    beside.jumpers.push(second);
    for line in [&alone, &beside] {
        line.validate().unwrap();
        let mut bare = line.clone();
        bare.jumpers.clear();
        let (with, without) = (all(line), all(&bare));
        let more = [0, 1, 2].map(|k| with[k] - without[k]);
        let down = weight * 3.99 * line.jumpers.len() as f64;
        assert!(more[0].abs() < 2.0 && more[1].abs() < 2.0, "{more:?}");
        assert!((more[2] + down).abs() < 1.0, "{more:?} {down}");
    }
    let note = said(&loads(&alone, &["still"])).unwrap();
    assert!(
        note.contains("J: ") && note.contains(" kN (3.990 m"),
        "{note}"
    );
    let r = loads(&beside, &["still"]);
    assert!(r[0].own_pull.sizes.is_empty(), "{:?}", r[0].own_pull);
}

/// A jumper between two routes of different parameters: the larger size of the
/// two sets, whichever route has it; of the set alone that takes the estimate.
#[test]
fn a_jumper_between_two_routes_has_the_larger_size() {
    let mut line = between(false, 4.002);
    let w = &weather()[0];
    let size = |line: &Line| {
        let shapes = ohl_line::solve::solve_line(line, &library(), w);
        let shapes: Vec<SectionShape> = shapes.into_iter().map(Result::unwrap).collect();
        let mut size = OwnPull::default();
        size.add(line, &library(), w, "still", shapes.iter());
        size.sizes.into_values().next().map(|s| s.missing)
    };
    if line.routes.is_empty() {
        line.routes.push(ohl_line::Route::new("main", "main"));
    }
    let mut other = line.routes[0].clone();
    other.id = "branch".into();
    line.routes.truncate(1);
    line.routes.push(other);
    let ids: Vec<String> = line.routes.iter().map(|r| r.id.clone()).collect();
    for (k, on) in [&ids[..1], &ids[..], &ids[1..]].into_iter().enumerate() {
        line.structures[k].routes = on.to_vec();
    }
    let mut stiff = line.parameters();
    stiff.defaults.jumper_stiffness_factor *= 0.2;
    let own = line.parameters();
    let (a, b) = (
        size(&line.with_parameters(&own)).unwrap(),
        size(&line.with_parameters(&stiff)).unwrap(),
    );
    assert!((a / b - 1.0).abs() > 0.1, "{a} {b}");
    for k in 0..2 {
        let mut line = line.clone();
        line.routes[k].parameters = Some(stiff.clone());
        assert_eq!(line.parameter_sets().sets.len(), 2);
        let both = size(&line).unwrap();
        assert!((both / a.max(b) - 1.0).abs() < 1e-3, "{both}: {a} {b}");
        let r = loads(&line, &["still"]);
        let most = (r[0].own_pull.sizes.values()).map(|s| s.missing);
        assert!((most.fold(0.0, f64::max) / both - 1.0).abs() < 1e-3);
        // The other route takes the jumpers' own pull.
        let mut pull = line.parameters();
        pull.solver.jumper_loads = JumperLoads::Pull;
        line.routes[1 - k].parameters = Some(pull);
        let one = size(&line).unwrap();
        assert!((one / b - 1.0).abs() < 1e-3, "{one}: {b}");
    }
}
