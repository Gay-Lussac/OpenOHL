// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Tests of the local winds per span (roadmap O15) and of the broken
//! wire (roadmap O9; some subconductors of a bundle, roadmap O22 item 7).

use super::*;
use crate::condition::Calculation;
use crate::{SpanWind, parse_ice_factors, parse_wind_factors};
use ohl_core::units::{Length, Stress, Temperature};
use std::path::Path;

fn library() -> ohl_cables::Library {
    ohl_cables::Library::load(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../libraries/cables"))
        .unwrap()
}

fn windy(t: f64, ice_mm: f64, wind: f64) -> WeatherCase {
    WeatherCase {
        ice_thickness: Length::from_millimeters(ice_mm),
        wind_pressure: Stress::from_pascals(wind),
        ..WeatherCase::still("windy", Temperature::from_celsius(t))
    }
}

/// How far span `k`'s middle is blown off its chord, m.
fn blown(s: &SectionShape, k: usize) -> f64 {
    let chord = (v(s.clamps[k]) + v(s.clamps[k + 1])) / 2.0;
    (v(s.spans[k].mid_point) - chord).xy().norm()
}

/// The two level 300 m spans of the validation cases (spancases,
/// broken-wire): dead-end wire points fixed at (0, 0, 27) and
/// (600, 0, 27) m, a suspension string in the middle from (300, 0, 30) m,
/// 3 m, 800 N, 5e7 N; strung at 28 kN at 15 °C in the blocks. INVENTED.
pub(super) fn two_spans() -> (Line, Cable) {
    let cable: Cable = toml::from_str(
        r#"
id = "span-cases"
name = "Synthetic homogeneous test cable"
kind = "aaac"
source = "Synthetic test data, not a real conductor"
diameter = "28 mm"
mass_per_length = "1.6285 kg/m"
rated_tensile_strength = "120 kN"
outer = { area = "400 mm²", modulus = "86.6 GPa", thermal_expansion = 18.9e-6 }
"#,
    )
    .unwrap();
    let line = Line::from_json(
        r#"{
  "format": "ohl-line", "version": 6, "name": "two spans", "crs": "local",
  "structures": [
    {"id": "T1", "position": [0, 0, 0], "orientation_deg": -90,
     "wires": [{"label": "W1", "position": [0, 0, 27], "set": 1}]},
    {"id": "T2", "position": [300, 0, 0], "orientation_deg": -90,
     "points": [{"label": "A1", "position": [300, 0, 30]}],
     "strings": [{"label": "S1", "top": "A1", "wire": "W1", "length": 3.0,
                  "weight": 800.0, "stiffness": 5e7}],
     "wires": [{"label": "W1", "position": [300, 0, 27], "set": 1}]},
    {"id": "T3", "position": [600, 0, 0], "orientation_deg": -90,
     "wires": [{"label": "W1", "position": [600, 0, 27], "set": 1}]}
  ],
  "sections": [{"id": "S", "cable": "span-cases", "bundle": 1,
    "points": [{"structure": "T1", "set": 1}, {"structure": "T2", "set": 1},
               {"structure": "T3", "set": 1}],
    "stringing": {"kind": "tension", "horizontal_tension": 28000.0, "temperature": 15.0}}]
}"#,
    )
    .unwrap();
    (line, cable)
}

/// A factor of 1 given (or none) solves every section of the example
/// bit for bit as before, in still air and in wind.
#[test]
fn a_factor_of_one_changes_nothing() {
    let line = crate::tests::example();
    let lib = library();
    let budget = default_fe_budget();
    for case in [windy(15.0, 0.0, 0.0), windy(-5.0, 10.0, 450.0)] {
        for section in &line.sections {
            let cable = lib.get(&section.cable).unwrap();
            let mut ones = section.clone();
            ones.wind_factors = vec![SpanWind {
                span: 0,
                factor: 1.0,
            }];
            assert!(!ones.has_local_wind());
            let a = solve_section(&line, section, cable, &case, &budget);
            let b = solve_section(&line, &ones, cable, &case, &budget);
            match (a, b) {
                (Ok(a), Ok(b)) => assert_eq!(a, b, "{}", section.id),
                (Err(a), Err(b)) => assert_eq!(a.to_string(), b.to_string()),
                (a, b) => panic!("{a:?}\n{b:?}"),
            }
        }
    }
}

