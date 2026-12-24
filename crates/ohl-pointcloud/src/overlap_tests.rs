// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Tests of [`crate::overlap`]: a tile overlapping the stored points
//! counted before the import (stored points in its footprint, exact
//! duplicates), then imported each way — add all, skip duplicates,
//! replace the area (restorable) — against the points read from the
//! files.

use std::collections::{BTreeMap, HashSet};
use std::path::{Path, PathBuf};

use ohl_core::budget::Budget;
use ohl_lidar::LidarPoint;

use crate::Store;
use crate::edit::{PointChange, StoredPoint};
use crate::overlap::{Overlap, footprints};
use crate::select::{Of, Selection};
use crate::tests::{scratch, write_tile};

fn points(tile: &Path) -> Vec<LidarPoint> {
    let mut v = Vec::new();
    ohl_lidar::for_each_record(&[tile.to_path_buf()], None, &Budget::new(), |p| v.push(*p))
        .unwrap();
    v
}

fn mm(p: &LidarPoint) -> ([i64; 3], u8) {
    (
        [p.x, p.y, p.z].map(|v| (v * 1000.0).round() as i64),
        p.class,
    )
}

fn per_class<'a>(ps: impl Iterator<Item = &'a LidarPoint>) -> BTreeMap<u8, u64> {
    let mut m = BTreeMap::new();
    for p in ps {
        *m.entry(p.class).or_default() += 1;
    }
    m
}

/// A store holding tile a (x 0–60 m), and tile b (x 40–80 m) to add.
fn setup(name: &str) -> (PathBuf, Store, PathBuf, Vec<LidarPoint>, Vec<LidarPoint>) {
    let dir = scratch(name);
    let (a, b) = (dir.join("a.laz"), dir.join("b.laz"));
    write_tile(&a, 0.0, 60.0);
    write_tile(&b, 40.0, 40.0);
    let db = dir.join("p.ohl");
    std::fs::remove_file(&db).ok();
    let mut store = Store::open(&db).unwrap();
    store
        .import_tiles(
            "c",
            std::slice::from_ref(&a),
            "",
            None,
            32.0,
            0.001,
            &Budget::new(),
            |_, _, _| {},
        )
        .unwrap();
    let (pa, pb) = (points(&a), points(&b));
    (db, store, b, pa, pb)
}

fn import(store: &mut Store, b: &Path, overlap: Overlap) -> crate::overlap::Overlapped {
    store
        .import_tiles_with(
            "c",
            &[b.to_path_buf()],
            "",
            None,
            32.0,
            0.001,
            None,
            overlap,
            &Budget::new(),
            |_, _, _| {},
        )
        .unwrap()
        .2
}

fn stored(store: &Store) -> Vec<([i64; 3], u8)> {
    let cloud = store.cloud(Some("c")).unwrap();
    let mut v = Vec::new();
    store
        .visit(&cloud, None, None, &Budget::new(), &mut |x, y, z, c| {
            v.push(([x, y, z].map(|v| (v * 1000.0).round() as i64), c))
        })
        .unwrap();
    v.sort_unstable();
    v
}

fn sorted(v: impl Iterator<Item = ([i64; 3], u8)>) -> Vec<([i64; 3], u8)> {
    let mut v: Vec<_> = v.collect();
    v.sort_unstable();
    v
}

