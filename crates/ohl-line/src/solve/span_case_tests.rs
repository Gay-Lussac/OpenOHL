// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Tests of the cases solved per span against the ruling span and the
//! finite elements.

use super::*;
use crate::condition::Calculation;
use ohl_core::units::{Length, Stress, Temperature};
use std::path::Path;

fn library() -> ohl_cables::Library {
    ohl_cables::Library::load(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../libraries/cables"))
        .unwrap()
}

fn iced(t: f64, ice_mm: f64, wind: f64) -> WeatherCase {
    WeatherCase {
        ice_thickness: Length::from_millimeters(ice_mm),
        wind_pressure: Stress::from_pascals(wind),
        ..WeatherCase::still("iced", Temperature::from_celsius(t))
    }
}

/// Every span in the section's case: the section solved bit for bit
/// as with its one case — every section of the example (rolling,
/// clipped, marker balls, jumpers), still, hot, iced and windy; also
/// with a span given the section's case as its own.
#[test]
fn one_case_for_every_span_is_the_section_solved_as_before() {
    let line = crate::tests::example();
    let lib = library();
    let budget = default_fe_budget();
    let cases = [
        WeatherCase::still("15", Temperature::from_celsius(15.0)),
        WeatherCase::still("80", Temperature::from_celsius(80.0)),
        iced(-5.0, 20.0, 400.0),
    ];
    let mut solved = 0;
    for case in &cases {
        for section in &line.sections {
            let cable = lib.get(&section.cable).unwrap();
            let one = solve_section(&line, section, cable, case, &budget);
            let all = SpanCases::uniform(case.clone());
            let uniform = solve_section_span_cases(&line, section, cable, &all, &budget);
            let given = all.clone().with_span(0, case.clone());
            assert!(given.is_uniform());
            let own = solve_section_span_cases(&line, section, cable, &given, &budget);
            match (one, uniform, own) {
                (Ok(a), Ok(b), Ok(c)) => {
                    assert_eq!(a, b, "{} {}", section.id, case.name);
                    assert_eq!(a, c, "{} {}", section.id, case.name);
                    solved += 1;
                }
                (Err(a), Err(b), Err(c)) => {
                    assert_eq!(a.to_string(), b.to_string());
                    assert_eq!(a.to_string(), c.to_string());
                }
                (a, b, c) => panic!("{a:?}\n{b:?}\n{c:?}"),
            }
        }
    }
    assert!(solved >= 3 * line.sections.len() - 1, "{solved}");
}

/// One span iced (10 mm, −5 °C) in a section otherwise bare at −5 °C:
/// that span sags more and is the only one with the iced radius; its
/// tension rises, the strings at its ends swing into it (its clamps
/// move towards its middle), and the neighbours are pulled tighter
/// too. With wind, the iced span is blown further than the same span
/// bare in the same wind (the wind on its iced diameter).
#[test]
fn one_iced_span_sags_and_pulls_its_strings_in() {
    let mut line = crate::tests::example();
    line.sections[0].clear_point_loads();
    let lib = library();
    let section = &line.sections[0];
    let cable = lib.get(&section.cable).unwrap();
    let budget = default_fe_budget();
    let bare = iced(-5.0, 0.0, 0.0);
    let k = 1;
    let base = solve_section(&line, section, cable, &bare, &budget).unwrap();
    let cases = SpanCases::uniform(bare.clone()).with_span(k, iced(-5.0, 10.0, 0.0));
    assert!(!cases.is_uniform());
    let one = solve_section_span_cases(&line, section, cable, &cases, &budget).unwrap();
    assert!(one.spans[k].sag > base.spans[k].sag + 0.1);
    let r_bare = cable.diameter.si() / 2.0;
    for (s, span) in one.spans.iter().enumerate() {
        let r = if s == k { r_bare + 0.01 } else { r_bare };
        assert!((span.surface_radius - r).abs() < 1e-12, "{s}");
        assert!(
            span.horizontal_tension > base.spans[s].horizontal_tension,
            "{s}"
        );
    }
    // The clamps at the iced span's ends move towards its middle.
    let at = |s: &SectionShape, i: usize| v(s.clamps[i]);
    let towards = |i: usize, j: usize| {
        let d = (at(&one, j) - at(&one, i)).xy().normalize();
        (at(&one, i) - at(&base, i)).xy().dot(&d)
    };
    assert!(towards(k, k + 1) > 0.01, "{}", towards(k, k + 1));
    assert!(towards(k + 1, k) > 0.01, "{}", towards(k + 1, k));
    // Wind on the iced diameter: blown further than bare in the same
    // wind.
    let windy = iced(-5.0, 0.0, 400.0);
    let blown_bare = solve_section(&line, section, cable, &windy, &budget).unwrap();
    let cases = SpanCases::uniform(windy.clone()).with_span(k, iced(-5.0, 10.0, 400.0));
    let blown = solve_section_span_cases(&line, section, cable, &cases, &budget).unwrap();
    let out = |s: &SectionShape| {
        let chord = (v(s.clamps[k]) + v(s.clamps[k + 1])) / 2.0;
        (v(s.spans[k].mid_point) - chord).xy().norm()
    };
    assert!(
        out(&blown) > out(&blown_bare),
        "{} {}",
        out(&blown),
        out(&blown_bare)
    );
}

/// The ruling span has one tension for all spans: spans in different
/// cases are refused; in one case they solve.
#[test]
fn the_ruling_span_takes_one_case_only() {
    let mut line = crate::tests::example();
    line.sections[0].clear_point_loads();
    line.sections[0].calculation = Calculation::INITIAL_RS;
    let lib = library();
    let cable = lib.get(&line.sections[0].cable).unwrap();
    let bare = iced(-5.0, 0.0, 0.0);
    let budget = default_fe_budget();
    let all = SpanCases::uniform(bare.clone());
    let section = &line.sections[0];
    assert!(solve_section_span_cases(&line, section, cable, &all, &budget).is_ok());
    let one = all.with_span(1, iced(-5.0, 10.0, 0.0));
    let e = solve_section_span_cases(&line, section, cable, &one, &budget).unwrap_err();
    assert!(e.to_string().contains("finite-element"), "{e}");
}

/// A jumper between a span with a load case's own ice and wind × 1.5 and
/// one without (× 1): it takes the larger at its ends, its load as in the
/// weather case × 1.5 (decided 2026-11-30); the ice part of its end
/// loads is 1.5 times the case's (an ice load per metre: by hand). Rules
/// below 1 on both ends: the larger of the two. No section at its ends
/// with a case's own weather: none (as before).
#[test]
fn a_jumper_takes_the_larger_of_its_spans_factors() {
    use ohl_core::units::ForcePerLength;
    let line = crate::tests::example();
    let lib = library();
    let j = line.jumpers[0].clone();
    assert_eq!(line.jumper_case_factors(&j), None);
    let crate::JumperEnd::Wire(from) = &j.from else {
        panic!("{:?}", j.from)
    };
    let (k, s) = line
        .sections
        .iter()
        .enumerate()
        .find(|(_, s)| s.points.contains(from))
        .unwrap();
    let i = s.points.iter().position(|q| q == from).unwrap();
    let n = s.points.len() - 1;
    let spans: Vec<usize> = [i.checked_sub(1), (i < n).then_some(i)]
        .into_iter()
        .flatten()
        .collect();
    let with = |ice: f64, wind: f64| {
        let mut l = line.clone();
        l.sections[k].case_spans = spans
            .iter()
            .map(|&span| crate::CaseSpan {
                span,
                ice,
                wind,
                weight: 0.0,
            })
            .collect();
        l
    };
    let up = with(1.5, 1.5);
    assert_eq!(up.jumper_case_factors(&j), Some((1.5, 1.5)));
    // Below 1 on the one end, the other end's spans without: 1.
    assert_eq!(with(0.4, 0.6).jumper_case_factors(&j), Some((1.0, 1.0)));
    // Its load as in the weather case × 1.5, bit for bit (the end loads
    // between the wire points as given).
    let cable = lib.get(&j.cable).unwrap();
    let case = iced(-5.0, 10.0, 400.0);
    let scaled = case
        .with_wind_factor(1.5)
        .with_ice_load_factor(1.5, cable.diameter);
    let got = crate::jumper::end_loads(&up, &case, |id| lib.get(id));
    let want = crate::jumper::end_loads(&line, &scaled, |id| lib.get(id));
    assert!(!got.is_empty());
    assert_eq!(got, want);
    assert_ne!(
        got,
        crate::jumper::end_loads(&line, &case, |id| lib.get(id))
    );
    // By hand: an ice load of 10 N/m, no wind: the ice part of the
    // vertical end loads 1.5 times the case's.
    let still = iced(-5.0, 0.0, 0.0);
    let ice = WeatherCase {
        ice_load: Some(ForcePerLength::from_si(10.0)),
        ..still.clone()
    };
    let z = |l: &Line, c: &WeatherCase| -> Vec<f64> {
        crate::jumper::end_loads(l, c, |id| lib.get(id))
            .values()
            .map(|f| f[2])
            .collect()
    };
    let bare = z(&line, &still);
    let once = z(&line, &ice);
    let more = z(&up, &ice);
    for ((b, o), m) in bare.iter().zip(&once).zip(&more) {
        let (a, c) = (o - b, m - b);
        assert!(a < -1.0, "{a}");
        assert!((c / a - 1.5).abs() < 1e-12, "{c} {a}");
    }
    // Both ends below 1: the larger of the two.
    let mut both = with(0.4, 0.6);
    let crate::JumperEnd::Wire(to) = &j.to else {
        panic!("{:?}", j.to)
    };
    for s in &mut both.sections {
        let m = s.points.len() - 1;
        if let Some(i) = s.points.iter().position(|q| q == to)
            && s.case_spans.is_empty()
        {
            s.case_spans = [i.checked_sub(1), (i < m).then_some(i)]
                .into_iter()
                .flatten()
                .map(|span| crate::CaseSpan {
                    span,
                    ice: 0.7,
                    wind: 0.5,
                    weight: 0.0,
                })
                .collect();
        }
    }
    assert_eq!(both.jumper_case_factors(&j), Some((0.7, 0.6)));
}

/// A jumper takes the largest local ice factor of the spans next to its
/// ends, as the local wind (decided 2026-12-22); by hand: with an ice load
/// per metre, the ice part of its end loads is the factor times the
/// case's, not below the case's least load, a load case's own factor on
/// top. No local ice: as before, bit for bit.
#[test]
fn a_jumper_takes_the_local_ice_of_the_spans_next_to_it() {
    use ohl_core::units::ForcePerLength;
    let line = crate::tests::example();
    let lib = library();
    let j = line.jumpers[0].clone();
    let at: Vec<String> = [&j.from, &j.to]
        .into_iter()
        .flat_map(|e| line.end_structures(e))
        .collect();
    // On the spans next to the jumper, one factor in the first section
    // there, another in the others; 9 on every span farther off.
    let with = |first: f64, others: f64| {
        let mut l = line.clone();
        let mut f = first;
        for s in &mut l.sections {
            let near = |n: usize| at.contains(&s.points[n].structure);
            let spans = 0..s.points.len() - 1;
            s.ice_factors = spans
                .map(|span| crate::SpanWind {
                    span,
                    factor: if near(span) || near(span + 1) { f } else { 9.0 },
                })
                .collect();
            if (0..s.points.len()).any(near) {
                f = others;
            }
        }
        l
    };
    assert_eq!(line.jumper_local_ice_factor(&j), 1.0);
    let still = iced(-5.0, 0.0, 0.0);
    let ice = WeatherCase {
        ice_load: Some(ForcePerLength::from_si(10.0)),
        ..still.clone()
    };
    let least = WeatherCase {
        ice_load_min: Some(ForcePerLength::from_si(8.0)),
        ..ice.clone()
    };
    let z = |l: &Line, c: &WeatherCase| -> Vec<f64> {
        crate::jumper::end_loads(l, c, |id| lib.get(id))
            .values()
            .map(|f| f[2])
            .collect()
    };
    let (bare, once) = (z(&line, &still), z(&line, &ice));
    assert!(!bare.is_empty());
    for (first, others, case, want) in [
        (1.5, 1.2, &ice, 1.5),
        (1.2, 1.5, &ice, 1.5),
        (0.5, 0.6, &ice, 0.6),
        (0.5, 0.6, &least, 0.8),
        (1.5, 0.6, &least, 1.5),
    ] {
        let l = with(first, others);
        assert_eq!(l.jumper_local_ice_factor(&j), first.max(others));
        for ((b, o), m) in bare.iter().zip(&once).zip(z(&l, case)) {
            let (a, c) = (o - b, m - b);
            assert!(a < -1.0, "{a}");
            assert!((c / a - want).abs() < 1e-12, "{first} {others}: {c} {a}");
        }
    }
    // A section there without local ice counts 1.
    let mut one = with(0.5, 0.6);
    let k = (one.sections.iter())
        .position(|s| s.points.iter().any(|p| at.contains(&p.structure)))
        .unwrap();
    one.sections[k].ice_factors.clear();
    assert_eq!(one.jumper_local_ice_factor(&j), 1.0);
}