/// The same factor on every span is the case's wind times it: the
/// section solves as in that wind (to rounding), strings included.
#[test]
fn one_factor_on_every_span_is_the_case_times_it() {
    let (mut line, cable) = two_spans();
    let budget = default_fe_budget();
    let case = windy(10.0, 0.0, 500.0);
    let section = line.sections[0].clone();
    let plain = solve_section(
        &line,
        &section,
        &cable,
        &case.with_wind_factor(1.2),
        &budget,
    )
    .unwrap();
    line.sections[0].set_wind_factor(0, 1, 1.2);
    let local = solve_section(&line, &line.sections[0], &cable, &case, &budget).unwrap();
    for (a, b) in plain.spans.iter().zip(&local.spans) {
        assert!((a.horizontal_tension - b.horizontal_tension).abs() < 1e-6);
        for k in 0..3 {
            assert!((a.mid_point[k] - b.mid_point[k]).abs() < 1e-8);
        }
    }
    for (a, b) in plain
        .attachment_loads
        .iter()
        .flatten()
        .zip(local.attachment_loads.iter().flatten())
    {
        for k in 0..3 {
            assert!((a.force[k] - b.force[k]).abs() < 1e-6, "{a:?} {b:?}");
        }
    }
    // In still air a factor does nothing.
    let still = windy(10.0, 0.0, 0.0);
    let a = solve_section(&line, &section, &cable, &still, &budget).unwrap();
    let b = solve_section(&line, &line.sections[0], &cable, &still, &budget).unwrap();
    assert_eq!(a, b);
}

/// A factor on one span blows that span further (0: not at all) and
/// leaves the other nearly as in the case's wind; the string between
/// them takes the larger factor.
#[test]
fn a_factor_on_one_span_blows_that_span() {
    let (mut line, cable) = two_spans();
    let budget = default_fe_budget();
    let case = windy(10.0, 0.0, 500.0);
    let base = solve_section(&line, &line.sections[0], &cable, &case, &budget).unwrap();
    line.sections[0].set_wind_factor(0, 0, 1.5);
    let more = solve_section(&line, &line.sections[0], &cable, &case, &budget).unwrap();
    assert!(
        blown(&more, 0) > 1.2 * blown(&base, 0),
        "{} {}",
        blown(&more, 0),
        blown(&base, 0)
    );
    assert!((blown(&more, 1) - blown(&base, 1)).abs() < 0.2 * blown(&base, 1));
    assert!(more.spans[0].horizontal_tension > base.spans[0].horizontal_tension);
    line.sections[0].set_wind_factor(0, 0, 0.0);
    let none = solve_section(&line, &line.sections[0], &cable, &case, &budget).unwrap();
    assert!(blown(&none, 0) < 0.05, "{}", blown(&none, 0));
    assert_eq!(line.sections[0].wind_factor_at_point(1), 1.0);
    assert_eq!(line.sections[0].wind_factor_at_point(0), 0.0);
    // The ruling span takes the largest.
    let mut rs = line.clone();
    rs.sections[0].calculation = Calculation::INITIAL_RS;
    rs.sections[0].set_wind_factor(0, 0, 1.5);
    let a = solve_section(&rs, &rs.sections[0], &cable, &case, &budget).unwrap();
    rs.sections[0].wind_factors.clear();
    let b = solve_section(
        &rs,
        &rs.sections[0],
        &cable,
        &case.with_wind_factor(1.5),
        &budget,
    )
    .unwrap();
    assert_eq!(a, b);
}

/// Local winds as words: runs joined, spans from 1, read back; bad text
/// refused saying why.
#[test]
fn local_winds_in_words() {
    let (mut line, _) = two_spans();
    let s = &mut line.sections[0];
    s.points.push(s.points[2].clone());
    s.points.push(s.points[2].clone());
    s.set_wind_factor(0, 1, 1.2);
    s.set_wind_factor(3, 3, 0.7);
    assert_eq!(s.wind_factors_text(), "1–2: 1.2; 4: 0.7");
    assert_eq!(
        parse_wind_factors(&s.wind_factors_text(), 4).unwrap(),
        s.wind_factors
    );
    assert_eq!(
        parse_wind_factors("1-2: 1.2; 4:0.7", 4).unwrap(),
        s.wind_factors
    );
    // Local ice: the same words.
    s.ice_factors = parse_ice_factors("2–3: 1.5", 4).unwrap();
    assert_eq!(s.ice_factors_text(), "2–3: 1.5");
    assert_eq!(s.ice_factor(1), 1.5);
    assert_eq!(s.ice_factor(0), 1.0);
    s.ice_factors.clear();
    assert_eq!(parse_wind_factors("", 4).unwrap(), vec![]);
    assert_eq!(parse_wind_factors("3: 1", 4).unwrap(), vec![]);
    for bad in [
        "5: 1.2",
        "1: x",
        "1: 11",
        "2-1: 1.2",
        "1: 1.2; 1: 1.3",
        "1.2",
    ] {
        assert!(parse_wind_factors(bad, 4).is_err(), "{bad}");
    }
    s.set_wind_factor(0, 3, 1.0);
    assert!(s.wind_factors.is_empty());
}

