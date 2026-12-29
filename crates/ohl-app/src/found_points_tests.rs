// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The points found held small ([`crate::found_points`]) against the lists
//! held before 2026-12-27, written out here as they were made then: the
//! same report, findings, work sites, saved run and CSV, bit for bit.

use std::collections::HashMap;
use std::sync::Arc;

use ohl_clearance::found::{FoundBySpan, Steps};
use ohl_clearance::positions::Positions;
use ohl_clearance::vegetation::{Found, VegetationCheck, VegetationParams, WireVegetation};
use ohl_clearance::work_sites::{self, Finding, Findings};
use ohl_core::budget::Budget;
use ohl_session::packing::{Writer, pack};
use ohl_terrain::{SurveyPoint, Terrain};

use super::{FoundPoint, FoundPoints, Paired};
use crate::vegetation::{Report, Settings, saved};

/// The lists as made before: the grow-in points, the danger trees, the
/// spans they are of, the labels.
type Before = (
    Vec<FoundPoint>,
    Vec<FoundPoint>,
    Vec<(String, usize)>,
    Vec<String>,
);

fn made_before(positions: &Positions, results: &[WireVegetation], all: &[Vec<Found>]) -> Before {
    let mut labels: Vec<String> = Vec::new();
    let mut index: HashMap<usize, u32> = HashMap::new();
    let mut label = |k: Option<usize>| -> u32 {
        let Some(k) = k else {
            return u32::MAX;
        };
        *index.entry(k).or_insert_with(|| {
            labels.push(positions.describe(k));
            (labels.len() - 1) as u32
        })
    };
    let mut places = Vec::new();
    let (mut grow, mut fall) = (Vec::new(), Vec::new());
    for ((s, r), all) in positions.spans.iter().zip(results).zip(all) {
        let place = places.len() as u32;
        if !all.is_empty() {
            places.push((s.wire.section.clone(), s.wire.span));
        }
        for f in all {
            if f.grows {
                grow.push(FoundPoint {
                    point: f.point,
                    base: None,
                    label: label(f.position),
                    place,
                    class: f.class,
                    margin: f.grow_margin.unwrap_or(f64::NAN),
                });
            }
            if f.falls {
                fall.push(FoundPoint {
                    point: f.point,
                    base: f.base,
                    label: label(f.fall_position),
                    place,
                    class: f.class,
                    margin: f.fall_margin.unwrap_or(f64::NAN),
                });
            }
        }
        // The rows of the spans name theirs after.
        label(r.nearest.and_then(|v| v.position));
        label(r.worst_fall.and_then(|v| v.fall_position));
        for v in &r.worst {
            label(match v.fall_margin.is_some_and(|m| m < 0.0) {
                true => v.fall_position,
                false => v.position,
            });
        }
    }
    (grow, fall, places, labels)
}

fn findings_before(grow: &[FoundPoint], fall: &[FoundPoint]) -> Vec<Finding> {
    let key = |p: &FoundPoint| (p.point.map(f64::to_bits), p.class, p.place);
    let mut out: Vec<Finding> = Vec::with_capacity(grow.len() + fall.len());
    let mut open: HashMap<_, Vec<usize>> = HashMap::new();
    for p in grow {
        open.entry(key(p)).or_default().push(out.len());
        out.push(Finding {
            point: p.point,
            class: p.class,
            span: p.place,
            grow: Some(p.margin),
            fall: None,
        });
    }
    for p in fall {
        match open.get_mut(&key(p)).and_then(Vec::pop) {
            Some(k) => out[k].fall = Some(p.margin),
            None => out.push(Finding {
                point: p.point,
                class: p.class,
                span: p.place,
                grow: None,
                fall: Some(p.margin),
            }),
        }
    }
    out
}

