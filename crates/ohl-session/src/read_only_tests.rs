// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! [`Session::open_read_only`] (decided 2026-11-15): commands that only
//! compute leave the project file as it is — its bytes, its modification
//! time, no `-wal` or `-shm` beside it.

use super::*;
use std::path::PathBuf;

fn example() -> Line {
    Line::load(
        &Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../examples/synthetic-line/synthetic-line.ohl.json"),
    )
    .unwrap()
}

/// A closed project file holding the example line, in a folder of its own.
fn closed_project(name: &str) -> PathBuf {
    let dir = crate::temp_dirs::removed_at_end(
        std::env::temp_dir().join(format!("ohl-session-ro-{}-{name}", std::process::id())),
    );
    std::fs::remove_dir_all(&dir).ok();
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("p ro#1.ohl");
    let mut s = Session::open(&path).unwrap();
    s.import(&example(), "ana").unwrap();
    drop(s);
    path
}

fn sidecars(path: &Path) -> Vec<String> {
    ["-wal", "-shm", "-journal"]
        .iter()
        .filter(|s| {
            let mut p = path.as_os_str().to_owned();
            p.push(s);
            Path::new(&p).exists()
        })
        .map(|s| (*s).to_owned())
        .collect()
}

#[test]
fn reading_leaves_the_file_unchanged() {
    let path = closed_project("unchanged");
    assert!(sidecars(&path).is_empty(), "{:?}", sidecars(&path));
    let bytes = std::fs::read(&path).unwrap();
    let modified = std::fs::metadata(&path).unwrap().modified().unwrap();
    {
        let s = Session::open_read_only(&path).unwrap();
        assert_eq!(s.export(), example());
        assert!(s.has_line());
        // While it is open: nothing beside the file either.
        assert!(sidecars(&path).is_empty(), "{:?}", sidecars(&path));
    }
    assert_eq!(std::fs::read(&path).unwrap(), bytes);
    assert_eq!(
        std::fs::metadata(&path).unwrap().modified().unwrap(),
        modified
    );
    assert!(sidecars(&path).is_empty(), "{:?}", sidecars(&path));
}

#[test]
fn a_command_that_writes_is_refused() {
    let path = closed_project("refused");
    let bytes = std::fs::read(&path).unwrap();
    let mut s = Session::open_read_only(&path).unwrap();
    let p = s.line().structure("T6").unwrap().position;
    let moved = s.apply(
        "ana",
        Command::MoveStructure {
            id: "T6".into(),
            position: [p[0] + 5.0, p[1], p[2]],
        },
    );
    let e = moved.expect_err("written on a read-only session");
    assert!(e.to_string().contains("readonly"), "{e}");
    drop(s);
    assert_eq!(std::fs::read(&path).unwrap(), bytes);
}

