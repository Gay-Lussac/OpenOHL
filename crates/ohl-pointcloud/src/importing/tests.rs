// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! What a reader sees while another connection writes the same file (another
//! program: SQLite makes no difference), all points invented.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

use ohl_core::budget::Budget;
use ohl_lidar::{Corridor, LidarPoint};

use super::*;
use crate::edit::PointChange;
use crate::overlap::Overlap;

fn point(x: f64, y: f64, z: f64) -> LidarPoint {
    LidarPoint {
        x,
        y,
        z,
        class: 2,
        intensity: 0,
        return_number: 1,
        number_of_returns: 1,
    }
}

/// `n` × `n` points a metre apart from `x`, at the height `z`.
fn field(x: f64, n: u32, z: f64) -> Vec<LidarPoint> {
    (0..n * n)
        .map(|k| point(x + f64::from(k / n), f64::from(k % n), z))
        .collect()
}

fn folder(name: &str) -> PathBuf {
    let dir = crate::temp_dirs::removed_at_end(
        std::env::temp_dir().join(format!("ohl-importing-{name}-{}", std::process::id())),
    );
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn tile(dir: &Path, name: &str, points: &[LidarPoint]) -> PathBuf {
    let path = dir.join(name);
    let mut b = las::Builder::from((1, 2));
    b.transforms = las::Vector {
        x: las::Transform {
            scale: 0.001,
            offset: 0.0,
        },
        y: las::Transform {
            scale: 0.001,
            offset: 0.0,
        },
        z: las::Transform {
            scale: 0.001,
            offset: 0.0,
        },
    };
    let mut w = las::Writer::from_path(&path, b.into_header().unwrap()).unwrap();
    for p in points {
        let classification = las::point::Classification::new(p.class).unwrap();
        w.write_point(las::Point {
            x: p.x,
            y: p.y,
            z: p.z,
            classification,
            return_number: 1,
            number_of_returns: 1,
            ..Default::default()
        })
        .unwrap();
    }
    w.close().unwrap();
    path
}

fn import(
    store: &mut Store,
    tiles: &[PathBuf],
    overlap: Overlap,
    after: impl FnMut(usize, &Path, u64),
) -> Result<(), StoreError> {
    let b = Budget::new();
    store
        .import_tiles_with("c", tiles, "", None, 32.0, 0.001, None, overlap, &b, after)
        .map(|_| ())
}

fn count(store: &Store) -> u64 {
    let c = store.cloud(Some("c")).unwrap();
    store.class_counts(&c).unwrap().iter().map(|n| n.1).sum()
}

fn left(store: &Store) -> Vec<String> {
    store.unfinished(&store.cloud(Some("c")).unwrap()).unwrap()
}

fn name(p: &Path) -> String {
    place(p)
}

/// Between two files of an import the cloud has the points of the first
/// alone, and the file says which is still to come; after it, nothing.
#[test]
fn a_part_of_an_import_is_known_to_be_one() {
    let dir = folder("part");
    let db = dir.join("p.ohl");
    let tiles = [
        tile(&dir, "a.las", &field(0.0, 40, 400.0)),
        tile(&dir, "b.las", &field(100.0, 40, 400.0)),
    ];
    let mut store = Store::open(&db).unwrap();
    let mut seen = Vec::new();
    import(&mut store, &tiles, Overlap::AddAll, |_, _, _| {
        let other = Store::open(&db).unwrap();
        seen.push((count(&other), left(&other)));
    })
    .unwrap();
    assert_eq!(seen, [(1600, vec![name(&tiles[1])]), (3200, vec![])]);
    assert!(left(&store).is_empty());
    assert_eq!(words(&left(&store)), None);
    let said = words(&[name(&tiles[1]), name(&tiles[0])]).unwrap();
    assert!(said.contains(": b.las and 1 more file(s) of an import"));
}

/// Where the points in the files' area are withheld first, that is already a
/// part of the import.
#[test]
fn points_withheld_for_an_import_are_a_part_of_it() {
    let dir = folder("replace");
    let db = dir.join("p.ohl");
    let a = tile(&dir, "a.las", &field(0.0, 40, 400.0));
    let mut store = Store::open(&db).unwrap();
    import(&mut store, &[a], Overlap::AddAll, |_, _, _| {}).unwrap();
    let mark = store.mark(&store.cloud(Some("c")).unwrap()).unwrap();
    // A trigger tells what is kept as the first point is withheld.
    store
        .conn
        .execute_batch(
            "CREATE TABLE told (n INTEGER);
             CREATE TRIGGER tell AFTER UPDATE OF count ON pointcloud_block WHEN NEW.count < OLD.count
             BEGIN INSERT INTO told SELECT COUNT(*) FROM pointcloud_importing; END;
             CREATE TRIGGER tell_gone AFTER DELETE ON pointcloud_block
             BEGIN INSERT INTO told SELECT COUNT(*) FROM pointcloud_importing; END;",
        )
        .unwrap();
    let b = tile(&dir, "b.las", &field(0.0, 20, 401.0));
    import(&mut store, &[b], Overlap::Replace, |_, _, _| {}).unwrap();
    let told: i64 = store
        .conn
        .query_row("SELECT MIN(n) FROM told", [], |r| r.get(0))
        .unwrap();
    assert_eq!(told, 1);
    assert_ne!(mark, store.mark(&store.cloud(Some("c")).unwrap()).unwrap());
}

/// An import whose program ended leaves what is not in yet; importing these
/// files again takes it away, another import never does. One that stops with
/// an error leaves nothing: it says so itself.
#[test]
fn an_import_cut_off_is_known_until_its_files_are_in() {
    let dir = folder("cut");
    let db = dir.join("p.ohl");
    let a = tile(&dir, "a.las", &field(0.0, 40, 400.0));
    let b = tile(&dir, "b.las", &field(100.0, 40, 400.0));
    let mut store = Store::open(&db).unwrap();
    let files = [a.clone(), b.clone()];
    let cut = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        import(&mut store, &files, Overlap::AddAll, |_, _, _| {
            panic!("closed")
        })
    }));
    assert!(cut.is_err());
    drop(store);
    let mut store = Store::open(&db).unwrap();
    assert_eq!((count(&store), left(&store)), (1600, vec![name(&b)]));
    // Nothing is computed with it; it can be drawn.
    let spec = db.display().to_string();
    let e = crate::of_spec::open_whole(&spec).err().unwrap();
    assert!(e.starts_with("NOT CHECKED: ") && e.contains("b.las"), "{e}");
    assert!(crate::of_spec::Held::of(Some(&spec)).is_err());
    crate::open_source(&spec).unwrap();
    assert!(!crate::of_spec::mark_of(&spec).unwrap().unwrap().cut_off);
    // Another file: the one missing stays missing.
    let c = tile(&dir, "c.las", &field(200.0, 10, 400.0));
    import(
        &mut store,
        std::slice::from_ref(&c),
        Overlap::AddAll,
        |_, _, _| {},
    )
    .unwrap();
    assert_eq!(left(&store), [name(&b)]);
    import(&mut store, &files, Overlap::SkipDuplicates, |_, _, _| {}).unwrap();
    assert_eq!((count(&store), left(&store)), (3300, vec![]));
    // Left long ago: still missing after another import, well or not.
    let cloud = store.cloud(Some("c")).unwrap();
    store.begin_import(&cloud, &["lost.las".into()]).unwrap();
    let old = "UPDATE pointcloud_importing SET began = datetime('now', '-4 hours')";
    store.conn.execute_batch(old).unwrap();
    assert!(store.mark(&cloud).unwrap().cut_off);
    import(&mut store, &[c], Overlap::SkipDuplicates, |_, _, _| {}).unwrap();
    assert_eq!(left(&store), ["lost.las"]);
    let none = dir.join("not-there.las");
    import(&mut store, &[none], Overlap::AddAll, |_, _, _| {}).unwrap_err();
    assert_eq!(left(&store), ["lost.las"]);
}

