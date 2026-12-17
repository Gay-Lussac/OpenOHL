// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Terrain: survey points, a triangulated ground surface (TIN), ground
//! heights and profiles.
//!
//! - [`read_points`]: survey points from CSV / XYZ text (comma, semicolon,
//!   tab or space separated; optional header naming the columns), with an
//!   optional feature code and breakline id per point.
//! - [`Terrain`]: constrained Delaunay triangulation of the points
//!   (breaklines are edges the triangulation must keep: ridges, ditches,
//!   road edges), [`Terrain::height`] by linear interpolation on the
//!   triangle under a point, and [`Terrain::profile`] along a segment with a
//!   point at **every** crossing of a triangle edge, so the profile is the
//!   exact TIN surface (no sampling step to choose, no missed ridges).
//!
//! Coordinates are metres in the line's coordinate system (x east, y north,
//! z up). Cost: triangulation O(n log n) (about 1 s for 10⁶ points),
//! height queries O(√n) worst case by walking, profiles proportional to the
//! number of triangles crossed. The ground of a large point cloud (LiDAR) is
//! made in [`pieces`], together the same surface.

use std::fmt;

pub mod contours;
pub mod formats;
mod overlaps;
pub mod pieces;
pub mod progress;

pub use overlaps::Overlaps;
pub use progress::Progress;

use spade::{
    ConstrainedDelaunayTriangulation, HasPosition, Point2, PositionInTriangulation, Triangulation,
};

/// One survey point.
#[derive(Debug, Clone, PartialEq)]
pub struct SurveyPoint {
    /// Easting, m.
    pub x: f64,
    /// Northing, m.
    pub y: f64,
    /// Elevation, m.
    pub z: f64,
    /// Feature code (e.g. `"GND"`, `"ROAD"`, `"TREE"`); may be empty.
    pub code: String,
    /// Breakline id: consecutive points (in file order) with the same
    /// non-empty id are joined by breakline edges.
    pub line: String,
}

/// Errors reading or building terrain.
#[derive(Debug, Clone, PartialEq)]
pub enum TerrainError {
    /// A line of the input could not be read.
    Parse {
        /// 1-based line number.
        line: usize,
        /// What is wrong.
        message: String,
    },
    /// Fewer than three points, or all points on a line.
    Degenerate(String),
    /// Stopped by the user ([`Progress::stop`]).
    Stopped,
}

impl fmt::Display for TerrainError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Parse { line, message } => write!(f, "survey line {line}: {message}"),
            Self::Degenerate(m) => write!(f, "terrain: {m}"),
            Self::Stopped => f.write_str(progress::STOPPED),
        }
    }
}

impl std::error::Error for TerrainError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Column {
    X,
    Y,
    Z,
    Code,
    Line,
    Ignored,
}

fn column_of(name: &str) -> Column {
    match name.trim().to_ascii_lowercase().as_str() {
        "x" | "e" | "east" | "easting" => Column::X,
        "y" | "n" | "north" | "northing" => Column::Y,
        "z" | "h" | "elev" | "elevation" | "height" => Column::Z,
        "code" | "d" | "desc" | "description" | "feature" => Column::Code,
        "line" | "breakline" | "string" => Column::Line,
        _ => Column::Ignored,
    }
}

fn split_fields(line: &str) -> Vec<&str> {
    if line.contains([',', ';', '\t']) {
        line.split([',', ';', '\t']).map(str::trim).collect()
    } else {
        line.split_whitespace().collect()
    }
}

/// Reads survey points.
///
/// Without a header the columns are `x y z [code] [line]`. A first line
/// whose first field is not a number is a header naming the columns:
/// `x|e|easting`, `y|n|northing`, `z|h|elevation`, `code|d|description`,
/// `line|breakline`; other columns (e.g. a point number `p`) are ignored —
/// so PNEZD files work with a `p,n,e,z,d` header. Empty lines and lines
/// starting with `#` are skipped.
pub fn read_points(text: &str) -> Result<Vec<SurveyPoint>, TerrainError> {
    read_points_watched(text, &Progress::default())
}

/// [`read_points`], saying in `progress` how many bytes of `text` are
/// read and stopping when asked.
pub fn read_points_watched(
    text: &str,
    progress: &Progress,
) -> Result<Vec<SurveyPoint>, TerrainError> {
    progress.measure("bytes", text.len() as u64);
    let default = [Column::X, Column::Y, Column::Z, Column::Code, Column::Line];
    let mut columns: Option<Vec<Column>> = None;
    let mut points = Vec::new();
    for (k, raw) in text.lines().enumerate() {
        if k % progress::EVERY == 0 {
            progress.set(progress::offset(text, raw));
            progress.check()?;
        }
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let fields = split_fields(line);
        if columns.is_none() && points.is_empty() && fields[0].parse::<f64>().is_err() {
            let named: Vec<Column> = fields.iter().map(|f| column_of(f)).collect();
            for needed in [Column::X, Column::Y, Column::Z] {
                if !named.contains(&needed) {
                    return Err(TerrainError::Parse {
                        line: k + 1,
                        message: format!("header has no {needed:?} column"),
                    });
                }
            }
            columns = Some(named);
            continue;
        }
        let cols = columns.as_deref().unwrap_or(&default);
        let mut point = SurveyPoint {
            x: f64::NAN,
            y: f64::NAN,
            z: f64::NAN,
            code: String::new(),
            line: String::new(),
        };
        for (field, column) in fields.iter().zip(cols) {
            let number = || {
                field.parse::<f64>().map_err(|_| TerrainError::Parse {
                    line: k + 1,
                    message: format!("\"{field}\" is not a number"),
                })
            };
            match column {
                Column::X => point.x = number()?,
                Column::Y => point.y = number()?,
                Column::Z => point.z = number()?,
                Column::Code => point.code = (*field).to_owned(),
                Column::Line => point.line = (*field).to_owned(),
                Column::Ignored => {}
            }
        }
        if ![point.x, point.y, point.z].iter().all(|v| v.is_finite()) {
            return Err(TerrainError::Parse {
                line: k + 1,
                message: "needs finite x, y and z".into(),
            });
        }
        points.push(point);
    }
    progress.set(text.len() as u64);
    Ok(points)
}

