// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Point clouds stored in the project file (ADR-0007).
//!
//! A [`Store`] is the project's SQLite file (`.ohl`, ADR-0004); each named
//! point cloud in it is held as **blocks** — one per square chunk of the
//! plan and per class — so a query for a few classes in a corridor reads
//! only those blocks. Coordinates are integers of the cloud's scale (1 mm
//! by default) relative to the chunk, compressed ([`codec`]).
//!
//! - [`Store::import_tiles`]: LAS/LAZ tiles → blocks (once).
//! - [`Store::visit`]: points by area and classes, blocks decompressed in
//!   parallel.
//! - [`PointSource`]: what every point reader offers — a stored cloud
//!   ([`CloudSource`]), LAS/LAZ tiles read directly ([`TileSource`]), COPC
//!   files ([`copc::CopcSource`]), and later plugins (e.g. a link to a
//!   point database).
//! - [`edit`]: single points changed (coordinates, class, withheld),
//!   exactly undoable — the session's `change_points` command.
//! - [`select`]: a selection as a description (areas, a height band,
//!   classes, intensity, returns, combined) evaluated block by block
//!   against every point of a cloud.
//! - [`dedup`]: duplicate points (exact, same place with another class,
//!   near within 5 mm) found over the whole cloud chunk by chunk; the
//!   exact copies listed for withholding, the first imported kept.
//! - [`overlap`]: LAS/LAZ files added to a cloud where it already has
//!   points: their footprints, the points there counted, and the import
//!   adding all, skipping exact duplicates or replacing the area.
//! - Levels of detail: every block also holds the coordinates of its
//!   points of levels 1–3 (about a 4th, 16th, 64th of them, spread
//!   evenly; [`lod_level`]), so a view far away reads a small part of the
//!   data ([`Store::visit_level`], [`octree`]).
//!
//! Schema (version 2):
//!
//! ```sql
//! ols_meta(key PRIMARY KEY, value)            -- 'pointcloud_schema' = '2'
//! pointcloud(id, name UNIQUE, crs, scale, chunk_size, class_scheme,
//!            points, xmin, ymin, zmin, xmax, ymax, zmax, created)
//! pointcloud_source(cloud, path, points, imported)
//! pointcloud_block(id, cloud, cx, cy, class, count, z0,
//!                  xyz, intensity, returns,  UNIQUE(cloud, cx, cy, class))
//! pointcloud_lod(block, level, count, z1, xyz,  PRIMARY KEY(block, level))
//! pointcloud_note(cloud, note, added)         -- optional: made with the first note
//! pointcloud_withheld(id, cloud, cx, cy, class, count, z0,
//!                  xyz, intensity, returns,  UNIQUE(cloud, cx, cy, class))
//!                                             -- optional: made with the first point withheld
//! pointcloud_importing(cloud, path, began, given_up)
//!                                             -- optional: made by the first import
//! ```
//!
//! `pointcloud_withheld` (2026-12-13, O41) holds the withheld points
//! (deleted as *withheld*, the LAS flag: kept, gone for every view and
//! check, restored by an undo; [`edit`]) in blocks as `pointcloud_block`
//! holds the others, without levels of detail. Every reader reads
//! `pointcloud_block` only; a file without the table has no withheld
//! point, and older builds ignore it (they see those points gone too).
//! A cloud's `points` counts the points not withheld.
//!
//! `pointcloud_note` (2026-12-07) keeps what an import warned about (a
//! coordinate system not given in the files, taken as the project's;
//! [`Store::add_notes`]); a file without it has no notes, and older builds
//! ignore it.
//!
//! Version 2 added `pointcloud_lod` (the levels of detail; `z1` the
//! block's highest point). Version 1 files are read as they are — their
//! levels are then picked from the whole blocks while reading — and get
//! the table filled by [`Store::build_lod`] (`ohl pointcloud octree`).

pub mod codec;
pub mod copc;
pub mod dedup;
pub mod edit;
pub mod importing;
pub mod octree;
pub mod of_spec;
pub mod overlap;
mod scan;
pub mod select;
pub mod squares;

use std::collections::HashMap;
use std::fmt;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use ohl_core::budget::Budget;
use ohl_lidar::{Corridor, LidarPoint};
pub use ohl_terrain::scan::Gaps;
use ohl_terrain::scan::Scanned;
use rusqlite::{Connection, OptionalExtension, params};

use crate::codec::Columns;

/// Schema version of the point-cloud tables.
pub const SCHEMA_VERSION: u32 = 2;
/// Levels of detail stored besides the whole blocks: level k holds about
/// 1 / 4^k of a block's points.
pub const LOD_LEVELS: u8 = 3;

/// The coarsest level of detail the `i`-th point of a block (in its
/// stored order) belongs to, 0 to [`LOD_LEVELS`]: level k keeps the points
/// of level ≥ k — about 1 / 4^k of them, picked by a hash of the index, so
/// spread evenly over the block and the same every time.
pub fn lod_level(i: usize) -> u8 {
    // splitmix64
    let mut z = (i as u64).wrapping_add(0x9E37_79B9_7F4A_7C15);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^= z >> 31;
    let mut level = 0;
    while level < LOD_LEVELS && z & 3 == 0 {
        level += 1;
        z >>= 2;
    }
    level
}
/// The index of the blocks (2026-12-18): what the views and the checks
/// look up of every block in an area (its place, class, points, lowest
/// point; of its levels their points and highest point) read from the
/// index alone. Without it each look read every block's row, which lies
/// beside the start of its points: a page of the file per block (on a
/// country of 15 billion points some 16 GB read from the disk, one to two
/// minutes; with it some 100 MB). Optional: files without it read as
/// before ([`Store::index_blocks`] makes it), and the schema number stays
/// 2.
pub const BLOCK_INDEX: &str = "CREATE INDEX IF NOT EXISTS pointcloud_block_place
         ON pointcloud_block (cloud, cx, cy, class, count, z0);
     CREATE INDEX IF NOT EXISTS pointcloud_lod_count
         ON pointcloud_lod (block, level, count, z1);";

/// Default chunk size, m: 64 m, a quarter of the default grid tile
/// (ADR-0008), so blocks nest in the tiles of the project's chunk grid.
pub const DEFAULT_CHUNK: f64 = 64.0;
/// Default coordinate scale, m (1 mm).
pub const DEFAULT_SCALE: f64 = 0.001;

/// Errors of the store.
#[derive(Debug, Clone, PartialEq)]
pub struct StoreError(pub String);

impl fmt::Display for StoreError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "point store: {}", self.0)
    }
}

impl std::error::Error for StoreError {}

impl From<rusqlite::Error> for StoreError {
    fn from(e: rusqlite::Error) -> Self {
        Self(e.to_string())
    }
}

/// A transaction that writes, the file's one writer from its beginning: an
/// edit of the project under way is waited for (some seconds). One that
/// reads first and writes later is refused at once instead, when something
/// was written between.
pub(crate) fn writing(conn: &mut Connection) -> Result<rusqlite::Transaction<'_>, rusqlite::Error> {
    conn.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)
}

fn err(m: impl Into<String>) -> StoreError {
    StoreError(m.into())
}

/// A point cloud in the store.
#[derive(Debug, Clone, PartialEq)]
pub struct CloudInfo {
    /// Row id.
    pub id: i64,
    /// Name (unique in the project).
    pub name: String,
    /// Coordinate system (informative).
    pub crs: String,
    /// Coordinate scale, m.
    pub scale: f64,
    /// Chunk size, m.
    pub chunk_size: f64,
    /// Class scheme (`.ohlc` text), if given at import.
    pub class_scheme: Option<String>,
    /// Number of points.
    pub points: u64,
    /// Bounds: minimum and maximum (x, y, z).
    pub bounds: [[f64; 3]; 2],
}

/// What an import or a query did.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Stats {
    /// Blocks (store) or tiles (LAS/LAZ) read.
    pub read: usize,
    /// Blocks or tiles skipped (outside the area or of other classes).
    pub skipped: usize,
    /// Points decoded.
    pub points_read: u64,
    /// Points passed to the visitor.
    pub points_visited: u64,
}

/// The points of a cloud per class ([`Store::counts`]).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Counts {
    /// Points per class (withheld points not counted), by class.
    pub classes: Vec<(u8, u64)>,
    /// Withheld points per class, by class.
    pub withheld: Vec<(u8, u64)>,
}

/// Ends what a [`Store`] is doing, from another thread.
#[derive(Clone)]
pub struct Interrupter(std::sync::Arc<rusqlite::InterruptHandle>);

impl std::fmt::Debug for Interrupter {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Interrupter")
    }
}

impl Interrupter {
    /// The statement under way fails, what it wrote is taken back;
    /// without one under way it does nothing (one begun afterwards runs).
    pub fn interrupt(&self) {
        self.0.interrupt();
    }
}

/// Points per grid tile ([`Store::tiles`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TileCounts {
    /// Tiles holding points, with their point counts.
    pub tiles: Vec<(ohl_core::grid::Tile, u64)>,
    /// Whether the cloud's chunks nest in the tiles (else each chunk
    /// counts in the tile of its centre).
    pub exact: bool,
}

/// The grid a source's coordinates lie on: each is a whole number of steps
/// times `scale`, plus `offset` (per axis), worked out in that order.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Grid {
    /// A step, m.
    pub scale: [f64; 3],
    /// The coordinate of step 0, m.
    pub offset: [f64; 3],
}

/// Anything that delivers points by area and class: a stored cloud, LAS/LAZ
/// tiles, or a plugin (e.g. a point database).
pub trait PointSource {
    /// Description for reports.
    fn describe(&self) -> String;
    /// The class scheme of the points (`.ohlc` text), if known.
    fn class_scheme(&self) -> Option<String>;
    /// That points of the source are known to be missing, for every result
    /// on them ([`importing::without_note`]; of a stored cloud opened by
    /// [`of_spec::open_whole`]).
    fn missing(&self) -> Option<String> {
        None
    }
    /// The grid its coordinates lie on, when it has one (who holds many
    /// points can hold them smaller; to be looked at, not relied on).
    fn grid(&self) -> Option<Grid> {
        None
    }
    /// Calls `visit(x, y, z, class)` for the points inside `area` (all
    /// without one) of the `classes` (all without them).
    fn visit(
        &self,
        area: Option<&Corridor>,
        classes: Option<&[u8]>,
        budget: &Budget,
        visit: &mut dyn FnMut(f64, f64, f64, u8),
    ) -> Result<Stats, String>;

    /// [`PointSource::visit`], saying how far it has got in `progress`
    /// (by default the points visited only).
    fn visit_with(
        &self,
        area: Option<&Corridor>,
        classes: Option<&[u8]>,
        budget: &Budget,
        progress: Option<&ReadProgress>,
        visit: &mut dyn FnMut(f64, f64, f64, u8),
    ) -> Result<Stats, String> {
        self.visit(area, classes, budget, &mut |x, y, z, c| {
            if let Some(p) = progress {
                p.visited.fetch_add(1, Ordering::Relaxed);
            }
            visit(x, y, z, c)
        })
    }

    /// About how many points of `classes` there are inside `area`, without
    /// reading them: all of the stored squares it reaches, so more than
    /// inside; none where only a reading tells (a COPC file, tiles).
    fn count_in(&self, _area: &Corridor, _classes: &[u8]) -> Result<Option<u64>, String> {
        Ok(None)
    }

    /// The places in `area` without points of any class but the classes
    /// `noise` ([`ohl_terrain::scan`]): not scanned, or water.
    fn gaps(&self, area: &Corridor, noise: &[u8], budget: &Budget) -> Result<Gaps, String>;

    /// [`PointSource::visit_with`] of the `classes` in `area` and
    /// [`PointSource::gaps`] there, in one reading where the source reads
    /// every point in any case (LAS/LAZ tiles).
    fn visit_and_gaps(
        &self,
        area: &Corridor,
        classes: &[u8],
        noise: &[u8],
        budget: &Budget,
        progress: Option<&ReadProgress>,
        visit: &mut dyn FnMut(f64, f64, f64, u8),
    ) -> Result<(Stats, Gaps), String> {
        let stats = self.visit_with(Some(area), Some(classes), budget, progress, visit)?;
        Ok((stats, self.gaps(area, noise, budget)?))
    }

    /// Calls `visit(x, y, z, class)` for the points inside `area`: all of
    /// them where they are `most` or fewer, else a share of them spread
    /// over the area, of at least `most` / 16 points where the source has
    /// levels of detail (a stored cloud: whole levels of 1 / 4^k),
    /// otherwise every n-th point read. Gives the share, about (1: all).
    fn visit_share(
        &self,
        area: &Corridor,
        most: u64,
        budget: &Budget,
        visit: &mut dyn FnMut(f64, f64, f64, u8),
    ) -> Result<(Stats, f64), String> {
        let mut all: Vec<([f64; 3], u8)> = Vec::new();
        let stats = self.visit(Some(area), None, budget, &mut |x, y, z, c| {
            all.push(([x, y, z], c));
        })?;
        let every = all.len().div_ceil(most.max(1) as usize).max(1);
        for (p, c) in all.into_iter().step_by(every) {
            visit(p[0], p[1], p[2], c);
        }
        Ok((stats, 1.0 / every as f64))
    }

    /// The points inside `area` of `classes` by square, to be read a few
    /// squares at a time on several threads; none where the source has no
    /// squares (a COPC file, tiles).
    fn by_square(
        &self,
        _area: &Corridor,
        _classes: &[u8],
    ) -> Result<Option<Box<dyn squares::BySquare>>, String> {
        Ok(None)
    }

    /// Number of points, when known without reading them.
    fn points(&self) -> Option<u64> {
        None
    }

    /// Points per class, when known without reading them.
    fn class_counts(&self) -> Option<Vec<(u8, u64)>> {
        None
    }

    /// Calls `visit(x, y, z, class)` for about `share` (0–1] of the
    /// points of each class, spread over the whole cloud, and for every
    /// point of the classes `whole` (where the source can: not COPC).
    /// Sources with levels of detail read only those (a stored cloud:
    /// about 1 / 4^k of the data; a COPC file: the shallow nodes); the
    /// default reads everything and keeps every n-th point.
    fn visit_sample(
        &self,
        share: f64,
        whole: &[u8],
        budget: &Budget,
        visit: &mut dyn FnMut(f64, f64, f64, u8),
    ) -> Result<Stats, String> {
        let every = (1.0 / share.clamp(1e-9, 1.0)).round().max(1.0) as u64;
        let mut keep = Every::new(every, whole);
        let mut kept = 0u64;
        let mut stats = self.visit(None, None, budget, &mut |x, y, z, c| {
            if keep.keep(c) {
                kept += 1;
                visit(x, y, z, c);
            }
        })?;
        stats.points_visited = kept;
        Ok(stats)
    }
}

/// Every n-th point of each class, all of some classes.
#[derive(Debug, Clone)]
pub struct Every {
    every: u64,
    whole: [bool; 256],
    seen: [u64; 256],
}