#[test]
fn a_file_to_upgrade_is_read_through_a_copy_in_memory() {
    let path = closed_project("upgrade");
    // As an older build left it: no head of the version control, which
    // opening writes.
    {
        let c = Connection::open(&path).unwrap();
        c.execute("DELETE FROM ols_meta WHERE key = 'vc_head'", [])
            .unwrap();
        c.execute_batch("PRAGMA wal_checkpoint(TRUNCATE);").unwrap();
    }
    assert!(sidecars(&path).is_empty(), "{:?}", sidecars(&path));
    let bytes = std::fs::read(&path).unwrap();
    let s = Session::open_read_only(&path).unwrap();
    assert_eq!(s.export(), example());
    drop(s);
    assert_eq!(std::fs::read(&path).unwrap(), bytes);
    assert!(sidecars(&path).is_empty(), "{:?}", sidecars(&path));
    // The writing open upgrades it as before.
    drop(Session::open(&path).unwrap());
    let c = Connection::open(&path).unwrap();
    let head: String = c
        .query_row(
            "SELECT value FROM ols_meta WHERE key = 'vc_head'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(head, "branch:main");
}

/// A file of an earlier build with LiDAR: everything but its points is copied
/// into memory to be brought up to date (2026-12-30; before, all of it), nor
/// the tiles of its background images (2027-01-01). Its clouds are known, and
/// what needs their points says why it cannot have them, never that there are
/// none.
#[test]
fn a_file_to_upgrade_is_copied_without_its_points() {
    let path = closed_project("points");
    let at = |k: u32| ohl_lidar::LidarPoint {
        x: f64::from(k % 400),
        y: f64::from(k / 400),
        z: 500.0,
        class: 2,
        intensity: 0,
        return_number: 1,
        number_of_returns: 1,
    };
    {
        let mut store = ohl_pointcloud::Store::open(&path).unwrap();
        let points = (0..200_000).map(at);
        let budget = ohl_core::budget::Budget::new();
        (store.import_points("scan", "", None, 64.0, 0.001, points, &budget)).unwrap();
        let cloud = store.cloud(None).unwrap();
        store.add_notes(&cloud, &["seen".into()]).unwrap();
    }
    {
        let mut s = Session::open(&path).unwrap();
        s.commit("ana", "all").unwrap();
    }
    // (As `ohl-background` makes them.)
    let image = "CREATE TABLE background_image (id INTEGER PRIMARY KEY, name TEXT NOT NULL);
         CREATE TABLE background_tile (
             image INTEGER NOT NULL REFERENCES background_image(id) ON DELETE CASCADE,
             tx INTEGER NOT NULL, data BLOB NOT NULL, PRIMARY KEY (image, tx));
         INSERT INTO background_image VALUES (7, 'photo');
         INSERT INTO background_tile VALUES (7, 0, zeroblob(3000000));";
    (Connection::open(&path).unwrap())
        .execute_batch(image)
        .unwrap();
    // Two of its indexes and every table, row by row.
    let rows = |c: &Connection, name: &str| -> Vec<String> {
        let mut stmt = c.prepare(&format!("SELECT * FROM \"{name}\"")).unwrap();
        let n = stmt.column_count();
        let row = |r: &rusqlite::Row<'_>| -> rusqlite::Result<String> {
            (0..n)
                .map(|k| Ok(format!("{:?}|", r.get_ref(k)?)))
                .collect()
        };
        (stmt.query_map([], row).unwrap())
            .collect::<Result<_, _>>()
            .unwrap()
    };
    let names = |c: &Connection| -> Vec<String> {
        let all = "SELECT name FROM sqlite_master WHERE sql IS NOT NULL ORDER BY name";
        let mut stmt = c.prepare(all).unwrap();
        let of = stmt.query_map([], |r| r.get(0)).unwrap();
        of.collect::<Result<_, _>>().unwrap()
    };
    let file = Connection::open(&path).unwrap();
    let copy = SqliteStore::copy_in_memory(&path).unwrap();
    let copied = names(&copy);
    let left: Vec<String> = (names(&file).into_iter())
        .filter(|n| !copied.contains(n))
        .collect();
    assert!(left.contains(&"pointcloud_block".to_owned()), "{left:?}");
    assert!(
        (left.iter()).all(|n| n.starts_with("pointcloud_") || n == "background_tile"),
        "{left:?}"
    );
    assert!(left.contains(&"background_tile".to_owned()), "{left:?}");
    for name in [
        "pointcloud",
        "pointcloud_source",
        "pointcloud_note",
        "background_image",
    ] {
        assert!(copied.contains(&name.to_owned()), "{copied:?}");
    }
    let tables = |n: &&String| {
        let is = "SELECT 1 FROM sqlite_master WHERE type = 'table' AND name = ?1";
        file.prepare(is).unwrap().exists([n]).unwrap()
    };
    for name in copied.iter().filter(tables) {
        assert_eq!(rows(&copy, name), rows(&file, name), "{name}");
    }
    let size = |c: &Connection| -> i64 {
        let of = |what: &str| c.query_row(what, [], |r| r.get::<_, i64>(0)).unwrap();
        of("PRAGMA page_count") * of("PRAGMA page_size")
    };
    assert!(
        size(&copy) * 2 < size(&file),
        "{} of {}",
        size(&copy),
        size(&file)
    );
    drop((copy, file));

    // As an older build left it.
    let c = Connection::open(&path).unwrap();
    c.execute("DELETE FROM ols_meta WHERE key = 'vc_head'", [])
        .unwrap();
    c.execute_batch("PRAGMA wal_checkpoint(TRUNCATE);").unwrap();
    drop(c);
    let bytes = std::fs::read(&path).unwrap();
    let mut s = Session::open_read_only(&path).unwrap();
    assert_eq!(s.export(), example());
    assert!(
        s.points_state().contains("scan:200000"),
        "{}",
        s.points_state()
    );
    let point = ohl_pointcloud::edit::StoredPoint {
        xyz: [1000, 0, 500_000],
        class: 2,
        intensity: 0,
        returns: 0x11,
        withheld: false,
    };
    let withhold = Command::ChangePoints {
        cloud: "scan".into(),
        points: vec![crate::points::PointChange::withhold(&point, None)],
    };
    let e = s.apply("ana", withhold).unwrap_err();
    assert!(e.to_string().contains("of an earlier build"), "{e}");
    drop(s);
    assert!(std::fs::read(&path).unwrap() == bytes);
    assert!(sidecars(&path).is_empty(), "{:?}", sidecars(&path));
}

