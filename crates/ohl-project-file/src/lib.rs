// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! How a project file (`.ohl`, SQLite) is opened, whoever it comes from.
//!
//! Three crates keep their tables in the project file and open it
//! themselves: `ohl-session` (the model), `ohl-pointcloud` and
//! `ohl-background` (images, drawings, the height model). Each opens it
//! through this crate, so the same is checked whichever comes first:
//!
//! - the connection's settings ([`settings`]);
//! - what the file defines ([`check`]): a project file holds tables and
//!   indexes, and nothing that computes when it is read;
//! - how much a compressed value may become ([`unpack`]).
//!
//! **Tables this build does not know** (a later version's, another
//! program's) are left alone: a plain table does nothing by itself, it is
//! never read, and a file must not lose what another program keeps in it.
//! What *does* do something by itself is refused, whoever made it: views,
//! virtual tables, generated columns, and every trigger but those of
//! [`TRIGGERS`].

use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use rusqlite::{Connection, OpenFlags};

/// The triggers a project file may have, by name with their text (white
/// space aside): those of the blocks' digests (`ohl-pointcloud`,
/// `squares::BLOCK_DIGESTS`), which forget a digest when its block is
/// written, by any build. A new one is added here, or no build opens the
/// files that have it.
pub const TRIGGERS: [(&str, &str); 3] = [
    (
        "pointcloud_digest_inserted",
        "CREATE TRIGGER pointcloud_digest_inserted AFTER INSERT ON pointcloud_block \
         BEGIN DELETE FROM pointcloud_digest WHERE block = NEW.id; END",
    ),
    (
        "pointcloud_digest_written",
        "CREATE TRIGGER pointcloud_digest_written AFTER UPDATE OF id, xyz ON pointcloud_block \
         BEGIN DELETE FROM pointcloud_digest WHERE block IN (OLD.id, NEW.id); END",
    ),
    (
        "pointcloud_digest_deleted",
        "CREATE TRIGGER pointcloud_digest_deleted AFTER DELETE ON pointcloud_block \
         BEGIN DELETE FROM pointcloud_digest WHERE block = OLD.id; END",
    ),
];

/// The tables that hold the pictures of a project's backgrounds and the
/// heights of its height model, tile by tile (`ohl-background`, whatever
/// build made the file): with the LiDAR points nearly all of a large
/// project. A copy of the model leaves them out; their lists are in others.
pub const TILE_TABLES: [&str; 4] = [
    "background_tile",
    "height_tile",
    "height_tile_import",
    "photo_tile",
];

/// How long a connection waits for another program writing the file.
const WAIT: Duration = Duration::from_secs(10);

/// Settings of every connection to a project file: what the file defines
/// runs no function marked unsafe for schemas (`trusted_schema` off), its
/// views are not read, and nothing writes to the schema's own table
/// (defensive mode).
pub fn settings(conn: &Connection) -> rusqlite::Result<()> {
    use rusqlite::config::DbConfig;
    conn.set_db_config(DbConfig::SQLITE_DBCONFIG_TRUSTED_SCHEMA, false)?;
    conn.set_db_config(DbConfig::SQLITE_DBCONFIG_DEFENSIVE, true)?;
    conn.set_db_config(DbConfig::SQLITE_DBCONFIG_ENABLE_VIEW, false)?;
    Ok(())
}