impl Every {
    /// Every `every`-th point of each class, all of the classes `whole`.
    pub fn new(every: u64, whole: &[u8]) -> Self {
        let mut w = [false; 256];
        for &c in whole {
            w[c as usize] = true;
        }
        Self {
            every: every.max(1),
            whole: w,
            seen: [0; 256],
        }
    }

    /// Whether the next point of class `c` is kept.
    pub fn keep(&mut self, c: u8) -> bool {
        let n = &mut self.seen[c as usize];
        *n += 1;
        self.whole[c as usize] || n.is_multiple_of(self.every)
    }
}

/// Opens the point cloud of `spec`: a COPC file (`FILE.copc.laz`), or a
/// project file's cloud (`FILE.ohl` or `FILE.ohl#name`), as it is: to draw
/// it. What computes with it opens it by [`of_spec::open_whole`].
pub fn open_source(spec: &str) -> Result<Box<dyn PointSource + Send>, String> {
    let (file, name) = ohl_lidar::cloud_spec(spec);
    if copc::is_copc(file) {
        return Ok(Box::new(copc::CopcSource::open(file)?));
    }
    CloudSource::open(file, name)
        .map(|s| Box::new(s) as Box<dyn PointSource + Send>)
        .map_err(|e| e.to_string())
}

/// Reads the points of `classes` of the cloud of `spec` ([`open_source`])
/// within `reach` of the `polylines` (in plan): the point reader of a zone
/// check (`ohl_clearance::zone::run_zone_check`).
pub fn visit_around(
    spec: &str,
    polylines: &[Vec<[f64; 2]>],
    reach: f64,
    classes: &[u8],
    budget: &Budget,
    visit: &mut dyn FnMut(f64, f64, f64, u8),
) -> Result<Stats, String> {
    visit_around_with(spec, polylines, reach, classes, budget, None, visit)
}

/// [`visit_around`], saying how far it has got in `progress` (a
/// project's cloud; a COPC file or tiles count the points visited only).
pub fn visit_around_with(
    spec: &str,
    polylines: &[Vec<[f64; 2]>],
    reach: f64,
    classes: &[u8],
    budget: &Budget,
    progress: Option<&ReadProgress>,
    visit: &mut dyn FnMut(f64, f64, f64, u8),
) -> Result<Stats, String> {
    let source = of_spec::open_whole(spec)?;
    let corridor = Corridor::new(polylines, reach);
    source.visit_with(Some(&corridor), Some(classes), budget, progress, visit)
}

/// How far a read has got (decided 2026-10-27: a progress bar in the
/// clearance windows): the points of the blocks to read (known once they
/// are listed, 0 before or when the source cannot tell) and of those
/// decoded so far; the points handed on. Shared with the window showing
/// it.
#[derive(Debug, Default)]
pub struct ReadProgress {
    /// Points of the blocks to read.
    pub total: AtomicU64,
    /// Points of the blocks decoded so far.
    pub done: AtomicU64,
    /// Points handed to the visitor so far.
    pub visited: AtomicU64,
}

impl ReadProgress {
    /// The share done (0–1), when the total is known.
    pub fn share(&self) -> Option<f64> {
        let total = self.total.load(Ordering::Relaxed);
        (total > 0).then(|| (self.done.load(Ordering::Relaxed) as f64 / total as f64).min(1.0))
    }
}

/// A block read at a level of detail: its summary and the counts of its
/// stored levels.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BlockLod {
    /// Chunk x.
    pub cx: i64,
    /// Chunk y.
    pub cy: i64,
    /// Class.
    pub class: u8,
    /// Points (level 0).
    pub count: u64,
    /// Lowest point, scale units.
    pub z0: i64,
    /// Highest point, scale units, when its levels are stored.
    pub z1: Option<i64>,
    /// Points of levels 1 to [`LOD_LEVELS`] when stored.
    pub levels: Option<[u64; LOD_LEVELS as usize]>,
}

/// The project file's point clouds.
pub struct Store {
    conn: Connection,
    /// Opened to read it only ([`Store::open_read_only`]).
    read_only: bool,
    /// Read as a file that does not change: where it is and as it was.
    immutable: Option<(PathBuf, FileNow)>,
}

impl fmt::Debug for Store {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Store").finish_non_exhaustive()
    }
}

/// Takes a decoded point (with its class and its block's corridor) and
/// says whether it took it.
type BlockVisitor<'a> = dyn FnMut([f64; 3], u8, Option<&Corridor>) -> bool + 'a;

/// A chunk size made a whole number (at least one) of `scale` units: the
/// blocks' points are integers relative to their chunk, so every chunk
/// edge must fall on the scale's grid.
fn whole_chunk(chunk_size: f64, scale: f64) -> f64 {
    (chunk_size / scale).round().max(1.0) * scale
}

/// The plan box of chunk `(cx, cy)` of `size` m (lower and upper corner).
fn chunk_box((cx, cy): (i64, i64), size: f64) -> ([f64; 2], [f64; 2]) {
    (
        [cx as f64 * size, cy as f64 * size],
        [(cx as f64 + 1.0) * size, (cy as f64 + 1.0) * size],
    )
}

/// A block selected for reading: id, chunk x and y, class, count, z0, the
/// corridor near its chunk (none: every point).
type Selected = (
    i64,
    i64,
    i64,
    u8,
    usize,
    i64,
    Option<std::sync::Arc<Corridor>>,
);

/// A block's point count from column `idx` of a row: 0 to
/// [`codec::MAX_BLOCK_POINTS`], else an error (a damaged database).
fn count_at(r: &rusqlite::Row<'_>, idx: usize) -> rusqlite::Result<usize> {
    let v: i64 = r.get(idx)?;
    codec::block_count(v).map_err(|_| rusqlite::Error::IntegralValueOutOfRange(idx, v))
}

/// A stored block: id, count, z0, coordinates, intensities, returns.
type StoredBlock = (i64, i64, i64, Vec<u8>, Option<Vec<u8>>, Option<Vec<u8>>);

/// Moves points in place (e.g. an `ohl_crs::Transformation`).
pub type Move<'a> = &'a dyn Fn(&mut [[f64; 3]]) -> Result<(), String>;

/// A block's columns as stored: xyz, intensities, returns.
type BlockColumns = (Vec<u8>, Option<Vec<u8>>, Option<Vec<u8>>);

/// The tables that hold the points themselves, whatever build made the file:
/// nearly all of a project with LiDAR. What a copy without its points leaves
/// out; the clouds' names, sources and notes are in others.
pub const POINT_TABLES: [&str; 4] = [
    "pointcloud_block",
    "pointcloud_lod",
    "pointcloud_digest",
    "pointcloud_withheld",
];

/// The tables a point cloud is kept in, by name with their columns.
const TABLES: [(&str, &str); 4] = [
    (
        "pointcloud",
        "id INTEGER PRIMARY KEY, name TEXT NOT NULL UNIQUE, crs TEXT NOT NULL DEFAULT '', \
         scale REAL NOT NULL, chunk_size REAL NOT NULL, class_scheme TEXT, \
         points INTEGER NOT NULL DEFAULT 0, \
         xmin REAL, ymin REAL, zmin REAL, xmax REAL, ymax REAL, zmax REAL, \
         created TEXT NOT NULL DEFAULT (datetime('now'))",
    ),
    (
        "pointcloud_source",
        "cloud INTEGER NOT NULL REFERENCES pointcloud(id) ON DELETE CASCADE, \
         path TEXT NOT NULL, points INTEGER NOT NULL, \
         imported TEXT NOT NULL DEFAULT (datetime('now'))",
    ),
    (
        "pointcloud_block",
        "id INTEGER PRIMARY KEY, \
         cloud INTEGER NOT NULL REFERENCES pointcloud(id) ON DELETE CASCADE, \
         cx INTEGER NOT NULL, cy INTEGER NOT NULL, class INTEGER NOT NULL, \
         count INTEGER NOT NULL, z0 INTEGER NOT NULL, \
         xyz BLOB NOT NULL, intensity BLOB, returns BLOB, \
         UNIQUE (cloud, cx, cy, class)",
    ),
    (
        "pointcloud_lod",
        "block INTEGER NOT NULL REFERENCES pointcloud_block(id) ON DELETE CASCADE, \
         level INTEGER NOT NULL, count INTEGER NOT NULL, z1 INTEGER NOT NULL, \
         xyz BLOB NOT NULL, \
         PRIMARY KEY (block, level)",
    ),
];

/// A file's size and the time it was changed last.
#[derive(Debug, Clone, PartialEq, Eq)]
struct FileNow(u64, std::time::SystemTime);

impl FileNow {
    fn of(path: &Path) -> Result<Self, StoreError> {
        let at = |e: std::io::Error| err(format!("{}: {e}", path.display()));
        let of = std::fs::metadata(path).map_err(at)?;
        Ok(Self(of.len(), of.modified().map_err(at)?))
    }
}

/// Points of one block being imported (absolute integer coordinates).
#[derive(Default)]
struct Pending {
    x: Vec<i64>,
    y: Vec<i64>,
    z: Vec<i64>,
    intensity: Vec<u16>,
    returns: Vec<u8>,
}

impl Pending {
    /// Keeps the points whose `keep` is true, in their order.
    fn retain(&mut self, keep: &[bool]) {
        fn pick<T: Copy>(v: &mut Vec<T>, keep: &[bool]) {
            let mut k = keep.iter();
            v.retain(|_| *k.next().expect("one per point"));
        }
        pick(&mut self.x, keep);
        pick(&mut self.y, keep);
        pick(&mut self.z, keep);
        pick(&mut self.intensity, keep);
        pick(&mut self.returns, keep);
    }
}

impl Store {
    /// Opens (or creates) the project file and its point-cloud tables.
    pub fn open(path: &Path) -> Result<Self, StoreError> {
        let conn = ohl_project_file::open(path).map_err(StoreError)?;
        conn.execute_batch(
            "PRAGMA journal_mode = WAL;
             PRAGMA synchronous = NORMAL;
             CREATE TABLE IF NOT EXISTS ols_meta (key TEXT PRIMARY KEY, value TEXT NOT NULL);",
        )?;
        for (name, columns) in TABLES {
            conn.execute_batch(&format!("CREATE TABLE IF NOT EXISTS {name} ({columns});"))?;
        }
        conn.execute_batch("PRAGMA foreign_keys = ON;")?;
        let version: Option<String> = conn
            .query_row(
                "SELECT value FROM ols_meta WHERE key = 'pointcloud_schema'",
                [],
                |r| r.get(0),
            )
            .optional()?;
        match version.as_deref().map(str::parse::<u32>) {
            None => {
                conn.execute(
                    "INSERT INTO ols_meta (key, value) VALUES ('pointcloud_schema', ?1)",
                    params![SCHEMA_VERSION.to_string()],
                )?;
            }
            Some(Ok(v)) if v <= SCHEMA_VERSION => {}
            Some(_) => {
                return Err(err(format!(
                    "{}: point-cloud schema newer than supported ({SCHEMA_VERSION})",
                    path.display()
                )));
            }
        }
        let store = Self {
            conn,
            read_only: false,
            immutable: None,
        };
        // A store without blocks yet gets the index of its blocks now (at
        // no cost; SQLite keeps it as blocks come).
        if !store.has_index()? {
            let empty: bool = store.conn.query_row(
                "SELECT NOT EXISTS (SELECT 1 FROM pointcloud_block)",
                [],
                |r| r.get(0),
            )?;
            if empty {
                store.conn.execute_batch(BLOCK_INDEX)?;
            }
        }
        Ok(store)
    }

    /// Opens the existing project file at `path` to read its points only
    /// (2026-12-30: `ohl line`): nothing of it is written, neither its bytes
    /// nor a `-wal` or `-shm` beside it ([`ohl_project_file::open_read_only`]).
    /// A table an earlier build's file does not have is empty here, in this
    /// connection's memory alone. What writes fails.
    ///
    /// A file no program has open is read as one that does not change: that
    /// it did not is for the reader to look at ([`Store::unchanged`];
    /// [`CloudSource`] does at every reading).
    pub fn open_read_only(path: &Path) -> Result<Self, StoreError> {
        let as_it_was = FileNow::of(path)?;
        let (conn, immutable) = ohl_project_file::open_as_it_is(path).map_err(StoreError)?;
        conn.execute_batch("PRAGMA temp_store = MEMORY;")?;
        let has = |name: &str| -> Result<bool, StoreError> {
            let mut stmt = conn
                .prepare_cached("SELECT 1 FROM sqlite_master WHERE type = 'table' AND name = ?1")?;
            Ok(stmt.exists([name])?)
        };
        if has("ols_meta")? {
            let version: Option<String> = conn
                .query_row(
                    "SELECT value FROM ols_meta WHERE key = 'pointcloud_schema'",
                    [],
                    |r| r.get(0),
                )
                .optional()?;
            if version.is_some_and(|v| v.parse::<u32>().map_or(true, |v| v > SCHEMA_VERSION)) {
                return Err(err(format!(
                    "{}: point-cloud schema newer than supported ({SCHEMA_VERSION})",
                    path.display()
                )));
            }
        }
        for (name, columns) in TABLES {
            if !has(name)? {
                conn.execute_batch(&format!("CREATE TEMP TABLE {name} ({columns});"))?;
            }
        }
        Ok(Self {
            conn,
            read_only: true,
            immutable: immutable.then(|| (path.to_owned(), as_it_was)),
        })
    }

    /// Whether the file is opened to read it only.
    pub fn is_read_only(&self) -> bool {
        self.read_only
    }

    /// Refused where the file, read as one that does not change
    /// ([`Store::open_read_only`]), was written since: what was read of it may
    /// then be partly of before and partly of after. (Any other sees one state
    /// whatever is written.) Cost: a look at the file's size and time.
    pub fn unchanged(&self) -> Result<(), StoreError> {
        match &self.immutable {
            Some((path, as_it_was)) if FileNow::of(path)? != *as_it_was => Err(err(format!(
                "NOT CHECKED: {} was changed by another program while its points were being \
                 read, so what was read may be partly of before and partly of after: run again",
                path.display()
            ))),
            _ => Ok(()),
        }
    }

    /// Whether the file has the index of its blocks ([`BLOCK_INDEX`]).
    pub fn has_index(&self) -> Result<bool, StoreError> {
        let n: i64 = self.conn.query_row(
            "SELECT COUNT(*) FROM sqlite_master WHERE type = 'index'
             AND name IN ('pointcloud_block_place', 'pointcloud_lod_count')",
            [],
            |r| r.get(0),
        )?;
        Ok(n == 2)
    }

    /// Makes the index of the blocks ([`BLOCK_INDEX`]) where the file has
    /// none (a file of a build before 2026-12-18); whether it was made now.
    ///
    /// Cost: one read of every block's row, as one look over the list of
    /// blocks without it took (some 5 s for 10⁹ points read from the disk,
    /// 0.3 s from memory); the index is some 5 MB per 10⁹ points. It
    /// writes to the file: refused on one that cannot be written.
    pub fn index_blocks(&self) -> Result<bool, StoreError> {
        if self.has_index()? {
            return Ok(false);
        }
        self.conn.execute_batch(BLOCK_INDEX)?;
        Ok(true)
    }

