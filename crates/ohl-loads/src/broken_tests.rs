// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The broken-wire load cases (roadmap O9) and the local winds in the
//! structure loads (roadmap O15).

use std::path::Path;

use super::*;

fn library() -> ohl_cables::Library {
    ohl_cables::Library::load(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../libraries/cables"))
        .unwrap()
}

/// Three level 300 m spans, a suspension string at T2 and T3 (3 m,
/// 800 N), the dead-end wire points fixed at T1 and T4; strung at 28 kN
/// at 15 °C. INVENTED.
fn three_spans() -> Line {
    Line::from_json(
        r#"{
  "format": "ohl-line", "version": 6, "name": "three spans", "crs": "local",
  "structures": [
    {"id": "T1", "position": [0, 0, 0], "orientation_deg": -90,
     "wires": [{"label": "W1", "position": [0, 0, 27], "set": 1}]},
    {"id": "T2", "position": [300, 0, 0], "orientation_deg": -90,
     "points": [{"label": "A1", "position": [300, 0, 30]}],
     "strings": [{"label": "S1", "top": "A1", "wire": "W1", "length": 3.0,
                  "weight": 800.0, "stiffness": 5e7}],
     "wires": [{"label": "W1", "position": [300, 0, 27], "set": 1}]},
    {"id": "T3", "position": [600, 0, 0], "orientation_deg": -90,
     "points": [{"label": "A1", "position": [600, 0, 30]}],
     "strings": [{"label": "S1", "top": "A1", "wire": "W1", "length": 3.0,
                  "weight": 800.0, "stiffness": 5e7}],
     "wires": [{"label": "W1", "position": [600, 0, 27], "set": 1}]},
    {"id": "T4", "position": [900, 0, 0], "orientation_deg": -90,
     "wires": [{"label": "W1", "position": [900, 0, 27], "set": 1}]}
  ],
  "sections": [{"id": "S", "cable": "acsr-drake-26-7", "bundle": 1,
    "points": [{"structure": "T1", "set": 1}, {"structure": "T2", "set": 1},
               {"structure": "T3", "set": 1}, {"structure": "T4", "set": 1}],
    "stringing": {"kind": "tension", "horizontal_tension": 20000.0, "temperature": 15.0}}]
}"#,
    )
    .unwrap()
}

fn weather() -> Vec<WeatherCase> {
    ohl_weather::WeatherCases::parse(
        "[[case]]\nname = \"calm\"\ntemperature = \"10 °C\"\n\
         [[case]]\nname = \"wind\"\ntemperature = \"10 °C\"\nwind_pressure = \"500 Pa\"\n",
    )
    .unwrap()
    .cases
}

fn at<'a>(c: &'a CaseLoads, structure: &str) -> &'a AttachmentLoad {
    c.loads
        .iter()
        .find(|l| l.structure == structure && !l.point.is_empty())
        .unwrap_or_else(|| panic!("no load at {structure}"))
}

/// `[case.broken]`: read (a span from 1, or "every"; a set), checked,
/// written at version 3 only when a case has one.
#[test]
fn broken_wires_are_read_and_checked() {
    let text = "format = \"ohl-load-cases\"\nversion = 3\n[[case]]\nname = \"b\"\nweather = \"w\"\n\
                [case.broken]\nsection = \"S3\"\nspan = 2\nset = 1\n\
                [[case]]\nname = \"e\"\nweather = \"w\"\n\
                [case.broken]\nsection = \"S3\"\nspan = \"every\"\n";
    let c = LoadCases::parse(text).unwrap();
    let b = c.cases[0].broken.as_ref().unwrap();
    assert_eq!(
        (b.section.as_str(), b.span, b.set),
        ("S3", BrokenSpan::One(2), Some(1))
    );
    assert_eq!(b.describe(), "S3 span 2 set 1 broken");
    let e = c.cases[1].broken.as_ref().unwrap();
    assert_eq!(e.span, BrokenSpan::Every);
    assert_eq!(e.describe(), "S3 every span broken, one at a time");
    assert_eq!(c.written_version(), 3);
    // Version 2 files read as before; version 3 is refused by version 2
    // programs ("newer").
    for bad in [
        "[[case]]\nname = \"a\"\nweather = \"w\"\n[case.broken]\nsection = \"S\"\nspan = 0\n",
        "[[case]]\nname = \"a\"\nweather = \"w\"\n[case.broken]\nsection = \"S\"\nspan = \"all\"\n",
        "[[case]]\nname = \"a\"\nweather = \"w\"\n[case.broken]\nsection = \"\"\nspan = 1\n",
        "[[case]]\nname = \"a\"\nweather = \"w\"\n[case.broken]\nsection = \"S\"\n",
        "[[case]]\nname = \"a\"\nweather = \"w\"\n[case.broken]\nsection = \"S\"\nspan = 1\nphase = 2\n",
        "version = 9\n[[case]]\nname = \"a\"\nweather = \"w\"\n",
    ] {
        assert!(LoadCases::parse(bad).is_err(), "{bad}");
    }
    // Against the line: the section, the span and the set.
    let line = three_spans();
    let wire = |span: BrokenSpan, set: Option<u32>| BrokenWire {
        section: "S".into(),
        span,
        set,
        subconductors: None,
    };
    assert_eq!(wire(BrokenSpan::One(2), Some(1)).spans(&line), Ok(vec![1]));
    assert_eq!(
        wire(BrokenSpan::Every, None).spans(&line),
        Ok(vec![0, 1, 2])
    );
    assert!(wire(BrokenSpan::One(4), None).spans(&line).is_err());
    assert!(wire(BrokenSpan::One(1), Some(2)).spans(&line).is_err());
    let none = BrokenWire {
        section: "X".into(),
        ..wire(BrokenSpan::One(1), None)
    };
    assert!(none.spans(&line).unwrap_err().contains("no section X"));
}

