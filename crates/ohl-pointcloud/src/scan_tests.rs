// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

use super::tests::scratch;
use super::*;

type P2 = [f64; 2];

/// The line of the clouds here: 2.4 km with a bend, across several squares
/// gone through at a time, far from the origin.
const LINE: [P2; 3] = [
    [2_600_100.0, 1_200_000.0],
    [2_601_500.0, 1_200_300.0],
    [2_602_300.0, 1_199_700.0],
];

/// An invented scan along [`LINE`]: about 1.5 points per m² within 45 m of
/// it (28 m along the second span), without a pond of 14 m on the line at
/// x = 600 m and a roof of 6 m; sparse trees; a single noise point in the
/// pond.
fn scan() -> Vec<LidarPoint> {
    let mut seed = 7u64;
    let mut any = move || {
        seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
        (seed >> 33) as f64 / (1u64 << 31) as f64
    };
    let pond = [LINE[0][0] + 600.0, LINE[0][1] + 128.0];
    let mut out = Vec::new();
    let mut put = |x: f64, y: f64, class: u8| {
        out.push(LidarPoint {
            x: (x * 1000.0).round() / 1000.0,
            y: (y * 1000.0).round() / 1000.0,
            z: 500.0,
            class,
            intensity: 0,
            return_number: 1,
            number_of_returns: 1,
        });
    };
    let in_square = |p: P2, c: P2, half: f64| (0..2).all(|k| (p[k] - c[k]).abs() < half);
    for (k, span) in LINE.windows(2).enumerate() {
        let wide = [45.0, 28.0][k];
        let d = [span[1][0] - span[0][0], span[1][1] - span[0][1]];
        let length = d[0].hypot(d[1]);
        for _ in 0..(1.5 * 2.0 * wide * length) as usize {
            let (t, s) = (any(), (any() * 2.0 - 1.0) * wide / length);
            let p = [
                span[0][0] + d[0] * t - d[1] * s,
                span[0][1] + d[1] * t + d[0] * s,
            ];
            if !in_square(p, pond, 7.0) && !in_square(p, [pond[0] + 60.0, pond[1]], 3.0) {
                put(p[0], p[1], if any() < 0.1 { 5 } else { 2 });
            }
        }
    }
    put(pond[0], pond[1], 7);
    out
}

/// The gaps by hand: of every point but noise, at once.
fn all(points: &[LidarPoint], area: &Corridor) -> Gaps {
    let mut scanned = Scanned::default();
    for p in points.iter().filter(|p| p.class != 7) {
        scanned.add(p.x, p.y);
    }
    scan::Look::at(area)
        .all(&scanned, &Budget::new().start())
        .unwrap()
}

/// The gaps along a line are those of all its points, whether they are read
/// from a project (with or without levels of detail, with chunks of any
/// size), a COPC file or LAS tiles; the tiles' points in the same reading.
#[test]
fn the_gaps_are_the_same_from_every_source() {
    let dir = scratch("gaps");
    let points = scan();
    let copc = dir.join("scan.copc.laz");
    copc::write_copc(&copc, &points, 0.001, &Budget::new()).unwrap();
    let project = dir.join("scan.ohl");
    let mut store = Store::open(&project).unwrap();
    for (name, chunk) in [("levels", 64.0), ("bare", 64.0), ("small", 23.0)] {
        store
            .import_points(
                name,
                "EPSG:2056",
                None,
                chunk,
                0.001,
                points.iter().copied(),
                &Budget::new(),
            )
            .unwrap();
    }
    let bare = store.cloud(Some("bare")).unwrap();
    store
        .conn
        .execute(
            "DELETE FROM pointcloud_lod WHERE block IN
             (SELECT id FROM pointcloud_block WHERE cloud = ?1)",
            params![bare.id],
        )
        .unwrap();
    drop(store);
    let of = |name| CloudSource::open(&project, Some(name)).unwrap();
    let laz = dir.join("scan.laz");
    std::fs::copy(&copc, &laz).unwrap();
    let tiles = TileSource {
        tiles: vec![laz],
        scheme: None,
    };
    let copc = copc::CopcSource::open(&copc).unwrap();
    let (levels, bare, small) = (of("levels"), of("bare"), of("small"));
    let sources: [&dyn PointSource; 5] = [&levels, &bare, &small, &copc, &tiles];
    for half in [15.0, 24.0, 40.0, 70.0] {
        let area = Corridor::new(&[LINE.to_vec()], half);
        let expected = all(&points, &area);
        for s in sources {
            let gaps = s.gaps(&area, &[7], &Budget::new()).unwrap();
            assert_eq!(gaps, expected, "{} {half}", s.describe());
        }
        // The pond lies on the first span; the second's scan ends 28 m
        // beside it (away from its ends), said up to a cell's diagonal and
        // a cell nearer.
        let first = expected.distance(LINE[0], LINE[1], half).unwrap();
        assert_eq!(first.0, 0.0);
        let second =
            expected.distance([2_601_700.0, 1_200_150.0], [2_602_200.0, 1_199_775.0], half);
        match second {
            None => assert!(half < 28.0),
            Some((d, _)) => assert!(half > 22.0 && d <= 28.0 && d > 22.0, "{d}"),
        }
        let mut n = 0u64;
        let classes = [5u8];
        let (stats, gaps) = tiles
            .visit_and_gaps(
                &area,
                &classes,
                &[7],
                &Budget::new(),
                None,
                &mut |x, y, _, c| {
                    assert!(c == 5 && area.contains(x, y));
                    n += 1;
                },
            )
            .unwrap();
        let there = |p: &&LidarPoint| p.class == 5 && area.contains(p.x, p.y);
        assert_eq!(n, points.iter().filter(there).count() as u64);
        assert_eq!((stats.points_visited, gaps), (n, expected));
    }
}