    /// The point clouds in the project.
    pub fn clouds(&self) -> Result<Vec<CloudInfo>, StoreError> {
        clouds_in(&self.conn)
    }

    /// The cloud named `name`, or the only cloud when `name` is `None`.
    pub fn cloud(&self, name: Option<&str>) -> Result<CloudInfo, StoreError> {
        let clouds = self.clouds()?;
        match name {
            Some(n) => clouds
                .into_iter()
                .find(|c| c.name == n)
                .ok_or_else(|| err(format!("no point cloud \"{n}\""))),
            None if clouds.len() == 1 => Ok(clouds.into_iter().next().expect("one")),
            None if clouds.is_empty() => Err(err("the project has no point cloud")),
            None => Err(err(format!(
                "several point clouds ({}): choose one by name",
                clouds
                    .iter()
                    .map(|c| c.name.as_str())
                    .collect::<Vec<_>>()
                    .join(", ")
            ))),
        }
    }

    /// Keeps notes with a cloud (what its import warned about: a
    /// coordinate system not given in the files, taken as the project's).
    /// The table `pointcloud_note` is made when the first note is kept
    /// (an optional table of schema 2: files without it read as before).
    pub fn add_notes(&self, cloud: &CloudInfo, notes: &[String]) -> Result<(), StoreError> {
        if notes.is_empty() {
            return Ok(());
        }
        self.conn.execute_batch(
            "CREATE TABLE IF NOT EXISTS pointcloud_note (
                 cloud INTEGER NOT NULL REFERENCES pointcloud(id) ON DELETE CASCADE,
                 note TEXT NOT NULL,
                 added TEXT NOT NULL DEFAULT (datetime('now')))",
        )?;
        for n in notes {
            self.conn.execute(
                "INSERT INTO pointcloud_note (cloud, note) VALUES (?1, ?2)",
                params![cloud.id, n],
            )?;
        }
        Ok(())
    }

    /// The files a cloud was imported from, as their paths were then
    /// (oldest first; points imported otherwise — a COPC file, a test —
    /// leave none). Where they still are, what the store does not keep can
    /// be read from them (the points' time stamps:
    /// `ohl_lidar::scan_time`; decided 2026-12-08).
    pub fn sources(&self, cloud: &CloudInfo) -> Result<Vec<PathBuf>, StoreError> {
        let paths: Vec<String> = self
            .conn
            .prepare("SELECT path FROM pointcloud_source WHERE cloud = ?1 ORDER BY rowid")?
            .query_map(params![cloud.id], |r| r.get(0))?
            .collect::<Result<_, _>>()?;
        Ok(paths.into_iter().map(PathBuf::from).collect())
    }

    /// The notes kept with a cloud ([`Store::add_notes`]), oldest first.
    pub fn notes(&self, cloud: &CloudInfo) -> Result<Vec<String>, StoreError> {
        if !self.has_notes_table()? {
            return Ok(Vec::new());
        }
        let notes = self
            .conn
            .prepare("SELECT note FROM pointcloud_note WHERE cloud = ?1 ORDER BY rowid")?
            .query_map(params![cloud.id], |r| r.get(0))?
            .collect::<Result<_, _>>()?;
        Ok(notes)
    }

    fn has_notes_table(&self) -> Result<bool, StoreError> {
        Ok(self
            .conn
            .query_row(
                "SELECT 1 FROM sqlite_master WHERE type = 'table' AND name = 'pointcloud_note'",
                [],
                |_| Ok(()),
            )
            .optional()?
            .is_some())
    }

    /// Removes a point cloud and its blocks.
    pub fn delete_cloud(&self, name: &str) -> Result<(), StoreError> {
        self.conn
            .execute("DELETE FROM pointcloud WHERE name = ?1", params![name])?;
        Ok(())
    }

    /// Withheld points per class of a cloud ([`edit`]; none when nothing
    /// was ever withheld). Cost: a sum over the cloud's withheld blocks.
    pub fn withheld_counts(&self, cloud: &CloudInfo) -> Result<Vec<(u8, u64)>, StoreError> {
        if !edit::has_withheld_table(&self.conn)? {
            return Ok(Vec::new());
        }
        let mut stmt = self.conn.prepare(
            "SELECT class, SUM(count) FROM pointcloud_withheld WHERE cloud = ?1
             GROUP BY class ORDER BY class",
        )?;
        let rows = stmt.query_map(params![cloud.id], |r| {
            Ok((r.get::<_, i64>(0)? as u8, r.get::<_, i64>(1)? as u64))
        })?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    /// The number of withheld points of a cloud ([`Store::withheld_counts`]
    /// summed).
    pub fn withheld(&self, cloud: &CloudInfo) -> Result<u64, StoreError> {
        Ok(self.withheld_counts(cloud)?.iter().map(|c| c.1).sum())
    }

    /// The withheld blocks of a cloud: chunk x, chunk y, class, count
    /// (none when nothing was ever withheld).
    pub fn withheld_blocks(
        &self,
        cloud: &CloudInfo,
    ) -> Result<Vec<(i64, i64, u8, u64)>, StoreError> {
        if !edit::has_withheld_table(&self.conn)? {
            return Ok(Vec::new());
        }
        let mut stmt = self.conn.prepare(
            "SELECT cx, cy, class, count FROM pointcloud_withheld WHERE cloud = ?1
             ORDER BY cx, cy, class",
        )?;
        let rows = stmt.query_map(params![cloud.id], |r| {
            Ok((
                r.get(0)?,
                r.get(1)?,
                r.get::<_, i64>(2)? as u8,
                r.get::<_, i64>(3)? as u64,
            ))
        })?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    /// Points per class of a cloud (withheld points not counted:
    /// [`Store::withheld_counts`]).
    pub fn class_counts(&self, cloud: &CloudInfo) -> Result<Vec<(u8, u64)>, StoreError> {
        let mut stmt = self.conn.prepare(
            "SELECT class, SUM(count) FROM pointcloud_block WHERE cloud = ?1 GROUP BY class ORDER BY class",
        )?;
        let rows = stmt.query_map(params![cloud.id], |r| {
            Ok((r.get::<_, i64>(0)? as u8, r.get::<_, i64>(1)? as u64))
        })?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    /// The points per class of a cloud and its withheld points per class
    /// ([`Store::class_counts`], [`Store::withheld_counts`]), both of one
    /// state of the file: a change of points written meanwhile, by this
    /// program or another, is in both or in neither.
    ///
    /// Cost: one look over the index of the blocks (0.09 s for 553 000
    /// blocks already read from the disk, 2026-12-25);
    /// [`Store::interrupter`] ends it early.
    pub fn counts(&self, cloud: &CloudInfo) -> Result<Counts, StoreError> {
        let one = self.conn.unchecked_transaction()?;
        let counts = Counts {
            classes: self.class_counts(cloud)?,
            withheld: self.withheld_counts(cloud)?,
        };
        one.finish()?;
        Ok(counts)
    }

    /// Ends what this store is reading or writing, from another thread
    /// ([`Interrupter::interrupt`]).
    pub fn interrupter(&self) -> Interrupter {
        Interrupter(std::sync::Arc::new(self.conn.get_interrupt_handle()))
    }

    /// Points per tile of `level` of the project's chunk grid — what a
    /// viewer or a server streams by (ADR-0008). Each block counts in the
    /// tile holding its chunk's centre; `exact` tells whether the chunks
    /// nest in the tiles (the tile width a whole multiple of the chunk
    /// size, origins on the chunk grid — true for the default 64 m chunks
    /// and tiles from 64 m up).
    pub fn tiles(
        &self,
        cloud: &CloudInfo,
        grid: &ohl_core::grid::Grid,
        level: i8,
    ) -> Result<TileCounts, StoreError> {
        let c = cloud.chunk_size;
        let whole = |v: f64| (v - v.round()).abs() < 1e-9;
        let ratio = grid.tile_size(level) / c;
        let exact =
            ratio >= 1.0 && whole(ratio) && whole(grid.origin[0] / c) && whole(grid.origin[1] / c);
        let mut stmt = self.conn.prepare(
            "SELECT cx, cy, SUM(count) FROM pointcloud_block WHERE cloud = ?1 GROUP BY cx, cy",
        )?;
        let rows = stmt.query_map(params![cloud.id], |r| {
            Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, i64>(1)?,
                r.get::<_, i64>(2)?,
            ))
        })?;
        let mut counts: std::collections::BTreeMap<ohl_core::grid::Tile, u64> =
            std::collections::BTreeMap::new();
        for row in rows {
            let (cx, cy, n) = row?;
            let centre = [(cx as f64 + 0.5) * c, (cy as f64 + 0.5) * c];
            *counts.entry(grid.tile_at(level, centre)).or_default() += n as u64;
        }
        Ok(TileCounts {
            tiles: counts.into_iter().collect(),
            exact,
        })
    }

    /// Writes the points of `cloud` to a COPC file ([`copc::write_copc`]):
    /// `classes` and `area` as for [`Store::export_las`]; intensities and
    /// returns as imported.
    ///
    /// Cost: decoding (~50 ns per point), building the octree and LAZ
    /// compression (~1 µs per point); memory: every point exported (32
    /// bytes each — 10⁸ points need 3.2 GB). Exit clause: `budget`; the
    /// file is then removed.
    pub fn export_copc(
        &self,
        cloud: &CloudInfo,
        path: &Path,
        classes: Option<&[u8]>,
        area: Option<([f64; 2], [f64; 2])>,
        budget: &Budget,
    ) -> Result<copc::CopcWritten, StoreError> {
        let run = budget.start();
        let mut wanted = [true; 256];
        if let Some(cs) = classes {
            wanted = [false; 256];
            for &c in cs {
                wanted[c as usize] = true;
            }
        }
        let c = cloud.chunk_size;
        let (cx, cy) = match area {
            Some((lo, hi)) => (
                [(lo[0] / c).floor() as i64, (hi[0] / c).floor() as i64],
                [(lo[1] / c).floor() as i64, (hi[1] / c).floor() as i64],
            ),
            None => ([i64::MIN, i64::MAX], [i64::MIN, i64::MAX]),
        };
        let mut stmt = self.conn.prepare(
            "SELECT cx, cy, class, count, z0, xyz, intensity, returns FROM pointcloud_block
             WHERE cloud = ?1 AND cx BETWEEN ?2 AND ?3 AND cy BETWEEN ?4 AND ?5",
        )?;
        let mut rows = stmt.query(params![cloud.id, cx[0], cx[1], cy[0], cy[1]])?;
        let units = (c / cloud.scale).round() as i64;
        let s = cloud.scale;
        let mut points = Vec::new();
        while let Some(r) = rows.next()? {
            run.check()
                .map_err(|stop| err(format!("stopped: {stop}")))?;
            let class = r.get::<_, i64>(2)? as u8;
            if !wanted[class as usize] {
                continue;
            }
            let (bx, by, n, z0): (i64, i64, usize, i64) =
                (r.get(0)?, r.get(1)?, count_at(r, 3)?, r.get(4)?);
            let (x, y, z) = Columns::decode_xyz(&r.get::<_, Vec<u8>>(5)?, n).map_err(err)?;
            let intensity = match r.get::<_, Option<Vec<u8>>>(6)? {
                Some(b) => Columns::decode_intensity(&b, n).map_err(err)?,
                None => vec![0; n],
            };
            let returns = match r.get::<_, Option<Vec<u8>>>(7)? {
                Some(b) => Columns::decode_returns(&b, n).map_err(err)?,
                None => vec![0x11; n],
            };
            for i in 0..n {
                let p = [
                    (bx * units + x[i] as i64) as f64 * s,
                    (by * units + y[i] as i64) as f64 * s,
                    (z0 + z[i] as i64) as f64 * s,
                ];
                if let Some((lo, hi)) = area
                    && !(p[0] >= lo[0] && p[0] < hi[0] && p[1] >= lo[1] && p[1] < hi[1])
                {
                    continue;
                }
                points.push(LidarPoint {
                    x: p[0],
                    y: p[1],
                    z: p[2],
                    class,
                    intensity: intensity[i],
                    return_number: (returns[i] >> 4).max(1),
                    number_of_returns: (returns[i] & 0x0f).max(1),
                });
            }
        }
        copc::write_copc(path, &points, s, budget).map_err(err)
    }

    /// Writes the points of `cloud` to a LAS file, or LAZ when `path` ends
    /// in `.laz`: LAS 1.4, point format 6 (classes 0–255), the cloud's
    /// coordinate scale, intensities and return numbers as imported.
    /// `classes`: only these (all without them); `area`: only points in this
    /// rectangle (min, max; x, y). `progress(points written, points to
    /// read)` after every block.
    ///
    /// Cost: decoding (~50 ns per point) and, for LAZ, compressing (~1 µs
    /// per point: 100 million points in about 2 min). Exit clause: `budget`,
    /// checked per block; the file is then incomplete and removed.
    pub fn export_las(
        &self,
        cloud: &CloudInfo,
        path: &Path,
        classes: Option<&[u8]>,
        area: Option<([f64; 2], [f64; 2])>,
        budget: &Budget,
        mut progress: impl FnMut(u64, u64),
    ) -> Result<Stats, StoreError> {
        let _one = importing::one_state(&self.conn)?;
        let run = budget.start();
        let mut wanted = [true; 256];
        if let Some(cs) = classes {
            wanted = [false; 256];
            for &c in cs {
                wanted[c as usize] = true;
            }
        }
        let c = cloud.chunk_size;
        let (cx, cy) = match area {
            Some((lo, hi)) => (
                [(lo[0] / c).floor() as i64, (hi[0] / c).floor() as i64],
                [(lo[1] / c).floor() as i64, (hi[1] / c).floor() as i64],
            ),
            None => ([i64::MIN, i64::MAX], [i64::MIN, i64::MAX]),
        };
        let mut stmt = self.conn.prepare(
            "SELECT id, cx, cy, class, count, z0 FROM pointcloud_block
             WHERE cloud = ?1 AND cx BETWEEN ?2 AND ?3 AND cy BETWEEN ?4 AND ?5
             ORDER BY cx, cy, class",
        )?;
        let blocks: Vec<(i64, i64, i64, u8, usize, i64)> = stmt
            .query_map(params![cloud.id, cx[0], cx[1], cy[0], cy[1]], |r| {
                Ok((
                    r.get(0)?,
                    r.get(1)?,
                    r.get(2)?,
                    r.get::<_, i64>(3)? as u8,
                    count_at(r, 4)?,
                    r.get(5)?,
                ))
            })?
            .collect::<Result<_, _>>()?;
        let blocks: Vec<_> = blocks
            .into_iter()
            .filter(|b| wanted[b.3 as usize])
            .collect();
        let total: u64 = blocks.iter().map(|b| b.4 as u64).sum();
        // Offsets: the lower corner of what is written, on the scale.
        let s = cloud.scale;
        let low = |k: usize| -> f64 {
            let v = match (area, k) {
                (Some((lo, _)), 0 | 1) => lo[k],
                _ => match k {
                    0 => blocks.iter().map(|b| b.1).min().unwrap_or(0) as f64 * c,
                    1 => blocks.iter().map(|b| b.2).min().unwrap_or(0) as f64 * c,
                    _ => blocks.iter().map(|b| b.5).min().unwrap_or(0) as f64 * s,
                },
            };
            (v / s).floor() * s
        };
        let mut builder = las::Builder::from((1, 4));
        builder.point_format = las::point::Format::new(6).map_err(|e| err(e.to_string()))?;
        builder.point_format.is_compressed = path
            .extension()
            .is_some_and(|e| e.eq_ignore_ascii_case("laz"));
        builder.generating_software = format!("OpenOHL {}", env!("CARGO_PKG_VERSION"));
        for (k, t) in [
            &mut builder.transforms.x,
            &mut builder.transforms.y,
            &mut builder.transforms.z,
        ]
        .into_iter()
        .enumerate()
        {
            t.scale = s;
            t.offset = low(k);
        }
        let header = builder.into_header().map_err(|e| err(e.to_string()))?;
        let mut writer = las::Writer::from_path(path, header)
            .map_err(|e| err(format!("{}: {e}", path.display())))?;
        let mut stats = Stats::default();
        let units = (c / s).round() as i64;
        let mut blob = self
            .conn
            .prepare("SELECT xyz, intensity, returns FROM pointcloud_block WHERE id = ?1")?;
        let result = (|| -> Result<(), StoreError> {
            for (id, cx, cy, class, n, z0) in &blocks {
                run.check()
                    .map_err(|stop| err(format!("stopped: {stop}")))?;
                let (xyz, intensity, returns): (Vec<u8>, Option<Vec<u8>>, Option<Vec<u8>>) =
                    blob.query_row(params![id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?;
                let (x, y, z) = Columns::decode_xyz(&xyz, *n).map_err(err)?;
                let intensity = match &intensity {
                    Some(b) => Columns::decode_intensity(b, *n).map_err(err)?,
                    None => vec![0; *n],
                };
                let returns = match &returns {
                    Some(b) => Columns::decode_returns(b, *n).map_err(err)?,
                    None => vec![0x11; *n],
                };
                // Class 12 is "overlap" to the las crate: written as code 12.
                let classification = las::point::Classification::new(*class)
                    .unwrap_or(las::point::Classification::Reserved(*class));
                stats.read += 1;
                for i in 0..*n {
                    let p = [
                        (cx * units + x[i] as i64) as f64 * s,
                        (cy * units + y[i] as i64) as f64 * s,
                        (z0 + z[i] as i64) as f64 * s,
                    ];
                    if let Some((lo, hi)) = area
                        && !(p[0] >= lo[0] && p[0] < hi[0] && p[1] >= lo[1] && p[1] < hi[1])
                    {
                        continue;
                    }
                    let r = returns[i];
                    writer
                        .write_point(las::Point {
                            x: p[0],
                            y: p[1],
                            z: p[2],
                            intensity: intensity[i],
                            return_number: (r >> 4).max(1),
                            number_of_returns: (r & 0x0f).max(1),
                            classification,
                            gps_time: Some(0.0),
                            ..Default::default()
                        })
                        .map_err(|e| err(e.to_string()))?;
                    stats.points_visited += 1;
                }
                stats.points_read += *n as u64;
                progress(stats.points_visited, total);
            }
            writer.close().map_err(|e| err(e.to_string()))?;
            Ok(())
        })();
        if let Err(e) = result {
            drop(writer);
            let _ = std::fs::remove_file(path);
            return Err(e);
        }
        Ok(stats)
    }

    /// Imports LAS/LAZ tiles into the cloud `name` (created if missing,
    /// with `crs`, `class_scheme` text, `chunk_size` and `scale`; an
    /// existing cloud keeps its settings and gets the points added).
    /// Points of a block already in the store are merged with it.
    ///
    /// Levels of detail are built for the new blocks at the end
    /// ([`Store::build_lod`]).
    ///
    /// Cost: dominated by LAZ decompression (~1 min per 10⁸ points; the
    /// levels add ~30 ns per point); one transaction per tile. Exit
    /// clause: `budget` for each tile by itself (and for what is made of
    /// all of them at the end), checked per batch: a survey of many tiles
    /// may take longer.
    #[allow(clippy::too_many_arguments)]
    pub fn import_tiles(
        &mut self,
        name: &str,
        tiles: &[PathBuf],
        crs: &str,
        class_scheme: Option<&str>,
        chunk_size: f64,
        scale: f64,
        budget: &Budget,
        progress: impl FnMut(usize, &Path, u64),
    ) -> Result<(CloudInfo, Stats), StoreError> {
        self.import_tiles_moved(
            name,
            tiles,
            crs,
            class_scheme,
            chunk_size,
            scale,
            None,
            budget,
            progress,
        )
    }

    /// [`Store::import_tiles`], each point first moved by `moved` (e.g. an
    /// `ohl_crs::Transformation` from the files' coordinate system into
    /// the project's), in batches of 65 536 points, then rounded to the
    /// scale.
    ///
    /// Cost: that of the import, and ~1 µs per point moved.
    #[allow(clippy::too_many_arguments)]
    pub fn import_tiles_moved(
        &mut self,
        name: &str,
        tiles: &[PathBuf],
        crs: &str,
        class_scheme: Option<&str>,
        chunk_size: f64,
        scale: f64,
        moved: Option<Move<'_>>,
        budget: &Budget,
        progress: impl FnMut(usize, &Path, u64),
    ) -> Result<(CloudInfo, Stats), StoreError> {
        let (cloud, stats, _) = self.import_tiles_with(
            name,
            tiles,
            crs,
            class_scheme,
            chunk_size,
            scale,
            moved,
            overlap::Overlap::AddAll,
            budget,
            progress,
        )?;
        Ok((cloud, stats))
    }

    /// [`Store::import_tiles_moved`], doing `overlap` where the files
    /// overlap the points already stored ([`overlap`], O41 C5): every
    /// point added, a point already stored exactly not added again, or
    /// the stored points in the files' footprints withheld first. Returns
    /// what it skipped or withheld per class.
    ///
    /// Cost: that of the import; skipping duplicates compares each new
    /// point with the stored points of its block (decoded anyway to merge
    /// them); replacing first selects and withholds the stored points in
    /// the footprints ([`Store::withhold_footprints`]).
    #[allow(clippy::too_many_arguments)]
    pub fn import_tiles_with(
        &mut self,
        name: &str,
        tiles: &[PathBuf],
        crs: &str,
        class_scheme: Option<&str>,
        chunk_size: f64,
        scale: f64,
        moved: Option<Move<'_>>,
        overlap: overlap::Overlap,
        budget: &Budget,
        mut progress: impl FnMut(usize, &Path, u64),
    ) -> Result<(CloudInfo, Stats, overlap::Overlapped), StoreError> {
        let cloud = self.cloud_for_import(name, crs, class_scheme, chunk_size, scale)?;
        let mut stats = Stats::default();
        let mut done = overlap::Overlapped::default();
        let files: Vec<String> = tiles.iter().map(|t| importing::place(t)).collect();
        let before = self.begin_import(&cloud, &files)?;
        if overlap == overlap::Overlap::Replace && cloud.points > 0 {
            let withheld = overlap::footprints(tiles, moved)
                .and_then(|feet| self.withhold_footprints(&cloud, &feet, budget));
            done.withheld = match withheld {
                Ok(n) => n,
                // (It says what it withheld.)
                Err(e) => {
                    self.import_stopped(&cloud, &files, &before)?;
                    return Err(e);
                }
            };
        }
        let skip = overlap == overlap::Overlap::SkipDuplicates;
        for (k, tile) in tiles.iter().enumerate() {
            if let Some(last) = files.last() {
                self.still_under_way(&cloud, last)?;
            }
            let taken = read_tile(&cloud, tile, moved, budget).and_then(|(pending, n)| {
                self.write_pending(
                    &cloud,
                    pending,
                    Some((tile, n)),
                    skip.then_some(&mut done.skipped),
                )?;
                Ok(n)
            });
            let n = match taken {
                Ok(n) => n,
                Err(e) => return Err(self.stopped_midway(&cloud, tiles, k, &before, &done, e)),
            };
            stats.read += 1;
            stats.points_read += n;
            progress(k, tile, n);
        }
        self.update_summary(&cloud)?;
        self.build_lod(&cloud, budget, |_, _| {})?;
        // A file imported into opens as one opened before: the index of
        // its blocks there (of a file of a build before 2026-12-18 made
        // now, once).
        self.index_blocks()?;
        self.end_import(&cloud, &files)?;
        Ok((self.cloud(Some(name))?, stats, done))
    }

    /// What an import that stopped at file `k` with `why` left in the cloud,
    /// said: the files before it are in (one transaction each) and the
    /// points replaced are withheld already. The cloud's summary, levels
    /// and index are made to agree with that.
    fn stopped_midway(
        &mut self,
        cloud: &CloudInfo,
        tiles: &[PathBuf],
        k: usize,
        before: &[importing::Missing],
        done: &overlap::Overlapped,
        why: StoreError,
    ) -> StoreError {
        let withheld: u64 = done.withheld.values().sum();
        let files: Vec<String> = tiles.iter().map(|t| importing::place(t)).collect();
        if k == 0 && withheld == 0 {
            return match self.import_stopped(cloud, &files, before) {
                Ok(()) => why,
                Err(e) => err(format!("{why}; {e}")),
            };
        }
        let name = |t: &PathBuf| {
            t.file_name()
                .map_or_else(|| t.display().to_string(), |n| n.to_string_lossy().into())
        };
        let mut said = format!("{why}. The import stopped at {}: ", name(&tiles[k]));
        if k == 0 {
            said += "no file is in the cloud";
        } else {
            let list: Vec<String> = tiles[..k].iter().map(name).collect();
            said += &format!("in the cloud already: {}", list.join(", "));
        }
        if withheld > 0 {
            said += &format!(
                "; {withheld} points stored before in the files' area are withheld, although not \
                 every file that replaces them is in: import the remaining files with \"add all\", or \
                 restore the withheld points"
            );
        }
        // (A budget of its own: the import's may be what ran out.)
        let after = self
            .update_summary(cloud)
            .and_then(|()| {
                self.build_lod(
                    cloud,
                    &Budget::new().time_limit(std::time::Duration::from_secs(600)),
                    |_, _| {},
                )
                .map(|_| ())
            })
            .and_then(|()| self.index_blocks().map(|_| ()))
            .and_then(|()| self.import_stopped(cloud, &files, before));
        if let Err(e) = after {
            said += &format!("; the cloud's summary could not be made again: {e}");
        }
        err(said)
    }

    /// Imports points (e.g. read from a COPC file, or made up for a test)
    /// into the cloud `name`, as [`Store::import_tiles`] does: created if
    /// missing, merged with the blocks already there; written every 10
    /// million points, levels of detail built at the end.
    ///
    /// Cost: ~0.3 µs per point (binning, sorting, compressing). Exit
    /// clause: `budget`, checked per batch.
    #[allow(clippy::too_many_arguments)]
    pub fn import_points(
        &mut self,
        name: &str,
        crs: &str,
        class_scheme: Option<&str>,
        chunk_size: f64,
        scale: f64,
        points: impl IntoIterator<Item = LidarPoint>,
        budget: &Budget,
    ) -> Result<(CloudInfo, Stats), StoreError> {
        let cloud = self.cloud_for_import(name, crs, class_scheme, chunk_size, scale)?;
        let mut stats = Stats::default();
        // (Written in parts: not whole until the last is in.)
        let whole = ["the points given".to_owned()];
        self.begin_import(&cloud, &whole)?;
        let written = self.write_points(&cloud, points, budget, &mut stats, &whole[0]);
        self.end_import(&cloud, &whole)?;
        written?;
        Ok((self.cloud(Some(name))?, stats))
    }

    /// The points of [`Store::import_points`] (the file `named`), in parts,
    /// and what is made from them.
    fn write_points(
        &mut self,
        cloud: &CloudInfo,
        points: impl IntoIterator<Item = LidarPoint>,
        budget: &Budget,
        stats: &mut Stats,
        named: &str,
    ) -> Result<(), StoreError> {
        let run = budget.start();
        let mut pending = HashMap::new();
        let mut held = 0usize;
        for p in points {
            add_pending(&mut pending, cloud, &p);
            held += 1;
            stats.points_read += 1;
            if held >= 10_000_000 {
                run.check()
                    .map_err(|stop| err(format!("stopped: {stop}")))?;
                self.write_pending(cloud, std::mem::take(&mut pending), None, None)?;
                self.still_under_way(cloud, named)?;
                stats.read += 1;
                held = 0;
            }
        }
        self.write_pending(cloud, pending, None, None)?;
        self.still_under_way(cloud, named)?;
        stats.read += 1;
        self.update_summary(cloud)?;
        self.build_lod(cloud, budget, |_, _| {})?;
        // A file imported into opens as one opened before: the index of
        // its blocks there (of a file of a build before 2026-12-18 made
        // now, once).
        self.index_blocks()?;
        Ok(())
    }

    /// Moves `cloud` into coordinate system `crs` with `transform` (points
    /// in place, e.g. an `ohl_crs::Transformation`): every point is decoded,
    /// moved and binned again (same chunk size, scale, classes,
    /// intensities and returns), into a new cloud that then takes the old
    /// one's name; the levels of detail are built again. `progress(points
    /// moved, points)` after every block.
    ///
    /// Cost: ~1 µs per point (decoding, the transformation, binning,
    /// compressing, levels); 10⁸ points take a few minutes. Memory: up to
    /// 10 million points held between writes (~300 MB). Exit clause:
    /// `budget`, checked per block; the partial new cloud is then removed
    /// and the old one kept.
    pub fn reproject_cloud(
        &mut self,
        cloud: &CloudInfo,
        crs: &str,
        transform: Move<'_>,
        budget: &Budget,
        mut progress: impl FnMut(u64, u64),
    ) -> Result<CloudInfo, StoreError> {
        // Withheld points would not move with the others (and be lost
        // with the old cloud): refused until they are restored (undo) or,
        // later, purged.
        let withheld = self.withheld(cloud)?;
        if withheld > 0 {
            return Err(err(format!(
                "point cloud \"{}\" has {withheld} withheld points: restore them (undo) before \
                 moving it into another coordinate system",
                cloud.name
            )));
        }
        // Nor would it be known that files of an import are missing.
        if let Some(why) = importing::words(&self.unfinished(cloud)?) {
            return Err(err(why));
        }
        let run = budget.start();
        let temp = format!("{} (moving to {crs})", cloud.name);
        self.delete_cloud(&temp)?;
        let target = self.cloud_for_import(
            &temp,
            crs,
            cloud.class_scheme.as_deref(),
            cloud.chunk_size,
            cloud.scale,
        )?;
        let blocks: Vec<(i64, i64, i64, u8, usize, i64)> = self
            .conn
            .prepare(
                "SELECT id, cx, cy, class, count, z0 FROM pointcloud_block WHERE cloud = ?1
                 ORDER BY cx, cy, class",
            )?
            .query_map(params![cloud.id], |r| {
                Ok((
                    r.get(0)?,
                    r.get(1)?,
                    r.get(2)?,
                    r.get::<_, i64>(3)? as u8,
                    count_at(r, 4)?,
                    r.get(5)?,
                ))
            })?
            .collect::<Result<_, _>>()?;
        let total: u64 = blocks.iter().map(|b| b.4 as u64).sum();
        let (s, units) = (cloud.scale, (cloud.chunk_size / cloud.scale).round() as i64);
        let tunits = (target.chunk_size / target.scale).round() as i64;
        let result = (|| -> Result<(), StoreError> {
            let mut pending: HashMap<(i64, i64, u8), Pending> = HashMap::new();
            let (mut held, mut moved) = (0usize, 0u64);
            for (id, cx, cy, class, n, z0) in &blocks {
                run.check()
                    .map_err(|stop| err(format!("stopped: {stop}")))?;
                let (xyz, intensity, returns): BlockColumns = self.conn.query_row(
                    "SELECT xyz, intensity, returns FROM pointcloud_block WHERE id = ?1",
                    params![id],
                    |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
                )?;
                let (x, y, z) = Columns::decode_xyz(&xyz, *n).map_err(err)?;
                let intensity = match &intensity {
                    Some(b) => Columns::decode_intensity(b, *n).map_err(err)?,
                    None => vec![0; *n],
                };
                let returns = match &returns {
                    Some(b) => Columns::decode_returns(b, *n).map_err(err)?,
                    None => vec![0; *n],
                };
                let mut points: Vec<[f64; 3]> = (0..*n)
                    .map(|i| {
                        [
                            (cx * units + x[i] as i64) as f64 * s,
                            (cy * units + y[i] as i64) as f64 * s,
                            (z0 + z[i] as i64) as f64 * s,
                        ]
                    })
                    .collect();
                transform(&mut points).map_err(err)?;
                let q = |v: f64| (v / target.scale).round() as i64;
                for (i, p) in points.iter().enumerate() {
                    let (x, y, z) = (q(p[0]), q(p[1]), q(p[2]));
                    let b = pending
                        .entry((x.div_euclid(tunits), y.div_euclid(tunits), *class))
                        .or_default();
                    b.x.push(x);
                    b.y.push(y);
                    b.z.push(z);
                    b.intensity.push(intensity[i]);
                    b.returns.push(returns[i]);
                }
                held += n;
                moved += *n as u64;
                if held >= 10_000_000 {
                    self.write_pending(&target, std::mem::take(&mut pending), None, None)?;
                    held = 0;
                }
                progress(moved, total);
            }
            self.write_pending(&target, pending, None, None)?;
            self.conn.execute(
                "INSERT INTO pointcloud_source (cloud, path, points, imported)
                 SELECT ?1, path, points, imported FROM pointcloud_source WHERE cloud = ?2",
                params![target.id, cloud.id],
            )?;
            if self.has_notes_table()? {
                self.conn.execute(
                    "INSERT INTO pointcloud_note (cloud, note, added)
                     SELECT ?1, note, added FROM pointcloud_note WHERE cloud = ?2 ORDER BY rowid",
                    params![target.id, cloud.id],
                )?;
            }
            self.missing_too(cloud, &target)?;
            self.update_summary(&target)?;
            self.build_lod(&target, budget, |_, _| {})?;
            Ok(())
        })();
        if let Err(e) = result {
            let _ = self.delete_cloud(&temp);
            return Err(e);
        }
        let tx = crate::writing(&mut self.conn)?;
        tx.execute("DELETE FROM pointcloud WHERE id = ?1", params![cloud.id])?;
        tx.execute(
            "UPDATE pointcloud SET name = ?2 WHERE id = ?1",
            params![target.id, cloud.name],
        )?;
        tx.commit()?;
        self.cloud(Some(&cloud.name))
    }

    /// The cloud `name` to import into: created with these settings if
    /// missing (an existing one keeps its own).
    fn cloud_for_import(
        &mut self,
        name: &str,
        crs: &str,
        class_scheme: Option<&str>,
        chunk_size: f64,
        scale: f64,
    ) -> Result<CloudInfo, StoreError> {
        if !sizes_fit(chunk_size, scale) {
            return Err(err(
                "chunk size and scale must be positive, chunk/scale < 2³¹",
            ));
        }
        let chunk_size = whole_chunk(chunk_size, scale);
        let existing = self.clouds()?.into_iter().find(|c| c.name == name);
        Ok(match existing {
            Some(c) => c,
            None => {
                self.conn.execute(
                    "INSERT INTO pointcloud (name, crs, scale, chunk_size, class_scheme) VALUES (?1, ?2, ?3, ?4, ?5)",
                    params![name, crs, scale, chunk_size, class_scheme],
                )?;
                self.cloud(Some(name))?
            }
        })
    }

    /// Writes binned points as blocks (merged with those already there),
    /// in one transaction, with the source they came from. With `skip`,
    /// a new point at the same coordinates as a point of its class
    /// already stored is not added (counted there per class, O41 C5).
    fn write_pending(
        &mut self,
        cloud: &CloudInfo,
        pending: HashMap<(i64, i64, u8), Pending>,
        source: Option<(&PathBuf, u64)>,
        mut skip: Option<&mut std::collections::BTreeMap<u8, u64>>,
    ) -> Result<(), StoreError> {
        let units = (cloud.chunk_size / cloud.scale).round() as i64;
        let tx = crate::writing(&mut self.conn)?;
        {
            for ((cx, cy, class), mut b) in pending {
                // Merge with a block from an earlier tile (chunks across
                // tile edges).
                let old: Option<StoredBlock> = tx
                    .query_row(
                        "SELECT id, count, z0, xyz, intensity, returns FROM pointcloud_block
                         WHERE cloud = ?1 AND cx = ?2 AND cy = ?3 AND class = ?4",
                        params![cloud.id, cx, cy, class],
                        |r| {
                            Ok((
                                r.get(0)?,
                                r.get(1)?,
                                r.get(2)?,
                                r.get(3)?,
                                r.get(4)?,
                                r.get(5)?,
                            ))
                        },
                    )
                    .optional()?;
                if let Some((id, count, z0, xyz, intensity, returns)) = &old {
                    let n = codec::block_count(*count).map_err(err)?;
                    let (x, y, z) = Columns::decode_xyz(xyz, n).map_err(err)?;
                    let inten = match intensity {
                        Some(i) => Columns::decode_intensity(i, n).map_err(err)?,
                        None => vec![0; n],
                    };
                    let ret = match returns {
                        Some(r) => Columns::decode_returns(r, n).map_err(err)?,
                        None => vec![0; n],
                    };
                    // The points stored first, then the new ones: among
                    // points at the same place the first imported stays
                    // first (the sort keeps their order).
                    let mut merged = Pending {
                        x: Vec::with_capacity(n + b.x.len()),
                        y: Vec::with_capacity(n + b.x.len()),
                        z: Vec::with_capacity(n + b.x.len()),
                        intensity: inten,
                        returns: ret,
                    };
                    for i in 0..n {
                        merged.x.push(cx * units + x[i] as i64);
                        merged.y.push(cy * units + y[i] as i64);
                        merged.z.push(z0 + z[i] as i64);
                    }
                    if let Some(skipped) = skip.as_deref_mut() {
                        let stored: std::collections::HashSet<(i64, i64, i64)> = (0..n)
                            .map(|i| (merged.x[i], merged.y[i], merged.z[i]))
                            .collect();
                        let keep: Vec<bool> = (0..b.x.len())
                            .map(|i| !stored.contains(&(b.x[i], b.y[i], b.z[i])))
                            .collect();
                        let gone = keep.iter().filter(|k| !**k).count() as u64;
                        if gone > 0 {
                            *skipped.entry(class).or_default() += gone;
                            b.retain(&keep);
                        }
                    }
                    merged.x.append(&mut b.x);
                    merged.y.append(&mut b.y);
                    merged.z.append(&mut b.z);
                    merged.intensity.append(&mut b.intensity);
                    merged.returns.append(&mut b.returns);
                    b = merged;
                    tx.execute("DELETE FROM pointcloud_block WHERE id = ?1", params![id])?;
                }
                let z0 = b.z.iter().copied().min().unwrap_or(0);
                let zmax = b.z.iter().copied().max().unwrap_or(0);
                if zmax - z0 > u32::MAX as i64 {
                    return Err(err("height range of a block exceeds the integer range"));
                }
                let mut columns = Columns {
                    x: b.x.iter().map(|&v| (v - cx * units) as u32).collect(),
                    y: b.y.iter().map(|&v| (v - cy * units) as u32).collect(),
                    z: b.z.iter().map(|&v| (v - z0) as u32).collect(),
                    intensity: b.intensity,
                    returns: b.returns,
                };
                if columns.len() > codec::MAX_BLOCK_POINTS {
                    return Err(err(format!(
                        "more than {} points of one class in one chunk: use a smaller chunk size",
                        codec::MAX_BLOCK_POINTS
                    )));
                }
                let count = columns.len() as i64;
                let (xyz, intensity, returns) = columns.encode().map_err(err)?;
                tx.execute(
                    "INSERT INTO pointcloud_block (cloud, cx, cy, class, count, z0, xyz, intensity, returns)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
                    params![cloud.id, cx, cy, class, count, z0, xyz, intensity, returns],
                )?;
            }
            if let Some((tile, n)) = source {
                tx.execute(
                    "INSERT INTO pointcloud_source (cloud, path, points) VALUES (?1, ?2, ?3)",
                    params![cloud.id, tile.display().to_string(), n as i64],
                )?;
                importing::came(&tx, cloud, &importing::place(tile))?;
            }
        }
        tx.commit()?;
        Ok(())
    }

    /// Whether every block of `cloud` has its levels of detail stored.
    pub fn has_lod(&self, cloud: &CloudInfo) -> Result<bool, StoreError> {
        let missing: i64 = self.conn.query_row(
            "SELECT COUNT(*) FROM pointcloud_block b WHERE b.cloud = ?1
             AND NOT EXISTS (SELECT 1 FROM pointcloud_lod l WHERE l.block = b.id)",
            params![cloud.id],
            |r| r.get(0),
        )?;
        Ok(missing == 0)
    }

    /// Stores the levels of detail of the blocks of `cloud` lacking them
    /// (all of a version 1 file, the new ones after an import): for each
    /// level k of 1 to [`LOD_LEVELS`], the coordinates of the block's points
    /// of [`lod_level`] ≥ k (about 1 / 4^k of them; together a third of the
    /// block's coordinates more). `progress(blocks done, blocks to do)`.
    /// With them each block's digest ([`squares::BLOCK_DIGESTS`]), from the
    /// points read for them.
    ///
    /// Cost: decoding and encoding the blocks, in parallel (~30 ns per
    /// point on 10 cores: 10⁹ points in about half a minute, plus the
    /// writing). Exit clause: `budget`, checked per batch; the levels
    /// written so far stay (each batch is a transaction), the rest are
    /// built next time.
    pub fn build_lod(
        &mut self,
        cloud: &CloudInfo,
        budget: &Budget,
        mut progress: impl FnMut(usize, usize),
    ) -> Result<usize, StoreError> {
        let run = budget.start();
        let todo: Vec<(i64, usize)> = {
            let mut stmt = self.conn.prepare(
                "SELECT b.id, b.count FROM pointcloud_block b WHERE b.cloud = ?1
                 AND NOT EXISTS (SELECT 1 FROM pointcloud_lod l WHERE l.block = b.id)
                 ORDER BY b.id",
            )?;
            stmt.query_map(params![cloud.id], |r| Ok((r.get(0)?, count_at(r, 1)?)))?
                .collect::<Result<_, _>>()?
        };
        if todo.is_empty() {
            return Ok(0);
        }
        self.conn.execute(
            "UPDATE ols_meta SET value = ?1 WHERE key = 'pointcloud_schema'",
            params![SCHEMA_VERSION.to_string()],
        )?;
        // The blocks' digests kept with their levels, from the points read
        // for them (2026-12-19).
        self.conn.execute_batch(squares::BLOCK_DIGESTS)?;
        let threads = std::thread::available_parallelism().map_or(4, |n| n.get());
        let mut start = 0;
        while start < todo.len() {
            run.check()
                .map_err(|stop| err(format!("stopped: {stop}")))?;
            let mut end = start;
            let mut points = 0;
            while end < todo.len() && (points < 4_000_000 || end == start) {
                points += todo[end].1;
                end += 1;
            }
            let batch = &todo[start..end];
            let blobs: Vec<(i64, Vec<u8>)> = {
                let mut stmt = self
                    .conn
                    .prepare("SELECT z0, xyz FROM pointcloud_block WHERE id = ?1")?;
                batch
                    .iter()
                    .map(|b| stmt.query_row(params![b.0], |r| Ok((r.get(0)?, r.get(1)?))))
                    .collect::<Result<_, _>>()?
            };
            let per = batch.len().div_ceil(threads);
            type Levels = Result<(i64, Vec<(u64, Vec<u8>)>, [u8; 32]), String>;
            let built: Vec<Levels> = std::thread::scope(|scope| {
                let handles: Vec<_> = batch
                    .chunks(per)
                    .zip(blobs.chunks(per))
                    .map(|(metas, blobs)| {
                        scope.spawn(move || {
                            metas
                                .iter()
                                .zip(blobs)
                                .map(|((_, n), (z0, blob))| {
                                    let (x, y, z) = Columns::decode_xyz(blob, *n)?;
                                    let top = z0 + z.iter().copied().max().unwrap_or(0) as i64;
                                    let marks: Vec<u8> = (0..*n).map(lod_level).collect();
                                    let mut levels = Vec::new();
                                    for k in 1..=LOD_LEVELS {
                                        let keep = |v: &[u32]| {
                                            v.iter()
                                                .zip(&marks)
                                                .filter(|(_, m)| **m >= k)
                                                .map(|(v, _)| *v)
                                                .collect::<Vec<_>>()
                                        };
                                        let (sx, sy, sz) = (keep(&x), keep(&y), keep(&z));
                                        levels.push((
                                            sx.len() as u64,
                                            codec::encode_xyz(&sx, &sy, &sz)?,
                                        ));
                                    }
                                    Ok((top, levels, squares::sha(blob)))
                                })
                                .collect::<Vec<_>>()
                        })
                    })
                    .collect();
                handles
                    .into_iter()
                    .flat_map(|h| h.join().expect("level builder thread"))
                    .collect()
            });
            let tx = crate::writing(&mut self.conn)?;
            for ((id, _), levels) in batch.iter().zip(built) {
                let (top, levels, sha) = levels.map_err(err)?;
                tx.execute(
                    "INSERT OR REPLACE INTO pointcloud_digest (block, sha) VALUES (?1, ?2)",
                    params![id, &sha[..]],
                )?;
                for (k, (count, xyz)) in levels.into_iter().enumerate() {
                    tx.execute(
                        "INSERT OR REPLACE INTO pointcloud_lod (block, level, count, z1, xyz)
                         VALUES (?1, ?2, ?3, ?4, ?5)",
                        params![id, k as i64 + 1, count as i64, top, xyz],
                    )?;
                }
            }
            tx.commit()?;
            start = end;
            progress(start, todo.len());
        }
        // The top of the cloud, now known.
        update_top(&self.conn, cloud)?;
        Ok(todo.len())
    }

    /// Keeps the digest of each block of `cloud` that has none
    /// ([`squares::BLOCK_DIGESTS`]: those of a file written before
    /// 2026-12-19; an import keeps those of the blocks it writes);
    /// `progress(blocks done, blocks to do)`. The number of digests kept.
    ///
    /// Cost: every such block's points read and hashed on every core. Exit clause: `budget`, checked per batch; the
    /// digests kept so far stay (each batch is a transaction).
    pub fn digest_blocks(
        &mut self,
        cloud: &CloudInfo,
        budget: &Budget,
        mut progress: impl FnMut(usize, usize),
    ) -> Result<usize, StoreError> {
        let run = budget.start();
        self.conn.execute_batch(squares::BLOCK_DIGESTS)?;
        let todo: Vec<(i64, usize)> = {
            let mut stmt = self.conn.prepare(
                "SELECT b.id, b.count FROM pointcloud_block b WHERE b.cloud = ?1
                 AND NOT EXISTS (SELECT 1 FROM pointcloud_digest d WHERE d.block = b.id)
                 ORDER BY b.id",
            )?;
            stmt.query_map(params![cloud.id], |r| Ok((r.get(0)?, count_at(r, 1)?)))?
                .collect::<Result<_, _>>()?
        };
        let threads = std::thread::available_parallelism().map_or(4, |n| n.get());
        let file = self
            .conn
            .path()
            .filter(|p| !p.is_empty())
            .map(PathBuf::from);
        let mut start = 0;
        while start < todo.len() {
            run.check()
                .map_err(|stop| err(format!("stopped: {stop}")))?;
            let mut end = start;
            let mut points = 0;
            while end < todo.len() && (points < 20_000_000 || end == start) {
                points += todo[end].1;
                end += 1;
            }
            let batch = &todo[start..end];
            // Kept of the points read: no other write meanwhile (the file
            // held for writing from before they are read).
            let tx = self
                .conn
                .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
            let read = |conn: &Connection,
                        ids: &[(i64, usize)]|
             -> rusqlite::Result<Vec<[u8; 32]>> {
                let mut stmt = conn.prepare("SELECT xyz FROM pointcloud_block WHERE id = ?1")?;
                ids.iter()
                    .map(|b| {
                        stmt.query_row(params![b.0], |r| {
                            r.get_ref(0)?.as_blob().map(squares::sha).map_err(|e| {
                                rusqlite::Error::FromSqlConversionFailure(
                                    0,
                                    rusqlite::types::Type::Blob,
                                    Box::new(e),
                                )
                            })
                        })
                    })
                    .collect()
            };
            let per = batch.len().div_ceil(threads);
            let shas: Vec<[u8; 32]> = match file.as_deref() {
                // Read and hashed on every core, each its own connection.
                Some(file) => std::thread::scope(|scope| {
                    let handles: Vec<_> = batch
                        .chunks(per)
                        .map(|ids| {
                            scope.spawn(move || {
                                let conn =
                                    ohl_project_file::open_beside(file).map_err(StoreError)?;
                                Ok::<_, StoreError>(read(&conn, ids)?)
                            })
                        })
                        .collect();
                    let mut out = Vec::with_capacity(batch.len());
                    for h in handles {
                        out.extend(h.join().expect("digest thread")?);
                    }
                    Ok::<_, StoreError>(out)
                })?,
                None => read(&tx, batch)?,
            };
            {
                let mut put = tx.prepare(
                    "INSERT OR REPLACE INTO pointcloud_digest (block, sha) VALUES (?1, ?2)",
                )?;
                for ((id, _), sha) in batch.iter().zip(&shas) {
                    put.execute(params![id, &sha[..]])?;
                }
            }
            tx.commit()?;
            start = end;
            progress(start, todo.len());
        }
        Ok(todo.len())
    }

    /// Every block of `cloud`, with its stored levels of detail — what a
    /// level-of-detail index is built from (one query, no data read).
    pub fn lod_blocks(&self, cloud: &CloudInfo) -> Result<Vec<BlockLod>, StoreError> {
        let mut stmt = self.conn.prepare(
            "SELECT b.id, b.cx, b.cy, b.class, b.count, b.z0, l.level, l.count, l.z1
             FROM pointcloud_block b LEFT JOIN pointcloud_lod l ON l.block = b.id
             WHERE b.cloud = ?1 ORDER BY b.id",
        )?;
        let rows = stmt.query_map(params![cloud.id], |r| {
            Ok((
                r.get::<_, i64>(0)?,
                BlockLod {
                    cx: r.get(1)?,
                    cy: r.get(2)?,
                    class: r.get::<_, i64>(3)? as u8,
                    count: r.get::<_, i64>(4)? as u64,
                    z0: r.get(5)?,
                    z1: r.get(8)?,
                    levels: None,
                },
                r.get::<_, Option<i64>>(6)?,
                r.get::<_, Option<i64>>(7)?,
            ))
        })?;
        let mut out: Vec<BlockLod> = Vec::new();
        let mut last = None;
        let mut seen = 0usize;
        for row in rows {
            let (id, block, level, count) = row?;
            if last != Some(id) {
                if let Some(prev) = out.last_mut()
                    && seen != LOD_LEVELS as usize
                {
                    prev.levels = None;
                }
                out.push(block);
                last = Some(id);
                seen = 0;
            }
            if let (Some(level), Some(count)) = (level, count)
                && (1..=LOD_LEVELS as i64).contains(&level)
            {
                let b = out.last_mut().expect("pushed");
                let levels = b.levels.get_or_insert([0; LOD_LEVELS as usize]);
                levels[level as usize - 1] = count as u64;
                seen += 1;
            }
        }
        if let Some(prev) = out.last_mut()
            && seen != LOD_LEVELS as usize
        {
            prev.levels = None;
        }
        Ok(out)
    }

    /// Calls `visit(x, y, z, class)` for the points of level `level` (0:
    /// all; k: about 1 / 4^k, [`lod_level`]) of the blocks of `cloud` in the
    /// chunks `min`–`max` (chunk indices, both included) of `classes` (all
    /// without them); blocks of the classes `whole` give every point.
    /// Stored levels are read; blocks without them (a version 1 file) are
    /// read whole and their points of the level picked.
    ///
    /// Cost: decoding the level's data (~50 ns per point read).
    #[allow(clippy::too_many_arguments)]
    pub fn visit_level(
        &self,
        cloud: &CloudInfo,
        min: [i64; 2],
        max: [i64; 2],
        level: u8,
        classes: Option<&[u8]>,
        whole: &[u8],
        budget: &Budget,
        visit: &mut dyn FnMut(f64, f64, f64, u8),
    ) -> Result<Stats, StoreError> {
        let _one = importing::one_state(&self.conn)?;
        let run = budget.start();
        let mut wanted = [true; 256];
        if let Some(cs) = classes {
            wanted = [false; 256];
            for &c in cs {
                wanted[c as usize] = true;
            }
        }
        let mut is_whole = [false; 256];
        for &c in whole {
            is_whole[c as usize] = true;
        }
        let level = level.min(LOD_LEVELS);
        let mut stmt = self.conn.prepare(
            "SELECT b.id, b.cx, b.cy, b.class, b.count, b.z0, l.count
             FROM pointcloud_block b LEFT JOIN pointcloud_lod l ON l.block = b.id AND l.level = ?6
             WHERE b.cloud = ?1 AND b.cx BETWEEN ?2 AND ?3 AND b.cy BETWEEN ?4 AND ?5",
        )?;
        let rows = stmt.query_map(
            params![cloud.id, min[0], max[0], min[1], max[1], level as i64],
            |r| {
                Ok((
                    r.get::<_, i64>(0)?,
                    r.get::<_, i64>(1)?,
                    r.get::<_, i64>(2)?,
                    r.get::<_, i64>(3)? as u8,
                    count_at(r, 4)?,
                    r.get::<_, i64>(5)?,
                    r.get::<_, Option<i64>>(6)?,
                ))
            },
        )?;
        let mut stats = Stats::default();
        let mut selected = Vec::new();
        for row in rows {
            let (id, cx, cy, class, count, z0, stored) = row?;
            if !wanted[class as usize] {
                stats.skipped += 1;
                continue;
            }
            let read = match (level, stored) {
                _ if is_whole[class as usize] => Read::Whole,
                (0, _) => Read::Whole,
                (k, Some(n)) => Read::Stored(k, codec::block_count(n).map_err(err)?),
                (k, None) => Read::Pick(k),
            };
            selected.push(((id, cx, cy, class, count, z0, None), read));
        }
        self.decode_levels(
            cloud,
            &selected,
            &run,
            &mut stats,
            None,
            None,
            &mut |p, class, _| {
                visit(p[0], p[1], p[2], class);
                true
            },
        )?;
        Ok(stats)
    }

    /// [`PointSource::visit_share`] of a stored cloud: the finest level of
    /// detail of the blocks the area reaches whose points are `most` or
    /// fewer (counted from the list of blocks), those of it in the area.
    ///
    /// Cost: a look at the list of blocks, then decoding the level read
    /// (~50 ns a point).
    pub fn visit_share(
        &self,
        cloud: &CloudInfo,
        area: &Corridor,
        most: u64,
        budget: &Budget,
        visit: &mut dyn FnMut(f64, f64, f64, u8),
    ) -> Result<(Stats, f64), StoreError> {
        let _one = importing::one_state(&self.conn)?;
        let run = budget.start();
        let (selected, total) = self.blocks_in(cloud, Some(area), &[true; 256])?;
        let n: u64 = selected.iter().map(|s| s.4 as u64).sum();
        let level = (0..=LOD_LEVELS)
            .find(|k| n >> (2 * u32::from(*k)) <= most)
            .unwrap_or(LOD_LEVELS);
        let mut read = Vec::with_capacity(selected.len());
        if level == 0 {
            read.extend(selected.into_iter().map(|s| (s, Read::Whole)));
        } else {
            let mut stmt = self
                .conn
                .prepare("SELECT count FROM pointcloud_lod WHERE block = ?1 AND level = ?2")?;
            for s in selected {
                let stored: Option<i64> = stmt
                    .query_row(params![s.0, i64::from(level)], |r| r.get(0))
                    .optional()?;
                let how = match stored {
                    Some(c) => Read::Stored(level, codec::block_count(c).map_err(err)?),
                    None => Read::Pick(level),
                };
                read.push((s, how));
            }
        }
        let mut stats = Stats {
            skipped: total - read.len(),
            ..Stats::default()
        };
        self.decode_levels(
            cloud,
            &read,
            &run,
            &mut stats,
            None,
            Some(area),
            &mut |p, class, local| {
                local.is_none_or(|a| a.contains(p[0], p[1])) && {
                    visit(p[0], p[1], p[2], class);
                    true
                }
            },
        )?;
        Ok((stats, 0.25f64.powi(i32::from(level))))
    }

    /// Recomputes a cloud's point count and bounds from its blocks.
    fn update_summary(&self, cloud: &CloudInfo) -> Result<(), StoreError> {
        update_summary(&self.conn, cloud)
    }

    /// Calls `visit(x, y, z, class)` for the points of `cloud` inside
    /// `area` (whole cloud without one) of `classes` (all without them), all
    /// of one state of the file, whatever is written meanwhile
    /// ([`importing`]).
    /// Blocks outside the area or of other classes are not read; the
    /// others are decompressed in parallel, in batches.
    pub fn visit(
        &self,
        cloud: &CloudInfo,
        area: Option<&Corridor>,
        classes: Option<&[u8]>,
        budget: &Budget,
        visit: &mut dyn FnMut(f64, f64, f64, u8),
    ) -> Result<Stats, StoreError> {
        self.visit_with(cloud, area, classes, budget, None, visit)
    }

    /// [`Store::visit`], saying how far it has got in `progress`: the
    /// points of the blocks listed, then of each batch decoded.
    pub fn visit_with(
        &self,
        cloud: &CloudInfo,
        area: Option<&Corridor>,
        classes: Option<&[u8]>,
        budget: &Budget,
        progress: Option<&ReadProgress>,
        visit: &mut dyn FnMut(f64, f64, f64, u8),
    ) -> Result<Stats, StoreError> {
        let _one = importing::one_state(&self.conn)?;
        let run = budget.start();
        let mut wanted = [true; 256];
        if let Some(cs) = classes {
            wanted = [false; 256];
            for &c in cs {
                wanted[c as usize] = true;
            }
        }
        let (selected, total) = self.blocks_in(cloud, area, &wanted)?;
        // Blocks outside the area's chunk range were not even listed.
        let mut stats = Stats {
            skipped: total - selected.len(),
            ..Stats::default()
        };
        if let Some(p) = progress {
            let n: usize = selected.iter().map(|s| s.4).sum();
            p.total.store(n as u64, Ordering::Relaxed);
        }
        let whole: Vec<(Selected, Read)> =
            selected.iter().map(|s| (s.clone(), Read::Whole)).collect();
        self.decode_levels(
            cloud,
            &whole,
            &run,
            &mut stats,
            progress,
            area,
            &mut |p, class, local| {
                local.is_none_or(|a| a.contains(p[0], p[1])) && {
                    visit(p[0], p[1], p[2], class);
                    true
                }
            },
        )?;
        Ok(stats)
    }

    /// The blocks of `cloud` of the classes `wanted` whose chunk `area`
    /// reaches (all without one), and how many blocks the cloud has.
    fn blocks_in(
        &self,
        cloud: &CloudInfo,
        area: Option<&Corridor>,
        wanted: &[bool; 256],
    ) -> Result<(Vec<Selected>, usize), StoreError> {
        let total: usize = self.conn.query_row(
            "SELECT COUNT(*) FROM pointcloud_block WHERE cloud = ?1",
            params![cloud.id],
            |r| r.get::<_, i64>(0),
        )? as usize;
        Ok((self.blocks_near(cloud, area, wanted)?, total))
    }

    /// The blocks of [`Store::blocks_in`].
    fn blocks_near(
        &self,
        cloud: &CloudInfo,
        area: Option<&Corridor>,
        wanted: &[bool; 256],
    ) -> Result<Vec<Selected>, StoreError> {
        let c = cloud.chunk_size;
        // Block list without the data, only the chunks of the area's
        // bounds (a range on the block index: large clouds are not
        // scanned).
        let (cx, cy) = match area.and_then(Corridor::bounds) {
            Some((lo, hi)) => (
                [(lo[0] / c).floor() as i64, (hi[0] / c).floor() as i64],
                [(lo[1] / c).floor() as i64, (hi[1] / c).floor() as i64],
            ),
            None if area.is_some() => ([1, 0], [1, 0]), // empty corridor
            None => ([i64::MIN, i64::MAX], [i64::MIN, i64::MAX]),
        };
        let mut stmt = self.conn.prepare(
            "SELECT id, cx, cy, class, count, z0 FROM pointcloud_block
             WHERE cloud = ?1 AND cx BETWEEN ?2 AND ?3 AND cy BETWEEN ?4 AND ?5",
        )?;
        let rows = stmt.query_map(params![cloud.id, cx[0], cx[1], cy[0], cy[1]], |r| {
            Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, i64>(1)?,
                r.get::<_, i64>(2)?,
                r.get::<_, i64>(3)? as u8,
                count_at(r, 4)?,
                r.get::<_, i64>(5)?,
            ))
        })?;
        let mut selected = Vec::new();
        let rows: Vec<_> = rows
            .collect::<Result<Vec<_>, _>>()?
            .into_iter()
            .filter(|r| wanted[r.3 as usize])
            .collect();
        // The chunks the corridor reaches (2026-12-15: only which, on
        // every core; the corridor near each chunk, with its fine grid,
        // is made as its blocks are read and let go after — made for every
        // chunk at once it took most of a large zone check's memory).
        let near: std::collections::HashSet<(i64, i64)> = match area {
            None => Default::default(),
            Some(a) => {
                let mut keys: Vec<(i64, i64)> = rows.iter().map(|r| (r.1, r.2)).collect();
                keys.sort_unstable();
                keys.dedup();
                let threads = std::thread::available_parallelism()
                    .map_or(1, |n| n.get())
                    .min(keys.len())
                    .max(1);
                let per = keys.len().div_ceil(threads).max(1);
                std::thread::scope(|s| {
                    let handles: Vec<_> = keys
                        .chunks(per)
                        .map(|part| {
                            s.spawn(move || {
                                part.iter()
                                    .copied()
                                    .filter(|&k| {
                                        let (lo, hi) = chunk_box(k, c);
                                        a.touches(lo, hi)
                                    })
                                    .collect::<Vec<_>>()
                            })
                        })
                        .collect();
                    handles
                        .into_iter()
                        .flat_map(|h| h.join().expect("a corridor thread"))
                        .collect()
                })
            }
        };
        for (id, cx, cy, class, count, z0) in rows {
            if area.is_some() && !near.contains(&(cx, cy)) {
                continue;
            }
            selected.push((id, cx, cy, class, count, z0, None));
        }
        Ok(selected)
    }

    /// Calls `visit(x, y, z, class)` for every point of `cloud` in the
    /// rectangle `min`–`max` (x, y; lower edges in, upper edges out) of
    /// `classes` (all without them) — what a viewer streams by tile: only
    /// the chunks of the rectangle are listed and read.
    ///
    /// Cost: one indexed query, then decoding the rectangle's blocks in
    /// parallel (~50 ns per point on 10 cores).
    pub fn visit_rect(
        &self,
        cloud: &CloudInfo,
        min: [f64; 2],
        max: [f64; 2],
        classes: Option<&[u8]>,
        budget: &Budget,
        visit: &mut dyn FnMut(f64, f64, f64, u8),
    ) -> Result<Stats, StoreError> {
        let _one = importing::one_state(&self.conn)?;
        let run = budget.start();
        let mut wanted = [true; 256];
        if let Some(cs) = classes {
            wanted = [false; 256];
            for &c in cs {
                wanted[c as usize] = true;
            }
        }
        let c = cloud.chunk_size;
        let chunk = |v: f64| (v / c).floor() as i64;
        // The chunk holding a point just below the upper edge.
        let below = |v: f64| chunk(v - 1e-9 * c.max(1.0));
        let mut stmt = self.conn.prepare(
            "SELECT id, cx, cy, class, count, z0 FROM pointcloud_block
             WHERE cloud = ?1 AND cx BETWEEN ?2 AND ?3 AND cy BETWEEN ?4 AND ?5",
        )?;
        let rows = stmt.query_map(
            params![
                cloud.id,
                chunk(min[0]),
                below(max[0]),
                chunk(min[1]),
                below(max[1])
            ],
            |r| {
                Ok((
                    r.get::<_, i64>(0)?,
                    r.get::<_, i64>(1)?,
                    r.get::<_, i64>(2)?,
                    r.get::<_, i64>(3)? as u8,
                    count_at(r, 4)?,
                    r.get::<_, i64>(5)?,
                ))
            },
        )?;
        let mut stats = Stats::default();
        let mut selected = Vec::new();
        for row in rows {
            let (id, cx, cy, class, count, z0) = row?;
            if wanted[class as usize] {
                selected.push((id, cx, cy, class, count, z0, None));
            } else {
                stats.skipped += 1;
            }
        }
        self.decode_selected(cloud, &selected, &run, &mut stats, &mut |p, class, _| {
            let inside = p[0] >= min[0] && p[0] < max[0] && p[1] >= min[1] && p[1] < max[1];
            if inside {
                visit(p[0], p[1], p[2], class);
            }
            inside
        })?;
        Ok(stats)
    }

    /// Decodes the blocks `selected` (whole) in parallel batches and hands
    /// their points to `visit(point, class, block's corridor)`, which says
    /// whether it took the point.
    fn decode_selected(
        &self,
        cloud: &CloudInfo,
        selected: &[Selected],
        run: &ohl_core::budget::Run<'_>,
        stats: &mut Stats,
        visit: &mut BlockVisitor<'_>,
    ) -> Result<(), StoreError> {
        let whole: Vec<(Selected, Read)> =
            selected.iter().map(|s| (s.clone(), Read::Whole)).collect();
        self.decode_levels(cloud, &whole, run, stats, None, None, visit)
    }

    /// Decodes the blocks `selected`, each as its [`Read`] says, in
    /// parallel batches of about 4 million points (bounded memory, threads
    /// busy) and hands their points to `visit(point, class, block's
    /// corridor)`, which says whether it took the point. With `area`: a
    /// block's points outside it are left out, tested against the part of
    /// it near the block's chunk ([`Corridor::local`]), made batch by
    /// batch (a chunk's part kept while the next batch has blocks of it)
    /// and let go after (memory bounded as the batches').
    #[allow(clippy::too_many_arguments)]
    fn decode_levels(
        &self,
        cloud: &CloudInfo,
        selected: &[(Selected, Read)],
        run: &ohl_core::budget::Run<'_>,
        stats: &mut Stats,
        progress: Option<&ReadProgress>,
        area: Option<&Corridor>,
        visit: &mut BlockVisitor<'_>,
    ) -> Result<(), StoreError> {
        type Local = Option<std::sync::Arc<Corridor>>;
        let mut near: HashMap<(i64, i64), Local> = HashMap::new();
        let units = (cloud.chunk_size / cloud.scale).round() as i64;
        let threads = std::thread::available_parallelism().map_or(4, |n| n.get());
        let mut whole_stmt = self
            .conn
            .prepare("SELECT xyz FROM pointcloud_block WHERE id = ?1")?;
        let mut level_stmt = self
            .conn
            .prepare("SELECT xyz FROM pointcloud_lod WHERE block = ?1 AND level = ?2")?;
        // (Tests: small batches, to write between two of them.)
        let batch_points = if cfg!(test) { 2_000 } else { 4_000_000 };
        let mut start = 0;
        while start < selected.len() {
            run.check()
                .map_err(|stop| err(format!("stopped: {stop}")))?;
            let mut end = start;
            let mut points = 0;
            while end < selected.len() && (points < batch_points || end == start) {
                points += selected[end].1.decoded(selected[end].0.4);
                end += 1;
            }
            let batch = &selected[start..end];
            // The corridor near each chunk of the batch (shared by its
            // class blocks): the per-point test then looks at a few
            // segments only. Made on every core (2026-11-04: with a fine
            // grid each); those of the batch before kept for the chunks
            // it shares with this one, the others let go.
            let locals: Vec<Local> = match area {
                None => batch.iter().map(|(meta, _)| meta.6.clone()).collect(),
                Some(a) => {
                    let mut keys: Vec<(i64, i64)> =
                        batch.iter().map(|(meta, _)| (meta.1, meta.2)).collect();
                    keys.sort_unstable();
                    keys.dedup();
                    near.retain(|k, _| keys.binary_search(k).is_ok());
                    keys.retain(|k| !near.contains_key(k));
                    let c = cloud.chunk_size;
                    let per = keys.len().div_ceil(threads).max(1);
                    let made: Vec<((i64, i64), Local)> = std::thread::scope(|s| {
                        let handles: Vec<_> = keys
                            .chunks(per)
                            .map(|part| {
                                s.spawn(move || {
                                    part.iter()
                                        .map(|&k| {
                                            let (lo, hi) = chunk_box(k, c);
                                            let l = a.local(lo, hi);
                                            (k, (!l.is_empty()).then(|| std::sync::Arc::new(l)))
                                        })
                                        .collect::<Vec<_>>()
                                })
                            })
                            .collect();
                        handles
                            .into_iter()
                            .flat_map(|h| h.join().expect("a corridor thread"))
                            .collect()
                    });
                    near.extend(made);
                    batch
                        .iter()
                        .map(|(meta, _)| near.get(&(meta.1, meta.2)).cloned().flatten())
                        .collect()
                }
            };
            let blobs: Vec<Vec<u8>> = batch
                .iter()
                .map(|(b, read)| match read {
                    Read::Stored(k, _) => {
                        level_stmt.query_row(params![b.0, *k as i64], |r| r.get(0))
                    }
                    _ => whole_stmt.query_row(params![b.0], |r| r.get(0)),
                })
                .collect::<Result<_, _>>()?;
            let per = batch.len().div_ceil(threads);
            // Per block: the points decoded, and those of them inside its
            // corridor (tested on the decoding cores, 2026-10-27: on the
            // visiting thread alone it took most of a clearance check).
            type Decoded = Result<(u64, Vec<[f64; 3]>), String>;
            let decoded: Vec<Decoded> = std::thread::scope(|scope| {
                let handles: Vec<_> = batch
                    .chunks(per)
                    .zip(blobs.chunks(per))
                    .zip(locals.chunks(per))
                    .map(|((metas, blobs), locals)| {
                        scope.spawn(move || {
                            metas
                                .iter()
                                .zip(blobs)
                                .zip(locals)
                                .map(|((((_, cx, cy, _, n, z0, _), read), blob), local)| {
                                    let (cx, cy, z0) = (*cx, *cy, *z0);
                                    let n = read.decoded(*n);
                                    let (x, y, z) = Columns::decode_xyz(blob, n)?;
                                    let mut kept = 0u64;
                                    let points = (0..n)
                                        .filter(|&i| match read {
                                            Read::Pick(k) => lod_level(i) >= *k,
                                            _ => true,
                                        })
                                        .map(|i| {
                                            [
                                                (cx * units + x[i] as i64) as f64 * cloud.scale,
                                                (cy * units + y[i] as i64) as f64 * cloud.scale,
                                                (z0 + z[i] as i64) as f64 * cloud.scale,
                                            ]
                                        })
                                        .filter(|p| {
                                            kept += 1;
                                            local.as_deref().is_none_or(|a| a.contains(p[0], p[1]))
                                        })
                                        .collect();
                                    Ok((kept, points))
                                })
                                .collect::<Vec<_>>()
                        })
                    })
                    .collect();
                handles
                    .into_iter()
                    .flat_map(|h| h.join().expect("decoder thread"))
                    .collect()
            });
            for ((meta, _), points) in batch.iter().zip(decoded) {
                let (n, points) = points.map_err(err)?;
                stats.read += 1;
                stats.points_read += n;
                // Inside the block's corridor already.
                for p in points {
                    if visit(p, meta.3, None) {
                        stats.points_visited += 1;
                    }
                }
                if let Some(p) = progress {
                    p.done.fetch_add(meta.4 as u64, Ordering::Relaxed);
                    p.visited.store(stats.points_visited, Ordering::Relaxed);
                }
            }
            start = end;
        }
        Ok(())
    }
}

