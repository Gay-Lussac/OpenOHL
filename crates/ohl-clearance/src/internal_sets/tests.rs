// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The internal clearances under several parameter sets, compared with the
//! line under each set alone.

use std::collections::{HashMap, HashSet};

use super::*;
use crate::geometry::P3;
use crate::internal::tests::{example_insulators, typed_with_volumes};
use crate::internal::{
    BodyMember, InternalReport, InternalRule, Part, SolvedCase, StructureBody, check,
};
use crate::rules::Requirement;
use ohl_core::budget::Budget;
use ohl_core::units::{Stress, Temperature};
use ohl_line::parameters::Parameters;

/// The typed example with INVENTED volumes, every structure on both of its
/// routes, the line's own parameters and others: a much softer string and the
/// other law of an oblique wind.
fn line() -> (Line, ohl_cables::Library, Parameters, Parameters) {
    let (mut line, library, _) = typed_with_volumes();
    let both: Vec<String> = line.routes.iter().map(|r| r.id.clone()).collect();
    for s in &mut line.structures {
        s.routes.clone_from(&both);
    }
    let own = line.parameters();
    let mut other = own.clone();
    other.defaults.insulator_stiffness *= 1e-3;
    other.solver.wind.law = match own.solver.wind.law {
        ohl_weather::ObliqueLaw::Projected => ohl_weather::ObliqueLaw::CrossFlow,
        _ => ohl_weather::ObliqueLaw::Projected,
    };
    (line, library, own, other)
}

/// An INVENTED body per structure: an arm through every string's top and a
/// mast.
fn bodies(line: &Line) -> Vec<StructureBody> {
    let body = |s: &ohl_line::Structure| {
        let at = s.position;
        let mut members: Vec<BodyMember> = (s.strings.iter().enumerate())
            .map(|(k, x)| {
                let t = s.node(&x.top).unwrap().position();
                BodyMember {
                    id: Some(format!("arm{k}")),
                    line: vec![[t[0] - 1.0, t[1], t[2]], [t[0] + 1.0, t[1], t[2]]],
                    solid: Vec::new(),
                }
            })
            .collect();
        members.push(BodyMember {
            id: Some("mast".into()),
            line: vec![at, [at[0], at[1], at[2] + 40.0]],
            solid: Vec::new(),
        });
        StructureBody {
            structure: s.id.clone(),
            equipment: Vec::new(),
            members,
        }
    };
    line.structures.iter().map(body).collect()
}

fn cases() -> [WeatherCase; 2] {
    let still = WeatherCase::still("still", Temperature::from_celsius(40.0));
    let mut wind = WeatherCase::still("wind", Temperature::from_celsius(10.0));
    wind.wind_pressure = Stress::from_si(800.0);
    wind.wind_direction = Some(ohl_weather::WindDirection::Angle(45.0));
    [still, wind]
}

type Solved = Vec<(WeatherCase, Vec<SectionShape>, Vec<JumperShape>)>;

fn solved(line: &Line, library: &ohl_cables::Library) -> Solved {
    (cases().into_iter())
        .map(|case| {
            let shapes: Vec<SectionShape> = ohl_line::solve::solve_line(line, library, &case)
                .into_iter()
                .map(Result::unwrap)
                .collect();
            let jumpers = ohl_loads::jumper_sets::solve_jumpers(line, library, &case, &shapes)
                .into_iter()
                .map(Result::unwrap)
                .collect();
            (case, shapes, jumpers)
        })
        .collect()
}

fn rules() -> [InternalRule; 1] {
    [InternalRule {
        distance: Requirement::Fixed(1.0),
        ..InternalRule::blank("invented 1 m")
    }]
}

fn views<'a>(solved: &'a Solved, sets: &'a [CaseSets<'a>]) -> Vec<SolvedCase<'a>> {
    (solved.iter().enumerate())
        .map(|(k, (c, s, j))| SolvedCase {
            name: &c.name,
            wind: c.wind_pressure.si() > 0.0,
            sections: s,
            jumpers: j,
            sets: sets.get(k),
        })
        .collect()
}

fn run(line: &Line, solved: &Solved, sets: &[CaseSets]) -> InternalReport {
    check(
        line,
        &views(solved, sets),
        &bodies(line),
        &string_fits(line, &example_insulators()),
        &rules(),
        &Default::default(),
        &Budget::new(),
    )
    .unwrap()
}

fn of_all<'a>(
    sets: &'a Sets,
    line: &Line,
    lib: &ohl_cables::Library,
    s: &Solved,
) -> Vec<CaseSets<'a>> {
    let s: Vec<_> = s.iter().map(|(c, s, j)| (c, &**s, &**j)).collect();
    sets.solve(line, lib, &s, &|| false).unwrap()
}

fn sets_of(line: &Line) -> Option<Sets> {
    let with_body: HashSet<&str> = line.structures.iter().map(|s| s.id.as_str()).collect();
    Sets::of(line, &example_insulators(), &with_body)
}

