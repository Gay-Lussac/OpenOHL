// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Objects on the spans (marker balls, weights, dampers), and how near a
//! span comes to what stands beside it.

mod common;

use common::{drop_of, example, library, section};
use ohl_core::budget::Budget;
use ohl_core::units::Stress;
use ohl_ice_drop::{Beside, Jump, NoResult, ObjectIce, Options, jump, jump_beside, prepare};
use ohl_line::objects::{LineObject, Shape};
use ohl_line::{Line, SpanPlace, SpanPoint, SpreadObject};
use ohl_weather::{WindDirection, WindSide};

/// The example line with these objects (span, share of it, object) on S2.
fn with(objects: &[(usize, f64, LineObject)]) -> Line {
    let mut line = example();
    let s = line.sections.iter_mut().find(|s| s.id == "S2").unwrap();
    s.span_points = objects
        .iter()
        .enumerate()
        .map(|(k, (span, at, object))| SpanPoint {
            label: format!("P{k}"),
            span: *span,
            at: SpanPlace::at_fraction(*at),
            object: Some(object.clone()),
            ..Default::default()
        })
        .collect();
    line
}

fn ball(weight: f64, diameter: f64) -> LineObject {
    LineObject::body(weight, Shape::Sphere { diameter })
}

fn run(line: &Line, load: f64, shed: &[usize], options: &Options) -> Result<Jump, NoResult> {
    let (s, library) = (section(line, "S2"), library());
    let cable = library.get(&s.cable).unwrap();
    let (iced, after) = drop_of(load, 4, shed);
    jump(line, s, cable, &iced, &after, options, &Budget::new())
}

/// With objects on it the wire starts where the line's own solve with the
/// ice puts it (else there is no result) and comes to rest where its solve
/// after the drop does; in the wind too, and with a constant force.
#[test]
fn with_objects_it_starts_and_ends_at_the_lines_own_solves() {
    let mut pulled = LineObject::clamp(80.0);
    (pulled.force_across, pulled.force_along) = (400.0, -150.0);
    let line = with(&[
        (1, 0.31, ball(300.0, 0.6)),
        (1, 0.31, LineObject::clamp(20.0)),
        (1, 0.72, pulled),
        (2, 0.004, LineObject::clamp(60.0)),
        (3, 0.5, ball(50.0, 0.0)),
    ]);
    let j = run(&line, 20.0, &[1], &Options::default()).unwrap();
    println!("{:?}", j.proof);
    assert!(j.proof.rest_off < 0.01, "{:?}", j.proof);
    assert!(j.notes.iter().any(|n| n.contains("falls with the wire's")));
    // The wind from each side, on the wire and on the ball.
    let (s, library) = (section(&line, "S2"), library());
    let cable = library.get(&s.cable).unwrap();
    for side in [WindSide::Left, WindSide::Right] {
        let (mut iced, mut after) = drop_of(20.0, 4, &[1]);
        for c in [&mut iced.base, &mut after.base]
            .into_iter()
            .chain(after.spans.values_mut())
        {
            c.wind_pressure = Stress::from_si(300.0);
            c.wind_from = side;
        }
        let j = jump(
            &line,
            s,
            cable,
            &iced,
            &after,
            &Options::default(),
            &Budget::new(),
        )
        .unwrap();
        println!("{side:?} {:?}", j.proof);
        assert!(j.proof.rest_off < 0.01, "{:?}", j.proof);
    }
}

/// An object without weight changes nothing but by the rounding of the
/// solves; a heavy one hangs lower at its place, and holds the jump down
/// there.
#[test]
fn an_object_counts_by_its_weight_and_mass() {
    let one = |object| run(&with(&[(1, 0.5, object)]), 20.0, &[1], &Options::default()).unwrap();
    let none = run(&with(&[]), 20.0, &[1], &Options::default()).unwrap();
    let nothing = one(LineObject::clamp(0.0));
    let heavy = one(LineObject::clamp(1000.0));
    let middle = |j: &Jump| {
        let s = &j.spans[1];
        let n = s.iced.len() / 2;
        (s.iced[n][2], s.highest[n].0)
    };
    assert!((nothing.spans[1].rise - none.spans[1].rise).abs() < 1e-3);
    assert!(middle(&heavy).0 < middle(&none).0 - 0.3);
    assert!(middle(&heavy).1 < middle(&none).1 - 0.3);
}

/// The ice of an object that stays on it holds the wire lower at rest than
/// if it falls, and the result says which was taken.
#[test]
fn the_ice_on_an_object_falls_or_stays() {
    let line = with(&[(1, 0.5, ball(60.0, 0.6))]);
    let of = |objects| {
        let options = Options {
            objects,
            ..Options::default()
        };
        run(&line, 40.0, &[1], &options).unwrap()
    };
    let (falls, stays) = (of(ObjectIce::Falls), of(ObjectIce::Stays));
    let rest = |j: &Jump| j.spans[1].rest[j.spans[1].rest.len() / 2][2];
    assert!(rest(&stays) < rest(&falls) - 0.05);
    assert!(stays.notes.iter().any(|n| n.contains("stays on them")));
}