/// How a block is read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Read {
    /// Every point.
    Whole,
    /// Its stored level k, of n points.
    Stored(u8, usize),
    /// Every point decoded, those of level ≥ k kept (no level stored).
    Pick(u8),
}

impl Read {
    /// Points decoded of a block of `count`.
    fn decoded(self, count: usize) -> usize {
        match self {
            Read::Stored(_, n) => n,
            _ => count,
        }
    }
}

/// Bins a point into the blocks being imported.
/// The point clouds of a project file's connection.
pub(crate) fn clouds_in(conn: &Connection) -> Result<Vec<CloudInfo>, StoreError> {
    let mut stmt = conn.prepare(
        "SELECT id, name, crs, scale, chunk_size, class_scheme, points,
                xmin, ymin, zmin, xmax, ymax, zmax FROM pointcloud ORDER BY name",
    )?;
    let rows = stmt.query_map([], |r| {
        let opt = |k: usize| -> rusqlite::Result<f64> {
            Ok(r.get::<_, Option<f64>>(k)?.unwrap_or(f64::NAN))
        };
        let (scale, chunk): (f64, f64) = (r.get(3)?, r.get(4)?);
        Ok((
            CloudInfo {
                id: r.get(0)?,
                name: r.get(1)?,
                crs: r.get(2)?,
                scale,
                // The chunks are whole numbers of scale units (as the
                // blocks were binned), whatever was asked for.
                chunk_size: whole_chunk(chunk, scale),
                class_scheme: r.get(5)?,
                points: r.get::<_, i64>(6)?.max(0) as u64,
                bounds: [[opt(7)?, opt(8)?, opt(9)?], [opt(10)?, opt(11)?, opt(12)?]],
            },
            chunk,
        ))
    })?;
    rows.map(|row| {
        let (cloud, chunk) = row?;
        if sizes_fit(chunk, cloud.scale) {
            Ok(cloud)
        } else {
            Err(err(format!(
                "cloud \"{}\": squares of {chunk} m in steps of {} m — not a cloud this program \
                 wrote",
                cloud.name, cloud.scale
            )))
        }
    })
    .collect()
}

