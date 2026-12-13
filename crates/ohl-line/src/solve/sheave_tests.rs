// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Tests of a section in the blocks over frictionless sheaves (the
//! decision 2026-10-25) against the simplified equal-H model.

use super::*;
use ohl_core::units::{Length, Temperature};

fn library() -> ohl_cables::Library {
    ohl_cables::Library::load(
        &std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../libraries/cables"),
    )
    .unwrap()
}

/// The example line without jumpers (they are hung after stringing),
/// section S1 strung at 25 kN at 15 °C, its point loads off.
fn example() -> Line {
    let mut line = crate::tests::example();
    line.jumpers.clear();
    line.sections[0].clear_point_loads();
    line.sections[0].stringing = Stringing::Tension {
        condition: crate::StrungAt::Initial,
        horizontal_tension: 25_000.0,
        temperature: 15.0,
    };
    line
}

fn iced() -> WeatherCase {
    let mut c = WeatherCase::still("ice", Temperature::from_celsius(-5.0));
    c.ice_thickness = Length::from_si(0.02);
    c
}

/// The wire's tension at both ends of every span of a rolled reference:
/// each span one element of its rolled length between the rolled clamps,
/// its load the case's (per unstressed metre: no stretch to follow).
fn end_tensions(r: &Reference, cable: &Cable, case: &WeatherCase) -> Vec<(f64, f64)> {
    let ea = cable.axial_stiffness().si();
    let thermal = (cable.thermal_expansion() * (case.temperature.celsius() - r.temperature)).exp();
    r.clamps
        .windows(2)
        .enumerate()
        .map(|(s, c)| {
            let d = c[1] - c[0];
            let (own, stretched) = span_loads_split(
                case,
                cable,
                d,
                r.weight_scale[s] / thermal,
                crate::LoadsPer::Unstretched,
                None,
            );
            assert_eq!(stretched, Vector3::zeros());
            let state = CableProperties {
                unstressed_length: r.lengths[s] * thermal,
                axial_stiffness: ea,
                load: own,
            }
            .solve(d, None, &default_element_budget())
            .unwrap();
            (state.tension_i, state.tension_j)
        })
        .collect()
}

/// Over the sheaves the wire's tension is the same on both sides of every
/// suspension clamp, at stringing and under ice; the section keeps its
/// unstressed length; and the spans' horizontal tensions differ (the
/// example's spans are unequal and inclined).
#[test]
fn the_wire_tension_is_equal_on_both_sides_of_each_sheave() {
    let lib = library();
    let line = example();
    let section = &line.sections[0];
    let budget = default_fe_budget();
    let cable = &*strung_cable(section, lib.get(&section.cable).unwrap()).unwrap();
    let (layout, _) =
        estimate_strain_weights(section, holders_of(&line, section).unwrap(), cable, &budget)
            .unwrap();
    let mut reference = reference(section, &layout, cable, &budget).unwrap();
    reference.loads_per = crate::LoadsPer::Unstretched;
    let total: f64 = reference.lengths.iter().sum();
    for case in [
        WeatherCase::still("stringing", Temperature::from_celsius(15.0)),
        iced(),
    ] {
        let r = rolled(
            section,
            &layout,
            &reference,
            cable,
            Cases::one(&case),
            &budget,
        )
        .unwrap();
        let ends = end_tensions(&r, cable, &case);
        for k in 1..ends.len() {
            let (back, ahead) = (ends[k - 1].1, ends[k].0);
            assert!(
                (back - ahead).abs() < 1e-6 * back,
                "{}: clamp {k}: {back} vs {ahead}",
                case.name
            );
        }
        let sum: f64 = r.lengths.iter().sum();
        assert!((sum - total).abs() < 1e-9 * total, "{sum} vs {total}");
        // Not the equal-H sharing.
        let mut equal = reference.clone();
        equal.blocks = crate::InTheBlocks::EqualH;
        let e = rolled(section, &layout, &equal, cable, Cases::one(&case), &budget).unwrap();
        let moved = r
            .lengths
            .iter()
            .zip(&e.lengths)
            .map(|(a, b)| (a - b).abs())
            .fold(0.0, f64::max);
        assert!(moved > 1e-4, "{}: {moved}", case.name);
    }
}