/// Refuses a file that defines something that computes when it is read or
/// written: a view, a virtual table, a generated column, a trigger other
/// than [`TRIGGERS`]. No version of OpenOHL made one.
///
/// Reads the file's list of tables only (some thirty rows, well under a
/// millisecond), whatever the file's size.
pub fn check(conn: &Connection) -> Result<(), String> {
    let sql = |e: rusqlite::Error| e.to_string();
    let refused = |what: String| {
        Err(format!(
            "the file defines {what}: a project file holds tables only, so it is not opened. \
             Ask who sent it for the project saved by OpenOHL"
        ))
    };
    let mut others = conn
        .prepare(
            "SELECT type, name, coalesce(sql, '') FROM sqlite_master
             WHERE type NOT IN ('table', 'index')
                OR (type = 'table' AND coalesce(rootpage, 0) = 0)",
        )
        .map_err(sql)?;
    let mut rows = others.query([]).map_err(sql)?;
    while let Some(r) = rows.next().map_err(sql)? {
        let (kind, name, text): (String, String, String) = (
            r.get(0).map_err(sql)?,
            r.get(1).map_err(sql)?,
            r.get(2).map_err(sql)?,
        );
        let name = shown(&name);
        match kind.as_str() {
            "trigger" if known_trigger(&text) => {}
            "table" => return refused(format!("the virtual table \"{name}\"")),
            kind => return refused(format!("the {} \"{name}\"", shown(kind))),
        }
    }
    drop(rows);
    let generated: Option<(String, String)> = conn
        .prepare(
            "SELECT m.name, x.name FROM sqlite_master AS m, pragma_table_xinfo(m.name) AS x
             WHERE m.type = 'table' AND x.hidden IN (2, 3) LIMIT 1",
        )
        .map_err(sql)?
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))
        .map_err(sql)?
        .next()
        .transpose()
        .map_err(sql)?;
    if let Some((table, column)) = generated {
        return refused(format!(
            "a computed column (\"{}\" of \"{}\")",
            shown(&column),
            shown(&table)
        ));
    }
    Ok(())
}

/// A name out of a file as a message shows it: one line, not too long.
fn shown(name: &str) -> String {
    name.chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .take(60)
        .collect()
}

/// Whether `text` defines one of [`TRIGGERS`], white space aside.
fn known_trigger(text: &str) -> bool {
    TRIGGERS
        .iter()
        .any(|(_, known)| known.split_whitespace().eq(text.split_whitespace()))
}

/// Makes a connection just opened one to a project file: [`settings`],
/// then [`check`].
pub fn take(conn: Connection) -> Result<Connection, String> {
    settings(&conn).map_err(|e| e.to_string())?;
    conn.busy_timeout(WAIT).map_err(|e| e.to_string())?;
    check(&conn)?;
    Ok(conn)
}

/// Opens the project file at `path` to write it (created if missing).
pub fn open(path: &Path) -> Result<Connection, String> {
    let at = |e: String| format!("{}: {e}", path.display());
    take(Connection::open(path).map_err(|e| at(e.to_string()))?).map_err(at)
}

/// Opens the existing project file at `path` to read it only, beside a
/// program that may be writing it.
pub fn open_beside(path: &Path) -> Result<Connection, String> {
    let at = |e: String| format!("{}: {e}", path.display());
    let conn = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY)
        .map_err(|e| at(e.to_string()))?;
    take(conn).map_err(at)
}

/// Opens the existing project file at `path` to read it only: as
/// immutable when no program has it open (no `-wal` beside it, so none is
/// made), else beside the program writing it.
pub fn open_read_only(path: &Path) -> Result<Connection, String> {
    open_as_it_is(path).map(|(conn, _)| conn)
}

/// [`open_read_only`], and whether it is read as immutable: what another
/// program writes from then on is then neither seen nor kept apart, so a long
/// reading must look whether the file changed.
pub fn open_as_it_is(path: &Path) -> Result<(Connection, bool), String> {
    let at = |e: String| format!("{}: {e}", path.display());
    let mut wal = path.as_os_str().to_owned();
    wal.push("-wal");
    let immutable = !Path::new(&wal).exists();
    let flags = OpenFlags::SQLITE_OPEN_READ_ONLY
        | OpenFlags::SQLITE_OPEN_URI
        | OpenFlags::SQLITE_OPEN_NO_MUTEX;
    let conn = Connection::open_with_flags(read_only_uri(path, immutable), flags)
        .map_err(|e| at(e.to_string()))?;
    Ok((take(conn).map_err(at)?, immutable))
}