/// The broken wire, hand-checkable: span 1 of the two spans broken, the
/// string at T2 swings back towards span 0 until the string's pull, its
/// half weight and span 0's end force balance at the clamp — the moment
/// about the string's top: \\( \tan\varphi = H / (V + W_s/2) \\), with V
/// the wire's vertical pull at the clamp; T2 takes span 0's pull along
/// the line; T3 takes nothing.
#[test]
fn a_broken_span_swings_its_string_to_the_other_side() {
    let (line, cable) = two_spans();
    let budget = default_fe_budget();
    let case = windy(10.0, 0.0, 0.0);
    let whole = solve_section(&line, &line.sections[0], &cable, &case, &budget).unwrap();
    let s = &line.sections[0];
    let broken =
        solve_section_broken(&line, s, &cable, &case, 1, &budget, &Coupling::default()).unwrap();
    assert_eq!(broken.broken, Some(1));
    assert!(broken.spans[1].points.is_empty());
    assert_eq!(broken.spans[1].horizontal_tension, 0.0);
    // The clamp swung back (towards T1), and up.
    let clamp = broken.clamps[1];
    assert!(clamp[0] < 300.0 - 1.0, "{clamp:?}");
    assert!(clamp[2] > whole.clamps[1][2] + 0.1, "{clamp:?}");
    let string = &broken.strings[1][0];
    let swing = (string.top[0] - string.bottom[0]).atan2(string.top[2] - string.bottom[2]);
    // The equilibrium at the clamp: the string along the wire's pull plus
    // its half weight (the wire's pull on the clamp from `pulls`).
    let pull = broken.pulls[1];
    let h = -pull[0];
    let down = -pull[2] + 400.0;
    assert!(h > 1000.0, "{h}");
    assert!(
        (swing.tan() - h / down).abs() < 1e-6,
        "{} {}",
        swing.tan(),
        h / down
    );
    // T2 takes span 0's pull along the line, T3 nothing.
    let t2: Point = broken.attachment_loads[1].iter().fold([0.0; 3], |a, l| {
        [a[0] + l.force[0], a[1] + l.force[1], a[2] + l.force[2]]
    });
    assert!((t2[0] + h).abs() < 1e-3 * h, "{t2:?} {h}");
    let t3: f64 = broken.attachment_loads[2]
        .iter()
        .map(|l| l.force.iter().map(|f| f.abs()).sum::<f64>())
        .sum();
    assert!(t3 < 1e-9, "{t3}");
    // The remaining span pulls less than whole (its clamp came closer).
    assert!(broken.spans[0].horizontal_tension < whole.spans[0].horizontal_tension);
    // Breaking span 0 is the mirror image.
    let other =
        solve_section_broken(&line, s, &cable, &case, 0, &budget, &Coupling::default()).unwrap();
    assert!((other.clamps[1][0] - (600.0 - clamp[0])).abs() < 1e-6);
    assert!((other.spans[1].horizontal_tension - broken.spans[0].horizontal_tension).abs() < 1e-3);
}

/// What a broken wire refuses: a span the section does not have, the
/// ruling span. A one-span section broken holds nothing at either end.
#[test]
fn what_a_broken_wire_refuses() {
    let (mut line, cable) = two_spans();
    let budget = default_fe_budget();
    let case = windy(10.0, 0.0, 0.0);
    let s = line.sections[0].clone();
    let e = solve_section_broken(&line, &s, &cable, &case, 2, &budget, &Coupling::default())
        .unwrap_err();
    assert!(e.to_string().contains("no span 3"), "{e}");
    let mut rs = s.clone();
    rs.calculation = Calculation::INITIAL_RS;
    let e = solve_section_broken(&line, &rs, &cable, &case, 0, &budget, &Coupling::default())
        .unwrap_err();
    assert!(e.to_string().contains("finite-element"), "{e}");
    // One span: T1 to T2 only; broken, both ends hold no wire: T2's
    // string hangs under its weight.
    line.sections[0].points.truncate(2);
    let one = line.sections[0].clone();
    let shape =
        solve_section_broken(&line, &one, &cable, &case, 0, &budget, &Coupling::default()).unwrap();
    let t2: f64 = shape.attachment_loads[1].iter().map(|l| l.force[2]).sum();
    assert!((t2 + 800.0).abs() < 1e-9, "{t2}");
}

/// The line with a wire broken: the other sections as solved whole.
#[test]
fn the_line_with_a_wire_broken() {
    let line = crate::tests::example();
    let lib = library();
    let budget = default_fe_budget();
    let case = windy(10.0, 0.0, 0.0);
    let whole = solve_line_with(&line, &lib, &case, &budget);
    let s = line
        .sections
        .iter()
        .find(|s| s.points.len() > 2 && s.calculation.method() == crate::condition::Method::Fe)
        .unwrap();
    let broken = solve_line_broken(&line, &lib, &case, &s.id, 0, &budget).unwrap();
    for (sec, (a, b)) in line.sections.iter().zip(whole.iter().zip(&broken)) {
        if sec.id == s.id {
            let b = b.as_ref().unwrap();
            assert_eq!(b.broken, Some(0));
        } else {
            assert_eq!(a.as_ref().ok(), b.as_ref().ok(), "{}", sec.id);
        }
    }
    assert!(solve_line_broken(&line, &lib, &case, "nope", 0, &budget).is_err());
}

