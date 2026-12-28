// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! **Tiles of servers' backgrounds kept on this computer** (roadmap O50),
//! so that what was looked at before is not sent again.
//!
//! - **By place, never a key.** A tile is kept for a server, a user of it, a
//!   set and a place, with the digest of its bytes. The program goes on
//!   asking the server for every place, naming the digest: only the server
//!   says who sees what. Its "none" deletes the tile here and the finer
//!   ones below it: whoever may not see a square sees no part of it. What
//!   deletes says whether it is done: with another program holding the
//!   file, or a full disk, the caller tries again and hands nothing of it
//!   out meanwhile.
//! - **One set of a kind.** Told of another, the one before is let go
//!   ([`TileCache::set`]); told of none, it is kept and not handed out
//!   without the server ([`TileCache::untold`]).
//! - **Checked when read.** Bytes that do not have their digest are deleted
//!   and not handed out.
//! - **A limit.** Over it, the tiles used least recently go, a few at a time
//!   ([`TileCache::make_room`]). Nothing is added where the disk has less
//!   than [`crate::room::RESERVE`] left.
//! - **Never in the way.** Without a folder, or with a file that cannot be
//!   used, every question answers "nothing kept" ([`TileCache::state`] says
//!   why). A damaged file, or one that is not ours, is put aside and a new
//!   one made. Several programs may use it at once.
//!
//! Its folder is the user's alone. Nothing of it goes into a project, an
//! export or a package.

use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use rusqlite::{
    Connection, ErrorCode, OptionalExtension, Transaction, TransactionBehavior, params,
};

/// The cache's file in its folder. Its number is the format's: a program
/// with another format has a file of its own.
pub const FILE: &str = "tiles-1.db";

/// What a file put aside is called.
pub const ASIDE: &str = "tiles-1.aside";

/// What tells our files from other SQLite files: "OHLT".
const APPLICATION: i32 = 0x4F48_4C54;

const SCHEMA: &str = "
    CREATE TABLE IF NOT EXISTS owner (
        id INTEGER PRIMARY KEY, server TEXT NOT NULL, user TEXT NOT NULL,
        UNIQUE (server, user));
    -- (A set's number is never given again: a tile still on its way for one
    -- deleted must not land in another's.)
    CREATE TABLE IF NOT EXISTS tile_set (
        id INTEGER PRIMARY KEY AUTOINCREMENT, owner INTEGER NOT NULL, kind TEXT NOT NULL,
        name TEXT NOT NULL, grid TEXT NOT NULL, told INTEGER NOT NULL,
        UNIQUE (owner, kind, name));
    CREATE TABLE IF NOT EXISTS tile (
        id INTEGER PRIMARY KEY, in_set INTEGER NOT NULL,
        level INTEGER NOT NULL, x INTEGER NOT NULL, y INTEGER NOT NULL,
        digest TEXT NOT NULL, used INTEGER NOT NULL, data BLOB NOT NULL,
        UNIQUE (in_set, level, x, y));
    CREATE INDEX IF NOT EXISTS tile_used ON tile (used);
    -- Sets let go whose tiles are still to be deleted.
    CREATE TABLE IF NOT EXISTS gone (in_set INTEGER PRIMARY KEY);
    CREATE TABLE IF NOT EXISTS export (
        revision TEXT PRIMARY KEY, owner INTEGER NOT NULL,
        x0 REAL NOT NULL, y0 REAL NOT NULL, x1 REAL NOT NULL, y1 REAL NOT NULL);";

/// Tiles deleted in one step of [`TileCache::make_room`].
const STEP: i64 = 64;

/// Pages given back to the disk in one step.
const PAGES: i64 = 512;

/// A tile's time of use is written again after this.
const USED_AGAIN: i64 = 3600;

/// The disk's room is looked at once for so many tiles kept.
const LOOK: u32 = 64;

/// Whose tiles: a server and a user of it.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Owner {
    /// What tells the server from every other: its certificate's digest.
    pub server: String,
    /// The user's name there.
    pub user: String,
}

