// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! An alignment reversed (roadmap O35): its points in the other order, so
//! that its stations run from its other end — and nothing changes
//! physically.
//!
//! What the line keeps by the alignment's direction, and what reversing
//! does with it:
//!
//! - **its points**: in the other order; the stations, offsets (right
//!   and left swap), line angles (right and left turns swap), spans back
//!   and ahead and the structures' order along it are worked out from the
//!   points, so they follow;
//! - **places kept by station** (a span point at a station on a span
//!   measured on this alignment; a structure group's station bounds on
//!   it): measured from the other end, `length − station`
//!   ([`crate::stationing`]: to the micrometre, so that reversing twice
//!   gives the same file back);
//! - **its start station**: kept (the new first point takes it). An
//!   alignment with **station equations** is refused: they would have to
//!   be given again from the other end;
//! - **the structures** stay as they stand: their orientation is an angle
//!   in plan (east, counter-clockwise), their strings' and posts'
//!   directions are in the structure's own axes, so nothing on them turns;
//! - **the sections and jumpers** keep their order: a section's order is
//!   the way it is strung (its first point), which reversing the stations
//!   does not change; its spans, span points, local winds and ice, forces
//!   across "to the right looking ahead" are counted in that order;
//! - **what is relative to the line's direction** is mirrored, not
//!   moved: a wind "from the right" (across the line, or at an angle to
//!   it) blows from the right of the new direction — the other side
//!   physically. Weather cases are not part of the line; a case from the
//!   right before is the case from the left after (the tests compare them
//!   so). A section's side is that of the alignment its spans are
//!   measured on (decided 2026-12-06;
//!   [`crate::solve::sections_against_the_line`]): reversing one
//!   alignment mirrors the side of the sections measured on it, not of
//!   those on another. A jumper's side is still that of the alignment
//!   nearest to it ([`Line::direction_at`]): with several alignments,
//!   reversing one mirrors it only where that one is the nearest. Load
//!   cases relative to a structure's back and ahead spans are mirrored
//!   the same way, and so are the roles of circuits without a start given
//!   (they run along the line from their end that comes first; nothing
//!   physical depends on them).
//!
//! Settings kept outside the line by station (the field windows' cuts, a
//! working set's station range, a sheet range) are not changed.

use crate::stationing::mirrored;
use crate::{Line, SpanPlace};

/// What reversing an alignment changed besides its points, and what to
/// look at.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Reversed {
    /// Span points at a station measured from the other end: (section,
    /// label).
    pub span_points: Vec<(String, String)>,
    /// Structure groups whose station bounds were measured from the other
    /// end.
    pub groups: Vec<String>,
    /// Kept as they were and to be looked at, in words.
    pub notes: Vec<String>,
}

impl Reversed {
    /// In words, for the log and the status line.
    pub fn words(&self) -> String {
        let mut parts = Vec::new();
        if !self.span_points.is_empty() {
            parts.push(format!(
                "{} span point(s) at a station measured from the other end",
                self.span_points.len()
            ));
        }
        if !self.groups.is_empty() {
            parts.push(format!(
                "station bounds of group(s) {} measured from the other end",
                self.groups.join(", ")
            ));
        }
        parts.extend(self.notes.iter().cloned());
        parts.join("; ")
    }
}

/// The plan length of a polyline the same whichever way it runs: its
/// pieces summed from the shortest (reversing gives the same pieces).
fn length_either_way(pts: &[crate::Point]) -> f64 {
    let mut pieces: Vec<f64> = pts
        .windows(2)
        .map(|w| (w[1][0] - w[0][0]).hypot(w[1][1] - w[0][1]))
        .collect();
    pieces.sort_by(f64::total_cmp);
    pieces.iter().sum()
}