/// Makes the `tables` (name, columns) that the file of `conn` does not have
/// empty ones in this connection's memory, so that a file of an earlier
/// build, opened to read it only, is read as one that keeps nothing there.
pub fn empty_where_missing(conn: &Connection, tables: &[(&str, &str)]) -> rusqlite::Result<()> {
    conn.execute_batch("PRAGMA temp_store = MEMORY;")?;
    for (name, columns) in tables {
        let has = conn
            .prepare_cached("SELECT 1 FROM main.sqlite_master WHERE type = 'table' AND name = ?1")?
            .exists([name])?;
        if !has {
            conn.execute_batch(&format!("CREATE TEMP TABLE {name} ({columns});"))?;
        }
    }
    Ok(())
}

/// A file's size and the time it was changed last: whether one read as
/// immutable ([`open_as_it_is`]) is still what it was.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileNow {
    path: PathBuf,
    size: u64,
    changed: SystemTime,
}

impl FileNow {
    /// Of the file at `path`.
    pub fn of(path: &Path) -> Result<Self, String> {
        let at = |e: std::io::Error| format!("{}: {e}", path.display());
        let of = std::fs::metadata(path).map_err(at)?;
        Ok(Self {
            path: path.to_owned(),
            size: of.len(),
            changed: of.modified().map_err(at)?,
        })
    }

    /// The file.
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Whether the file is as it was. Cost: a look at its size and time.
    pub fn still(&self) -> Result<bool, String> {
        Ok(Self::of(&self.path)? == *self)
    }
}

/// The SQLite URI reading `path` read-only (`immutable`: as a file no
/// program changes meanwhile — no locks, no `-wal` or `-shm`): the
/// characters a URI path gives a meaning (`%`, `?`, `#`) and spaces
/// escaped, a Windows path's backslashes as slashes.
pub fn read_only_uri(path: &Path, immutable: bool) -> String {
    let text = path.to_string_lossy().replace('\\', "/");
    let mut escaped = String::new();
    for c in text.chars() {
        match c {
            '%' => escaped.push_str("%25"),
            '?' => escaped.push_str("%3f"),
            '#' => escaped.push_str("%23"),
            ' ' => escaped.push_str("%20"),
            c => escaped.push(c),
        }
    }
    // A drive letter (C:/…) after a slash, as SQLite wants it.
    if escaped.as_bytes().get(1) == Some(&b':') {
        escaped.insert(0, '/');
    }
    format!(
        "file:{escaped}?mode=ro{}",
        if immutable { "&immutable=1" } else { "" }
    )
}

/// What a text kept compressed (an object, a library file, a list of a
/// revision's objects, a drawing) may be at most, bytes (2 GiB).
pub const TEXT_BYTES: u64 = 2 << 30;

/// What a surface kept compressed may be at most, bytes (32 GiB: some
/// 700 million points with their triangles).
pub const SURFACE_BYTES: u64 = 32 << 30;

/// A value of up to this size is taken however small it was compressed,
/// bytes (16 MiB).
const SMALL: u64 = 16 << 20;

/// How many times its compressed size a larger value may be. What
/// projects hold comes to some 2 to 50 times.
const TIMES: u64 = 1000;

/// The bytes of `data`, compressed with zstd: refused, not cut, past
/// `most` bytes or past a thousand times its compressed size (16 MiB are
/// taken however small it was), and before more memory than that is taken.
pub fn unpack(data: &[u8], most: u64) -> Result<Vec<u8>, String> {
    use std::io::Read;
    let most = most.min((data.len() as u64).saturating_mul(TIMES).max(SMALL));
    let mut raw = Vec::new();
    zstd::Decoder::new(data)
        .map_err(|e| e.to_string())?
        .take(most + 1)
        .read_to_end(&mut raw)
        .map_err(|e| e.to_string())?;
    if raw.len() as u64 > most {
        return Err(format!(
            "a value of {} bytes becomes more than {most} bytes unpacked: not read",
            data.len()
        ));
    }
    Ok(raw)
}

