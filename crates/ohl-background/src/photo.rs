// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! **Aerial photos of an area** as one background (roadmap O50): any
//! number of georeferenced pictures cut into one pyramid of photo tiles,
//! in full detail near the lines and coarse everywhere.
//!
//! - **Grid.** Square tiles of [`crate::TILE`] pixels. Level 0's pixel is
//!   the finest picture's of the first import; a pixel of level `k` is
//!   `2^k` of it, for finer pictures added later `k` is negative. Columns
//!   go east and rows south from one corner that never moves, so an area
//!   added later falls on the same grid ([`PhotoModel`]).
//! - **Storage.** One format ([`encode`], [`decode`]): the picture as JPEG,
//!   the only thing here that loses anything, and exactly where there is no
//!   picture, one bit a pixel. A tile without any picture is not kept.
//! - **Extent.** Full detail within a distance of the lines, from a coarser
//!   level on everywhere ([`import`]).
//! - **Kept as it goes.** What an import has made stays when it is stopped
//!   or breaks off, and the next one goes on from there; so does an import
//!   of further or newer pictures, or along further lines.
//!
//! A background only: nothing is measured on it, no check reads it. The
//! tables stand in a project file or in a server's own background file
//! beside the height model's ([`crate::height`]).

pub mod import;

use std::path::Path;

use rusqlite::{Connection, OptionalExtension, params};

use crate::TILE;

/// A tile's side as an index.
pub(crate) const SIDE: usize = TILE as usize;

/// Bytes of a tile's mask of where there is no picture.
const MASK: usize = SIDE * SIDE / 8;

/// The levels a grid may have: a thousandth of its first pixel to a
/// thousand million times it.
pub(crate) const LEVELS: std::ops::RangeInclusive<i8> = -10..=30;

/// The end of the name of a server's background file.
pub const EXTENSION: &str = "ohlbg";

const SCHEMA: &str = "CREATE TABLE IF NOT EXISTS photo_model (
        id INTEGER PRIMARY KEY CHECK (id = 1), crs TEXT NOT NULL,
        x0 REAL NOT NULL, y0 REAL NOT NULL, px REAL NOT NULL,
        finest INTEGER NOT NULL, coarsest INTEGER NOT NULL,
        reach REAL NOT NULL, far_level INTEGER NOT NULL,
        created TEXT NOT NULL DEFAULT (datetime('now')));
    CREATE TABLE IF NOT EXISTS photo_tile (
        level INTEGER NOT NULL, tx INTEGER NOT NULL, ty INTEGER NOT NULL,
        data BLOB NOT NULL, PRIMARY KEY (level, tx, ty));
    CREATE TABLE IF NOT EXISTS photo_file (
        name TEXT NOT NULL, bytes INTEGER NOT NULL, modified INTEGER NOT NULL,
        tiles INTEGER NOT NULL, which INTEGER NOT NULL,
        PRIMARY KEY (name, bytes, modified));
    CREATE TABLE IF NOT EXISTS photo_todo (
        level INTEGER NOT NULL, tx INTEGER NOT NULL, ty INTEGER NOT NULL,
        PRIMARY KEY (level, tx, ty)) WITHOUT ROWID;
    CREATE TABLE IF NOT EXISTS background_credit (
        kind TEXT PRIMARY KEY, credit TEXT NOT NULL);";

/// A tile: its level, its column east and its row south.
pub type Key = (i8, i32, i32);

/// Lowest and highest (x, y).
pub type Rect = ([f64; 2], [f64; 2]);

/// The grid of a photo background and what it keeps.
#[derive(Debug, Clone, PartialEq)]
pub struct PhotoModel {
    /// Coordinate system (`EPSG:<code>` or empty).
    pub crs: String,
    /// Easting of the grid's corner (the west edge of column 0), m.
    pub x0: f64,
    /// Northing of the grid's corner (the north edge of row 0), m.
    pub y0: f64,
    /// Level 0's pixel, m.
    pub px: f64,
    /// The finest level kept.
    pub finest: i8,
    /// The coarsest level kept: at most four tiles hold everything.
    pub coarsest: i8,
    /// Full detail within this distance of the lines at the last import, m
    /// (1e300: everywhere).
    pub reach: f64,
    /// From this level on everywhere.
    pub far_level: i8,
}

