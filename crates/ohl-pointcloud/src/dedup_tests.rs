// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Tests of [`crate::dedup`]: duplicates planted (inside chunks, across a
//! chunk's edge and corner) found and counted per kind and class, the
//! first imported kept, a cloud without any, every pair of a dense cloud
//! against a comparison of all pairs.

use std::collections::BTreeMap;

use ohl_core::budget::Budget;
use ohl_lidar::LidarPoint;

use crate::Store;
use crate::dedup::{Kind, NEAR, Report};
use crate::edit::{PointChange, StoredPoint, Watch};
use crate::tests::{scratch, synthetic};

const X0: f64 = 2_600_000.0;
const Y0: f64 = 1_200_000.0;

fn store_of(name: &str, chunk: f64, points: Vec<LidarPoint>) -> Store {
    let dir = scratch(name);
    let db = dir.join("p.ohl");
    std::fs::remove_file(&db).ok();
    let mut store = Store::open(&db).unwrap();
    store
        .import_points("c", "", None, chunk, 0.001, points, &Budget::new())
        .unwrap();
    store
}

/// A point `d` mm (x, y, z) from `p`, of class `class` (`p`'s when none).
fn moved(p: &LidarPoint, d: [f64; 3], class: Option<u8>) -> LidarPoint {
    LidarPoint {
        x: p.x + d[0] / 1000.0,
        y: p.y + d[1] / 1000.0,
        z: p.z + d[2] / 1000.0,
        class: class.unwrap_or(p.class),
        ..*p
    }
}

fn map(v: &[(u8, u64)]) -> BTreeMap<u8, u64> {
    v.iter().copied().collect()
}