/// The whole line solved over sheaves against the simplified model: the
/// spans' horizontal tensions and sags change a little (printed: the
/// numbers of the decision log), the clipped-in section reproduces the
/// in-the-blocks state at stringing, and the clipping offsets at the
/// sagging temperature stay zero.
#[test]
fn the_example_over_sheaves_against_equal_h() {
    let lib = library();
    let sheaves = example();
    let mut equal = sheaves.clone();
    equal.solver.blocks = crate::InTheBlocks::EqualH;
    let mut hot = WeatherCase::still("hot", Temperature::from_celsius(80.0));
    hot.ice_thickness = Length::ZERO;
    let cases = [
        WeatherCase::still("15", Temperature::from_celsius(15.0)),
        hot,
        iced(),
    ];
    let (mut dh, mut dsag): (f64, f64) = (0.0, 0.0);
    for case in &cases {
        let a = solve_line(&sheaves, &lib, case).remove(0).unwrap();
        let b = solve_line(&equal, &lib, case).remove(0).unwrap();
        for (k, (x, y)) in a.spans.iter().zip(&b.spans).enumerate() {
            println!(
                "{}: span {}: H {:.1} vs {:.1} N, sag {:.4} vs {:.4} m",
                case.name,
                k + 1,
                x.horizontal_tension,
                y.horizontal_tension,
                x.sag,
                y.sag
            );
            dh = dh.max((x.horizontal_tension - y.horizontal_tension).abs());
            dsag = dsag.max((x.sag - y.sag).abs());
        }
    }
    println!("largest change: H {dh:.1} N, sag {:.1} mm", dsag * 1e3);
    assert!(dh > 1.0 && dh < 0.02 * 25_000.0, "{dh}");
    assert!(dsag > 1e-4 && dsag < 0.5, "{dsag}");
    // Clipped in with the sheaves' lengths at stringing: the same state.
    let section = &sheaves.sections[0];
    let cable = lib.get(&section.cable).unwrap();
    let (lengths, temperature) = clip_lengths(&sheaves, section, cable).unwrap();
    let (equal_lengths, _) = clip_lengths(&equal, section, cable).unwrap();
    let sum = |l: &[f64]| l.iter().sum::<f64>();
    assert!((sum(&lengths) - sum(&equal_lengths)).abs() < 1e-9 * sum(&lengths));
    let mut clipped = sheaves.clone();
    clipped.sections[0].stringing = Stringing::UnstressedLengths {
        lengths,
        temperature,
        sagged: Some(Box::new(section.stringing.clone())),
    };
    let a = solve_line(&sheaves, &lib, &cases[0]).remove(0).unwrap();
    let c = solve_line(&clipped, &lib, &cases[0]).remove(0).unwrap();
    // Within 2 N (1e-4): the example's strain assemblies are given as
    // geometry only, their weights estimated from each section's own
    // stringing state (the strung one at the given H with the strings
    // plumb, as before; the clipped one from its lengths): 1 N apart.
    for (x, y) in a.spans.iter().zip(&c.spans) {
        assert!(
            (x.horizontal_tension - y.horizontal_tension).abs() < 2.0,
            "{} vs {}",
            x.horizontal_tension,
            y.horizontal_tension
        );
    }
    // The sagging table over sheaves: offsets zero at the sagging
    // temperature, the spans' H their own; against the simplified model's
    // clipping offsets (clipped in 20 K warmer), printed.
    let options = |clip: Option<f64>| crate::sagging::SaggingOptions {
        clip_temperature: clip,
        ..Default::default()
    };
    let budget = default_fe_budget();
    let table = |l: &Line, clip| {
        crate::sagging::sagging_table(l, &l.sections[0], cable, &options(clip), &budget).unwrap()
    };
    let same = table(&sheaves, None);
    for s in &same.spans {
        assert!(s.clip_offset.abs() < 1e-9, "{}", s.clip_offset);
    }
    let (x, y) = (table(&sheaves, Some(35.0)), table(&equal, Some(35.0)));
    let mut doff: f64 = 0.0;
    for (k, (a, b)) in x.spans.iter().zip(&y.spans).enumerate() {
        println!(
            "sagging at 15, clipped at 35: span {}: H {:.1} vs {:.1} N, sag {:.4} vs {:.4} m, \
             offset {:+.4} vs {:+.4} m",
            k + 1,
            a.horizontal_tension,
            b.horizontal_tension,
            a.sag,
            b.sag,
            a.clip_offset,
            b.clip_offset
        );
        doff = doff.max((a.clip_offset - b.clip_offset).abs());
    }
    println!("largest change of a clipping offset: {:.1} mm", doff * 1e3);
}