/// A set of tiles kept: its number in the file.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct SetId(i64);

/// A tile's place in its set: level, column, row.
pub type Place = (i8, i32, i32);

/// Lowest and highest (x, y).
pub type Area = ([f64; 2], [f64; 2]);

/// The tiles kept in a folder.
pub struct TileCache {
    dir: PathBuf,
    db: Option<Connection>,
    limit: u64,
    kept: u32,
    /// Why nothing is kept, if so.
    why: Option<String>,
    /// That is of a change or a question that did not go, and over with the
    /// next that does.
    passing: bool,
    /// A new file took the place of the one before.
    renewed: bool,
    /// The last change found no room on the disk.
    full: bool,
}

impl std::fmt::Debug for TileCache {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("TileCache")
            .field("limit", &self.limit)
            .field("why", &self.why)
            .finish_non_exhaustive()
    }
}

/// SHA-256 of `bytes`, hexadecimal: as a server tells it.
pub fn digest(bytes: &[u8]) -> String {
    use sha2::Digest;
    ohl_core::text::hex(&sha2::Sha256::digest(bytes))
}

fn now() -> i64 {
    let t = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH);
    t.map_or(0, |d| d.as_secs() as i64)
}

/// The folder made and the file in it, both the user's alone.
fn own(dir: &Path, file: &Path) -> std::io::Result<()> {
    let mut d = std::fs::DirBuilder::new();
    d.recursive(true);
    let mut f = std::fs::OpenOptions::new();
    f.write(true).create(true).truncate(false);
    #[cfg(unix)]
    {
        use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
        d.mode(0o700);
        f.mode(0o600);
    }
    d.create(dir)?;
    #[cfg(unix)]
    std::fs::set_permissions(dir, std::os::unix::fs::PermissionsExt::from_mode(0o700))?;
    f.open(file)?;
    #[cfg(unix)]
    std::fs::set_permissions(file, std::os::unix::fs::PermissionsExt::from_mode(0o600))?;
    Ok(())
}

/// What a file is, by its first bytes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum What {
    /// There is none, or an empty one.
    None,
    /// One of ours.
    Ours,
    /// Something else, or ours and damaged at its start.
    Other,
}

fn what_is(file: &Path) -> What {
    use std::io::Read;
    let mut head = Vec::new();
    match std::fs::File::open(file) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return What::None,
        Err(_) => return What::Other,
        Ok(f) => {
            if f.take(100).read_to_end(&mut head).is_err() {
                return What::Other;
            }
        }
    }
    if head.is_empty() {
        return What::None;
    }
    let ours = head.len() == 100
        && head.starts_with(b"SQLite format 3\0")
        && head[68..72] == APPLICATION.to_be_bytes();
    if ours { What::Ours } else { What::Other }
}

/// `file` and what SQLite keeps beside it.
fn with_its_logs(file: &Path) -> [PathBuf; 3] {
    ["", "-wal", "-shm"].map(|end| {
        let mut name = file.as_os_str().to_owned();
        name.push(end);
        PathBuf::from(name)
    })
}

fn connect(file: &Path) -> rusqlite::Result<Connection> {
    let mut db = Connection::open(file)?;
    db.busy_timeout(Duration::from_secs(2))?;
    // (Before the first table: the file can then be made smaller.)
    db.execute_batch("PRAGMA auto_vacuum = INCREMENTAL;")?;
    let t = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
    t.execute_batch(SCHEMA)?;
    t.pragma_update(None, "application_id", APPLICATION)?;
    t.commit()?;
    db.execute_batch(
        "PRAGMA journal_mode = WAL; PRAGMA synchronous = NORMAL;
         PRAGMA journal_size_limit = 16777216; PRAGMA secure_delete = FAST;",
    )?;
    Ok(db)
}

