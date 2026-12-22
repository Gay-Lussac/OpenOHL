// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! One rule for the local conditions (decided 2026-11-03): a check's "Use
//! local conditions" switch and a case's `use_local` mean the same, the
//! structures' `wind_static` taken once. Every line and value here is
//! INVENTED.

use std::path::Path;

use super::*;

fn library() -> ohl_cables::Library {
    ohl_cables::Library::load(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../libraries/cables"))
        .unwrap()
}

/// Two level 300 m spans of one wire, T2 a suspension structure with a
/// wind band. INVENTED.
fn line() -> Line {
    let structure = |id: &str, x: f64, suspension: bool| {
        let strings = if suspension {
            format!(
                r#""points": [{{"label": "A1", "position": [{x}, 0, 30]}}],
                   "strings": [{{"label": "S1", "top": "A1", "wire": "W1", "length": 3.0,
                                 "weight": 800.0, "stiffness": 5e7}}],"#
            )
        } else {
            String::new()
        };
        format!(
            r#"{{"id": "{id}", "position": [{x}, 0, 0], "orientation_deg": -90, {strings}
               "wires": [{{"label": "W1", "position": [{x}, 0, 27], "set": 1}}]}}"#
        )
    };
    Line::from_json(&format!(
        r#"{{"format": "ohl-line", "version": 6, "name": "one wire", "crs": "local",
             "structures": [{}, {}, {}],
             "sections": [{{"id": "S1", "cable": "acsr-drake-26-7", "bundle": 1,
               "points": [{{"structure": "T1", "set": 1}}, {{"structure": "T2", "set": 1}},
                          {{"structure": "T3", "set": 1}}],
               "stringing": {{"kind": "tension", "horizontal_tension": 20000.0,
                              "temperature": 15.0}}}}]}}"#,
        structure("T1", 0.0, false),
        structure("T2", 300.0, true),
        structure("T3", 600.0, false),
    ))
    .unwrap()
}

fn weather() -> Vec<WeatherCase> {
    ohl_weather::WeatherCases::parse(
        "[[case]]\nname = \"wind\"\ntemperature = \"10 °C\"\nwind_pressure = \"500 Pa\"\n",
    )
    .unwrap()
    .cases
}

/// A structure of wind_static 1.5 gets exactly 1.5 × its body wind with
/// `use_local` ([`with_local`], what a check's switch does), not 2.25 ×
/// — whether the line given is the model's or already localized; the
/// structure application's pressure ([`CaseLoads::structure_wind_at`])
/// is the same.
#[test]
fn wind_static_is_taken_once() {
    let mut line = line();
    line.structures[1].structure_type = Some("band".into());
    line.structures[1].local.wind_static = Some(1.5);
    let t: ohl_structures::StructureType = toml::from_str(
        "id = \"band\"\nname = \"band\"\nkind = \"other\"\n[[wind.band]]\nfrom = \"0 m\"\n\
         to = \"20 m\"\narea = \"10 m²\"\ndrag = 3.0\n",
    )
    .unwrap();
    let mut types = ohl_structures::StructureLibrary::default();
    types
        .insert(&std::path::PathBuf::from("band.ohls"), t)
        .unwrap();
    let lib = library();
    let weather = weather();
    let budget = default_budget();
    let band = |line: &Line, cases: Vec<LoadCase>| {
        let mut r = structure_loads(line, &lib, &weather, &cases, &budget).unwrap();
        add_structure_wind(&mut r, line, &types, &weather);
        let l = r[0]
            .loads
            .iter()
            .find(|l| l.structure == "T2" && l.point.is_empty())
            .unwrap()
            .clone();
        (l.local[0], r)
    };
    let case = LoadCase::from_weather("wind");
    let (plain, _) = band(&line, with_local(vec![case.clone()], false));
    let (local, r) = band(&line, with_local(vec![case.clone()], true));
    assert!((local / plain - 1.5).abs() < 1e-12, "{local} {plain}");
    // The line already localized (as the switch did before): still 1.5 ×.
    let localized = ohl_line::local::localized(&line, ohl_line::local::Purpose::Strength);
    let (again, _) = band(&localized, with_local(vec![case], true));
    assert!((again / plain - 1.5).abs() < 1e-12, "{again} {plain}");
    let w = &weather[0];
    let p = r[0].structure_wind_at(line.structure("T2")).pressure;
    assert!((p - 1.5 * w.wind_pressure.si()).abs() < 1e-9, "{p}");
    assert_eq!(
        r[0].structure_wind_at(line.structure("T1")).pressure,
        w.wind_pressure.si()
    );
}

