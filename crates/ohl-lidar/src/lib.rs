// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! LiDAR point clouds (LAS / LAZ) for terrain.
//!
//! - [`tile_info`]: header of a tile (point count, bounds) without reading
//!   points.
//! - [`read_ground`]: points of chosen classes (ASPRS class 2, ground, by
//!   default) from many tiles, kept only inside a [`Corridor`] around the
//!   line's routes, optionally thinned on a grid. Tiles that do not touch
//!   the corridor are not decompressed.
//! - [`build_terrain`]: the ground surface (TIN) from those points — the
//!   first-party terrain builder; other builders (plugins) produce the same
//!   output, a mesh for [`Terrain::from_mesh`].
//!
//! - [`classes`]: what class numbers mean ([`ClassScheme`], `*.ohlc`
//!   files): ground is chosen by role, so any classification works.
//! - [`classify`]: ground and height-above-ground classes for points not
//!   classified yet, and LAS/LAZ writing of the result.
//! - [`crs`]: the coordinate systems a file names, checked against the
//!   project's before an import.
//!
//! Cost: LAZ decompression dominates, roughly 5–10 million points per
//! second; triangulation about 1 s per million points kept. Exit clauses: a
//! [`Budget`] checked after every batch of points.

pub mod classes;
pub mod classify;
pub mod crs;
pub mod scan_time;
pub mod survey;

pub use classes::ClassScheme;

use std::collections::HashMap;
use std::fmt;
use std::path::{Path, PathBuf};

use las::{PointDataBuilder, Reader};
use ohl_core::budget::Budget;
use ohl_core::grid::Cells;
use ohl_terrain::{Terrain, TerrainError};
#[cfg(test)]
#[path = "../../../tools/test_temp_dirs.rs"]
mod temp_dirs;

/// ASPRS class of ground points.
pub const GROUND: u8 = 2;

/// Errors reading LiDAR.
#[derive(Debug)]
pub enum LidarError {
    /// A file could not be read or decoded.
    File(PathBuf, String),
    /// The work was stopped by the budget (time limit or cancellation).
    Stopped(String),
    /// Building the surface failed.
    Terrain(TerrainError),
    /// Parameters that cannot be used.
    Invalid(String),
}

impl fmt::Display for LidarError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::File(path, m) => write!(f, "{}: {m}", path.display()),
            Self::Stopped(m) => write!(f, "LiDAR reading stopped: {m}"),
            Self::Terrain(e) => write!(f, "{e}"),
            Self::Invalid(m) => write!(f, "{m}"),
        }
    }
}

impl std::error::Error for LidarError {}

/// Header information of a tile.
#[derive(Debug, Clone, PartialEq)]
pub struct TileInfo {
    /// File.
    pub path: PathBuf,
    /// Number of points.
    pub points: u64,
    /// Bounds: minimum and maximum (x, y, z).
    pub bounds: [[f64; 3]; 2],
}

/// Reads a tile's header.
pub fn tile_info(path: &Path) -> Result<TileInfo, LidarError> {
    let reader =
        Reader::from_path(path).map_err(|e| LidarError::File(path.into(), e.to_string()))?;
    let header = reader.header();
    let b = header.bounds();
    Ok(TileInfo {
        path: path.into(),
        points: header.number_of_points(),
        bounds: [[b.min.x, b.min.y, b.min.z], [b.max.x, b.max.y, b.max.z]],
    })
}

/// LAS / LAZ files in a directory (sorted), or the file itself.
pub fn tiles_in(path: &Path) -> Result<Vec<PathBuf>, LidarError> {
    if path.is_file() {
        return Ok(vec![path.into()]);
    }
    let entries =
        std::fs::read_dir(path).map_err(|e| LidarError::File(path.into(), e.to_string()))?;
    let mut tiles: Vec<PathBuf> = entries
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| {
            p.extension()
                .and_then(|e| e.to_str())
                .is_some_and(|e| e.eq_ignore_ascii_case("las") || e.eq_ignore_ascii_case("laz"))
        })
        .collect();
    tiles.sort();
    Ok(tiles)
}

/// The area within `half_width` (horizontally) of polylines, e.g. a line's
/// route alignments or its spans. Segments are indexed on a plan grid, so
/// queries look only at the segments near them (a line's spans as dense
/// wire polylines are tens of thousands of segments).
#[derive(Debug, Clone, PartialEq)]
pub struct Corridor {
    /// The segments, shared by the corridor and its local parts
    /// ([`Corridor::local`]; 2026-12-15: each part kept a copy of its
    /// segments, most of a large zone check's memory).
    segments: std::sync::Arc<Vec<[[f64; 2]; 2]>>,
    /// The segments it holds, by id in `segments` (sorted; none: every
    /// one): a local part's.
    ids: Option<Vec<u32>>,
    half_width: f64,
    /// Grid cell size, m.
    cell: f64,
    /// Segments within `half_width` of each cell (by bounding boxes;
    /// none for a local part: its fine grid answers in its box, its
    /// segments one by one outside it).
    cells: HashMap<(i64, i64), Vec<u32>>,
    /// The segments of more than [`Corridor::MOST`] cells, in none of them
    /// (one end left in another country): always looked at.
    long: Vec<u32>,
    /// A fine grid over a local corridor's box ([`Corridor::local`]).
    fine: Option<Fine>,
}

/// A fine grid of a corridor's part (2026-11-04: the test of each point
/// read took most of a radial clearance check, its swing arcs giving
/// many polylines): each cell wholly inside (every point of it within
/// the width of one segment, by its corners: the distance to a segment
/// is convex), wholly outside (no segment within reach of it), or the
/// segments that may reach it, nearest first. The same answers as the
/// test against every segment of the cell: a margin of [`FINE_MARGIN`]
/// keeps the cells decided away from the edge.
#[derive(Debug, Clone, PartialEq)]
struct Fine {
    origin: [f64; 2],
    size: f64,
    nx: usize,
    ny: usize,
    cells: Vec<FineCell>,
}

#[derive(Debug, Clone, PartialEq)]
enum FineCell {
    Outside,
    Inside,
    Near(Vec<u32>),
}

/// Distance kept from the corridor's edge by the fine cells decided
/// without a test, m.
const FINE_MARGIN: f64 = 1e-6;
/// Most cells of a fine grid.
const FINE_CELLS: f64 = 65_536.0;