/// Each part's distance by case, structure and part (a jumper's two still
/// shapes as one).
fn distances(r: &InternalReport) -> HashMap<(String, String, String), f64> {
    (r.rows.iter())
        .map(|x| {
            let part = x.part.to_string().replace(", other shape", "");
            ((x.case.clone(), x.structure.clone(), part), x.distance)
        })
        .collect()
}

/// A line of one set: nothing to solve again, no words.
#[test]
fn a_line_of_one_set_is_checked_as_before() {
    let (mut line, library, own, _) = line();
    assert!(sets_of(&line).is_none());
    for r in &mut line.routes {
        r.parameters = Some(own.clone());
    }
    assert!(sets_of(&line).is_none());
    let r = run(&line, &solved(&line, &library), &[]);
    assert!(!r.rows.is_empty() && r.rows.iter().all(|x| x.under.is_none()));
    assert!(!r.notes.iter().any(|n| n.contains("Parameters per route")));
}

/// Every part is as near as under the set that brings it nearest, whichever of
/// the two is the line's; only a jumper, and a part beside another section's
/// fittings, can be nearer still. Each row names its set. Before, the parts
/// were under the first route's alone.
#[test]
fn every_part_under_each_set_its_section_can_be_under() {
    let (base, library, own, other) = line();
    let alone = |p: &Parameters| {
        let line = base.with_parameters(p);
        distances(&run(&line, &solved(&line, &library), &[]))
    };
    let (a, b) = (alone(&own), alone(&other));
    assert_eq!(a.len(), b.len());
    for first in [true, false] {
        let mut line = base.clone();
        let two = if first {
            [&own, &other]
        } else {
            [&other, &own]
        };
        for (r, p) in line.routes.iter_mut().zip(two) {
            r.parameters = Some(p.clone());
        }
        let drawn = solved(&line, &library);
        let one = run(&line, &drawn, &[]);
        let said =
            |r: &InternalReport, what: &str| r.notes.iter().filter(|n| n.contains(what)).count();
        assert_eq!(said(&one, "under the first route's only"), 1);
        let sets = sets_of(&line).unwrap();
        let of_sets = of_all(&sets, &line, &library, &drawn);
        assert!(of_sets.iter().all(|c| c.not_solved.is_empty()));
        let r = run(&line, &drawn, &of_sets);
        assert_eq!(said(&r, "under the first route's only"), 0);
        assert_eq!(
            said(&r, "per part, weather case and rule the worst is kept"),
            1
        );
        assert_eq!(
            said(&r, "each solve has both under one set"),
            1,
            "{:?}",
            r.notes
        );
        assert_eq!(r.rows.len(), a.len(), "one row per part");
        let words: Vec<String> = (0..sets.sets.sets.len())
            .map(|i| format!("under {}", sets.sets.words(i)))
            .collect();
        let (mut equal, mut from_second) = (0, 0);
        for x in &r.rows {
            let part = x.part.to_string().replace(", other shape", "");
            let key = (x.case.clone(), x.structure.clone(), part);
            let least = a[&key].min(b[&key]);
            assert!(x.distance <= least + 1e-6, "{x:?}, not {least}");
            let under = x.under.as_ref().unwrap();
            if words.contains(&under.words) {
                assert!((x.distance - least).abs() < 1e-6, "{x:?}, not {least}");
                equal += 1;
                let second = under.sections[0].1 == sets.sets.governing(0);
                from_second += usize::from(!second && (a[&key] - b[&key]).abs() > 1e-3);
            }
            assert!(x.case_words().contains(" under "), "{}", x.case_words());
        }
        assert!(equal > 20 && from_second > 3, "{equal} {from_second}");
        assert!(r.csv(&rules()).lines().nth(1).unwrap().contains("under "));
        // The views draw what was measured: the part's point is on its wire.
        for v in crate::internal_view::views(&r, &views(&drawn, &of_sets), &bodies(&line)) {
            if !matches!(v.row.part, Part::Conductor { .. } | Part::Jumper(_)) {
                continue;
            }
            let own = v.wires.iter().filter(|(_, own)| *own).map(|(p, _)| p);
            let d = (own.flat_map(|p| p.windows(2)))
                .map(|w| {
                    let (q, _) = crate::geometry::closest_on_segment(v.row.at, w[0], w[1]);
                    crate::geometry::distance(v.row.at, q)
                })
                .fold(f64::INFINITY, f64::min);
            // (A subconductor lies beside the bundle's middle.)
            assert!(d < 0.5, "{d}: {:?}", v.row);
        }
    }
}