#[derive(Debug, Clone, Copy)]
struct Vertex {
    position: Point2<f64>,
    z: f64,
}

impl HasPosition for Vertex {
    type Scalar = f64;

    fn position(&self) -> Point2<f64> {
        self.position
    }
}

/// A point on the ground along a profile.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GroundPoint {
    /// Fraction of the profile segment, 0–1.
    pub t: f64,
    /// Position on the ground, m.
    pub point: [f64; 3],
}

/// Most grid cells over the bounding box of the triangle index (64 Mi);
/// beyond this the cells are made larger. Only the occupied band of each
/// row is stored.
const MAX_CELLS: f64 = 67_108_864.0;

/// Uniform grid over the mesh: for every cell, the triangles whose bounding
/// box overlaps it (compressed rows: `start[c]..start[c + 1]` in `items`).
/// Each row is stored only between its first and last occupied cell: a
/// corridor across its bounding box (a diagonal line) takes memory for the
/// band it covers, not for the box.
#[derive(Debug, Clone, Default)]
struct Grid {
    origin: [f64; 2],
    cell: f64,
    nx: usize,
    ny: usize,
    /// Per row: first occupied column, and where its cells begin in
    /// `start` (`row_offset[j + 1] - row_offset[j]` cells).
    row_first: Vec<usize>,
    row_offset: Vec<usize>,
    start: Vec<usize>,
    items: Vec<u32>,
}

impl Grid {
    fn build(points: &[[f64; 3]], triangles: &[[u32; 3]]) -> Self {
        if triangles.is_empty() {
            return Self::default();
        }
        let (mut lo, mut hi) = ([f64::INFINITY; 2], [f64::NEG_INFINITY; 2]);
        let mut edge_sum = 0.0;
        for t in triangles {
            for &k in t {
                let p = points[k as usize];
                for i in 0..2 {
                    lo[i] = lo[i].min(p[i]);
                    hi[i] = hi[i].max(p[i]);
                }
            }
            let (a, b) = (points[t[0] as usize], points[t[1] as usize]);
            edge_sum += (b[0] - a[0]).hypot(b[1] - a[1]);
        }
        // Cells about twice the mean edge: a few triangles per cell. Mean
        // edge, not area / count: corridor data fills a small part of its
        // bounding box.
        let mean_edge = (edge_sum / triangles.len() as f64).max(1e-6);
        let (w, h) = ((hi[0] - lo[0]).max(1e-9), (hi[1] - lo[1]).max(1e-9));
        let cell = (2.0 * mean_edge).max((w * h / MAX_CELLS).sqrt());
        let nx = (w / cell).floor() as usize + 1;
        let ny = (h / cell).floor() as usize + 1;
        let mut grid = Self {
            origin: lo,
            cell,
            nx,
            ny,
            ..Self::default()
        };
        // The occupied span of every row.
        let (mut first, mut last) = (vec![usize::MAX; ny], vec![0usize; ny]);
        for t in triangles {
            let (i0, i1, j0, j1) = grid.cell_range(t.map(|v| points[v as usize]));
            for j in j0..=j1 {
                first[j] = first[j].min(i0);
                last[j] = last[j].max(i1);
            }
        }
        let mut offset = Vec::with_capacity(ny + 1);
        let mut acc = 0;
        for j in 0..ny {
            offset.push(acc);
            if first[j] == usize::MAX {
                first[j] = 0;
            } else {
                acc += last[j] - first[j] + 1;
            }
        }
        offset.push(acc);
        grid.row_first = first;
        grid.row_offset = offset;
        grid.start = vec![0; acc + 1];
        // Two passes: count, then fill.
        for pass in 0..2 {
            let mut fill = if pass == 1 {
                let mut acc = 0;
                for c in grid.start.iter_mut() {
                    let n = *c;
                    *c = acc;
                    acc += n;
                }
                grid.items = vec![0; acc];
                grid.start.clone()
            } else {
                Vec::new()
            };
            for (k, t) in triangles.iter().enumerate() {
                let (i0, i1, j0, j1) = grid.cell_range(t.map(|v| points[v as usize]));
                for j in j0..=j1 {
                    for i in i0..=i1 {
                        let c = grid.row_offset[j] + i - grid.row_first[j];
                        if pass == 0 {
                            grid.start[c] += 1;
                        } else {
                            grid.items[fill[c]] = k as u32;
                            fill[c] += 1;
                        }
                    }
                }
            }
        }
        grid
    }

    fn index(&self, v: f64, axis: usize, n: usize) -> usize {
        (((v - self.origin[axis]) / self.cell).floor().max(0.0) as usize).min(n - 1)
    }

    fn cell_range(&self, t: [[f64; 3]; 3]) -> (usize, usize, usize, usize) {
        let min = |a: usize| t[0][a].min(t[1][a]).min(t[2][a]);
        let max = |a: usize| t[0][a].max(t[1][a]).max(t[2][a]);
        (
            self.index(min(0), 0, self.nx),
            self.index(max(0), 0, self.nx),
            self.index(min(1), 1, self.ny),
            self.index(max(1), 1, self.ny),
        )
    }

    fn cell_items(&self, i: usize, j: usize) -> &[u32] {
        let (first, cells) = (
            self.row_first[j],
            self.row_offset[j + 1] - self.row_offset[j],
        );
        if i < first || i >= first + cells {
            return &[];
        }
        let c = self.row_offset[j] + i - first;
        &self.items[self.start[c]..self.start[c + 1]]
    }

    /// Triangles near the segment a–b (sorted, unique): the cells met when
    /// stepping along it at a quarter cell, and their neighbours across
    /// each step.
    fn along(&self, a: [f64; 2], b: [f64; 2]) -> Vec<u32> {
        if self.nx == 0 {
            return Vec::new();
        }
        let length = (b[0] - a[0]).hypot(b[1] - a[1]);
        let steps = ((length / (0.25 * self.cell)).ceil() as usize).max(1);
        let mut cells = Vec::new();
        for k in 0..=steps {
            let t = k as f64 / steps as f64;
            let (x, y) = (a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t);
            let (i, j) = (self.index(x, 0, self.nx), self.index(y, 1, self.ny));
            cells.push((i, j));
        }
        cells.dedup();
        let mut found: Vec<u32> = Vec::new();
        for w in cells
            .windows(2)
            .chain(std::iter::once(&cells[cells.len() - 1..]))
        {
            let (i, j) = w[0];
            found.extend_from_slice(self.cell_items(i, j));
            if let Some(&(i2, j2)) = w.get(1)
                && i2 != i
                && j2 != j
            {
                // Diagonal step: the two cells beside the corner too.
                found.extend_from_slice(self.cell_items(i2, j));
                found.extend_from_slice(self.cell_items(i, j2));
            }
        }
        found.sort_unstable();
        found.dedup();
        found
    }
}