/// Duplicates planted in the synthetic cloud (0.5 m grid, chunks of
/// 32 m: no two of its points within 5 mm) are found exactly: exact
/// copies (a pair and a triple), a point copied with another class, near
/// points at 5 mm (in) and 6 mm (out), near pairs across a chunk's edge
/// and across its corner; the first imported kept; the result the same
/// every time; the copies withheld, then none found.
#[test]
fn planted_duplicates_found_across_chunk_borders() {
    let base = synthetic(X0, 100, 40);
    let ground = |x: f64, y: f64| find_in(&base, [X0 + x, Y0 + y], 2);
    let mut extra = Vec::new();
    // Exact: a pair (class 2) and a triple (class 5) — copies of another
    // intensity (the stored one is first imported: kept).
    let g = ground(10.0, 10.5);
    extra.push(LidarPoint {
        intensity: 4321,
        ..g
    });
    let v = *base
        .iter()
        .find(|p| p.class == 5 && p.x > X0 + 50.0)
        .unwrap();
    for _ in 0..2 {
        extra.push(LidarPoint {
            intensity: 4321,
            ..v
        });
    }
    // Same place, another class: a ground point copied as class 6.
    extra.push(moved(&ground(20.0, 5.5), [0.0; 3], Some(6)));
    // Near: 3, 0, 4 mm away (5 mm: in), 6 mm away (out).
    extra.push(moved(&ground(40.0, 7.0), [3.0, 0.0, 4.0], None));
    extra.push(moved(&ground(41.0, 7.0), [0.0, 6.0, 0.0], None));
    // Across the edge x = 32 m: 3 mm before it, the grid point at it.
    extra.push(moved(&ground(32.0, 12.0), [-3.0, 0.0, 0.0], None));
    // Across the corner (32 m, 32 m): 2 mm before it in x and y.
    extra.push(moved(&ground(32.0, 32.0), [-2.0, -2.0, 0.0], None));
    let mut all = base.clone();
    let n_extra = extra.len() as u64;
    // The copies imported after the cloud: the stored points come first.
    let mut store = store_of("dedup-planted", 32.0, base.clone());
    store
        .import_points("c", "", None, 32.0, 0.001, extra.clone(), &Budget::new())
        .unwrap();
    all.extend(extra);
    let (r, picked) = store.duplicates("c", NEAR, true, None).unwrap();
    assert_eq!(r.points, all.len() as u64);
    assert_eq!(r.points, base.len() as u64 + n_extra);
    assert_eq!(r.exact, map(&[(2, 1), (5, 2)]), "{r:?}");
    assert_eq!(r.exact_places, 2);
    assert_eq!(r.other_class, map(&[(2, 1), (6, 1)]));
    // Near: the 5 mm pair (2 points), the edge pair (2), the corner pair
    // (2), all class 2; the 6 mm one not.
    assert_eq!(r.near, map(&[(2, 6)]), "{r:?}");
    assert!(r.border > 0);
    assert!(r.chunks >= 8, "{} chunks", r.chunks);
    // Examples of each kind; the exact ones keep the first imported.
    for kind in [Kind::Exact, Kind::OtherClass, Kind::Near] {
        assert!(r.examples.iter().any(|e| e.kind == kind), "{kind:?}");
    }
    for e in r.examples.iter().filter(|e| e.kind == Kind::Exact) {
        assert_ne!(e.a.intensity, 4321, "the stored point is kept");
        assert_eq!(e.b.intensity, 4321);
        assert_eq!(e.a.xyz, e.b.xyz);
    }
    let cloud = store.cloud(Some("c")).unwrap();
    for e in r.examples.iter().filter(|e| e.kind == Kind::Near) {
        assert!(e.distance(&cloud) <= 0.005 + 1e-12);
        assert!(e.distance(&cloud) > 0.0);
        assert_eq!(e.a.class, e.b.class);
    }
    // The copies: 3, all of the later intensity, named as stored.
    let copies: Vec<(u64, StoredPoint)> = picked.iter().flat_map(|p| p.points.clone()).collect();
    assert_eq!(copies.len(), 3);
    assert!(copies.iter().all(|(_, p)| p.intensity == 4321));
    // The same every time.
    assert_eq!(
        store.duplicates("c", NEAR, true, None).unwrap(),
        (r.clone(), picked.clone())
    );
    // Withheld (highest index first), then none exact; the rest stays.
    let changes: Vec<PointChange> = picked
        .iter()
        .flat_map(|p| {
            p.points.iter().rev().map(|(i, sp)| PointChange {
                from: *sp,
                from_index: Some(*i),
                to: StoredPoint {
                    withheld: true,
                    ..*sp
                },
                to_index: None,
            })
        })
        .collect();
    store.change_points("c", &changes).unwrap();
    let (after, none) = store.duplicates("c", NEAR, true, None).unwrap();
    assert!(after.exact.is_empty() && none.is_empty());
    assert_eq!(after.other_class, r.other_class);
    assert_eq!(after.near, r.near);
    assert_eq!(after.points, r.points - 3);
    // Stopped: refused.
    let w = Watch::default();
    w.stop.cancel();
    let e = store.duplicates("c", NEAR, false, Some(&w)).unwrap_err();
    assert!(Watch::stopped(&e.0));
}

fn find_in(points: &[LidarPoint], at: [f64; 2], class: u8) -> LidarPoint {
    *points
        .iter()
        .find(|p| (p.x - at[0]).abs() < 1e-6 && (p.y - at[1]).abs() < 1e-6 && p.class == class)
        .unwrap_or_else(|| panic!("no point of class {class} at {at:?}"))
}

/// A cloud without duplicates: nothing found, nothing to withhold.
#[test]
fn a_cloud_without_duplicates() {
    let store = store_of("dedup-none", 32.0, synthetic(X0, 60, 30));
    let (r, picked) = store.duplicates("c", NEAR, true, None).unwrap();
    assert_eq!(
        r.total(Kind::Exact) + r.total(Kind::OtherClass) + r.total(Kind::Near),
        0
    );
    assert!(r.examples.is_empty() && picked.is_empty());
    assert_eq!(r.points, 4 * 60 * 30);
    assert_eq!(r.exact_places, 0);
}

