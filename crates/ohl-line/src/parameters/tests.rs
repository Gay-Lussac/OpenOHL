// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Tests of the routes' own parameters: the file, the sets, and every
//! section solved under its route's set — to the bit what the line with
//! that set solves.

use super::*;
use crate::incremental::SolvedLine;
use crate::solve::{SectionShape, solve_line, solve_line_broken};
use crate::{LineError, Route};
use ohl_core::units::{Stress, Temperature};
use ohl_weather::WeatherCase;
use std::path::Path;

fn library() -> ohl_cables::Library {
    ohl_cables::Library::load(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../libraries/cables"))
        .unwrap()
}

/// The example line: routes `main` (S1, S2) and `branch` (S3), a jumper
/// at T3 between S3 and S1.
fn example() -> Line {
    crate::tests::example()
}

/// Parameters differing from the line's: stiffer strings, the jumpers
/// pulling.
fn other(line: &Line) -> Parameters {
    let mut p = line.parameters();
    p.defaults.insulator_stiffness *= 0.25;
    p.electrical = crate::electrical::ElectricalSettings::default();
    p
}

fn bits(r: &[Result<SectionShape, LineError>]) -> Vec<String> {
    r.iter().map(|x| format!("{x:?}")).collect()
}

fn cases() -> Vec<WeatherCase> {
    let mut windy = WeatherCase::still("wind", Temperature::from_celsius(5.0));
    windy.wind_pressure = Stress::from_pascals(600.0);
    vec![
        WeatherCase::still("cold", Temperature::from_celsius(-20.0)),
        WeatherCase::still("hot", Temperature::from_celsius(80.0)),
        windy,
    ]
}

/// A line of today: no route carries a set, one set, written as before.
#[test]
fn a_line_of_today_takes_one_set() {
    let line = example();
    assert!(!line.has_route_parameters());
    assert!(!line.routes_carry_parameters());
    let sets = line.parameter_sets();
    assert!(sets.is_trivial());
    assert_eq!(sets.of_section, vec![vec![0]; line.sections.len()]);
    assert!(!line.to_json().contains("\"parameters\""));
    assert!(
        !line
            .to_json()
            .contains(&format!("\"version\": {}", crate::LINE_FILE_VERSION))
    );
}

/// A route's own set read and written (version 28); a route carrying the
/// line's own set: version 28 too, solved as the line.
#[test]
fn a_routes_set_is_written_at_version_28_and_read_back() {
    let mut line = example();
    let p = other(&line);
    line.routes[1].parameters = Some(p.clone());
    let text = line.to_json();
    assert!(text.contains("\"version\": 28"), "{text}");
    assert!(text.contains("\"parameters\""));
    let back = Line::from_json(&text).unwrap();
    assert_eq!(back.routes[1].parameters.as_ref(), Some(&p));
    assert_eq!(back.route_parameters("branch"), p);
    assert_eq!(back.route_parameters("main"), back.parameters());
    // The line's own set on a route: still written (the route keeps it),
    // one set for the solve.
    let mut same = example();
    same.routes[0].parameters = Some(same.parameters());
    assert!(same.to_json().contains("\"version\": 28"));
    assert!(!same.has_route_parameters());
    assert!(same.parameter_sets().is_trivial());
}

/// Which routes a section takes: those all its structures share; the
/// jumper at T3 makes S1 and S3 solved under both sets.
#[test]
fn sections_take_the_routes_their_structures_share() {
    let mut line = example();
    let routes = line.section_parameter_routes();
    assert_eq!(routes[0], vec!["main".to_owned()]);
    assert_eq!(routes[1], vec!["main".to_owned()]);
    assert_eq!(routes[2], vec!["branch".to_owned()]);
    line.routes[1].parameters = Some(other(&line));
    let sets = line.parameter_sets();
    assert_eq!(sets.sets.len(), 2);
    assert_eq!(sets.sets[1].1, vec!["branch".to_owned()]);
    // S2 on main alone; S3 on branch, joined to S1 by the jumper.
    assert_eq!(sets.of_section[1], vec![0]);
    assert_eq!(sets.governing(2), 1);
    assert!(sets.of_section[2].contains(&0) && sets.of_section[2].contains(&1));
    assert!(sets.of_section[0].contains(&1));
    assert_eq!(sets.words(1), "route branch's parameters");
}

/// Every section solved under its governing set: to the bit what the line
/// with that set solves for it, in every entry point (one case, cases of
/// their own, a broken wire, the live solve).
#[test]
fn each_section_solves_as_the_line_with_its_set() {
    let lib = library();
    let mut line = example();
    let p = other(&line);
    line.routes[1].parameters = Some(p.clone());
    let sets = line.parameter_sets();
    let own = line.with_parameters(&line.parameters());
    let theirs = line.with_parameters(&p);
    let mut differs = false;
    for case in cases() {
        let mixed = bits(&solve_line(&line, &lib, &case));
        let a = bits(&solve_line(&own, &lib, &case));
        let b = bits(&solve_line(&theirs, &lib, &case));
        for k in 0..line.sections.len() {
            let want = if sets.governing(k) == 0 { &a[k] } else { &b[k] };
            assert_eq!(&mixed[k], want, "{} section {k}", case.name);
            differs |= a[k] != b[k];
        }
        let live = SolvedLine::solve(&line, &lib, &case);
        let got: Vec<String> = live
            .results(&line)
            .into_iter()
            .map(|(_, r)| format!("{r:?}"))
            .collect();
        assert_eq!(got, mixed, "{}", case.name);
        assert_eq!(live.per_set().count(), 2);
        let broken = solve_line_broken(
            &line,
            &lib,
            &case,
            "S2",
            0,
            &ohl_wirefe::default_fe_budget(),
        )
        .unwrap();
        let a = solve_line_broken(&own, &lib, &case, "S2", 0, &ohl_wirefe::default_fe_budget())
            .unwrap();
        let b = solve_line_broken(
            &theirs,
            &lib,
            &case,
            "S2",
            0,
            &ohl_wirefe::default_fe_budget(),
        )
        .unwrap();
        for k in 0..line.sections.len() {
            let want = if sets.governing(k) == 0 { &a[k] } else { &b[k] };
            assert_eq!(format!("{:?}", broken[k]), format!("{want:?}"));
        }
    }
    assert!(differs, "the two sets solve the line differently");
}

/// An edit on a line of two sets: the live solve brought up to date
/// equals a fresh solve, and dropping the route's set solves as the line.
#[test]
fn the_live_solve_follows_edits_and_sets() {
    let lib = library();
    let case = cases().remove(2);
    let mut line = example();
    line.routes[1].parameters = Some(other(&line));
    let mut live = SolvedLine::solve(&line, &lib, &case);
    let t6 = line.structures.iter_mut().find(|s| s.id == "T6").unwrap();
    t6.position[2] += 2.0;
    live.update(&line, &lib, &["S3".to_owned()]);
    let fresh = SolvedLine::solve(&line, &lib, &case);
    let s = |x: &SolvedLine, line: &Line| -> Vec<String> {
        x.results(line)
            .into_iter()
            .map(|(_, r)| format!("{r:?}"))
            .collect()
    };
    assert_eq!(s(&live, &line), s(&fresh, &line));
    line.routes[1].parameters = None;
    live.update(&line, &lib, &[]);
    assert_eq!(s(&live, &line), bits(&solve_line(&line, &lib, &case)));
    assert_eq!(live.per_set().count(), 0);
}

/// A small deterministic random source (xorshift).
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.0 = x;
        x
    }
    fn below(&mut self, n: usize) -> usize {
        (self.next() % n.max(1) as u64) as usize
    }
}