/// Points, triangles (into them) and where they lie.
#[derive(Debug, Clone)]
pub(crate) struct Part {
    pub(crate) points: Vec<[f64; 3]>,
    pub(crate) triangles: Vec<[u32; 3]>,
    grid: Grid,
    /// The extent of the triangles in plan, lowest and highest corner.
    extent: ([f64; 2], [f64; 2]),
}

impl Part {
    pub(crate) fn new(points: Vec<[f64; 3]>, triangles: Vec<[u32; 3]>) -> Self {
        let grid = Grid::build(&points, &triangles);
        let mut extent = ([f64::INFINITY; 2], [f64::NEG_INFINITY; 2]);
        for p in triangles.as_flattened().iter().map(|k| points[*k as usize]) {
            extent = (
                [extent.0[0].min(p[0]), extent.0[1].min(p[1])],
                [extent.1[0].max(p[0]), extent.1[1].max(p[1])],
            );
        }
        Self {
            points,
            triangles,
            grid,
            extent,
        }
    }

    fn corners(&self, k: u32) -> [[f64; 3]; 3] {
        self.triangles[k as usize].map(|v| self.points[v as usize])
    }

    /// Height of triangle `k`'s plane at (x, y), if (x, y) is inside it
    /// (with a tolerance of 1e-9 of the triangle's size).
    fn height_in(&self, k: u32, x: f64, y: f64) -> Option<f64> {
        let [a, b, c] = self.corners(k);
        let d = area2(a, b, c);
        let q = [x, y, 0.0];
        let (wa, wb, wc) = (area2(q, b, c) / d, area2(a, q, c) / d, area2(a, b, q) / d);
        let eps = -1e-9;
        (wa >= eps && wb >= eps && wc >= eps).then(|| wa * a[2] + wb * b[2] + wc * c[2])
    }

    fn height(&self, x: f64, y: f64) -> Option<f64> {
        if self.grid.nx == 0 {
            return None;
        }
        let (i, j) = (
            self.grid.index(x, 0, self.grid.nx),
            self.grid.index(y, 1, self.grid.ny),
        );
        self.grid
            .cell_items(i, j)
            .iter()
            .find_map(|&k| self.height_in(k, x, y))
    }

    /// The triangles whose box may come within the box `lo`–`hi`; one can
    /// come more than once.
    fn near(&self, lo: [f64; 2], hi: [f64; 2], mut visit: impl FnMut(u32)) {
        let g = &self.grid;
        if g.nx == 0 {
            return;
        }
        let (i0, i1) = (g.index(lo[0], 0, g.nx), g.index(hi[0], 0, g.nx));
        let (j0, j1) = (g.index(lo[1], 1, g.ny), g.index(hi[1], 1, g.ny));
        for j in j0..=j1 {
            for i in i0..=i1 {
                for &k in g.cell_items(i, j) {
                    visit(k);
                }
            }
        }
    }

    /// Whether the box `lo`–`hi` comes near its triangles.
    fn meets(&self, lo: [f64; 2], hi: [f64; 2]) -> bool {
        (0..2).all(|k| lo[k] <= self.extent.1[k] + BESIDE && hi[k] >= self.extent.0[k] - BESIDE)
    }
}

/// How far beside a part's triangles it is still asked, m: more than the
/// tolerance of their heights.
const BESIDE: f64 = 1.0e-3;

/// What a surface consists of.
#[derive(Debug, Clone)]
pub(crate) enum Parts {
    /// One mesh.
    One(Box<Part>),
    /// Pieces of a ground ([`pieces`]), in the order of their places.
    Pieces(Vec<std::sync::Arc<pieces::Piece>>),
}

/// Points and triangles (indices into them).
type Mesh = (Vec<[f64; 3]>, Vec<[u32; 3]>);

/// A triangulated ground surface (a TIN): points and triangles, from a
/// Delaunay triangulation of survey points ([`Terrain::from_points`]) or
/// given as a mesh ([`Terrain::from_mesh`]: imported TINs, terrain-building
/// plugins). The surface may have holes (triangles removed, e.g. longer
/// than a maximum side): there is no ground there.
///
/// The ground of many points is held in [`pieces`]: shared between
/// surfaces, so that one more piece does not copy the others.
pub struct Terrain {
    parts: Parts,
    /// Where each piece's triangles begin among all ([`Terrain::triangles`]),
    /// and how many there are.
    first: Vec<usize>,
    /// The pieces reaching into each square of [`pieces::SIDE`] m.
    by_place: std::collections::HashMap<pieces::Key, Vec<u32>>,
    /// All points and triangles in one, made when asked.
    all: std::sync::OnceLock<Mesh>,
    skipped_breaklines: usize,
}

impl fmt::Debug for Terrain {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Terrain")
            .field("points", &self.num_points())
            .field("triangles", &self.num_triangles())
            .finish()
    }
}

/// Signed doubled area of a triangle in plan.
fn area2(p: [f64; 3], q: [f64; 3], r: [f64; 3]) -> f64 {
    (q[0] - p[0]) * (r[1] - p[1]) - (q[1] - p[1]) * (r[0] - p[0])
}