impl PhotoModel {
    /// Refuses numbers no import wrote: every view reckons with them.
    fn check(&self) -> Result<(), String> {
        if LEVELS.contains(&self.finest)
            && LEVELS.contains(&self.coarsest)
            && self.finest <= self.coarsest
            && self.px > 0.0
            && [self.x0, self.y0, self.px].iter().all(|v| v.is_finite())
        {
            return Ok(());
        }
        Err(format!(
            "aerial photos: pixels of {} m from ({}, {}), levels {} to {} — not a background \
             this program wrote",
            self.px, self.x0, self.y0, self.finest, self.coarsest
        ))
    }

    /// The pixel of `level`, m.
    pub fn px_of(&self, level: i8) -> f64 {
        self.px * f64::from(level).exp2()
    }

    /// The level whose pixel is nearest `px` (by their ratio).
    pub fn level_near(&self, px: f64) -> i8 {
        let k = (px / self.px).log2().round();
        k.clamp(f64::from(*LEVELS.start()), f64::from(*LEVELS.end())) as i8
    }

    /// Lowest and highest (x, y) of a tile.
    pub fn tile_bounds(&self, (level, tx, ty): Key) -> Rect {
        let w = f64::from(TILE) * self.px_of(level);
        let x = self.x0 + f64::from(tx) * w;
        let y = self.y0 - f64::from(ty) * w;
        ([x, y - w], [x + w, y])
    }

    /// The tiles of `level` that `area` lies on, from the first (column,
    /// row) to before the second.
    pub fn tiles_on(&self, level: i8, area: Rect) -> ([i64; 2], [i64; 2]) {
        let w = f64::from(TILE) * self.px_of(level);
        // (A thousandth of a pixel: an edge on an edge is not on the next
        // tile, however it rounds.)
        let e = 1e-3 / f64::from(TILE);
        let low = |v: f64| (v + e).floor() as i64;
        let high = |v: f64| (v - e).ceil() as i64;
        let (lo, hi) = area;
        (
            [low((lo[0] - self.x0) / w), low((self.y0 - hi[1]) / w)],
            [high((hi[0] - self.x0) / w), high((self.y0 - lo[1]) / w)],
        )
    }

    /// Whether tiles of `level` are made of the finer ones on them. Not
    /// the far level's beside a corridor: they and all coarser ones are
    /// made of pictures alone, the same wherever the lines run. Else the
    /// corridor would show in them, also to who may not see its line.
    pub fn of_finer(&self, level: i8) -> bool {
        level != self.far_level || self.reach >= 1e300
    }

    /// The level to draw where a pixel of the screen is `metres` wide: the
    /// coarsest whose pixels are not larger.
    pub fn level_for(&self, metres: f64) -> i8 {
        let mut level = self.finest;
        while level < self.coarsest && self.px_of(level + 1) <= metres {
            level += 1;
        }
        level
    }
}

/// The tile of the next coarser level a tile lies in.
pub fn parent((level, tx, ty): Key) -> Key {
    (level + 1, tx.div_euclid(2), ty.div_euclid(2))
}

/// The four tiles of the next finer level a tile is made of, each with its
/// quarter (east, south).
pub(crate) fn children((level, tx, ty): Key) -> [(Key, [usize; 2]); 4] {
    [[0, 0], [1, 0], [0, 1], [1, 1]].map(|q| {
        let k = (
            level - 1,
            tx.wrapping_mul(2).wrapping_add(q[0] as i32),
            ty.wrapping_mul(2).wrapping_add(q[1] as i32),
        );
        (k, q)
    })
}

/// A picture in memory: RGB of 8 bits row by row from the north-west, and
/// where there is none (1; no list: a picture everywhere).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Picture {
    /// Pixels across.
    pub w: usize,
    /// Pixels down.
    pub h: usize,
    /// Three bytes a pixel.
    pub rgb: Vec<u8>,
    /// One byte a pixel: 1 where there is no picture.
    pub gaps: Option<Vec<u8>>,
}

