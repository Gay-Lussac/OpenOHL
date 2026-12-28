// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Every string and every counterweight of a structure loads it, once
//! (2026-12-27): whatever holds or hangs there, with a wire or without one.

use std::path::Path;

use super::*;

fn library() -> ohl_cables::Library {
    ohl_cables::Library::load(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../libraries/cables"))
        .unwrap()
}

fn weather() -> Vec<WeatherCase> {
    ohl_weather::WeatherCases::parse(
        "[[case]]\nname = \"still\"\ntemperature = \"10 °C\"\n\
         [[case]]\nname = \"wind\"\ntemperature = \"10 °C\"\nwind_pressure = \"500 Pa\"\n",
    )
    .unwrap()
    .cases
}

/// Three structures 300 m apart, the conductor S from T1 over T2 to T3, all
/// its wire points fixed to T1 and T3; `t2` the points, strings and wires of
/// T2 (its wire of set 1 at (300, 0, 30)); `more` further keys of the line,
/// `sections` further sections.
fn line(t2: &str, more: &str, sections: &str) -> Line {
    let end = |id: &str, x: f64| {
        format!(
            r#"{{"id": "{id}", "position": [{x}, 0, 0], "orientation_deg": -90,
                "wires": [{{"label": "W1", "position": [{x}, 0, 30], "set": 1}},
                          {{"label": "W2", "position": [{x}, 0, 25], "set": 2}}]}}"#
        )
    };
    let json = format!(
        r#"{{"format": "ohl-line", "version": 17, "name": "hanging", "crs": "local",
          "structures": [{}, {{"id": "T2", "position": [300, 0, 0], "orientation_deg": -90, {t2}}},
                         {}], {more}
          "sections": [{sections}{{"id": "S", "cable": "acsr-drake-26-7", "bundle": 1,
            "points": [{{"structure": "T1", "set": 1}}, {{"structure": "T2", "set": 1}},
                       {{"structure": "T3", "set": 1}}],
            "stringing": {{"kind": "tension", "horizontal_tension": 20000.0,
                           "temperature": 15.0}}}}]}}"#,
        end("T1", 0.0),
        end("T3", 600.0),
    );
    let line = Line::from_json(&json).unwrap_or_else(|e| panic!("{e}: {json}"));
    line.validate().unwrap_or_else(|e| panic!("{e}: {json}"));
    line
}