/// Jumpers take the full wind square to each piece, like the spans,
/// pushed to the case's side of the line (physics review 2026-10-26: at
/// 80° to the line, 500 Pa on 30 mm, cos² gave 0.45 N/m instead of
/// 15 N/m). A piece along the line takes it all across the line, one
/// across the line all along it (pushed ahead).
#[test]
fn jumpers_take_the_full_wind_square_to_each_piece() {
    let (_, cable) = two_spans();
    let case = windy(10.0, 0.0, 500.0);
    let q = case
        .wire_load(cable.diameter, cable.weight())
        .horizontal
        .si();
    let ahead = [0.0, 1.0];
    let left = nalgebra::Vector2::new(-1.0, 0.0);
    // Wind from the right (the default) blows to the left.
    let to = case.wind_from.to_left();
    for deg in [0.0_f64, 30.0, 80.0, 100.0, 180.0, 260.0] {
        let a = deg.to_radians();
        // `deg` from the line's direction (ahead).
        let d = Vector3::new(-a.sin(), a.cos(), -0.3);
        let w = wire_load_in_line_wind(&case, &cable, d, Some(ahead), &Default::default());
        let h = w.xy();
        assert!(
            (h.norm() - q).abs() < 1e-9 * q,
            "{deg}°: {} of {q}",
            h.norm()
        );
        // Square to the piece, on the side the wind blows to.
        assert!(h.dot(&d.xy()).abs() < 1e-9 * q, "{deg}°");
        assert!(h.dot(&left) * to > 0.0, "{deg}°: {h:?}");
        assert_eq!(
            w.z,
            -case.wire_load(cable.diameter, cable.weight()).vertical.si()
        );
    }
    // Across the line exactly: pushed ahead, the full load.
    let w = wire_load_in_line_wind(
        &case,
        &cable,
        Vector3::new(1.0, 0.0, 0.0),
        Some(ahead),
        &Default::default(),
    );
    assert!(
        (w.y - q * to).abs() < 1e-9 * q && w.x.abs() < 1e-12,
        "{w:?}"
    );
}

/// Local ice (2026-11-03): a span's ice times its factor loads it more —
/// its sag in still air with ice grows; a factor of 1 changes nothing.
#[test]
fn local_ice_loads_its_span() {
    let (mut line, cable) = two_spans();
    let budget = default_fe_budget();
    let case = windy(-5.0, 10.0, 0.0);
    let base = solve_section(&line, &line.sections[0], &cable, &case, &budget).unwrap();
    line.sections[0].ice_factors = vec![SpanWind {
        span: 0,
        factor: 1.0,
    }];
    let same = solve_section(&line, &line.sections[0], &cable, &case, &budget).unwrap();
    assert_eq!(same.spans[0].sag, base.spans[0].sag);
    line.sections[0].ice_factors = vec![SpanWind {
        span: 0,
        factor: 2.0,
    }];
    let more = solve_section(&line, &line.sections[0], &cable, &case, &budget).unwrap();
    assert!(
        more.spans[0].sag > base.spans[0].sag,
        "{} {}",
        more.spans[0].sag,
        base.spans[0].sag
    );
}

/// [`two_spans`] with the non-linear test cable, its creep and its load
/// case the iced `criteria`, `ice` and `wind` the local factors of the
/// spans.
fn stretched(criteria: &WeatherCase, ice: &[f64], wind: &[f64]) -> (Line, Cable) {
    let (mut line, _) = two_spans();
    let cable = super::tests::with_nonlinear(library())
        .get("synthetic")
        .unwrap()
        .clone();
    let given = |factors: &[f64]| {
        let spans = factors.iter().enumerate();
        spans
            .map(|(span, &factor)| SpanWind { span, factor })
            .collect()
    };
    let s = &mut line.sections[0];
    s.cable = cable.id.clone();
    s.stringing = Stringing::tension(20_000.0, 15.0);
    s.ice_factors = given(ice);
    s.wind_factors = given(wind);
    line.creep_stretch.creep_case = Some(criteria.name.clone());
    line.creep_stretch.load_cases = vec![criteria.name.clone()];
    line.set_weather_cases(std::slice::from_ref(criteria));
    (line, cable)
}

/// The sag of the first span in still air at 80 °C, in calculation `c`.
fn hot_sag(line: &mut Line, cable: &Cable, c: Calculation) -> f64 {
    line.sections[0].calculation = c;
    let hot = windy(80.0, 0.0, 0.0);
    solve_section(line, &line.sections[0], cable, &hot, &default_fe_budget())
        .unwrap()
        .spans[0]
        .sag
}

const FINALS: [Calculation; 6] = [
    Calculation::CREEP_FE,
    Calculation::LOAD_FE,
    Calculation::MAX_SAG_FE,
    Calculation::CREEP_RS,
    Calculation::LOAD_RS,
    Calculation::MAX_SAG_RS,
];