/// The text of `data`, compressed with zstd ([`unpack`], [`TEXT_BYTES`]).
pub fn unpack_text(data: &[u8]) -> Result<String, String> {
    String::from_utf8(unpack(data, TEXT_BYTES)?).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn with(sql: &str) -> Result<(), String> {
        let conn = Connection::open_in_memory().unwrap();
        conn.execute_batch(sql).unwrap();
        take(conn).map(|_| ())
    }

    #[test]
    fn a_file_of_tables_opens_and_unknown_ones_are_left_alone() {
        with(
            "CREATE TABLE ols_meta (key TEXT PRIMARY KEY, value TEXT NOT NULL);
             CREATE TABLE made_by_a_later_version (id INTEGER PRIMARY KEY CHECK (id = 1), a, b);
             CREATE INDEX later ON made_by_a_later_version (a) WHERE b > 0;
             CREATE TABLE made_by_analyze (x); ANALYZE;",
        )
        .unwrap();
    }

    #[test]
    fn what_computes_when_read_is_refused_and_named() {
        let table =
            "CREATE TABLE t (a); CREATE TABLE pointcloud_block (id INTEGER PRIMARY KEY, xyz);
                     CREATE TABLE pointcloud_digest (block INTEGER PRIMARY KEY, sha);";
        for (sql, named) in [
            (
                "CREATE VIEW model_object AS SELECT 1 AS a",
                "view \"model_object\"",
            ),
            (
                "CREATE TRIGGER other AFTER INSERT ON t BEGIN DELETE FROM t; END",
                "trigger \"other\"",
            ),
            // Under a known name, but another text.
            (
                "CREATE TRIGGER pointcloud_digest_inserted AFTER INSERT ON pointcloud_block
                 BEGIN DELETE FROM pointcloud_block; END",
                "trigger \"pointcloud_digest_inserted\"",
            ),
            (
                "CREATE TABLE g (a, b AS (hex(a)))",
                "computed column (\"b\" of \"g\")",
            ),
            (
                "CREATE TABLE g (a, b AS (hex(a)) STORED)",
                "computed column (\"b\" of \"g\")",
            ),
            (
                "CREATE VIRTUAL TABLE v USING rtree(id, x0, x1)",
                "virtual table \"v\"",
            ),
        ] {
            let e = with(&format!("{table} {sql};")).unwrap_err();
            assert!(e.contains(named), "{sql}: {e}");
            assert!(e.contains("not opened"), "{e}");
        }
    }

    #[test]
    fn a_name_out_of_the_file_stays_one_short_line_of_the_message() {
        let e = with(&format!(
            "CREATE VIEW \"a\nb{}\" AS SELECT 1",
            "x".repeat(5000)
        ))
        .unwrap_err();
        assert!(!e.contains('\n') && e.len() < 400, "{e}");
    }

    #[test]
    fn a_value_far_larger_than_its_packed_size_is_refused_early() {
        // 1 GiB of zeros: some 30 kB packed.
        let mut enc = zstd::Encoder::new(Vec::new(), 1).unwrap();
        let zeros = vec![0u8; 1 << 20];
        for _ in 0..1024 {
            std::io::Write::write_all(&mut enc, &zeros).unwrap();
        }
        let packed = enc.finish().unwrap();
        assert!(packed.len() < 200_000, "{}", packed.len());
        let e = unpack(&packed, TEXT_BYTES).unwrap_err();
        assert!(e.contains("not read"), "{e}");
    }

    #[test]
    fn values_of_a_project_unpack_whole() {
        // Small and very regular, larger and as irregular as numbers are.
        let small = vec![b'a'; 10 << 20];
        let mut z = 1u64;
        let large: Vec<u8> = (0..20 << 20)
            .map(|_| {
                z = z.wrapping_mul(0x5851_F42D_4C95_7F2D).wrapping_add(1);
                b'0' + (z >> 60) as u8
            })
            .collect();
        for raw in [small, large] {
            let packed = zstd::encode_all(raw.as_slice(), 3).unwrap();
            assert!(unpack(&packed, TEXT_BYTES).unwrap() == raw);
            let e = unpack(&packed, raw.len() as u64 - 1).unwrap_err();
            assert!(e.contains("not read"), "{e}");
        }
        assert_eq!(
            unpack_text(&zstd::encode_all(&b"ab"[..], 3).unwrap()).unwrap(),
            "ab"
        );
    }
}