impl Fine {
    /// Over the segments `ids` of `segments` (its lists hold their ids).
    fn new(
        segments: &[[[f64; 2]; 2]],
        ids: &[u32],
        half_width: f64,
        min: [f64; 2],
        max: [f64; 2],
    ) -> Self {
        let (w, h) = ((max[0] - min[0]).max(0.0), (max[1] - min[1]).max(0.0));
        let size = (half_width / 4.0)
            .max(0.25)
            .max((w * h / FINE_CELLS).sqrt());
        let nx = (w / size).floor() as usize + 1;
        let ny = (h / size).floor() as usize + 1;
        // Per cell: inside, and the segments (with a lower bound of their
        // distance) that may reach it.
        let mut inside = vec![false; nx * ny];
        let mut near: Vec<Vec<(f64, u32)>> = vec![Vec::new(); nx * ny];
        let half = size * std::f64::consts::FRAC_1_SQRT_2;
        let index = |v: f64, o: f64, n: usize| -> Option<usize> {
            let k = ((v - o) / size).floor();
            (k >= 0.0).then_some((k as usize).min(n - 1))
        };
        for &k in ids {
            let s = &segments[k as usize];
            let lo = [
                s[0][0].min(s[1][0]) - half_width,
                s[0][1].min(s[1][1]) - half_width,
            ];
            let hi = [
                s[0][0].max(s[1][0]) + half_width,
                s[0][1].max(s[1][1]) + half_width,
            ];
            // The grid reaches past `max` by up to a cell: every cell of
            // it is decided.
            let top = [min[0] + nx as f64 * size, min[1] + ny as f64 * size];
            if hi[0] < min[0] || hi[1] < min[1] || lo[0] > top[0] || lo[1] > top[1] {
                continue;
            }
            let i0 = index(lo[0], min[0], nx).unwrap_or(0);
            let j0 = index(lo[1], min[1], ny).unwrap_or(0);
            let (Some(i1), Some(j1)) = (index(hi[0], min[0], nx), index(hi[1], min[1], ny)) else {
                continue;
            };
            for j in j0..=j1 {
                for i in i0..=i1 {
                    let c = j * nx + i;
                    if inside[c] {
                        continue;
                    }
                    let x0 = min[0] + i as f64 * size;
                    let y0 = min[1] + j as f64 * size;
                    let centre = [x0 + size / 2.0, y0 + size / 2.0];
                    let low = ohl_core::geometry::distance_to_segment(centre, s[0], s[1]) - half;
                    if low > half_width + FINE_MARGIN {
                        continue;
                    }
                    let far = [
                        [x0, y0],
                        [x0 + size, y0],
                        [x0, y0 + size],
                        [x0 + size, y0 + size],
                    ]
                    .into_iter()
                    .map(|q| ohl_core::geometry::distance_to_segment(q, s[0], s[1]))
                    .fold(0.0, f64::max);
                    if far <= half_width - FINE_MARGIN {
                        inside[c] = true;
                        near[c] = Vec::new();
                    } else {
                        near[c].push((low, k));
                    }
                }
            }
        }
        let cells = inside
            .into_iter()
            .zip(near)
            .map(|(full, mut list)| {
                if full {
                    FineCell::Inside
                } else if list.is_empty() {
                    FineCell::Outside
                } else {
                    list.sort_by(|a, b| a.0.total_cmp(&b.0));
                    FineCell::Near(list.into_iter().map(|(_, k)| k).collect())
                }
            })
            .collect();
        Self {
            origin: min,
            size,
            nx,
            ny,
            cells,
        }
    }

    /// The cell of (x, y), when in the grid's box (its upper edges in).
    fn cell(&self, x: f64, y: f64) -> Option<&FineCell> {
        let i = (x - self.origin[0]) / self.size;
        let j = (y - self.origin[1]) / self.size;
        if !(i >= 0.0 && j >= 0.0) {
            return None;
        }
        let (i, j) = (i.floor() as usize, j.floor() as usize);
        // The box's upper edges belong to its last cells (the grid
        // reaches past them by up to a cell).
        (i < self.nx && j < self.ny).then(|| &self.cells[j * self.nx + i])
    }
}

impl Corridor {
    /// The most cells a segment is entered in (cells of 25 m: 6 km
    /// slantwise).
    const MOST: u64 = 1 << 16;

    /// Corridor around the chords of a line's spans (attachment to
    /// attachment, in plan).
    ///
    /// Cost: one look per span point at a table of the structures made
    /// once (2026-12-18: each point looked for among every structure took
    /// 2.6 s on a country of 12 000 structures and 31 000 sections).
    pub fn along_spans(line: &ohl_line::Line, half_width: f64) -> Self {
        Self::new(&Self::chords(line), half_width)
    }

    /// The chords [`Corridor::along_spans`] is around: a polyline in plan
    /// per section of `line`, in their order.
    pub fn chords(line: &ohl_line::Line) -> Vec<Vec<[f64; 2]>> {
        // The first of an id, as [`ohl_line::Line::wire_point`] finds it.
        let mut by_id: HashMap<&str, &ohl_line::Structure> =
            HashMap::with_capacity(line.structures.len());
        for s in &line.structures {
            by_id.entry(s.id.as_str()).or_insert(s);
        }
        line.sections
            .iter()
            .map(|s| {
                s.points
                    .iter()
                    .filter_map(|p| by_id.get(p.structure.as_str())?.wire_at_set(p.set))
                    .map(|w| [w.position[0], w.position[1]])
                    .collect()
            })
            .collect()
    }

    /// Corridor around polylines (x, y).
    pub fn new(polylines: &[Vec<[f64; 2]>], half_width: f64) -> Self {
        // Exactly as many as there are (2026-12-15: grown one by one, a
        // zone check's millions of segments took up to twice their room).
        let n = polylines.iter().map(|l| l.len().saturating_sub(1)).sum();
        let mut segments: Vec<[[f64; 2]; 2]> = Vec::with_capacity(n);
        segments.extend(
            polylines
                .iter()
                .flat_map(|l| l.windows(2).map(|w| [w[0], w[1]])),
        );
        Self::from_segments(segments, half_width)
    }

    fn from_segments(segments: Vec<[[f64; 2]; 2]>, half_width: f64) -> Self {
        let cell = (2.0 * half_width).max(25.0);
        let mut cells: HashMap<(i64, i64), Vec<u32>> = HashMap::new();
        let mut long = Vec::new();
        for (k, s) in segments.iter().enumerate() {
            let (x0, x1) = (
                s[0][0].min(s[1][0]) - half_width,
                s[0][0].max(s[1][0]) + half_width,
            );
            let (y0, y1) = (
                s[0][1].min(s[1][1]) - half_width,
                s[0][1].max(s[1][1]) + half_width,
            );
            match Cells::touched([x0, y0], [x1, y1], cell, Self::MOST) {
                Some(mine) => {
                    for c in mine.iter() {
                        cells.entry(c).or_default().push(k as u32);
                    }
                }
                None => long.push(k as u32),
            }
        }
        // The lists as long as they are (grown one by one: up to twice).
        for ids in cells.values_mut() {
            ids.shrink_to_fit();
        }
        Self {
            segments: std::sync::Arc::new(segments),
            ids: None,
            half_width,
            cell,
            cells,
            long,
            fine: None,
        }
    }