/// Local ice of factor 3 on every span: the final sags of the criteria
/// case with three times the ice, after creep and after load, by finite
/// elements and by the ruling span (before 2026-12-23 those of the case as
/// written: too small, not on the safe side). With wind too: the iced
/// diameter's.
#[test]
fn local_ice_stretches_as_the_heavier_criteria_case() {
    for wind in [0.0, 300.0] {
        let case = windy(-5.0, 8.0, wind);
        let heavy = case.with_ice_factor(3.0);
        for c in FINALS {
            let sag = |criteria: &WeatherCase, ice: &[f64]| {
                let (mut line, cable) = stretched(criteria, ice, &[]);
                hot_sag(&mut line, &cable, c)
            };
            let (written, local) = (sag(&case, &[]), sag(&case, &[3.0, 3.0]));
            let expected = sag(&heavy, &[]);
            assert!((local - expected).abs() < 1e-9, "{c:?} {local} {expected}");
            assert!(local > written + 0.05, "{c:?} {local} {written}");
            println!("{c:?}, {wind} Pa: {written:.4} m as written, {local:.4} m");
        }
    }
}

/// One permanent stretch per section: that of its largest local factor, of
/// the ice and of the wind each; a factor below 1 on one span leaves the
/// other's (1).
#[test]
fn the_largest_local_ice_gives_the_stretch() {
    let case = windy(-5.0, 8.0, 300.0);
    for c in FINALS {
        let sag = |criteria: &WeatherCase, ice: &[f64], wind: &[f64]| {
            let (mut line, cable) = stretched(criteria, ice, wind);
            hot_sag(&mut line, &cable, c)
        };
        let mixed = sag(&case, &[1.5, 3.0], &[1.4, 0.5]);
        let expected = sag(&case.with_ice_factor(3.0).with_wind_factor(1.4), &[], &[]);
        assert!((mixed - expected).abs() < 1e-9, "{c:?} {mixed} {expected}");
        let less = sag(&case, &[0.5], &[]);
        assert!((less - sag(&case, &[], &[])).abs() < 1e-9, "{c:?}");
    }
}

/// Without local ice (none given, or a factor of 1) the permanent state is
/// that of before, bit for bit; another factor is not served the stretch
/// kept for the first.
#[test]
fn the_permanent_state_follows_the_local_ice() {
    use crate::condition::Condition;
    let case = windy(-5.0, 8.0, 300.0);
    let budget = default_fe_budget();
    let state = |ice: &[f64], condition| {
        let (line, cable) = stretched(&case, ice, &[]);
        let s = &line.sections[0];
        // Twice: the second from the memo.
        let first = memo::final_state(&line, s, &cable, condition, &budget).unwrap();
        let kept = memo::final_state(&line, s, &cable, condition, &budget).unwrap();
        assert_eq!(format!("{first:?}"), format!("{kept:?}"));
        first
    };
    for condition in [Condition::Creep, Condition::Load] {
        let none = state(&[], condition);
        let one = state(&[1.0, 1.0], condition);
        assert_eq!(format!("{none:?}"), format!("{one:?}"));
        let (two, three) = (state(&[2.0], condition), state(&[3.0], condition));
        assert!(none.stretch < two.stretch && two.stretch < three.stretch);
        assert_eq!(
            format!("{none:?}"),
            format!("{:?}", state(&[], condition)),
            "the factor taken back"
        );
    }
}

/// The sum of a section point's two end pulls (the span before it at its
/// ahead end, the span after it at its back end).
fn end_pulls_at(s: &SectionShape, k: usize) -> Vector3<f64> {
    let mut sum = Vector3::zeros();
    if k > 0 {
        sum += v(s.spans[k - 1].end_pulls[1]);
    }
    if k < s.spans.len() {
        sum += v(s.spans[k].end_pulls[0]);
    }
    sum
}

/// The spans' end pulls ([`SpanShape::end_pulls`], 2026-11-10) on the two
/// level 300 m spans, still air. The identities the solve's own outputs
/// allow:
///
/// - at every clamp the two spans' end pulls add up to the wires' pull on
///   it ([`SectionShape::pulls`], from the strings' side of the clamp's
///   equilibrium);
/// - at the suspension string (T2) their horizontal parts balance the
///   string's horizontal force — here both zero, the string plumb, and
///   each span's horizontal pull is its horizontal tension, towards its
///   span (−x back, +x ahead);
/// - at a dead end (T1, T3) the single pull's horizontal part is the
///   span's solved horizontal tension, along the span;
/// - the load on T2 ([`SectionShape::attachment_loads`]) is the two end
///   pulls plus the string's whole weight, 800 N down.
#[test]
fn end_pulls_balance_in_still_air() {
    let (line, cable) = two_spans();
    let case = windy(10.0, 0.0, 0.0);
    let s = solve_section(
        &line,
        &line.sections[0],
        &cable,
        &case,
        &default_fe_budget(),
    )
    .unwrap();
    for k in 0..3 {
        let d = end_pulls_at(&s, k) - v(s.pulls[k]);
        assert!(d.norm() < 1e-3, "clamp {k}: {d:?}");
    }
    let (h0, h1) = (s.spans[0].horizontal_tension, s.spans[1].horizontal_tension);
    // Dead ends: H along the span, into it.
    let first = s.spans[0].end_pulls[0];
    assert!((first[0] - h0).abs() < 1e-6 * h0, "{first:?} {h0}");
    assert!(first[1].abs() < 1e-6, "{first:?}");
    assert!(first[2] < 0.0, "{first:?}");
    let last = s.spans[1].end_pulls[1];
    assert!((last[0] + h1).abs() < 1e-6 * h1, "{last:?} {h1}");
    // The suspension point: −H back, +H ahead; together nothing
    // horizontal, as the plumb string's force.
    let (back, ahead) = (s.spans[0].end_pulls[1], s.spans[1].end_pulls[0]);
    assert!((back[0] + h0).abs() < 1e-6 * h0, "{back:?}");
    assert!((ahead[0] - h1).abs() < 1e-6 * h1, "{ahead:?}");
    let string = &s.strings[1][0];
    let along = v(string.bottom) - v(string.top);
    let on_clamp = -along / along.norm() * string.force;
    let sum = end_pulls_at(&s, 1);
    assert!((sum.x + on_clamp.x).abs() < 1e-3, "{sum:?} {on_clamp:?}");
    assert!((sum.y + on_clamp.y).abs() < 1e-3, "{sum:?} {on_clamp:?}");
    // On the structure: the pulls and the string's weight.
    let t2 = s.attachment_loads[1]
        .iter()
        .fold(Vector3::zeros(), |a, l| a + v(l.force));
    let expected = sum + Vector3::new(0.0, 0.0, -800.0);
    assert!((t2 - expected).norm() < 1e-3, "{t2:?} {expected:?}");
}