fn packed_before(list: &[FoundPoint], with_base: bool) -> [String; 2] {
    let mm = |v: f64| (v * 1000.0).round() as i64;
    let mut w = Writer::default();
    w.u(list.len() as u64);
    for k in 0..3 {
        w.deltas(list.iter().map(|p| mm(p.point[k])));
    }
    if with_base {
        w.deltas(list.iter().map(|p| mm(p.base.unwrap_or(p.point)[2])));
    }
    for p in list {
        w.u(u64::from(p.label));
    }
    let points = pack(&w.0).unwrap();
    let mut w = Writer::default();
    w.u(list.len() as u64);
    w.deltas(list.iter().map(|p| (p.margin * 1000.0).floor() as i64));
    for p in list {
        w.u(u64::from(p.place));
        w.u(u64::from(p.class));
    }
    [points, pack(&w.0).unwrap()]
}

/// A thousand numbers that are always the same, below `n`.
fn numbers(mut seed: u64) -> impl FnMut(u64) -> u64 {
    move |n| {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        seed % n
    }
}

/// Two routes side by side and one across them, with many points in the
/// same place, some of them twice and of two classes, found by both: the
/// report of a run, its findings, its work sites and what is saved of it
/// are those made of the lists held before.
#[test]
fn the_report_is_the_one_made_of_the_lists_held_before() {
    let wire = |section: &str, points: Vec<[f64; 3]>| ohl_clearance::Wire {
        section: section.into(),
        span: 0,
        circuit: "c".into(),
        phase: "L1".into(),
        potential: None,
        bundle: vec![],
        points,
        ends: vec![],
        surface_radius: 0.0,
        polyline_error: 0.0,
        other_shape: false,
        under: None,
    };
    let o = [2_600_000.0, 1_200_000.0, 0.0];
    let along = |y: f64| {
        (0..=50)
            .map(|k| [o[0] + 6.0 * f64::from(k), o[1] + y, 20.0])
            .collect::<Vec<_>>()
    };
    let wires = vec![
        wire("A", along(0.0)),
        wire("far", along(5000.0)),
        wire("B", along(9.0)),
        wire(
            "across",
            (0..=20)
                .map(|k| [o[0] + 150.0, o[1] + 6.0 * f64::from(k) - 60.0, 26.0])
                .collect(),
        ),
    ];
    let corner = |x: f64, y: f64| SurveyPoint {
        x: o[0] + x,
        y: o[1] + y,
        z: 2.0,
        code: String::new(),
        line: String::new(),
    };
    let ground = Terrain::from_points(
        &[
            corner(-100.0, -100.0),
            corner(400.0, -100.0),
            corner(400.0, 100.0),
            corner(-100.0, 100.0),
        ],
        None,
    )
    .unwrap();
    let mut rnd = numbers(0x9e37_79b9_7f4a_7c15);
    // Whole millimetres from the model's origin, half metres apart.
    let points: Vec<([i32; 3], u8)> = (0..80_000)
        .map(|_| {
            let p = [
                500 * rnd(600) as i32,
                500 * rnd(61) as i32 - 10_000,
                5000 + 500 * rnd(41) as i32,
            ];
            (p, 3 + rnd(3) as u8)
        })
        .collect();
    let steps = Steps {
        per: 1000.0,
        origin: o,
    };
    let at = |(p, c): &([i32; 3], u8)| {
        let v = |k: usize| f64::from(p[k]) / 1000.0 + o[k];
        (v(0), v(1), v(2), *c)
    };
    let params = VegetationParams {
        clearance: 5.0,
        fall_in: true,
        keep_all: true,
        max_base_ground_distance: None,
        ..VegetationParams::default()
    };
    let positions = Arc::new(Positions::of_wires("still", wires));
    let mut check =
        VegetationCheck::with_positions(Arc::clone(&positions), &[3, 4, 5], params.clone())
            .on_steps(steps);
    check
        .visit_parallel(Some(&ground), &points, at, &Budget::new())
        .unwrap();
    let required = check.required().to_vec();
    let (results, found): (_, FoundBySpan) = check.finish_found();
    let all: Vec<Vec<Found>> = (0..results.len())
        .map(|k| found.of_span(k).collect())
        .collect();
    let (grow, fall, places, labels) = made_before(&positions, &results, &all);
    assert!(grow.len() > 10_000 && fall.len() > 10_000);
    let twice = |a: &[FoundPoint]| a.windows(2).filter(|w| w[0] == w[1]).count();
    assert!(twice(&grow) > 20 && twice(&fall) > 20);

    let report = Report::of_run(
        &positions,
        (&results, &found),
        (&required, None),
        &params,
        Settings::default(),
        vec!["still".into()],
        None,
    );
    let bits = |p: &FoundPoint| {
        (
            p.point.map(f64::to_bits),
            p.base.map(|b| b.map(f64::to_bits)),
            (p.label, p.place, p.class, p.margin.to_bits()),
        )
    };
    let same = |new: &FoundPoints, old: &[FoundPoint]| {
        assert_eq!(new.len(), old.len());
        assert!(new.iter().map(|p| bits(&p)).eq(old.iter().map(bits)));
        assert!(new.points().eq(old.iter().map(|p| p.point)));
        assert_eq!(
            new.each_point(|p| p),
            old.iter().map(|p| p.point).collect::<Vec<_>>()
        );
        assert_eq!(format!("{new:?}"), format!("{old:?}"));
    };
    same(&report.grow, &grow);
    same(&report.fall, &fall);
    assert!((report.fall.trees()).eq(fall.iter().map(|p| (p.point, p.base.unwrap_or(p.point)))));
    assert_eq!((report.places.clone(), &report.labels), (places, &labels));

    // The findings, in the same order, and their sites.
    let before = findings_before(&grow, &fall);
    let paired = report.findings();
    assert_eq!(paired.listed(), before);
    assert!((before.iter()).any(|f| f.grow.is_some() && f.fall.is_some()));
    assert!((before.iter()).any(|f| f.grow.is_none()));
    let model = crate::tests::synthetic();
    let line = &model.line;
    for distance in [0.0, 1.0, 10.0] {
        let sites = work_sites::work_sites(&paired, distance);
        assert_eq!(sites, work_sites::work_sites(&before, distance));
        let names = report.span_names(line);
        assert_eq!(
            work_sites::site_points_csv(&sites, &paired, &names),
            work_sites::site_points_csv(&sites, &before, &names)
        );
        // Those the check gives itself (as `ohl lidar vegetation` groups
        // them): the same but for their numbers.
        let own = work_sites::work_sites(&found, distance);
        assert_eq!(found.count(), before.len());
        let told = |w: &work_sites::WorkSites| -> Vec<_> {
            (w.sites.iter())
                .map(|s| (s.points, s.grow_in, s.fall_in, s.centre, s.outline.clone()))
                .collect()
        };
        assert_eq!(told(&own), told(&sites));
    }

    // What is saved, to the letter, and read back.
    let v = saved::results(&report).unwrap();
    for (k, list, with_base) in [("grow_in", &grow, false), ("fall_in", &fall, true)] {
        let [points, places] = packed_before(list, with_base);
        assert_eq!(v[k], points);
        assert_eq!(v[format!("{k}_places")], places);
    }
}

/// Points of a saved run may come in any order of their spans, a point
/// several times: paired as before.
#[test]
fn points_in_any_order_are_paired_as_before() {
    let mut rnd = numbers(77);
    for n in [0, 1, 300, 9000] {
        let mut list = |tree: bool| -> Vec<FoundPoint> {
            (0..n)
                .map(|_| {
                    let point = [rnd(9) as f64, rnd(5) as f64, rnd(7) as f64];
                    FoundPoint {
                        point,
                        base: tree.then_some([point[0], point[1], -4.0]),
                        label: rnd(4) as u32,
                        place: rnd(6) as u32 * u32::from(tree) + rnd(4) as u32,
                        class: 3 + rnd(2) as u8,
                        margin: -(rnd(1000) as f64),
                    }
                })
                .collect()
        };
        let (grow, fall) = (list(false), list(true));
        let of = |l: &[FoundPoint]| Arc::new(l.iter().copied().collect::<FoundPoints>());
        let paired = Paired::of(of(&grow), of(&fall));
        assert_eq!(paired.listed(), findings_before(&grow, &fall));
    }
}