/// The time limit is each file's, not the import's; and an import that has
/// run for hours is not taken for one cut off while files go in.
#[test]
fn a_long_import_of_short_files_goes_on() {
    let dir = folder("long");
    let db = dir.join("p.ohl");
    let files: Vec<PathBuf> = (0..4)
        .map(|k| {
            let at = f64::from(k) * 100.0;
            tile(&dir, &format!("{k}.las"), &field(at, 40, 400.0))
        })
        .collect();
    let limit = std::time::Duration::from_secs(2);
    let started = std::time::Instant::now();
    let mut store = Store::open(&db).unwrap();
    let other = Store::open(&db).unwrap();
    let mut seen = Vec::new();
    store
        .import_tiles(
            "c",
            &files,
            "",
            None,
            64.0,
            0.001,
            &Budget::new().time_limit(limit),
            |k, _, _| {
                // Begun hours ago, a file came in since.
                let mark = other.mark(&other.cloud(Some("c")).unwrap()).unwrap();
                seen.push((mark.unfinished.len(), mark.cut_off));
                if k == 1 {
                    let old = "UPDATE pointcloud_importing SET began = datetime('now', '-4 hours')";
                    other.conn.execute_batch(old).unwrap();
                    assert!(
                        other
                            .mark(&other.cloud(Some("c")).unwrap())
                            .unwrap()
                            .cut_off
                    );
                }
                std::thread::sleep(limit * 2 / 5);
            },
        )
        .unwrap();
    assert!(started.elapsed() > limit);
    assert_eq!(seen, [(3, false), (2, false), (1, false), (0, false)]);
    assert_eq!((count(&store), left(&store)), (4 * 1600, vec![]));
    // Closed, and hours gone since its last file went in: cut off.
    let more = [50.0, 60.0, 70.0].map(|z| tile(&dir, &format!("z{z}.las"), &field(0.0, 9, z)));
    let cut = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        import(&mut store, &more, Overlap::AddAll, |k, _, _| {
            let old = "UPDATE pointcloud_importing SET began = datetime('now', '-4 hours')";
            other.conn.execute_batch(old).unwrap();
            assert!(k == 0, "closed");
        })
    }));
    assert!(cut.is_err());
    let cloud = other.cloud(Some("c")).unwrap();
    assert_eq!(left(&other), [name(&more[2])]);
    assert!(other.mark(&cloud).unwrap().cut_off);
}