#[test]
fn an_overlapping_tile_counted_then_imported_each_way() {
    // Counted before: the stored points in b's footprint (x ≥ 40 m, the
    // edge inside) and b's points stored exactly.
    let (_db, mut store, b, pa, pb) = setup("overlap-add");
    let feet = footprints(std::slice::from_ref(&b), None).unwrap();
    assert_eq!(feet.len(), 1);
    let cloud = store.cloud(Some("c")).unwrap();
    let inside: Vec<&LidarPoint> = pa.iter().filter(|p| p.x >= 40.0 - 1e-9).collect();
    let counts = store.overlap(&cloud, &feet).unwrap();
    assert_eq!(counts.per_class, per_class(inside.iter().copied()));
    let a_set: HashSet<([i64; 3], u8)> = pa.iter().map(mm).collect();
    let dups: Vec<&LidarPoint> = pb.iter().filter(|p| a_set.contains(&mm(p))).collect();
    assert!(!dups.is_empty() && dups.len() < pb.len(), "{}", dups.len());
    let want_dups = per_class(dups.iter().copied());
    assert_eq!(
        store
            .tile_duplicates(&cloud, std::slice::from_ref(&b), None, &Budget::new())
            .unwrap(),
        want_dups
    );
    // Add all: every point of both.
    let done = import(&mut store, &b, Overlap::AddAll);
    assert_eq!(done, Default::default());
    assert_eq!(
        stored(&store),
        sorted(pa.iter().chain(&pb).map(mm)),
        "a and b whole"
    );

    // Skip duplicates: b's points already stored not added.
    let (_db, mut store, b, _, _) = setup("overlap-skip");
    let done = import(&mut store, &b, Overlap::SkipDuplicates);
    assert_eq!(done.skipped, want_dups);
    assert!(done.withheld.is_empty());
    assert_eq!(
        stored(&store),
        sorted(
            pa.iter()
                .map(mm)
                .chain(pb.iter().filter(|p| !a_set.contains(&mm(p))).map(mm))
        )
    );

    // Replace the area: a's points in b's footprint withheld, b added.
    let (_db, mut store, b, _, _) = setup("overlap-replace");
    let done = import(&mut store, &b, Overlap::Replace);
    assert_eq!(done.withheld, per_class(inside.iter().copied()));
    assert!(done.skipped.is_empty());
    assert_eq!(
        stored(&store),
        sorted(pa.iter().filter(|p| p.x < 40.0 - 1e-9).chain(&pb).map(mm))
    );
    let cloud = store.cloud(Some("c")).unwrap();
    assert_eq!(
        store.withheld(&cloud).unwrap(),
        inside.len() as u64,
        "kept, withheld"
    );
    // Restorable: every withheld point back.
    let (_, picked) = store
        .select(
            "c",
            &Selection {
                steps: vec![],
                invert: true,
            },
            &[],
            Of::Withheld,
            true,
            None,
        )
        .unwrap();
    let changes: Vec<PointChange> = picked
        .iter()
        .flat_map(|p| {
            p.points.iter().rev().map(|(i, sp)| PointChange {
                from: *sp,
                from_index: Some(*i),
                to: StoredPoint {
                    withheld: false,
                    ..*sp
                },
                to_index: None,
            })
        })
        .collect();
    store.change_points("c", &changes).unwrap();
    assert_eq!(stored(&store), sorted(pa.iter().chain(&pb).map(mm)));
    assert_eq!(
        Overlap::parse("skip-duplicates").unwrap(),
        Overlap::SkipDuplicates
    );
    assert!(Overlap::parse("all").is_err());
}

/// A LAZ file of `points` (x, y, z; ground), coordinates far from the
/// origin as projected ones are.
fn write_points(path: &Path, points: &[[f64; 3]]) {
    use las::{Builder, Point, Writer};
    let mut builder = Builder::from((1, 4));
    builder.point_format.is_compressed = true;
    for t in [
        &mut builder.transforms.x,
        &mut builder.transforms.y,
        &mut builder.transforms.z,
    ] {
        t.scale = 0.001;
    }
    builder.transforms.x.offset = 2_587_000.0;
    builder.transforms.y.offset = 1_185_000.0;
    let mut writer = Writer::from_path(path, builder.into_header().unwrap()).unwrap();
    for p in points {
        writer
            .write_point(Point {
                x: p[0],
                y: p[1],
                z: p[2],
                return_number: 1,
                number_of_returns: 1,
                classification: las::point::Classification::Ground,
                ..Default::default()
            })
            .unwrap();
    }
    writer.close().unwrap();
}

