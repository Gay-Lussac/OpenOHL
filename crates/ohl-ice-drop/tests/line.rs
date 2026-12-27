// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The jump of the example line's sections.

mod common;

use common::{drop_of, example, library, section};
use std::path::Path;
use std::time::Duration;

use ohl_cables::Cable;
use ohl_core::budget::{Budget, CancelToken};
use ohl_core::units::Temperature;
use ohl_ice_drop::{Damping, Jump, NoResult, Options, Stretch, jump};
use ohl_line::condition::Calculation;
use ohl_line::{Line, Stringing};
use ohl_weather::WeatherCase;

fn run(
    line: &Line,
    id: &str,
    cable: &Cable,
    load: f64,
    shed: &[usize],
    options: &Options,
) -> Result<Jump, NoResult> {
    let s = section(line, id);
    let (iced, after) = drop_of(load, s.points.len() - 1, shed);
    jump(line, s, cable, &iced, &after, options, &Budget::new())
}

/// The chain starts where the line's own solve puts the iced wire and comes
/// to rest where its solve after the drop does (a straight law: the same
/// wire), and what it says is whole: the span that sheds rises past its
/// rest, every pull starts at the solve's.
#[test]
fn the_example_section_starts_and_ends_at_the_lines_own_solves() {
    let (line, library) = (example(), library());
    let cable = library.get("acsr-drake-26-7").unwrap();
    for shed in [&[1][..], &[0, 1, 2, 3]] {
        let j = run(&line, "S2", cable, 20.0, shed, &Options::default()).unwrap();
        println!("{:?}", j.proof);
        for s in &j.spans {
            let (pull, pull_time) = s.pull.unwrap();
            println!(
                "shed {} rise {:.3} at {:.2} t {:.2}, rest {:.3}; pull {:.0} to {:.0} N at {:.2} \
                 slack {}",
                s.shed,
                s.rise,
                s.rise_at,
                s.rise_time,
                s.rise_at_rest,
                s.pull_iced,
                pull,
                pull_time,
                s.slack
            );
        }
        for s in &j.strings {
            let most = s.most.unwrap();
            println!(
                "{} {} dead end {}: {:.0} to {:.0} N at {:.2} {:?}",
                s.structure, s.label, s.dead_end, s.iced, most.pull, most.time, most.force
            );
        }
        assert!(j.proof.rest_off < 0.01, "{:?}", j.proof);
        assert!(j.proof.energy <= 1e-3 && j.proof.change <= 0.025);
        for (k, s) in j.spans.iter().enumerate() {
            assert_eq!(s.shed, shed.contains(&k));
            if s.shed {
                assert!(
                    s.rise > 1.5 * s.rise_at_rest,
                    "{} {}",
                    s.rise,
                    s.rise_at_rest
                );
            }
            assert!(s.pull.unwrap().0 >= s.pull_iced);
        }
        assert_eq!(j.strings.len(), 5);
        assert_eq!(j.strings.iter().filter(|s| s.dead_end).count(), 2);
        assert!(j.notes.iter().any(|n| n.starts_with("No damping")));
        assert!(j.notes.iter().any(|n| n.contains("twice as fine")));
    }
}

/// What a result leaves out on the unsafe side is said with it: several
/// spans at once, followed for a short time; a wire with curves, or without.
#[test]
fn the_notes_say_what_can_be_unsafe() {
    let (mut line, library) = (example(), library());
    let has = |j: &Jump, words: &str| j.notes.iter().any(|n| n.contains(words));
    let drake = library.get("acsr-drake-26-7").unwrap();
    let j = run(&line, "S3", drake, 20.0, &[0], &Options::default()).unwrap();
    assert!(!has(&j, "several spans shed") && !has(&j, "carried more before"));
    assert!(has(&j, "the structures do not move") && has(&j, "falls at the same moment"));
    let j = run(&line, "S2", drake, 20.0, &[0, 1, 2, 3], &Options::default()).unwrap();
    assert!(j.proof.periods < 10.0 && has(&j, "several spans shed"));
    let curved = library.get("us-acsr-drake").unwrap();
    for s in &mut line.sections {
        s.stringing = Stringing::Tension {
            horizontal_tension: 15e3,
            temperature: 15.0,
            condition: Default::default(),
        };
    }
    let mut options = Options::default();
    let own = run(&line, "S3", curved, 20.0, &[0], &options).unwrap();
    assert!(has(&own, "carried more before is stiffer"));
    options.stretch = Stretch::FinalModulus;
    let straight = run(&line, "S3", curved, 20.0, &[0], &options).unwrap();
    assert!(has(&straight, "its final modulus. Left out"));
    let pull = |j: &Jump| j.spans[0].pull.unwrap().0;
    assert!(pull(&straight) >= pull(&own));
}

