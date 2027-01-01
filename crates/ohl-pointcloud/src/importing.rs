// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! An import under way, seen by every program that reads the project file
//! (2026-12-28).
//!
//! An import writes one file (tile) after another, each in a transaction of
//! its own: a reader sees each whole or not at all, but between two of them
//! a cloud with a part of its points. Which files are still to come is kept
//! in the optional table `pointcloud_importing`, written before the first
//! point (and before points are withheld for it), each file's row taken out
//! with its points. While a row is there, nothing is computed with the
//! cloud ([`Store::unfinished`], [`crate::of_spec::open_whole`]).
//!
//! An import that stops with an error says so itself and leaves no row; one
//! whose program ended leaves them until these files are imported, however
//! long that takes: the points missing stay missing, and another import does
//! not bring them, nor does one of these files that stops with an error.
//!
//! Files lost for good: the user can go on without them, by name
//! ([`Store::go_on_without`]). Their rows stay, marked: everything computed
//! with the cloud says that their points are missing ([`without_words`]),
//! until they are imported after all.

use rusqlite::{Connection, OptionalExtension, params};

use crate::{CloudInfo, Store, StoreError, err, writing};

/// Hours after its last sign of life ([`Store::still_under_way`]: it began,
/// a file went in) after which no import can still be under way: those of
/// the desktop application and of `ohl` stop after two hours of one file.
const LEFT_HOURS: u32 = 3;

/// What tells a cloud's points from those of another moment: another import
/// (ended, or a part of one) or a change of how many there are gives another.
/// (A point moved or given another class within its block does not.)
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Mark {
    /// Its points, the block written and the file imported last.
    of: [i64; 3],
    /// The files of an import that are not in yet.
    pub unfinished: Vec<String>,
    /// The files lost, gone on without ([`Store::go_on_without`]).
    pub without: Vec<String>,
    /// No import can be under way any more: its program ended before it did.
    pub cut_off: bool,
}

impl Mark {
    /// Refused where files of an import are not in yet.
    pub fn whole(&self) -> Result<(), String> {
        words(&self.unfinished).map_or(Ok(()), |w| Err(format!("NOT CHECKED: {w}")))
    }

    /// That the points of files gone on without are missing, for what is
    /// computed with the cloud (none: no file is).
    pub fn note(&self) -> Option<String> {
        without_note(&self.without)
    }

    /// Refused where the points `now` are others.
    pub fn same(&self, now: &Mark) -> Result<(), String> {
        now.whole()?;
        if self.of == now.of {
            return Ok(());
        }
        Err(
            "NOT CHECKED: points were imported or changed while they were being read, so a \
             part of them is of before and a part of after: run again"
                .into(),
        )
    }

    /// Whether files were imported between this mark and `now`.
    pub fn imported_since(&self, now: &Mark) -> bool {
        self.of[2] != now.of[2]
    }
}

fn has_table(conn: &Connection) -> Result<bool, StoreError> {
    let mut stmt = conn.prepare_cached(
        "SELECT 1 FROM sqlite_master WHERE type = 'table' AND name = 'pointcloud_importing'",
    )?;
    Ok(stmt.exists([])?)
}

/// Whether the table has the column `given_up` (not one of the first day,
/// before a file was gone on without).
fn has_given_up(conn: &Connection) -> Result<bool, StoreError> {
    let mut stmt = conn.prepare_cached(
        "SELECT 1 FROM pragma_table_info('pointcloud_importing') WHERE name = 'given_up'",
    )?;
    Ok(stmt.exists([])?)
}

/// A file of an import that is not in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Missing {
    path: String,
    /// When its import began; of an import's last file, when the one before
    /// went in ([`Store::still_under_way`]).
    began: String,
    /// Since when it is gone on without (none: it is waited for).
    given_up: Option<String>,
}