    /// Its half width and the segments it holds, in order: what tells it
    /// from another corridor.
    pub fn parts(&self) -> (f64, impl Iterator<Item = [[f64; 2]; 2]> + '_) {
        (
            self.half_width,
            self.held().map(|k| self.segments[k as usize]),
        )
    }

    /// The ids of the segments it holds.
    fn held(&self) -> Box<dyn Iterator<Item = u32> + '_> {
        match &self.ids {
            Some(ids) => Box::new(ids.iter().copied()),
            None => Box::new(0..self.segments.len() as u32),
        }
    }

    /// Whether one of the segments `ids` is within the width of (x, y).
    fn any_within(&self, ids: &[u32], x: f64, y: f64) -> bool {
        ids.iter().any(|&k| {
            let [a, b] = self.segments[k as usize];
            ohl_core::geometry::distance_to_segment([x, y], a, b) <= self.half_width
        })
    }

    /// Whether (x, y) is inside.
    pub fn contains(&self, x: f64, y: f64) -> bool {
        if let Some(cell) = self.fine.as_ref().and_then(|f| f.cell(x, y)) {
            return match cell {
                FineCell::Outside => false,
                FineCell::Inside => true,
                FineCell::Near(ids) => self.any_within(ids, x, y),
            };
        }
        // A local part outside its fine grid's box: its segments one by
        // one (the same answer as an index over them).
        if let Some(ids) = &self.ids {
            return self.any_within(ids, x, y);
        }
        let key = (
            (x / self.cell).floor() as i64,
            (y / self.cell).floor() as i64,
        );
        self.cells
            .get(&key)
            .is_some_and(|ids| self.any_within(ids, x, y))
            || self.any_within(&self.long, x, y)
    }

    /// Plan bounds of the corridor (`min`, `max`); `None` without
    /// segments.
    pub fn bounds(&self) -> Option<([f64; 2], [f64; 2])> {
        let r = self.half_width;
        self.held()
            .flat_map(|k| self.segments[k as usize])
            .fold(None, |b, p| {
                let (lo, hi) = b.unwrap_or(([f64::INFINITY; 2], [f64::NEG_INFINITY; 2]));
                Some((
                    [lo[0].min(p[0] - r), lo[1].min(p[1] - r)],
                    [hi[0].max(p[0] + r), hi[1].max(p[1] + r)],
                ))
            })
    }

    /// Whether the corridor may reach into the plan box `min`–`max`
    /// (conservative: compares bounding boxes).
    pub fn touches(&self, min: [f64; 2], max: [f64; 2]) -> bool {
        !self.near_box(min, max).is_empty()
    }

    /// Ids of the segments that may reach into the box (sorted, unique).
    fn near_box(&self, min: [f64; 2], max: [f64; 2]) -> Vec<u32> {
        let r = self.half_width;
        let reaches = |k: &u32| {
            let s = &self.segments[*k as usize];
            s[0][0].min(s[1][0]) - r <= max[0]
                && s[0][0].max(s[1][0]) + r >= min[0]
                && s[0][1].min(s[1][1]) - r <= max[1]
                && s[0][1].max(s[1][1]) + r >= min[1]
        };
        if let Some(ids) = &self.ids {
            return ids.iter().copied().filter(reaches).collect();
        }
        let Some(cells) = Cells::touched(min, max, self.cell, Self::MOST) else {
            // (A box larger than any tile: every segment looked at.)
            return self.held().filter(reaches).collect();
        };
        let mut ids: Vec<u32> = self.long.iter().copied().filter(reaches).collect();
        for cell in cells.iter().filter_map(|c| self.cells.get(&c)) {
            ids.extend(cell.iter().copied().filter(reaches));
        }
        ids.sort_unstable();
        ids.dedup();
        ids
    }

    /// The part of the corridor that may reach into the plan box
    /// `min`–`max`: same width, only the segments near the box (empty if
    /// none; shared with the corridor, not copied). Queries on it are
    /// cheaper: within the box a fine grid answers most at once (its
    /// cells wholly inside, wholly outside or with the segments near
    /// them), the same answers as the whole corridor's.
    pub fn local(&self, min: [f64; 2], max: [f64; 2]) -> Self {
        let ids = self.near_box(min, max);
        let fine = (!ids.is_empty() && max[0] >= min[0] && max[1] >= min[1])
            .then(|| Fine::new(&self.segments, &ids, self.half_width, min, max));
        Self {
            segments: std::sync::Arc::clone(&self.segments),
            ids: Some(ids),
            half_width: self.half_width,
            cell: self.cell,
            cells: HashMap::new(),
            long: Vec::new(),
            fine,
        }
    }

    /// Whether there is no segment.
    pub fn is_empty(&self) -> bool {
        match &self.ids {
            Some(ids) => ids.is_empty(),
            None => self.segments.is_empty(),
        }
    }
}

/// A point cloud named as `FILE` or `FILE#cloud-name`: the project file
/// and the cloud's name. The name begins after the first `#` that follows
/// the ending of a project file (`.ohl`) or of a COPC file (`.copc.laz`):
/// the folder, the file and the cloud may have one in their own names. In a
/// file of another ending it begins after the first `#`.
pub fn cloud_spec(spec: &str) -> (&Path, Option<&str>) {
    let after = |k: &usize| {
        let file = &spec[..*k];
        file.ends_with(".copc.laz") || ohl_core::files::is_project_file(Path::new(file))
    };
    let mut marks = spec.match_indices('#').map(|(k, _)| k);
    let whole = [".ohl", ".laz", ".las"].iter().any(|e| spec.ends_with(e));
    let at = (marks.clone().find(after)).or_else(|| marks.next().filter(|_| !whole));
    match at {
        Some(k) => (Path::new(&spec[..k]), Some(&spec[k + 1..])),
        None => (Path::new(spec), None),
    }
}

/// Cells of a [`LowestPerCell`]'s tiles per side.
const TILE_CELLS: i64 = 32;

/// No point in a cell yet.
const NO_POINT: u32 = u32::MAX;

/// Hashes a tile's two numbers with one multiplication each: a tile is
/// looked up for every point read (the standard hash, safe against chosen
/// keys, took two thirds of the time of a large cloud's ground; the keys
/// here are places).
#[derive(Debug, Clone, Copy, Default)]
struct TileHasher(u64);

impl std::hash::Hasher for TileHasher {
    fn finish(&self) -> u64 {
        self.0 ^ (self.0 >> 32)
    }

    fn write(&mut self, bytes: &[u8]) {
        for b in bytes {
            self.write_u64(u64::from(*b));
        }
    }