/// In wind and ice the end pulls still add up to the wires' pull on every
/// clamp (a vector identity: the wind across the spans is in them), and
/// a bundle's are the whole bundle's.
#[test]
fn end_pulls_add_up_in_wind_and_for_a_bundle() {
    let (mut line, cable) = two_spans();
    let case = windy(-5.0, 10.0, 450.0);
    let budget = default_fe_budget();
    let one = solve_section(&line, &line.sections[0], &cable, &case, &budget).unwrap();
    for k in 0..3 {
        let d = end_pulls_at(&one, k) - v(one.pulls[k]);
        assert!(d.norm() < 1e-3, "clamp {k}: {d:?}");
    }
    // The wind across the span is in the pull: a part across the line.
    assert!(one.spans[0].end_pulls[0][1].abs() > 100.0);
    line.sections[0].bundle = 2;
    let two = solve_section(&line, &line.sections[0], &cable, &case, &budget).unwrap();
    for k in 0..3 {
        let d = end_pulls_at(&two, k) - v(two.pulls[k]);
        assert!(d.norm() < 1e-3, "clamp {k}: {d:?}");
    }
    let ratio = v(two.spans[0].end_pulls[0]).norm() / v(one.spans[0].end_pulls[0]).norm();
    assert!((ratio - 2.0).abs() < 0.05, "{ratio}");
}

/// A broken span pulls on neither of its clamps; the remaining span's
/// pulls are still the wires' pull on the clamps.
#[test]
fn a_broken_span_has_no_end_pulls() {
    let (line, cable) = two_spans();
    let case = windy(10.0, 0.0, 0.0);
    let s = &line.sections[0];
    let budget = default_fe_budget();
    let broken =
        solve_section_broken(&line, s, &cable, &case, 1, &budget, &Coupling::default()).unwrap();
    assert_eq!(broken.spans[1].end_pulls, [[0.0; 3]; 2]);
    let d = end_pulls_at(&broken, 1) - v(broken.pulls[1]);
    assert!(d.norm() < 1e-3, "{d:?}");
}

/// The ruling span gives the end pulls by its own model: in still air
/// the one horizontal tension along each span, into it, and down by the
/// catenary's end slope (the end tension along the end tangent).
#[test]
fn the_ruling_span_gives_its_end_pulls() {
    let (mut line, cable) = two_spans();
    line.sections[0].calculation = Calculation::INITIAL_RS;
    let case = windy(10.0, 0.0, 0.0);
    let s = solve_section(
        &line,
        &line.sections[0],
        &cable,
        &case,
        &default_fe_budget(),
    )
    .unwrap();
    for span in &s.spans {
        let h = span.horizontal_tension;
        let [a, b] = span.end_pulls;
        assert!((a[0] - h).abs() < 1e-6 * h, "{a:?} {h}");
        assert!((b[0] + h).abs() < 1e-6 * h, "{b:?} {h}");
        assert!(a[1].abs() < 1e-9 && b[1].abs() < 1e-9);
        // The end tension: |pull| = T at the end, the largest in a level
        // span.
        let t = v(a).norm().max(v(b).norm());
        assert!(
            (t - span.max_tension).abs() < 1e-6 * t,
            "{t} {}",
            span.max_tension
        );
        assert!(a[2] < 0.0 && b[2] < 0.0);
    }
}

/// The pull of the string at point `k` on its clamp along the line (x),
/// N, the whole bundle's: its force along its direction, clamp to top.
fn string_pull_along(shape: &SectionShape, k: usize) -> f64 {
    let string = &shape.strings[k][0];
    let d = v(string.top) - v(string.bottom);
    string.force * d.x / d.norm()
}