#[test]
fn a_file_open_elsewhere_is_read_beside_its_writer() {
    let path = closed_project("beside");
    // The desktop application has it open (its write-ahead log beside it)
    // and has just written.
    let mut writer = Session::open(&path).unwrap();
    let p = writer.line().structure("T6").unwrap().position;
    writer
        .apply(
            "ana",
            Command::MoveStructure {
                id: "T6".into(),
                position: [p[0] + 5.0, p[1], p[2]],
            },
        )
        .unwrap();
    let s = Session::open_read_only(&path).unwrap();
    assert_eq!(s.line().structure("T6").unwrap().position[0], p[0] + 5.0);
}

#[test]
fn a_missing_file_is_not_made() {
    let dir = crate::temp_dirs::removed_at_end(
        std::env::temp_dir().join(format!("ohl-session-ro-{}-missing", std::process::id())),
    );
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("none.ohl");
    std::fs::remove_file(&path).ok();
    let e = Session::open_read_only(&path).expect_err("no file");
    assert!(e.to_string().contains("no such project file"), "{e}");
    assert!(!path.exists());
}

/// A project file is tables, whoever it comes from (2026-12-24): one that
/// defines something that computes when read is not opened, however it is
/// opened, and what this build does not know is left alone.
#[test]
fn a_file_that_computes_when_read_is_not_opened() {
    let path = closed_project("computes");
    let run = |sql: &str| {
        Connection::open(&path).unwrap().execute_batch(sql).unwrap();
    };
    let refused = |named: &str| {
        let started = std::time::Instant::now();
        for e in [
            Session::open_read_only(&path).err().unwrap().to_string(),
            Session::open(&path).err().unwrap().to_string(),
        ] {
            assert!(e.contains(named) && e.contains("not opened"), "{e}");
        }
        assert!(started.elapsed().as_secs() < 10, "{:?}", started.elapsed());
    };
    // Its objects as a view that never ends.
    run("ALTER TABLE model_object RENAME TO kept;
         CREATE VIEW model_object AS WITH RECURSIVE n(i) AS
             (SELECT 1 UNION ALL SELECT i + 1 FROM n)
             SELECT 'main' AS line, 'structure' AS kind, 'T' || i AS id, i AS ord,
                    1 AS version, '{}' AS json, 0 AS gone FROM n;");
    refused("view \"model_object\"");
    run(
        "DROP VIEW model_object; ALTER TABLE kept RENAME TO model_object;
         CREATE TRIGGER t AFTER UPDATE ON ols_meta BEGIN DELETE FROM oplog; END;",
    );
    refused("trigger \"t\"");
    run(
        "DROP TRIGGER t; CREATE TABLE of_a_later_version (id INTEGER PRIMARY KEY, a TEXT);
         INSERT INTO of_a_later_version (a) VALUES ('kept');",
    );
    assert_eq!(Session::open_read_only(&path).unwrap().export(), example());
    drop(Session::open(&path).unwrap());
    let kept: String = Connection::open(&path)
        .unwrap()
        .query_row("SELECT a FROM of_a_later_version", [], |r| r.get(0))
        .unwrap();
    assert_eq!(kept, "kept");
}

/// A revision's text that would become far larger than what is kept of it
/// is refused, not unpacked.
#[test]
fn a_revision_that_swells_is_not_read() {
    let path = closed_project("swells");
    {
        let mut s = Session::open(&path).unwrap();
        s.commit("ana", "all").unwrap();
    }
    let packed = zstd::encode_all(vec![b' '; 64 << 20].as_slice(), 3).unwrap();
    assert!(packed.len() < 60_000);
    Connection::open(&path)
        .unwrap()
        .execute("UPDATE vc_blob SET data = ?1", [packed])
        .unwrap();
    let s = Session::open_read_only(&path).unwrap();
    let head = s.branch_revision(crate::versions::MAIN).unwrap().unwrap();
    let e = s.revision_state(&head).err().unwrap().to_string();
    assert!(e.contains("not read"), "{e}");
}