impl Line {
    /// Reverses alignment `id` (roadmap O35): see [the module](self) for
    /// what changes and what does not. Refused, saying why, for an unknown
    /// alignment or one with station equations.
    pub fn reverse_alignment(&mut self, id: &str) -> Result<Reversed, String> {
        let k = self
            .alignments
            .iter()
            .position(|a| a.id == id)
            .ok_or_else(|| format!("no alignment {id}"))?;
        if !self.alignments[k].station_equations.is_empty() {
            return Err(format!(
                "alignment {id} has station equations: take them off, reverse it, then give \
                 them again from its other end"
            ));
        }
        let points = crate::route::positions(&self.points_of(&self.alignments[k]));
        let length = length_either_way(&points);
        let mut out = Reversed::default();
        // The span points at a station on a span measured on this
        // alignment (the first alignment holding both its structures, as
        // `Line::span_stations` takes; the order of the alignments does
        // not change, so it is the same one after).
        let views = self.alignment_views();
        let measured_here = |a: &str, b: &str| {
            views
                .iter()
                .find(|v| {
                    v.structures.iter().any(|s| s == a) && v.structures.iter().any(|s| s == b)
                })
                .is_some_and(|v| v.id == id)
        };
        let mut turned: Vec<(usize, usize)> = Vec::new();
        for (s, sec) in self.sections.iter().enumerate() {
            for (p, sp) in sec.span_points.iter().enumerate() {
                let Some(w) = sec.points.get(sp.span..=sp.span + 1) else {
                    continue;
                };
                if sp.at.station().is_some() && measured_here(&w[0].structure, &w[1].structure) {
                    turned.push((s, p));
                }
            }
        }
        for (s, p) in turned {
            let sec = &mut self.sections[s];
            let sp = &mut sec.span_points[p];
            if let Some(st) = sp.at.station() {
                sp.at = SpanPlace::at_station(mirrored(length, st));
                out.span_points.push((sec.id.clone(), sp.label.clone()));
            }
        }
        for g in &mut self.structure_groups {
            let r = &mut g.rules;
            if r.station_from.is_none() && r.station_to.is_none() {
                continue;
            }
            match r.alignment.as_deref() {
                Some(a) if a == id => {
                    let (from, to) = (r.station_from, r.station_to);
                    r.station_from = to.map(|t| mirrored(length, t));
                    r.station_to = from.map(|f| mirrored(length, f));
                    out.groups.push(g.name.clone());
                }
                Some(_) => {}
                None => out.notes.push(format!(
                    "group {}: its station bounds are on any alignment — kept as they were, \
                     look at them",
                    g.name
                )),
            }
        }
        self.alignments[k].points.reverse();
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{GroupRules, SpanPoint, StructureGroup};
    use ohl_core::units::{Stress, Temperature};
    use ohl_weather::{WeatherCase, WindSide};
    use std::path::Path;

    fn library() -> ohl_cables::Library {
        ohl_cables::Library::load(
            &Path::new(env!("CARGO_MANIFEST_DIR")).join("../../libraries/cables"),
        )
        .unwrap()
    }

    /// The example line with something kept by station on its first
    /// alignment: a start station, a span point at a station on its first
    /// section's first span, a group with station bounds there.
    fn example() -> (Line, String) {
        let mut line = crate::tests::example();
        let views = line.alignment_views();
        let id = views[0].id.clone();
        let k = line.alignments.iter().position(|a| a.id == id).unwrap();
        line.alignments[k].start_station = 12_345.678;
        let sec = line
            .sections
            .iter()
            .position(|s| {
                s.points.len() > 1
                    && line
                        .span_stations(&s.points[0].structure, &s.points[1].structure)
                        .is_some()
            })
            .unwrap();
        let (a, b) = {
            let s = &line.sections[sec];
            line.span_stations(&s.points[0].structure, &s.points[1].structure)
                .unwrap()
        };
        let mid = ((a + b) * 0.5 * 1000.0).round() / 1000.0;
        line.sections[sec].span_points.push(SpanPoint {
            label: "by station".into(),
            span: 0,
            at: SpanPlace::at_station(mid),
            description: String::new(),
            object: None,
        });
        line.structure_groups.push(StructureGroup {
            name: "first stretch".into(),
            rules: GroupRules {
                alignment: Some(id.clone()),
                station_from: Some(0.0),
                station_to: Some(400.25),
                ..Default::default()
            },
            ..Default::default()
        });
        line.validate().unwrap();
        (line, id)
    }

    #[test]
    fn reversed_twice_is_the_same_file_byte_for_byte() {
        let (line, id) = example();
        let before = line.to_json();
        let mut once = line.clone();
        let done = once.reverse_alignment(&id).unwrap();
        assert_eq!(done.span_points.len(), 1, "{done:?}");
        assert_eq!(done.groups, vec!["first stretch".to_owned()]);
        once.validate().unwrap();
        assert_ne!(once.to_json(), before);
        let mut twice = once.clone();
        twice.reverse_alignment(&id).unwrap();
        assert_eq!(twice.to_json(), before);
        assert_eq!(twice, line);
    }

    #[test]
    fn the_stations_run_from_the_other_end() {
        let (line, id) = example();
        let mut rev = line.clone();
        rev.reverse_alignment(&id).unwrap();
        let view = |l: &Line| {
            l.alignment_views()
                .into_iter()
                .find(|v| v.id == id)
                .unwrap()
        };
        let (v0, v1) = (view(&line), view(&rev));
        let length = crate::route::plan_length(&crate::route::positions(&v0.alignment));
        let s0 = v0.stations(&line).unwrap();
        let s1 = v1.stations(&rev).unwrap();
        assert_eq!(s0.len(), s1.len());
        for a in &s0 {
            let b = s1.iter().find(|b| b.structure == a.structure).unwrap();
            assert!((a.station + b.station - length).abs() < 1e-6, "{a:?} {b:?}");
            assert!((a.offset + b.offset).abs() < 1e-9, "{a:?} {b:?}");
            assert!(
                (a.line_angle_deg + b.line_angle_deg).abs() < 1e-9,
                "{a:?} {b:?}"
            );
        }
        // The order along it: the other way.
        let order: Vec<&String> = v1.structures.iter().rev().collect();
        assert_eq!(order, v0.structures.iter().collect::<Vec<_>>());
        // The start station is kept; the span point at a station is at
        // the same place of its span.
        assert_eq!(v1.stationing.start, 12_345.678);
        let place = |l: &Line| {
            l.sections
                .iter()
                .find_map(|s| {
                    s.span_points
                        .iter()
                        .any(|p| p.label == "by station")
                        .then(|| l.section_with_fractions(s).into_owned())
                })
                .unwrap()
                .span_points
                .iter()
                .find(|p| p.label == "by station")
                .unwrap()
                .at
                .fraction()
                .unwrap()
        };
        assert!((place(&line) - place(&rev)).abs() < 1e-9);
        // The group takes the same structures (some, not all).
        let k = line.structure_groups.len() - 1;
        let members = line.case_sets().members(k).to_vec();
        assert!(!members.is_empty() && members.len() < line.structures.len());
        assert_eq!(rev.case_sets().members(k), &members[..]);
    }

    #[test]
    fn equations_are_refused_and_nothing_changes() {
        let (mut line, id) = example();
        let k = line.alignments.iter().position(|a| a.id == id).unwrap();
        line.alignments[k]
            .station_equations
            .push(crate::StationEquation {
                back: 12_500.0,
                ahead: 12_600.0,
            });
        let before = line.clone();
        let e = line.reverse_alignment(&id).unwrap_err();
        assert!(e.contains("station equations"), "{e}");
        assert_eq!(line, before);
        assert!(line.reverse_alignment("nowhere").is_err());
    }

    /// Every span of the sections `which` (by id) the same in `a` and `b`
    /// (10⁻⁶): its points, tensions and sag.
    fn same_wires(
        a: Vec<Result<crate::solve::SectionShape, crate::LineError>>,
        b: Vec<Result<crate::solve::SectionShape, crate::LineError>>,
        which: impl Fn(&str) -> bool,
        case: &str,
    ) -> usize {
        assert_eq!(a.len(), b.len());
        let mut compared = 0;
        for (a, b) in a.into_iter().zip(b) {
            let (a, b) = (a.unwrap(), b.unwrap());
            assert_eq!(a.section, b.section);
            if !which(&a.section) {
                continue;
            }
            compared += 1;
            assert_eq!(a.spans.len(), b.spans.len());
            for (k, (x, y)) in a.spans.iter().zip(&b.spans).enumerate() {
                let what = format!("{} span {k}, {case}", a.section);
                assert!(
                    (x.horizontal_tension - y.horizontal_tension).abs()
                        <= 1e-6 * x.horizontal_tension.abs().max(1.0),
                    "{what}: H {} vs {}",
                    x.horizontal_tension,
                    y.horizontal_tension
                );
                assert!(
                    (x.max_tension - y.max_tension).abs() <= 1e-6 * x.max_tension.abs().max(1.0),
                    "{what}"
                );
                assert!((x.sag - y.sag).abs() < 1e-6, "{what}: sag");
                assert_eq!(x.points.len(), y.points.len(), "{what}");
                for (p, q) in x.points.iter().zip(&y.points) {
                    let d = (0..3).map(|i| (p[i] - q[i]).powi(2)).sum::<f64>().sqrt();
                    assert!(d < 1e-6, "{what}: {p:?} vs {q:?}");
                }
            }
        }
        compared
    }

    /// Still air, and a wind across the line from the right and from the
    /// left.
    fn cases() -> (WeatherCase, WeatherCase, WeatherCase) {
        let still = WeatherCase::still("still", Temperature::from_celsius(15.0));
        let mut right = WeatherCase::still("wind", Temperature::from_celsius(5.0));
        right.wind_pressure = Stress::from_pascals(500.0);
        right.wind_from = WindSide::Right;
        let mut left = right.clone();
        left.wind_from = WindSide::Left;
        (still, right, left)
    }

    /// The solved wires are the same after reversing one alignment: every
    /// span's points, tensions and sag, in still air and in a wind across
    /// the line — so every clearance worked out from them is the same. A
    /// section's wind side is that of the alignment its spans are measured
    /// on (decided 2026-12-06): the sections measured on the alignment
    /// reversed (the example's first two, along the main alignment, though
    /// the branch's segment is nearer to the middle of their ends) take a
    /// case from the right before as the case from the left after (the
    /// same side physically) and turn their side; those on the branch keep
    /// theirs and take the same case. The jumper at the junction is taken
    /// off: it joins a section of each alignment and takes the side of the
    /// branch's (its first; roadmap O35, decided 2026-12-06), so with it
    /// the main alignment's section joined takes the jumper's wind from the
    /// other side after (the next test).
    #[test]
    fn the_solved_wires_are_the_same_after_reversing_one_alignment() {
        let (mut line, id) = example();
        line.jumpers.clear();
        let mut rev = line.clone();
        rev.reverse_alignment(&id).unwrap();
        let views = line.alignment_views();
        let k = views.iter().position(|v| v.id == id).unwrap();
        let holding = crate::solve::holding_of(&views);
        let on_it: std::collections::BTreeSet<String> = line
            .sections
            .iter()
            .filter(|s| crate::solve::measured_on(s, &holding) == Some(k))
            .map(|s| s.id.clone())
            .collect();
        assert!(
            !on_it.is_empty() && on_it.len() < line.sections.len(),
            "{on_it:?}"
        );
        // The sides turn for those measured on it, and only for them.
        let (a, b) = (
            crate::solve::sections_against_the_line(&line),
            crate::solve::sections_against_the_line(&rev),
        );
        for (s, side) in &a {
            assert_eq!(b[s] != *side, on_it.contains(s), "{s}");
        }
        let lib = library();
        let (still, right, left) = cases();
        let solve = |l: &Line, c: &WeatherCase| crate::solve::solve_line(l, &lib, c);
        let all = line.sections.len();
        let n = same_wires(solve(&line, &still), solve(&rev, &still), |_| true, "still");
        assert_eq!(n, all);
        // From the right before: from the left after on the alignment
        // reversed, from the right still on the other.
        let n = same_wires(
            solve(&line, &right),
            solve(&rev, &left),
            |s| on_it.contains(s),
            "wind on the alignment reversed",
        );
        assert_eq!(n, on_it.len());
        let n = same_wires(
            solve(&line, &right),
            solve(&rev, &right),
            |s| !on_it.contains(s),
            "wind on the other alignment",
        );
        assert_eq!(n, all - on_it.len());
    }

    /// A jumper's wind side is that of the sections it joins: the
    /// alignment its first section is measured on (roadmap O35, decided
    /// 2026-12-06). The example's jumper at the junction runs from the
    /// branch's section to the main alignment's, the main alignment's
    /// segment nearer to it: reversing the main alignment turned its side
    /// before (the nearest segment's direction), so that the branch's
    /// sections took its wind from the other side (0.1 % in their tension).
    /// Now its side stays, and the branch's sections solve the same, the
    /// jumper kept.
    #[test]
    fn a_jumper_keeps_the_side_of_its_sections_when_another_alignment_is_reversed() {
        let (line, id) = example();
        assert_eq!(line.jumpers.len(), 1);
        let mut rev = line.clone();
        rev.reverse_alignment(&id).unwrap();
        let j = &line.jumpers[0];
        let (a, b) = (
            line.wire_point(j.from.point().unwrap()).unwrap().position,
            line.wire_point(j.to.point().unwrap()).unwrap().position,
        );
        let mid = [0.5 * (a[0] + b[0]), 0.5 * (a[1] + b[1])];
        let dot = |p: [f64; 2], q: [f64; 2]| p[0] * q[0] + p[1] * q[1];
        // The nearest segment is the main alignment's: it turns.
        let (na, nb) = (
            line.direction_at(mid).unwrap(),
            rev.direction_at(mid).unwrap(),
        );
        assert!(dot(na, nb) < -0.99, "{na:?} {nb:?}");
        // The jumper's side, from the branch's section, stays.
        let (ja, jb) = (
            line.jumper_direction(j, mid).unwrap(),
            rev.jumper_direction(&rev.jumpers[0], mid).unwrap(),
        );
        assert!(dot(ja, jb) > 0.999_999, "{ja:?} {jb:?}");
        assert!(
            dot(ja, na).abs() < 0.9,
            "the branch's direction: {ja:?} {na:?}"
        );
        // The branch's sections solve the same in the same wind, the
        // jumper's wind on them included.
        let views = line.alignment_views();
        let k = views.iter().position(|v| v.id == id).unwrap();
        let holding = crate::solve::holding_of(&views);
        let on_it: std::collections::BTreeSet<String> = line
            .sections
            .iter()
            .filter(|s| crate::solve::measured_on(s, &holding) == Some(k))
            .map(|s| s.id.clone())
            .collect();
        let lib = library();
        let (_, right, _) = cases();
        let n = same_wires(
            crate::solve::solve_line(&line, &lib, &right),
            crate::solve::solve_line(&rev, &lib, &right),
            |s| !on_it.contains(s),
            "wind on the branch, the jumper kept",
        );
        assert_eq!(n, line.sections.len() - on_it.len());
        assert!(n > 0);
    }

    /// Every alignment reversed: every section the same with the wind
    /// mirrored.
    #[test]
    fn the_solved_wires_are_the_same_after_reversing_every_alignment() {
        let (line, _) = example();
        let mut rev = line.clone();
        for a in line.alignments.iter().map(|a| a.id.clone()) {
            rev.reverse_alignment(&a).unwrap();
        }
        let (a, b) = (
            crate::solve::sections_against_the_line(&line),
            crate::solve::sections_against_the_line(&rev),
        );
        assert!(a.iter().all(|(s, side)| b[s] != *side), "{a:?} {b:?}");
        let lib = library();
        let (still, right, left) = cases();
        let all = line.sections.len();
        for (a_case, b_case) in [(&still, &still), (&right, &left)] {
            let n = same_wires(
                crate::solve::solve_line(&line, &lib, a_case),
                crate::solve::solve_line(&rev, &lib, b_case),
                |_| true,
                &a_case.name,
            );
            assert_eq!(n, all);
        }
    }
}
