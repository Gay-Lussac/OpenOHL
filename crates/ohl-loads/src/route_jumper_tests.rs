// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! What the routes' own parameters do to the loads beside the sections'
//! (2026-12-28): the breaks shown at calculation level 3 are those of the set
//! kept. Every line and value here is INVENTED.

use ohl_weather::ObliqueLaw;

use super::*;
use crate::parameter_sets::{keep_worst, load_variants};

fn weather() -> Vec<WeatherCase> {
    ohl_weather::WeatherCases::parse(
        "[[case]]\nname = \"calm\"\ntemperature = \"15 °C\"\n\
         [[case]]\nname = \"oblique\"\ntemperature = \"15 °C\"\nwind_pressure = \"800 Pa\"\n\
         wind_direction = 45\n",
    )
    .unwrap()
    .cases
}

fn at<'a>(loads: &'a [AttachmentLoad], s: &str) -> Vec<&'a AttachmentLoad> {
    loads.iter().filter(|l| l.structure == s).collect()
}

/// With a wire broken in every span at calculation level 3, a structure's
/// loads kept from another route's set have that set's breaks, moves and
/// largest change beside them, not those of the set not kept.
#[test]
fn the_breaks_of_a_flexible_structure_are_of_the_set_kept() {
    let (mut line, library, types, _, _) = crate::level_tests::example();
    line.solver.wind.law = ObliqueLaw::CrossFlow;
    let mut p = line.parameters();
    p.solver.wind.law = ObliqueLaw::Projected;
    line.routes[1].parameters = Some(p);
    let both: Vec<String> = line.routes.iter().map(|r| r.id.clone()).collect();
    for s in &mut line.structures {
        s.routes.clone_from(&both);
    }
    let mut weather = weather();
    weather.push(weather[0].clone());
    weather[2].name = "everyday".into();
    let cases = [LoadCase {
        name: "broken".into(),
        broken: Some(BrokenWire {
            section: "S1".into(),
            span: BrokenSpan::Every,
            set: None,
            subconductors: None,
        }),
        ..LoadCase::from_weather("oblique")
    }];
    let known = vec!["broken".to_owned()];
    let sections = ohl_sections::SectionLibrary::default();
    let budget = ohl_wirefe::default_fe_budget();
    let compute = |line: &Line| {
        let setup = prepare_structure_loads(
            line, &library, &types, &sections, &weather, &cases, &budget, None, None,
        );
        let loads: Vec<CaseLoads> = structure_loads_at(
            line,
            &library,
            &weather,
            &cases,
            &known,
            &budget,
            Some(&setup),
        )
        .into_iter()
        .collect::<Result<_, _>>()
        .unwrap();
        let usage = capacity::usage(line, &types, &library, &weather, &loads);
        (loads, usage)
    };
    let (mut own, mut usage) = compute(&line);
    let first = own.clone();
    let variants = load_variants(&line);
    assert_eq!(variants.len(), 1);
    let (words, variant, on) = &variants[0];
    let (theirs, their_usage) = compute(variant);
    keep_worst(&mut own, &mut usage, &theirs, their_usage, on, words);
    let l = |c: &[CaseLoads]| c[0].level.clone().unwrap();
    let (kept, base, other) = (l(&own), l(&first), l(&theirs));
    let taken: Vec<&str> = (usage[0].structures.iter())
        .filter(|s| s.under.is_some())
        .map(|s| s.structure.as_str())
        .collect();
    assert!(taken.contains(&"T2"), "{taken:?}");
    let mut wrong = 0;
    for s in line.structures.iter().map(|s| s.id.as_str()) {
        let of = if taken.contains(&s) { &other } else { &base };
        for (a, b, not) in [
            (&kept.rigid_each, &of.rigid_each, &base.rigid_each),
            (&kept.flexible_each, &of.flexible_each, &base.flexible_each),
        ] {
            assert_eq!(a.len(), b.len());
            for ((a, b), not) in a.iter().zip(b).zip(not) {
                let most = |l: &BrokenLoads| crate::parameter_sets::components(&l.loads, s);
                println!(
                    "{s} span {}: shown {:.0?} N, of the set kept {:.0?} N, of the other {:.0?} N",
                    a.span,
                    most(a),
                    most(b),
                    most(not)
                );
                wrong += usize::from(a.span != b.span || at(&a.loads, s) != at(&b.loads, s));
            }
        }
        let shown = |l: &FlexibleLoads| (l.largest_change(s), l.largest_move(s).cloned());
        println!("{s}: {:?}; of the set kept {:?}", shown(&kept), shown(of));
        wrong += usize::from(shown(&kept) != shown(of));
    }
    assert_eq!(wrong, 0);
}
