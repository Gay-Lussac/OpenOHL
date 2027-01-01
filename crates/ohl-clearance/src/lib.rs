// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Clearances of solved wires (DESIGN_GOALS §13): **vertical and radial**
//! clearances by rule (`.ohlr`, [`rules`]) to the ground, to points of
//! chosen classes (LiDAR), to wires of other lines and to other wires of
//! the same line ([`checks`]); the checks of one weather case as the
//! command line and the application run them ([`case`]); the lowest
//! clearances over several cases ([`envelope`]).
//!
//! Further checks of solved wires: galloping ellipses between the wires of
//! a span ([`galloping`]), blown-out wires against the right of way
//! ([`blowout`]), vegetation encroachment and fall-in ([`vegetation`]),
//! and as-built wires fitted to LiDAR points and compared with the model
//! ([`wirefit`]).
//! The electrified parts at each structure against its own body:
//! [`internal`]. The conductor jump when the ice drops, against the other
//! wires of its span: [`ice_shedding`].
//!
//! Vertical ground clearance, for example, is found under every piece of
//! the solved wire polyline (closely spaced points on the exact catenary)
//! at every TIN edge crossing ([`Terrain::profile`]), where both the ground
//! (exactly) and the wire piece (to within its chord sag) are linear, so
//! the minimum of their difference is at one of those points. The wire's
//! chord sag over a piece is about \\( L^2 / (8C) \\) for a piece of length
//! L and catenary constant C — about 3 mm for 6 m pieces at C = 1500 m.
//!
//! Every clearance is to the conductor's **surface**: its radius (iced in
//! a case with ice) and the bound of that chord sag
//! ([`ohl_line::solve::polyline_error`]) are taken off the distance to its
//! axis ([`Wire::allowance`]), so a clearance is never more than the exact
//! one.
//!
//! [`Terrain::profile`]: ohl_terrain::Terrain::profile

/// Every clearance of the wires is computed with the structures rigid in
/// the wire solve (2026-11-08: said with the reports, not on the safe
/// side): a structure giving under the wires' pull lowers their sags. The
/// note of a line at calculation level 1 or 2 ([`rigid_structures_at`]).
/// Since 2026-11-24 it no longer says that levels 3 and 4 take the
/// structures' flexibility here: the clearance checks solve the wires rigid
/// at every level (the wire tensions, string checks and structure loads
/// take the level).
pub const RIGID_STRUCTURES: &str = "NOT ON THE SAFE SIDE: the structures rigid in the wire \
     solve — a structure giving under the wires' pull lets the wires hang lower, so a \
     clearance below them can be smaller than shown; the clearance checks do not take the \
     structures' flexibility at any calculation level yet (levels 3 and 4 take it in the wire \
     tensions, string checks and structure loads), so keep a margin";

/// The rigid-structures note of a clearance report for `line`'s calculation
/// level ([`rigid_structures_at`]).
pub fn rigid_structures(line: &ohl_line::Line) -> String {
    rigid_structures_at(line.solver.structures)
}

/// The rigid-structures note of a clearance report at the calculation
/// level `level` (decided 2026-11-24: at level 3 keep the note and say
/// exactly what is not covered; at level 4 drop it only where that level
/// really takes the structures' flexibility in the check). The clearance
/// checks (clearance zones, internal clearances, safety volumes,
/// vegetation) solve the wires with the structures rigid at every level —
/// none takes the level yet — so a line at level 3 or 4 gets a note naming
/// its level and what is left out (the whole flexibility, not only level
/// 4's non-linear part); levels 1–2 [`RIGID_STRUCTURES`].
pub fn rigid_structures_at(level: ohl_line::StructuresInSolve) -> String {
    use ohl_line::StructuresInSolve;
    let (n, what) = match level {
        StructuresInSolve::Rigid => return RIGID_STRUCTURES.to_owned(),
        StructuresInSolve::Linear => (3, "a linear stiffness at their attachment points"),
        StructuresInSolve::Full => (4, "their full non-linear models"),
    };
    format!(
        "NOT ON THE SAFE SIDE: this check solves the wires with the structures rigid although \
         the line asks for calculation level {n} (structures as {what}) — the clearance checks \
         do not take the calculation level yet, so the structures giving under the wires' pull, \
         which lets the wires hang lower, is left out and a clearance below them can be smaller \
         than shown; the wire tensions, string checks and structure loads take level {n}, this \
         check not yet: keep a margin"
    )
}

