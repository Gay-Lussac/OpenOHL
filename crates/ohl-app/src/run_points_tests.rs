// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The points read a stretch at a time ([`crate::run_points`]) against all
//! of them held, the way before: the example line with its LiDAR tile.

use std::path::{Path, PathBuf};

use ohl_clearance::RuleSet;
use ohl_core::budget::{Budget, CancelToken};
use ohl_io::rule_points::Unfinished;
use ohl_lidar::Corridor;

use crate::model::Model;
use crate::run_points::{Point, ReadLimit, RunPoints, SIZES, of_run};

fn project(name: &str) -> PathBuf {
    let first = crate::tests::synthetic_project(name);
    let file = first.sources.file.clone();
    drop(first);
    let tile = crate::tests::root().join("examples/synthetic-line/synthetic-lidar.las");
    let budget = Budget::new();
    let mut points = Vec::new();
    ohl_lidar::for_each_record(&[tile], None, &budget, |p| points.push(*p)).unwrap();
    ohl_pointcloud::Store::open(&file)
        .unwrap()
        .import_points("scan", "", None, 64.0, 0.001, points, &budget)
        .unwrap();
    file
}

fn cloud_of(m: &Model) -> String {
    m.cloud.clone().expect("the scan")
}

const CLASSES: [u8; 5] = [2, 3, 4, 5, 6];

fn held(points: &RunPoints) -> Vec<Point> {
    let mut out = Vec::new();
    points
        .feed(&CLASSES, &mut |x, y, z, c| out.push(([x, y, z], c)))
        .unwrap();
    out
}

fn limit(cancel: &CancelToken) -> ReadLimit<'_> {
    ReadLimit {
        count: 1_000_000,
        most: None,
        positions: 1,
        cancel,
        progress: None,
    }
}

/// Every point of the reading is in one stretch, in the reading's order,
/// and the notes are the same; along a section, too many to be held, they
/// are those of all within its corridor; asked for before, an error. Stop
/// in a stretch ends the reading.
#[test]
fn stretches_hold_every_point_once() {
    let file = project("points-stretches");
    let m = crate::lidar_tests::load(&file);
    let cloud = cloud_of(&m);
    let scheme = m.scheme.clone();
    let token = CancelToken::new();
    let new = |sizes| of_run(Some(&cloud), None, &CLASSES, 40.0, &scheme).sized(sizes);
    let along = |w: f64| Corridor::along_spans(&m.line, w);
    let mut all = new((1, usize::MAX));
    all.read_to(52.0, along, &limit(&token)).unwrap();
    let want = held(&all);
    assert!(want.len() > 5_000, "{}", want.len());
    for size in [997, 70_000, usize::MAX] {
        let mut points = new((size, 0));
        let mut got = Vec::new();
        let mut stretches = 0;
        points
            .by_stretches(52.0, along, &limit(&token), &mut |s| {
                stretches += 1;
                (s.feed)(&CLASSES, &mut |x, y, z, c| got.push(([x, y, z], c)))
            })
            .unwrap();
        assert!(got == want, "stretches of {size}");
        assert_eq!(stretches, want.len().div_ceil(size), "stretches of {size}");
        assert_eq!(points.said(), all.said());
        assert_eq!(points.gaps(), all.gaps());
    }
    // Along each section.
    let mut points = new((1, 1));
    points.read_to(52.0, along, &limit(&token)).unwrap();
    assert_eq!(points.said(), all.said());
    let mut none = |_: f64, _: f64, _: f64, _: u8| {};
    assert!(points.feed(&CLASSES, &mut none).is_err());
    let chords = Corridor::chords(&m.line);
    for k in [0, 1, 0, 2, 2] {
        let own = &chords[k..=k];
        points.beside(k, own, &limit(&token)).unwrap();
        // 52 m: the next ten.
        let near = Corridor::new(own, 60.0);
        let of: Vec<Point> = (want.iter().copied())
            .filter(|(p, _)| near.contains(p[0], p[1]))
            .collect();
        assert!(!of.is_empty() && held(&points) == of, "section {k}");
    }
    assert_eq!(points.said(), all.said());
    // Stop.
    let mut stretches = 0;
    let stopped = new((997, 0)).by_stretches(52.0, along, &limit(&token), &mut |s| {
        stretches += 1;
        token.cancel();
        (s.feed)(&CLASSES, &mut none)
    });
    assert!(matches!(stopped, Err(Unfinished::Failed(_))));
    assert_eq!(stretches, 1);
    // Out of time while the first stretches are checked (the clock is looked
    // at from tile to tile): they are whole, the first points of the
    // reading, and counted.
    let token = CancelToken::new();
    let tiles = file.with_extension("tiles");
    std::fs::create_dir_all(&tiles).unwrap();
    for k in 0..3 {
        let one = crate::tests::root().join("examples/synthetic-line/synthetic-lidar.las");
        std::fs::copy(one, tiles.join(format!("{k}.las"))).unwrap();
    }
    let new = |sizes| {
        let from = ohl_io::rule_points::Cloud::Tiles(&tiles);
        RunPoints::new(Some(from), Vec::new(), &CLASSES, 40.0, Vec::new(), sizes)
    };
    let mut all = new((1, usize::MAX));
    all.read_to(52.0, along, &limit(&token)).unwrap();
    let want = held(&all);
    let short = ReadLimit {
        most: Some(std::time::Duration::from_millis(300)),
        ..limit(&token)
    };
    let mut got = Vec::new();
    let ended = new((want.len() / 6, 0)).by_stretches(52.0, along, &short, &mut |s| {
        std::thread::sleep(std::time::Duration::from_millis(400));
        (s.feed)(&CLASSES, &mut |x, y, z, c| got.push(([x, y, z], c)))
    });
    let Err(Unfinished::Limit { checked, said, .. }) = ended else {
        panic!("{ended:?}");
    };
    assert!(said.contains("the time limit of 0 s was reached"), "{said}");
    std::fs::remove_dir_all(&tiles).ok();
    assert!(!got.is_empty() && got.len() < want.len());
    assert!(got.len() == checked as usize && got == want[..got.len()]);
}