/// The files of imports into `cloud` that are not in, in their order.
fn missing(conn: &Connection, cloud: i64) -> Result<Vec<Missing>, StoreError> {
    if !has_table(conn)? {
        return Ok(Vec::new());
    }
    let mut stmt = conn.prepare_cached(match has_given_up(conn)? {
        true => {
            "SELECT path, began, given_up FROM pointcloud_importing WHERE cloud = ?1
             ORDER BY rowid"
        }
        false => {
            "SELECT path, began, NULL FROM pointcloud_importing WHERE cloud = ?1 ORDER BY rowid"
        }
    })?;
    let rows = stmt.query_map(params![cloud], |r| {
        Ok(Missing {
            path: r.get(0)?,
            began: r.get(1)?,
            given_up: r.get(2)?,
        })
    })?;
    Ok(rows.collect::<Result<_, _>>()?)
}

/// The paths of those of `files` waited for, and of those gone on without.
fn sorted(files: Vec<Missing>) -> (Vec<String>, Vec<String>) {
    let (without, waited): (Vec<_>, Vec<_>) = files.into_iter().partition(|f| f.given_up.is_some());
    let paths = |of: Vec<Missing>| of.into_iter().map(|f| f.path).collect();
    (paths(waited), paths(without))
}

/// Whether some of `files` are waited for, all of them of an import that
/// must have ended.
fn cut_off(conn: &Connection, files: &[Missing]) -> Result<bool, StoreError> {
    let waited = files.iter().filter(|f| f.given_up.is_none());
    let Some(last) = waited.map(|f| f.began.as_str()).max() else {
        return Ok(false);
    };
    let mut stmt = conn.prepare_cached("SELECT ?1 < datetime('now', ?2)")?;
    Ok(stmt.query_row(params![last, long_ago()], |r| r.get(0))?)
}

/// `LEFT_HOURS` ago, for SQLite.
fn long_ago() -> String {
    format!("-{LEFT_HOURS} hours")
}

/// The mark of the cloud with the row id `cloud`, all of one state of the
/// file. Cost: some look-ups in indexes, under a millisecond.
pub fn mark(conn: &Connection, cloud: i64) -> Result<Mark, StoreError> {
    let _one = one_state(conn)?;
    let last = |sql: &str| -> Result<i64, StoreError> {
        let mut stmt = conn.prepare_cached(sql)?;
        Ok(stmt
            .query_row(params![cloud], |r| r.get::<_, Option<i64>>(0))
            .optional()?
            .flatten()
            .unwrap_or(0))
    };
    let files = missing(conn, cloud)?;
    let cut_off = cut_off(conn, &files)?;
    let (unfinished, without) = sorted(files);
    Ok(Mark {
        of: [
            last("SELECT points FROM pointcloud WHERE id = ?1")?,
            // (Of every cloud: the last row at once.)
            last("SELECT id FROM pointcloud_block WHERE ?1 = ?1 ORDER BY id DESC LIMIT 1")?,
            last("SELECT MAX(rowid) FROM pointcloud_source WHERE cloud = ?1")?,
        ],
        unfinished,
        without,
        cut_off,
    })
}

/// Reads until it is dropped see one state of the file, whatever another
/// program or thread writes meanwhile. None: within a transaction already.
pub(crate) fn one_state(
    conn: &Connection,
) -> Result<Option<rusqlite::Transaction<'_>>, StoreError> {
    Ok(match conn.is_autocommit() {
        true => Some(conn.unchecked_transaction()?),
        false => None,
    })
}

/// Why nothing is computed with a cloud `files` of an import are not in yet
/// (none: they all are).
pub fn words(files: &[String]) -> Option<String> {
    let first = files.first()?;
    let more = match files.len() {
        1 => String::new(),
        n => format!(" and {} more file(s)", n - 1),
    };
    Some(format!(
        "the point cloud is not whole: {}{more} of an import not in yet. Their points would be \
         left out, which is unsafe where one is nearer to a wire, or the ground higher, than the \
         points there say. Wait until the import has ended; if its program was closed before, \
         import these files again (points already stored skipped), or, where they are lost for \
         good, go on without them (the status bar of OHL-Design, or `ohl pointcloud without`)",
        name(first)
    ))
}