/// What it does not take is refused by name.
#[test]
fn what_it_does_not_take_is_refused() {
    let why = |r: Result<Jump, NoResult>| match r {
        Err(NoResult::Refused(m)) => m,
        other => panic!("{other:?}"),
    };
    let mut spread = with(&[(1, 0.2, ball(0.0, 0.0)), (1, 0.4, ball(0.0, 0.0))]);
    let s = spread.sections.iter_mut().find(|s| s.id == "S2").unwrap();
    s.spreads = vec![SpreadObject {
        from: "P0".into(),
        to: "P1".into(),
        load: 5.0,
        ..Default::default()
    }];
    let m = why(run(&spread, 20.0, &[1], &Options::default()));
    assert!(
        m.contains("section S2") && m.contains("a load spread along"),
        "{m}"
    );
    // A wind at an angle on a ball.
    let line = with(&[(1, 0.5, ball(60.0, 0.6))]);
    let (s, library) = (section(&line, "S2"), library());
    let cable = library.get(&s.cable).unwrap();
    let (mut iced, mut after) = drop_of(20.0, 4, &[1]);
    for c in [&mut iced.base, &mut after.base]
        .into_iter()
        .chain(after.spans.values_mut())
    {
        c.wind_pressure = Stress::from_si(300.0);
        c.wind_direction = Some(WindDirection::Angle(40.0));
    }
    let m = why(jump(
        &line,
        s,
        cable,
        &iced,
        &after,
        &Options::default(),
        &Budget::new(),
    ));
    assert!(
        m.contains("at an angle on the object at the point P0"),
        "{m}"
    );
}

/// How near a span comes to a level plane above it: never less near than
/// its highest place says, and little more than what the wire moves between
/// two looks; as it was where it only rises from below.
#[test]
fn how_near_it_comes_to_what_stands_beside_it() {
    let line = example();
    let (s, library) = (section(&line, "S2"), library());
    let cable = library.get(&s.cable).unwrap();
    let (iced, after) = drop_of(20.0, 4, &[1]);
    let (options, budget) = (Options::default(), Budget::new());
    let p = prepare(&line, s, cable, &iced, &after, &options, &budget).unwrap();
    let plane = |z: f64| {
        move |a: [f64; 3], b: [f64; 3]| {
            let on = if (a[2] - z).abs() <= (b[2] - z).abs() {
                a
            } else {
                b
            };
            ((on[2] - z).abs(), [on, [on[0], on[1], z]])
        }
    };
    let (above, below) = (plane(1000.0), plane(0.0));
    let j = jump_beside(
        &p,
        &options,
        &[
            Beside {
                span: 1,
                distance: &above,
            },
            Beside {
                span: 1,
                distance: &below,
            },
        ],
        &budget,
    )
    .unwrap();
    let span = &j.spans[1];
    let top = span.highest.iter().map(|h| h.0).fold(f64::MIN, f64::max);
    let low = span.iced.iter().map(|p| p[2]).fold(f64::MAX, f64::min);
    let [up, down] = &j.nearest[..] else {
        panic!("{:?}", j.nearest)
    };
    println!("{up:?}\n{down:?}\n{top} {low} {:?}", j.proof);
    assert!(up.distance <= 1000.0 - top + 1e-9);
    assert!(up.distance >= 1000.0 - top - 0.05);
    assert!((up.places[1][2] - 1000.0).abs() < 1e-9 && up.time > 0.0);
    assert!(down.distance <= low + 1e-9 && down.distance >= low - 0.05);
    // Each has the wire of that moment, in 64 bars at most.
    for (near, far) in [(up, 1000.0), (down, 0.0)] {
        assert!((3..=65).contains(&near.shape.len()));
        let of = near.shape.iter().map(|p| (p[2] - far).abs());
        let nearest = of.fold(f64::MAX, f64::min);
        assert!((nearest - near.distance).abs() < 0.05, "{nearest} {near:?}");
    }
    // Asking changes nothing of the rest.
    let alone = ohl_ice_drop::jump_of(&p, &options, &budget).unwrap();
    assert_eq!(alone.spans, j.spans);
    assert_eq!(alone.strings, j.strings);
}

/// Not a check but the numbers behind a decision: does the wire come higher
/// where the ice on its objects falls, or where it stays?
#[test]
#[ignore = "a table"]
fn table_of_the_ice_on_the_objects() {
    println!("load, balls, shed: per span the height over the iced wire's top; falls, stays");
    let mut balls = vec![];
    for (name, at) in [
        ("one in the middle", &[0.5][..]),
        ("one at a quarter", &[0.25]),
        ("three", &[0.25, 0.5, 0.75]),
        ("near the clamps", &[0.03, 0.97]),
    ] {
        for (size, weight) in [(0.6, 60.0), (0.2, 100.0)] {
            balls.push((
                format!("{name}, {size} m"),
                at.iter()
                    .map(|&a| (1, a, ball(weight, size)))
                    .collect::<Vec<_>>(),
            ));
        }
    }
    for load in [10.0, 40.0] {
        for (name, objects) in &balls {
            let line = with(objects);
            for shed in [&[1][..], &[0, 1, 2, 3]] {
                let of = |objects| {
                    let options = Options {
                        objects,
                        ..Options::default()
                    };
                    run(&line, load, shed, &options)
                };
                match (of(ObjectIce::Falls), of(ObjectIce::Stays)) {
                    (Ok(a), Ok(b)) => {
                        let cells: Vec<String> = a
                            .spans
                            .iter()
                            .zip(&b.spans)
                            .map(|(a, b)| {
                                let side = |s: &ohl_ice_drop::SpanJump| {
                                    s.sideways.iter().map(|s| s.0).fold(0.0, f64::max)
                                };
                                format!(
                                    "{:.3}/{:.3} (aside {:.2}/{:.2})",
                                    a.rise,
                                    b.rise,
                                    side(a),
                                    side(b)
                                )
                            })
                            .collect();
                        println!(
                            "{load} N/m, {name}, shed {}: {}",
                            shed.len(),
                            cells.join("; ")
                        );
                    }
                    (a, b) => println!("{load} {name} {}: {:?} {:?}", shed.len(), a.err(), b.err()),
                }
            }
        }
    }
}