/// The same input gives the same result to the last digit, alone or with
/// others at the same time.
#[test]
fn the_same_input_gives_the_same_digits() {
    let (line, library) = (example(), library());
    let cable = library.get("acsr-drake-26-7").unwrap();
    let one = || run(&line, "S3", cable, 20.0, &[0], &Options::default()).unwrap();
    let alone = one();
    let together: Vec<Jump> = std::thread::scope(|s| {
        let all: Vec<_> = (0..3).map(|_| s.spawn(one)).collect();
        all.into_iter().map(|t| t.join().unwrap()).collect()
    });
    for t in together {
        assert_eq!(t, alone);
        assert_eq!(format!("{t:?}"), format!("{alone:?}"));
    }
}

/// What it does not take is refused by name, with what to do.
#[test]
fn a_refused_section_says_why_and_what_to_do() {
    let (mut line, library) = (example(), library());
    let cable = library.get("acsr-drake-26-7").unwrap().clone();
    let why =
        |line: &Line, id: &str, options: &Options| match run(line, id, &cable, 20.0, &[0], options)
        {
            Err(NoResult::Refused(m)) => m,
            other => panic!("{other:?}"),
        };
    let none = Options::default();
    let m = why(&line, "S1", &none);
    assert!(
        m.contains("section S1") && m.contains("objects") && m.contains("simplified"),
        "{m}"
    );
    let s = line.sections.iter_mut().find(|s| s.id == "S2").unwrap();
    s.calculation = Calculation::INITIAL_RS;
    let m = why(&line, "S2", &none);
    assert!(
        m.contains("ruling span") && m.contains("finite elements"),
        "{m}"
    );
    let damping = |share: f64, source: &str| Options {
        damping: Some(Damping {
            share,
            source: source.into(),
        }),
        ..Options::default()
    };
    let m = why(&line, "S3", &damping(0.01, " "));
    assert!(m.contains("no source"), "{m}");
    let m = why(&line, "S3", &damping(1.5, "a book"));
    assert!(m.contains("from 0 to below 1"), "{m}");
    match run(&line, "S3", &cable, 20.0, &[], &none) {
        Err(NoResult::Refused(m)) => assert!(m.contains("no span sheds"), "{m}"),
        other => panic!("{other:?}"),
    }
}

/// The time limit and Stop end it, with no number.
#[test]
fn the_time_limit_and_stop_end_it() {
    let (line, library) = (example(), library());
    let cable = library.get("acsr-drake-26-7").unwrap();
    let s = section(&line, "S3");
    let (iced, after) = drop_of(20.0, 2, &[0]);
    let p = ohl_ice_drop::prepare(
        &line,
        s,
        cable,
        &iced,
        &after,
        Stretch::AsSolved,
        &Budget::new(),
    )
    .unwrap();
    let token = CancelToken::new();
    token.cancel();
    for budget in [
        Budget::new().time_limit(Duration::ZERO),
        Budget::new().cancel_token(token),
    ] {
        let r = ohl_ice_drop::jump_of(&p, &Options::default(), &budget);
        assert!(matches!(r, Err(NoResult::Stopped(_))), "{r:?}");
    }
    // Within a run too, not only before it.
    let limit = Duration::from_millis(50);
    let t = std::time::Instant::now();
    let long = |b: &Budget| -> Result<(), NoResult> {
        loop {
            ohl_ice_drop::jump_of(&p, &Options::default(), b)?;
        }
    };
    let r = long(&Budget::new().time_limit(limit));
    assert!(matches!(r, Err(NoResult::Stopped(_))), "{r:?}");
    assert!(t.elapsed() < Duration::from_secs(60));
}

/// Damping of one's own lowers the jump, and the result says whose it is.
#[test]
fn a_damping_of_ones_own_lowers_the_jump_and_is_named() {
    let (line, library) = (example(), library());
    let cable = library.get("acsr-drake-26-7").unwrap();
    let options = Options {
        damping: Some(Damping {
            share: 0.05,
            source: "invented for this test".into(),
        }),
        ..Options::default()
    };
    let with = run(&line, "S3", cable, 20.0, &[0], &options).unwrap();
    let without = run(&line, "S3", cable, 20.0, &[0], &Options::default()).unwrap();
    assert!(with.spans[0].rise < without.spans[0].rise);
    assert!(with.spans[0].rise > with.spans[0].rise_at_rest);
    assert!(
        with.notes
            .iter()
            .any(|n| n.contains("invented for this test"))
    );
}