/// A wire broken in span 2: T2's string swings back, T3's ahead; each
/// structure takes the pull of the span left on its side along the line,
/// unbalanced (the intact case's balance at both is nearly 0); T1 and T4
/// as their remaining span pulls. In "every" span, each component's
/// largest with the span giving it. A section not in the line fails the
/// case.
#[test]
fn a_broken_wire_gives_the_unbalanced_longitudinal_loads() {
    let line = three_spans();
    let lib = library();
    let weather = weather();
    let budget = default_budget();
    let whole = LoadCase::from_weather("calm");
    let mut broken = LoadCase {
        name: "broken".into(),
        longitudinal: 1.5,
        broken: Some(BrokenWire {
            section: "S".into(),
            span: BrokenSpan::One(2),
            set: Some(1),
            subconductors: None,
        }),
        ..LoadCase::from_weather("calm")
    };
    let mut every = broken.clone();
    every.name = "every".into();
    every.broken.as_mut().unwrap().span = BrokenSpan::Every;
    let r = structure_loads(
        &line,
        &lib,
        &weather,
        &[whole, broken.clone(), every],
        &budget,
    )
    .unwrap();
    for c in &r {
        assert!(c.failed.is_empty(), "{}: {:?}", c.case.name, c.failed);
    }
    let (w, b, e) = (&r[0], &r[1], &r[2]);
    // Whole: balanced along the line at T2 and T3.
    assert!(at(w, "T2").local[1].abs() < 1.0, "{:?}", at(w, "T2").local);
    // Broken in span 2: T2 pulled back (towards T1: −ahead), T3 ahead.
    let (t2, t3) = (at(b, "T2"), at(b, "T3"));
    assert!(t2.local[1] < -1000.0, "{:?}", t2.local);
    assert!(t3.local[1] > 1000.0, "{:?}", t3.local);
    assert!((t2.local[1] + t3.local[1]).abs() < 1e-3 * t3.local[1]);
    assert!((t2.factored[1] - 1.5 * t2.local[1]).abs() < 1e-6);
    assert_eq!(t2.broken_span, Some([2, 2, 2]));
    // T1 still pulled ahead by span 1 (less than whole: the clamp at T2
    // came closer); the loads at T1 and T2 along the line balance.
    let t1 = at(b, "T1");
    assert!(t1.local[1] > 1000.0 && t1.local[1] < at(w, "T1").local[1]);
    assert!(
        (t1.local[1] + t2.local[1]).abs() < 1.0,
        "{} {}",
        t1.local[1],
        t2.local[1]
    );
    // Every span: at T2 the largest pull along the line is a break next
    // to it (span 1 or 2), and its vertical is one of the spans' too.
    let te = at(e, "T2");
    let [_, along, _] = te.broken_span.unwrap();
    assert!(along == 1 || along == 2, "{along}");
    assert!(te.factored[1].abs() >= t2.factored[1].abs() - 1e-6);
    // The CSV says which span.
    let csv = to_csv(&r);
    assert!(csv.lines().next().unwrap().contains(",broken_span,"));
    assert!(
        csv.lines()
            .any(|l| l.starts_with("broken,T2,") && l.ends_with(",2 2 2,0.0,0.0,0.0"))
    );
    assert!(
        csv.lines()
            .any(|l| l.starts_with("calm,T2,") || l.starts_with("weather: calm,T2,"))
    );
    // A section not in the line fails the case.
    broken.broken.as_mut().unwrap().section = "X".into();
    let err = structure_loads(&line, &lib, &weather, &[broken], &budget).unwrap_err();
    assert!(err.contains("no section X"), "{err}");
}