/// The squares gone through are those of before the limit (2026-12-29) for
/// corridors of any ordinary width, and a corridor of a typing error, or one
/// along which nothing was scanned at all, ends at once with its size. None
/// here asks for more than some 100 MB, were there no limit.
#[test]
fn a_corridor_without_end_is_refused_with_its_size() {
    let budget = || Budget::new().time_limit(std::time::Duration::from_secs(10));
    let line = LINE.to_vec();
    let of = |half: f64| scan::Look::at(&Corridor::new(std::slice::from_ref(&line), half));
    for half in [15.0, 70.0, 600.0, 5_000.0, 40_000.0] {
        // Every square within reach of a place on the line, one by one.
        const SIDE: f64 = 2048.0;
        let near = half + ohl_terrain::scan::BEYOND + SIDE / 4.0;
        let mut before = std::collections::BTreeSet::new();
        for w in LINE.windows(2) {
            let steps = ((w[1][0] - w[0][0]).hypot(w[1][1] - w[0][1]) / (SIDE / 2.0)).ceil();
            for k in 0..=steps as usize {
                let p = [0, 1].map(|i| w[0][i] + (w[1][i] - w[0][i]) * (k as f64 / steps));
                let at = |i: usize, by: f64| ((p[i] + by) / SIDE).floor() as i64;
                for x in at(0, -near)..=at(0, near) {
                    before.extend((at(1, -near)..=at(1, near)).map(|y| (x, y)));
                }
            }
        }
        assert_eq!(of(half).squares(&budget().start()).unwrap(), before);
    }
    for half in [2e6, 1e12, 1e300, f64::INFINITY] {
        let e = of(half).squares(&budget().start()).unwrap_err();
        assert!(e.contains("km beside the line's 2 span(s)"), "{e}");
        assert!(e.contains("Look at the distance asked for"), "{e}");
    }
    // A line with one end in another country, and one far beyond it.
    let far = |x: f64| scan::Look::at(&Corridor::new(&[vec![LINE[0], [x, 0.0]]], 50.0));
    assert!(far(0.0).squares(&budget().start()).is_ok());
    assert!(far(1e12).squares(&budget().start()).is_err());
    // The time runs out within the squares of one place.
    let token = ohl_core::budget::CancelToken::new();
    token.cancel();
    let e = of(40_000.0)
        .squares(&Budget::new().cancel_token(token).start())
        .unwrap_err();
    assert!(e.starts_with("stopped: "), "{e}");
    // Nothing scanned: 2 000 tiles are told, and with fewer to be told not.
    let mut look = of(600.0);
    let gaps = look.all(&Scanned::default(), &budget().start()).unwrap();
    assert!(gaps.len() > 500 && gaps.len() < 5_000, "{}", gaps.len());
    look.most[1] = 100;
    let e = look
        .all(&Scanned::default(), &budget().start())
        .unwrap_err();
    assert!(e.contains("without LiDAR points"), "{e}");
}

/// With the noise point counted the pond is still a gap at its sides only
/// where a square of 8 m fits beside it: the class left out matters.
#[test]
fn noise_is_no_scan() {
    let area = Corridor::new(&[LINE.to_vec()], 15.0);
    let points: Vec<LidarPoint> = scan()
        .into_iter()
        .map(|p| LidarPoint { class: 2, ..p })
        .collect();
    let with = all(&points, &area);
    let without = all(&scan(), &area);
    assert!(!without.is_empty() && with != without);
}