/// An invented steel-cored wire whose aluminium stretches for good: slack
/// below about 13 kN once it has carried the ice.
const TWO_PARTS: &str = r#"
format = "ohl-wire"
version = 1
[[cable]]
id = "two-parts"
name = "invented steel-cored wire"
kind = "acsr"
model = "nonlinear"
source = "invented for a test"
diameter = "28.1 mm"
mass_per_length = "1.628 kg/m"
rated_tensile_strength = "139 kN"
[cable.outer]
area = "402.9 mm²"
modulus = "55 GPa"
thermal_expansion = 23.0e-6
strands = 26
[cable.outer.stress_strain]
strain = "percent"
stress_unit = "MPa"
initial = [0.0, 480.0, -450.0]
creep = [0.0, 300.0, -250.0]
final_modulus = 620.0
[cable.core]
area = "65.6 mm²"
modulus = "190 GPa"
thermal_expansion = 11.5e-6
strands = 7
"#;

/// Not a check but the numbers behind the theory page: what the wire's
/// stretch and the dead ends' swinging do to the jump and the pulls.
#[test]
#[ignore = "a table for the theory page"]
fn table_of_the_stretch_and_the_dead_ends() {
    let mut library = library();
    library
        .add_toml(Path::new("invented.ohlw"), TWO_PARTS)
        .unwrap();
    let base = example();
    for (id, tension, calculation) in [
        ("acsr-drake-26-7", 25e3, Calculation::INITIAL_FE),
        ("us-acsr-drake", 15e3, Calculation::INITIAL_FE),
        ("two-parts", 18e3, Calculation::INITIAL_FE),
    ] {
        let cable = library.get(id).unwrap();
        let mut line = base.clone();
        line.condition_cases.creep = Some(WeatherCase::still(
            "everyday",
            Temperature::from_celsius(10.0),
        ));
        for s in &mut line.sections {
            s.calculation = calculation;
            s.stringing = Stringing::Tension {
                horizontal_tension: tension,
                temperature: 15.0,
                condition: Default::default(),
            };
        }
        for load in [20.0, 60.0] {
            for shed in [&[0, 1, 2, 3][..], &[1]] {
                for (stretch, held_ends) in [
                    (Stretch::AsSolved, false),
                    (Stretch::AsSolved, true),
                    (Stretch::OuterSlack, false),
                    (Stretch::FinalModulus, false),
                ] {
                    let options = Options {
                        stretch,
                        held_ends,
                        damping: None,
                    };
                    let head = format!(
                        "{id} {:.0} kN {} {load} N/m shed {} {stretch:?} held {held_ends}",
                        tension / 1e3,
                        calculation.label(),
                        shed.len()
                    );
                    match run(&line, "S2", cable, load, shed, &options) {
                        Err(e) => println!("{head}: {e}"),
                        Ok(j) => {
                            let s = j
                                .spans
                                .iter()
                                .max_by(|a, b| a.rise.total_cmp(&b.rise))
                                .unwrap();
                            let most = |dead: bool| {
                                j.strings
                                    .iter()
                                    .filter(|s| s.dead_end == dead)
                                    .map(|s| s.most.map_or(f64::NAN, |m| m.pull / 1e3))
                                    .fold(0.0, f64::max)
                            };
                            println!(
                                "{head}: rise {:.3} m (at rest {:.3}), wire {:.1} to {:.1} \
                                     kN, strings {:.1} dead ends {:.1} kN, slack {}, {} bars \
                                     {} periods, late {:.1} % rest off {:.3} m step {:.2} ms",
                                s.rise,
                                s.rise_at_rest,
                                s.pull_iced / 1e3,
                                j.spans
                                    .iter()
                                    .map(|s| s.pull.map_or(f64::NAN, |p| p.0 / 1e3))
                                    .fold(0.0, f64::max),
                                most(false),
                                most(true),
                                j.spans.iter().any(|s| s.slack),
                                j.proof.bars,
                                j.proof.periods,
                                100.0 * j.proof.late,
                                j.proof.rest_off,
                                1e3 * j.proof.step,
                            );
                        }
                    }
                }
            }
        }
    }
}