    fn write_i64(&mut self, v: i64) {
        self.write_u64(v as u64);
    }

    fn write_u64(&mut self, v: u64) {
        self.0 = (self.0.rotate_left(23) ^ v).wrapping_mul(0x9E37_79B9_7F4A_7C15);
    }
}

/// Per tile of [`TILE_CELLS`] × [`TILE_CELLS`] cells, the number of the
/// point kept in each.
type CellTiles = HashMap<(i64, i64), Box<[u32]>, std::hash::BuildHasherDefault<TileHasher>>;

/// Ground points: the lowest in each square plan cell, or every point.
#[derive(Debug, Clone, Default)]
pub struct LowestPerCell {
    cell: Option<f64>,
    tiles: CellTiles,
    points: Vec<[f64; 3]>,
    no_heights: usize,
}

impl LowestPerCell {
    /// Keeps the lowest point per `cell` m square (`None`: every point).
    pub fn new(cell: Option<f64>) -> Self {
        Self {
            cell,
            ..Self::default()
        }
    }

    /// Takes one point into account; one at no height
    /// ([`ohl_terrain::is_height`]) is only counted, so that it does not
    /// stand for the ground of its cell.
    pub fn add(&mut self, x: f64, y: f64, z: f64) {
        if !ohl_terrain::is_height(z) {
            self.no_heights += 1;
            return;
        }
        let Some(cell) = self.cell else {
            self.points.push([x, y, z]);
            return;
        };
        let (i, j) = ((x / cell).floor() as i64, (y / cell).floor() as i64);
        let tile = self
            .tiles
            .entry((i.div_euclid(TILE_CELLS), j.div_euclid(TILE_CELLS)))
            .or_insert_with(|| vec![NO_POINT; (TILE_CELLS * TILE_CELLS) as usize].into());
        let at =
            &mut tile[(i.rem_euclid(TILE_CELLS) * TILE_CELLS + j.rem_euclid(TILE_CELLS)) as usize];
        match *at {
            NO_POINT => {
                // (Some 4 10⁹ cells: 100 GB of points long before.)
                *at = u32::try_from(self.points.len())
                    .ok()
                    .filter(|k| *k != NO_POINT)
                    .expect("fewer cells than 2^32");
                self.points.push([x, y, z]);
            }
            k if self.points[k as usize][2] <= z => {}
            k => self.points[k as usize] = [x, y, z],
        }
    }

    /// The points kept.
    pub fn points(&self) -> &[[f64; 3]] {
        &self.points
    }

    /// The points at no height left out.
    pub fn no_heights(&self) -> usize {
        self.no_heights
    }

    /// The points kept.
    pub fn into_points(self) -> Vec<[f64; 3]> {
        self.points
    }

    /// Their Delaunay TIN, without triangle sides longer than `max_edge`
    /// (no ground invented across gaps).
    pub fn terrain(&self, max_edge: Option<f64>) -> Result<Terrain, TerrainError> {
        Terrain::from_xyz(&self.points, max_edge)
    }
}

/// What a ground of the lowest point per `cell` m leaves out, NOT ON THE
/// SAFE SIDE, in words: said with every clearance measured to it (help
/// review 2026-12-06, question 12).
pub fn lowest_per_cell_note(cell: f64) -> String {
    let c = format!("{cell:.2}");
    let c = c.trim_end_matches('0').trim_end_matches('.');
    format!(
        "NOT ON THE SAFE SIDE: a ground built from LiDAR keeps the lowest ground-class point of \
         each {c} m cell. Left out: the other points of each cell and ground narrower than a \
         cell (a ridge, a kerb, an embankment's crest). Why it can be unsafe: the surface lies \
         on the lower edge of the points, so a clearance to it can be larger than to the ground \
         points by up to their spread in a cell. Safe: add a rule to the LiDAR points of the \
         ground classes (a point rule reads every stored point), or import a terrain surface \
         checked by the surveyor."
    )
}

/// Where a surface of the lowest point per cell comes from, as a stored
/// surface keeps it: "LiDAR classes 2, 1 m cells, sides ≤ 50 m, near the
/// line" ([`cell_of_source`] reads the cell back).
pub fn lowest_per_cell_source(classes: &[u8], cell: f64, max_edge: f64, near_line: bool) -> String {
    format!(
        "LiDAR classes {}, {} m cells, sides ≤ {} m{}",
        classes
            .iter()
            .map(u8::to_string)
            .collect::<Vec<_>>()
            .join(", "),
        cell,
        max_edge,
        if near_line { ", near the line" } else { "" }
    )
}

/// The cell of a surface built from LiDAR, from its source
/// ([`lowest_per_cell_source`]); none: not built so.
pub fn cell_of_source(source: &str) -> Option<f64> {
    let rest = source.strip_prefix("LiDAR classes")?;
    rest.split(", ")
        .find_map(|part| part.trim().strip_suffix(" m cells")?.trim().parse().ok())
}

/// What stands before the files in [`source_without`].
const WITHOUT: &str = "; without the points of ";

/// The source of a surface ([`lowest_per_cell_source`]) built while the
/// points of `files`, lost files of an import, were missing: with their
/// names ([`without_of_source`] reads them back).
pub fn source_without(source: String, files: &[String]) -> String {
    match files {
        [] => source,
        // (A name may hold a comma, not a slash.)
        files => format!("{source}{WITHOUT}{}", files.join(" / ")),
    }
}

/// The files whose points were missing as the surface of this source was
/// built ([`source_without`]).
pub fn without_of_source(source: &str) -> Vec<String> {
    let files = source.split_once(WITHOUT).map(|(_, f)| f);
    files.map_or_else(Vec::new, |f| f.split(" / ").map(str::to_owned).collect())
}

/// What to keep from the point clouds.
#[derive(Debug, Clone, PartialEq)]
pub struct GroundFilter {
    /// ASPRS classes to keep (default: ground).
    pub classes: Vec<u8>,
    /// Keep only points inside this corridor.
    pub corridor: Option<Corridor>,
    /// Thinning: keep the lowest point in each square cell of this size, m.
    pub thin: Option<f64>,
}

impl Default for GroundFilter {
    fn default() -> Self {
        Self {
            classes: vec![GROUND],
            corridor: None,
            thin: None,
        }
    }
}

/// What [`read_ground`] did.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ReadStats {
    /// Tiles decompressed.
    pub tiles_read: usize,
    /// Tiles skipped (outside the corridor).
    pub tiles_skipped: usize,
    /// Points decompressed.
    pub points_read: u64,
    /// Points of each class (index = class number) inside the corridor.
    pub classes: Vec<u64>,
    /// Points kept (after corridor and thinning).
    pub points_kept: usize,
}