pub mod blowout;
pub mod calculation;
pub mod case;
pub mod case_names;
pub mod check_scope;
pub mod checks;
pub mod departure_limits;
pub mod envelope;
pub mod fall;
pub mod found;
pub mod galloping;
pub mod geometry;
pub mod grounded;
pub mod ice_shedding;
pub mod implausible;
pub mod internal;
pub mod internal_equipment;
pub mod internal_sets;
pub mod internal_shapes;
pub mod internal_view;
pub mod isoclearance;
pub mod jumper_swaps;
pub mod kept;
mod levels;
pub mod lightning;
pub mod not_checked;
pub mod parameter_sets;
mod pass;
pub mod phase_distance;
mod point_blocks;
pub mod positions;
pub mod reach;
pub mod rules;
pub mod safety_volume;
pub mod solve_notes;
pub mod stretches;
pub mod strings;
#[cfg(test)]
#[path = "../../../tools/test_temp_dirs.rs"]
mod temp_dirs;
pub mod tension;
pub mod unequal_wind;
pub mod vegetation;
pub mod volumes;
pub mod wire_arc;
pub mod wire_cut;
pub mod wirefit;
pub mod work_sites;
pub mod written;
pub mod zone;
pub mod zone_arc;
pub mod zone_cut;
pub mod zone_progress;
pub mod zone_run;

pub use case::{
    CasePairCheck, CaseTargets, Outcome, RuleCheck, Skipped, WiresChecked, applies, cases_not_run,
    check_case, check_case_pairs, lowest, no_wire, voltages_of,
};
pub use checks::{
    Hit, PairMode, PairResult, PointCheck, Wire, WireResult, WireSet, wires_both_shapes, wires_of,
};
pub use envelope::{Envelope, EnvelopeEntry};
pub use not_checked::NotChecked;
pub use rules::Wires;
pub use rules::{
    CheckScope, CircuitFilter, PairVoltage, Required, Requirement, Rule, RuleSet, Target,
    WindSides, WindSteps,
};
pub use zone::{Measure, Zone, ZoneFinding, ZoneReport, ZoneRule};

#[cfg(test)]
mod tests {
    use super::*;
    use ohl_core::units::Temperature;

    /// The rigid-structures note per calculation level (decided 2026-11-24):
    /// levels 1–2 the note as before (without the claim that levels 3 and 4
    /// take the flexibility here); levels 3 and 4 kept — the clearance
    /// checks solve rigid at every level — naming the level and what is left
    /// out; the safety volumes' notes take the line's level.
    #[test]
    fn the_rigid_structures_note_by_calculation_level() {
        use ohl_line::StructuresInSolve;
        let rigid = rigid_structures_at(StructuresInSolve::Rigid);
        assert_eq!(rigid, RIGID_STRUCTURES);
        assert!(!rigid.contains("levels 3 and 4 take the structures' flexibility (Calculation"));
        for (level, n, what) in [
            (StructuresInSolve::Linear, 3, "a linear stiffness"),
            (StructuresInSolve::Full, 4, "their full non-linear models"),
        ] {
            let t = rigid_structures_at(level);
            assert!(t.starts_with("NOT ON THE SAFE SIDE: this check solves the wires with the"));
            assert!(
                t.contains(&format!("calculation level {n} (structures as {what}")),
                "{t}"
            );
            assert!(
                t.contains("a clearance below them can be smaller than shown"),
                "{t}"
            );
            assert!(t.ends_with("this check not yet: keep a margin"), "{t}");
        }
        let (mut line, _) = example();
        let notes = |line: &Line| {
            crate::safety_volume::safe_side_notes(
                line,
                &[],
                crate::safety_volume::WindMode::None,
                WindSteps::default(),
            )
        };
        assert_eq!(notes(&line)[0], RIGID_STRUCTURES);
        line.solver.structures = StructuresInSolve::Full;
        assert_eq!(
            notes(&line)[0],
            rigid_structures_at(StructuresInSolve::Full)
        );
    }
    use ohl_line::Line;
    use ohl_line::solve::SectionShape;
    use ohl_terrain::{SurveyPoint, Terrain};
    use ohl_weather::WeatherCase;
    use std::path::Path;