/// What everything computed with the cloud says of files gone on without.
fn note(db: &Path) -> Option<String> {
    let source = crate::of_spec::open_whole(&db.display().to_string()).unwrap();
    source.missing()
}

/// Files lost for good are gone on without only when someone says so, of the
/// files named, and not while their import may still run. The cloud is then
/// computed with, and says by name what is missing: after another import,
/// after one of these files that stops with an error, moved into another
/// coordinate system; until they are imported.
#[test]
fn lost_files_are_gone_on_without_by_name_until_they_are_in() {
    let dir = folder("lost");
    let db = dir.join("p.ohl");
    let tiles = ["a.las", "b.las", "c.las"].map(|n| dir.join(n));
    tile(&dir, "a.las", &field(0.0, 40, 400.0));
    tile(&dir, "b.las", &field(100.0, 40, 400.0));
    let mut store = Store::open(&db).unwrap();
    import(&mut store, &tiles[..1], Overlap::AddAll, |_, _, _| {}).unwrap();
    // The table as it was made on its first day.
    store
        .conn
        .execute_batch("ALTER TABLE pointcloud_importing DROP COLUMN given_up")
        .unwrap();
    let cloud = store.cloud(Some("c")).unwrap();
    let e = store.go_on_without(&cloud, &[]).unwrap_err().to_string();
    assert!(e.contains("no file of an import"), "{e}");
    let lost = [name(&tiles[1]), name(&tiles[2])];
    store.begin_import(&cloud, &lost).unwrap();
    // Their import may still run.
    let e = store.go_on_without(&cloud, &lost).unwrap_err().to_string();
    assert!(e.contains("may still be under way"), "{e}");
    let old = "UPDATE pointcloud_importing SET began = datetime('now', '-4 hours')";
    store.conn.execute_batch(old).unwrap();
    // Not the files shown.
    let e = store.go_on_without(&cloud, &lost[..1]).unwrap_err();
    assert!(e.to_string().contains("other files are missing now"), "{e}");
    assert_eq!(left(&store), lost);
    store.go_on_without(&cloud, &lost).unwrap();
    assert!(left(&store).is_empty());
    let mark = store.mark(&cloud).unwrap();
    assert_eq!((&mark.without[..], mark.cut_off), (&lost[..], false));
    let said = note(&db).unwrap();
    for words in [
        "NOT ALL CHECKED, NOT ON THE SAFE SIDE",
        "b.las, c.las",
        "Safe: ",
    ] {
        assert!(said.contains(words), "{said}");
    }
    assert!(is_note(&said));
    // A file written from it is opened without that note: a text beside it.
    let out = dir.join("out.laz");
    let text = beside(&out);
    let beside_it = store.said_beside(&cloud, &out).unwrap().unwrap();
    assert!(beside_it.starts_with(&said) && beside_it.contains("out.laz.NOT-ALL-POINTS.txt"));
    let held = std::fs::read_to_string(&text).unwrap();
    assert!(held.starts_with("NOT ALL POINTS ARE IN out.laz"), "{held}");
    assert!(lost.iter().all(|f| held.contains(f)), "{held}");
    // Another import, and one of these files that stops with an error.
    let d = tile(&dir, "d.las", &field(200.0, 10, 400.0));
    import(&mut store, &[d], Overlap::AddAll, |_, _, _| {}).unwrap();
    assert_eq!(note(&db).as_ref(), Some(&said));
    import(&mut store, &tiles[2..], Overlap::AddAll, |_, _, _| {}).unwrap_err();
    assert_eq!(note(&db).as_ref(), Some(&said));
    // Moved: its copy is without them too.
    let shift = |p: &mut [[f64; 3]]| {
        p.iter_mut().for_each(|p| p[0] += 1000.0);
        Ok(())
    };
    let cloud = store.cloud(Some("c")).unwrap();
    store
        .reproject_cloud(&cloud, "EPSG:2056", &shift, &Budget::new(), |_, _| {})
        .unwrap();
    assert_eq!(note(&db).as_ref(), Some(&said));
    // One is found again.
    import(&mut store, &tiles[1..2], Overlap::AddAll, |_, _, _| {}).unwrap();
    let said = note(&db).unwrap();
    assert!(
        said.contains(": c.las.") && !said.contains("b.las"),
        "{said}"
    );
    tile(&dir, "c.las", &field(300.0, 10, 400.0));
    import(&mut store, &tiles[2..], Overlap::AddAll, |_, _, _| {}).unwrap();
    assert_eq!(note(&db), None);
    // The text goes with the next file written there; another's is left.
    let cloud = store.cloud(Some("c")).unwrap();
    assert!(text.is_file());
    assert_eq!(store.said_beside(&cloud, &out), Ok(None));
    assert!(!text.exists());
    std::fs::write(&text, "mine").unwrap();
    assert_eq!(store.said_beside(&cloud, &out), Ok(None));
    assert!(text.is_file());
}