/// Some subconductors of a bundle broken (roadmap O22 item 7): a twin
/// bundle on the two spans, one subconductor of span 2 broken. The span
/// keeps its wire with half the stiffness and half the weight; the
/// statics at the suspension clamp next to the break,
///
/// n·H_back − (n − k)·H_ahead = the string's horizontal pull,
///
/// with the tensions per wire as reported (to the solver's tolerance,
/// 10⁻³ N here). A suspension string takes little along the line, so the
/// wire left in span 2 carries nearly the pull of the two behind it: its
/// tension nearly doubles. The string swings back less than with the
/// whole phase broken (a smaller unbalance), the span is flagged; every
/// subconductor broken is the whole-phase break, bit for bit; 0 and more
/// than the bundle are refused.
#[test]
fn some_subconductors_of_a_bundle_broken() {
    let (mut line, cable) = two_spans();
    line.sections[0].bundle = 2;
    let budget = default_fe_budget();
    let case = windy(10.0, 0.0, 0.0);
    let s = line.sections[0].clone();
    let solve = |k: Option<u32>| {
        solve_section_breaks(
            &line,
            &s,
            &cable,
            &case,
            &[Break {
                span: 1,
                subconductors: k,
                hanging: false,
            }],
            &budget,
            &Coupling::default(),
        )
    };
    let whole =
        solve_section_broken(&line, &s, &cable, &case, 1, &budget, &Coupling::default()).unwrap();
    // All of them, or none given: the whole phase.
    assert_eq!(solve(Some(2)).unwrap(), whole);
    assert_eq!(solve(None).unwrap(), whole);
    for k in [0, 3] {
        let e = solve(Some(k)).unwrap_err().to_string();
        assert!(
            e.contains(&format!("{k} subconductors broken of a bundle of 2")),
            "{e}"
        );
    }
    let part = solve(Some(1)).unwrap();
    // The span keeps its wire: not a broken span of the shape.
    assert_eq!((part.broken, part.broken_spans.len()), (None, 0));
    assert!(part.spans[1].points.len() > 2);
    let (back, ahead) = (
        part.spans[0].horizontal_tension,
        part.spans[1].horizontal_tension,
    );
    assert!(back > 1000.0 && ahead > 1000.0, "{back} {ahead}");
    // The statics at the clamp (still air: the pulls along the line).
    let unbalance = 2.0 * back - 1.0 * ahead;
    let string = string_pull_along(&part, 1);
    assert!(
        (unbalance - string).abs() < 1e-3,
        "2·{back} − 1·{ahead} = {unbalance} against the string's {string}"
    );
    // The wire left carries nearly the two wires' pull: more than 1.8
    // times a wire of span 1.
    assert!(ahead > 1.8 * back && ahead < 2.0 * back, "{back} {ahead}");
    // The end pulls are the whole bundle's: one wire left in span 2.
    assert!((part.spans[1].end_pulls[0][0] - ahead).abs() < 1e-6 * ahead);
    assert!((part.spans[0].end_pulls[1][0] + 2.0 * back).abs() < 1e-6 * back);
    // A smaller unbalance than the whole phase broken, and a string
    // swung back less.
    let whole_unbalance = string_pull_along(&whole, 1);
    assert!(
        unbalance > 100.0 && unbalance < 0.8 * whole_unbalance,
        "{unbalance} against {whole_unbalance}"
    );
    assert!(part.clamps[1][0] > whole.clamps[1][0] + 0.1);
    assert!(part.clamps[1][0] < 300.0 - 0.01);
    // T2 takes the unbalance along the line.
    let t2: f64 = part.attachment_loads[1].iter().map(|l| l.force[0]).sum();
    assert!((t2 + unbalance).abs() < 1e-3, "{t2} {unbalance}");
    // Said on the span: what is solved and what is not checked.
    assert_eq!(
        part.flags
            .iter()
            .filter(|f| f.starts_with("span 2: 1 of 2 subconductors broken"))
            .count(),
        1,
        "{:?}",
        part.flags
    );
    assert!(
        part.flags
            .iter()
            .any(|f| f.contains("the broken ones gone from the span (the least pull left"))
    );
    assert_eq!(
        partial_break_flag(1, 1, 2, false),
        part.flags[part.flags.len() - 1]
    );
    // A bundle of four with two broken has the same share left: the same
    // tensions per wire (the strings' share per subconductor apart, here
    // made the same by a string twice as heavy and stiff).
    let mut four = line.clone();
    four.sections[0].bundle = 4;
    let string = &mut four.structures[1].strings[0];
    string.weight *= 2.0;
    string.stiffness = string.stiffness.map(|k| k * 2.0);
    let two_of_four = solve_section_breaks(
        &four,
        &four.sections[0],
        &cable,
        &case,
        &[Break {
            span: 1,
            subconductors: Some(2),
            hanging: false,
        }],
        &budget,
        &Coupling::default(),
    )
    .unwrap();
    assert!((two_of_four.spans[1].horizontal_tension - ahead).abs() < 1e-6 * ahead);
    assert!((two_of_four.spans[0].horizontal_tension - back).abs() < 1e-6 * back);
}