    fn example() -> (Line, ohl_cables::Library) {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let line =
            Line::load(&root.join("examples/synthetic-line/synthetic-line.ohl.json")).unwrap();
        let library = ohl_cables::Library::load(&root.join("libraries/cables")).unwrap();
        (line, library)
    }

    fn solved(temperature: f64) -> Vec<SectionShape> {
        let (line, library) = example();
        let case = WeatherCase::still("t", Temperature::from_celsius(temperature));
        ohl_line::solve::solve_line(&line, &library, &case)
            .into_iter()
            .map(Result::unwrap)
            .collect()
    }

    /// The spans' wires at `temperature` and their ground clearances
    /// (vertical, `required` m).
    fn ground(temperature: f64, terrain: &Terrain, required: f64) -> Vec<(Wire, WireResult)> {
        let (line, _) = example();
        let wires = wires_of(&line, &solved(temperature), &[]);
        let rule = &RuleSet::ground(required).rules[0];
        let results = checks::ground_check(rule, &wires, terrain);
        wires.into_iter().zip(results).collect()
    }

    /// l_k is 0 at a section's end even when its strings are not marked
    /// as tension strings (an import without tension insulators, decided
    /// 2026-11-12), and the same with them marked.
    #[test]
    fn lk_is_zero_at_a_sections_end_whatever_the_strings_are_marked() {
        use crate::phase_distance::conductors;
        let (line, library) = example();
        let shapes = solved(10.0);
        let mut unmarked = line.clone();
        for st in &mut unmarked.structures {
            for x in &mut st.strings {
                x.strain = false;
            }
        }
        for l in [&line, &unmarked] {
            let cs = conductors(l, &shapes, &library);
            assert!(!cs.is_empty());
            for c in &cs {
                let section = l.sections.iter().find(|s| s.id == c.wire.section).unwrap();
                let end = |p: Option<&ohl_line::SectionPoint>| {
                    p.map(|p| format!("{}:{}", p.structure, p.set))
                };
                let (first, last) = (end(section.points.first()), end(section.points.last()));
                for (k, key) in c.wire.ends.iter().enumerate() {
                    if Some(key) == first.as_ref() || Some(key) == last.as_ref() {
                        assert_eq!(c.lk[k], 0.0, "{key}");
                    }
                }
            }
        }
    }

