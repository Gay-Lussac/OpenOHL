// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The moment about a post's base where the larger of several solves is kept:
//! a wire broken in every span, one at a time, and calculation level 3. Every
//! line here is INVENTED.

use std::path::Path;

use super::*;
use crate::capacity::lever_moment;

/// A post insulator at `base`, 1.5 m upright, and a jumper from the clamp of set
/// `set` of `structure` to its top.
fn with_a_post(line: &mut Line, structure: &str, set: u32, base: [f64; 3], label: &str, more: f64) {
    let top = [base[0], base[1], base[2] + 1.5];
    let s = line
        .structures
        .iter_mut()
        .find(|s| s.id == structure)
        .unwrap();
    let from = s.wire_at_set(set).unwrap().position;
    let apart = (0..3)
        .map(|k| (from[k] - top[k]).powi(2))
        .sum::<f64>()
        .sqrt();
    if s.point(label).is_none() {
        s.points.push(ohl_line::StructurePoint::at(label, base));
    }
    s.wires.push(ohl_line::WirePoint {
        label: "PW".into(),
        position: top,
        set: Some(77),
        ..Default::default()
    });
    s.strings.push(ohl_line::InsulatorString {
        label: "P".into(),
        top: label.into(),
        wire: "PW".into(),
        weight: 300.0,
        wind_area: 0.2,
        length: 1.5,
        angle_deg: 180.0,
        post: true,
        ..Default::default()
    });
    let j = format!(
        r#"{{"format": "ohl-line", "version": 17, "name": "j", "crs": "local",
          "structures": [{{"id": "{structure}", "position": [0, 0, 0], "wires": [
            {{"label": "a", "position": [0, 0, 9], "set": {set}}},
            {{"label": "b", "position": [2, 0, 9], "set": 77}}]}}], "sections": [],
          "jumpers": [{{"id": "JP", "cable": "acsr-drake-26-7", "length": {}, "temperature": 10.0,
            "from": {{"structure": "{structure}", "set": {set}}},
            "to": {{"structure": "{structure}", "set": 77}}}}]}}"#,
        apart * more
    );
    line.jumpers
        .push(Line::from_json(&j).unwrap().jumpers.remove(0));
    line.validate().unwrap();
}

/// The factored moment about the post's base of the jumper's load.
fn moment(loads: &[AttachmentLoad], structure: &str) -> [f64; 3] {
    let l = loads
        .iter()
        .find(|l| l.structure == structure && l.lever[2] > 1.4)
        .expect("the post's load");
    lever_moment(l)
}

/// `kept` is no smaller than any of `each`, and as large as one of them.
fn largest(kept: [f64; 3], each: &[[f64; 3]], what: &str) {
    for k in 0..3 {
        let most = each.iter().map(|m| m[k].abs()).fold(0.0, f64::max);
        let near = (kept[k].abs() - most).abs() < 1e-3 * most + 0.01;
        assert!(near, "{what}: {kept:?} of {each:?}");
    }
}

/// A wire broken in every span: the post's clamp holds the jumper in its
/// direction, and how hard depends on where the other end goes in each break.
#[test]
fn a_wire_broken_in_every_span_keeps_the_largest_moment() {
    let cables = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../libraries/cables");
    let library = ohl_cables::Library::load(&cables).unwrap();
    let weather = "[[case]]\nname = \"calm\"\ntemperature = \"10 °C\"\n";
    let weather = ohl_weather::WeatherCases::parse(weather).unwrap().cases;
    for how in ohl_line::JumperLoads::ALL {
        let mut line = super::broken_tests::three_spans();
        with_a_post(&mut line, "T2", 1, [300.0, 3.0, 26.0], "A9", 1.6);
        line.solver.jumper_loads = how;
        let case = LoadCase {
            broken: Some(BrokenWire {
                section: "S".into(),
                span: BrokenSpan::Every,
                set: None,
                subconductors: None,
            }),
            ..LoadCase::from_weather("calm")
        };
        let r = structure_loads(&line, &library, &weather, &[case], &default_budget()).unwrap();
        let each = r[0].broken_each.iter().map(|b| moment(&b.loads, "T2"));
        let each: Vec<[f64; 3]> = each.collect();
        let kept = moment(&r[0].loads, "T2");
        // Upright the first break has little more than half of the third.
        assert!(each[0][2].abs() < 0.6 * kept[2].abs(), "{each:?}");
        largest(kept, &each, how.as_str());
    }
}

/// Calculation level 3: the larger of the rigid and the flexible solve's.
#[test]
fn level_three_keeps_the_larger_moment() {
    let (mut line, library, types, weather, cases) = super::level_tests::example();
    // (With ice the jumper's ends come above each other: not solved.)
    let cases: Vec<LoadCase> = (cases.into_iter())
        .filter(|c| ["everyday", "wind"].contains(&c.name.as_str()))
        .collect();
    assert_eq!(cases.len(), 2);
    let t2 = line.structures.iter().find(|s| s.id == "T2").unwrap();
    let p = t2.points[0].clone();
    let s1 = line.sections.iter().find(|s| s.id == "S1").unwrap();
    let set = s1.points.iter().find(|p| p.structure == "T2").unwrap().set;
    with_a_post(&mut line, "T2", set, p.position, &p.label, 1.3);
    let budget = ohl_wirefe::default_fe_budget();
    let known: Vec<String> = cases.iter().map(|c| c.name.clone()).collect();
    let sections = ohl_sections::SectionLibrary::default();
    let setup = prepare_structure_loads(
        &line, &library, &types, &sections, &weather, &cases, &budget, None, None,
    );
    let setup = Some(&setup);
    let r = structure_loads_at(&line, &library, &weather, &cases, &known, &budget, setup);
    let mut more = false;
    for c in r.into_iter().map(Result::unwrap) {
        let l = c.level.as_ref().unwrap();
        assert!(l.failed.is_none() && c.failed.is_empty(), "{:?}", c.failed);
        let each = [moment(&l.rigid, "T2"), moment(&l.flexible, "T2")];
        more |= (0..3).any(|k| each[1][k].abs() > each[0][k].abs() + 0.05);
        largest(moment(&c.loads, "T2"), &each, &c.case.name);
    }
    assert!(more);
}
