// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Tests of [`crate::select`]: every point decided exactly, the edges, an
//! empty and an inverted selection, the refusals.

use std::path::PathBuf;

use ohl_core::budget::Budget;
use ohl_lidar::LidarPoint;

use crate::Store;
use crate::select::{Area, Band, Filter, Of, Op, Returns, Selection, Step, Surface};
use crate::tests::{scratch, synthetic};

const X0: f64 = 2_600_000.0;
const Y0: f64 = 1_200_000.0;

/// The selection tests' cloud: [`synthetic`] over 100 × 40 m (0.5 m
/// grid; ground, vegetation 6 m above, every 997th point of class 14 at
/// 20 m), chunks of 32 m (several blocks per class), as a store.
fn selection_cloud(name: &str) -> (PathBuf, Store, Vec<LidarPoint>) {
    let dir = scratch(name);
    let db = dir.join("p.ohl");
    std::fs::remove_file(&db).ok();
    let points = synthetic(X0, 100, 40);
    let mut store = Store::open(&db).unwrap();
    store
        .import_points("c", "", None, 32.0, 0.001, points.clone(), &Budget::new())
        .unwrap();
    (db, store, points)
}

/// Whether a point (mm) lies in the closed polygon (within 0.5 mm of an
/// edge: in) — the rule written again, apart from [`crate::select`].
fn in_polygon_mm(p: [i64; 2], c: &[[f64; 2]]) -> bool {
    let (x, y) = (p[0] as f64 / 1000.0, p[1] as f64 / 1000.0);
    let n = c.len();
    let mut odd = false;
    for i in 0..n {
        let (a, b) = (c[i], c[(i + 1) % n]);
        let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
        let t = (((x - a[0]) * dx + (y - a[1]) * dy) / (dx * dx + dy * dy)).clamp(0.0, 1.0);
        if (a[0] + t * dx - x).hypot(a[1] + t * dy - y) <= 0.0005 {
            return true;
        }
        if (a[1] > y) != (b[1] > y) && x < a[0] + (y - a[1]) / (b[1] - a[1]) * (b[0] - a[0]) {
            odd = !odd;
        }
    }
    odd
}

fn step(op: Op, filter: Filter) -> Step {
    Step { op, filter }
}