    /// The LeV distance between conductors on the synthetic line at
    /// 10 °C, still air: every pair between the same two structures is
    /// checked once, with its terms consistent (z from them); the
    /// circuits ticked limit the pairs.
    #[test]
    fn phase_distances_on_the_example() {
        use crate::phase_distance::tests::TestCode;
        use crate::phase_distance::{PhaseDistanceSettings, check, conductors};
        let (line, library) = example();
        let shapes = solved(10.0);
        let cs = conductors(&line, &shapes, &library);
        let settings = PhaseDistanceSettings::default();
        let budget = ohl_core::budget::Budget::new();
        let pairs = check(&settings, &cs, &budget, || Ok(TestCode)).unwrap();
        assert!(!pairs.is_empty());
        for p in &pairs {
            let w = &p.worst;
            let (k, c) = (&w.values[..2], w.values[2]);
            let term = |i: usize| k[i] * (w.sag[i] + w.lk[i]).sqrt();
            assert!((w.required - (term(0).max(term(1)) + c).max(0.9)).abs() < 1e-9);
            assert!(w.distance > 0.0 && (0.0..=90.0).contains(&w.beta));
            assert!(k.iter().all(|k| (0.6..=0.7).contains(k)));
            // Between the same two structures.
            let ends = |i: usize| {
                let mut e: Vec<String> = cs[i].wire.end_structures().map(str::to_owned).collect();
                e.sort();
                e
            };
            assert_eq!(ends(p.a), ends(p.b));
        }
        // No pair twice.
        let mut keys: Vec<(usize, usize)> = pairs.iter().map(|p| (p.a, p.b)).collect();
        keys.sort_unstable();
        keys.dedup();
        assert_eq!(keys.len(), pairs.len());
        // One circuit ticked: only its pairs (and its earth wires').
        let first = cs
            .iter()
            .find(|c| c.wire.potential.is_some())
            .unwrap()
            .wire
            .circuit
            .clone();
        let one = PhaseDistanceSettings {
            circuits: Some(std::iter::once(first.clone()).collect()),
            ..PhaseDistanceSettings::default()
        };
        let some = check(&one, &cs, &budget, || Ok(TestCode)).unwrap();
        assert!(some.len() <= pairs.len());
        assert!(
            some.iter()
                .all(|p| cs[p.a].wire.circuit == first && cs[p.b].wire.circuit == first)
        );
        // The sections' plugin columns go with their conductors (the
        // plugin reads the insulation level there); the cables' sizes.
        let mut low = line.clone();
        for s in &mut low.sections {
            s.fields
                .insert("example.insulation_level".into(), "low".into());
        }
        let cs_low = conductors(&low, &shapes, &library);
        assert!(
            cs_low.iter().all(
                |c| c.fields.get("example.insulation_level").map(String::as_str) == Some("low")
            )
        );
        assert!(cs.iter().all(|c| c.diameter_mm > 5.0 && c.mass_kg_m > 0.1));
    }

    /// A span a jumper hangs on (a tap's clamp on it) is paired as any
    /// other, with the strings' lengths of its ends (before 2026-12-24 its
    /// wire was left out, unsaid, and its l_k taken as 0).
    #[test]
    fn a_span_with_a_tap_has_the_same_phase_distances() {
        use crate::phase_distance::tests::TestCode;
        use crate::phase_distance::{PhaseDistanceSettings, check, conductors};
        let (line, library) = example();
        let shapes = solved(10.0);
        let mut tapped = line.clone();
        let mut j = line.jumpers[0].clone();
        for s in &mut tapped.sections {
            for k in 0..s.points.len() - 1 {
                s.span_points.push(ohl_line::SpanPoint {
                    label: format!("TAP{k}"),
                    span: k,
                    at: ohl_line::SpanPlace::at_fraction(0.1),
                    description: String::new(),
                    object: Some(ohl_line::LineObject::clamp(1.0)),
                });
                j.id = format!("TAP {} {k}", s.id);
                j.from = ohl_line::JumperEnd::tap(ohl_line::Tap::Span(ohl_line::SpanPointRef {
                    section: s.id.clone(),
                    point: format!("TAP{k}"),
                }));
                // (Its other end on the same wire: one potential.)
                j.to = ohl_line::JumperEnd::Wire(s.points[k].clone());
                tapped.jumpers.push(j.clone());
            }
        }
        let of = |l: &Line| {
            let cs = conductors(l, &shapes, &library);
            let budget = ohl_core::budget::Budget::new();
            let pairs = check(&PhaseDistanceSettings::default(), &cs, &budget, || {
                Ok(TestCode)
            })
            .unwrap();
            let lk: Vec<[f64; 2]> = cs.iter().map(|c| c.lk).collect();
            let ends = cs.iter().map(|c| c.wire.ends.len()).max();
            let found: Vec<(usize, usize, f64, f64)> = pairs
                .iter()
                .map(|p| (p.a, p.b, p.worst.distance, p.worst.required))
                .collect();
            (ends, lk, found)
        };
        let (without, with) = (of(&line), of(&tapped));
        assert_eq!((without.0, with.0), (Some(2), Some(3)));
        assert!(without.1.iter().flatten().any(|l| *l > 0.0));
        assert_eq!((without.1, without.2), (with.1, with.2));
    }