impl Picture {
    /// `w` × `h` pixels without a picture.
    pub(crate) fn empty(w: usize, h: usize) -> Self {
        Self {
            w,
            h,
            rgb: vec![0; 3 * w * h],
            gaps: Some(vec![1; w * h]),
        }
    }

    /// Whether pixel `k` has no picture.
    pub fn gap(&self, k: usize) -> bool {
        self.gaps.as_ref().is_some_and(|g| g[k] != 0)
    }

    /// Whether it shows nothing: no picture, or every pixel black or every
    /// pixel white (how producers fill what they have no picture of).
    pub(crate) fn blank(&self) -> bool {
        if self
            .gaps
            .as_ref()
            .is_some_and(|g| g.iter().all(|g| *g != 0))
        {
            return true;
        }
        [0u8, 255]
            .iter()
            .any(|v| self.rgb.first() == Some(v) && self.rgb.iter().all(|b| b == v))
    }

    /// Half as large: each pixel the mean of those of its 2 × 2 that show a
    /// picture (an odd last row or column on its own).
    pub(crate) fn half(&self) -> Self {
        let (w, h) = (self.w.div_ceil(2), self.h.div_ceil(2));
        let mut rgb = vec![0u8; 3 * w * h];
        let mut gaps = self.gaps.as_ref().map(|_| vec![0u8; w * h]);
        for j in 0..h {
            let rows = [2 * j, (2 * j + 1).min(self.h - 1)];
            for i in 0..w {
                let cols = [2 * i, (2 * i + 1).min(self.w - 1)];
                let (mut sum, mut n) = ([0u32; 3], 0u32);
                for r in rows {
                    for c in cols {
                        let k = r * self.w + c;
                        if self.gap(k) {
                            continue;
                        }
                        for (s, v) in sum.iter_mut().zip(&self.rgb[3 * k..3 * k + 3]) {
                            *s += u32::from(*v);
                        }
                        n += 1;
                    }
                }
                let k = j * w + i;
                if n == 0 {
                    if let Some(g) = &mut gaps {
                        g[k] = 1;
                    }
                    continue;
                }
                for (o, s) in rgb[3 * k..3 * k + 3].iter_mut().zip(sum) {
                    *o = ((s + n / 2) / n) as u8;
                }
            }
        }
        Self { w, h, rgb, gaps }
    }

    /// Lays `other` over it at (`x`, `y`): its pixels that show a picture.
    pub(crate) fn lay(&mut self, other: &Picture, x: usize, y: usize) {
        for j in 0..other.h.min(self.h.saturating_sub(y)) {
            for i in 0..other.w.min(self.w.saturating_sub(x)) {
                let from = j * other.w + i;
                if other.gap(from) {
                    continue;
                }
                let to = (y + j) * self.w + x + i;
                self.rgb[3 * to..3 * to + 3].copy_from_slice(&other.rgb[3 * from..3 * from + 3]);
                if let Some(g) = &mut self.gaps {
                    g[to] = 0;
                }
            }
        }
    }
}

/// Encodes a tile at JPEG quality `quality`: `None` when it shows nothing
/// (`Picture::blank`). The layout: format (1), 1 when some of it has no
/// picture, then, only if so, a bit a pixel (1: none; row by row, the
/// lowest bit first), then the JPEG.
pub fn encode(tile: &Picture, quality: u8) -> Result<Option<Vec<u8>>, String> {
    if (tile.w, tile.h) != (SIDE, SIDE) || tile.rgb.len() != 3 * SIDE * SIDE {
        return Err(format!("a photo tile of {} × {} pixels", tile.w, tile.h));
    }
    if tile.blank() {
        return Ok(None);
    }
    let gaps = tile.gaps.as_ref().filter(|g| g.iter().any(|g| *g != 0));
    let mut out = vec![1u8, u8::from(gaps.is_some())];
    let mut filled = None;
    if let Some(g) = gaps {
        let mut mask = [0u8; MASK];
        // Where there is no picture the mean of the rest: a hard edge would
        // cost bytes and show in the pixels beside it.
        let (mut sum, mut n) = ([0u64; 3], 0u64);
        for (k, p) in tile.rgb.as_chunks::<3>().0.iter().enumerate() {
            if g[k] != 0 {
                mask[k / 8] |= 1 << (k % 8);
                continue;
            }
            for (s, v) in sum.iter_mut().zip(p) {
                *s += u64::from(*v);
            }
            n += 1;
        }
        out.extend_from_slice(&mask);
        let mean = sum.map(|s| (s / n.max(1)) as u8);
        let mut rgb = tile.rgb.clone();
        for (k, p) in rgb.as_chunks_mut::<3>().0.iter_mut().enumerate() {
            if g[k] != 0 {
                *p = mean;
            }
        }
        filled = Some(rgb);
    }
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, quality)
        .encode(
            filled.as_deref().unwrap_or(&tile.rgb),
            TILE,
            TILE,
            image::ExtendedColorType::Rgb8,
        )
        .map_err(|e| e.to_string())?;
    Ok(Some(out))
}