/// The same break with the broken subconductor hanging in the spacers of
/// the wire left (2026-11-25, [`Break::hanging`]): span 2 keeps half the
/// stiffness but carries the whole bundle's weight. The same statics at
/// the clamp; by statics too, the structures together carry the whole
/// weight of the wires (both spans, the bundle's) as intact — gone, half
/// of span 2's less. Against gone: the wire left's tension and the load
/// down on the middle structure larger, the unbalance along the line
/// smaller — each reading bounds its own forces. Flagged as such.
#[test]
fn a_partial_break_hanging_in_the_spacers() {
    let (mut line, cable) = two_spans();
    line.sections[0].bundle = 2;
    let budget = default_fe_budget();
    let case = windy(10.0, 0.0, 0.0);
    let s = line.sections[0].clone();
    let solve = |hanging: bool| {
        solve_section_breaks(
            &line,
            &s,
            &cable,
            &case,
            &[Break {
                span: 1,
                subconductors: Some(1),
                hanging,
            }],
            &budget,
            &Coupling::default(),
        )
        .unwrap()
    };
    let (gone, hanging) = (solve(false), solve(true));
    let intact = solve_section(&line, &s, &cable, &case, &budget).unwrap();
    // The statics at the clamp, per wire.
    let (back, ahead) = (
        hanging.spans[0].horizontal_tension,
        hanging.spans[1].horizontal_tension,
    );
    let unbalance = 2.0 * back - ahead;
    let string = string_pull_along(&hanging, 1);
    assert!(
        (unbalance - string).abs() < 1e-3,
        "2·{back} − {ahead} = {unbalance} against {string}"
    );
    // The weight carried: the sum of the loads down at every structure.
    let down = |shape: &SectionShape| -> f64 {
        shape
            .attachment_loads
            .iter()
            .flatten()
            .map(|l| -l.force[2])
            .sum()
    };
    let wire = |shape: &SectionShape| down(shape) - down(&intact);
    assert!(
        wire(&hanging).abs() < 1e-6 * down(&intact),
        "hanging {} intact {}",
        down(&hanging),
        down(&intact)
    );
    assert!(wire(&gone) < -0.1 * down(&intact), "{}", wire(&gone));
    // Against gone: more tension in the wire left, more down on T2, less
    // along the line.
    assert!(ahead > 1.1 * gone.spans[1].horizontal_tension);
    let t2 = |shape: &SectionShape, k: usize| -> f64 {
        shape.attachment_loads[1].iter().map(|l| l.force[k]).sum()
    };
    assert!(-t2(&hanging, 2) > 1.2 * -t2(&gone, 2));
    assert!(t2(&hanging, 0).abs() < 0.8 * t2(&gone, 0).abs());
    assert_eq!(
        partial_break_flag(1, 1, 2, true),
        hanging.flags[hanging.flags.len() - 1]
    );
    assert!(hanging.flags[hanging.flags.len() - 1].contains("hanging in the spacers"));
}

/// The same break on a cable with stress-strain curves: the curves take
/// the broken span's tension **per wire left** (the element's over the
/// share left). Checked with curves that are a straight line of the
/// cable's own modulus, at the stringing temperature: the solution must
/// then be the linear cable's — with the element's tension taken for the
/// wire's (half of it here) the span would come out shorter and the
/// tensions several percent off.
#[test]
fn a_partial_break_on_curves_takes_the_tension_per_wire() {
    let (mut line, linear) = two_spans();
    line.sections[0].bundle = 2;
    let mut curved = linear.clone();
    curved.outer.stress_strain = Some(
        toml::from_str(
            "strain = \"unit\"\nstress_unit = \"MPa\"\ninitial = [0.0, 86600.0]\n\
             final_modulus = 86600.0\nreference_temperature = \"15 °C\"\n",
        )
        .unwrap(),
    );
    assert!(curves_of(&curved).is_some() && curves_of(&linear).is_none());
    let budget = default_fe_budget();
    let case = windy(15.0, 0.0, 0.0);
    let s = line.sections[0].clone();
    let solve = |cable: &Cable, breaks: &[Break]| {
        if breaks.is_empty() {
            solve_section(&line, &s, cable, &case, &budget).unwrap()
        } else {
            solve_section_breaks(
                &line,
                &s,
                cable,
                &case,
                breaks,
                &budget,
                &Coupling::default(),
            )
            .unwrap()
        }
    };
    let one = [Break {
        span: 1,
        subconductors: Some(1),
        hanging: false,
    }];
    for breaks in [&[][..], &one[..]] {
        let (a, b) = (solve(&linear, breaks), solve(&curved, breaks));
        for k in 0..2 {
            let (ha, hb) = (a.spans[k].horizontal_tension, b.spans[k].horizontal_tension);
            assert!(
                (ha - hb).abs() < 1e-5 * ha,
                "span {}: linear {ha}, curves {hb} ({} break)",
                k + 1,
                breaks.len()
            );
        }
        assert!((a.clamps[1][0] - b.clamps[1][0]).abs() < 1e-5);
    }
}