    /// Lowest subconductor below the centre line, m (0 for one wire).
    fn bundle_low(w: &Wire) -> f64 {
        w.bundle.iter().map(|o| o[1]).fold(0.0, f64::min)
    }

    /// Flat ground at `z` over the whole example line.
    fn flat(z: f64) -> Terrain {
        let p = |x: f64, y: f64| SurveyPoint {
            x,
            y,
            z,
            code: String::new(),
            line: String::new(),
        };
        Terrain::from_points(
            &[
                p(-100.0, -200.0),
                p(1400.0, -200.0),
                p(1400.0, 700.0),
                p(-100.0, 700.0),
            ],
            None,
        )
        .unwrap()
    }

    /// The Clearances tab's check of a weather case (2026-10-27): each
    /// point rule's wires listed only as far in plan as a point counts,
    /// and its own reach — the results of before, bit for bit (rules of
    /// different reaches, vertical and radial, a band).
    #[test]
    fn a_case_check_with_narrow_cells_gives_the_results_of_before() {
        let (line, _) = example();
        let wires = wires_of(&line, &solved(40.0), &[]);
        let set = RuleSet::parse(
            "[[rule]]\nname = \"near\"\ntarget = \"points\"\nclasses = [5]\nvertical = 4.0\n\
             radial = 3.0\nvertical_band = 2.0\n\
             [[rule]]\nname = \"far\"\ntarget = \"points\"\nclasses = [5, 6]\nradial = 12.0\n\
             search_margin = \"8 m\"",
        )
        .unwrap();
        let classes = vec![vec![5u8], vec![5u8, 6]];
        let voltages = voltages_of(&line).unwrap();
        let mut seed: u64 = 0x9e37_79b9_7f4a_7c15;
        let mut next = || {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            (seed >> 11) as f64 / (1u64 << 53) as f64
        };
        let points: Vec<([f64; 3], u8)> = (0..30_000)
            .map(|_| {
                (
                    [
                        -50.0 + next() * 1400.0,
                        -60.0 + next() * 600.0,
                        470.0 + next() * 70.0,
                    ],
                    5 + (next() * 2.0) as u8,
                )
            })
            .collect();
        let run = |full: bool| {
            checks::FULL_CELLS.store(full, std::sync::atomic::Ordering::Relaxed);
            let mut feed = |cs: &[u8], visit: &mut dyn FnMut(f64, f64, f64, u8)| {
                for (p, c) in &points {
                    if cs.contains(c) {
                        visit(p[0], p[1], p[2], *c);
                    }
                }
                Ok(())
            };
            let out = check_case(
                &set.rules,
                "any",
                &wires,
                CaseTargets {
                    voltages: &voltages,
                    other_voltages: &[],
                    ground: None,
                    surfaces: &[],
                    point_classes: &classes,
                    points: Some(&mut feed),
                    other_wires: &[],
                    min_reach: 0.0,
                },
            )
            .unwrap();
            checks::FULL_CELLS.store(false, std::sync::atomic::Ordering::Relaxed);
            out
        };
        let (now, before) = (run(false), run(true));
        assert_eq!(now, before);
        assert!(now.iter().any(|c| match &c.outcome {
            Outcome::Wires(r) => r.iter().any(|r| r.radial.is_some()),
            _ => false,
        }));
    }