/// One point with the attributes kept by OpenOHL.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LidarPoint {
    /// Easting, m.
    pub x: f64,
    /// Northing, m.
    pub y: f64,
    /// Elevation, m.
    pub z: f64,
    /// Class number.
    pub class: u8,
    /// Intensity.
    pub intensity: u16,
    /// Return number (1-based).
    pub return_number: u8,
    /// Number of returns of the pulse.
    pub number_of_returns: u8,
}

/// How far, m, a tile may lie from the nearest structure before reading it
/// warns (it is read anyway: a substation at a line's end, another
/// structure worth having).
pub const FAR_FROM_LINE: f64 = 2000.0;

/// The tiles lying more than `limit` (plan, m) from every point of `near`
/// (e.g. the line's structures), with that distance, by their headers'
/// bounds; none without points. A warning only: such tiles are read too.
pub fn far_tiles(
    tiles: &[PathBuf],
    near: &[[f64; 2]],
    limit: f64,
) -> Result<Vec<(PathBuf, f64)>, LidarError> {
    if near.is_empty() {
        return Ok(Vec::new());
    }
    let mut far = Vec::new();
    for path in tiles {
        let reader =
            Reader::from_path(path).map_err(|e| LidarError::File(path.clone(), e.to_string()))?;
        let b = reader.header().bounds();
        let d = near
            .iter()
            .map(|p| {
                let dx = (b.min.x - p[0]).max(p[0] - b.max.x).max(0.0);
                let dy = (b.min.y - p[1]).max(p[1] - b.max.y).max(0.0);
                dx.hypot(dy)
            })
            .fold(f64::INFINITY, f64::min);
        if d > limit {
            far.push((path.clone(), d));
        }
    }
    Ok(far)
}

/// One line per tile of [`far_tiles`] from a line's structures.
pub fn far_tile_warnings(tiles: &[PathBuf], line: &ohl_line::Line) -> Vec<String> {
    let near: Vec<[f64; 2]> = line
        .structures
        .iter()
        .map(|s| [s.position[0], s.position[1]])
        .collect();
    match far_tiles(tiles, &near, FAR_FROM_LINE) {
        Ok(far) => far
            .into_iter()
            .map(|(p, d)| {
                format!(
                    "{}: {:.1} km from the nearest structure of the line — read anyway \
                     (check it belongs to this project)",
                    p.file_name()
                        .map_or(String::new(), |f| f.to_string_lossy().into_owned()),
                    d / 1000.0
                )
            })
            .collect(),
        Err(e) => vec![e.to_string()],
    }
}

/// Like [`for_each_point`], with every attribute kept by OpenOHL.
pub fn for_each_record(
    tiles: &[PathBuf],
    corridor: Option<&Corridor>,
    budget: &Budget,
    mut visit: impl FnMut(&LidarPoint),
) -> Result<(usize, usize, u64), LidarError> {
    let run = budget.start();
    let (mut read, skipped, mut points) = (0, 0, 0u64);
    // The tiles decoded on other threads (2026-10-26), each tile's points
    // handed over in batches through a channel of its own, visited here
    // tile after tile in their order: the visitor sees the points in the
    // order of a single reader. The decoding overlaps the visiting (and
    // the next tiles' first batches are ready); a tile is not decoded far
    // ahead (the memory stays bounded: [`TILE_QUEUE`] batches a tile, at
    // most [`TILE_THREADS`] tiles at once).
    let threads = std::thread::available_parallelism()
        .map_or(1, |n| n.get())
        .min(TILE_THREADS)
        .min(tiles.len())
        .max(1);
    let stop = std::sync::atomic::AtomicBool::new(false);
    let next = std::sync::atomic::AtomicUsize::new(0);
    // Each tile's sender is taken by the thread reading it: dropped when
    // it is done, which closes the tile's channel.
    let (senders, receivers): (Vec<_>, Vec<_>) = tiles
        .iter()
        .map(|_| {
            let (tx, rx) = std::sync::mpsc::sync_channel::<TileBatch>(TILE_QUEUE);
            (std::sync::Mutex::new(Some(tx)), rx)
        })
        .unzip();
    std::thread::scope(|scope| {
        for _ in 0..threads {
            scope.spawn(|| {
                loop {
                    let k = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                    let Some(path) = tiles.get(k) else {
                        return;
                    };
                    let tx = senders[k].lock().ok().and_then(|mut s| s.take());
                    if let Some(tx) = tx {
                        decode_tile(path, corridor, &stop, &tx);
                    }
                }
            });
        }
        let result = (|| {
            for (path, rx) in tiles.iter().zip(&receivers) {
                let mut opened = false;
                // Ends when the tile's reader is done (its channel closed).
                while let Ok(batch) = rx.recv() {
                    run.check()
                        .map_err(|stop| LidarError::Stopped(stop.to_string()))?;
                    match batch {
                        TileBatch::Opened => {
                            // Every tile is read: its header's bounds are not
                            // trusted (a program may leave them wrong), so a
                            // tile is never skipped on them.
                            opened = true;
                            read += 1;
                        }
                        TileBatch::Read(n) => points += n,
                        TileBatch::Points(batch) => batch.iter().for_each(&mut visit),
                        TileBatch::Failed(e) => return Err(LidarError::File(path.clone(), e)),
                    }
                }
                if !opened {
                    // Its reader stopped before opening it (another failed).
                    return Err(LidarError::Stopped("reading stopped".into()));
                }
            }
            Ok(())
        })();
        // Stops the readers (a failure, a stop): their sends fail too.
        stop.store(true, std::sync::atomic::Ordering::Relaxed);
        drop(receivers);
        result
    })?;
    Ok((read, skipped, points))
}

/// What a tile's reader hands over, in order.
enum TileBatch {
    /// The tile opened.
    Opened,
    /// Points read (with those passed over).
    Read(u64),
    /// Points kept, in the file's order.
    Points(Vec<LidarPoint>),
    /// It failed: why (the points before were handed over).
    Failed(String),
}

/// Batches waiting per tile (each [`TILE_BATCH`] points): bounds the
/// memory while tiles are decoded ahead of the visitor.
const TILE_QUEUE: usize = 4;

/// Points per batch of a tile decoded on its own thread.
const TILE_BATCH: u64 = 1 << 16;

/// Tiles decoded at once ([`for_each_record`]).
const TILE_THREADS: usize = 4;