fn damaged(e: &rusqlite::Error) -> bool {
    matches!(
        e.sqlite_error_code(),
        Some(ErrorCode::DatabaseCorrupt | ErrorCode::NotADatabase)
    )
}

/// `e` as it is said in Settings.
fn words(e: &rusqlite::Error) -> String {
    match e.sqlite_error_code() {
        Some(ErrorCode::DatabaseBusy | ErrorCode::DatabaseLocked) => {
            "another program holds the file".into()
        }
        Some(ErrorCode::DiskFull) => "the disk is full".into(),
        _ => e.to_string(),
    }
}

/// What the tiles kept in folder `dir` take on the disk, bytes, with what
/// was put aside.
pub fn on_disk(dir: &Path) -> u64 {
    [FILE, ASIDE]
        .into_iter()
        .flat_map(|f| with_its_logs(&dir.join(f)))
        .filter_map(|f| std::fs::metadata(f).ok())
        .map(|m| m.len())
        .sum()
}

impl TileCache {
    /// The cache in folder `dir`, holding `limit` bytes at most. Never an
    /// error: see [`Self::state`].
    pub fn open(dir: &Path, limit: u64) -> Self {
        let mut me = Self {
            dir: dir.to_owned(),
            db: None,
            limit,
            kept: 0,
            why: None,
            passing: false,
            renewed: false,
            full: false,
        };
        // What was put aside before, if ours: what it held is here again or
        // was not needed.
        let aside = me.aside();
        me.connect();
        if me.db.is_some() && what_is(&aside) == What::Ours && !me.just_put_aside(&aside) {
            me.remove(&aside);
        }
        me
    }

    /// One that keeps nothing, saying `why`.
    pub fn none(why: &str) -> Self {
        Self {
            dir: PathBuf::new(),
            db: None,
            limit: 0,
            kept: 0,
            why: Some(why.to_owned()),
            passing: false,
            renewed: false,
            full: false,
        }
    }

    /// Its file.
    pub fn file(&self) -> PathBuf {
        self.dir.join(FILE)
    }

    fn aside(&self) -> PathBuf {
        self.dir.join(ASIDE)
    }

    /// Whether the file aside was put there by this start.
    fn just_put_aside(&self, aside: &Path) -> bool {
        self.why.is_some() && aside.exists()
    }

    fn remove(&self, file: &Path) {
        for f in with_its_logs(file) {
            let _ = std::fs::remove_file(f);
        }
    }

    fn connect(&mut self) {
        self.why = None;
        self.passing = false;
        let file = self.file();
        if what_is(&file) == What::Other {
            self.put_aside();
        }
        for again in [true, false] {
            let made = own(&self.dir, &file).map_err(|e| e.to_string());
            match made.map(|()| connect(&file)) {
                Ok(Ok(db)) => {
                    self.db = Some(db);
                    return;
                }
                Ok(Err(e)) if again && damaged(&e) => self.put_aside(),
                Ok(Err(e)) => {
                    self.why = Some(words(&e));
                    return;
                }
                Err(e) => {
                    self.why = Some(e);
                    return;
                }
            }
        }
    }

    /// The file moved out of the way, over one moved there before.
    fn put_aside(&mut self) {
        self.db = None;
        self.renewed = true;
        let (file, aside) = (self.file(), self.aside());
        self.remove(&aside);
        for (from, to) in with_its_logs(&file).iter().zip(with_its_logs(&aside)) {
            let _ = std::fs::rename(from, to);
        }
        self.why =
            Some("the file was damaged or not ours: it was put aside, a new one made".into());
    }