/// Whether a cloud can have squares of `chunk_size` m in steps of `scale`
/// m: both positive, and less than 2³¹ steps in a square.
fn sizes_fit(chunk_size: f64, scale: f64) -> bool {
    chunk_size > 0.0 && scale > 0.0 && chunk_size / scale < u32::MAX as f64 / 2.0
}

/// Recomputes a cloud's point count and bounds from its blocks (the
/// same after any change of its points: a change undone gives them back
/// exactly).
fn update_summary(conn: &Connection, cloud: &CloudInfo) -> Result<(), StoreError> {
    let (s, c) = (cloud.scale, cloud.chunk_size);
    // Plan bounds from the chunks; heights from the block minima (the
    // maxima need decoding — taken while visiting is enough for now).
    conn.execute(
        "UPDATE pointcloud SET
            points = (SELECT COALESCE(SUM(count), 0) FROM pointcloud_block WHERE cloud = ?1),
            xmin = (SELECT MIN(cx) * ?2 FROM pointcloud_block WHERE cloud = ?1),
            ymin = (SELECT MIN(cy) * ?2 FROM pointcloud_block WHERE cloud = ?1),
            xmax = (SELECT (MAX(cx) + 1) * ?2 FROM pointcloud_block WHERE cloud = ?1),
            ymax = (SELECT (MAX(cy) + 1) * ?2 FROM pointcloud_block WHERE cloud = ?1),
            zmin = (SELECT MIN(z0) * ?3 FROM pointcloud_block WHERE cloud = ?1)
         WHERE id = ?1",
        params![cloud.id, c, s],
    )?;
    Ok(())
}