/// Local winds in the structure loads: a factor on a span changes the
/// wind its structures take across the line by the wind span it adds.
#[test]
fn local_winds_change_the_loads_across_the_line() {
    let mut line = three_spans();
    let lib = library();
    let weather = weather();
    let budget = default_budget();
    let case = [LoadCase::from_weather("wind")];
    let base = structure_loads(&line, &lib, &weather, &case, &budget).unwrap();
    line.sections[0].set_wind_factor(1, 1, 1.5);
    let more = structure_loads(&line, &lib, &weather, &case, &budget).unwrap();
    let across = |r: &[CaseLoads], s: &str| at(&r[0], s).local[0].abs();
    // T2 and T3 take half of span 2 each: about a quarter more.
    for s in ["T2", "T3"] {
        let ratio = across(&more, s) / across(&base, s);
        assert!(ratio > 1.15 && ratio < 1.35, "{s}: {ratio}");
    }
    // T1 and T4 only see span 1 and 3 (and the swing of the strings).
    for s in ["T1", "T4"] {
        let ratio = across(&more, s) / across(&base, s);
        assert!((ratio - 1.0).abs() < 0.05, "{s}: {ratio}");
    }
}

/// The physics review's worked example (2026-10-26): break 1 gives
/// (L, V) = (+10, 1) kN at a point, break 2 (−9, 5) kN. The envelope
/// keeps (+10, 5): each component's largest, right for the
/// allowable-loads check (each component on its own) but not a bound of
/// a member force combining them — for L − V the envelope gives 5 kN,
/// break 2 alone −14 kN. So the case keeps each break apart
/// ([`CaseLoads::broken_each`]) for the finite-element and pole checks.
#[test]
fn the_envelope_of_the_breaks_is_no_bound_of_a_combination() {
    let line = three_spans();
    let load = |span: usize, l: f64, v: f64| AttachmentLoad {
        structure: "T2".into(),
        point: "A1".into(),
        label: "A1".into(),
        sets: vec![1],
        sections: vec!["S".into()],
        at: [300.0, 0.0, 30.0],
        force: [0.0; 3],
        local: [0.0, l, v],
        factored: [0.0, l, v],
        broken_span: Some([span; 3]),
        pull_back: [0.0; 2],
        pull_ahead: [0.0; 2],
        pulls_by_set: Vec::new(),
        span_verticals: Vec::new(),
        lever: [0.0; 3],
        couple: [0.0; 3],
        couple_factored: [0.0; 3],
    };
    let (one, two) = (load(1, 10e3, 1e3), load(2, -9e3, 5e3));
    let mut e = one.clone();
    envelope(&mut e, &two, &line);
    assert_eq!(e.factored, [0.0, 10e3, 5e3]);
    assert_eq!(e.broken_span, Some([1, 1, 2]));
    let member = |l: &AttachmentLoad| l.factored[1] - l.factored[2];
    assert_eq!(member(&e), 5e3);
    assert_eq!(member(&two), -14e3);
    assert!(member(&two).abs() > member(&e).abs());
}