/// Decodes the tile at `path` into `tx` ([`for_each_record`]) until done,
/// failed, `stop` or the channel is closed.
fn decode_tile(
    path: &Path,
    corridor: Option<&Corridor>,
    stop: &std::sync::atomic::AtomicBool,
    tx: &std::sync::mpsc::SyncSender<TileBatch>,
) {
    let failed = |e: las::Error| {
        let _ = tx.send(TileBatch::Failed(e.to_string()));
    };
    if stop.load(std::sync::atomic::Ordering::Relaxed) {
        return;
    }
    let mut reader = match Reader::from_path(path) {
        Ok(r) => r,
        Err(e) => return failed(e),
    };
    if tx.send(TileBatch::Opened).is_err() {
        return;
    }
    let header = reader.header().clone();
    let mut data = PointDataBuilder::new().for_header(&header).build();
    loop {
        if stop.load(std::sync::atomic::Ordering::Relaxed) {
            return;
        }
        let n = match reader.fill_points(TILE_BATCH, &mut data) {
            Ok(0) => return,
            Ok(n) => n,
            Err(e) => return failed(e),
        };
        if tx.send(TileBatch::Read(n)).is_err() {
            return;
        }
        let mut kept = Vec::with_capacity(n as usize);
        for point in data.points() {
            let point = match point {
                Ok(p) => p,
                Err(e) => {
                    // The points before it first, as one reader visits them.
                    let _ = tx.send(TileBatch::Points(kept));
                    return failed(e);
                }
            };
            // Withheld: deleted by whoever made the survey.
            if point.is_withheld || corridor.is_some_and(|c| !c.contains(point.x, point.y)) {
                continue;
            }
            kept.push(LidarPoint {
                x: point.x,
                y: point.y,
                z: point.z,
                class: u8::from(point.classification),
                intensity: point.intensity,
                return_number: point.return_number,
                number_of_returns: point.number_of_returns,
            });
        }
        if tx.send(TileBatch::Points(kept)).is_err() {
            return;
        }
    }
}

/// Calls `visit(x, y, z, class)` for every point of `tiles` inside the
/// corridor (all points without one), withheld points left out. Every tile
/// is read whole (its header's bounds are not trusted). Returns the tiles
/// read and skipped (none), and the points read.
pub fn for_each_point(
    tiles: &[PathBuf],
    corridor: Option<&Corridor>,
    budget: &Budget,
    mut visit: impl FnMut(f64, f64, f64, u8),
) -> Result<(usize, usize, u64), LidarError> {
    for_each_record(tiles, corridor, budget, |p| visit(p.x, p.y, p.z, p.class))
}

/// Reads the points of `filter.classes` from `tiles`, inside the corridor,
/// thinned if asked. `stats.classes` counts the points of every class
/// inside the corridor.
pub fn read_ground(
    tiles: &[PathBuf],
    filter: &GroundFilter,
    budget: &Budget,
) -> Result<(Vec<[f64; 3]>, ReadStats), LidarError> {
    let mut keep_class = [false; 256];
    for &c in &filter.classes {
        keep_class[c as usize] = true;
    }
    let mut classes = vec![0u64; 256];
    let mut kept = LowestPerCell::new(filter.thin);
    let (tiles_read, tiles_skipped, points_read) =
        for_each_point(tiles, filter.corridor.as_ref(), budget, |x, y, z, class| {
            classes[class as usize] += 1;
            if keep_class[class as usize] {
                kept.add(x, y, z);
            }
        })?;
    let points = kept.points;
    let stats = ReadStats {
        tiles_read,
        tiles_skipped,
        points_read,
        classes,
        points_kept: points.len(),
    };
    Ok((points, stats))
}

/// Builds the ground surface from LiDAR: [`read_ground`], then a Delaunay
/// TIN without triangles longer than `max_edge` (no ground is invented
/// across gaps in the data).
pub fn build_terrain(
    tiles: &[PathBuf],
    filter: &GroundFilter,
    max_edge: Option<f64>,
    budget: &Budget,
) -> Result<(Terrain, ReadStats), LidarError> {
    let (points, stats) = read_ground(tiles, filter, budget)?;
    let terrain = Terrain::from_xyz(&points, max_edge).map_err(LidarError::Terrain)?;
    Ok((terrain, stats))
}

#[cfg(test)]
mod tests {
    use super::*;
    use las::point::Classification;
    use las::{Builder, Point, Writer};

    /// A segment with one end in another country (2026-12-24) is in no
    /// cell, and inside and outside are told as with every other.
    #[test]
    fn a_segment_across_a_continent_is_in_no_cell() {
        let near = [[0.0, 0.0], [300.0, 40.0]];
        let far = [[300.0, 40.0], [2.6e6, 1.2e6]];
        let c = Corridor::new(&[vec![near[0], near[1], far[1]]], 20.0);
        assert_eq!(c.long, [1]);
        assert!(c.cells.len() < 100, "{}", c.cells.len());
        let mid = [0.5 * (far[0][0] + far[1][0]), 0.5 * (far[0][1] + far[1][1])];
        let world = ([-1e300, -1e300], [1e300, 1e300]);
        assert_eq!(c.near_box(world.0, world.1), [0, 1]);
        for (p, inside) in [
            ([150.0, 25.0], true),
            ([150.0, 60.0], false),
            (mid, true),
            ([mid[0], mid[1] + 30.0], false),
        ] {
            assert_eq!(c.contains(p[0], p[1]), inside, "{p:?}");
            let (lo, hi) = (p.map(|v| v - 5.0), p.map(|v| v + 5.0));
            assert_eq!(c.local(lo, hi).contains(p[0], p[1]), inside, "{p:?}");
        }
        assert_eq!(c.near_box([100.0, 0.0], [200.0, 50.0]), [0]);
    }