/// Importing files again that were missing ends the wait for those that came
/// in only, where it stops with an error.
#[test]
fn an_import_again_that_stops_leaves_the_files_still_missing() {
    let dir = folder("again");
    let mut store = Store::open(&dir.join("p.ohl")).unwrap();
    let a = tile(&dir, "a.las", &field(0.0, 10, 400.0));
    import(
        &mut store,
        std::slice::from_ref(&a),
        Overlap::AddAll,
        |_, _, _| {},
    )
    .unwrap();
    let cloud = store.cloud(Some("c")).unwrap();
    let gone = dir.join("gone.las");
    store
        .begin_import(&cloud, &[name(&a), name(&gone)])
        .unwrap();
    let both = [a, gone.clone()];
    import(&mut store, &both, Overlap::SkipDuplicates, |_, _, _| {}).unwrap_err();
    assert_eq!(left(&store), [name(&gone)]);
    import(&mut store, &both[1..], Overlap::AddAll, |_, _, _| {}).unwrap_err();
    assert_eq!(left(&store), [name(&gone)]);
}

/// A file is the same one through a link to its folder.
#[cfg(unix)]
#[test]
fn a_file_is_known_again_through_a_linked_folder() {
    let (dir, link) = (folder("linked"), folder("linked-from").join("link"));
    std::os::unix::fs::symlink(&dir, &link).unwrap();
    let mut store = Store::open(&dir.join("p.ohl")).unwrap();
    let a = tile(&dir, "a.las", &field(0.0, 10, 400.0));
    let add = Overlap::AddAll;
    import(&mut store, std::slice::from_ref(&a), add, |_, _, _| {}).unwrap();
    let cloud = store.cloud(Some("c")).unwrap();
    tile(&dir, "b.las", &field(100.0, 10, 400.0));
    // (The path as the first builds kept it: as it was given.)
    store
        .begin_import(&cloud, &[link.join("b.las").display().to_string()])
        .unwrap();
    assert_eq!(left(&store).len(), 1);
    import(&mut store, &[dir.join("b.las")], add, |_, _, _| {}).unwrap();
    assert!(left(&store).is_empty());
}