/// The part of the segment a–b that may lie in the box `extent`, with some
/// room; none where none does.
fn within(a: [f64; 2], b: [f64; 2], extent: ([f64; 2], [f64; 2])) -> Option<([f64; 2], [f64; 2])> {
    let d = [b[0] - a[0], b[1] - a[1]];
    let (mut from, mut to) = (0.0f64, 1.0f64);
    for k in 0..2 {
        let (lo, hi) = (extent.0[k] - 1.0, extent.1[k] + 1.0);
        if d[k] == 0.0 {
            if a[k] < lo || a[k] > hi {
                return None;
            }
            continue;
        }
        let (t, u) = ((lo - a[k]) / d[k], (hi - a[k]) / d[k]);
        from = from.max(t.min(u));
        to = to.min(t.max(u));
    }
    let at = |t: f64| [a[0] + d[0] * t, a[1] + d[1] * t];
    (from <= to).then(|| {
        (
            if from == 0.0 { a } else { at(from) },
            if to == 1.0 { b } else { at(to) },
        )
    })
}

impl Terrain {
    /// Triangulates survey points (constrained Delaunay). Points at the same
    /// x, y are merged (the first one is kept). Breakline edges that would
    /// cross an earlier breakline are skipped and counted
    /// ([`Terrain::skipped_breaklines`]). With `max_edge`, triangles with a
    /// side longer than it (in plan) are left out — no ground across gaps
    /// in the data or outside a concave survey area.
    ///
    /// Cost: O(n log n) — about 1 s per million points.
    pub fn from_points(
        points: &[SurveyPoint],
        max_edge: Option<f64>,
    ) -> Result<Self, TerrainError> {
        let has_breaklines = points
            .windows(2)
            .any(|w| !w[0].line.is_empty() && w[0].line == w[1].line);
        let vertex = |p: &SurveyPoint| Vertex {
            position: Point2::new(p.x, p.y),
            z: p.z,
        };
        let insert_error = |e: spade::InsertionError| TerrainError::Degenerate(format!("{e:?}"));
        let mut skipped_breaklines = 0;
        let tin = if has_breaklines {
            let mut tin = ConstrainedDelaunayTriangulation::<Vertex>::new();
            let mut handles = Vec::with_capacity(points.len());
            for p in points {
                let v = vertex(p);
                let handle = match tin.locate(v.position) {
                    PositionInTriangulation::OnVertex(existing) => existing,
                    _ => tin.insert(v).map_err(insert_error)?,
                };
                handles.push(handle);
            }
            for k in 1..points.len() {
                let (a, b) = (&points[k - 1], &points[k]);
                if a.line.is_empty() || a.line != b.line || handles[k - 1] == handles[k] {
                    continue;
                }
                if tin
                    .try_add_constraint(handles[k - 1], handles[k])
                    .is_empty()
                    && !tin.exists_constraint(handles[k - 1], handles[k])
                {
                    skipped_breaklines += 1;
                }
            }
            tin
        } else {
            // Bulk loading is several times faster for large point sets.
            ConstrainedDelaunayTriangulation::<Vertex>::bulk_load(
                points.iter().map(vertex).collect(),
            )
            .map_err(insert_error)?
        };
        let mut terrain = Self::from_triangulation(&tin, max_edge)?;
        terrain.skipped_breaklines = skipped_breaklines;
        Ok(terrain)
    }

    /// Triangulates plain points (x, y, z) without codes or breaklines —
    /// e.g. LiDAR ground points — like [`Terrain::from_points`], but for
    /// one thing: where four points and more lie on one circle, the
    /// highest of the surfaces joining them is taken, whatever order the
    /// points come in (2026-12-17). Of points at one place the first is
    /// kept.
    ///
    /// With sides up to a quarter of [`pieces::SIDE`] it is made in
    /// [`pieces`], on every core: the one way a LiDAR ground is made.
    pub fn from_xyz(points: &[[f64; 3]], max_edge: Option<f64>) -> Result<Self, TerrainError> {
        if let Some(e) = max_edge.filter(|e| *e <= pieces::SIDE / 4.0) {
            return Self::of_pieces(pieces::of_points(points, e)?);
        }
        let (points, triangles) = pieces::whole(points.to_vec(), max_edge)?;
        if triangles.is_empty() {
            return Err(TerrainError::Degenerate(format!(
                "{} distinct points do not span a surface (need three not on a line)",
                points.len()
            )));
        }
        Self::from_mesh(points, triangles)
    }

    fn of(parts: Parts) -> Self {
        let mut out = Self {
            parts,
            first: Vec::new(),
            by_place: Default::default(),
            all: std::sync::OnceLock::new(),
            skipped_breaklines: 0,
        };
        let mut n = 0;
        let mut by_place: std::collections::HashMap<pieces::Key, Vec<u32>> = Default::default();
        for i in 0..out.len() {
            let (here, (lo, hi)) = (out.part(i).triangles.len(), out.part(i).extent);
            out.first.push(n);
            n += here;
            if matches!(out.parts, Parts::Pieces(_)) && here > 0 {
                let from = pieces::key_of(lo[0] - BESIDE, lo[1] - BESIDE);
                let to = pieces::key_of(hi[0] + BESIDE, hi[1] + BESIDE);
                for x in from.0..=to.0 {
                    for y in from.1..=to.1 {
                        by_place.entry((x, y)).or_default().push(i as u32);
                    }
                }
            }
        }
        out.first.push(n);
        out.by_place = by_place;
        out
    }

    /// How many parts.
    fn len(&self) -> usize {
        match &self.parts {
            Parts::One(_) => 1,
            Parts::Pieces(p) => p.len(),
        }
    }

    fn part(&self, i: usize) -> &Part {
        match &self.parts {
            Parts::One(p) => p,
            Parts::Pieces(p) => &p[i].part,
        }
    }

    /// The parts whose triangles may come within the box `lo`–`hi`, in
    /// order.
    fn parts_near(&self, lo: [f64; 2], hi: [f64; 2]) -> Vec<usize> {
        if let Parts::One(_) = self.parts {
            return vec![0];
        }
        let (from, to) = (pieces::key_of(lo[0], lo[1]), pieces::key_of(hi[0], hi[1]));
        let squares = (to.0.saturating_sub(from.0).saturating_add(1) as usize)
            .saturating_mul(to.1.saturating_sub(from.1).saturating_add(1) as usize);
        let mut out: Vec<usize> = if squares > self.len() {
            (0..self.len()).collect()
        } else {
            (from.0..=to.0)
                .flat_map(|x| (from.1..=to.1).map(move |y| (x, y)))
                .filter_map(|k| self.by_place.get(&k))
                .flatten()
                .map(|&i| i as usize)
                .collect()
        };
        out.sort_unstable();
        out.dedup();
        out.retain(|&i| self.part(i).meets(lo, hi));
        out
    }

