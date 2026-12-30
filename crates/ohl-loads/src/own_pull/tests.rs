// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The jumpers named, those not, and the loads where a jumper ends at what
//! cannot give way: its own pull. Every line here is INVENTED.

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

/// The force at each point of T2 in the case `still`, N.
fn on_t2(line: &Line) -> BTreeMap<String, [f64; 3]> {
    let r = loads(line, &["still"]);
    let mut out: BTreeMap<String, [f64; 3]> = BTreeMap::new();
    for l in r[0].loads.iter().filter(|l| l.structure == "T2") {
        let f = out.entry(l.point.clone()).or_default();
        (0..3).for_each(|k| f[k] += l.force[k]);
    }
    out
}

fn with(line: &Line, how: JumperLoads) -> Line {
    let mut line = line.clone();
    line.solver.jumper_loads = how;
    line
}

fn norm(f: [f64; 3]) -> f64 {
    f.iter().map(|x| x * x).sum::<f64>().sqrt()
}

fn sum(of: &BTreeMap<String, [f64; 3]>) -> [f64; 3] {
    of.values()
        .fold([0.0; 3], |a, f| [0, 1, 2].map(|k| a[k] + f[k]))
}

/// A jumper from a point fixed to the structure to a post's top, 3.354 m apart,
/// taut (3.35 m), nearly (3.36 m) and slack: its own pull at both with either
/// option, the taut one's as by hand (T = EA (c − L)/L); nothing to name, and
/// what it puts on the structure in all is its weight.
#[test]
fn where_no_section_ends_the_loads_have_the_own_pull() {
    let c: f64 = 3.0_f64.hypot(1.5);
    let library = library();
    let cable = library.get("acsr-drake-26-7").unwrap();
    for (length, more_than) in [(3.35, 40e3), (3.36, 20e3), (3.6, 100.0)] {
        let line = line(length, false);
        let on = on_t2(&line);
        let own = on_t2(&with(&line, JumperLoads::Pull));
        assert_eq!(said(&loads(&line, &["still"])), None);
        for (point, f) in &on {
            for k in 0..3 {
                assert!((f[k] - own[point][k]).abs() < 0.01, "{point}: {f:?}");
            }
        }
        assert!(norm(on["W5"]) > more_than, "{length}: {on:?}");
        if length < c {
            let t = cable.axial_stiffness().si() * (c - length) / length;
            assert!((norm(on["W5"]) / t - 1.0).abs() < 0.01, "{on:?} {t}");
        }
        // (The post weighs 300 N.)
        let (all, weight) = (sum(&on), cable.weight().si() * length + 300.0);
        assert!(all[0].abs() < 1.0 && all[1].abs() < 1.0, "{all:?}");
        assert!((all[2] + weight).abs() < 1.0, "{all:?} {weight}");
    }
}

/// Between two sections' clamps fixed to the structure, and from one of them to
/// a post: what the jumper pulls there cancels over the structure, which has
/// its weight, and is what the own pull puts there.
#[test]
fn on_a_sections_fixed_clamp_the_loads_have_the_own_pull() {
    let library = library();
    let cable = library.get("acsr-drake-26-7").unwrap();
    for length in [3.999, 4.002, 6.0] {
        let line = between(false, length);
        let mut bare = line.clone();
        bare.jumpers.clear();
        let (on, without) = (on_t2(&line), on_t2(&bare));
        let own = on_t2(&with(&line, JumperLoads::Pull));
        for (point, f) in &on {
            for k in 0..3 {
                // (The sections' passes end at 0.5 N or 1e-4 of the pull.)
                let off = (f[k] - own[point][k]).abs();
                assert!(off < 1.0 + 1e-3 * norm(*f), "{point}: {f:?} {own:?}");
            }
        }
        if length < 5.0 {
            // (3.999 m: 8.7 kN by hand, EA (c − L)/L.)
            let pull = [0, 1, 2].map(|k| on["W2"][k] - without["W2"][k]);
            assert!(norm(pull) > 8e3, "{length}: {pull:?}");
        }
        let (a, b) = (sum(&on), sum(&without));
        let more = [0, 1, 2].map(|k| a[k] - b[k]);
        let weight = cable.weight().si() * length;
        assert!(more[0].abs() < 1.0 && more[1].abs() < 1.0, "{more:?}");
        assert!((more[2] + weight).abs() < 1.0, "{more:?} {weight}");
        assert_eq!(said(&loads(&line, &["still"])), None);
    }
}