/// Where the file `tile` is, there or not, by which it is known again when it
/// is imported from another folder of work or through a link to its folder.
pub(crate) fn place(tile: &std::path::Path) -> String {
    let at = std::path::absolute(tile).unwrap_or_else(|_| tile.to_owned());
    let folder = at.parent().filter(|_| !cfg!(windows));
    match (folder.map(std::path::Path::canonicalize), at.file_name()) {
        (Some(Ok(folder)), Some(name)) => folder.join(name).display().to_string(),
        _ => at.display().to_string(),
    }
}

/// The name of the file at `path`.
fn name(path: &str) -> String {
    let file = std::path::Path::new(path).file_name();
    file.map_or_else(|| path.to_owned(), |f| f.to_string_lossy().into_owned())
}

/// The files named in what is said of those gone on without; of more, how
/// many.
const NAMED: usize = 20;

/// As [`NAMED`], on a drawing.
const NAMED_SHORT: usize = 5;

/// The names of `files`, a comma between them.
pub fn names(files: &[String]) -> String {
    first_names(files, NAMED)
}

fn first_names(files: &[String], most: usize) -> String {
    let named: Vec<String> = files.iter().take(most).map(|f| name(f)).collect();
    match files.len().saturating_sub(most) {
        0 => named.join(", "),
        n => format!("{} and {n} more", named.join(", ")),
    }
}

/// What is left out where `files` are gone on without, why it can be unsafe
/// and what makes it safe; for a list of what was not checked (none: no file
/// is).
pub fn without_words(files: &[String]) -> Option<String> {
    (!files.is_empty()).then(|| {
        format!(
            "the LiDAR points of {} file(s) of an import cut off are missing: {}. Someone chose \
             to go on without them. Where one of their points is nearer to a wire, or their \
             ground higher, than what is there, it is not found. Safe: import these files, under \
             the folder and name they had",
            files.len(),
            names(files)
        )
    })
}

/// As [`without_words`], of the terrain surface `surface` built from the
/// points while those of `files` were missing (they are in now, but not in
/// the surface).
pub fn built_without_words(surface: &str, files: &[String]) -> Option<String> {
    (!files.is_empty()).then(|| {
        format!(
            "the LiDAR points of {} file(s) were missing when the terrain surface \"{surface}\" \
             was built from the point cloud: {}. Where their ground is higher than the surface, a \
             wire too near it is not found. Safe: build the surface from the points again, with \
             all files in",
            files.len(),
            names(files)
        )
    })
}

/// [`without_words`] for a drawing, short.
pub fn short_words(files: &[String]) -> Option<String> {
    (!files.is_empty()).then(|| {
        format!(
            "without the LiDAR points of {}",
            first_names(files, NAMED_SHORT)
        )
    })
}

/// [`built_without_words`] for a drawing, short.
pub fn built_short_words(surface: &str, files: &[String]) -> Option<String> {
    short_words(files).map(|w| format!("terrain surface \"{surface}\" {w}"))
}

/// The one line of a drawing for these [`short_words`] and
/// [`built_short_words`] (none: nothing is missing).
pub fn short_note(words: &[String]) -> Option<String> {
    (!words.is_empty()).then(|| format!("NOT ALL CHECKED: {}", words.join("; ")))
}

/// [`without_words`] or [`built_without_words`] as a note with a result.
pub fn as_note(words: &str) -> String {
    format!("{NOTE}{words}")
}

/// Whether `note` is one of [`as_note`].
pub fn is_note(note: &str) -> bool {
    note.strip_prefix(NOTE)
        .is_some_and(|w| w.starts_with("the LiDAR points of "))
}

/// How [`as_note`] begins.
const NOTE: &str = "NOT ALL CHECKED, NOT ON THE SAFE SIDE: ";

/// [`without_words`] as a note.
pub fn without_note(files: &[String]) -> Option<String> {
    without_words(files).map(|w| as_note(&w))
}

/// The text beside the point cloud file `out` written without the points of
/// files gone on without ([`Store::said_beside`]).
pub fn beside(out: &std::path::Path) -> std::path::PathBuf {
    let mut name = out.file_name().unwrap_or_default().to_os_string();
    name.push(".NOT-ALL-POINTS.txt");
    out.with_file_name(name)
}

