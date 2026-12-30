// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! A project file opened to read its points only ([`Store::open_read_only`],
//! 2026-12-30): the points are those of the usual opening, nothing of the file
//! is written, and one that changes while it is read is refused.

use ohl_core::budget::Budget;
use ohl_lidar::{Corridor, LidarPoint};

use super::*;

fn field(x: f64) -> Vec<LidarPoint> {
    let at = |k: u32| LidarPoint {
        x: x + f64::from(k / 60),
        y: f64::from(k % 60),
        z: 400.0 + f64::from(k % 7),
        class: if k.is_multiple_of(3) { 5 } else { 2 },
        intensity: 0,
        return_number: 1,
        number_of_returns: 1,
    };
    (0..3600).map(at).collect()
}

fn add(store: &mut Store, x: f64) {
    let points = field(x);
    let b = Budget::new();
    (store.import_points("c", "", None, 32.0, 0.001, points, &b)).unwrap();
}

/// A closed project file with a cloud, in a folder of its own.
fn project(name: &str) -> PathBuf {
    let dir = crate::temp_dirs::removed_at_end(
        std::env::temp_dir().join(format!("ohl-points-ro-{name}-{}", std::process::id())),
    );
    std::fs::remove_dir_all(&dir).ok();
    std::fs::create_dir_all(&dir).unwrap();
    let db = dir.join("p ro%1.ohl");
    add(&mut Store::open(&db).unwrap(), 0.0);
    db
}

/// The file's bytes, the time of its last change and what lies beside it.
fn as_it_is(db: &Path) -> (Vec<u8>, FileNow, usize) {
    let beside = std::fs::read_dir(db.parent().unwrap()).unwrap().count();
    (std::fs::read(db).unwrap(), FileNow::of(db).unwrap(), beside)
}

fn points(source: &CloudSource) -> Result<Vec<[f64; 4]>, String> {
    let mut all = Vec::new();
    source.visit(None, None, &Budget::new(), &mut |x, y, z, c| {
        all.push([x, y, z, f64::from(c)]);
    })?;
    Ok(all)
}

#[test]
fn the_points_are_read_and_the_file_stays_as_it_is() {
    let db = project("same");
    let usual = CloudSource::open_whole(&db, None).unwrap();
    let all = points(&usual).unwrap();
    assert_eq!(all.len(), 3600);
    drop(usual);
    let before = as_it_is(&db);
    {
        let own = CloudSource::open_whole_read_only(&db, None).unwrap();
        assert_eq!(points(&own).unwrap(), all);
        // By its squares too, whose digests are worked out and not kept.
        let area = Corridor::new(&[vec![[0.0, 30.0], [60.0, 30.0]]], 100.0);
        let squares = own.by_square(&area, &[2]).unwrap().unwrap();
        let mut reader = squares.reader().unwrap();
        let mut n = 0;
        for s in squares.squares() {
            reader.digest(s).unwrap();
            reader.points(s, &mut |_, _, _| n += 1).unwrap();
        }
        assert_eq!(n, 2400);
        // What writes is refused.
        assert!(own.store().is_read_only());
        let e = own
            .store()
            .add_notes(own.cloud(), &["x".into()])
            .unwrap_err();
        assert!(e.to_string().contains("readonly"), "{e}");
        assert!(as_it_is(&db) == before, "while it is open");
    }
    assert_eq!(
        crate::of_spec::withheld_of(&db.display().to_string()),
        Ok(Vec::new())
    );
    assert!(as_it_is(&db) == before);
}

/// A file of an earlier build, without tables made since: read, not upgraded;
/// one without any cloud says so.
#[test]
fn a_table_the_file_does_not_have_is_empty() {
    let db = project("earlier");
    let all = points(&CloudSource::open_whole(&db, None).unwrap()).unwrap();
    {
        let conn = ohl_project_file::open(&db).unwrap();
        conn.execute_batch(
            "DROP TABLE pointcloud_lod; DROP TABLE pointcloud_source;
             DROP INDEX IF EXISTS pointcloud_block_place;",
        )
        .unwrap();
    }
    let before = as_it_is(&db);
    let own = CloudSource::open_whole_read_only(&db, Some("c")).unwrap();
    assert_eq!(points(&own).unwrap(), all);
    let whole = Budget::new();
    let sample = own
        .visit_sample(0.1, &[], &whole, &mut |_, _, _, _| ())
        .unwrap();
    assert!(sample.points_visited > 0);
    drop(own);
    assert!(as_it_is(&db) == before);

    let none = db.with_file_name("none.ohl");
    drop(ohl_project_file::open(&none).unwrap());
    let e = CloudSource::open_whole_read_only(&none, None)
        .err()
        .unwrap();
    assert!(e.contains("the project has no point cloud"), "{e}");
    let e = Store::open_read_only(&db.with_file_name("gone.ohl"))
        .err()
        .unwrap();
    assert!(e.to_string().contains("gone.ohl"), "{e}");
    assert!(!db.with_file_name("gone.ohl").exists());
}

/// Written by another program between two readings, or during one: refused,
/// never a part of before with a part of after.
#[test]
fn a_file_changed_while_it_is_read_is_refused() {
    let db = project("changed");
    let own = CloudSource::open_whole_read_only(&db, None).unwrap();
    points(&own).unwrap();
    add(&mut Store::open(&db).unwrap(), 100.0);
    let e = points(&own).unwrap_err();
    assert!(e.starts_with("NOT CHECKED"), "{e}");

    // Anything written, once it is in the file: it cannot be told what.
    let own = CloudSource::open_whole_read_only(&db, None).unwrap();
    let mut once = Some(());
    let e = own
        .visit(None, None, &Budget::new(), &mut |_, _, _, _| {
            if once.take().is_some() {
                let store = Store::open(&db).unwrap();
                let cloud = store.cloud(None).unwrap();
                store.add_notes(&cloud, &["seen".into()]).unwrap();
            }
        })
        .unwrap_err();
    assert!(e.contains("was changed by another program"), "{e}");
}

/// Beside a program that has it open a reading is of one moment, whatever is
/// written; an import is refused as ever.
#[test]
fn beside_its_writer_only_other_points_are_refused() {
    let db = project("beside");
    let mut writer = Store::open(&db).unwrap();
    let cloud = writer.cloud(None).unwrap();
    writer.add_notes(&cloud, &["open".into()]).unwrap();
    let own = CloudSource::open_whole_read_only(&db, None).unwrap();
    let all = points(&own).unwrap();
    writer.add_notes(&cloud, &["more".into()]).unwrap();
    let into_the_file = "PRAGMA wal_checkpoint(FULL)";
    (writer.conn.query_row(into_the_file, [], |_| Ok(()))).unwrap();
    assert_eq!(points(&own).unwrap(), all);
    add(&mut writer, 100.0);
    let e = points(&own).unwrap_err();
    assert!(e.contains("points were imported or changed"), "{e}");
}