    /// A local corridor's fine grid gives the answers of the test against
    /// every segment (2026-11-04), on many points, near the edge too:
    /// wires and the dense fans of polylines a swing arc gives.
    #[test]
    fn a_local_corridor_answers_as_the_whole() {
        // A small generator, the same on every run.
        let mut seed = 0x2545_f491_4f6c_dd1du64;
        let mut next = move || {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            (seed >> 11) as f64 / (1u64 << 53) as f64
        };
        let mut polylines: Vec<Vec<[f64; 2]>> = Vec::new();
        for k in 0..12 {
            // A span 300 m long, and a fan of swung copies 4 cm apart.
            let y = k as f64 * 8.0;
            for f in 0..25 {
                let off = f as f64 * 0.04;
                polylines.push(
                    (0..=30)
                        .map(|i| [i as f64 * 10.0, y + off + (i as f64 * 0.3).sin()])
                        .collect(),
                );
            }
        }
        for width in [0.5, 3.0, 30.0] {
            let whole = Corridor::new(&polylines, width);
            for (min, max) in [
                ([0.0, 0.0], [100.0, 100.0]),
                ([150.0, 50.0], [250.0, 150.0]),
            ] {
                let local = whole.local(min, max);
                let mut n = 0;
                for _ in 0..10_000 {
                    let x = min[0] + next() * (max[0] - min[0]);
                    let y = min[1] + next() * (max[1] - min[1]);
                    let brute = whole.segments.iter().any(|[a, b]| {
                        ohl_core::geometry::distance_to_segment([x, y], *a, *b) <= width
                    });
                    assert_eq!(local.contains(x, y), brute, "({x}, {y}) at {width} m");
                    assert_eq!(whole.contains(x, y), brute);
                    n += usize::from(brute);
                }
                assert!(n > 0, "some points inside");
                // Outside its box (2026-12-15: no index of its own, its
                // segments one by one): the corridor's answers within the
                // box's reach, nothing farther.
                for _ in 0..2_000 {
                    let x = min[0] - 2.0 * width + next() * (max[0] - min[0] + 4.0 * width);
                    let y = min[1] - 2.0 * width + next() * (max[1] - min[1] + 4.0 * width);
                    let mine = local.near_box([x, y], [x, y]).iter().any(|&k| {
                        let [a, b] = whole.segments[k as usize];
                        ohl_core::geometry::distance_to_segment([x, y], a, b) <= width
                    });
                    assert_eq!(local.contains(x, y), mine, "({x}, {y}) at {width} m");
                }
                // Its segments shared with the corridor, not copied.
                assert!(std::sync::Arc::ptr_eq(&local.segments, &whole.segments));
                let (lo, hi) = local.bounds().expect("segments");
                assert!(local.touches(lo, hi) && !local.local(lo, hi).is_empty());
            }
            // On the edge itself: points exactly at the width from a
            // segment's end.
            let local = whole.local([0.0, 0.0], [100.0, 100.0]);
            for k in 0..360 {
                let a = (k as f64).to_radians();
                let (x, y) = (width * a.cos(), width * a.sin());
                if x >= 0.0 && y >= 0.0 {
                    assert_eq!(local.contains(x, y), whole.contains(x, y));
                }
            }
        }
    }

    #[test]
    fn lowest_point_per_cell_and_cloud_names() {
        // A sign for "no data" is not the lowest point of its cell.
        let mut k = LowestPerCell::new(Some(2.0));
        for z in [401.0, -9999.0, 400.0] {
            k.add(1.0, 1.0, z);
        }
        assert_eq!((k.points(), k.no_heights()), (&[[1.0, 1.0, 400.0]][..], 1));
        let mut k = LowestPerCell::new(Some(2.0));
        for (x, y, z) in [
            (0.5, 0.5, 3.0),
            (1.5, 1.0, 2.0),
            (1.9, 1.9, 2.5),
            (2.5, 0.0, 9.0),
        ] {
            k.add(x, y, z);
        }
        assert_eq!(k.points(), [[1.5, 1.0, 2.0], [2.5, 0.0, 9.0]]);
        let mut all = LowestPerCell::new(None);
        all.add(0.0, 0.0, 1.0);
        all.add(0.0, 0.0, 0.0);
        assert_eq!(all.points().len(), 2);
        assert_eq!(cloud_spec("p.ohl"), (Path::new("p.ohl"), None));
        assert_eq!(
            cloud_spec("p.ohl#scan 2"),
            (Path::new("p.ohl"), Some("scan 2"))
        );
    }

    /// A `#` in the name of the folder, of the file or of the cloud.
    #[test]
    fn a_cloud_is_named_after_the_files_ending() {
        for (spec, file, name) in [
            ("/a#1/p.ohl", "/a#1/p.ohl", None),
            ("/a#1/p.ohl#scan", "/a#1/p.ohl", Some("scan")),
            ("/a/p#2.ohl", "/a/p#2.ohl", None),
            ("/a/p#2.ohl#scan", "/a/p#2.ohl", Some("scan")),
            ("/a/p.ohl#scan #3", "/a/p.ohl", Some("scan #3")),
            ("/a#1/p#2.ohl#s#3.ohl", "/a#1/p#2.ohl", Some("s#3.ohl")),
            ("/a#1/t.copc.laz", "/a#1/t.copc.laz", None),
            ("/a#1/t.copc.laz#x", "/a#1/t.copc.laz", Some("x")),
            ("/a#1/t.laz", "/a#1/t.laz", None),
            ("p.db#scan", "p.db", Some("scan")),
        ] {
            assert_eq!(cloud_spec(spec), (Path::new(file), name), "{spec}");
        }
    }

    /// Writes a small LAZ tile: a 1 m grid of ground points on a plane and,
    /// every 5th point, a vegetation point 10 m above it.
    fn write_tile(path: &Path, x0: f64, y0: f64, n: usize) {
        let mut builder = Builder::from((1, 4));
        builder.point_format.is_compressed = true;
        let header = builder.into_header().unwrap();
        let mut writer = Writer::from_path(path, header).unwrap();
        for i in 0..n {
            for j in 0..n {
                let (x, y) = (x0 + i as f64, y0 + j as f64);
                let z = 400.0 + 0.1 * x;
                writer
                    .write_point(Point {
                        x,
                        y,
                        z,
                        classification: Classification::Ground,
                        ..Default::default()
                    })
                    .unwrap();
                if (i + j) % 5 == 0 {
                    writer
                        .write_point(Point {
                            x: x + 0.5,
                            y: y + 0.5,
                            z: z + 10.0,
                            classification: Classification::HighVegetation,
                            ..Default::default()
                        })
                        .unwrap();
                }
            }
        }
        writer.close().unwrap();
    }