/// One of two jumpers on a section's fixed clamp does not solve: it keeps its
/// estimate there and is named; the other has its own pull all the same.
#[test]
fn a_fixed_clamp_with_a_jumper_that_does_not_solve_keeps_its_estimate() {
    let mut line = between(false, 4.002);
    let alone = on_t2(&line);
    let mut above = line.jumpers[0].clone();
    above.id = "V".into();
    above.to = JumperEnd::Wire(SectionPoint::new("T2", 4));
    line.structures[1].wires.push(ohl_line::WirePoint {
        description: Default::default(),
        label: "W4".into(),
        position: [-2.0, 0.0, 32.0],
        set: Some(4),
        weight: 0.0,
    });
    line.jumpers.push(above);
    let cases = [LoadCase::from_weather("still")];
    let budget = crate::default_budget();
    let r = crate::structure_loads(&line, &library(), &weather(), &cases, &budget).unwrap();
    assert!(!r[0].failed.is_empty());
    let note = said(&r).unwrap();
    assert!(!note.contains("Missing at an end"), "{note}");
    assert!(note.contains("Without a size: V (in \""), "{note}");
    let at = |point: &str| {
        let of = r[0].loads.iter().find(|l| l.point == point).unwrap();
        of.force
    };
    // (Half its weight is estimated.)
    let half = library().get("acsr-drake-26-7").unwrap().weight().si() * 4.002 / 2.0;
    let more = [0, 1, 2].map(|k| at("W2")[k] - alone["W2"][k]);
    assert!((more[2] + half).abs() < 1.0, "{more:?} {half}");
    assert!(more[0].abs() < 1.0, "{more:?}");
    let same = [0, 1, 2].map(|k| at("W3")[k] - alone["W3"][k]);
    assert!(norm(same) < 1.0, "{same:?}");
}

/// No real wire: 3.34 m of it, which would pull 146 kN by hand where it holds
/// 139 kN, and 3 m (thousands of kN); one typed a thousand times too long. The
/// loads have what it pulls, and why it is none is said, in the first case it
/// is so in. One that does not solve is in no load: missing.
#[test]
fn a_jumper_that_is_no_real_wire_is_named_with_why() {
    let of = |line: &Line| {
        let mut size = OwnPull::default();
        for w in weather() {
            size.add(line, &library(), &w, &w.name, std::iter::empty());
        }
        assert!(size.sizes.is_empty(), "{size:?}");
        let [said] = &notes(line, &size, Of::Loads, &|_| true)[..] else {
            panic!("one note");
        };
        let said = said.clone();
        assert!(
            is_note(&said) && said.contains("J (in \"still\": "),
            "{said}"
        );
        assert!(notes(line, &size, Of::Loads, &|s| s != "T2").is_empty());
        said
    };
    for length in [3.34, 3.0] {
        let said = of(&line(length, false));
        assert!(said.contains("rated strength, 139 kN"), "{said}");
        assert!(said.starts_with(BEYOND), "{said}");
        let short = ohl_document::notes::short(&said);
        assert_eq!(short, "Jumper pull in the loads that no wire holds");
    }
    let said = of(&line(3000.0, false));
    assert!(said.contains("No real wire does"), "{said}");
    assert!(said.starts_with(BEYOND), "{said}");
    // Its ends above each other.
    let mut above = line(3.36, false);
    above.structures[0].wires[1].position = [0.0, 2.0, 31.0];
    let said = of(&above);
    assert!(said.contains("less than 0.1 m apart"), "{said}");
    for words in ["NOT ON THE SAFE SIDE", "Left out: ", "Unsafe: ", "Safe: "] {
        assert!(said.contains(words), "{words}: {said}");
    }
}

/// Shorter when cold: the size of the worst case, in the words of every one;
/// said again over the cases together where each was computed alone.
#[test]
fn every_case_says_the_largest_of_all() {
    let line = between(true, 3.9991);
    let together = loads(&line, &["still", "cold"]);
    let note = said(&together).unwrap();
    assert!(note.contains("cold\")"), "{note}");
    // (Its short line reads the numbers from these words.)
    let short = ohl_document::notes::short(&note);
    let begins = "Jumper pull missing in the loads: 1 jumper, up to ";
    assert!(short.starts_with(begins), "{short}");
    let mut alone = loads(&line, &["still"]);
    alone.extend(loads(&line, &["cold"]));
    assert_ne!(alone[0].notes, alone[1].notes);
    say(&line, alone.iter_mut());
    assert_eq!(said(&alone).unwrap(), note);
}