/// Sets a cloud's highest point from its blocks' levels of detail.
fn update_top(conn: &Connection, cloud: &CloudInfo) -> Result<(), StoreError> {
    conn.execute(
        "UPDATE pointcloud SET zmax = (SELECT MAX(l.z1) * ?2 FROM pointcloud_lod l
            JOIN pointcloud_block b ON b.id = l.block WHERE b.cloud = ?1)
         WHERE id = ?1",
        params![cloud.id, cloud.scale],
    )?;
    Ok(())
}

/// Points of one import binned by block (chunk x, chunk y, class).
type Binned = HashMap<(i64, i64, u8), Pending>;

/// Reads a tile's points into blocks of `cloud`, each first moved by
/// `moved` (in batches of 65 536 points); with the points read.
fn read_tile(
    cloud: &CloudInfo,
    tile: &Path,
    moved: Option<Move<'_>>,
    budget: &Budget,
) -> Result<(Binned, u64), StoreError> {
    const BATCH: usize = 65_536;
    let mut pending = HashMap::new();
    let mut batch: Vec<LidarPoint> = Vec::new();
    let mut failed: Option<String> = None;
    let mut flush = |batch: &mut Vec<LidarPoint>, pending: &mut Binned| {
        if let Some(m) = moved {
            let mut xyz: Vec<[f64; 3]> = batch.iter().map(|p| [p.x, p.y, p.z]).collect();
            if let Err(e) = m(&mut xyz) {
                failed.get_or_insert(e);
                batch.clear();
                return;
            }
            for (p, q) in batch.iter_mut().zip(xyz) {
                [p.x, p.y, p.z] = q;
            }
        }
        for p in batch.drain(..) {
            add_pending(pending, cloud, &p);
        }
    };
    let (_, _, n) = ohl_lidar::for_each_record(&[tile.to_path_buf()], None, budget, |p| {
        if moved.is_none() {
            add_pending(&mut pending, cloud, p);
            return;
        }
        batch.push(*p);
        if batch.len() >= BATCH {
            flush(&mut batch, &mut pending);
        }
    })
    .map_err(|e| err(e.to_string()))?;
    flush(&mut batch, &mut pending);
    if let Some(e) = failed {
        return Err(err(format!("{}: {e}", tile.display())));
    }
    Ok((pending, n))
}