/// A broken wire in every span keeps each break's loads apart
/// ([`CaseLoads::broken_each`], one per span, each the same as that span
/// broken alone); the envelope's components are each the largest of
/// them; [`CaseLoads::each_break`] makes a case of each.
#[test]
fn every_span_broken_keeps_each_break() {
    let line = three_spans();
    let lib = library();
    let weather = weather();
    let budget = default_budget();
    let case = |span: BrokenSpan| LoadCase {
        name: "b".into(),
        longitudinal: 1.5,
        broken: Some(BrokenWire {
            section: "S".into(),
            span,
            set: None,
            subconductors: None,
        }),
        ..LoadCase::from_weather("calm")
    };
    let mut cases = vec![case(BrokenSpan::Every)];
    cases.extend((1..=3).map(|k| case(BrokenSpan::One(k))));
    let r = structure_loads(&line, &lib, &weather, &cases, &budget).unwrap();
    let every = &r[0];
    assert_eq!(every.broken_each.len(), 3);
    for (k, b) in every.broken_each.iter().enumerate() {
        assert_eq!(b.span, k + 1);
        // Each break as that span broken alone.
        let alone = &r[k + 1];
        assert!(alone.broken_each.is_empty());
        assert_eq!(b.loads, alone.loads);
    }
    // The envelope at T2 along the line: the largest by size of the
    // breaks', with its sign.
    let along: Vec<f64> = every
        .broken_each
        .iter()
        .map(|b| at_loads(&b.loads, "T2").factored[1])
        .collect();
    let biggest = along
        .iter()
        .copied()
        .max_by(|a, b| a.abs().total_cmp(&b.abs()))
        .unwrap();
    assert_eq!(at(every, "T2").factored[1], biggest);
    // Breaks next to T2 pull it both ways: the envelope keeps one sign
    // only, each break keeps its own.
    assert!(along.iter().any(|l| *l > 1000.0) && along.iter().any(|l| *l < -1000.0));
    let split = every.each_break();
    assert_eq!(split.len(), 3);
    assert_eq!(split[1].case.name, "b (span 2 broken)");
    assert_eq!(
        split[1].case.broken.as_ref().unwrap().span,
        BrokenSpan::One(2)
    );
    assert_eq!(split[1].loads, every.broken_each[1].loads);
    // One span: as it is.
    assert_eq!(r[1].each_break(), vec![r[1].clone()]);
}

fn at_loads<'a>(loads: &'a [AttachmentLoad], structure: &str) -> &'a AttachmentLoad {
    loads
        .iter()
        .find(|l| l.structure == structure && !l.point.is_empty())
        .unwrap_or_else(|| panic!("no load at {structure}"))
}

/// The envelope of several breaks keeps, per component, the pulls of the
/// break giving it — the point's and each set's (roadmap O22 item 7), so
/// the sets still add up to the point. Break 1: L = +10 kN, set 1 pulling
/// (back −4, ahead +14) kN along the line. Break 2: T = +2 kN, L = −9 kN,
/// sets 1 and 2 each pulling 1 kN across from the back, set 1 −9 kN along.
/// The envelope takes T from break 2 and L from break 1.
#[test]
fn the_envelope_keeps_each_sets_pulls_with_its_component() {
    let line = three_spans();
    let load = |span: usize, local: [f64; 3], pulls: Vec<SetPulls>| AttachmentLoad {
        structure: "T2".into(),
        point: "A1".into(),
        label: "A1".into(),
        sets: vec![1, 2],
        sections: vec!["S".into()],
        at: [300.0, 0.0, 30.0],
        force: [0.0; 3],
        local,
        factored: local,
        broken_span: Some([span; 3]),
        pull_back: [0, 1].map(|i| pulls.iter().map(|p| p.back[i]).sum()),
        pull_ahead: [0, 1].map(|i| pulls.iter().map(|p| p.ahead[i]).sum()),
        pulls_by_set: pulls,
        span_verticals: Vec::new(),
        lever: [0.0; 3],
        couple: [0.0; 3],
        couple_factored: [0.0; 3],
    };
    let one = load(
        1,
        [0.0, 10e3, 0.0],
        vec![SetPulls {
            set: 1,
            back: [0.0, -4e3],
            ahead: [0.0, 14e3],
        }],
    );
    let two = load(
        2,
        [2e3, -9e3, 0.0],
        vec![
            SetPulls {
                set: 1,
                back: [1e3, -9e3],
                ahead: [0.0; 2],
            },
            SetPulls {
                set: 2,
                back: [1e3, 0.0],
                ahead: [0.0; 2],
            },
        ],
    );
    let mut e = one.clone();
    envelope(&mut e, &two, &line);
    assert_eq!(e.factored, [2e3, 10e3, 0.0]);
    assert_eq!(e.broken_span, Some([2, 1, 1]));
    assert_eq!((e.pull_back, e.pull_ahead), ([2e3, -4e3], [0.0, 14e3]));
    assert_eq!(
        e.pulls_by_set,
        vec![
            SetPulls {
                set: 1,
                back: [1e3, -4e3],
                ahead: [0.0, 14e3],
            },
            SetPulls {
                set: 2,
                back: [1e3, 0.0],
                ahead: [0.0; 2],
            },
        ]
    );
    for i in 0..2 {
        let back: f64 = e.pulls_by_set.iter().map(|p| p.back[i]).sum();
        let ahead: f64 = e.pulls_by_set.iter().map(|p| p.ahead[i]).sum();
        assert_eq!((back, ahead), (e.pull_back[i], e.pull_ahead[i]));
    }
}