/// Every point of the cloud is decided as point by point (blocks skipped
/// or taken whole change nothing), counting and collecting agree, and the
/// indices name the stored points.
#[test]
fn a_selection_reaches_every_point_exactly() {
    let (_db, store, points) = selection_cloud("select");
    // A concave area over several chunks (an L), corners off the grid.
    let l = vec![
        [X0 + 3.3, Y0 + 2.1],
        [X0 + 77.7, Y0 + 2.1],
        [X0 + 77.7, Y0 + 15.2],
        [X0 + 20.15, Y0 + 15.2],
        [X0 + 20.15, Y0 + 37.9],
        [X0 + 3.3, Y0 + 37.9],
    ];
    // The ground's plane, ending at x0 + 90 m.
    let ground = |x: f64, y: f64| -> Option<f64> {
        (x < X0 + 90.0).then_some(400.0 + 0.04 * (x - X0) + 0.02 * (y - Y0))
    };
    let surfaces: [(&str, &dyn Surface); 1] = [("ground", &ground)];
    let area = |inside| Filter {
        area: Some(Area {
            corners: l.clone(),
            inside,
        }),
        ..Filter::default()
    };
    let band = Filter {
        band: Some(Band {
            surface: "ground".into(),
            from: 5.0,
            to: 7.0,
        }),
        ..Filter::default()
    };
    let selections = [
        Selection {
            steps: vec![step(Op::Add, area(true))],
            invert: false,
        },
        Selection {
            steps: vec![step(Op::Add, area(false))],
            invert: false,
        },
        // 5–7 m above the ground inside the L, not of intensity 0–999,
        // and the first returns of class 14 added.
        Selection {
            steps: vec![
                step(Op::Add, area(true)),
                step(Op::Intersect, band.clone()),
                step(
                    Op::Subtract,
                    Filter {
                        intensity: Some((0, 999)),
                        ..Filter::default()
                    },
                ),
                step(
                    Op::Add,
                    Filter {
                        classes: Some(vec![14]),
                        returns: Some(Returns::Numbers(1, 1)),
                        ..Filter::default()
                    },
                ),
            ],
            invert: false,
        },
        Selection {
            steps: vec![
                step(
                    Op::Add,
                    Filter {
                        classes: Some(vec![5]),
                        returns: Some(Returns::Last),
                        ..Filter::default()
                    },
                ),
                step(Op::Add, band.clone()),
            ],
            invert: true,
        },
    ];
    let m = |v: f64| (v * 1000.0).round() as i64;
    for (k, sel) in selections.iter().enumerate() {
        let expect = |p: &LidarPoint| -> bool {
            let xy = [m(p.x), m(p.y)];
            let (x, y, z) = (
                xy[0] as f64 / 1000.0,
                xy[1] as f64 / 1000.0,
                m(p.z) as f64 / 1000.0,
            );
            let mut s = false;
            for st in &sel.steps {
                let f = &st.filter;
                let mut v = true;
                if let Some(a) = &f.area {
                    v &= in_polygon_mm(xy, &a.corners) == a.inside;
                }
                if let Some(b) = &f.band {
                    v &= ground(x, y).is_some_and(|h| (b.from..=b.to).contains(&(z - h)));
                }
                if let Some(c) = &f.classes {
                    v &= c.contains(&p.class);
                }
                if let Some((lo, hi)) = f.intensity {
                    v &= (lo..=hi).contains(&p.intensity);
                }
                match f.returns {
                    Some(Returns::Numbers(lo, hi)) => v &= (lo..=hi).contains(&p.return_number),
                    Some(Returns::Last) => v &= p.return_number == p.number_of_returns,
                    None => {}
                }
                s = match st.op {
                    Op::Add => s || v,
                    Op::Subtract => s && !v,
                    Op::Intersect => s && v,
                };
            }
            s != sel.invert
        };
        let mut want: std::collections::BTreeMap<u8, u64> = Default::default();
        for p in points.iter().filter(|p| expect(p)) {
            *want.entry(p.class).or_default() += 1;
        }
        assert!(!want.is_empty(), "selection {k} holds points");
        let (counted, none) = store
            .select("c", sel, &surfaces, Of::Points, false, None)
            .unwrap();
        assert!(none.is_empty());
        assert_eq!(counted.per_class, want, "selection {k}: {}", sel.describe());
        assert_eq!(counted.points, points.len() as u64);
        let (collected, picked) = store
            .select("c", sel, &surfaces, Of::Points, true, None)
            .unwrap();
        assert_eq!(collected.per_class, want, "selection {k} collected");
        // Each point picked is the stored point at its index.
        let keys: Vec<(i64, i64, u8)> = picked.iter().map(|p| p.block).collect();
        let blocks = store.block_points("c", &keys).unwrap();
        let mut n = 0;
        for (p, b) in picked.iter().zip(&blocks) {
            for (i, sp) in &p.points {
                assert_eq!(b[*i as usize], *sp);
                n += 1;
            }
            assert!(
                p.points.windows(2).all(|w| w[0].0 < w[1].0),
                "by index going up"
            );
        }
        assert_eq!(n, want.values().sum::<u64>());
    }
    // The area skips the blocks it cannot hold and reads those its edges
    // cross.
    let (c, _) = store
        .select("c", &selections[0], &surfaces, Of::Points, false, None)
        .unwrap();
    assert!(c.blocks_skipped > 0, "{c:?}");
    assert!(c.blocks_read > 0, "{c:?}");
    // A rectangle around a whole chunk takes its blocks whole.
    let whole = Selection {
        steps: vec![step(
            Op::Add,
            Filter {
                area: Some(Area {
                    corners: vec![
                        [X0 - 40.0, Y0 - 40.0],
                        [X0 + 40.0, Y0 - 40.0],
                        [X0 + 40.0, Y0 + 80.0],
                        [X0 - 40.0, Y0 + 80.0],
                    ],
                    inside: true,
                }),
                ..Filter::default()
            },
        )],
        invert: false,
    };
    let (c, _) = store
        .select("c", &whole, &surfaces, Of::Points, false, None)
        .unwrap();
    assert!(c.blocks_whole > 0, "{c:?}");
    let want = points.iter().filter(|p| m(p.x) <= m(X0 + 40.0)).count() as u64;
    assert_eq!(c.total(), want);
    // Points beyond the surface's end are never in a band, and counted.
    let (c, _) = store
        .select(
            "c",
            &Selection {
                steps: vec![step(Op::Add, band.clone())],
                invert: false,
            },
            &surfaces,
            Of::Points,
            false,
            None,
        )
        .unwrap();
    let beyond = points.iter().filter(|p| m(p.x) >= m(X0 + 90.0)).count() as u64;
    assert_eq!(c.no_surface, beyond);
}