/// The oracle over random assignments: routes added at random (each
/// structure on some), random sets on random routes — where one set is on
/// every route, the line solves to the bit as the line with that set; in
/// every assignment each section solves as the line with its governing
/// set.
#[test]
fn random_assignments_solve_as_the_line_with_each_set() {
    let lib = library();
    let case = cases().remove(2);
    let base = example();
    let pool = [base.parameters(), other(&base), {
        let mut p = base.parameters();
        p.defaults.insulator_stiffness *= 4.0;
        p
    }];
    for seed in 1..=24u64 {
        let mut rng = Rng(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15));
        let mut line = base.clone();
        // A third route on some structures (given on the structures).
        if rng.below(2) == 0 {
            line.routes.push(Route::new("third", "third"));
            for s in &mut line.structures {
                if rng.below(3) == 0 {
                    s.routes = vec!["third".to_owned()];
                }
            }
        }
        let one = rng.below(2) == 0;
        let shared = pool[rng.below(pool.len())].clone();
        for r in &mut line.routes {
            r.parameters = match (one, rng.below(3)) {
                (true, _) => Some(shared.clone()),
                (false, 0) => None,
                (false, k) => Some(pool[k].clone()),
            };
        }
        let mixed = bits(&solve_line(&line, &lib, &case));
        if one {
            let want = bits(&solve_line(&line.with_parameters(&shared), &lib, &case));
            assert_eq!(mixed, want, "seed {seed}: one set on every route");
        }
        let sets = line.parameter_sets();
        for (i, (p, _)) in sets.sets.iter().enumerate() {
            let under = bits(&solve_line(&line.with_parameters(p), &lib, &case));
            for k in 0..line.sections.len() {
                if sets.governing(k) == i {
                    assert_eq!(mixed[k], under[k], "seed {seed}: section {k}, set {i}");
                }
            }
        }
    }
}