/// A reader never sees a part of one file: looked at as fast as it can while
/// they are written, the cloud holds whole files.
#[test]
fn no_part_of_a_file_is_ever_seen() {
    let dir = folder("whole");
    let db = dir.join("p.ohl");
    let tiles: Vec<PathBuf> = (0..4)
        .map(|k| {
            tile(
                &dir,
                &format!("{k}.las"),
                &field(f64::from(k) * 50.0, 150, 400.0),
            )
        })
        .collect();
    let mut store = Store::open(&db).unwrap();
    import(&mut store, &tiles[..1], Overlap::AddAll, |_, _, _| {}).unwrap();
    let done = AtomicBool::new(false);
    let seen = std::thread::scope(|s| {
        let read = s.spawn(|| {
            let other = Store::open(&db).unwrap();
            let c = other.cloud(Some("c")).unwrap();
            let mut seen = std::collections::BTreeSet::new();
            while !done.load(Ordering::Relaxed) {
                let mut n = 0u64;
                let mut one = |_: f64, _: f64, z: f64, _: u8| {
                    assert_eq!(z, 400.0);
                    n += 1;
                };
                other
                    .visit(&c, None, None, &Budget::new(), &mut one)
                    .unwrap();
                seen.insert(n);
            }
            seen
        });
        import(&mut store, &tiles[1..], Overlap::AddAll, |_, _, _| {}).unwrap();
        done.store(true, Ordering::Relaxed);
        read.join().unwrap()
    });
    assert!(!seen.is_empty());
    assert!(seen.iter().all(|n| n % 22_500 == 0 && *n > 0), "{seen:?}");
}