/// The jumper between S1 and the branch's S3 in its states but the one drawn:
/// under one set for all as in the line under that set, its ends at each
/// section's clamps in every one.
#[test]
fn a_jumper_hangs_from_each_section_under_its_own_set() {
    let (mut line, library, own, other) = line();
    for (r, p) in line.routes.iter_mut().zip([&own, &other]) {
        r.parameters = Some(p.clone());
    }
    let drawn = solved(&line, &library);
    let sets = sets_of(&line).unwrap();
    let of_sets = of_all(&sets, &line, &library, &drawn);
    let whole = solved(&line.with_parameters(&other), &library);
    let second = 1 - sets.drawn("S1");
    for (c, of_case) in of_sets.iter().enumerate() {
        let ways = &of_case.jumpers;
        // Two sections under two sets, the jumper under those there: 2 + 2 · 2.
        assert_eq!(ways.len(), 5);
        for w in ways {
            let js = w.solved.as_ref().unwrap();
            let set = |id: &str| w.sections.iter().find(|(s, _)| s == id).unwrap().1;
            assert!(w.own == set("S1") || w.own == set("S3"));
            for (id, p, end) in [
                ("S3", 0, js.points[0]),
                ("S1", 2, *js.points.last().unwrap()),
            ] {
                let shape = sets.shape(of_case, id, set(id));
                let shape =
                    shape.unwrap_or_else(|| drawn[c].1.iter().find(|s| s.section == id).unwrap());
                let d = crate::geometry::distance(end, shape.clamps[p]);
                assert!(d < 0.35, "{d}: {id}");
            }
            if [set("S1"), set("S3"), w.own] == [second; 3] {
                let alone = &whole[c].2[0].points;
                assert_eq!(alone.len(), js.points.len());
                for (x, y) in alone.iter().zip(&js.points) {
                    assert!(crate::geometry::distance(*x, *y) < 1e-6);
                }
            }
        }
        let mixed = ways.iter().filter(|w| w.sections[0].1 != w.sections[1].1);
        assert_eq!(mixed.count(), 4);
    }
}

/// By hand: S11's string at T2 hangs under the other route's parameters with a
/// fitting beside S1's conductor. Found for S1 under either set, and not for S2
/// itself under the line's, whose string is then not there.
#[test]
fn a_part_beside_another_sections_fitting_under_another_set() {
    let (mut line, library, own, other) = line();
    for (r, p) in line.routes.iter_mut().zip([&own, &other]) {
        r.parameters = Some(p.clone());
    }
    let drawn = solved(&line, &library);
    let sets = sets_of(&line).unwrap();
    let mut of_sets = of_all(&sets, &line, &library, &drawn);
    let before = run(&line, &drawn, &of_sets);
    // The string moved beside S1's wire, 2 m out in the span after T2.
    let s1 = drawn[0].1.iter().find(|s| s.section == "S1").unwrap();
    let wire: P3 = s1.spans[1].points[1];
    let shape = (of_sets[0].sections[0].iter_mut())
        .find(|s| s.section == "S2")
        .unwrap();
    let st = &mut shape.strings[1][0];
    let by = [0, 1, 2].map(|k| wire[k] - st.top[k]);
    for end in [&mut st.top, &mut st.bottom] {
        *end = [0, 1, 2].map(|k| end[k] + by[k]);
    }
    let r = run(&line, &drawn, &of_sets);
    let row = |r: &InternalReport, section: &str| {
        let span = Part::Conductor {
            section: section.into(),
            span: 1,
        };
        (r.rows.iter())
            .find(|x| x.case == "still" && x.structure == "T2" && x.part == span)
            .unwrap()
            .clone()
    };
    let near = row(&r, "S1");
    assert!(
        near.distance < 0.5 && row(&before, "S1").distance > 1.0,
        "{near:?}"
    );
    assert!(near.grounded.as_ref().unwrap().starts_with("string S11 "));
    let words = near.under.unwrap().words;
    assert!(
        words.ends_with(", the fitting under route branch's parameters"),
        "{words}"
    );
    // S2's own conductor: with its string under the same set alone.
    let theirs = row(&r, "S2").under.unwrap().words;
    assert!(!theirs.contains("fitting"), "{theirs}");
}

/// A structure on routes of two versions of its type: one body measured, said.
#[test]
fn several_versions_of_a_body_are_said() {
    use ohl_line::route_libraries::{RouteLibraries, RouteLibrary};
    let (mut line, library, ..) = line();
    line.route_libraries = std::sync::Arc::new(RouteLibraries {
        sets: vec![RouteLibrary {
            routes: vec!["branch".into()],
            entries: [(
                "structures".to_owned(),
                [("type-02".to_owned(), "type-02__other1".to_owned())].into(),
            )]
            .into(),
            words: String::new(),
        }],
        ..RouteLibraries::default()
    });
    let r = run(&line, &solved(&line, &library), &[]);
    let said: Vec<&String> = (r.notes.iter())
        .filter(|n| n.contains("different versions of their type"))
        .collect();
    assert_eq!(said.len(), 1, "{:?}", r.notes);
    assert!(
        said[0].starts_with("NOT ON THE SAFE SIDE: structure(s) T2, T4 "),
        "{said:?}"
    );
}