    #[test]
    fn flat_ground_clearance_is_the_lowest_wire_point() {
        let shapes = solved(15.0);
        let all = ground(15.0, &flat(480.0), 0.0);
        let spans = shapes.iter().flat_map(|s| &s.spans);
        assert_eq!(all.len(), spans.clone().count());
        for ((w, r), span) in all.iter().zip(spans) {
            let lowest = r.vertical.unwrap().distance;
            // To the surface: the conductor's radius off the axis.
            let expected = span.low_point[2] + bundle_low(w) - 480.0 - w.surface_radius;
            assert!(w.surface_radius > 0.005 && w.polyline_error > 0.0);
            // Over flat ground the lowest clearance is at the wire's low
            // point, less the polyline's bound (mm): never above it.
            assert!(
                (lowest - expected).abs() <= w.polyline_error + 5e-3,
                "{w:?}: {lowest} vs {expected}"
            );
            assert!(lowest <= expected + 1e-9);
        }
    }

    /// On ground sloping across the line, a band beside the wire finds
    /// the higher ground on the uphill side: the clearance drops by the
    /// slope times the band's width across.
    #[test]
    fn ground_within_a_band_beside_the_wire() {
        let (line, _) = example();
        let wires = wires_of(&line, &solved(15.0), &[]);
        let p = |x: f64, y: f64| SurveyPoint {
            x,
            y,
            z: 480.0 + 0.05 * y,
            code: String::new(),
            line: String::new(),
        };
        let terrain = Terrain::from_points(
            &[
                p(-100.0, -200.0),
                p(1400.0, -200.0),
                p(1400.0, 700.0),
                p(-100.0, 700.0),
            ],
            None,
        )
        .unwrap();
        let mut rule = RuleSet::ground(0.0).rules[0].clone();
        assert_eq!(rule.vertical_band, 0.0);
        let low = |rule: &Rule| {
            checks::ground_check(rule, &wires[..1], &terrain)[0]
                .vertical
                .unwrap()
                .distance
        };
        let straight = low(&rule);
        rule.vertical_band = 2.0;
        let banded = low(&rule);
        let w = &wires[0].points;
        let (a, b) = (w[0], w[w.len() - 1]);
        let across_y = ((b[0] - a[0]) / (b[0] - a[0]).hypot(b[1] - a[1])).abs();
        let drop = straight - banded;
        assert!((drop - 0.05 * 2.0 * across_y).abs() < 2e-3, "{drop}");
        // Slices along the line: never more than straight under the wire.
        rule.vertical_band = 0.0;
        rule.vertical_depth = 1.0;
        assert!(low(&rule) <= straight);
    }

    #[test]
    fn heat_reduces_clearance() {
        let terrain = flat(500.0);
        let (cold, hot) = (ground(-20.0, &terrain, 18.0), ground(80.0, &terrain, 18.0));
        for ((_, c), (_, h)) in cold.iter().zip(&hot) {
            assert!(h.vertical.unwrap().distance < c.vertical.unwrap().distance);
        }
        assert!(hot.iter().any(|(_, r)| r.violates()));
        assert!(
            !ground(80.0, &terrain, -100.0)
                .iter()
                .any(|(_, r)| r.violates())
        );
    }