    fn scratch(name: &str) -> PathBuf {
        let dir = crate::temp_dirs::removed_at_end(
            std::env::temp_dir().join(format!("ohl-lidar-test-{}-{name}", std::process::id())),
        );
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    /// Tiles decoded side by side (2026-10-26) are visited as one reader
    /// visits them: tile after tile, each in its file's order (more points
    /// than a batch); a tile that does not read stops the visit after the
    /// tiles before it.
    #[test]
    fn tiles_read_side_by_side_are_visited_in_order() {
        let dir = scratch("order");
        let mut tiles = Vec::new();
        for k in 0..6 {
            let path = dir.join(format!("t{k}.laz"));
            // 300 × 300 ground points and a fifth of them again: more than
            // one batch of a tile.
            write_tile(&path, 1000.0 * k as f64, 0.0, if k == 2 { 300 } else { 40 });
            tiles.push(path);
        }
        let mut seen: Vec<(f64, f64, f64)> = Vec::new();
        let (read, skipped, points) =
            for_each_record(&tiles, None, &Budget::new(), |p| seen.push((p.x, p.y, p.z))).unwrap();
        assert_eq!((read, skipped), (6, 0));
        assert_eq!(points, seen.len() as u64);
        // The order of the files, one after another.
        let mut expected = Vec::new();
        for path in &tiles {
            let mut reader = Reader::from_path(path).unwrap();
            let all = reader.read_points(u64::MAX).unwrap();
            for p in all.points() {
                let p = p.unwrap();
                expected.push((p.x, p.y, p.z));
            }
        }
        assert!(expected.len() as u64 > TILE_BATCH);
        assert_eq!(seen, expected);
        // A tile that is no LAS file: the tiles before it visited, then the
        // error naming it.
        let bad = dir.join("t3.laz");
        std::fs::write(&bad, b"not a point cloud").unwrap();
        let mut n = 0usize;
        let e = for_each_record(&tiles, None, &Budget::new(), |_| n += 1).unwrap_err();
        assert!(matches!(&e, LidarError::File(p, _) if *p == bad), "{e}");
        let before: usize = tiles[..3]
            .iter()
            .map(|p| tile_info(p).unwrap().points as usize)
            .sum();
        assert_eq!(n, before);
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn ground_only_inside_the_corridor_every_tile_read() {
        let dir = scratch("corridor");
        write_tile(&dir.join("a.laz"), 0.0, 0.0, 50);
        write_tile(&dir.join("b.laz"), 1000.0, 0.0, 50);
        let tiles = tiles_in(&dir).unwrap();
        assert_eq!(tiles.len(), 2);
        assert_eq!(tile_info(&tiles[0]).unwrap().points, 2500 + 500);
        // A corridor 5 m either side of y = 25 across tile a only.
        let filter = GroundFilter {
            corridor: Some(Corridor::new(&[vec![[-10.0, 25.0], [60.0, 25.0]]], 5.0)),
            ..GroundFilter::default()
        };
        let (points, stats) = read_ground(&tiles, &filter, &Budget::new()).unwrap();
        // Every tile read (headers' bounds are not trusted), only the
        // points inside kept.
        assert_eq!((stats.tiles_read, stats.tiles_skipped), (2, 0));
        // Counts inside the corridor: 11 ground rows; vegetation (offset
        // +0.5 m) on rows y = 20..=29, every 5th point: 10 × 10.
        assert_eq!(stats.classes[GROUND as usize], 550);
        assert_eq!(stats.classes[5], 100);
        // Rows y = 20..=30: 11 rows of 50 ground points.
        assert_eq!(points.len(), 11 * 50);
        assert!(points.iter().all(|p| (p[1] - 25.0).abs() <= 5.0));
        // Vegetation is not ground: the surface is the plane.
        let (terrain, _) = build_terrain(&tiles, &filter, Some(3.0), &Budget::new()).unwrap();
        assert!((terrain.height(30.3, 24.6).unwrap() - (400.0 + 3.03)).abs() < 1e-6);
        assert_eq!(terrain.height(30.0, 40.0), None);
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn withheld_points_are_left_out_and_far_tiles_said() {
        let dir = scratch("withheld");
        let path = dir.join("w.laz");
        let mut builder = Builder::from((1, 4));
        builder.point_format.is_compressed = true;
        let mut writer = Writer::from_path(&path, builder.into_header().unwrap()).unwrap();
        for (k, withheld) in [false, true, false].into_iter().enumerate() {
            writer
                .write_point(Point {
                    x: k as f64,
                    y: 0.0,
                    z: 400.0,
                    is_withheld: withheld,
                    classification: Classification::Ground,
                    ..Default::default()
                })
                .unwrap();
        }
        writer.close().unwrap();
        let tiles = vec![path];
        let mut xs = Vec::new();
        for_each_point(&tiles, None, &Budget::new(), |x, _, _, _| xs.push(x)).unwrap();
        assert_eq!(xs, [0.0, 2.0]);
        // 5 km from the only structure: said so (it is read anyway).
        let far = far_tiles(&tiles, &[[5000.0, 0.0]], FAR_FROM_LINE).unwrap();
        assert_eq!(far.len(), 1);
        assert!((far[0].1 - 4998.0).abs() < 1e-9, "{}", far[0].1);
        assert!(
            far_tiles(&tiles, &[[100.0, 50.0]], FAR_FROM_LINE)
                .unwrap()
                .is_empty()
        );
        assert!(far_tiles(&tiles, &[], FAR_FROM_LINE).unwrap().is_empty());
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn thinning_keeps_the_lowest_point_per_cell() {
        let dir = scratch("thin");
        write_tile(&dir.join("a.laz"), 0.0, 0.0, 20);
        let filter = GroundFilter {
            thin: Some(4.0),
            classes: vec![GROUND, 5],
            ..GroundFilter::default()
        };
        let (points, _) = read_ground(&tiles_in(&dir).unwrap(), &filter, &Budget::new()).unwrap();
        assert_eq!(points.len(), 25);
        // Lowest per 4 m cell: the ground point at the cell's low-x edge.
        for p in &points {
            assert!(
                (p[2] - (400.0 + 0.1 * p[0])).abs() < 1e-6 && p[0] % 4.0 == 0.0,
                "{p:?}"
            );
        }
        std::fs::remove_dir_all(dir).ok();
    }

    /// The lowest point of each cell, in the order the cells were met: the
    /// same as a map of every cell keeps, also on both sides of zero, with
    /// points in the same place and cells met again much later.
    #[test]
    fn the_cells_in_tiles_keep_what_one_map_keeps() {
        let mut seed = 7u64;
        let mut next = || {
            seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
            (seed >> 33) as f64 / f64::from(1u32 << 31)
        };
        for cell in [1.0, 0.3, 7.5] {
            let mut kept = LowestPerCell::new(Some(cell));
            let mut cells: HashMap<(i64, i64), usize> = HashMap::new();
            let mut points: Vec<[f64; 3]> = Vec::new();
            for k in 0..40_000 {
                let p = [
                    (next() - 0.5) * 300.0 + if k % 3 == 0 { 2.6e6 } else { 0.0 },
                    (next() - 0.5) * 90.0,
                    (next() * 40.0).round(),
                ];
                kept.add(p[0], p[1], p[2]);
                let key = ((p[0] / cell).floor() as i64, (p[1] / cell).floor() as i64);
                match cells.get(&key) {
                    Some(&at) if points[at][2] <= p[2] => {}
                    Some(&at) => points[at] = p,
                    None => {
                        cells.insert(key, points.len());
                        points.push(p);
                    }
                }
            }
            assert_eq!(kept.points(), points, "cells of {cell} m");
        }
    }

    #[test]
    fn time_limit_stops_reading() {
        let dir = scratch("budget");
        write_tile(&dir.join("a.laz"), 0.0, 0.0, 10);
        let budget = Budget::new().time_limit(std::time::Duration::ZERO);
        let err =
            read_ground(&tiles_in(&dir).unwrap(), &GroundFilter::default(), &budget).unwrap_err();
        assert!(matches!(err, LidarError::Stopped(_)), "{err}");
        std::fs::remove_dir_all(dir).ok();
    }
}