/// Reproducer (sheave trace 2026-12-13, invented numbers): an earth wire
/// (the shipped Drake, 16 N/m) strung at 9 kN at 15 °C over four spans
/// climbing steadily (330/460/280/410 m, rising 25/40/25/25 m). Over the
/// sheaves the horizontal tension rises uphill by ~15 %, so the sharing's
/// first bracket (the equal-H tension ÷ 1.01) leaves too much wire and is
/// halved to ~4.5 kN, where the second span cannot match the tension at
/// its back sheave; its search then halves H towards zero and the element
/// fails near 0.3 N (unstressed length ~6e10 m): "cable element did not
/// converge". The section is solvable (first span ~8.48 kN): this test
/// fails today and passes once a far-too-slack trial is "too slack".
#[test]
fn a_climbing_section_rolls_over_the_sheaves() {
    let spans = [330.0, 460.0, 280.0, 410.0];
    let rises = [25.0, 40.0, 25.0, 25.0];
    let (mut x, mut z) = (0.0_f64, 700.0_f64);
    let mut structures = Vec::new();
    for i in 0..=spans.len() {
        if i > 0 {
            x += spans[i - 1];
            z += rises[i - 1];
        }
        let top = z + 50.0;
        let (point, string, wire) = if i == 0 {
            (
                format!(r#"{{"label": "A903", "position": [{x}, 0.0, {top}]}}"#),
                r#"{"label": "S1403", "top": "A903", "wire": "W1403", "length": 2.55, "weight": 150.0, "strain": true}"#.to_owned(),
                format!(r#"{{"label": "W1403", "position": [{}, 0.0, {top}], "set": 1403}}"#, x + 2.55),
            )
        } else if i == spans.len() {
            (
                format!(r#"{{"label": "A902", "position": [{x}, 0.0, {top}]}}"#),
                r#"{"label": "S902", "top": "A902", "wire": "W902", "length": 2.55, "weight": 150.0, "strain": true}"#.to_owned(),
                format!(r#"{{"label": "W902", "position": [{}, 0.0, {top}], "set": 902}}"#, x - 2.55),
            )
        } else {
            (
                format!(r#"{{"label": "A902", "position": [{x}, 0.0, {}]}}"#, top + 0.5),
                r#"{"label": "S902", "top": "A902", "wire": "W902", "length": 0.5, "weight": 100.0}"#.to_owned(),
                format!(r#"{{"label": "W902", "position": [{x}, 0.0, {top}], "set": 902}}"#),
            )
        };
        structures.push(format!(
            r#"{{"id": "T{}", "position": [{x}, 0.0, {z}], "orientation_deg": 0.0,
                "points": [{point}], "strings": [{string}], "wires": [{wire}]}}"#,
            i + 1
        ));
    }
    let points: Vec<String> = (0..=spans.len())
        .map(|i| {
            let set = if i == 0 { 1403 } else { 902 };
            format!(r#"{{"structure": "T{}", "set": {set}}}"#, i + 1)
        })
        .collect();
    let text = format!(
        r#"{{"format": "ohl-line", "version": 29, "name": "climbing", "crs": "invented",
            "structures": [{}],
            "sections": [{{"id": "E-1", "cable": "acsr-drake-26-7", "bundle": 1,
                "points": [{}],
                "stringing": {{"kind": "tension", "horizontal_tension": 9000.0, "temperature": 15.0}}}}]}}"#,
        structures.join(","),
        points.join(",")
    );
    let line = Line::from_json(&text).unwrap();
    assert_eq!(line.solver.blocks, crate::InTheBlocks::Sheaves);
    let lib = library();
    let cable = lib.get("acsr-drake-26-7").unwrap();
    let (rolled, _) = clip_lengths(&line, &line.sections[0], cable).unwrap();
    // The same section length as the equal-H sharing.
    let mut equal = line.clone();
    equal.solver.blocks = crate::InTheBlocks::EqualH;
    let (shared, _) = clip_lengths(&equal, &equal.sections[0], cable).unwrap();
    let (a, b): (f64, f64) = (rolled.iter().sum(), shared.iter().sum());
    assert!((a - b).abs() < 1e-9 * b, "{a} vs {b}");
}

/// A trial of the sharing over the sheaves failing far too slack answers
/// "too slack" (decision 2026-12-13): the rule of the non-linear section,
/// 2H < q S with S the span's extent across its load. Invented span: the
/// shipped Drake (16 N/m) over 460 m rising 40 m. Near 0.3 N (where the
/// search's probe went) the element fails and the rule holds; at its
/// stringing tension it does not; the boundary lies at q S / 2 with S the
/// horizontal extent under a vertical load, across the load under wind.
#[test]
fn a_trial_failing_far_too_slack_is_too_slack() {
    let lib = library();
    let cable = lib.get("acsr-drake-26-7").unwrap();
    let w = cable.weight().si();
    let ea = cable.axial_stiffness().si();
    let chord = Vector3::new(460.0, 0.0, 40.0);
    let down = Vector3::new(0.0, 0.0, -w);
    let budget = Budget::new().max_iterations(200);
    let probe = 0.28;
    assert!(
        CableProperties::unstressed_length_for_tension(chord, probe, ea, down, &budget).is_err()
    );
    assert!(far_too_slack(probe, down, chord));
    assert!(!far_too_slack(9_000.0, down, chord));
    let edge = 0.5 * w * 460.0;
    assert!(far_too_slack(edge * (1.0 - 1e-12), down, chord));
    assert!(!far_too_slack(edge * (1.0 + 1e-12), down, chord));
    // Wind across the span as strong as the weight: the load at 45°; the
    // chord less its part along the load, (460, -20, 20) m.
    let windy = Vector3::new(0.0, w, -w);
    let edge = 0.5 * windy.norm() * (460.0_f64.powi(2) + 2.0 * 20.0_f64.powi(2)).sqrt();
    assert!(far_too_slack(edge * (1.0 - 1e-12), windy, chord));
    assert!(!far_too_slack(edge * (1.0 + 1e-12), windy, chord));
    // No load: never far too slack.
    assert!(!far_too_slack(probe, Vector3::zeros(), chord));
}