/// The points read in one go are all of the moment it began, whatever is
/// written meanwhile: files imported, the lowest point of a block lowered
/// (its other points are stored above it: before 2026-12-28 they were read
/// 5 m too low, without a word).
#[test]
fn one_reading_is_of_one_moment() {
    let dir = folder("moment");
    let db = dir.join("p.ohl");
    let b = tile(&dir, "b.las", &field(0.0, 100, 390.0));
    let mut store = Store::open(&db).unwrap();
    let points = field(0.0, 100, 400.0);
    store
        .import_points("c", "", None, 32.0, 0.001, points, &Budget::new())
        .unwrap();
    let cloud = store.cloud(Some("c")).unwrap();
    let corridor = Corridor::new(&[vec![[0.0, 50.0], [100.0, 50.0]]], 200.0);
    type Reading<'a> = &'a dyn Fn(&Store, &mut dyn FnMut(f64, f64, f64, u8)) -> bool;
    let budget = Budget::new();
    let of = ([-1.0, -1.0], [101.0, 101.0]);
    let readings: [(&str, Reading<'_>); 4] = [
        ("all", &|s, v| {
            s.visit(&cloud, None, None, &budget, v).is_ok()
        }),
        ("area", &|s, v| {
            s.visit(&cloud, Some(&corridor), None, &budget, v).is_ok()
        }),
        ("box", &|s, v| {
            s.visit_rect(&cloud, of.0, of.1, None, &budget, v).is_ok()
        }),
        ("share", &|s, v| {
            s.visit_share(&cloud, &corridor, 100_000, &budget, v)
                .is_ok()
        }),
    ];
    let mut lowest = 400.0;
    for (what, read) in readings {
        let (mut n, mut wrote) = (0u64, false);
        let mut heights = std::collections::BTreeSet::new();
        let ok = read(&store, &mut |_, _, z, _| {
            if !wrote {
                wrote = true;
                // One point of every block, another connection writing.
                let mut other = Store::open(&db).unwrap();
                let changes: Vec<PointChange> = (0..16)
                    .map(|k| {
                        let at = [f64::from(k / 4) * 32.0, f64::from(k % 4) * 32.0, lowest];
                        let (from, i) = other.find_point("c", at, None, 0.01).unwrap().unwrap();
                        let mut to = from;
                        to.xyz[2] -= 5_000;
                        PointChange {
                            from,
                            from_index: Some(i),
                            to,
                            to_index: None,
                        }
                    })
                    .collect();
                other.change_points("c", &changes).unwrap();
            }
            n += 1;
            heights.insert((z * 1000.0).round() as i64);
        });
        assert!(ok, "{what}");
        assert_eq!(n, 10_000, "{what}");
        // (16 points are 5 m lower after each reading.)
        let want = if lowest == 400.0 { 1 } else { 2 };
        assert_eq!(heights.len(), want, "{what}: {heights:?}");
        assert_eq!(heights.first(), Some(&((lowest * 1000.0) as i64)), "{what}");
        lowest -= 5.0;
    }
    // Files imported meanwhile: none of their points.
    let (mut n, mut wrote) = (0u64, false);
    let read = |_: f64, _: f64, _: f64, _: u8| {
        if !wrote {
            wrote = true;
            let mut other = Store::open(&db).unwrap();
            import(
                &mut other,
                std::slice::from_ref(&b),
                Overlap::AddAll,
                |_, _, _| {},
            )
            .unwrap();
        }
        n += 1;
    };
    let mut read = read;
    store.visit(&cloud, None, None, &budget, &mut read).unwrap();
    assert_eq!(n, 10_000);
    assert_eq!(count(&store), 20_000);
}

/// The squares a ground is made of, listed before a change: a block written
/// since is refused, never read at the height it had.
#[test]
fn a_square_changed_since_it_was_listed_is_refused() {
    let dir = folder("square");
    let db = dir.join("p.ohl");
    let mut store = Store::open(&db).unwrap();
    let points = field(0.0, 30, 400.0);
    store
        .import_points("c", "", None, 32.0, 0.001, points, &Budget::new())
        .unwrap();
    let cloud = store.cloud(Some("c")).unwrap();
    let area = Corridor::new(&[vec![[0.0, 15.0], [30.0, 15.0]]], 50.0);
    let all = crate::squares::StoredSquares::new(&store, &cloud, &area, &[2]);
    let all = all.unwrap().unwrap();
    use crate::squares::BySquare;
    let at = all.squares()[0];
    let mut n = 0;
    let mut reader = all.reader().unwrap();
    reader
        .points(at, &mut |_, _, z| n += u32::from(z == 400.0))
        .unwrap();
    assert_eq!(n, 900);
    let (from, i) = (store
        .find_point("c", [0.0, 0.0, 400.0], None, 0.01)
        .unwrap())
    .unwrap();
    let mut to = from;
    to.xyz[2] -= 5_000;
    let change = PointChange {
        from,
        from_index: Some(i),
        to,
        to_index: None,
    };
    store.change_points("c", &[change]).unwrap();
    let e = reader
        .points(at, &mut |_, _, z| assert_eq!(z, 400.0))
        .unwrap_err();
    assert!(e.contains("changed while"), "{e}");
}

/// What computes with the points is refused where an import began, or
/// ended, between two of its readings.
#[test]
fn nothing_is_computed_with_points_of_two_moments() {
    let dir = folder("moments");
    let db = dir.join("p.ohl");
    let tiles = [
        tile(&dir, "a.las", &field(0.0, 40, 400.0)),
        tile(&dir, "b.las", &field(100.0, 40, 400.0)),
        tile(&dir, "c.las", &field(200.0, 40, 400.0)),
    ];
    let mut store = Store::open(&db).unwrap();
    import(&mut store, &tiles[..1], Overlap::AddAll, |_, _, _| {}).unwrap();
    let spec = db.display().to_string();
    let source = crate::of_spec::open_whole(&spec).unwrap();
    let held = crate::of_spec::Held::of(Some(&spec)).unwrap();
    let area = Corridor::new(&[vec![[0.0, 20.0], [300.0, 20.0]]], 100.0);
    let budget = Budget::new();
    let read = || -> Result<u32, String> {
        let mut n = 0;
        source.visit(None, None, &budget, &mut |_, _, _, _| n += 1)?;
        source.gaps(&area, &[], &budget)?;
        source.by_square(&area, &[2])?;
        source.visit_share(&area, 10_000, &budget, &mut |_, _, _, _| {})?;
        source.visit_sample(1.0, &[], &budget, &mut |_, _, _, _| {})?;
        held.still().map(|()| n)
    };
    assert_eq!(read(), Ok(1600));
    let mut during = Vec::new();
    import(&mut store, &tiles[1..], Overlap::AddAll, |k, _, _| {
        if k == 0 {
            during.push(read().unwrap_err());
            during.push(held.still().unwrap_err());
            during.push(source.gaps(&area, &[], &budget).err().unwrap());
        }
    })
    .unwrap();
    assert_eq!(during.len(), 3);
    assert!(during.iter().all(|e| e.contains("c.las")), "{during:?}");
    let e = read().unwrap_err();
    assert!(e.contains("run again"), "{e}");
    assert!(held.still().unwrap_err().contains("run again"));
}