/// Every structure's usage of `line` in load case `case` on `weather`.
fn spans_of(line: &Line, weather: &[WeatherCase], local: bool) -> Vec<(String, f64, [f64; 2])> {
    let lib = library();
    let cases = with_local(vec![LoadCase::from_weather(&weather[0].name)], local);
    let loads = structure_loads(line, &lib, weather, &cases, &default_budget()).unwrap();
    let types = ohl_structures::StructureLibrary::default();
    let usage = capacity::usage(line, &types, &lib, weather, &loads);
    usage[0]
        .structures
        .iter()
        .map(|s| (s.structure.clone(), s.wind_span, s.weight_span.unwrap()))
        .collect()
}

fn iced() -> Vec<WeatherCase> {
    ohl_weather::WeatherCases::parse(
        "[[case]]\nname = \"ice and wind\"\ntemperature = \"0 °C\"\nice_thickness = \"10 mm\"\n\
         ice_density = \"900 kg/m³\"\nwind_pressure = \"200 Pa\"\n",
    )
    .unwrap()
    .cases
}

/// [`line`], T3 standing 50 m higher: its span pulls T2 up.
fn climbing() -> Line {
    let mut line = line();
    line.structures[2].wires[0].position[2] += 50.0;
    line
}

/// Local ice of factor 2 and local wind of factor 1.5 at every structure,
/// taken by the case: the weight spans of the weather case with twice the
/// ice and 1.5 times the wind (before 2026-12-23: too long, over the
/// case's own ice), and 1.5 times its wind spans (before: the local wind
/// left out).
#[test]
fn local_conditions_give_the_spans_of_the_heavier_case() {
    let plain = climbing();
    let mut local = plain.clone();
    for s in &mut local.structures {
        s.local.wire_ice = Some(2.0);
        s.local.wind_static = Some(1.5);
    }
    let weather = iced();
    let heavier = vec![weather[0].with_ice_factor(2.0).with_wind_factor(1.5)];
    let taken = spans_of(&local, &weather, true);
    let expected = spans_of(&plain, &heavier, false);
    assert_eq!(taken.len(), 3);
    for (a, b) in taken.iter().zip(&expected) {
        assert_eq!(a.0, b.0);
        assert!((a.1 - 1.5 * b.1).abs() < 1e-9, "{a:?} {b:?}");
        for k in 0..2 {
            assert!((a.2[k] - b.2[k]).abs() < 1e-6, "{a:?} {b:?}");
        }
    }
    // Not asked for: the case as written.
    assert_eq!(
        spans_of(&local, &weather, false),
        spans_of(&plain, &weather, false)
    );
}

/// Two spans with different ice by hand: from each span's horizontal
/// tension H and its load per metre w (the wire's weight and π·ρ·g·t·(d + t)
/// of ice, t the span's own), its catenary (C = H/w) carries
/// C·sinh(a/2C − asinh(h / (2C·sinh(a/2C)))) m to the near clamp; the
/// weight span is the sum of the two. The back span pulls down, the span
/// climbing away up: no single load per metre gives it.
#[test]
fn each_span_s_part_of_the_weight_span_takes_its_own_ice() {
    let mut line = climbing();
    line.sections[0].ice_factors = vec![ohl_line::SpanWind {
        span: 1,
        factor: 2.0,
    }];
    let mut weather = iced();
    weather[0].wind_pressure = ohl_core::units::Stress::from_si(0.0);
    let lib = library();
    let cable = lib.get("acsr-drake-26-7").unwrap();
    let d = cable.diameter.si();
    let w = |t: f64| cable.weight().si() + std::f64::consts::PI * 900.0 * 9.806_65 * t * (d + t);
    let shape = ohl_line::solve::solve_line(&line, &lib, &weather[0])
        .remove(0)
        .unwrap();
    let part = |span: usize, far: usize, w: f64| {
        let (near, far) = (shape.clamps[1], shape.clamps[far]);
        let a = (far[0] - near[0]).hypot(far[1] - near[1]);
        let c = shape.spans[span].horizontal_tension / w;
        let m = a / (2.0 * c);
        c * (m - ((far[2] - near[2]) / (2.0 * c * m.sinh())).asinh()).sinh()
    };
    let (back, ahead) = (part(0, 0, w(0.010)), part(1, 2, w(0.020)));
    assert!(back > 100.0 && ahead < -5.0, "{back} {ahead}");
    let found = spans_of(&line, &weather, false);
    let [lo, hi] = found[1].2;
    // (The wire's stretch, some 0.1 %, is not in the hand value.)
    for x in [lo, hi] {
        assert!((x - (back + ahead)).abs() < 0.5, "{x} {back} {ahead}");
    }
    assert!(lo <= hi);
}