/// Files of one point, of a few and of none, far from the origin, over a
/// cloud holding points (2026-12-18: the footprint of the file of one
/// point, a few millimetres, was refused as enclosing nothing, and with it
/// the whole import): counted and imported skipping duplicates, the file
/// of no points covering nothing.
#[test]
fn files_of_one_point_or_none_skip_their_duplicates() {
    let dir = scratch("overlap-one-point");
    let (x, y) = (2_587_500.0, 1_185_500.0);
    let grid: Vec<[f64; 3]> = (0..20)
        .flat_map(|i| (0..20).map(move |j| [x + i as f64, y + j as f64, 400.0]))
        .collect();
    let (whole, one, few, none) = (
        dir.join("whole.laz"),
        dir.join("one.laz"),
        dir.join("few.laz"),
        dir.join("none.laz"),
    );
    write_points(&whole, &grid);
    // A point stored already; six of which two are.
    write_points(&one, &[grid[42]]);
    let six = [
        grid[7],
        grid[8],
        [x + 0.5, y + 0.5, 401.0],
        [x + 1.5, y + 0.5, 401.0],
        [x + 2.5, y + 0.5, 401.0],
        [x + 3.5, y + 0.5, 401.0],
    ];
    write_points(&few, &six);
    write_points(&none, &[]);
    let db = dir.join("p.ohl");
    std::fs::remove_file(&db).ok();
    let mut store = Store::open(&db).unwrap();
    store
        .import_tiles(
            "c",
            &[whole],
            "",
            None,
            32.0,
            0.001,
            &Budget::new(),
            |_, _, _| {},
        )
        .unwrap();
    let files = [one, few, none];
    let feet = footprints(&files, None).unwrap();
    assert_eq!(feet.len(), 3);
    assert!(feet[2].is_empty(), "no points, no footprint");
    let cloud = store.cloud(Some("c")).unwrap();
    // The stored points in the footprints: those in the six's box (x 0 to
    // 3.5 m, y 0.5 to 8 m), the one among them.
    let boxed = grid
        .iter()
        .filter(|p| p[0] - x <= 3.5 && p[1] - y >= 0.5 && p[1] - y <= 8.0)
        .count() as u64;
    assert_eq!(boxed, 4 * 8);
    let counted = store.overlap(&cloud, &feet).unwrap();
    assert_eq!(counted.total(), boxed);
    assert_eq!(store.overlap(&cloud, &feet[..1]).unwrap().total(), 1);
    let (_, _, done) = store
        .import_tiles_with(
            "c",
            &files,
            "",
            None,
            32.0,
            0.001,
            None,
            Overlap::SkipDuplicates,
            &Budget::new(),
            |_, _, _| {},
        )
        .unwrap();
    assert_eq!(done.skipped.values().sum::<u64>(), 3);
    let cloud = store.cloud(Some("c")).unwrap();
    assert_eq!(cloud.points, 400 + 4);
}

/// Two files replace an area and the second cannot be read any more when its
/// turn comes (cut short while the first is taken): what is in, what
/// is not and what is withheld is said, and the cloud's counts agree with it
/// (code review 2026-12-24: only "cannot read" was said, and the points that
/// the second file was to replace were silently gone).
#[test]
fn a_replacement_stopped_midway_says_what_it_left() {
    let (db, mut store, b, _, pb) = setup("overlap-stopped");
    let cut = db.with_file_name("cut.laz");
    write_tile(&cut, 0.0, 30.0);
    let whole = std::fs::read(&cut).unwrap();
    let said = store
        .import_tiles_with(
            "c",
            &[b, cut.clone()],
            "",
            None,
            32.0,
            0.001,
            None,
            Overlap::Replace,
            &Budget::new(),
            |_, _, _| std::fs::write(&cut, &whole[..whole.len() * 6 / 10]).unwrap(),
        )
        .unwrap_err()
        .to_string();
    let cloud = store.cloud(Some("c")).unwrap();
    let withheld = store.withheld(&cloud).unwrap();
    assert!(withheld > 0);
    assert!(said.contains("stopped at cut.laz"), "{said}");
    assert!(said.contains("in the cloud already: b.laz"), "{said}");
    assert!(said.contains(&format!("{withheld} points")), "{said}");
    let now = stored(&store);
    assert!(pb.iter().map(mm).all(|p| now.binary_search(&p).is_ok()));
    assert_eq!(cloud.points, now.len() as u64, "the summary agrees");
}

/// Points imported while the project file is edited beside: each waits for
/// the other. A transaction that read first and wrote later was refused in
/// the middle of the import, the edit having written between (code review
/// 2026-12-24).
#[test]
fn an_import_waits_for_the_edits_of_the_project() {
    let (db, mut store, b, _, pb) = setup("import-beside");
    let before = store.cloud(Some("c")).unwrap().points;
    let (told, began) = std::sync::mpsc::channel();
    let beside = std::thread::spawn(move || {
        let c = rusqlite::Connection::open(db).unwrap();
        for k in 0..60 {
            c.execute_batch("BEGIN IMMEDIATE").unwrap();
            let _ = told.send(());
            c.execute("CREATE TABLE IF NOT EXISTS beside (k)", [])
                .unwrap();
            c.execute("INSERT INTO beside VALUES (?1)", [k]).unwrap();
            std::thread::sleep(std::time::Duration::from_millis(10));
            c.execute_batch("COMMIT").unwrap();
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
    });
    began.recv().unwrap();
    let mut times = 0;
    while times == 0 || !beside.is_finished() {
        import(&mut store, &b, Overlap::AddAll);
        times += 1;
    }
    beside.join().unwrap();
    let now = store.cloud(Some("c")).unwrap().points;
    assert_eq!(now, before + times * pb.len() as u64);
}