fn add_pending(pending: &mut HashMap<(i64, i64, u8), Pending>, cloud: &CloudInfo, p: &LidarPoint) {
    let units = (cloud.chunk_size / cloud.scale).round() as i64;
    let q = |v: f64| (v / cloud.scale).round() as i64;
    let (x, y, z) = (q(p.x), q(p.y), q(p.z));
    let b = pending
        .entry((x.div_euclid(units), y.div_euclid(units), p.class))
        .or_default();
    b.x.push(x);
    b.y.push(y);
    b.z.push(z);
    b.intensity.push(p.intensity);
    b.returns
        .push((p.return_number.min(15) << 4) | p.number_of_returns.min(15));
}

/// A point cloud of a project file as a [`PointSource`].
pub struct CloudSource {
    store: Store,
    cloud: CloudInfo,
    /// The points it was opened for, where they must be all of them
    /// ([`CloudSource::open_whole`]).
    whole: Option<importing::Mark>,
}

impl CloudSource {
    /// Opens the cloud `name` (or the only one) of a project file.
    pub fn open(path: &Path, name: Option<&str>) -> Result<Self, StoreError> {
        let store = Store::open(path)?;
        let cloud = store.cloud(name)?;
        Ok(Self {
            store,
            cloud,
            whole: None,
        })
    }