/// A structure point, a string, a wire point of T2 in JSON.
fn p(label: &str, at: [f64; 3]) -> String {
    format!(r#"{{"label": "{label}", "position": {at:?}}}"#)
}
fn s(label: &str, top: &str, wire: &str, weight: f64, more: &str) -> String {
    format!(
        r#"{{"label": "{label}", "top": "{top}", "wire": "{wire}", "weight": {weight:?},
            "wind_area": 0.8, "stiffness": 5e7{more}}}"#
    )
}
fn w(label: &str, at: [f64; 3], set: Option<u32>, weight: f64) -> String {
    let set = set.map_or(String::new(), |s| format!(r#", "set": {s}"#));
    format!(r#"{{"label": "{label}", "position": {at:?}, "weight": {weight:?}{set}}}"#)
}
fn t2(points: &[String], strings: &[String], wires: &[String]) -> String {
    format!(
        r#""points": [{}], "strings": [{}], "wires": [{}]"#,
        points.join(","),
        strings.join(","),
        wires.join(",")
    )
}

const POST: &str = r#", "post": true"#;
const HINGED: &str = r#", "post": true, "hinged": true"#;
const STRAIN: &str = r#", "strain": true, "length": 3.0"#;
const JUMPER: &str = r#""jumpers": [{"id": "J", "cable": "acsr-drake-26-7", "length": 7.2,
    "temperature": 10.0, "bending_stiffness": 0.0,
    "from": {"structure": "T2", "set": 5}, "to": {"structure": "T2", "set": 6}@}],"#;

/// The jumper J at T2 between sets 5 and 6, through the clamps `through`.
fn jumper(through: Option<&str>) -> String {
    let on = through.map_or(String::new(), |w| {
        format!(r#", "supports": [{{"wire": "{w}", "at": 0.5}}]"#)
    });
    JUMPER.replace('@', &on)
}

fn run(line: &Line, case: &LoadCase) -> CaseLoads {
    let cases = [case.clone()];
    let mut r = structure_loads(line, &library(), &weather(), &cases, &default_budget()).unwrap();
    assert!(r[0].failed.is_empty(), "{:?}", r[0].failed);
    r.remove(0)
}

/// The vertical load on all structures together, N, down.
fn down(r: &CaseLoads) -> f64 {
    -r.loads.iter().map(|l| l.force[2]).sum::<f64>()
}

/// `line` with its strings' and counterweights' weights times `k`.
fn weighing(line: &Line, k: f64) -> Line {
    let mut out = line.clone();
    for s in &mut out.structures {
        s.strings.iter_mut().for_each(|x| x.weight *= k);
        s.wires.iter_mut().for_each(|x| x.weight *= k);
    }
    out
}

/// The strings' and counterweights' own weight, N.
fn own(line: &Line) -> f64 {
    (line.structures.iter())
        .map(|s| {
            s.strings.iter().map(|x| x.weight).sum::<f64>()
                + s.wires.iter().map(|x| x.weight).sum::<f64>()
        })
        .sum()
}

/// Every kind of holder, by name.
fn holders() -> Vec<(&'static str, Line)> {
    let w1 = |weight| w("W1", [300.0, 0.0, 30.0], Some(1), weight);
    let i = || p("A1", [300.0, 0.0, 33.0]);
    let i_string = || s("S1", "A1", "W1", 810.0, "");
    let ends = |weight| {
        vec![
            w1(0.0),
            w("W5", [297.0, 4.0, 30.0], Some(5), weight),
            w("W6", [303.0, 4.0, 30.0], Some(6), 0.0),
        ]
    };
    let plus = |mut a: Vec<String>, b: Vec<String>| {
        a.extend(b);
        a
    };
    let mut out = Vec::new();
    // The conductor ends on a strain string of T2, another goes on from T2:
    // each with its own string and weight.
    let on = r#"{"id": "S2", "cable": "acsr-drake-26-7", "bundle": 1,
        "points": [{"structure": "T2", "set": 2}, {"structure": "T3", "set": 2}],
        "stringing": {"kind": "tension", "horizontal_tension": 20000.0, "temperature": 15.0}},"#;
    let mut ends_at_t2 = line(
        &t2(
            &[p("A1", [298.0, 0.0, 30.0]), p("A2", [302.0, 0.0, 30.0])],
            &[
                s("S1", "A1", "W1", 410.0, STRAIN),
                s("S2", "A2", "W2", 520.0, STRAIN),
            ],
            &[
                w("W1", [295.0, 0.0, 30.0], Some(1), 330.0),
                w("W2", [305.0, 0.0, 30.0], Some(2), 270.0),
            ],
        ),
        "",
        on,
    );
    ends_at_t2.sections[1].points.pop();
    ends_at_t2.validate().unwrap();
    out.push(("dead end", ends_at_t2));
    let mut add = |name, t2: String, more: &str, sections: &str| {
        out.push((name, line(&t2, more, sections)));
    };
    add(
        "suspension",
        t2(&[i()], &[i_string()], &[w1(330.0)]),
        "",
        "",
    );
    add(
        "V",
        t2(
            &[p("A1", [300.0, 3.0, 33.0]), p("A2", [300.0, -3.0, 33.0])],
            &[
                s("S1", "A1", "W1", 410.0, ""),
                s("S2", "A2", "W1", 520.0, ""),
            ],
            &[w1(330.0)],
        ),
        "",
        "",
    );
    add(
        "string under a V",
        t2(
            &[p("A1", [300.0, 3.0, 35.0]), p("A2", [300.0, -3.0, 35.0])],
            &[
                s("S1", "A1", "N", 410.0, ""),
                s("S2", "A2", "N", 520.0, ""),
                s("S3", "N", "W1", 630.0, ""),
            ],
            &[w("N", [300.0, 0.0, 32.0], None, 270.0), w1(330.0)],
        ),
        "",
        "",
    );
    add(
        "fixed post",
        t2(
            &[p("A1", [300.0, 0.0, 28.4])],
            &[s("P1", "A1", "W1", 450.0, POST)],
            &[w1(330.0)],
        ),
        "",
        "",
    );
    add(
        "hinged post",
        t2(
            &[p("A1", [300.0, 1.5, 30.0]), p("A2", [300.0, 1.5, 31.5])],
            &[
                s("P1", "A1", "W1", 450.0, HINGED),
                s("B1", "A2", "W1", 170.0, ""),
            ],
            &[w1(330.0)],
        ),
        "",
        "",
    );
    add(
        "wire fixed to the structure",
        t2(&[], &[], &[w1(330.0)]),
        "",
        "",
    );
    // Two sections in one assembly.
    let second = r#"{"id": "S2", "cable": "acsr-drake-26-7", "bundle": 1,
        "points": [{"structure": "T1", "set": 2}, {"structure": "T2", "set": 2},
                   {"structure": "T3", "set": 2}],
        "stringing": {"kind": "tension", "horizontal_tension": 20000.0, "temperature": 15.0}},"#;
    add(
        "two sections on one assembly",
        t2(
            &[i()],
            &[i_string(), s("S2", "W1", "W2", 520.0, "")],
            &[w1(330.0), w("W2", [300.0, 0.0, 25.0], Some(2), 270.0)],
        ),
        "",
        second,
    );
    // The jumper's support clamp.
    let clamp = |label, at, weight| plus(ends(0.0), vec![w(label, at, None, weight)]);
    add(
        "jumper clamp on a string",
        t2(
            &[p("A4", [300.0, 4.0, 30.5])],
            &[s("S4", "A4", "W4", 350.0, "")],
            &clamp("W4", [300.0, 4.0, 28.5], 280.0),
        ),
        &jumper(Some("W4")),
        "",
    );
    add(
        "jumper clamp on a V",
        t2(
            &[p("A4", [300.0, 5.5, 30.0]), p("A5", [300.0, 2.5, 30.0])],
            &[
                s("S4", "A4", "W4", 350.0, ""),
                s("S5", "A5", "W4", 460.0, ""),
            ],
            &clamp("W4", [300.0, 4.0, 28.5], 280.0),
        ),
        &jumper(Some("W4")),
        "",
    );
    add(
        "jumper clamp on a fixed post",
        t2(
            &[p("A4", [300.0, 4.0, 27.0])],
            &[s("P4", "A4", "W4", 350.0, POST)],
            &clamp("W4", [300.0, 4.0, 28.5], 280.0),
        ),
        &jumper(Some("W4")),
        "",
    );
    // A jumper's end, and nothing else there.
    let end = |weight| {
        vec![
            w1(0.0),
            w("W5", [297.0, 4.0, 30.0], Some(5), weight),
            w("W6", [303.0, 4.0, 30.0], Some(6), 0.0),
        ]
    };
    add(
        "jumper's end fixed to the structure",
        t2(&[], &[], &end(280.0)),
        &jumper(None),
        "",
    );
    add(
        "jumper's end on a string",
        t2(
            &[p("A5", [297.0, 4.0, 32.0])],
            &[s("S5", "A5", "W5", 350.0, "")],
            &end(280.0),
        ),
        &jumper(None),
        "",
    );
    add(
        "jumper's end on a V",
        t2(
            &[p("A5", [297.0, 5.0, 31.0]), p("A6", [297.0, 3.0, 31.0])],
            &[
                s("S5", "A5", "W5", 350.0, ""),
                s("S6", "A6", "W5", 460.0, ""),
            ],
            &end(280.0),
        ),
        &jumper(None),
        "",
    );
    add(
        "jumper's end on a string below a string",
        t2(
            &[p("A5", [297.0, 4.0, 34.0])],
            &[s("S5", "A5", "N", 350.0, ""), s("S6", "N", "W5", 460.0, "")],
            &plus(end(280.0), vec![w("N", [297.0, 4.0, 32.0], None, 170.0)]),
        ),
        &jumper(None),
        "",
    );
    add(
        "jumper's end on a fixed post",
        t2(
            &[p("A5", [297.0, 4.0, 28.4])],
            &[s("P5", "A5", "W5", 350.0, POST)],
            &end(280.0),
        ),
        &jumper(None),
        "",
    );
    add(
        "jumper's end on a hinged post",
        t2(
            &[p("A5", [297.0, 5.5, 30.0]), p("A6", [297.0, 5.5, 31.5])],
            &[
                s("P5", "A5", "W5", 350.0, HINGED),
                s("B5", "A6", "W5", 170.0, ""),
            ],
            &end(280.0),
        ),
        &jumper(None),
        "",
    );
    // No wire there.
    add(
        "string without a wire",
        t2(
            &[i(), p("A3", [300.0, 4.0, 26.0])],
            &[i_string(), s("S3", "A3", "W3", 520.0, "")],
            &[w1(330.0), w("W3", [300.0, 4.0, 23.0], None, 270.0)],
        ),
        "",
        "",
    );
    add(
        "V below a V without a wire",
        t2(
            &[p("A3", [300.0, 5.0, 26.0]), p("A4", [300.0, 2.0, 26.0])],
            &[
                s("S3", "A3", "N", 350.0, ""),
                s("S4", "A4", "N", 460.0, ""),
                s("S5", "N", "W3", 570.0, ""),
            ],
            &[
                w1(0.0),
                w("N", [300.0, 4.0, 24.0], None, 170.0),
                w("W3", [300.0, 4.0, 22.0], Some(9), 280.0),
            ],
        ),
        "",
        "",
    );
    add(
        "fixed post without a wire",
        t2(
            &[p("A3", [300.0, 4.0, 24.0])],
            &[s("P3", "A3", "W3", 450.0, POST)],
            &[w1(0.0), w("W3", [300.0, 5.5, 24.0], None, 280.0)],
        ),
        "",
        "",
    );
    add(
        "hinged post without a wire",
        t2(
            &[p("A3", [300.0, 4.0, 24.0]), p("A4", [300.0, 4.0, 25.5])],
            &[
                s("P3", "A3", "W3", 450.0, HINGED),
                s("B3", "A4", "W3", 170.0, ""),
            ],
            &[w1(0.0), w("W3", [300.0, 5.5, 24.0], None, 280.0)],
        ),
        "",
        "",
    );
    out
}