    /// Runs `f`; on a damaged file, that one is put aside and `f` has
    /// nothing. Any other error (busy, a full disk): nothing either, and the
    /// cache goes on.
    fn run<T: Default>(&mut self, f: impl FnOnce(&Connection) -> rusqlite::Result<T>) -> T {
        let Some(db) = &self.db else {
            return T::default();
        };
        match f(db) {
            Ok(v) => {
                if std::mem::take(&mut self.passing) {
                    self.why = None;
                }
                v
            }
            Err(e) => {
                if damaged(&e) {
                    self.put_aside();
                    let why = self.why.take();
                    self.connect();
                    self.why = self.why.take().or(why);
                } else {
                    self.full = e.sqlite_error_code() == Some(ErrorCode::DiskFull);
                    self.why = Some(words(&e));
                    self.passing = true;
                }
                T::default()
            }
        }
    }

    /// Runs `f` as one change of the file: all of it, or nothing. Whether
    /// it is done; not where the file cannot be opened or written now. One
    /// that has no file has nothing to change.
    fn change(&mut self, f: impl FnOnce(&Connection) -> rusqlite::Result<()>) -> bool {
        self.reopen();
        self.nowhere()
            || self.run(|db| {
                let t = Transaction::new_unchecked(db, TransactionBehavior::Immediate)?;
                f(&t)?;
                // (Not committed: undone when `t` goes, never left open.)
                t.commit().map(|()| true)
            })
    }

    /// Whether it is one that keeps nothing ([`Self::none`]).
    pub fn nowhere(&self) -> bool {
        self.dir.as_os_str().is_empty()
    }

    /// Whether a new file took the place of the one before since this was
    /// last asked: the sets known are none of its.
    pub fn renewed(&mut self) -> bool {
        std::mem::take(&mut self.renewed)
    }

    /// Opens the file again where that did not go before (another program
    /// held it).
    fn reopen(&mut self) {
        if self.db.is_none() && !self.nowhere() {
            self.connect();
        }
    }

    /// Whether it keeps tiles, and what there is to say of it.
    pub fn state(&self) -> (bool, Option<&str>) {
        (self.db.is_some(), self.why.as_deref())
    }

    /// Its files' size on the disk, bytes, with what was put aside.
    pub fn on_disk(&self) -> u64 {
        on_disk(&self.dir)
    }

    /// Holds `limit` bytes at most from now on ([`Self::make_room`]).
    pub fn set_limit(&mut self, limit: u64) {
        self.limit = limit;
    }