    /// As [`CloudSource::open`], for what is computed with the points:
    /// refused while an import into the cloud is not finished, and every
    /// reading after another one began or ended ([`importing`]).
    pub fn open_whole(path: &Path, name: Option<&str>) -> Result<Self, String> {
        Self::open(path, name)
            .map_err(|e| e.to_string())?
            .whole_only()
    }

    /// As [`CloudSource::open_whole`], the project file opened to read it only
    /// ([`Store::open_read_only`]): a reading during which the file was
    /// written is refused at its end.
    pub fn open_whole_read_only(path: &Path, name: Option<&str>) -> Result<Self, String> {
        let open = || -> Result<Self, StoreError> {
            let store = Store::open_read_only(path)?;
            let cloud = store.cloud(name)?;
            Ok(Self {
                store,
                cloud,
                whole: None,
            })
        };
        open().map_err(|e| e.to_string())?.whole_only()
    }

    fn whole_only(self) -> Result<Self, String> {
        let mut source = self;
        let mark = source
            .store
            .mark(&source.cloud)
            .map_err(|e| e.to_string())?;
        mark.whole()?;
        source.whole = Some(mark);
        Ok(source)
    }

    /// What `read` gives, all of it read from one state of the file, that of
    /// the opening where the points must be whole.
    fn in_one_state<T>(&self, read: impl FnOnce() -> Result<T, String>) -> Result<T, String> {
        let said = |e: StoreError| e.to_string();
        let one = importing::one_state(&self.store.conn).map_err(said)?;
        if let Some(mark) = &self.whole {
            let now = match &self.store.immutable {
                // (This connection need not see what others wrote.)
                Some((path, _)) => Store::open_read_only(path).and_then(|s| s.mark(&self.cloud)),
                None => self.store.mark(&self.cloud),
            };
            mark.same(&now.map_err(said)?)?;
        }
        let out = read();
        drop(one);
        // (An error in reading a file that was changed: that it was.)
        self.store.unchanged().map_err(said)?;
        out
    }

    /// The cloud.
    pub fn cloud(&self) -> &CloudInfo {
        &self.cloud
    }
}

impl PointSource for CloudSource {
    fn describe(&self) -> String {
        // Withheld points (O41) are read by nothing: said wherever the
        // cloud is named.
        match self.store.withheld(&self.cloud) {
            Ok(n) if n > 0 => format!(
                "point cloud \"{}\" ({} points; {n} withheld points left out — kept in the \
                 project, undo restores them)",
                self.cloud.name, self.cloud.points
            ),
            Ok(_) => format!(
                "point cloud \"{}\" ({} points)",
                self.cloud.name, self.cloud.points
            ),
            Err(e) => format!(
                "point cloud \"{}\" ({} points; NOT ON THE SAFE SIDE: how many withheld points \
                 are left out could not be read ({e}) — a real one among them is not taken into \
                 account; safe once the project file reads again)",
                self.cloud.name, self.cloud.points
            ),
        }
    }

    fn missing(&self) -> Option<String> {
        self.whole.as_ref()?.note()
    }

    fn grid(&self) -> Option<Grid> {
        Some(Grid {
            scale: [self.cloud.scale; 3],
            offset: [0.0; 3],
        })
    }

    fn class_scheme(&self) -> Option<String> {
        self.cloud.class_scheme.clone()
    }

    fn by_square(
        &self,
        area: &Corridor,
        classes: &[u8],
    ) -> Result<Option<Box<dyn squares::BySquare>>, String> {
        self.in_one_state(|| {
            let all = squares::StoredSquares::new(&self.store, &self.cloud, area, classes)?;
            Ok(all.map(|s| Box::new(s) as Box<dyn squares::BySquare>))
        })
    }

    fn visit(
        &self,
        area: Option<&Corridor>,
        classes: Option<&[u8]>,
        budget: &Budget,
        visit: &mut dyn FnMut(f64, f64, f64, u8),
    ) -> Result<Stats, String> {
        self.in_one_state(|| {
            self.store
                .visit(&self.cloud, area, classes, budget, visit)
                .map_err(|e| e.to_string())
        })
    }

    fn visit_with(
        &self,
        area: Option<&Corridor>,
        classes: Option<&[u8]>,
        budget: &Budget,
        progress: Option<&ReadProgress>,
        visit: &mut dyn FnMut(f64, f64, f64, u8),
    ) -> Result<Stats, String> {
        self.in_one_state(|| {
            self.store
                .visit_with(&self.cloud, area, classes, budget, progress, visit)
                .map_err(|e| e.to_string())
        })
    }

    fn count_in(&self, area: &Corridor, classes: &[u8]) -> Result<Option<u64>, String> {
        self.in_one_state(|| {
            let mut wanted = [false; 256];
            classes.iter().for_each(|&c| wanted[c as usize] = true);
            let blocks = (self.store)
                .blocks_near(&self.cloud, Some(area), &wanted)
                .map_err(|e| e.to_string())?;
            Ok(Some(blocks.iter().map(|b| b.4 as u64).sum()))
        })
    }

    fn gaps(&self, area: &Corridor, noise: &[u8], budget: &Budget) -> Result<Gaps, String> {
        self.in_one_state(|| self.store.gaps(&self.cloud, area, noise, budget))
    }

    fn points(&self) -> Option<u64> {
        Some(self.cloud.points)
    }

    fn class_counts(&self) -> Option<Vec<(u8, u64)>> {
        self.store.class_counts(&self.cloud).ok()
    }

    fn visit_share(
        &self,
        area: &Corridor,
        most: u64,
        budget: &Budget,
        visit: &mut dyn FnMut(f64, f64, f64, u8),
    ) -> Result<(Stats, f64), String> {
        self.in_one_state(|| {
            self.store
                .visit_share(&self.cloud, area, most, budget, visit)
                .map_err(|e| e.to_string())
        })
    }

    /// The level of detail holding the share (level k: 1 / 4^k), every
    /// n-th point of it; the classes `whole` read whole.
    fn visit_sample(
        &self,
        share: f64,
        whole: &[u8],
        budget: &Budget,
        visit: &mut dyn FnMut(f64, f64, f64, u8),
    ) -> Result<Stats, String> {
        self.in_one_state(|| {
            let share = share.clamp(1e-9, 1.0);
            let level = (0..=LOD_LEVELS)
                .rev()
                .find(|k| 0.25f64.powi(i32::from(*k)) >= share)
                .unwrap_or(0);
            let every = (0.25f64.powi(i32::from(level)) / share).round().max(1.0) as u64;
            let mut keep = Every::new(every, whole);
            let mut kept = 0u64;
            let all = [i64::MIN, i64::MAX];
            let mut stats = self
                .store
                .visit_level(
                    &self.cloud,
                    [all[0]; 2],
                    [all[1]; 2],
                    level,
                    None,
                    whole,
                    budget,
                    &mut |x, y, z, c| {
                        if keep.keep(c) {
                            kept += 1;
                            visit(x, y, z, c);
                        }
                    },
                )
                .map_err(|e| e.to_string())?;
            stats.points_visited = kept;
            Ok(stats)
        })
    }
}

impl CloudSource {
    /// The store.
    pub fn store(&self) -> &Store {
        &self.store
    }
}

/// LAS/LAZ tiles read directly (every point is decompressed).
pub struct TileSource {
    /// Tiles.
    pub tiles: Vec<PathBuf>,
    /// Class scheme text, if known.
    pub scheme: Option<String>,
}

impl PointSource for TileSource {
    fn describe(&self) -> String {
        format!("{} LAS/LAZ tiles", self.tiles.len())
    }

    fn class_scheme(&self) -> Option<String> {
        self.scheme.clone()
    }

    fn visit(
        &self,
        area: Option<&Corridor>,
        classes: Option<&[u8]>,
        budget: &Budget,
        visit: &mut dyn FnMut(f64, f64, f64, u8),
    ) -> Result<Stats, String> {
        let mut wanted = [true; 256];
        if let Some(cs) = classes {
            wanted = [false; 256];
            for &c in cs {
                wanted[c as usize] = true;
            }
        }
        let mut visited = 0u64;
        let (read, skipped, n) =
            ohl_lidar::for_each_point(&self.tiles, area, budget, |x, y, z, c| {
                if wanted[c as usize] {
                    visited += 1;
                    visit(x, y, z, c);
                }
            })
            .map_err(|e| e.to_string())?;
        Ok(Stats {
            read,
            skipped,
            points_read: n,
            points_visited: visited,
        })
    }

    fn gaps(&self, area: &Corridor, noise: &[u8], budget: &Budget) -> Result<Gaps, String> {
        self.visit_and_gaps(area, &[], noise, budget, None, &mut |_, _, _, _| {})
            .map(|(_, gaps)| gaps)
    }

    /// Every point is decompressed once; 128 bytes held per tile of 64 m
    /// along the line.
    fn visit_and_gaps(
        &self,
        area: &Corridor,
        classes: &[u8],
        noise: &[u8],
        budget: &Budget,
        progress: Option<&ReadProgress>,
        visit: &mut dyn FnMut(f64, f64, f64, u8),
    ) -> Result<(Stats, Gaps), String> {
        let look = scan::Look::at(area);
        let (mut wanted, mut counts) = ([false; 256], [true; 256]);
        classes.iter().for_each(|&c| wanted[c as usize] = true);
        noise.iter().for_each(|&c| counts[c as usize] = false);
        let mut scanned = Scanned::default();
        let mut visited = 0u64;
        let (read, skipped, n) =
            ohl_lidar::for_each_point(&self.tiles, Some(&look.read), budget, |x, y, z, c| {
                if counts[c as usize] {
                    scanned.add(x, y);
                }
                if wanted[c as usize] && area.contains(x, y) {
                    visited += 1;
                    if let Some(p) = progress {
                        p.visited.fetch_add(1, Ordering::Relaxed);
                    }
                    visit(x, y, z, c);
                }
            })
            .map_err(|e| e.to_string())?;
        let stats = Stats {
            read,
            skipped,
            points_read: n,
            points_visited: visited,
        };
        Ok((stats, look.all(&scanned, &budget.start())?))
    }
}

#[cfg(test)]
mod dedup_tests;
#[cfg(test)]
mod overlap_tests;
#[cfg(test)]
mod read_only_tests;
#[cfg(test)]
mod scan_tests;
#[cfg(test)]
mod select_tests;
#[cfg(test)]
#[path = "../../../tools/test_temp_dirs.rs"]
mod temp_dirs;
#[cfg(test)]
mod tests;