/// A section solved by itself (a stringing chart, a search, a clipping in)
/// is solved under its own routes' parameters, on the part of the line it
/// reads: to the bit what the whole line with that set gives, with and
/// without the line's lookups; without a set of its route's own, on the line
/// itself.
#[test]
fn a_section_solved_alone_takes_its_routes_set() {
    let lib = library();
    let mut line = example();
    let budget = ohl_wirefe::default_fe_budget();
    let hot = &cases()[1];
    let alone = |l: &Line, k: usize| {
        let s = &l.sections[k];
        let cable = lib.get(&s.cable).unwrap();
        let options = crate::sagging::SaggingOptions::default();
        format!(
            "{:?} {:?} {:?} {:?}",
            crate::solve::solve_one(l, s, &lib, hot),
            crate::solve::clip_lengths(l, s, cable),
            crate::solve::worked_back(l, s, cable, &budget),
            crate::sagging::sagging_table(l, s, cable, &options, &budget),
        )
    };
    assert!(line.for_section_alone(&line.sections[2]).is_none());
    let mut p = other(&line);
    p.solver.blocks = match p.solver.blocks {
        crate::InTheBlocks::EqualH => crate::InTheBlocks::default(),
        _ => crate::InTheBlocks::EqualH,
    };
    line.routes[1].parameters = Some(p.clone());
    let theirs = line.with_parameters(&p);
    let own = line.with_parameters(&line.parameters());
    let sets = line.parameter_sets();
    let mut differs = 0;
    for k in 0..line.sections.len() {
        let want = if sets.governing(k) == 0 {
            &own
        } else {
            &theirs
        };
        let want = alone(want, k);
        assert_eq!(alone(&line, k), want, "section {k}");
        let indexed = crate::lookups::indexed(&line, Some(&lib), || alone(&line, k));
        assert_eq!(indexed, want, "section {k} with the lookups");
        differs += usize::from(want != alone(&own, k));
    }
    assert!(differs > 0, "the two sets give the same");
    // A section being edited, with a point fewer: on the whole line.
    let mut cut = line.sections[2].clone();
    cut.points.pop();
    if cut.points.len() > 1 {
        assert_eq!(
            format!("{:?}", crate::solve::solve_one(&line, &cut, &lib, hot)),
            format!("{:?}", crate::solve::solve_one(&theirs, &cut, &lib, hot)),
        );
    }
}