    /// The set `name` of `kind` of `owner`, as told now; `grid` describes it
    /// (a text of the caller's). It takes the place of another of the kind:
    /// nobody can be asked about that one's tiles any more. They are not
    /// handed out from now on, and deleted by [`Self::make_room`]. None: not
    /// done, and to be tried again.
    pub fn set(&mut self, owner: &Owner, kind: &str, name: &str, grid: &str) -> Option<SetId> {
        let mut id = None;
        self.change(|db| {
            db.execute(
                "INSERT OR IGNORE INTO owner (server, user) VALUES (?1, ?2)",
                params![owner.server, owner.user],
            )?;
            let others = "(SELECT id FROM tile_set WHERE kind = ?3 AND name <> ?4 AND owner =
                 (SELECT id FROM owner WHERE server = ?1 AND user = ?2))";
            let of = params![owner.server, owner.user, kind, name];
            db.execute(
                &format!("INSERT OR IGNORE INTO gone SELECT * FROM {others}"),
                of,
            )?;
            db.execute(&format!("DELETE FROM tile_set WHERE id IN {others}"), of)?;
            id = db
                .query_row(
                    "INSERT INTO tile_set (owner, kind, name, grid, told)
                 SELECT id, ?3, ?4, ?5, ?6 FROM owner WHERE server = ?1 AND user = ?2
                 ON CONFLICT (owner, kind, name) DO UPDATE
                 SET grid = excluded.grid, told = excluded.told
                 RETURNING id",
                    params![owner.server, owner.user, kind, name, grid, now()],
                    |r| r.get(0),
                )
                .optional()?;
            Ok(())
        })
        .then_some(id)?
        .map(SetId)
    }

    /// The server has no set of `kind` for `owner` now: what is kept stays
    /// for when it has it again, and is not handed out without the server
    /// ([`Self::of_export`]). Whether that is done.
    pub fn untold(&mut self, owner: &Owner, kind: &str) -> bool {
        self.change(|db| {
            db.execute(
                "UPDATE tile_set SET told = 0 WHERE kind = ?3 AND owner =
                 (SELECT id FROM owner WHERE server = ?1 AND user = ?2)",
                params![owner.server, owner.user, kind],
            )
            .map(|_| ())
        })
    }

    /// The places finer than `level` tiles of `set` are kept at.
    pub fn finer_than(&mut self, set: SetId, level: i8) -> Vec<Place> {
        self.run(|db| {
            let mut s =
                db.prepare("SELECT level, x, y FROM tile WHERE in_set = ?1 AND level < ?2")?;
            let rows = s.query_map(params![set.0, level], |r| {
                Ok((r.get(0)?, r.get(1)?, r.get(2)?))
            })?;
            rows.collect()
        })
    }

    /// The areas of `owner`'s exports noted.
    pub fn areas(&mut self, owner: &Owner) -> Vec<Area> {
        self.run(|db| {
            let mut s = db.prepare(
                "SELECT x0, y0, x1, y1 FROM export WHERE owner =
                 (SELECT id FROM owner WHERE server = ?1 AND user = ?2)",
            )?;
            let rows = s.query_map(params![owner.server, owner.user], |r| {
                Ok(([r.get(0)?, r.get(1)?], [r.get(2)?, r.get(3)?]))
            })?;
            rows.collect()
        })
    }

    /// The digest of the tile kept at `place`, if one is.
    pub fn digest_at(&mut self, set: SetId, place: Place) -> Option<String> {
        self.run(|db| {
            db.prepare_cached(
                "SELECT digest FROM tile WHERE in_set = ?1 AND level = ?2 AND x = ?3 AND y = ?4",
            )?
            .query_row(params![set.0, place.0, place.1, place.2], |r| r.get(0))
            .optional()
        })
    }

    /// The tile kept at `place` with its digest: checked, and deleted where
    /// its bytes are not those of the digest.
    pub fn read(&mut self, set: SetId, place: Place) -> Option<(String, Vec<u8>)> {
        let found: Option<(i64, String, i64, Vec<u8>)> = self.run(|db| {
            db.prepare_cached(
                "SELECT id, digest, used, data FROM tile
                 WHERE in_set = ?1 AND level = ?2 AND x = ?3 AND y = ?4",
            )?
            .query_row(params![set.0, place.0, place.1, place.2], |r| {
                Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?))
            })
            .optional()
        });
        let (id, kept, used, data) = found?;
        if digest(&data) != kept {
            self.run(|db| db.execute("DELETE FROM tile WHERE id = ?1", [id]));
            return None;
        }
        let now = now();
        if now - used > USED_AGAIN {
            self.run(|db| {
                db.prepare_cached("UPDATE tile SET used = ?2 WHERE id = ?1")?
                    .execute([id, now])
            });
        }
        Some((kept, data))
    }

    /// Keeps `data`, whose digest is `digest`, at `place`.
    pub fn keep(&mut self, set: SetId, place: Place, digest: &str, data: &[u8]) {
        if self.kept.is_multiple_of(LOOK) {
            let free = crate::room::free(&self.dir);
            let little = free.is_some_and(|f| !crate::room::fits(f, 0));
            let said = "no more tiles are kept: the disk has less than 5 GB left";
            if little {
                self.why = Some(said.into());
                self.passing = false;
                return;
            }
            if self.why.as_deref() == Some(said) {
                self.why = None;
            }
        }
        self.kept = self.kept.wrapping_add(1);
        self.run(|db| {
            db.prepare_cached(
                "INSERT INTO tile (in_set, level, x, y, digest, used, data)
                 SELECT ?1, ?2, ?3, ?4, ?5, ?6, ?7
                 WHERE EXISTS (SELECT 1 FROM tile_set WHERE id = ?1)
                 ON CONFLICT (in_set, level, x, y) DO UPDATE
                 SET digest = excluded.digest, used = excluded.used, data = excluded.data",
            )?
            .execute(params![
                set.0,
                place.0,
                place.1,
                place.2,
                digest,
                now(),
                data
            ])
        });
    }

    /// Nothing is kept at `places` and below them any more: the server has no
    /// such tiles, or the user may not see them. Whether that is done.
    pub fn delete(&mut self, set: SetId, places: &[Place]) -> bool {
        self.change(|db| {
            let finest: Option<i8> = db
                .prepare_cached("SELECT min(level) FROM tile WHERE in_set = ?1")?
                .query_row([set.0], |r| r.get(0))?;
            let Some(finest) = finest else {
                return Ok(());
            };
            for &(level, x, y) in places {
                for l in finest.min(level)..=level {
                    // (x and y of the children at level l: 2^down of them.)
                    let down = u32::from(level.abs_diff(l)).min(31);
                    let from = |v: i32| i64::from(v) << down;
                    let to = |v: i32| (i64::from(v) + 1) << down;
                    db.prepare_cached(
                        "DELETE FROM tile WHERE in_set = ?1 AND level = ?2
                         AND x >= ?3 AND x < ?4 AND y >= ?5 AND y < ?6",
                    )?
                    .execute(params![
                        set.0,
                        l,
                        from(x),
                        to(x),
                        from(y),
                        to(y)
                    ])?;
                }
            }
            Ok(())
        })
    }

    /// Everything of `owner` deleted: they may not join the server any more.
    /// Whether that is done.
    pub fn forget(&mut self, owner: &Owner) -> bool {
        self.change(|db| {
            let id: Option<i64> = db
                .query_row(
                    "SELECT id FROM owner WHERE server = ?1 AND user = ?2",
                    params![owner.server, owner.user],
                    |r| r.get(0),
                )
                .optional()?;
            let Some(id) = id else {
                return Ok(());
            };
            db.execute(
                "DELETE FROM tile WHERE in_set IN (SELECT id FROM tile_set WHERE owner = ?1)",
                [id],
            )?;
            db.execute("DELETE FROM tile_set WHERE owner = ?1", [id])?;
            db.execute("DELETE FROM export WHERE owner = ?1", [id])?;
            db.execute("DELETE FROM owner WHERE id = ?1", [id])?;
            Ok(())
        })
    }

    /// Everything deleted, the file given back to the disk, and what was put
    /// aside. Whether that is done.
    pub fn empty(&mut self) -> bool {
        if self.nowhere() {
            return true;
        }
        let aside = self.aside();
        self.remove(&aside);
        let done = self.change(|db| {
            db.execute_batch(
                "DELETE FROM tile; DELETE FROM tile_set; DELETE FROM gone;
                 DELETE FROM export; DELETE FROM owner;",
            )
        });
        if !done && std::mem::take(&mut self.full) {
            // (No room even to write down what goes.)
            return self.anew();
        }
        self.run(|db| {
            // (A row a page given back.)
            let mut s = db.prepare("PRAGMA incremental_vacuum")?;
            let mut rows = s.query([])?;
            while rows.next()?.is_some() {}
            db.query_row("PRAGMA wal_checkpoint(TRUNCATE)", [], |_| Ok(()))
        });
        done
    }

    /// The file itself deleted, an empty one made. Whether there is one.
    fn anew(&mut self) -> bool {
        self.db = None;
        let file = self.file();
        self.remove(&file);
        self.connect();
        self.renewed = true;
        self.db.is_some()
    }

    /// `owner` exported the working set whose export's own revision is
    /// `revision`: inside `area` their tiles may be drawn without the
    /// server. Whether that is noted.
    pub fn exported(&mut self, revision: &str, owner: &Owner, area: Area) -> bool {
        self.change(|db| {
            db.execute(
                "INSERT OR IGNORE INTO owner (server, user) VALUES (?1, ?2)",
                params![owner.server, owner.user],
            )?;
            db.execute(
                "INSERT OR REPLACE INTO export (revision, owner, x0, y0, x1, y1)
                 SELECT ?1, id, ?4, ?5, ?6, ?7 FROM owner WHERE server = ?2 AND user = ?3",
                params![
                    revision,
                    owner.server,
                    owner.user,
                    area.0[0],
                    area.0[1],
                    area.1[0],
                    area.1[1]
                ],
            )
            .map(|_| ())
        })
    }

    /// The area of the export `revision` and the sets last told to who made
    /// it, one of each kind, with their grids.
    pub fn of_export(&mut self, revision: &str) -> Option<(Area, Vec<(SetId, String)>)> {
        self.reopen();
        let found: Option<(i64, Area)> = self.run(|db| {
            db.query_row(
                "SELECT owner, x0, y0, x1, y1 FROM export WHERE revision = ?1",
                [revision],
                |r| {
                    let area = ([r.get(1)?, r.get(2)?], [r.get(3)?, r.get(4)?]);
                    Ok((r.get(0)?, area))
                },
            )
            .optional()
        });
        let (owner, area) = found?;
        let sets = self.run(|db| {
            // (Of several of a kind, the last told: a bare column beside
            // max() is of its row.)
            let mut s = db.prepare(
                "SELECT id, grid, max(told * 1000000 + id) FROM tile_set
                 WHERE owner = ?1 AND told > 0 GROUP BY kind",
            )?;
            let rows = s.query_map([owner], |r| Ok((SetId(r.get(0)?), r.get(1)?)))?;
            rows.collect()
        });
        Some((area, sets))
    }

    /// Whether the last thing asked did not go for a reason that passes
    /// (another program holds the file, a full disk): to be tried again.
    pub fn put_off(&self) -> bool {
        self.passing
    }

    /// One small step: tiles of a set let go deleted, then towards the
    /// limit; whether there is more to do. Not done now, but to be tried
    /// again: [`Self::put_off`].
    pub fn make_room(&mut self) -> bool {
        let limit = self.limit;
        self.run(|db| {
            let gone: Option<i64> = db
                .query_row("SELECT in_set FROM gone LIMIT 1", [], |r| r.get(0))
                .optional()?;
            if let Some(set) = gone {
                let n = db.execute(
                    "DELETE FROM tile WHERE id IN
                     (SELECT id FROM tile WHERE in_set = ?1 LIMIT ?2)",
                    [set, 4 * STEP],
                )?;
                if n == 0 {
                    db.execute("DELETE FROM gone WHERE in_set = ?1", [set])?;
                }
                return Ok(true);
            }
            let of = |what: &str| -> rusqlite::Result<u64> {
                let n: i64 = db.query_row(&format!("PRAGMA {what}"), [], |r| r.get(0))?;
                Ok(n.max(0) as u64)
            };
            let page = of("page_size")?;
            let (pages, free) = (of("page_count")?, of("freelist_count")?);
            if pages.saturating_sub(free) * page > limit {
                let gone = db.execute(
                    "DELETE FROM tile WHERE id IN (SELECT id FROM tile ORDER BY used LIMIT ?1)",
                    [STEP],
                )?;
                return Ok(gone > 0);
            }
            if pages * page > limit && free > 0 {
                let mut s = db.prepare(&format!("PRAGMA incremental_vacuum({PAGES})"))?;
                let mut rows = s.query([])?;
                while rows.next()?.is_some() {}
                return Ok(true);
            }
            Ok(false)
        })
    }
}

#[cfg(test)]
#[path = "cache_tests.rs"]
mod tests;