/// A point on an area's edge is inside it (never outside); an empty
/// selection holds nothing, its inverse everything, the inverse of
/// everything nothing; refusals are said; a Stop refuses.
#[test]
fn selection_edges_empty_and_inverted() {
    let (_db, store, points) = selection_cloud("select-edges");
    let total = points.len() as u64;
    let none: [(&str, &dyn Surface); 0] = [];
    let count = |sel: &Selection| -> u64 {
        store
            .select("c", sel, &none, Of::Points, false, None)
            .unwrap()
            .0
            .total()
    };
    let one = |filter: Filter, invert: bool| Selection {
        steps: vec![step(Op::Add, filter)],
        invert,
    };
    // A rectangle whose edges run through grid points (0.5 m): 10 by 4 m
    // from (x0 + 10, y0 + 10) holds 21 × 9 grid places.
    let rect = |inside| Filter {
        area: Some(Area {
            corners: vec![
                [X0 + 10.0, Y0 + 10.0],
                [X0 + 20.0, Y0 + 10.0],
                [X0 + 20.0, Y0 + 14.0],
                [X0 + 10.0, Y0 + 14.0],
            ],
            inside,
        }),
        ..Filter::default()
    };
    let inside = count(&one(rect(true), false));
    let outside = count(&one(rect(false), false));
    assert_eq!(inside, 21 * 9, "edge points are inside");
    assert_eq!(inside + outside, total, "never both, never neither");
    assert_eq!(count(&one(rect(true), true)), outside);
    // Empty: no step; its inverse: every point; every point inverted:
    // none.
    assert_eq!(count(&Selection::default()), 0);
    assert_eq!(
        count(&Selection {
            steps: vec![],
            invert: true
        }),
        total
    );
    assert_eq!(count(&one(Filter::default(), false)), total);
    assert_eq!(count(&one(Filter::default(), true)), 0);
    // The same area added then subtracted: nothing.
    assert_eq!(
        count(&Selection {
            steps: vec![step(Op::Add, rect(true)), step(Op::Subtract, rect(true))],
            invert: false
        }),
        0
    );
    // Refused, said.
    let refused = |f: Filter| {
        store
            .select("c", &one(f, false), &none, Of::Points, false, None)
            .unwrap_err()
            .0
    };
    let area = |corners: Vec<[f64; 2]>| Filter {
        area: Some(Area {
            corners,
            inside: true,
        }),
        ..Filter::default()
    };
    // An area of millimetres far from the origin (the footprint of a
    // file of one point, 2026-12-18: refused as enclosing nothing, its
    // area lost to rounding): taken, its point selected.
    let (cx, cy) = (X0 + 10.0, Y0 + 10.0);
    let tiny = vec![
        [cx - 0.001, cy - 0.001],
        [cx + 0.001, cy - 0.001],
        [cx + 0.001, cy + 0.001],
        [cx - 0.001, cy + 0.001],
    ];
    let want = points
        .iter()
        .filter(|p| (p.x - cx).abs() < 0.001 && (p.y - cy).abs() < 0.001)
        .count() as u64;
    assert!(want > 0);
    assert_eq!(count(&one(area(tiny), false)), want);
    assert!(refused(area(vec![[X0, Y0], [X0 + 1.0, Y0]])).contains("three corners"));
    assert!(
        refused(area(vec![[X0, Y0], [X0 + 1.0, Y0], [X0 + 2.0, Y0]])).contains("encloses nothing")
    );
    assert!(
        refused(Filter {
            classes: Some(vec![]),
            ..Filter::default()
        })
        .contains("no class")
    );
    assert!(
        refused(Filter {
            returns: Some(Returns::Numbers(0, 2)),
            ..Filter::default()
        })
        .contains("1 to 15")
    );
    assert!(
        refused(Filter {
            band: Some(Band {
                surface: "missing".into(),
                from: 0.0,
                to: 1.0
            }),
            ..Filter::default()
        })
        .contains("no surface")
    );
    // Withheld points are selected apart: none before any is withheld.
    let (w, _) = store
        .select(
            "c",
            &one(Filter::default(), false),
            &none,
            Of::Withheld,
            false,
            None,
        )
        .unwrap();
    assert_eq!(w.total(), 0);
    // A Stop refuses.
    let watch = crate::edit::Watch::default();
    watch.stop.cancel();
    let e = store
        .select(
            "c",
            &one(rect(true), false),
            &none,
            Of::Points,
            false,
            Some(&watch),
        )
        .unwrap_err();
    assert!(crate::edit::Watch::stopped(&e.0), "{e}");
}