    fn from_triangulation(
        tin: &ConstrainedDelaunayTriangulation<Vertex>,
        max_edge: Option<f64>,
    ) -> Result<Self, TerrainError> {
        if tin.num_inner_faces() == 0 {
            return Err(TerrainError::Degenerate(format!(
                "{} distinct points do not span a surface (need three not on a line)",
                tin.num_vertices()
            )));
        }
        let mesh_points: Vec<[f64; 3]> = tin
            .vertices()
            .map(|v| [v.position().x, v.position().y, v.data().z])
            .collect();
        let limit2 = max_edge.map_or(f64::INFINITY, |m| m * m);
        let triangles: Vec<[u32; 3]> = tin
            .inner_faces()
            .map(|f| f.vertices().map(|v| v.fix().index() as u32))
            .filter(|t| {
                (0..3).all(|k| {
                    let (a, b) = (
                        mesh_points[t[k] as usize],
                        mesh_points[t[(k + 1) % 3] as usize],
                    );
                    (b[0] - a[0]).powi(2) + (b[1] - a[1]).powi(2) <= limit2
                })
            })
            .collect();
        Self::from_mesh(mesh_points, triangles)
    }

    /// A surface from a given mesh: points (x, y, z) and triangles (indices
    /// into the points, either orientation). Triangles with no area in plan
    /// are ignored. Overlapping triangles are not detected: the first one
    /// found wins.
    pub fn from_mesh(
        points: Vec<[f64; 3]>,
        triangles: Vec<[u32; 3]>,
    ) -> Result<Self, TerrainError> {
        if let Some(p) = points.iter().find(|p| !p.iter().all(|v| v.is_finite())) {
            return Err(TerrainError::Degenerate(format!(
                "point {p:?} is not finite"
            )));
        }
        if let Some(t) = triangles
            .iter()
            .find(|t| t.iter().any(|&k| k as usize >= points.len()))
        {
            return Err(TerrainError::Degenerate(format!(
                "triangle {t:?} refers to a point beyond the {} given",
                points.len()
            )));
        }
        let triangles: Vec<[u32; 3]> = triangles
            .into_iter()
            .filter(|t| {
                let [a, b, c] = t.map(|k| points[k as usize]);
                area2(a, b, c).abs() > 1e-12
            })
            .collect();
        if triangles.is_empty() {
            return Err(TerrainError::Degenerate("no triangle with an area".into()));
        }
        Ok(Self::of(Parts::One(Box::new(Part::new(points, triangles)))))
    }

    /// Reads and triangulates a survey file (no maximum side).
    pub fn load(path: &std::path::Path) -> Result<Self, TerrainError> {
        let text = std::fs::read_to_string(path).map_err(|e| TerrainError::Parse {
            line: 0,
            message: format!("{}: {e}", path.display()),
        })?;
        Self::from_points(&read_points(&text)?, None)
    }

    /// Number of points.
    pub fn num_points(&self) -> usize {
        match &self.parts {
            Parts::One(p) => p.points.len(),
            Parts::Pieces(p) => p.iter().map(|p| p.own()).sum(),
        }
    }

    /// Number of triangles.
    pub fn num_triangles(&self) -> usize {
        self.first.last().copied().unwrap_or(0)
    }

    /// Breakline edges skipped because they crossed earlier breaklines.
    pub fn skipped_breaklines(&self) -> usize {
        self.skipped_breaklines
    }

    /// The part triangle `k` is in and its place there.
    fn place(&self, k: usize) -> (&Part, u32) {
        let i = self.first.partition_point(|f| *f <= k) - 1;
        (self.part(i), (k - self.first[i]) as u32)
    }

    /// The corners of triangle `k` (into [`Terrain::triangles`]).
    ///
    /// # Panics
    /// Where there is no such triangle.
    pub fn corners(&self, k: usize) -> [[f64; 3]; 3] {
        let (p, k) = self.place(k);
        p.corners(k)
    }

    /// How many parts the triangles are in ([`Terrain::part_triangles`]).
    pub fn num_parts(&self) -> usize {
        self.len()
    }

    /// The triangles of part `i`: the number of the first, then each
    /// triangle's corners.
    pub fn part_triangles(
        &self,
        i: usize,
    ) -> (usize, impl ExactSizeIterator<Item = [[f64; 3]; 3]> + '_) {
        let p = self.part(i);
        let n = p.triangles.len() as u32;
        (self.first[i], (0..n).map(move |k| p.corners(k)))
    }

    /// Calls `visit` with the corners of every triangle, in order.
    pub fn each_triangle(&self, mut visit: impl FnMut(usize, [[f64; 3]; 3])) {
        for i in 0..self.len() {
            let p = self.part(i);
            for k in 0..p.triangles.len() {
                visit(self.first[i] + k, p.corners(k as u32));
            }
        }
    }

    /// The points, part by part: every point once.
    pub fn point_parts(&self) -> Vec<&[[f64; 3]]> {
        match &self.parts {
            Parts::One(p) => vec![&p.points],
            Parts::Pieces(p) => p.iter().map(|p| &p.points()[..p.own()]).collect(),
        }
    }

    /// Point `k` (into [`Terrain::points`], but for the corners a piece
    /// missing beside leaves there).
    pub fn point(&self, k: usize) -> Option<[f64; 3]> {
        let mut k = k;
        for p in self.point_parts() {
            match p.get(k) {
                Some(p) => return Some(*p),
                None => k -= p.len(),
            }
        }
        None
    }

    /// Ground height at (x, y), m; `None` where there is no ground (outside
    /// the triangles).
    pub fn height(&self, x: f64, y: f64) -> Option<f64> {
        match &self.parts {
            Parts::One(p) => p.height(x, y),
            Parts::Pieces(p) => self
                .by_place
                .get(&pieces::key_of(x, y))?
                .iter()
                .map(|&i| &p[i as usize].part)
                .filter(|p| p.meets([x, y], [x, y]))
                .find_map(|p| p.height(x, y)),
        }
    }