/// Decodes a tile ([`encode`]).
pub fn decode(data: &[u8]) -> Result<Picture, String> {
    let (gaps, jpeg) = match data {
        [1, 0, jpeg @ ..] => (None, jpeg),
        [1, 1, rest @ ..] if rest.len() > MASK => {
            let (mask, jpeg) = rest.split_at(MASK);
            let bit = |k: usize| u8::from(mask[k / 8] & (1 << (k % 8)) != 0);
            (Some((0..SIDE * SIDE).map(bit).collect()), jpeg)
        }
        _ => return Err("photo tile: unknown format".into()),
    };
    let mut reader =
        image::ImageReader::with_format(std::io::Cursor::new(jpeg), image::ImageFormat::Jpeg);
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(TILE);
    limits.max_image_height = Some(TILE);
    reader.limits(limits);
    let img = reader.decode().map_err(|e| e.to_string())?.into_rgb8();
    if img.dimensions() != (TILE, TILE) {
        return Err("photo tile: wrong size".into());
    }
    Ok(Picture {
        w: SIDE,
        h: SIDE,
        rgb: img.into_raw(),
        gaps,
    })
}

/// The photo tables of a project file or of a server's background file.
pub struct PhotoStore {
    pub(crate) conn: Connection,
}

impl std::fmt::Debug for PhotoStore {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PhotoStore").finish_non_exhaustive()
    }
}

fn sql(e: rusqlite::Error) -> String {
    e.to_string()
}

/// Whether the file has a table of that name.
fn has_table(conn: &Connection, name: &str) -> Result<bool, String> {
    conn.query_row(
        "SELECT count(*) FROM sqlite_master WHERE type = 'table' AND name = ?1",
        params![name],
        |r| r.get::<_, i64>(0),
    )
    .map(|n| n > 0)
    .map_err(sql)
}

/// Who made the photos or the heights of file `path`, read only; empty
/// where it does not say so.
pub fn credit_in(path: &Path, of: Credit) -> Result<String, String> {
    let conn = ohl_project_file::open_beside(path)?;
    PhotoStore { conn }.credit(of)
}

impl PhotoStore {
    /// Opens (or creates) the tables in file `path`.
    pub fn open(path: &Path) -> Result<Self, String> {
        let conn = ohl_project_file::open(path)?;
        conn.execute_batch("PRAGMA journal_mode = WAL; PRAGMA synchronous = NORMAL;")
            .map_err(sql)?;
        conn.execute_batch(SCHEMA).map_err(sql)?;
        Ok(Self { conn })
    }

    /// Opens file `path` to read it only, beside a program that may be
    /// writing it; `None` when it keeps no photos.
    pub fn read_only(path: &Path) -> Result<Option<Self>, String> {
        let me = Self {
            conn: ohl_project_file::open_beside(path)?,
        };
        Ok(me.model()?.map(|_| me))
    }

    /// The grid, once an import has made one.
    pub fn model(&self) -> Result<Option<PhotoModel>, String> {
        if !has_table(&self.conn, "photo_model")? {
            return Ok(None);
        }
        let model = self
            .conn
            .query_row(
                "SELECT crs, x0, y0, px, finest, coarsest, reach, far_level FROM photo_model
                 WHERE id = 1",
                [],
                |r| {
                    Ok(PhotoModel {
                        crs: r.get(0)?,
                        x0: r.get(1)?,
                        y0: r.get(2)?,
                        px: r.get(3)?,
                        finest: r.get(4)?,
                        coarsest: r.get(5)?,
                        reach: r.get(6)?,
                        far_level: r.get(7)?,
                    })
                },
            )
            .optional()
            .map_err(sql)?;
        if let Some(m) = &model {
            m.check()?;
        }
        Ok(model)
    }