/// In still air the structures together carry the wires' part and every
/// string's and counterweight's own weight, each once: the same line with
/// them a hundred times lighter has as much less on it. The weights at one
/// holder are all different, so none missing makes up for one counted twice.
/// (Heavier strings move the clamps a little and with them the wires: within
/// a fiftieth of the smallest of the weights.)
#[test]
fn every_string_and_counterweight_loads_its_structure_once() {
    let still = LoadCase::from_weather("still");
    let mut wrong = Vec::new();
    for (name, line) in holders() {
        let light = weighing(&line, 0.01);
        let (with, without) = (down(&run(&line, &still)), down(&run(&light, &still)));
        let (added, expected) = (with - without, 0.99 * own(&line));
        eprintln!("{name}: {added:.2} N of {expected:.2} N");
        if (added - expected).abs() > 3.4 {
            wrong.push(format!("{name}: {added} N, not {expected} N"));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// The loads at the points of T2 with no wire on them.
fn unheld_at<'a>(r: &'a CaseLoads, point: &str) -> Vec<&'a AttachmentLoad> {
    (r.loads.iter())
        .filter(|l| l.structure == "T2" && l.point == point && l.sections.is_empty())
        .collect()
}

/// A string without a wire: its weight and its counterweight at its top, and
/// the wind on it there, from the side the wind comes from; no section named
/// there (a tower of several lines takes such loads from one line only), and
/// said.
#[test]
fn a_string_without_a_wire_is_at_its_top_with_its_wind() {
    let line = (holders().into_iter())
        .find(|(n, _)| *n == "string without a wire")
        .unwrap()
        .1;
    let mut case = LoadCase::from_weather("wind");
    let mut across = Vec::new();
    for side in [ohl_weather::WindSide::Left, ohl_weather::WindSide::Right] {
        case.wind_from = Some(side);
        let r = run(&line, &case);
        let at = unheld_at(&r, "A3");
        assert_eq!(at.len(), 1, "{at:?}");
        assert!(at[0].lever == [0.0; 3] && at[0].sets.is_empty(), "{at:?}");
        assert!((at[0].force[2] + 520.0 + 270.0).abs() < 1e-9, "{at:?}");
        assert!((at[0].force[1].abs() - 0.8 * 500.0).abs() < 1e-9, "{at:?}");
        across.push(at[0].force[1]);
        assert!(
            (r.notes.iter()).any(|n| n.contains("no wire") && n.contains("T2 S3, T2 W3")),
            "{:?}",
            r.notes
        );
    }
    assert_eq!(across[0], -across[1]);
}

/// A counterweight on a fixed post's top is on the post's base with the
/// post's lever; on a wire point fixed to the structure, there; at a V, its
/// two strings pull their tops together: by hand 100 N each along the line
/// between the tops for 200 N on strings at 45°.
#[test]
fn a_counterweight_is_where_it_hangs() {
    let still = LoadCase::from_weather("still");
    let of = |t2: String| run(&line(&t2, "", ""), &still);
    let w1 = w("W1", [300.0, 0.0, 30.0], Some(1), 0.0);
    let r = of(t2(
        &[p("A3", [300.0, 4.0, 24.0])],
        &[s("P3", "A3", "W3", 450.0, POST)],
        &[w1.clone(), w("W3", [300.0, 5.5, 24.0], None, 200.0)],
    ));
    let at = unheld_at(&r, "A3");
    let one = at.iter().find(|l| (l.force[2] + 200.0).abs() < 1e-9);
    let lever = one.unwrap_or_else(|| panic!("{at:?}")).lever;
    assert!((lever[0].abs() - 1.5).abs() < 1e-9, "{lever:?}");
    assert!(lever[1].abs() < 1e-9 && lever[2].abs() < 1e-9, "{lever:?}");

    let r = of(t2(
        &[],
        &[],
        &[w1.clone(), w("W3", [300.0, 5.5, 24.0], None, 200.0)],
    ));
    let at = unheld_at(&r, "W3");
    assert_eq!((at.len(), at[0].force), (1, [0.0, 0.0, -200.0]));

    let r = of(t2(
        &[p("A3", [300.0, 5.5, 26.0]), p("A4", [300.0, 1.5, 26.0])],
        &[s("S3", "A3", "W3", 0.0, ""), s("S4", "A4", "W3", 0.0, "")],
        &[w1, w("W3", [300.0, 3.5, 24.0], None, 200.0)],
    ));
    for (point, across) in [("A3", -100.0), ("A4", 100.0)] {
        let f = unheld_at(&r, point)[0].force;
        assert!((f[2] + 100.0).abs() < 1e-6, "{point}: {f:?}");
        assert!((f[1] - across).abs() < 1e-6, "{point}: {f:?}");
    }
}

/// A V blown to one side: the string that would push is slack, the other
/// carries all; the sum stays.
#[test]
fn a_slack_string_takes_nothing() {
    let line = line(
        &t2(
            &[p("A3", [300.0, 5.5, 26.0]), p("A4", [300.0, 1.5, 26.0])],
            &[s("S3", "A3", "W3", 0.0, ""), s("S4", "A4", "W3", 0.0, "")],
            &[
                w("W1", [300.0, 0.0, 30.0], Some(1), 0.0),
                w("W3", [300.0, 3.5, 24.0], None, 200.0),
            ],
        ),
        "",
        "",
    );
    let r = run(&line, &LoadCase::from_weather("wind"));
    let at = |point: &str| {
        (unheld_at(&r, point).iter()).fold([0.0; 3], |a, l| [0, 1, 2].map(|k| a[k] + l.force[k]))
    };
    // 400 N of wind on each string: half of each at its top, 400 N at the
    // clamp with its 200 N of weight.
    let (a, b) = (at("A3"), at("A4"));
    assert!((a[2] + b[2] + 200.0).abs() < 1e-9, "{a:?} {b:?}");
    assert!(
        (a[1].abs() - 200.0).abs() < 1e-9 || (b[1].abs() - 200.0).abs() < 1e-9,
        "{a:?} {b:?}"
    );
    assert!(a[2].abs() < 1e-9 || b[2].abs() < 1e-9, "{a:?} {b:?}");
    assert!(((a[1] + b[1]).abs() - 800.0).abs() < 1e-9, "{a:?} {b:?}");
}

/// A removed conductor leaves its strings and its counterweight on the
/// structure, said with the case; between two broken spans a clamp keeps its
/// string and, now, its counterweight.
#[test]
fn a_removed_or_broken_conductor_leaves_its_strings() {
    let line = (holders().into_iter())
        .find(|(n, _)| *n == "suspension")
        .unwrap()
        .1;
    let mut removed = LoadCase::from_weather("still");
    removed.removed = vec![RemovedWire {
        section: "S".into(),
        set: None,
    }];
    let r = run(&line, &removed);
    let at = unheld_at(&r, "A1");
    assert_eq!((at.len(), at[0].force), (1, [0.0, 0.0, -810.0 - 330.0]));
    assert!((down(&r) - 1140.0).abs() < 1e-9);
    assert!(
        (r.notes.iter()).any(|n| n.starts_with("removed conductor(s)") && n.contains("stay on")),
        "{:?}",
        r.notes
    );

    let broken = |span| BrokenWire {
        section: "S".into(),
        span: BrokenSpan::One(span),
        set: None,
        subconductors: None,
    };
    let mut case = LoadCase::from_weather("still");
    case.broken = Some(broken(1));
    case.broken_also = vec![broken(2)];
    let r = run(&line, &case);
    assert!((down(&r) - 1140.0).abs() < 1e-9, "{:?}", r.loads);
    // One span broken only: the clamp holds the other's wire, all in the
    // solve; nothing of it a second time.
    case.broken_also.clear();
    let (with, without) = (run(&line, &case), run(&weighing(&line, 0.01), &case));
    let added = down(&with) - down(&without);
    assert!((added - 0.99 * 1140.0).abs() < 3.4, "{added}");
}

/// A string without a wire whose assembly the library does not have: said,
/// nothing made up.
#[test]
fn a_string_without_a_wire_and_without_its_assembly_is_said() {
    let mut line = (holders().into_iter())
        .find(|(n, _)| *n == "string without a wire")
        .unwrap()
        .1;
    let x = &mut line.structures[1].strings[1];
    (x.insulator, x.stiffness, x.weight) = (Some("not-there".into()), None, 0.0);
    let cases = [LoadCase::from_weather("still")];
    let r = structure_loads(&line, &library(), &weather(), &cases, &default_budget()).unwrap();
    assert_eq!(r[0].failed.len(), 1, "{:?}", r[0].failed);
    for word in ["S3", "T2", "not-there"] {
        assert!(r[0].failed[0].contains(word), "{}", r[0].failed[0]);
    }
}

/// Per point (and lever) the load there, structure axes.
fn at_points(loads: &[AttachmentLoad]) -> BTreeMap<String, [f64; 3]> {
    (loads.iter())
        .filter(|l| l.local != [0.0; 3])
        .map(|l| {
            (
                format!("{} {} {:.3?}", l.structure, l.point, l.lever),
                l.local,
            )
        })
        .collect()
}

/// The strings alone are what a line without any of its wires has on its
/// structures: for every kind of holder, in still air and in wind.
#[test]
fn the_strings_alone_are_a_line_without_its_wires() {
    for (name, mut line) in holders() {
        for weather_case in ["still", "wind"] {
            let mut case = LoadCase::from_weather(weather_case);
            let cases = [case.clone()];
            let alone = strings_alone(&line, &library(), &weather(), &cases);
            let alone = alone[0].clone().unwrap();
            assert!(alone.unknown.is_empty());
            line.jumpers.clear();
            case.removed = (line.sections.iter())
                .map(|s| RemovedWire {
                    section: s.id.clone(),
                    set: None,
                })
                .collect();
            let removed = run(&line, &case);
            let (a, b) = (at_points(&alone.loads), at_points(&removed.loads));
            assert!(
                a.keys().eq(b.keys()) && !a.is_empty(),
                "{name}: {a:?} {b:?}"
            );
            for (k, f) in &a {
                for (x, y) in f.iter().zip(b[k]) {
                    assert!((x - y).abs() < 1e-9, "{name} {k}: {f:?} {:?}", b[k]);
                }
            }
            let down: f64 = alone.loads.iter().map(|l| l.local[2]).sum();
            // (A hinged post's balance is a solve.)
            assert!((down - own(&line)).abs() < 1e-6, "{name}: {down}");
        }
    }
}

/// A case's own wind on the spans is on a post beside them, by hand: 1.5
/// times 500 Pa on 0.8 m². And an assembly not in the library: not known.
#[test]
fn the_strings_alone_with_a_cases_own_wind_and_without_an_assembly() {
    let mut line = (holders().into_iter())
        .find(|(n, _)| *n == "fixed post")
        .unwrap()
        .1;
    let case = LoadCases::parse(
        "format = \"ohl-load-cases\"\nversion = 8\n\
         [[case]]\nname = \"c\"\nweather = \"wind\"\nmirror = false\n\
         [[case.spans]]\nside = \"back\"\nwind = 1.5\n",
    )
    .unwrap()
    .cases;
    let alone = |line: &Line| {
        strings_alone(line, &library(), &weather(), &case)[0]
            .clone()
            .unwrap()
    };
    let across: f64 = alone(&line).loads.iter().map(|l| l.local[0]).sum();
    assert!((across.abs() - 1.5 * 500.0 * 0.8).abs() < 1e-9, "{across}");
    let x = &mut line.structures[1].strings[0];
    (x.insulator, x.stiffness, x.weight) = (Some("not-there".into()), None, 0.0);
    assert!(alone(&line).unknown.contains("T2"));
}

/// A hinged post holding nothing on more braces than it needs, one with a
/// stiffness of its own: the others take that of their structure's route, not
/// the line's; so does what the strings leave alone.
#[test]
fn an_empty_post_takes_its_routes_stiffness() {
    let brace = |l: &str, top: &str, more: &str| {
        s(l, top, "W5", 170.0, more).replace(r#", "stiffness": 5e7"#, "")
    };
    let mut line = line(
        &t2(
            &[
                p("A1", [300.0, 0.0, 33.0]),
                p("P1", [300.0, 5.5, 30.0]),
                p("P2", [300.0, 5.5, 31.5]),
                p("P3", [301.5, 5.5, 31.5]),
                p("P4", [298.5, 5.0, 31.5]),
            ],
            &[
                s("S1", "A1", "W1", 810.0, ""),
                brace("B1", "P1", HINGED),
                s("B2", "P2", "W5", 170.0, ""),
                brace("B3", "P3", ""),
                brace("B4", "P4", ""),
            ],
            &[
                w("W1", [300.0, 0.0, 30.0], Some(1), 0.0),
                w("W5", [300.0, 4.0, 30.0], Some(5), 330.0),
            ],
        ),
        r#""routes": [{"id": "main"}, {"id": "branch"}],"#,
        "",
    );
    let mut own = line.parameters();
    own.defaults.insulator_stiffness *= 0.25;
    line.routes[1].parameters = Some(own.clone());
    let everywhere = |route: &str| {
        let mut l = line.clone();
        (l.structures.iter_mut()).for_each(|s| s.routes = vec![route.to_owned()]);
        l
    };
    let near = |a: &BTreeMap<String, [f64; 3]>, b: &BTreeMap<String, [f64; 3]>| {
        a.len() == b.len()
            && (a.iter().zip(b)).all(|((p, x), (q, y))| {
                p == q && x.iter().zip(y).all(|(x, y)| (x - y).abs() < 1e-6)
            })
    };
    for name in ["still", "wind"] {
        let case = LoadCase {
            name: name.into(),
            ..LoadCase::from_weather(name)
        };
        let loads = |l: &Line| {
            let alone = strings_alone(l, &library(), &weather(), std::slice::from_ref(&case));
            [run(l, &case).loads, alone[0].clone().unwrap().loads].map(|l| at_points(&l))
        };
        let (main, branch) = (everywhere("main"), everywhere("branch"));
        let (shown, right) = (loads(&branch), loads(&line.with_parameters(&own)));
        let lines = loads(&main);
        println!(
            "{name}: {:.0?}\nits route's {:.0?}\nthe line's {:.0?}",
            shown[0], right[0], lines[0]
        );
        for k in [0, 1] {
            assert!(near(&shown[k], &right[k]), "{name} {k}");
            assert!(!near(&shown[k], &lines[k]), "{name} {k}");
        }
        assert!(near(
            &lines[0],
            &loads(&line.with_parameters(&line.parameters()))[0]
        ));
    }
}