/// A dense cloud (points a few mm apart, two classes, small chunks: many
/// pairs across edges) against a comparison of every pair.
#[test]
fn every_pair_of_a_dense_cloud_against_all_pairs() {
    // A small pseudo-random cloud in a 0.6 m box, coordinates on a 1 mm
    // grid, about every 9th point repeated, some at the same place with
    // the other class.
    let mut state = 0x2545_F491_4F6C_DD1Du64;
    let mut rnd = |m: u64| {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        state % m
    };
    let mut pts: Vec<LidarPoint> = Vec::new();
    for k in 0..1800 {
        let mm = |v: u64| v as f64 / 1000.0;
        let p = LidarPoint {
            x: X0 + mm(rnd(600)),
            y: Y0 + mm(rnd(600)),
            z: 400.0 + mm(rnd(10)),
            class: if rnd(3) == 0 { 5 } else { 2 },
            intensity: k as u16,
            return_number: 1,
            number_of_returns: 1,
        };
        pts.push(p);
        match rnd(9) {
            0 => pts.push(p),
            1 => pts.push(LidarPoint {
                class: if p.class == 2 { 5 } else { 2 },
                ..p
            }),
            _ => {}
        }
    }
    // Chunks of 0.1 m: 36 chunks, a fifth of the points near an edge.
    let store = store_of("dedup-dense", 0.1, pts.clone());
    let (r, picked) = store.duplicates("c", NEAR, true, None).unwrap();
    // Every pair compared.
    let q: Vec<([i64; 3], u8)> = pts
        .iter()
        .map(|p| {
            (
                [p.x, p.y, p.z].map(|v| (v * 1000.0).round() as i64),
                p.class,
            )
        })
        .collect();
    let mut near = vec![false; q.len()];
    let mut exact: BTreeMap<u8, u64> = BTreeMap::new();
    let mut other: BTreeMap<u8, u64> = BTreeMap::new();
    let mut places: BTreeMap<([i64; 3], u8), u64> = BTreeMap::new();
    for (i, a) in q.iter().enumerate() {
        *places.entry(*a).or_default() += 1;
        let mut shared = false;
        for (j, b) in q.iter().enumerate() {
            if i == j {
                continue;
            }
            let d2: i64 = (0..3).map(|k| (a.0[k] - b.0[k]).pow(2)).sum();
            if a.0 == b.0 && a.1 != b.1 {
                shared = true;
            }
            if a.1 == b.1 && d2 > 0 && d2 <= 25 {
                near[i] = true;
            }
        }
        if shared {
            *other.entry(a.1).or_default() += 1;
        }
    }
    for ((_, c), n) in &places {
        if *n > 1 {
            *exact.entry(*c).or_default() += n - 1;
        }
    }
    let mut near_count: BTreeMap<u8, u64> = BTreeMap::new();
    for (k, n) in near.iter().enumerate() {
        if *n {
            *near_count.entry(q[k].1).or_default() += 1;
        }
    }
    assert_eq!(r.exact, exact);
    assert_eq!(r.other_class, other);
    assert_eq!(r.near, near_count);
    assert!(r.total(Kind::Near) > 100, "{r:?}");
    assert!(r.border > r.points / 8, "many points near an edge");
    let copies: u64 = picked.iter().map(|p| p.points.len() as u64).sum();
    assert_eq!(copies, r.total(Kind::Exact));
    check_report(&r);
}

/// Examples at most [`crate::dedup::EXAMPLES`] per kind and class.
fn check_report(r: &Report) {
    let mut n: BTreeMap<(Kind, u8), usize> = BTreeMap::new();
    for e in &r.examples {
        *n.entry((e.kind, e.a.class)).or_default() += 1;
    }
    assert!(n.values().all(|&k| k <= crate::dedup::EXAMPLES));
}