    /// Tile `key` as kept ([`decode`]), if there is one.
    pub fn data(&self, (level, tx, ty): Key) -> Result<Option<Vec<u8>>, String> {
        self.conn
            .prepare_cached("SELECT data FROM photo_tile WHERE level = ?1 AND tx = ?2 AND ty = ?3")
            .map_err(sql)?
            .query_row(params![level, tx, ty], |r| r.get(0))
            .optional()
            .map_err(sql)
    }

    /// Tile `key`, if there is one.
    pub fn tile(&self, key: Key) -> Result<Option<Picture>, String> {
        self.data(key)?.map(|d| decode(&d)).transpose()
    }

    /// Tiles kept and their bytes, by level.
    pub fn sizes(&self) -> Result<Vec<(i8, u64, u64)>, String> {
        let mut st = self
            .conn
            .prepare(
                "SELECT level, count(*), sum(length(data)) FROM photo_tile GROUP BY level
                 ORDER BY level",
            )
            .map_err(sql)?;
        let rows = st
            .query_map([], |r| {
                Ok((
                    r.get(0)?,
                    r.get::<_, i64>(1)? as u64,
                    r.get::<_, i64>(2)? as u64,
                ))
            })
            .map_err(sql)?;
        rows.collect::<Result<_, _>>().map_err(sql)
    }

    /// Pictures whose every tile is kept.
    pub fn files(&self) -> Result<u64, String> {
        self.conn
            .query_row("SELECT count(*) FROM photo_file", [], |r| {
                r.get::<_, i64>(0)
            })
            .map(|n| n as u64)
            .map_err(sql)
    }

    /// Tiles still to be made of the finer ones below them (an import that
    /// was stopped).
    pub fn todo(&self) -> Result<u64, String> {
        self.conn
            .query_row("SELECT count(*) FROM photo_todo", [], |r| {
                r.get::<_, i64>(0)
            })
            .map(|n| n as u64)
            .map_err(sql)
    }

    /// Who made the pictures or the heights, as their terms ask it to be
    /// said; empty: said nowhere.
    pub fn credit(&self, of: Credit) -> Result<String, String> {
        if !has_table(&self.conn, "background_credit")? {
            return Ok(String::new());
        }
        self.conn
            .query_row(
                "SELECT credit FROM background_credit WHERE kind = ?1",
                params![of.name()],
                |r| r.get(0),
            )
            .optional()
            .map(Option::unwrap_or_default)
            .map_err(sql)
    }

    /// Sets who made them.
    pub fn set_credit(&self, of: Credit, text: &str) -> Result<(), String> {
        self.conn
            .execute(
                "INSERT INTO background_credit (kind, credit) VALUES (?1, ?2)
                 ON CONFLICT(kind) DO UPDATE SET credit = excluded.credit",
                params![of.name(), text.trim()],
            )
            .map(|_| ())
            .map_err(sql)
    }

    /// Removes the photos; whether there were any. The file keeps its size
    /// and fills again.
    pub fn delete(&mut self) -> Result<bool, String> {
        let tx = self.conn.transaction().map_err(sql)?;
        let n = tx.execute("DELETE FROM photo_model", []).map_err(sql)?;
        tx.execute_batch(
            "DELETE FROM photo_tile; DELETE FROM photo_file; DELETE FROM photo_todo;
             DELETE FROM background_credit WHERE kind = 'photo';",
        )
        .map_err(sql)?;
        tx.commit().map_err(sql)?;
        Ok(n > 0)
    }
}

/// What a credit is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Credit {
    /// The aerial photos.
    Photo,
    /// The height model.
    Heights,
}

impl Credit {
    fn name(self) -> &'static str {
        match self {
            Self::Photo => "photo",
            Self::Heights => "heights",
        }
    }
}