    /// Part of the segment a + t·(b − a), t ∈ [0, 1], inside triangle `k`
    /// in plan (Cyrus–Beck clipping against its three edges).
    fn clip(&self, k: usize, a: [f64; 2], d: [f64; 2]) -> Option<(f64, f64)> {
        let corners = self.corners(k);
        let s = area2(corners[0], corners[1], corners[2]).signum();
        let (mut lo, mut hi) = (0.0f64, 1.0f64);
        for e in 0..3 {
            let (p, q) = (corners[e], corners[(e + 1) % 3]);
            let edge = [q[0] - p[0], q[1] - p[1]];
            // Inside: s · cross(edge, x − p) ≥ 0, linear in t.
            let f0 = s * (edge[0] * (a[1] - p[1]) - edge[1] * (a[0] - p[0]));
            let f1 = s * (edge[0] * d[1] - edge[1] * d[0]);
            // Exact bounds (neighbours then meet at the same t); a
            // tolerance only for a segment running along this edge.
            let scale = edge[0].hypot(edge[1]) * d[0].hypot(d[1]);
            if f1.abs() <= 1e-12 * scale {
                if f0 < -1e-9 * edge[0].hypot(edge[1]) {
                    return None;
                }
            } else if f1 > 0.0 {
                lo = lo.max(-f0 / f1);
            } else {
                hi = hi.min(-f0 / f1);
            }
            if lo > hi {
                return None;
            }
        }
        Some((lo.clamp(0.0, 1.0), hi.clamp(0.0, 1.0)))
    }

    /// The triangles the segment a–b may meet, in order, each once.
    fn along(&self, a: [f64; 2], b: [f64; 2]) -> Vec<usize> {
        let (lo, hi) = (
            [a[0].min(b[0]), a[1].min(b[1])],
            [a[0].max(b[0]), a[1].max(b[1])],
        );
        let mut out = Vec::new();
        for i in self.parts_near(lo, hi) {
            let p = self.part(i);
            // (Of a long segment the part near it, so that its length is
            // not stepped along for every piece.)
            let near = match &self.parts {
                Parts::One(_) => Some((a, b)),
                Parts::Pieces(_) => within(a, b, p.extent),
            };
            if let Some((a, b)) = near {
                out.extend(
                    p.grid
                        .along(a, b)
                        .into_iter()
                        .map(|k| self.first[i] + k as usize),
                );
            }
        }
        out
    }

    /// Ground profile under the segment from `a` to `b` (x, y): runs of
    /// points where the segment is over ground, ending where it leaves the
    /// surface (an edge of the TIN or a hole). Points are where the segment
    /// enters and leaves each triangle — every edge crossing — so between
    /// consecutive points of a run the ground is exactly linear.
    pub fn profile(&self, a: [f64; 2], b: [f64; 2]) -> Vec<Vec<GroundPoint>> {
        let d = [b[0] - a[0], b[1] - a[1]];
        if d[0].hypot(d[1]) == 0.0 {
            return self
                .height(a[0], a[1])
                .map(|z| {
                    vec![vec![GroundPoint {
                        t: 0.0,
                        point: [a[0], a[1], z],
                    }]]
                })
                .unwrap_or_default();
        }
        let mut pieces: Vec<(f64, f64, usize)> = self
            .along(a, b)
            .into_iter()
            .filter_map(|k| self.clip(k, a, d).map(|(t0, t1)| (t0, t1, k)))
            .collect();
        pieces.sort_by(|x, y| x.0.total_cmp(&y.0).then(x.1.total_cmp(&y.1)));
        let at = |t: f64, k: usize| -> GroundPoint {
            let (x, y) = (a[0] + d[0] * t, a[1] + d[1] * t);
            // On the triangle's plane (no inside test: t is on its boundary
            // or inside by construction).
            let [p, q, r] = self.corners(k);
            let den = area2(p, q, r);
            let s = [x, y, 0.0];
            let z = (area2(s, q, r) * p[2] + area2(p, s, r) * q[2] + area2(p, q, s) * r[2]) / den;
            GroundPoint {
                t,
                point: [x, y, z],
            }
        };
        const GAP: f64 = 1e-9;
        let mut runs: Vec<Vec<GroundPoint>> = Vec::new();
        let mut reach = f64::NEG_INFINITY;
        for (t0, t1, k) in pieces {
            if t0 > reach + GAP || runs.is_empty() {
                runs.push(Vec::new());
            }
            let run = runs.last_mut().expect("pushed");
            run.push(at(t0, k));
            run.push(at(t1, k));
            reach = reach.max(t1);
        }
        for run in &mut runs {
            run.sort_by(|x, y| x.t.total_cmp(&y.t));
            run.dedup_by(|x, y| (x.t - y.t).abs() < 1e-10);
        }
        runs
    }

    /// Calls `visit` with the corners of every triangle whose bounding box
    /// may come within `radius` (in plan) of (x, y); a triangle can be
    /// visited more than once.
    pub fn triangles_near(
        &self,
        x: f64,
        y: f64,
        radius: f64,
        mut visit: impl FnMut([[f64; 3]; 3]),
    ) {
        self.triangles_near_indexed(x, y, radius, |_, corners| visit(corners));
    }

    /// [`Terrain::triangles_near`] with each triangle's index (into
    /// [`Terrain::triangles`]), e.g. to pass over a triangle visited
    /// before.
    pub fn triangles_near_indexed(
        &self,
        x: f64,
        y: f64,
        radius: f64,
        mut visit: impl FnMut(usize, [[f64; 3]; 3]),
    ) {
        let (lo, hi) = ([x - radius, y - radius], [x + radius, y + radius]);
        for i in self.parts_near(lo, hi) {
            let p = self.part(i);
            p.near(lo, hi, |k| {
                visit(self.first[i] + k as usize, p.corners(k));
            });
        }
    }