/// Nothing is missing with the own pull, of a riser and of a rigid jumper; a
/// post that turns with its jumpers has it.
#[test]
fn a_jumper_with_its_own_pull_is_not_named() {
    let named = |line: &Line| said(&loads(line, &["still"]));
    let own = between(true, 3.9991);
    assert!(named(&own).is_some());
    assert_eq!(named(&with(&own, JumperLoads::Pull)), None);
    let mut rigid = own.clone();
    rigid.jumpers[0].rigid = true;
    assert!(estimated(&rigid, &|_| true).is_empty());
    let mut riser = own.clone();
    (riser.jumpers[0].length, riser.jumpers[0].tension) = (None, Some(500.0));
    assert!(estimated(&riser, &|_| true).is_empty());
    assert!(estimated(&line(3.6, true), &|_| true).is_empty());
    let fixed = line(3.36, false);
    let fixed = estimated(&fixed, &|_| true);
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

/// On a section's clamp that hangs on strings a nearly taut jumper is named, and
/// a taut one, whose pull the clamps have, is not.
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
}

/// A taut jumper from a section's strain string to a point where no section ends:
/// its own pull is in the loads at both, and cancels over the structure. The
/// string itself is solved without it: named for the string check alone.
#[test]
fn a_taut_jumper_with_one_end_on_a_string_is_named_for_the_string() {
    let mut line = between(true, 3.9);
    line.structures[1].wires.push(ohl_line::WirePoint {
        description: Default::default(),
        label: "W4".into(),
        position: [2.0, 0.0, 30.0],
        set: Some(4),
        weight: 0.0,
    });
    line.jumpers[0].to = JumperEnd::Wire(SectionPoint::new("T2", 4));
    let shapes = ohl_line::solve::solve_line(&line, &library(), &weather()[0]);
    let shapes: Vec<SectionShape> = shapes.into_iter().map(Result::unwrap).collect();
    let clamp = shapes[0].clamps[1];
    // 2 mm shorter than its ends are apart.
    let apart = (2.0 - clamp[0]).hypot(clamp[1]).hypot(clamp[2] - 30.0);
    line.jumpers[0].length = Some(apart - 0.002);
    let mut bare = line.clone();
    bare.jumpers.clear();
    let r = loads(&line, &["still"]);
    assert_eq!(said(&r), None);
    let sizes = &r[0].own_pull;
    let [note] = &notes(&line, sizes, Of::Strings, &|_| true)[..] else {
        panic!("one note");
    };
    assert!(
        note.contains("Missing at an end") && note.contains("J: "),
        "{note}"
    );
    let size = sizes.sizes.values().next().unwrap();
    assert!(size.missing > 10e3, "{size:?}");
    let (on, without) = (on_t2(&line), on_t2(&bare));
    assert!((norm(on["W4"]) / size.missing - 1.0).abs() < 0.02, "{on:?}");
    let (a, b) = (sum(&on), sum(&without));
    let more = [0, 1, 2].map(|k| a[k] - b[k]);
    let weight = library().get("acsr-drake-26-7").unwrap().weight().si() * apart;
    // (Along the line a few N of the conductor's 20 kN: its strain string hangs
    // a little lower with the jumper on it.)
    assert!(more[0].abs() < 5.0 && more[1].abs() < 1.0, "{more:?}");
    assert!((more[2] + weight).abs() < 1.0, "{more:?} {weight}");
}

/// A jumper between two routes of different parameters: the larger size of the
/// two sets, whichever route has it; of the set alone that takes the estimate.
#[test]
fn a_jumper_between_two_routes_has_the_larger_size() {
    let mut line = between(true, 3.9991);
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
    stiff.defaults.jumper_stiffness_factor *= 0.6;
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
        // The other route takes the jumpers' own pull: the size is that of the
        // set that takes the estimate, less for the strings of the other giving
        // way to the pull.
        let mut pull = line.parameters();
        pull.solver.jumper_loads = JumperLoads::Pull;
        line.routes[1 - k].parameters = Some(pull);
        let one = size(&line).unwrap();
        assert!(one > 0.5 * b && one < b * 1.001, "{one}: {b}");
    }
}