/// How the text of [`beside`] begins: what tells it from a file of another
/// program.
const BESIDE: &str = "NOT ALL POINTS ARE IN ";

impl Store {
    /// Says beside `out`, a point cloud file just written from `cloud`, which
    /// files' points it is without ([`beside`]: a LAS, LAZ or COPC file has no
    /// field for it, and is opened later by someone who did not see the
    /// export). Where none is missing, the text an earlier export left there is
    /// taken away. The note for the one who exports (none: nothing is missing).
    pub fn said_beside(
        &self,
        cloud: &CloudInfo,
        out: &std::path::Path,
    ) -> Result<Option<String>, String> {
        let files = self.without(cloud).map_err(|e| e.to_string())?;
        let text = beside(out);
        let Some(words) = without_words(&files) else {
            let ours = std::fs::read(&text).is_ok_and(|t| t.starts_with(BESIDE.as_bytes()));
            if ours {
                std::fs::remove_file(&text)
                    .map_err(|e| format!("{}: no longer true: {e}", text.display()))?;
            }
            return Ok(None);
        };
        let name = out.file_name().unwrap_or_default().to_string_lossy();
        let all: String = files.iter().map(|f| format!("  {f}\n")).collect();
        let held = format!(
            "{BESIDE}{name}\n\nIt was written from the point cloud \"{}\" of an OpenOHL project: \
             {words}.\n\nThe files missing:\n{all}\nKeep this text with {name}: the file itself does \
             not say it.\n",
            cloud.name
        );
        std::fs::write(&text, held).map_err(|e| {
            format!(
                "{name} is written, without the points of {}; that could not be written beside \
                 it: {}: {e}",
                names(&files),
                text.display()
            )
        })?;
        Ok(Some(format!(
            "{}. Written beside the file too: {}",
            as_note(&words),
            text.display()
        )))
    }

    /// The files of an import into `cloud` that are not in yet: it is under
    /// way, in this program or another, or its program ended before it did.
    pub fn unfinished(&self, cloud: &CloudInfo) -> Result<Vec<String>, StoreError> {
        Ok(sorted(missing(&self.conn, cloud.id)?).0)
    }

    /// The files gone on without ([`Store::go_on_without`]).
    pub fn without(&self, cloud: &CloudInfo) -> Result<Vec<String>, StoreError> {
        Ok(sorted(missing(&self.conn, cloud.id)?).1)
    }

    /// Goes on without `files`, lost for good: all those waited for, as they
    /// were shown to the one who says so. What is computed with the cloud
    /// says from now on that their points are missing, until they are
    /// imported. Refused where they are others by now, and where their
    /// import may still be under way.
    pub fn go_on_without(&mut self, cloud: &CloudInfo, files: &[String]) -> Result<(), StoreError> {
        let tx = writing(&mut self.conn)?;
        let there = missing(&tx, cloud.id)?;
        let ended = cut_off(&tx, &there)?;
        let (waited, _) = sorted(there);
        if waited.is_empty() {
            return Err(err(format!(
                "no file of an import into \"{}\" is missing",
                cloud.name
            )));
        }
        if waited != files {
            return Err(err(format!(
                "other files are missing now: {}: look again",
                names(&waited)
            )));
        }
        if !ended {
            return Err(err(format!(
                "the import of these files may still be under way: going on without them is \
                 possible {LEFT_HOURS} hours after it began or its last file went in"
            )));
        }
        if !has_given_up(&tx)? {
            tx.execute_batch("ALTER TABLE pointcloud_importing ADD COLUMN given_up TEXT")?;
        }
        tx.execute(
            "UPDATE pointcloud_importing SET given_up = datetime('now')
             WHERE cloud = ?1 AND given_up IS NULL",
            params![cloud.id],
        )?;
        tx.commit()?;
        Ok(())
    }

    /// The cloud's [`Mark`] now.
    pub fn mark(&self, cloud: &CloudInfo) -> Result<Mark, StoreError> {
        mark(&self.conn, cloud.id)
    }

