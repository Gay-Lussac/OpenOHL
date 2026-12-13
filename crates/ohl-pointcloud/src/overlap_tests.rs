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