    #[test]
    fn example_survey_hill_is_the_critical_point() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let terrain =
            Terrain::load(&root.join("examples/synthetic-line/synthetic-survey.csv")).unwrap();
        assert_eq!(terrain.skipped_breaklines(), 0);
        for (temperature, range) in [(15.0, 6.0..7.0), (80.0, 4.0..5.5)] {
            let all = ground(temperature, &terrain, 0.0);
            assert!(all.iter().all(|(_, r)| r.vertical.is_some()));
            let (worst, r) = all
                .iter()
                .min_by(|a, b| {
                    let d = |r: &WireResult| r.vertical.unwrap().distance;
                    d(&a.1).total_cmp(&d(&b.1))
                })
                .unwrap();
            let lowest = r.vertical.unwrap();
            // The slack L2 wire over the 8 m hill under span T2–T3.
            assert_eq!((worst.section.as_str(), worst.span), ("S2", 1));
            assert!(
                range.contains(&lowest.distance),
                "{temperature} °C: {lowest:?}"
            );
            assert!((lowest.wire[0] - 470.0).abs() < 30.0);
        }
    }

    #[test]
    fn jumper_clearance_over_flat_ground() {
        let (line, library) = example();
        let case = WeatherCase::still("t", Temperature::from_celsius(15.0));
        let shapes = solved(15.0);
        let jumpers: Vec<_> = ohl_line::jumper::solve_jumpers(&line, &library, &case, &shapes)
            .into_iter()
            .map(Result::unwrap)
            .collect();
        let wires = wires_of(&line, &[], &jumpers);
        assert_eq!(wires[0].section, "jumper:J-T3-branch");
        let rule = &RuleSet::ground(0.0).rules[0];
        let r = &checks::ground_check(rule, &wires[..1], &flat(480.0))[0];
        let expected = jumpers[0].low_point[2] + bundle_low(&wires[0]) - 480.0;
        let got = r.vertical.unwrap().distance;
        // To the surface (the jumper's radius off its axis).
        assert!(wires[0].surface_radius > 0.005);
        assert!(
            (got - (expected - wires[0].allowance())).abs() < 5e-3,
            "{got}"
        );
        assert!(got <= expected - wires[0].surface_radius + 1e-9);
    }

    /// Two INVENTED stiff jumpers side by side that can each rest in two
    /// shapes without wind (2026-12-17): checked together, every pair of
    /// their shapes is measured — all four, each as the two wires alone
    /// give it —, a jumper's two shapes never against each other; against
    /// another line's wires the same; with one shape, the same wires and
    /// results bit for bit.
    #[test]
    fn jumpers_of_two_still_shapes_are_checked_in_all_four_pairs() {
        let (mut line, library) = example();
        let j = &mut line.jumpers[0];
        (j.sag, j.length) = (None, Some(18.0));
        j.bending_stiffness = Some(900.0);
        j.angle_from_deg = Some(-80.0);
        let case = WeatherCase::still("t", Temperature::from_celsius(10.0));
        let shapes = solved(10.0);
        let first = ohl_line::jumper::solve_jumpers(&line, &library, &case, &shapes)
            .remove(0)
            .unwrap();
        let apart = first.other_still_apart().expect("two shapes");
        assert!(apart > 5.0);
        // Its neighbour: the same jumper 3 m along the line, on points of
        // its own.
        let mut def = line.jumpers[0].clone();
        def.id = "J2".into();
        for (end, set) in [(&mut def.from, 901), (&mut def.to, 902)] {
            let ohl_line::JumperEnd::Wire(p) = end else {
                panic!("a wire point")
            };
            p.set = set;
        }
        line.jumpers.push(def);
        let by = |p: &[[f64; 3]]| -> Vec<[f64; 3]> {
            p.iter().map(|p| [p[0] + 3.0, p[1], p[2]]).collect()
        };
        let second = ohl_line::jumper::JumperShape {
            jumper: "J2".into(),
            points: by(&first.points),
            other_still: first.other_still.as_deref().map(by),
            ..first.clone()
        };
        let jumpers = [first, second];
        let wires = wires_both_shapes(&line, &[], &jumpers);
        let names: Vec<String> = wires.iter().map(Wire::named_section).collect();
        let a = &names[0];
        assert_eq!(
            names[1..],
            [
                format!("{a}, other shape"),
                "jumper:J2".into(),
                "jumper:J2, other shape".into()
            ]
        );
        let rules = RuleSet::parse(
            "[[rule]]\nname = \"own\"\ntarget = \"same_line\"\n\
             radial = 50\n\n[[rule]]\nname = \"others\"\ntarget = \"other_lines\"\nradial = 50\n",
        )
        .unwrap()
        .rules;
        let run = |wires: &[Wire], other: &[Wire]| {
            check_case(
                &rules,
                "t",
                wires,
                CaseTargets {
                    voltages: &[None],
                    other_voltages: &[None],
                    ground: None,
                    surfaces: &[],
                    point_classes: &[],
                    points: None,
                    other_wires: other,
                    min_reach: 0.0,
                },
            )
            .unwrap()
        };
        let pairs = |c: &RuleCheck| match &c.outcome {
            Outcome::Pairs(p) => p.clone(),
            x => panic!("{x:?}"),
        };
        let found = run(&wires, &wires[..0]);
        let own = pairs(&found[0]);
        let which: Vec<(usize, usize)> = own.iter().map(|p| (p.a, p.b)).collect();
        assert_eq!(which, [(0, 2), (0, 3), (1, 2), (1, 3)]);
        for p in &own {
            let two = [wires[p.a].clone(), wires[p.b].clone()];
            let alone = pairs(&run(&two, &[])[0]);
            assert_eq!((alone.len(), &alone[0].result), (1, &p.result));
        }
        // The shapes lie metres apart: the pairs' distances differ, and
        // the two first shapes' is not the least of all.
        let d = |k: usize| own[k].result.radial.unwrap().distance;
        assert!((d(0) - d(1)).abs() > 0.5 || (d(0) - d(2)).abs() > 0.5);
        assert!(d(1).min(d(2)) < d(0), "{} {} {}", d(0), d(1), d(2));
        // Another line's jumper of two shapes: the same four pairs.
        let (mine, theirs): (Vec<Wire>, Vec<Wire>) =
            wires.iter().cloned().partition(|w| w.section == *a);
        let across = pairs(&run(&mine, &theirs)[1]);
        let which: Vec<(usize, usize)> = across.iter().map(|p| (p.a, p.b)).collect();
        assert_eq!(which, [(0, 0), (0, 1), (1, 0), (1, 1)]);
        assert_eq!(across[1].result, own[1].result);
        // One shape: nothing added, the same results.
        let one = jumpers.clone().map(|j| ohl_line::jumper::JumperShape {
            other_still: None,
            ..j
        });
        let single = wires_both_shapes(&line, &shapes, &one);
        assert_eq!(single, wires_of(&line, &shapes, &one));
        let of = |wires: &[Wire]| -> Vec<(String, usize, String, usize, WireResult)> {
            pairs(&run(wires, &[])[0])
                .into_iter()
                .filter(|p| !wires[p.a].other_shape && !wires[p.b].other_shape)
                .map(|p| {
                    let (a, b) = (&wires[p.a], &wires[p.b]);
                    (
                        a.section.clone(),
                        a.span,
                        b.section.clone(),
                        b.span,
                        p.result,
                    )
                })
                .collect()
        };
        assert_eq!(
            of(&wires_both_shapes(&line, &shapes, &jumpers)),
            of(&single)
        );
    }

    #[test]
    fn spans_outside_the_survey_have_no_clearance() {
        let p = |x: f64, y: f64| SurveyPoint {
            x,
            y,
            z: 480.0,
            code: String::new(),
            line: String::new(),
        };
        // Survey covers x < 160 only: half of the first span of S1 and S2.
        let terrain = Terrain::from_points(
            &[
                p(-100.0, -50.0),
                p(160.0, -50.0),
                p(160.0, 50.0),
                p(-100.0, 50.0),
            ],
            None,
        )
        .unwrap();
        let all = ground(15.0, &terrain, 0.0);
        assert_eq!((all[0].0.section.as_str(), all[0].0.span), ("S1", 0));
        assert!(all[0].1.vertical.is_some());
        assert_eq!(all[2].0.span, 2);
        assert!(all[2].1.vertical.is_none());
    }
}
