// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! All outside forces on a jumper, on what stands or hangs on it and on what
//! holds it reach the structures, once (2026-12-27): whatever it passes
//! through and ends on, with the estimate and with the jumper's own pull. Every
//! line and value here is INVENTED.

use std::path::Path;

use ohl_line::{Jumper, JumperClamp, JumperEnd, JumperLoads, SectionPoint, Tap};
use ohl_weather::{WindDirection, WindSide};

use super::*;

fn library() -> ohl_cables::Library {
    ohl_cables::Library::load(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../libraries/cables"))
        .unwrap()
}

/// Still air, wind of 500 Pa from both sides and at an angle, ice, both.
fn weather() -> Vec<WeatherCase> {
    let mut all = ohl_weather::WeatherCases::parse(
        "[[case]]\nname = \"still\"\ntemperature = \"10 °C\"\n\
         [[case]]\nname = \"right\"\ntemperature = \"10 °C\"\nwind_pressure = \"500 Pa\"\n\
         [[case]]\nname = \"left\"\ntemperature = \"10 °C\"\nwind_pressure = \"500 Pa\"\n\
         [[case]]\nname = \"angle\"\ntemperature = \"10 °C\"\nwind_pressure = \"500 Pa\"\n\
         [[case]]\nname = \"ice\"\ntemperature = \"0 °C\"\nice_load = \"20 N/m\"\n\
         [[case]]\nname = \"ice and wind\"\ntemperature = \"0 °C\"\nice_load = \"20 N/m\"\n\
         wind_pressure = \"300 Pa\"\n",
    )
    .unwrap()
    .cases;
    all[2].wind_from = WindSide::Left;
    all[3].wind_direction = Some(WindDirection::Angle(45.0));
    all
}

/// Three structures 300 m apart. The conductor S from T1 to T3 hangs on a
/// suspension string of T2 (set 1). Beside it A ends and B begins at T2, each
/// on its tension string (sets 2, 3), and points without a wire: sets 5 and 6
/// fixed to T2, set 7 on a string, set 8 on a fixed post, set 9 on a hinged
/// one that turns, W4 on a string, W5 on a V, W6 on a fixed post, W7 on a
/// second string, W8 below the conductor's clamp on a helping string.
fn line() -> Line {
    let end = |id: &str, x: f64| {
        format!(
            r#"{{"id": "{id}", "position": [{x}, 0, 0], "orientation_deg": -90,
                "wires": [{{"label": "W1", "position": [{x}, 0, 30], "set": 1}},
                          {{"label": "W2", "position": [{x}, 8, 30], "set": 2}},
                          {{"label": "W3", "position": [{x}, 8, 30], "set": 3}}]}}"#
        )
    };
    let string = |label: &str, top: &str, wire: &str, weight: f64, more: &str| {
        format!(
            r#"{{"label": "{label}", "top": "{top}", "wire": "{wire}", "weight": {weight:?},
                "wind_area": 0.8, "stiffness": 5e7{more}}}"#
        )
    };
    let (post, hinged) = (r#", "post": true"#, r#", "post": true, "hinged": true"#);
    let strain = r#", "strain": true, "length": 3.0"#;
    let strings = [
        string("S1", "A1", "W1", 810.0, ""),
        string("S2", "A2", "W2", 410.0, strain),
        string("S3", "A3", "W3", 520.0, strain),
        string("S7", "A7", "P7", 230.0, ""),
        string("P8", "A8", "P8", 450.0, post),
        string("P9", "A9", "P9", 430.0, hinged),
        string("B9", "B9", "P9", 170.0, ""),
        string("S4", "A4", "W4", 350.0, ""),
        string("S5", "A5", "W5", 360.0, ""),
        string("S6", "A6", "W5", 460.0, ""),
        string("P6", "C6", "W6", 340.0, post),
        string("S8", "C7", "W7", 330.0, ""),
        string("S9", "W1", "W8", 240.0, ""),
    ];
    let points = [
        ("A1", [300.0, 0.0, 33.0]),
        ("A2", [299.0, 8.0, 30.0]),
        ("A3", [301.0, 8.0, 30.0]),
        ("A7", [303.0, 8.0, 32.0]),
        ("A8", [303.0, 8.0, 28.4]),
        ("A9", [303.0, 6.5, 30.0]),
        ("B9", [303.0, 6.5, 31.5]),
        ("A4", [300.0, 8.0, 30.6]),
        ("A5", [300.0, 9.5, 30.1]),
        ("A6", [300.0, 6.5, 30.1]),
        ("C6", [300.0, 8.0, 27.0]),
        ("C7", [301.5, 8.0, 31.0]),
    ];
    let points: Vec<String> = points
        .iter()
        .map(|(l, at)| format!(r#"{{"label": "{l}", "position": {at:?}}}"#))
        .collect();
    let wires = [
        ("W1", [300.0, 0.0, 30.0], 1, 330.0),
        ("W2", [296.0, 8.0, 30.0], 2, 0.0),
        ("W3", [304.0, 8.0, 30.0], 3, 0.0),
        ("P5", [297.0, 8.0, 30.0], 5, 0.0),
        ("P6", [303.0, 8.0, 30.0], 6, 0.0),
        ("P7", [303.0, 8.0, 30.0], 7, 0.0),
        ("P8", [303.0, 8.0, 30.0], 8, 0.0),
        ("P9", [303.0, 8.0, 30.0], 9, 0.0),
        ("W4", [300.0, 8.0, 28.6], 0, 280.0),
        ("W5", [300.0, 8.0, 28.6], 0, 290.0),
        ("W6", [300.0, 8.0, 28.6], 0, 270.0),
        ("W7", [301.5, 8.0, 29.0], 0, 260.0),
        ("W8", [300.0, 0.0, 28.6], 0, 250.0),
    ];
    let wires: Vec<String> = wires
        .iter()
        .map(|(l, at, set, weight)| {
            let set = (*set > 0).then(|| format!(r#", "set": {set}"#));
            let set = set.unwrap_or_default();
            format!(r#"{{"label": "{l}", "position": {at:?}, "weight": {weight:?}{set}}}"#)
        })
        .collect();
    let section = |id: &str, on: &[(&str, u32)]| {
        let on: Vec<String> = on
            .iter()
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
        r#"{{"format": "ohl-line", "version": 17, "name": "balance", "crs": "local",
          "structures": [{}, {{"id": "T2", "position": [300, 0, 0], "orientation_deg": -90,
              "points": [{}], "strings": [{}], "wires": [{}]}}, {}],
          "jumpers": [{{"id": "J", "cable": "acsr-drake-26-7", "length": 7.2,
            "temperature": 10.0, "bending_stiffness": 0.0,
            "from": {{"structure": "T2", "set": 5}}, "to": {{"structure": "T2", "set": 6}}}}],
          "sections": [{}, {}, {}]}}"#,
        end("T1", 0.0),
        points.join(","),
        strings.join(","),
        wires.join(","),
        end("T3", 600.0),
        section("S", &[("T1", 1), ("T2", 1), ("T3", 1)]),
        section("A", &[("T1", 2), ("T2", 2)]),
        section("B", &[("T2", 3), ("T3", 3)]),
    );
    let line = Line::from_json(&json).unwrap_or_else(|e| panic!("{e}: {json}"));
    line.validate().unwrap_or_else(|e| panic!("{e}: {json}"));
    line
}

/// `line` with a route east through its structures.
fn on_a_route(mut line: Line) -> Line {
    for (id, x) in [("A", 0.0), ("B", 600.0)] {
        let p = ohl_line::AlignmentPoint::free(id, [x, 0.0, 0.0]);
        line.alignment_points.push(p);
    }
    line.routes.push(ohl_line::Route::new("main", "main"));
    let points = vec!["A".into(), "B".into()];
    line.alignments
        .push(ohl_line::Alignment::new("main", "main", points));
    line.validate().unwrap();
    line
}

/// The force on all structures together, N, per weather case.
fn total(line: &Line) -> Vec<Point> {
    let w = weather();
    let cases: Vec<LoadCase> = w.iter().map(|w| LoadCase::from_weather(&w.name)).collect();
    let r = structure_loads(line, &library(), &w, &cases, &default_budget()).unwrap();
    r.iter()
        .map(|r| {
            assert!(r.failed.is_empty(), "{}: {:?}", r.case.name, r.failed);
            r.loads
                .iter()
                .fold([0.0; 3], |sum, l| [0, 1, 2].map(|k| sum[k] + l.force[k]))
        })
        .collect()
}

fn at(set: u32) -> JumperEnd {
    JumperEnd::Wire(SectionPoint::new("T2", set))
}

const FROM_THE_CLAMP: &str = "from the conductor's clamp";
const FROM_THE_CLAMP_HELD: &str = "from the conductor's clamp through a string";
const ON_A_JUMPER: &str = "on a jumper through a string";

/// The jumper's ends and supports looked at, by name.
fn kinds() -> Vec<(&'static str, Line)> {
    let mut out = Vec::new();
    let mut add = |name, set: &dyn Fn(&mut Line)| {
        let mut l = line();
        set(&mut l);
        l.validate().unwrap_or_else(|e| panic!("{name}: {e}"));
        out.push((name, l));
    };
    let through = |j: &mut Jumper, on: &[(&str, f64)]| {
        j.edit_supports(|c| c.extend(on.iter().map(|(w, at)| JumperClamp::new(*w, *at))));
    };
    let string = |j: &mut Jumper| through(j, &[("W4", 0.5)]);
    add("through a string", &|l| string(&mut l.jumpers[0]));
    add("through a string, to one side", &|l| {
        through(&mut l.jumpers[0], &[("W4", 0.4)]);
    });
    add("through a slack string", &|l| {
        let t2 = &mut l.structures[1];
        t2.wires
            .iter_mut()
            .find(|w| w.label == "W4")
            .unwrap()
            .position[2] = 26.6;
        string(&mut l.jumpers[0]);
    });
    add("through a V", &|l| {
        through(&mut l.jumpers[0], &[("W5", 0.5)]);
    });
    add("through a fixed post", &|l| {
        through(&mut l.jumpers[0], &[("W6", 0.5)]);
    });
    add("through two strings", &|l| {
        through(&mut l.jumpers[0], &[("W4", 0.45), ("W7", 0.75)]);
    });
    add("through a string, stiff", &|l| {
        l.jumpers[0].bending_stiffness = Some(300.0);
        string(&mut l.jumpers[0]);
    });
    add("through a string, a ball on it", &|l| {
        l.jumpers[0].points = a_ball();
        string(&mut l.jumpers[0]);
    });
    add("between two sections through a string", &|l| {
        (l.jumpers[0].from, l.jumpers[0].to) = (at(2), at(3));
        l.jumpers[0].length = Some(9.2);
        string(&mut l.jumpers[0]);
    });
    add("below the conductor's clamp", &|l| {
        for (label, x) in [("P5", 297.0), ("P6", 303.0)] {
            let t2 = &mut l.structures[1];
            let w = t2.wires.iter_mut().find(|w| w.label == label).unwrap();
            w.position = [x, 0.0, 30.0];
        }
        through(&mut l.jumpers[0], &[("W8", 0.5)]);
    });
    for (name, set) in [
        ("through a string to a string", 7),
        ("through a string to a fixed post", 8),
    ] {
        add(name, &move |l: &mut Line| {
            l.jumpers[0].to = at(set);
            string(&mut l.jumpers[0]);
        });
    }
    // Without a support.
    add("to a fixed post", &|l| l.jumpers[0].to = at(8));
    add("to a post that turns", &|l| l.jumpers[0].to = at(9));
    add("two jumpers to one point", &|l| {
        let mut second = l.jumpers[0].clone();
        second.id = "K".into();
        second.length = Some(7.6);
        l.jumpers.push(second);
    });
    add(FROM_THE_CLAMP, &|l| {
        l.jumpers[0].from = at(1);
        l.jumpers[0].length = Some(11.0);
    });
    add(FROM_THE_CLAMP_HELD, &|l| {
        l.jumpers[0].from = at(1);
        l.jumpers[0].length = Some(12.5);
        through(&mut l.jumpers[0], &[("W4", 0.7)]);
    });
    add("on a span", &|l| {
        l.sections[0].span_points.push(ohl_line::SpanPoint {
            label: "P".into(),
            span: 1,
            at: ohl_line::SpanPlace::Distance(8.0),
            object: Some(clamp()),
            ..Default::default()
        });
        l.jumpers[0].from = JumperEnd::Tap {
            tap: Tap::Span(ohl_line::SpanPointRef {
                section: "S".into(),
                point: "P".into(),
            }),
        };
        l.jumpers[0].length = Some(12.0);
    });
    add(ON_A_JUMPER, &|l| {
        let mut second = l.jumpers[0].clone();
        l.jumpers[0].points = vec![ohl_line::JumperPoint {
            label: "Q".into(),
            at: ohl_line::JumperPlace::Fraction(0.25),
            object: Some(clamp()),
            ..Default::default()
        }];
        string(&mut l.jumpers[0]);
        second.id = "K".into();
        second.to = JumperEnd::Tap {
            tap: Tap::Jumper {
                jumper: "J".into(),
                point: "Q".into(),
            },
        };
        second.length = Some(4.0);
        l.jumpers.push(second);
    });
    out
}

/// A clamp without a weight, for a tap.
fn clamp() -> ohl_line::objects::LineObject {
    ohl_line::objects::LineObject {
        kind: ohl_line::objects::ObjectKind::Clamp,
        ..Default::default()
    }
}

/// A marker ball of 0.6 m a quarter along the jumper.
fn a_ball() -> Vec<ohl_line::JumperPoint> {
    vec![ohl_line::JumperPoint {
        label: "B".into(),
        at: ohl_line::JumperPlace::Fraction(0.25),
        object: Some(ohl_line::objects::LineObject {
            weight: 90.0,
            shape: ohl_line::objects::Shape::Sphere { diameter: 0.6 },
            ..Default::default()
        }),
        ..Default::default()
    }]
}

/// Whatever holds a jumper, the structures together take the same: a support
/// moves loads between the points, it neither makes nor loses any. So the
/// loads with the jumper led through its supports are those of the same line
/// with the jumper hanging free beside them (its supports then hang alone,
/// with their own weight and wind). Nor do they depend on how the jumper's
/// loads are shared: the estimate and the jumper's own pull give one sum. In
/// still air, wind from both sides and at an angle, ice; with an alignment and
/// without.
///
/// (The wind acts square to the jumper: one whose end swings in the wind lies
/// in another direction there, and catches another wind, than as the estimate
/// takes it, in still air. By hand for the jumper from the conductor's clamp,
/// 11 m, its end swung 1.8 m: 6 N along and 13 N across. So where the solved
/// jumper's forces are taken there, they are compared with those of the free
/// one solved, within 3 N, as the clamp swings a few centimetres further with
/// one than with the other. On a jumper led through a string another hangs
/// lower and less far out than on a free one: with either option its own pull
/// goes on the point fixed to the structure, and in wind it is compared within
/// 5 N of the 56 N the wind puts on its 4 m.)
#[test]
fn every_outside_force_on_a_jumper_reaches_the_structures_once() {
    let mut wrong = Vec::new();
    for (name, line) in kinds() {
        for route in [true, false] {
            let line = if route {
                on_a_route(line.clone())
            } else {
                line.clone()
            };
            let mut free = line.clone();
            for j in &mut free.jumpers {
                j.edit_supports(|c| c.clear());
            }
            let of = |l: &Line, loads: JumperLoads| {
                let mut l = l.clone();
                l.solver.jumper_loads = loads;
                total(&l)
            };
            let [estimated, solved] =
                [JumperLoads::Estimate, JumperLoads::Pull].map(|loads| of(&free, loads));
            for loads in JumperLoads::ALL {
                let swings = name == FROM_THE_CLAMP_HELD
                    || name == FROM_THE_CLAMP && loads == JumperLoads::Pull;
                let expected = if swings { &solved } else { &estimated };
                for ((w, got), all) in weather().iter().zip(of(&line, loads)).zip(expected) {
                    let off = [0, 1, 2].map(|k| got[k] - all[k]);
                    let size = off.iter().map(|x| x * x).sum::<f64>().sqrt();
                    let said = format!(
                        "{name}, route {route}, {}, {}: {off:.1?} N",
                        loads.as_str(),
                        w.name
                    );
                    let wind = w.wind_pressure.si() > 0.0;
                    let within = match name {
                        ON_A_JUMPER if wind => 5.0,
                        _ if swings && wind => 3.0,
                        _ => 1.0,
                    };
                    if size > within {
                        wrong.push(said);
                    }
                }
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// A ball on a jumper catches the same wind on a line without an alignment as
/// with one (before 2026-12-27 none there), and more of it blows the jumper
/// the way the wind on its wire does, whichever way the jumper was entered. By
/// hand: 500 Pa on the ball's circle times its drag coefficient.
#[test]
fn a_ball_on_a_jumper_catches_the_wind_without_an_alignment() {
    let across = |ball: bool, route: bool, turned: bool| -> Vec<f64> {
        let mut l = line();
        if ball {
            l.jumpers[0].points = a_ball();
        }
        if turned {
            let j = &mut l.jumpers[0];
            std::mem::swap(&mut j.from, &mut j.to);
        }
        if route {
            l = on_a_route(l);
        }
        total(&l)[1..4].iter().map(|f| f[1]).collect()
    };
    let mut ball = line();
    ball.jumpers[0].points = a_ball();
    let object = ball.jumpers[0].points[0].object.clone().unwrap();
    let cable = library().get("acsr-drake-26-7").unwrap().diameter.si();
    let push = object.bundle_forces(&weather()[1], cable, 1)[1];
    assert!(push > 50.0, "{push}");
    let of = |route, turned| -> Vec<f64> {
        (across(true, route, turned).iter())
            .zip(across(false, route, turned))
            .map(|(a, b)| a - b)
            .collect()
    };
    let near = |got: &[f64], want: [f64; 2]| {
        let off = got.iter().zip(want).map(|(a, b)| (a - b).abs());
        assert!(off.fold(0.0, f64::max) < 0.5, "{got:?} for {want:?}");
    };
    // The wind from the right and from the left; at an angle across, as on
    // all that has no line to be measured from.
    for turned in [false, true] {
        near(&of(true, turned)[..2], [push, -push]);
    }
    near(&of(false, false)[..2], [push, -push]);
    near(&of(false, true)[..2], [-push, push]);
    assert!((of(false, false)[2].abs() - push).abs() < 0.5);
}