    /// All points and triangles in one.
    fn all(&self) -> (&[[f64; 3]], &[[u32; 3]]) {
        let held = match &self.parts {
            Parts::One(p) => return (&p.points, &p.triangles),
            Parts::Pieces(p) => p,
        };
        let (points, triangles) = self.all.get_or_init(|| {
            let mut points: Vec<[f64; 3]> = Vec::with_capacity(self.num_points());
            // Where each piece's own points begin.
            let mut first = std::collections::HashMap::new();
            for p in held {
                first.insert(p.key, (points.len(), p));
                points.extend(&p.points()[..p.own()]);
            }
            // A corner in a piece beside: the point there; where that piece
            // is none of these, one more point.
            let mut beside = std::collections::HashMap::new();
            let mut triangles = Vec::with_capacity(self.num_triangles());
            for p in held {
                let own = p.own();
                let places: Vec<u32> = p.points()[own..]
                    .iter()
                    .map(|q| {
                        let there = first.get(&pieces::key_of(q[0], q[1])).and_then(|(f, o)| {
                            o.points()[..o.own()]
                                .binary_search_by(|r| pieces::by_place(r, q))
                                .ok()
                                .map(|k| f + k)
                        });
                        there.unwrap_or_else(|| {
                            *beside
                                .entry([q[0].to_bits(), q[1].to_bits()])
                                .or_insert_with(|| {
                                    points.push(*q);
                                    points.len() - 1
                                })
                        }) as u32
                    })
                    .collect();
                let f = first[&p.key].0 as u32;
                triangles.extend(p.triangles().iter().map(|t| {
                    t.map(|k| {
                        if (k as usize) < own {
                            f + k
                        } else {
                            places[k as usize - own]
                        }
                    })
                }));
            }
            (points, triangles)
        });
        (points, triangles)
    }

    /// The points (x, y, z). Of a surface in [`pieces`] put together when
    /// first asked: [`Terrain::point_parts`] and
    /// [`Terrain::each_triangle`] need no second copy.
    pub fn points(&self) -> &[[f64; 3]] {
        self.all().0
    }

    /// The triangles (indices into the points); see [`Terrain::points`].
    pub fn triangles(&self) -> &[[u32; 3]] {
        self.all().1
    }

    /// The extent in plan and height: (min, max), or `None` when empty.
    pub fn bounds(&self) -> Option<([f64; 3], [f64; 3])> {
        let parts = self.point_parts();
        let mut it = parts.iter().copied().flatten();
        let first = *it.next()?;
        Some(it.fold((first, first), |(mut lo, mut hi), p| {
            for k in 0..3 {
                lo[k] = lo[k].min(p[k]);
                hi[k] = hi[k].max(p[k]);
            }
            (lo, hi)
        }))
    }