fn rules() -> Vec<ohl_clearance::Rule> {
    let mut rules = RuleSet::parse(
        "[[rule]]\nname = \"trees\"\ntarget = \"points\"\nclasses = [3, 4, 5]\nradial = 14.0\n\
         vertical = 16.0\n\
         [[rule]]\nname = \"soil\"\ntarget = \"points\"\nclasses = [2]\nvertical = 12.0\n",
    )
    .unwrap()
    .rules;
    rules.extend(RuleSet::ground(9.0).rules);
    rules
}

fn at_sizes<T>(sizes: (usize, usize), run: impl FnOnce() -> T) -> T {
    SIZES.set(Some(sizes));
    let out = run();
    SIZES.set(None);
    out
}

fn loaded(file: &Path) -> Model {
    crate::lidar_tests::load(file)
}

/// The vertical clearances and the temperature window: the same results
/// and notes, bit for bit, with the points in one piece and in stretches
/// of any length, held or read along each section.
#[test]
fn the_checks_are_those_of_all_points_held() {
    let file = project("points-checks");
    let m = loaded(&file);
    let clearances = |stretch: usize| {
        let case = &m.cases[0];
        let input = crate::clearance::Input {
            corridor: 60.0,
            ..crate::clearance::Input::one_case(
                &m,
                &case.case,
                case.shapes.clone(),
                case.jumpers.clone(),
                rules(),
            )
        };
        let mut r = at_sizes((stretch, 0), || crate::clearance::run(&input).unwrap());
        assert!(r.findings.iter().any(|f| f.class.is_some()));
        (r.took, r.cutting) = Default::default();
        format!("{r:?}")
    };
    let want = clearances(usize::MAX);
    for stretch in [997, 20_000] {
        assert!(clearances(stretch) == want, "stretches of {stretch}");
    }
    let ctx = eframe::egui::Context::default();
    let limits = |held: usize| {
        let mut w = crate::thermal::ThermalWindow::default();
        at_sizes((1, held), || w.start(&m, rules(), &ctx));
        let started = std::time::Instant::now();
        while w.limits.is_none() {
            w.poll();
            assert!(started.elapsed().as_secs() < 300);
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        let limits = w.limits.take().unwrap().unwrap();
        assert!(limits.iter().any(|l| l.result.is_ok()));
        format!("{limits:?}")
    };
    let want = limits(usize::MAX);
    for held in [0, 3_000] {
        assert!(limits(held) == want, "{held} held");
    }
}