    /// Keeps that `files` are being imported into `cloud`, before anything
    /// of them is written. Those of them that were missing before.
    pub(crate) fn begin_import(
        &mut self,
        cloud: &CloudInfo,
        files: &[String],
    ) -> Result<Vec<Missing>, StoreError> {
        let tx = writing(&mut self.conn)?;
        tx.execute_batch(
            "CREATE TABLE IF NOT EXISTS pointcloud_importing (
                 cloud INTEGER NOT NULL REFERENCES pointcloud(id) ON DELETE CASCADE,
                 path TEXT NOT NULL,
                 began TEXT NOT NULL DEFAULT (datetime('now')),
                 given_up TEXT)",
        )?;
        let mut before = Vec::new();
        for m in missing(&tx, cloud.id)? {
            let path = place(std::path::Path::new(&m.path));
            if files.contains(&path) {
                came(&tx, cloud, &m.path)?;
                before.push(Missing { path, ..m });
            }
        }
        for f in files {
            tx.execute(
                "INSERT INTO pointcloud_importing (cloud, path) VALUES (?1, ?2)",
                params![cloud.id, f],
            )?;
        }
        tx.commit()?;
        Ok(before)
    }

    /// The import into `cloud` whose last file is `last` still runs: its
    /// time begins again with this one row (the latest of a cloud's rows
    /// counts, [`cut_off`]). Without this an import of many files would be
    /// taken for one cut off after [`LEFT_HOURS`], while it runs.
    pub(crate) fn still_under_way(&self, cloud: &CloudInfo, last: &str) -> Result<(), StoreError> {
        self.conn.execute(
            "UPDATE pointcloud_importing SET began = datetime('now') WHERE cloud = ?1 AND path = ?2",
            params![cloud.id, last],
        )?;
        Ok(())
    }

    /// The import of `files` into `cloud` has ended: none of them is waited
    /// for any more. Those another import left stay.
    pub(crate) fn end_import(
        &mut self,
        cloud: &CloudInfo,
        files: &[String],
    ) -> Result<(), StoreError> {
        self.import_stopped(cloud, files, &[])
    }

    /// The import of `files` into `cloud` stopped with an error, which it
    /// says: none of them is waited for any more, but those missing `before`
    /// it that are not in now either ([`Store::begin_import`]): they are
    /// missing as before.
    pub(crate) fn import_stopped(
        &mut self,
        cloud: &CloudInfo,
        files: &[String],
        before: &[Missing],
    ) -> Result<(), StoreError> {
        let tx = writing(&mut self.conn)?;
        for f in files {
            if came(&tx, cloud, f)? == 0 {
                continue;
            }
            let Some(m) = before.iter().find(|m| &m.path == f) else {
                continue;
            };
            keep(&tx, cloud.id, m)?;
        }
        tx.commit()?;
        Ok(())
    }

    /// The files missing from the cloud `from` are missing from `to`, a copy
    /// of it, too.
    pub(crate) fn missing_too(&self, from: &CloudInfo, to: &CloudInfo) -> Result<(), StoreError> {
        for m in missing(&self.conn, from.id)? {
            keep(&self.conn, to.id, &m)?;
        }
        Ok(())
    }
}

/// Writes `m` of the cloud `cloud`.
fn keep(conn: &Connection, cloud: i64, m: &Missing) -> Result<(), StoreError> {
    conn.execute(
        "INSERT INTO pointcloud_importing (cloud, path, began) VALUES (?1, ?2, ?3)",
        params![cloud, m.path, m.began],
    )?;
    // (Said before: the table has the column.)
    if let Some(since) = &m.given_up {
        conn.execute(
            "UPDATE pointcloud_importing SET given_up = ?3 WHERE cloud = ?1 AND path = ?2",
            params![cloud, m.path, since],
        )?;
    }
    Ok(())
}

/// `file` of an import is in `cloud`, in the transaction that writes it; how
/// many rows said it was not.
pub(crate) fn came(conn: &Connection, cloud: &CloudInfo, file: &str) -> Result<usize, StoreError> {
    Ok(conn.execute(
        "DELETE FROM pointcloud_importing WHERE cloud = ?1 AND path = ?2",
        params![cloud.id, file],
    )?)
}

#[cfg(test)]
mod tests;