    /// The surface as a mesh: points and triangles (indices into the
    /// points).
    pub fn mesh(&self) -> (Vec<[f64; 3]>, Vec<[usize; 3]>) {
        let (points, triangles) = self.all();
        (
            points.to_vec(),
            triangles.iter().map(|t| t.map(|k| k as usize)).collect(),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn plane(x: f64, y: f64) -> f64 {
        400.0 + 0.05 * x - 0.02 * y
    }

    #[test]
    fn a_diagonal_corridor_indexes_only_its_band() {
        // A 20 km diagonal strip, 100 m wide, points every 25 m.
        let mut points = Vec::new();
        for k in 0..800 {
            for w in -2..=2 {
                let s = k as f64 * 25.0;
                let (x, y) = (
                    s / 2f64.sqrt() - w as f64 * 25.0 / 2f64.sqrt(),
                    s / 2f64.sqrt() + w as f64 * 25.0 / 2f64.sqrt(),
                );
                points.push(SurveyPoint {
                    x,
                    y,
                    z: plane(x, y),
                    code: String::new(),
                    line: String::new(),
                });
            }
        }
        let t = Terrain::from_points(&points, Some(60.0)).unwrap();
        let g = &t.part(0).grid;
        // Far fewer stored cells than the bounding box holds.
        assert!(
            g.start.len() * 20 < g.nx * g.ny,
            "{} of {}",
            g.start.len(),
            g.nx * g.ny
        );
        let (x, y) = (5000.0, 5000.0 + 10.0);
        assert!((t.height(x, y).unwrap() - plane(x, y)).abs() < 1e-6);
        assert_eq!(t.height(5000.0, 8000.0), None);
    }

    fn grid(f: impl Fn(f64, f64) -> f64, n: usize, step: f64) -> Vec<SurveyPoint> {
        let mut points = Vec::new();
        for i in 0..n {
            for j in 0..n {
                let (x, y) = (i as f64 * step, j as f64 * step);
                points.push(SurveyPoint {
                    x,
                    y,
                    z: f(x, y),
                    code: String::new(),
                    line: String::new(),
                });
            }
        }
        points
    }

    #[test]
    fn reads_plain_and_headed_files() {
        let plain = read_points("# survey\n1 2 3\n4,5,6,ROAD,r1\n\n7;8;9\n").unwrap();
        assert_eq!(plain.len(), 3);
        assert_eq!(
            (plain[1].code.as_str(), plain[1].line.as_str()),
            ("ROAD", "r1")
        );
        let pnezd = read_points("P,N,E,Z,D\n10,200.5,100.25,431.0,GND\n").unwrap();
        assert_eq!((pnezd[0].x, pnezd[0].y, pnezd[0].z), (100.25, 200.5, 431.0));
        assert_eq!(pnezd[0].code, "GND");
        let err = read_points("1 2 3\n4 five 6\n").unwrap_err();
        assert_eq!(
            err,
            TerrainError::Parse {
                line: 2,
                message: "\"five\" is not a number".into()
            }
        );
        assert!(read_points("a,b,c\n").is_err());
        assert!(read_points("1 2\n").is_err());
    }

    #[test]
    fn plane_is_reproduced_exactly() {
        let terrain = Terrain::from_points(&grid(plane, 6, 20.0), None).unwrap();
        for (x, y) in [(0.0, 0.0), (13.3, 71.9), (40.0, 40.0), (99.99, 0.01)] {
            let z = terrain.height(x, y).unwrap();
            assert!((z - plane(x, y)).abs() < 1e-9, "{x} {y}: {z}");
        }
        assert_eq!(terrain.height(-1.0, 5.0), None);
        assert_eq!(terrain.height(50.0, 100.5), None);
    }

    #[test]
    fn profile_crosses_every_edge_and_stops_outside() {
        // A ridge along x = 50 between two valleys: z = 400 + |x − 50|·0.2,
        // sampled every 25 m — the ridge line is an edge of the TIN.
        let f = |x: f64, _y: f64| 400.0 + (x - 50.0).abs() * 0.2;
        let terrain = Terrain::from_points(&grid(f, 5, 25.0), None).unwrap();
        let runs = terrain.profile([-10.0, 37.0], [90.0, 41.0]);
        assert_eq!(runs.len(), 1);
        let run = &runs[0];
        // Starts where it enters the TIN (x = 0), ends at the far end.
        assert!(run[0].point[0].abs() < 1e-9 && (run.last().unwrap().t - 1.0).abs() < 1e-12);
        // Every profile point lies on the surface; the ridge top is a point.
        for p in run {
            assert!(
                (p.point[2] - f(p.point[0], p.point[1])).abs() < 1e-9,
                "{p:?}"
            );
        }
        assert!(run.iter().any(|p| (p.point[0] - 50.0).abs() < 1e-9));
        // Between consecutive points the ground is linear: mid-points agree.
        for w in run.windows(2) {
            let m = [
                (w[0].point[0] + w[1].point[0]) / 2.0,
                (w[0].point[1] + w[1].point[1]) / 2.0,
            ];
            let z = terrain.height(m[0], m[1]).unwrap();
            assert!((z - (w[0].point[2] + w[1].point[2]) / 2.0).abs() < 1e-9);
        }
        // Fully outside: nothing.
        assert!(terrain.profile([200.0, 0.0], [300.0, 0.0]).is_empty());
    }

    #[test]
    fn breaklines_are_kept_as_edges() {
        // A flat rhombus: Delaunay joins the near corners B–D (0 m high),
        // the ridge breakline joins the far corners A–C (10 m high).
        let p = |x: f64, y: f64, z: f64, line: &str| SurveyPoint {
            x,
            y,
            z,
            code: String::new(),
            line: line.into(),
        };
        let corners = |line: &str| {
            vec![
                p(0.0, 0.0, 10.0, line),
                p(100.0, 0.0, 10.0, line),
                p(50.0, -20.0, 0.0, ""),
                p(50.0, 20.0, 0.0, ""),
            ]
        };
        let plain = Terrain::from_points(&corners(""), None).unwrap();
        assert!(plain.height(50.0, 0.0).unwrap().abs() < 1e-9);
        let ridged = Terrain::from_points(&corners("ridge"), None).unwrap();
        assert_eq!(ridged.skipped_breaklines(), 0);
        for x in [25.0, 50.0, 75.0] {
            assert!((ridged.height(x, 0.0).unwrap() - 10.0).abs() < 1e-9);
        }
    }

    #[test]
    fn long_triangles_are_left_out_as_holes() {
        // Two survey patches 100 m apart: without a limit the gap is bridged
        // by long triangles; with a 30 m limit it is a hole.
        let mut points = grid(plane, 3, 10.0);
        points.extend(grid(plane, 3, 10.0).into_iter().map(|mut p| {
            p.x += 120.0;
            p.z = plane(p.x, p.y);
            p
        }));
        let bridged = Terrain::from_points(&points, None).unwrap();
        let xyz: Vec<[f64; 3]> = points.iter().map(|p| [p.x, p.y, p.z]).collect();
        assert_eq!(
            Terrain::from_xyz(&xyz, Some(30.0)).unwrap().num_triangles(),
            Terrain::from_points(&points, Some(30.0))
                .unwrap()
                .num_triangles()
        );
        let holed = Terrain::from_points(&points, Some(30.0)).unwrap();
        assert!(bridged.height(70.0, 10.0).is_some());
        assert_eq!(holed.height(70.0, 10.0), None);
        assert!((holed.height(130.0, 10.0).unwrap() - plane(130.0, 10.0)).abs() < 1e-9);
        // A profile across the gap: two runs, ending and starting at the
        // patch edges (x = 20 and x = 120).
        let runs = holed.profile([-5.0, 10.0], [150.0, 10.0]);
        assert_eq!(runs.len(), 2, "{runs:?}");
        assert!((runs[0].last().unwrap().point[0] - 20.0).abs() < 1e-6);
        assert!((runs[1][0].point[0] - 120.0).abs() < 1e-6);
        assert_eq!(bridged.profile([-5.0, 10.0], [150.0, 10.0]).len(), 1);
    }

    #[test]
    fn given_mesh_is_used_as_is() {
        // Two triangles of a 10 m square, split along the other diagonal
        // than Delaunay would choose for these heights (both are Delaunay
        // in plan; the mesh decides).
        let points = vec![
            [0.0, 0.0, 0.0],
            [10.0, 0.0, 0.0],
            [10.0, 10.0, 0.0],
            [0.0, 10.0, 10.0],
        ];
        // Diagonal 1–3: the centre is halfway along it, at 5 m.
        let terrain = Terrain::from_mesh(points.clone(), vec![[0, 1, 3], [1, 2, 3]]).unwrap();
        assert!((terrain.height(5.0, 5.0).unwrap() - 5.0).abs() < 1e-12);
        // Diagonal 0–2: the centre is on it, at 0 m.
        let other = Terrain::from_mesh(points.clone(), vec![[0, 1, 2], [0, 2, 3]]).unwrap();
        assert!(other.height(5.0, 5.0).unwrap().abs() < 1e-12);
        // Profile across: crossings of the diagonal included, exact.
        let run = &terrain.profile([-1.0, 2.0], [11.0, 2.0])[0];
        assert_eq!(run.len(), 3, "{run:?}");
        assert!((run[1].point[0] - 8.0).abs() < 1e-9 && (run[1].point[2] - 2.0).abs() < 1e-9);
        assert!(Terrain::from_mesh(points, vec![[0, 1, 9]]).is_err());
    }

    #[test]
    fn degenerate_input_is_an_error() {
        let line: Vec<_> = (0..5)
            .map(|k| SurveyPoint {
                x: k as f64,
                y: 0.0,
                z: 0.0,
                code: String::new(),
                line: String::new(),
            })
            .collect();
        assert!(matches!(
            Terrain::from_points(&line, None),
            Err(TerrainError::Degenerate(_))
        ));
    }
}
