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
//! whose program ended leaves them, until these files are imported, or until
//! another import ends `LEFT_HOURS` later.

use rusqlite::{Connection, OptionalExtension, params};

use crate::{CloudInfo, Store, StoreError, writing};

/// Hours after which no import can still be under way: those of the desktop
/// application and of `ohl` stop after two.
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
    /// No import can be under way any more: its program ended before it did.
    pub cut_off: bool,
}

impl Mark {
    /// Refused where files of an import are not in yet.
    pub fn whole(&self) -> Result<(), String> {
        words(&self.unfinished).map_or(Ok(()), |w| Err(format!("NOT CHECKED: {w}")))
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

fn unfinished(conn: &Connection, cloud: i64) -> Result<Vec<String>, StoreError> {
    if !has_table(conn)? {
        return Ok(Vec::new());
    }
    let mut stmt = conn
        .prepare_cached("SELECT path FROM pointcloud_importing WHERE cloud = ?1 ORDER BY rowid")?;
    let paths = stmt.query_map(params![cloud], |r| r.get(0))?;
    Ok(paths.collect::<Result<_, _>>()?)
}

/// Whether every file of an import still to come is of one that must have
/// ended.
fn cut_off(conn: &Connection, cloud: i64) -> Result<bool, StoreError> {
    if !has_table(conn)? {
        return Ok(false);
    }
    let mut stmt = conn.prepare_cached(
        "SELECT MAX(began) < datetime('now', ?2) FROM pointcloud_importing WHERE cloud = ?1",
    )?;
    let old: Option<bool> = stmt.query_row(params![cloud, long_ago()], |r| r.get(0))?;
    Ok(old == Some(true))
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
    Ok(Mark {
        of: [
            last("SELECT points FROM pointcloud WHERE id = ?1")?,
            // (Of every cloud: the last row at once.)
            last("SELECT id FROM pointcloud_block WHERE ?1 = ?1 ORDER BY id DESC LIMIT 1")?,
            last("SELECT MAX(rowid) FROM pointcloud_source WHERE cloud = ?1")?,
        ],
        unfinished: unfinished(conn, cloud)?,
        cut_off: cut_off(conn, cloud)?,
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
    let name = |p: &str| {
        let file = std::path::Path::new(p).file_name();
        file.map_or_else(|| p.to_owned(), |f| f.to_string_lossy().into_owned())
    };
    let more = match files.len() {
        1 => String::new(),
        n => format!(" and {} more file(s)", n - 1),
    };
    Some(format!(
        "the point cloud is not whole: {}{more} of an import not in yet. Their points would be \
         left out, which is unsafe where one is nearer to a wire, or the ground higher, than the \
         points there say. Wait until the import has ended; if its program was closed before, \
         import these files again (points already stored skipped)",
        name(first)
    ))
}

impl Store {
    /// The files of an import into `cloud` that are not in yet: it is under
    /// way, in this program or another, or its program ended before it did.
    pub fn unfinished(&self, cloud: &CloudInfo) -> Result<Vec<String>, StoreError> {
        unfinished(&self.conn, cloud.id)
    }

    /// The cloud's [`Mark`] now.
    pub fn mark(&self, cloud: &CloudInfo) -> Result<Mark, StoreError> {
        mark(&self.conn, cloud.id)
    }

    /// Keeps that `files` are being imported into `cloud`, before anything
    /// of them is written.
    pub(crate) fn begin_import(
        &mut self,
        cloud: &CloudInfo,
        files: &[String],
    ) -> Result<(), StoreError> {
        let tx = writing(&mut self.conn)?;
        tx.execute_batch(
            "CREATE TABLE IF NOT EXISTS pointcloud_importing (
                 cloud INTEGER NOT NULL REFERENCES pointcloud(id) ON DELETE CASCADE,
                 path TEXT NOT NULL,
                 began TEXT NOT NULL DEFAULT (datetime('now')))",
        )?;
        for f in files {
            tx.execute(
                "DELETE FROM pointcloud_importing WHERE cloud = ?1 AND path = ?2",
                params![cloud.id, f],
            )?;
            tx.execute(
                "INSERT INTO pointcloud_importing (cloud, path) VALUES (?1, ?2)",
                params![cloud.id, f],
            )?;
        }
        tx.commit()?;
        Ok(())
    }

    /// The import of `files` into `cloud` has ended, well or with an error it
    /// says: none of them is waited for any more, nor those an import left
    /// [`LEFT_HOURS`] ago and before.
    pub(crate) fn end_import(
        &mut self,
        cloud: &CloudInfo,
        files: &[String],
    ) -> Result<(), StoreError> {
        let tx = writing(&mut self.conn)?;
        for f in files {
            came(&tx, cloud, f)?;
        }
        tx.execute(
            "DELETE FROM pointcloud_importing WHERE cloud = ?1 AND began < datetime('now', ?2)",
            params![cloud.id, long_ago()],
        )?;
        tx.commit()?;
        Ok(())
    }
}

/// `file` of an import is in `cloud`, in the transaction that writes it.
pub(crate) fn came(conn: &Connection, cloud: &CloudInfo, file: &str) -> Result<(), StoreError> {
    conn.execute(
        "DELETE FROM pointcloud_importing WHERE cloud = ?1 AND path = ?2",
        params![cloud.id, file],
    )?;
    Ok(())
}

#[cfg(test)]
mod tests;
