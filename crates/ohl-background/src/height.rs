// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! A **height model** kept in the project as a terrain background
//! (roadmap O50, first stage): GeoTIFF height tiles or ESRI ASCII grids
//! imported once into a pyramid of tiles with automatic levels of detail.
//!
//! - **Grid.** Level 0 is the sources' own grid (one height per sample,
//!   at the samples' centres); level `k` keeps every `2^k`-th sample of
//!   it each way (the samples coincide with level 0's, so a coarser
//!   level lies exactly on the finer one at its own samples). A tile holds
//!   [`CELLS`] × [`CELLS`] cells: ([`CELLS`] + 1)² samples, its last row and
//!   column the same samples as the next tile's first (a tile is meshed on
//!   its own, without its neighbours).
//! - **Storage.** Heights rounded to 1 cm (the quantisation: at most
//!   0.5 cm off), predicted from their neighbours (the median edge
//!   predictor of LOCO-I), the residuals' bytes split in planes and
//!   compressed with Zstandard: lossless at 1 cm. No-data samples kept in a
//!   mask. See [`encode`].
//! - **Extent.** Full detail (from level 0) within `near` of the line,
//!   coarser (from level `far_level`) within `far`: a tile is kept when
//!   it lies within that distance of the line ([`Plan`]).
//! - **Error.** Each tile keeps how far its samples lie from the next
//!   coarser level's surface (`dev`, m): what the drawing's error metric
//!   is made of (summed up the levels when drawn).
//!
//! A background only: never the project's ground, never read by a check.
//! Like the other backgrounds, part of the project file, not of the line:
//! not logged, not undone. An import that is stopped keeps nothing (its
//! tiles go to a table of their own, put in place in one step at the end).

use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use rusqlite::{Connection, OptionalExtension, params};

/// Cells per tile side (samples: one more).
pub const CELLS: u32 = 256;

/// Samples per tile side.
pub const SIDE: usize = CELLS as usize + 1;

/// Heights are kept at this step, m (1 cm).
pub const STEP: f64 = 0.01;

/// The Zstandard level of the tiles.
const COMPRESSION_LEVEL: i32 = 9;

/// Tables of the height model.
const SCHEMA: &str = "CREATE TABLE IF NOT EXISTS height_model (
        id INTEGER PRIMARY KEY CHECK (id = 1), source TEXT NOT NULL,
        crs TEXT NOT NULL DEFAULT '', x0 REAL NOT NULL, y0 REAL NOT NULL,
        spacing REAL NOT NULL, cols INTEGER NOT NULL, rows INTEGER NOT NULL,
        levels INTEGER NOT NULL, near REAL NOT NULL, far_level INTEGER NOT NULL,
        far REAL NOT NULL, lo REAL NOT NULL, hi REAL NOT NULL,
        created TEXT NOT NULL DEFAULT (datetime('now')));
    CREATE TABLE IF NOT EXISTS height_tile (
        level INTEGER NOT NULL, tx INTEGER NOT NULL, ty INTEGER NOT NULL,
        dev REAL NOT NULL, lo REAL NOT NULL, hi REAL NOT NULL, data BLOB NOT NULL,
        PRIMARY KEY (level, tx, ty));";

/// Levels of a height model at most.
const MOST_LEVELS: u8 = 25;

/// Samples across and down of a height model at most (2³¹).
const MAX_SAMPLES: u32 = 1 << 31;

/// Samples of one height file at most (2³¹: 46 000 × 46 000), read whole.
const MAX_FILE_SAMPLES: u64 = 1 << 31;

/// Bytes of one strip or tile of a height file at most, unpacked
/// (512 MiB).
const MAX_CHUNK_BYTES: u64 = 512 << 20;

/// The table an import writes to until it is put in place.
pub(crate) const IMPORTING: &str = "height_tile_import";

/// The height model of a project: where its grid lies and what it keeps.
#[derive(Debug, Clone, PartialEq)]
pub struct HeightModel {
    /// Where it was imported from (a folder or the first file).
    pub source: String,
    /// Coordinate system (`EPSG:<code>` or empty).
    pub crs: String,
    /// Easting of level 0's first sample (the north-west one), m.
    pub x0: f64,
    /// Northing of level 0's first sample, m.
    pub y0: f64,
    /// Level 0's sample spacing, m.
    pub spacing: f64,
    /// Level 0's samples across.
    pub cols: u32,
    /// Level 0's samples down.
    pub rows: u32,
    /// Levels of the pyramid.
    pub levels: u8,
    /// Full detail within this distance of the line, m.
    pub near: f64,
    /// The finest level kept beyond `near`.
    pub far_level: u8,
    /// Nothing kept beyond this distance of the line, m (infinite: all).
    pub far: f64,
    /// Lowest and highest height, m.
    pub lo: f64,
    /// Highest height, m.
    pub hi: f64,
}

impl HeightModel {
    /// Refuses numbers no import wrote (a damaged file, or one another
    /// program made): the views and the ground reckon with them.
    fn check(&self) -> Result<(), String> {
        let samples = 1..=MAX_SAMPLES;
        if samples.contains(&self.cols)
            && samples.contains(&self.rows)
            && (1..=MOST_LEVELS).contains(&self.levels)
            && self.far_level < self.levels
            && self.spacing > 0.0
            && [self.x0, self.y0, self.spacing]
                .iter()
                .all(|v| v.is_finite())
        {
            return Ok(());
        }
        Err(format!(
            "height model: {} × {} samples every {} m from ({}, {}), {} levels, level {} far \
             away — not a height model this program wrote",
            self.cols, self.rows, self.spacing, self.x0, self.y0, self.levels, self.far_level
        ))
    }

    /// Sample spacing of `level`, m.
    pub fn spacing_of(&self, level: u8) -> f64 {
        self.spacing * f64::from(1u32 << level.min(31))
    }

    /// Tiles of `level` across and down.
    pub fn tiles(&self, level: u8) -> (u32, u32) {
        grid_tiles(self.cols, self.rows, level)
    }

    /// Lowest and highest (x, y) of tile (`tx`, `ty`) of `level` (its
    /// samples' extent; the last tiles reach past the data, no-data there).
    pub fn tile_bounds(&self, level: u8, tx: u32, ty: u32) -> ([f64; 2], [f64; 2]) {
        let s = self.spacing_of(level);
        let w = f64::from(CELLS) * s;
        let x = self.x0 + f64::from(tx) * w;
        let y = self.y0 - f64::from(ty) * w;
        ([x, y - w], [x + w, y])
    }

    /// The data's extent: lowest and highest (x, y) of level 0's samples.
    pub fn bounds(&self) -> ([f64; 2], [f64; 2]) {
        let s = self.spacing;
        (
            [
                self.x0,
                self.y0 - f64::from(self.rows.saturating_sub(1)) * s,
            ],
            [
                self.x0 + f64::from(self.cols.saturating_sub(1)) * s,
                self.y0,
            ],
        )
    }

    /// The level to draw at `metres_per_pixel` on a map: the coarsest whose
    /// samples are not farther apart than the screen's pixels.
    pub fn level_for(&self, metres_per_pixel: f64) -> u8 {
        let mut level = 0u8;
        while level + 1 < self.levels && self.spacing_of(level + 1) <= metres_per_pixel {
            level += 1;
        }
        level
    }
}

/// Tiles of `level` across and down for a grid of `cols` × `rows`.
fn grid_tiles(cols: u32, rows: u32, level: u8) -> (u32, u32) {
    let d = 1u64 << level.min(31);
    let cells = |n: u32| (u64::from(n.saturating_sub(1))).div_ceil(d).max(1);
    let t = |n: u32| cells(n).div_ceil(u64::from(CELLS)) as u32;
    (t(cols), t(rows))
}

/// Levels of a grid: down to the level where one tile holds it all.
pub(crate) fn grid_levels(cols: u32, rows: u32) -> u8 {
    let mut k = 0u8;
    while grid_tiles(cols, rows, k) != (1, 1) && k + 1 < MOST_LEVELS {
        k += 1;
    }
    k + 1
}

/// The tiles kept: (level, tx, ty) → (deviation, lowest, highest height),
/// m.
pub type TileIndex = BTreeMap<(u8, u32, u32), [f32; 3]>;

/// A tile's heights, m: [`SIDE`] × [`SIDE`] samples row by row from the
/// north-west, NaN where there is no data.
#[derive(Debug, Clone, PartialEq)]
pub struct HeightTile {
    /// Its level.
    pub level: u8,
    /// Its column of tiles.
    pub tx: u32,
    /// Its row of tiles.
    pub ty: u32,
    /// How far its samples lie from the next coarser level's surface, m.
    pub dev: f32,
    /// Its heights.
    pub h: Vec<f32>,
}

/// A source file: a GeoTIFF or an ESRI ASCII grid.
#[derive(Debug, Clone, PartialEq)]
pub struct Source {
    /// The file.
    pub path: PathBuf,
    /// Easting of its first (north-west) sample's centre, m.
    pub x: f64,
    /// Northing of its first sample's centre, m.
    pub y: f64,
    /// Sample spacing, m.
    pub spacing: f64,
    /// Samples across.
    pub cols: u32,
    /// Samples down.
    pub rows: u32,
    /// Its coordinate system's EPSG code, when it names one.
    pub epsg: Option<u16>,
    /// The file's size, bytes.
    pub bytes: u64,
}

/// Whether `p` is a height file this import reads.
pub fn is_height_file(p: &Path) -> bool {
    let e = p
        .extension()
        .map(|e| e.to_string_lossy().to_lowercase())
        .unwrap_or_default();
    matches!(e.as_str(), "tif" | "tiff" | "asc")
}

/// The height files of `paths`: files as given, folders' files (one
/// level down too), sorted by name.
pub fn height_files(paths: &[PathBuf]) -> Vec<PathBuf> {
    files_of(paths, &is_height_file)
}

/// The files of `paths` that `wanted` takes: files as given, folders' files
/// (one level down too), sorted by name.
pub(crate) fn files_of(paths: &[PathBuf], wanted: &dyn Fn(&Path) -> bool) -> Vec<PathBuf> {
    fn walk(dir: &Path, depth: u8, wanted: &dyn Fn(&Path) -> bool, out: &mut Vec<PathBuf>) {
        let Ok(rd) = std::fs::read_dir(dir) else {
            return;
        };
        for e in rd.flatten() {
            let p = e.path();
            if p.is_dir() {
                if depth > 0 {
                    walk(&p, depth - 1, wanted, out);
                }
            } else if wanted(&p) {
                out.push(p);
            }
        }
    }
    let mut out = Vec::new();
    for p in paths {
        if p.is_dir() {
            walk(p, 1, wanted, &mut out);
        } else if wanted(p) {
            out.push(p.clone());
        }
    }
    out.sort();
    out.dedup();
    out
}

/// The EPSG code a `.prj` file next to `path` names (its last authority:
/// the projected system's).
fn prj_epsg(path: &Path) -> Option<u16> {
    let text = std::fs::read_to_string(path.with_extension("prj"))
        .or_else(|_| std::fs::read_to_string(path.with_extension("PRJ")))
        .ok()?;
    let at = text.rfind("\"EPSG\"")?;
    text[at + 6..]
        .trim_start_matches([',', ' '])
        .trim_start_matches('"')
        .chars()
        .take_while(char::is_ascii_digit)
        .collect::<String>()
        .parse()
        .ok()
}

/// An ESRI ASCII grid's header, and the line its data starts on.
struct AscHeader {
    cols: u32,
    rows: u32,
    x: f64,
    y: f64,
    spacing: f64,
    nodata: Option<f64>,
}

fn asc_header(text: &str) -> Result<(AscHeader, usize), String> {
    let mut v: HashMap<String, f64> = HashMap::new();
    let mut corner = (true, true);
    let mut offset = 0;
    for line in text.split_inclusive('\n') {
        let mut it = line.split_whitespace();
        let Some(k) = it.next() else {
            offset += line.len();
            continue;
        };
        let k = k.to_ascii_lowercase();
        if !k.starts_with(|c: char| c.is_ascii_alphabetic()) {
            break;
        }
        let val: f64 = it
            .next()
            .and_then(|s| s.parse().ok())
            .ok_or_else(|| format!("ASCII grid header: no number after {k}"))?;
        match k.as_str() {
            "xllcenter" => corner.0 = false,
            "yllcenter" => corner.1 = false,
            _ => {}
        }
        let k = k.replace("center", "corner");
        v.insert(k, val);
        offset += line.len();
    }
    let get = |k: &str| {
        v.get(k)
            .copied()
            .ok_or_else(|| format!("ASCII grid header: no {k}"))
    };
    let (cols, rows, s) = (get("ncols")?, get("nrows")?, get("cellsize")?);
    if !(cols >= 1.0 && rows >= 1.0 && s > 0.0) {
        return Err("ASCII grid header: sizes must be positive".into());
    }
    let (cols, rows) = (cols as u32, rows as u32);
    let half = |c: bool| if c { 0.5 * s } else { 0.0 };
    let x = get("xllcorner")? + half(corner.0);
    let y_low = get("yllcorner")? + half(corner.1);
    Ok((
        AscHeader {
            cols,
            rows,
            x,
            y: y_low + f64::from(rows - 1) * s,
            spacing: s,
            nodata: v.get("nodata_value").copied(),
        },
        offset,
    ))
}

/// Reads `path`'s header: where its grid lies, its system.
pub fn scan(path: &Path) -> Result<Source, String> {
    let at = |e: &dyn std::fmt::Display| format!("{}: {e}", path.display());
    let bytes = std::fs::metadata(path).map_err(|e| at(&e))?.len();
    let asc = path
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("asc"));
    if asc {
        // The header is in the first lines.
        use std::io::Read;
        let mut head = String::new();
        std::fs::File::open(path)
            .map_err(|e| at(&e))?
            .take(4096)
            .read_to_string(&mut head)
            .map_err(|e| at(&e))?;
        let (h, _) = asc_header(&head).map_err(|e| at(&e))?;
        return Ok(Source {
            path: path.to_path_buf(),
            x: h.x,
            y: h.y,
            spacing: h.spacing,
            cols: h.cols,
            rows: h.rows,
            epsg: prj_epsg(path),
            bytes,
        });
    }
    let (g, epsg) = crate::georef_of(path)?;
    if (g.px - g.py).abs() > 1e-9 * g.px {
        return Err(at(&format!(
            "samples {} × {} m: only square samples are read",
            g.px, g.py
        )));
    }
    let file = std::fs::File::open(path).map_err(|e| at(&e))?;
    let mut d = tiff::decoder::Decoder::new(std::io::BufReader::new(file)).map_err(|e| at(&e))?;
    let (cols, rows) = d.dimensions().map_err(|e| at(&e))?;
    match d.colortype().map_err(|e| at(&e))? {
        tiff::ColorType::Gray(_) => {}
        c => {
            return Err(at(&format!(
                "{c:?}: a height file holds one band of heights"
            )));
        }
    }
    Ok(Source {
        path: path.to_path_buf(),
        x: g.x0 + 0.5 * g.px,
        y: g.y0 - 0.5 * g.py,
        spacing: g.px,
        cols,
        rows,
        epsg: epsg.or_else(|| prj_epsg(path)),
        bytes,
    })
}

/// Whether `v` is a height ground can have, m (the bounds of
/// `ohl_terrain::HEIGHTS`, 2026-12-24): what lies outside is a sign for "no
/// data", whether the file says so or not.
fn is_height(v: f64) -> bool {
    (-500.0..=9000.0).contains(&v)
}

/// The samples of a height file of `cols` × `rows`, refused past
/// [`MAX_FILE_SAMPLES`]: they are read whole.
fn samples(cols: u32, rows: u32) -> Result<usize, String> {
    let n = u64::from(cols) * u64::from(rows);
    if n == 0 || n > MAX_FILE_SAMPLES {
        return Err(format!(
            "{cols} × {rows} samples: 1 to {MAX_FILE_SAMPLES} read from one file"
        ));
    }
    usize::try_from(n).map_err(|e| e.to_string())
}

/// Reads `src`'s heights, m, row by row from the north-west (NaN: no data).
pub fn read_heights(src: &Source) -> Result<Vec<f32>, String> {
    let path = &src.path;
    let at = |e: &dyn std::fmt::Display| format!("{}: {e}", path.display());
    let n = samples(src.cols, src.rows).map_err(|e| at(&e))?;
    if path
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("asc"))
    {
        let text = std::fs::read_to_string(path).map_err(|e| at(&e))?;
        let (h, start) = asc_header(&text).map_err(|e| at(&e))?;
        // A number takes a digit and a space at least.
        let mut out = Vec::with_capacity(n.min(text.len() / 2 + 1));
        for t in text[start..].split_ascii_whitespace() {
            if out.len() == n {
                return Err(at(&format!("more than {} × {} numbers", h.cols, h.rows)));
            }
            let v: f64 = t
                .parse()
                .map_err(|_| at(&format!("not a number: {t:.20}")))?;
            out.push(if h.nodata == Some(v) || !is_height(v) {
                f32::NAN
            } else {
                v as f32
            });
        }
        if out.len() != n {
            return Err(at(&format!(
                "{} numbers for a grid of {} × {}",
                out.len(),
                h.cols,
                h.rows
            )));
        }
        return Ok(out);
    }
    use tiff::decoder::DecodingResult as D;
    let file = std::fs::File::open(path).map_err(|e| at(&e))?;
    let mut d = tiff::decoder::Decoder::new(std::io::BufReader::new(file))
        .map_err(|e| at(&e))?
        .with_limits({
            // The file's samples (of 8 bytes at most), however its strips
            // or tiles are laid out.
            let bytes = n.saturating_mul(8).max(MAX_CHUNK_BYTES as usize);
            let mut limits = tiff::decoder::Limits::default();
            limits.decoding_buffer_size = bytes;
            limits.intermediate_buffer_size = bytes;
            limits.ifd_value_size = bytes;
            limits
        });
    let nodata: Option<f64> = d
        .get_tag_ascii_string(tiff::tags::Tag::GdalNodata)
        .ok()
        .and_then(|s| s.trim().trim_end_matches('\0').parse().ok());
    let img = match d.read_image() {
        Ok(img) => img,
        Err(e) => {
            // An LZW chunk without its end code (some producers leave it
            // out): read again by chunk, more leniently.
            if lzw_compressed(path) {
                return read_lzw_tiff(path, src.cols, src.rows, nodata)
                    .map_err(|why| at(&format!("{e}; read again by chunk: {why}")));
            }
            return Err(at(&e));
        }
    };
    let conv = |v: f64| {
        if nodata == Some(v) || !is_height(v) {
            f32::NAN
        } else {
            v as f32
        }
    };
    let out: Vec<f32> = match img {
        D::F32(v) => v.into_iter().map(|x| conv(f64::from(x))).collect(),
        D::F64(v) => v.into_iter().map(conv).collect(),
        D::I16(v) => v.into_iter().map(|x| conv(f64::from(x))).collect(),
        D::U16(v) => v.into_iter().map(|x| conv(f64::from(x))).collect(),
        D::I32(v) => v.into_iter().map(|x| conv(f64::from(x))).collect(),
        D::U32(v) => v.into_iter().map(|x| conv(f64::from(x))).collect(),
        D::I8(v) => v.into_iter().map(|x| conv(f64::from(x))).collect(),
        D::U8(v) => v.into_iter().map(|x| conv(f64::from(x))).collect(),
        _ => {
            return Err(at(
                &"sample format not read (64-bit integers or 16-bit floats)",
            ));
        }
    };
    if out.len() != n {
        return Err(at(&format!(
            "{} samples for {} × {} (one band expected)",
            out.len(),
            src.cols,
            src.rows
        )));
    }
    Ok(out)
}

/// Whether the TIFF at `path` is LZW-compressed.
fn lzw_compressed(path: &Path) -> bool {
    std::fs::File::open(path)
        .ok()
        .and_then(|f| tiff::decoder::Decoder::new(std::io::BufReader::new(f)).ok())
        .and_then(|mut d| {
            d.find_tag_unsigned::<u16>(tiff::tags::Tag::Compression)
                .ok()
                .flatten()
        })
        == Some(5)
}

/// Reads a one-band LZW TIFF chunk by chunk (tiles or strips), each chunk
/// decoded as far as its data goes: a chunk without its end code is taken
/// as it is, and samples a chunk cut short does not hold stay no data
/// (never a height made up). Predictors: none, horizontal (integers),
/// floating point. Heights in m, row by row from the north-west.
pub fn read_lzw_tiff(
    path: &Path,
    cols: u32,
    rows: u32,
    nodata: Option<f64>,
) -> Result<Vec<f32>, String> {
    use tiff::tags::Tag;
    let e = |e: tiff::TiffError| e.to_string();
    let bytes = std::fs::read(path).map_err(|e| e.to_string())?;
    let big = bytes.starts_with(b"MM");
    let mut d = tiff::decoder::Decoder::new(std::io::Cursor::new(&bytes[..])).map_err(e)?;
    let bits = d
        .find_tag_unsigned::<u16>(Tag::BitsPerSample)
        .map_err(e)?
        .unwrap_or(1);
    let format = d
        .find_tag_unsigned::<u16>(Tag::SampleFormat)
        .map_err(e)?
        .unwrap_or(1);
    let predictor = d
        .find_tag_unsigned::<u16>(Tag::Predictor)
        .map_err(e)?
        .unwrap_or(1);
    let spp = d
        .find_tag_unsigned::<u16>(Tag::SamplesPerPixel)
        .map_err(e)?
        .unwrap_or(1);
    if spp != 1 || !matches!(bits, 8 | 16 | 32 | 64) {
        return Err(format!(
            "{spp} samples of {bits} bits: one band of 8 to 64 bits read"
        ));
    }
    let b = usize::from(bits / 8);
    let (cw, ch, offsets, counts) = match d.find_tag_unsigned::<u32>(Tag::TileWidth).map_err(e)? {
        Some(tw) => (
            tw,
            d.get_tag_u32(Tag::TileLength).map_err(e)?,
            d.get_tag_u64_vec(Tag::TileOffsets).map_err(e)?,
            d.get_tag_u64_vec(Tag::TileByteCounts).map_err(e)?,
        ),
        None => (
            cols,
            d.find_tag_unsigned::<u32>(Tag::RowsPerStrip)
                .map_err(e)?
                .unwrap_or(rows)
                .min(rows),
            d.get_tag_u64_vec(Tag::StripOffsets).map_err(e)?,
            d.get_tag_u64_vec(Tag::StripByteCounts).map_err(e)?,
        ),
    };
    let n = samples(cols, rows)?;
    let chunk_bytes = u64::from(cw)
        .checked_mul(u64::from(ch))
        .and_then(|v| v.checked_mul(b as u64))
        .filter(|v| (1..=MAX_CHUNK_BYTES.max(n as u64 * b as u64)).contains(v))
        .ok_or_else(|| format!("strips or tiles of {cw} × {ch} samples: not read"))?
        as usize;
    let (cw, ch) = (cw as usize, ch as usize);
    let across = (cols as usize).div_ceil(cw);
    let value = |s: &[u8]| -> f64 {
        let mut a = [0u8; 8];
        a[..b].copy_from_slice(s);
        if big {
            a[..b].reverse();
        }
        let u = u64::from_le_bytes(a);
        match (format, b) {
            (3, 4) => f64::from(f32::from_bits(u as u32)),
            (3, 8) => f64::from_bits(u),
            (2, _) => {
                // Sign-extended.
                let sh = 64 - 8 * b as u32;
                ((u << sh) as i64 >> sh) as f64
            }
            _ => u as f64,
        }
    };
    let mut out = vec![f32::NAN; n];
    let mut row = vec![0u8; cw * b];
    let mut chunk = vec![0u8; chunk_bytes];
    for (k, (&off, &len)) in offsets.iter().zip(&counts).enumerate() {
        let raw = bytes
            .get(off as usize..off.saturating_add(len) as usize)
            .ok_or("a chunk lies past the file's end")?;
        let mut dec =
            weezl::decode::Configuration::with_tiff_size_switch(weezl::BitOrder::Msb, 8).build();
        let (mut inp, mut got) = (0, 0);
        loop {
            let r = dec.decode_bytes(&raw[inp..], &mut chunk[got..]);
            inp += r.consumed_in;
            got += r.consumed_out;
            match r.status {
                // Called again (with the input left, or none) until the
                // chunk is full or nothing more comes out.
                Ok(weezl::LzwStatus::Ok)
                    if got < chunk.len() && (r.consumed_in > 0 || r.consumed_out > 0) => {}
                Ok(_) => break,
                Err(why) => return Err(format!("chunk {k}: {why}")),
            }
        }
        let (c0, r0) = ((k % across) * cw, (k / across) * ch);
        // Whole rows the chunk holds.
        for j in 0..(got / (cw * b)).min(ch) {
            let gr = r0 + j;
            if gr >= rows as usize {
                break;
            }
            row.copy_from_slice(&chunk[j * cw * b..(j + 1) * cw * b]);
            match predictor {
                1 => {}
                2 => {
                    // Horizontal differences of the samples.
                    let mut prev = 0u64;
                    for s in row.chunks_mut(b) {
                        let mut a = [0u8; 8];
                        a[..b].copy_from_slice(s);
                        if big {
                            a[..b].reverse();
                        }
                        prev = prev.wrapping_add(u64::from_le_bytes(a));
                        let mut v = prev.to_le_bytes();
                        if big {
                            v[..b].reverse();
                        }
                        s.copy_from_slice(&v[..b]);
                    }
                }
                3 => {
                    // Differences of the bytes, then the bytes of each
                    // sample in planes, the most significant first.
                    for i in 1..row.len() {
                        row[i] = row[i].wrapping_add(row[i - 1]);
                    }
                    let planes = row.clone();
                    for s in 0..cw {
                        for byte in 0..b {
                            let at = if big { byte } else { b - 1 - byte };
                            row[s * b + at] = planes[byte * cw + s];
                        }
                    }
                }
                p => return Err(format!("predictor {p} not read")),
            }
            for i in 0..cw {
                let gc = c0 + i;
                if gc >= cols as usize {
                    break;
                }
                let v = value(&row[i * b..(i + 1) * b]);
                out[gr * cols as usize + gc] = if nodata == Some(v) || !is_height(v) {
                    f32::NAN
                } else {
                    v as f32
                };
            }
        }
    }
    Ok(out)
}

/// The sources' common grid, or why they have none: same spacing, samples
/// on one lattice, the same system. Returns (x0, y0, spacing, cols, rows)
/// and each source's first column and row on it.
#[allow(clippy::type_complexity)]
pub fn common_grid(
    sources: &[Source],
) -> Result<((f64, f64, f64, u32, u32), Vec<(u32, u32)>), String> {
    let first = sources
        .first()
        .ok_or("no height files (.tif, .tiff, .asc)")?;
    let s = first.spacing;
    let mut codes: Vec<u16> = sources.iter().filter_map(|x| x.epsg).collect();
    codes.sort_unstable();
    codes.dedup();
    if codes.len() > 1 {
        return Err(format!(
            "the files are in different systems ({}): convert them to one first",
            codes
                .iter()
                .map(|c| format!("EPSG:{c}"))
                .collect::<Vec<_>>()
                .join(", ")
        ));
    }
    // The spacing first: a file of another spacing is not on the lattice
    // either, and that is the reason to give.
    if let Some(x) = sources.iter().find(|x| (x.spacing - s).abs() > 1e-6 * s) {
        return Err(format!(
            "{}: samples every {} m, {} every {} m — one spacing only (resample first)",
            x.path.display(),
            x.spacing,
            first.path.display(),
            s
        ));
    }
    let x0 = sources.iter().map(|x| x.x).fold(f64::INFINITY, f64::min);
    let y0 = sources
        .iter()
        .map(|x| x.y)
        .fold(f64::NEG_INFINITY, f64::max);
    let mut at = Vec::with_capacity(sources.len());
    let (mut cols, mut rows) = (0u32, 0u32);
    for x in sources {
        let (fc, fr) = ((x.x - x0) / s, (y0 - x.y) / s);
        if (fc - fc.round()).abs() > 1e-3 || (fr - fr.round()).abs() > 1e-3 {
            return Err(format!(
                "{}: its samples are not on the other files' grid (shifted by a part of \
                 a sample): resample first",
                x.path.display()
            ));
        }
        let (c, r) = (fc.round() as u32, fr.round() as u32);
        cols = cols.max(c + x.cols);
        rows = rows.max(r + x.rows);
        at.push((c, r));
    }
    Ok(((x0, y0, s, cols, rows), at))
}

/// The distance from rectangle `lo`–`hi` to segment `a`–`b`.
pub(crate) fn rect_segment(lo: [f64; 2], hi: [f64; 2], a: [f64; 2], b: [f64; 2]) -> f64 {
    let inside = |p: [f64; 2]| p[0] >= lo[0] && p[0] <= hi[0] && p[1] >= lo[1] && p[1] <= hi[1];
    if inside(a) || inside(b) {
        return 0.0;
    }
    let pt_rect = |p: [f64; 2]| {
        let dx = (lo[0] - p[0]).max(p[0] - hi[0]).max(0.0);
        let dy = (lo[1] - p[1]).max(p[1] - hi[1]).max(0.0);
        dx.hypot(dy)
    };
    let pt_seg = |p: [f64; 2]| {
        let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
        let l2 = dx * dx + dy * dy;
        let t = if l2 > 0.0 {
            (((p[0] - a[0]) * dx + (p[1] - a[1]) * dy) / l2).clamp(0.0, 1.0)
        } else {
            0.0
        };
        (p[0] - a[0] - t * dx).hypot(p[1] - a[1] - t * dy)
    };
    // Crossing an edge: distance 0 (seen as a corner at distance 0 below
    // is not enough when the segment passes through).
    let corners = [lo, [hi[0], lo[1]], hi, [lo[0], hi[1]]];
    let cross = |p: [f64; 2], q: [f64; 2]| {
        // (On one line but apart: not crossing.)
        let apart = |k: usize| p[k].max(q[k]) < a[k].min(b[k]) || p[k].min(q[k]) > a[k].max(b[k]);
        if apart(0) || apart(1) {
            return false;
        }
        let o = |u: [f64; 2], v: [f64; 2], w: [f64; 2]| {
            (v[0] - u[0]) * (w[1] - u[1]) - (v[1] - u[1]) * (w[0] - u[0])
        };
        o(a, b, p) * o(a, b, q) <= 0.0 && o(p, q, a) * o(p, q, b) <= 0.0
    };
    if (0..4).any(|i| cross(corners[i], corners[(i + 1) % 4])) {
        return 0.0;
    }
    pt_rect(a).min(pt_rect(b)).min(
        corners
            .iter()
            .map(|c| pt_seg(*c))
            .fold(f64::INFINITY, f64::min),
    )
}

/// The distance from rectangle `lo`–`hi` to the nearest of `lines`
/// (infinite without lines).
pub fn rect_to_lines(lo: [f64; 2], hi: [f64; 2], lines: &[Vec<[f64; 2]>]) -> f64 {
    let mut d = f64::INFINITY;
    for l in lines {
        if l.len() == 1 {
            d = d.min(rect_segment(lo, hi, l[0], l[0]));
        }
        for w in l.windows(2) {
            d = d.min(rect_segment(lo, hi, w[0], w[1]));
            if d == 0.0 {
                return 0.0;
            }
        }
    }
    d
}

/// What an import keeps: full detail within `near` of the line, from
/// `far_level` on within `far` (infinite: everywhere the data is).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Extent {
    /// Full detail within this distance of the line, m.
    pub near: f64,
    /// The finest level beyond `near`.
    pub far_level: u8,
    /// Nothing beyond this distance of the line, m.
    pub far: f64,
}

/// The tiles an import writes, by level, and the sources it reads.
#[derive(Debug, Clone)]
pub struct Plan {
    /// The model the import makes (without heights yet).
    pub model: HeightModel,
    /// Tiles per level.
    pub tiles: Vec<Vec<(u32, u32)>>,
    /// The sources read (index into the scanned sources), by the order
    /// they are read in.
    pub read: Vec<usize>,
    /// Each source's first column and row on the grid.
    pub at: Vec<(u32, u32)>,
}

/// Measured rates for the estimate (2026-12-15, an Apple M1 Max, 8
/// threads; 8 279 tiles of 1 km, 2 m heights, LZW float GeoTIFF, 9.4 GB:
/// full detail within 2 km and 16 m to 50 km took 13.2 s for 1 549 tiles,
/// everything at full detail 34.0 s for 43 044 tiles; the two rates below
/// fit both; see the user guide's table).
pub mod rates {
    /// Bytes kept per tile on average (all levels): 70.5 kB measured in
    /// the Alps with a corridor, 63.0 kB everywhere (valleys and plains
    /// keep fewer).
    pub const BYTES_PER_TILE: f64 = 70_000.0;
    /// Source bytes read and decoded per second.
    pub const SOURCE_BYTES_PER_SEC: f64 = 750e6;
    /// Tiles encoded and written per second.
    pub const TILES_PER_SEC: f64 = 2000.0;
}

impl Plan {
    /// Tiles in all.
    pub fn tile_count(&self) -> usize {
        self.tiles.iter().map(Vec::len).sum()
    }

    /// Bytes the sources read hold.
    pub fn source_bytes(&self, sources: &[Source]) -> u64 {
        self.read.iter().map(|&i| sources[i].bytes).sum()
    }

    /// The estimate: bytes added to the project and the time.
    pub fn estimate(&self, sources: &[Source]) -> (u64, Duration) {
        let n = self.tile_count() as f64;
        let bytes = n * rates::BYTES_PER_TILE;
        let secs = self.source_bytes(sources) as f64 / rates::SOURCE_BYTES_PER_SEC
            + n / rates::TILES_PER_SEC;
        (bytes as u64, Duration::from_secs_f64(secs))
    }
}

/// A straight piece of the line in plan.
pub type Segment = ([f64; 2], [f64; 2]);

/// The pieces of `lines`; a line of one point as a piece of no length.
pub(crate) fn segments(lines: &[Vec<[f64; 2]>]) -> Vec<Segment> {
    let mut out = Vec::new();
    for l in lines {
        if l.len() == 1 {
            out.push((l[0], l[0]));
        }
        out.extend(l.windows(2).map(|w| (w[0], w[1])));
    }
    out
}

/// The tiles of `level` from `block.0` to before `block.1` (column, row)
/// within `reach` of `near`, into `out` ([`cells_near`]).
pub(crate) fn tiles_near(
    model: &HeightModel,
    level: u8,
    block: ([u32; 2], [u32; 2]),
    near: &[Segment],
    reach: f64,
    out: &mut Vec<(u32, u32)>,
) {
    let wide = |c: [u32; 2]| c.map(i64::from);
    let mut cells = Vec::new();
    let bounds = |c: [i64; 2]| model.tile_bounds(level, c[0] as u32, c[1] as u32);
    let block = (wide(block.0), wide(block.1));
    cells_near(&bounds, block, near, reach, &mut cells);
    out.extend(cells.iter().map(|c| (c[0] as u32, c[1] as u32)));
}

/// The cells from `block.0` to before `block.1` (column, row; `bounds` gives
/// each one's lowest and highest x and y) within `reach` of `near`, into
/// `out`: the block halved again and again, each half looked at with the
/// pieces near it only (2026-12-17: every tile with every span took
/// 5 minutes for a whole country).
pub(crate) fn cells_near(
    bounds: &dyn Fn([i64; 2]) -> ([f64; 2], [f64; 2]),
    block: ([i64; 2], [i64; 2]),
    near: &[Segment],
    reach: f64,
    out: &mut Vec<[i64; 2]>,
) {
    let (from, to) = block;
    if from[0] >= to[0] || from[1] >= to[1] {
        return;
    }
    let one = to[0] - from[0] == 1 && to[1] - from[1] == 1;
    let (a, b) = (bounds(from), bounds([to[0] - 1, to[1] - 1]));
    let lo = [a.0[0].min(b.0[0]), a.0[1].min(b.0[1])];
    let hi = [a.1[0].max(b.1[0]), a.1[1].max(b.1[1])];
    if one {
        if near.iter().any(|s| rect_segment(lo, hi, s.0, s.1) <= reach) {
            out.push(from);
        }
        return;
    }
    // (A millimetre more, so that rounding leaves nothing out; the tile
    // itself is tested exactly above.)
    let near: Vec<Segment> = near
        .iter()
        .filter(|s| rect_segment(lo, hi, s.0, s.1) <= reach + 1e-3)
        .copied()
        .collect();
    if near.is_empty() {
        return;
    }
    let k = usize::from(to[1] - from[1] > to[0] - from[0]);
    let middle = from[k] + (to[k] - from[k]) / 2;
    let (mut end, mut start) = (to, from);
    end[k] = middle;
    start[k] = middle;
    cells_near(bounds, (from, end), &near, reach, out);
    cells_near(bounds, (start, to), &near, reach, out);
}

/// Plans an import of `sources` (scanned) in `crs` around `lines` (the
/// line's polylines; none: everything at full detail within `far`).
pub fn plan(
    sources: &[Source],
    crs: &str,
    lines: &[Vec<[f64; 2]>],
    extent: Extent,
) -> Result<Plan, String> {
    let ((x0, y0, s, cols, rows), at) = common_grid(sources)?;
    let levels = grid_levels(cols, rows);
    let far_level = extent.far_level.min(levels - 1);
    let mut model = HeightModel {
        source: String::new(),
        crs: crs.to_owned(),
        x0,
        y0,
        spacing: s,
        cols,
        rows,
        levels,
        near: extent.near,
        far_level,
        far: extent.far,
        lo: 0.0,
        hi: 0.0,
    };
    // Where the files are: a coarse occupancy, to leave out tiles with no
    // file under them (the corridor's tiles in a gap of the data).
    let mut tiles = Vec::with_capacity(levels as usize);
    let rects = source_rects(sources);
    let index = SourceIndex::new(&rects);
    for level in 0..levels {
        let (nx, ny) = model.tiles(level);
        let reach = if level < far_level {
            extent.near
        } else {
            extent.far
        };
        let mut kept: Vec<(u32, u32)> = if lines.is_empty() || reach.is_infinite() {
            (0..ny)
                .flat_map(|ty| (0..nx).map(move |tx| (tx, ty)))
                .collect()
        } else {
            let mut near = Vec::new();
            let all = segments(lines);
            tiles_near(&model, level, ([0, 0], [nx, ny]), &all, reach, &mut near);
            near.sort_unstable_by_key(|&(tx, ty)| (ty, tx));
            near
        };
        kept.retain(|&(tx, ty)| {
            let (lo, hi) = model.tile_bounds(level, tx, ty);
            index.any(lo, hi)
        });
        tiles.push(kept);
    }
    // The sources under a kept tile, read north to south, west to east
    // (tiles finish row by row: few held at once).
    let mut wanted = vec![false; sources.len()];
    for (level, kept) in tiles.iter().enumerate() {
        for &(tx, ty) in kept {
            let (lo, hi) = model.tile_bounds(level as u8, tx, ty);
            for i in index.hits(lo, hi) {
                wanted[i] = true;
            }
        }
    }
    let mut read: Vec<usize> = (0..sources.len()).filter(|&i| wanted[i]).collect();
    read.sort_by(|&a, &b| at[a].1.cmp(&at[b].1).then(at[a].0.cmp(&at[b].0)));
    model.source = String::new();
    Ok(Plan {
        model,
        tiles,
        read,
        at,
    })
}

/// The sources' extents: lowest and highest (x, y) of their samples.
fn source_rects(sources: &[Source]) -> Vec<([f64; 2], [f64; 2])> {
    sources
        .iter()
        .map(|x| {
            (
                [x.x, x.y - f64::from(x.rows.saturating_sub(1)) * x.spacing],
                [x.x + f64::from(x.cols.saturating_sub(1)) * x.spacing, x.y],
            )
        })
        .collect()
}

/// A coarse grid of the sources' rectangles, to find those under a tile.
pub(crate) struct SourceIndex<'a> {
    rects: &'a [([f64; 2], [f64; 2])],
    lo: [f64; 2],
    cell: f64,
    n: [usize; 2],
    cells: Vec<Vec<usize>>,
}

impl<'a> SourceIndex<'a> {
    pub(crate) fn new(rects: &'a [([f64; 2], [f64; 2])]) -> Self {
        let mut lo = [f64::INFINITY; 2];
        let mut hi = [f64::NEG_INFINITY; 2];
        let mut size = 0.0f64;
        for (a, b) in rects {
            for k in 0..2 {
                lo[k] = lo[k].min(a[k]);
                hi[k] = hi[k].max(b[k]);
            }
            size = size.max(b[0] - a[0]).max(b[1] - a[1]);
        }
        let cell = size.max(1.0);
        let n = [
            (((hi[0] - lo[0]) / cell) as usize + 1).min(4096),
            (((hi[1] - lo[1]) / cell) as usize + 1).min(4096),
        ];
        let cell = cell.max((hi[0] - lo[0]).max(hi[1] - lo[1]) / 4095.0);
        let mut me = Self {
            rects,
            lo,
            cell,
            n,
            cells: vec![Vec::new(); n[0] * n[1]],
        };
        for (i, (a, b)) in rects.iter().enumerate() {
            let (c0, c1) = me.range(*a, *b);
            for cy in c0[1]..=c1[1] {
                for cx in c0[0]..=c1[0] {
                    me.cells[cy * n[0] + cx].push(i);
                }
            }
        }
        me
    }

    fn range(&self, a: [f64; 2], b: [f64; 2]) -> ([usize; 2], [usize; 2]) {
        let c = |v: f64, k: usize| {
            (((v - self.lo[k]) / self.cell).floor().max(0.0) as usize).min(self.n[k] - 1)
        };
        ([c(a[0], 0), c(a[1], 1)], [c(b[0], 0), c(b[1], 1)])
    }

    pub(crate) fn hits(&self, lo: [f64; 2], hi: [f64; 2]) -> Vec<usize> {
        let (c0, c1) = self.range(lo, hi);
        let mut out = Vec::new();
        for cy in c0[1]..=c1[1] {
            for cx in c0[0]..=c1[0] {
                for &i in &self.cells[cy * self.n[0] + cx] {
                    let (a, b) = self.rects[i];
                    if a[0] <= hi[0] && b[0] >= lo[0] && a[1] <= hi[1] && b[1] >= lo[1] {
                        out.push(i);
                    }
                }
            }
        }
        out.sort_unstable();
        out.dedup();
        out
    }

    fn any(&self, lo: [f64; 2], hi: [f64; 2]) -> bool {
        !self.hits(lo, hi).is_empty()
    }
}

/// The median edge predictor (LOCO-I): from the samples west `a`, north
/// `b` and north-west `c`.
fn med(a: i32, b: i32, c: i32) -> i32 {
    if c >= a.max(b) {
        a.min(b)
    } else if c <= a.min(b) {
        a.max(b)
    } else {
        a.wrapping_add(b).wrapping_sub(c)
    }
}

/// Encodes a tile's heights: 1 cm steps, predicted, residual byte planes,
/// Zstandard; a no-data mask when there is no data somewhere. Lossless at 1 cm.
pub fn encode(h: &[f32]) -> Vec<u8> {
    let n = SIDE * SIDE;
    debug_assert_eq!(h.len(), n);
    let mut q = vec![0i32; n];
    let mut gaps = false;
    let mut last = 0i32;
    for (i, v) in h.iter().enumerate() {
        if v.is_nan() {
            gaps = true;
            // A gap takes the sample before it (predicted well, said by
            // the mask).
            q[i] = last;
        } else {
            q[i] = (f64::from(*v) / STEP).round() as i32;
            last = q[i];
        }
    }
    let mut planes = vec![0u8; 4 * n];
    for j in 0..SIDE {
        for i in 0..SIDE {
            let k = j * SIDE + i;
            let p = match (i, j) {
                (0, 0) => 0,
                (_, 0) => q[k - 1],
                (0, _) => q[k - SIDE],
                _ => med(q[k - 1], q[k - SIDE], q[k - SIDE - 1]),
            };
            let r = q[k].wrapping_sub(p);
            let z = ((r << 1) ^ (r >> 31)) as u32;
            for (b, byte) in z.to_le_bytes().iter().enumerate() {
                planes[b * n + k] = *byte;
            }
        }
    }
    let mut out = vec![1u8, u8::from(gaps)];
    let body = zstd::bulk::compress(&planes, COMPRESSION_LEVEL).unwrap_or_default();
    out.extend_from_slice(&(body.len() as u32).to_le_bytes());
    out.extend_from_slice(&body);
    if gaps {
        let mut mask = vec![0u8; n.div_ceil(8)];
        for (i, v) in h.iter().enumerate() {
            if v.is_nan() {
                mask[i / 8] |= 1 << (i % 8);
            }
        }
        out.extend_from_slice(&zstd::bulk::compress(&mask, COMPRESSION_LEVEL).unwrap_or_default());
    }
    out
}

/// A tile as kept ([`encode`]) packed again for browsers, which unpack
/// Deflate (as zlib writes it) but not Zstandard: the same layout and the
/// same bytes inside.
pub fn for_browsers(data: &[u8]) -> Result<Vec<u8>, String> {
    let n = SIDE * SIDE;
    let (body, mask) = parts(data)?;
    let pack = |packed: &[u8], most: usize| -> Result<Vec<u8>, String> {
        let plain = zstd::bulk::decompress(packed, most).map_err(|e| e.to_string())?;
        let mut z = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::new(5));
        std::io::Write::write_all(&mut z, &plain).map_err(|e| e.to_string())?;
        z.finish().map_err(|e| e.to_string())
    };
    let body = pack(body, 4 * n)?;
    let mut out = data[..2].to_vec();
    out.extend_from_slice(&(body.len() as u32).to_le_bytes());
    out.extend_from_slice(&body);
    if data[1] != 0 {
        out.extend_from_slice(&pack(mask, n.div_ceil(8))?);
    }
    Ok(out)
}

/// The packed residuals and mask of a tile as kept.
fn parts(data: &[u8]) -> Result<(&[u8], &[u8]), String> {
    if data.len() < 6 || data[0] != 1 {
        return Err("height tile: unknown format".into());
    }
    let len = u32::from_le_bytes([data[2], data[3], data[4], data[5]]) as usize;
    let end = len.checked_add(6).filter(|e| *e <= data.len());
    let end = end.ok_or("height tile: cut short")?;
    Ok((&data[6..end], &data[end..]))
}

/// Decodes a tile's heights ([`encode`]).
pub fn decode(data: &[u8]) -> Result<Vec<f32>, String> {
    let n = SIDE * SIDE;
    let (body, mask) = parts(data)?;
    let gaps = data[1] != 0;
    let planes = zstd::bulk::decompress(body, 4 * n).map_err(|e| e.to_string())?;
    if planes.len() != 4 * n {
        return Err("height tile: wrong size".into());
    }
    let mut q = vec![0i32; n];
    for j in 0..SIDE {
        for i in 0..SIDE {
            let k = j * SIDE + i;
            let z = u32::from_le_bytes([
                planes[k],
                planes[n + k],
                planes[2 * n + k],
                planes[3 * n + k],
            ]);
            let r = ((z >> 1) as i32) ^ -((z & 1) as i32);
            let p = match (i, j) {
                (0, 0) => 0,
                (_, 0) => q[k - 1],
                (0, _) => q[k - SIDE],
                _ => med(q[k - 1], q[k - SIDE], q[k - SIDE - 1]),
            };
            q[k] = p.wrapping_add(r);
        }
    }
    let mut h: Vec<f32> = q.iter().map(|v| (f64::from(*v) * STEP) as f32).collect();
    if gaps {
        let mask = zstd::bulk::decompress(mask, n.div_ceil(8)).map_err(|e| e.to_string())?;
        for (i, v) in h.iter_mut().enumerate() {
            if mask.get(i / 8).is_some_and(|m| m & (1 << (i % 8)) != 0) {
                *v = f32::NAN;
            }
        }
    }
    Ok(h)
}

/// How far a tile's samples lie from the surface the next coarser level
/// draws there, m: its even samples, each coarse cell drawn as two
/// triangles split along the diagonal from its north-east to its
/// south-west corner (as the 3D view meshes it), so a sample on a cell's
/// edge is measured from the edge's middle and one at its centre from
/// the diagonal's middle.
pub fn deviation(h: &[f32]) -> f32 {
    let at = |i: usize, j: usize| h[j * SIDE + i];
    let mut dev = 0f32;
    for j in 0..SIDE {
        for i in 0..SIDE {
            if i % 2 == 0 && j % 2 == 0 {
                continue;
            }
            let v = at(i, j);
            if v.is_nan() {
                continue;
            }
            // The coarse samples it lies between (two, on an edge; the
            // diagonal's two, at a centre).
            let (a, b) = match (i % 2, j % 2) {
                (1, 0) => (at(i - 1, j), at(i + 1, j)),
                (0, 1) => (at(i, j - 1), at(i, j + 1)),
                _ => (at(i + 1, j - 1), at(i - 1, j + 1)),
            };
            if a.is_nan() || b.is_nan() {
                continue;
            }
            dev = dev.max((v - 0.5 * (a + b)).abs());
        }
    }
    dev
}

/// What an import says as it goes: the stage, done and whole; and whether
/// it should stop.
pub struct Watch<'a> {
    /// A new stage ("reading the files", "bytes") with its whole.
    pub stage: &'a (dyn Fn(&str, &'static str, u64) + Sync),
    /// Done so far in the stage.
    pub done: &'a (dyn Fn(u64) + Sync),
    /// Whether Stop was asked.
    pub stopped: &'a (dyn Fn() -> bool + Sync),
    /// Nothing can be stopped any more (the tiles are being put in place).
    pub keeping: &'a (dyn Fn() -> bool + Sync),
    /// Threads that read and pack at most (0: as many as the computer has,
    /// eight at most). Fewer leave room for other work beside.
    pub threads: usize,
}

impl Watch<'_> {
    /// How many threads read and pack.
    pub(crate) fn threads(&self) -> usize {
        match self.threads {
            0 => threads(),
            n => n.min(threads()),
        }
    }
}

/// Nobody watches and nobody stops.
pub const UNWATCHED: Watch<'static> = Watch {
    stage: &|_, _, _| {},
    done: &|_| {},
    stopped: &|| false,
    keeping: &|| true,
    threads: 0,
};

/// Refuses height files that name another system than `crs`, the lines'.
pub fn same_system(sources: &[Source], crs: &str) -> Result<(), String> {
    let code = crs
        .strip_prefix("EPSG:")
        .and_then(|c| c.trim().parse::<u16>().ok());
    match code.and_then(|p| Some((p, sources.iter().filter_map(|s| s.epsg).find(|c| *c != p)?))) {
        Some((p, c)) => Err(format!(
            "the files are in EPSG:{c}, the project in EPSG:{p}: convert the files first"
        )),
        None => Ok(()),
    }
}

/// A tile being filled: heights and which source each came from (the one
/// last in name order wins where files overlap).
struct Filling {
    h: Vec<f32>,
    rank: Vec<u32>,
    left: usize,
}

/// What an import did.
#[derive(Debug, Clone, PartialEq)]
pub struct Imported {
    /// The model kept.
    pub model: HeightModel,
    /// Tiles kept, by level.
    pub tiles: Vec<usize>,
    /// Bytes the tiles hold.
    pub bytes: u64,
    /// Files read.
    pub files: usize,
    /// Time taken.
    pub took: Duration,
}

/// Threads that read the sources.
pub(crate) fn threads() -> usize {
    std::thread::available_parallelism()
        .map_or(4, std::num::NonZero::get)
        .clamp(1, 8)
}

/// The height model's tables of a project file.
pub struct HeightStore {
    conn: Connection,
}

impl std::fmt::Debug for HeightStore {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("HeightStore").finish_non_exhaustive()
    }
}

/// Reads the tiles of a model (one per drawing thread).
impl HeightStore {
    /// Opens (or creates) the tables in project file `path`.
    pub fn open(path: &Path) -> Result<Self, String> {
        let conn = ohl_project_file::open(path)?;
        conn.execute_batch(SCHEMA).map_err(|e| e.to_string())?;
        Ok(Self { conn })
    }

    /// Opens project file `path` to read it only (the drawing's readers);
    /// `None` when it keeps no height model.
    pub fn read_only(path: &Path) -> Result<Option<Self>, String> {
        let me = Self {
            conn: ohl_project_file::open_beside(path)?,
        };
        Ok(me.model()?.map(|_| me))
    }

    /// The model kept, if any.
    pub fn model(&self) -> Result<Option<HeightModel>, String> {
        let has: bool = self
            .conn
            .query_row(
                "SELECT count(*) FROM sqlite_master WHERE name = 'height_model'",
                [],
                |r| r.get::<_, i64>(0),
            )
            .map_err(|e| e.to_string())?
            > 0;
        if !has {
            return Ok(None);
        }
        let model = self
            .conn
            .query_row(
                "SELECT source, crs, x0, y0, spacing, cols, rows, levels, near, far_level, far,
                 lo, hi FROM height_model WHERE id = 1",
                [],
                |r| {
                    Ok(HeightModel {
                        source: r.get(0)?,
                        crs: r.get(1)?,
                        x0: r.get(2)?,
                        y0: r.get(3)?,
                        spacing: r.get(4)?,
                        cols: r.get(5)?,
                        rows: r.get(6)?,
                        levels: r.get(7)?,
                        near: r.get(8)?,
                        far_level: r.get(9)?,
                        far: r.get::<_, f64>(10)?,
                        lo: r.get(11)?,
                        hi: r.get(12)?,
                    })
                },
            )
            .optional()
            .map_err(|e| e.to_string())?;
        if let Some(m) = &model {
            m.check()?;
        }
        Ok(model)
    }

    /// Every tile kept: (level, tx, ty) → (dev, lo, hi), m.
    pub fn index(&self) -> Result<TileIndex, String> {
        let mut stmt = self
            .conn
            .prepare("SELECT level, tx, ty, dev, lo, hi FROM height_tile")
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map([], |r| {
                Ok((
                    (r.get(0)?, r.get(1)?, r.get(2)?),
                    [
                        r.get::<_, f64>(3)? as f32,
                        r.get::<_, f64>(4)? as f32,
                        r.get::<_, f64>(5)? as f32,
                    ],
                ))
            })
            .map_err(|e| e.to_string())?;
        rows.collect::<Result<_, _>>().map_err(|e| e.to_string())
    }

    /// Tile (`level`, `tx`, `ty`) as kept ([`encode`]), if it is.
    pub fn data(&self, level: u8, tx: u32, ty: u32) -> Result<Option<Vec<u8>>, String> {
        self.conn
            .prepare_cached("SELECT data FROM height_tile WHERE level = ?1 AND tx = ?2 AND ty = ?3")
            .map_err(|e| e.to_string())?
            .query_row(params![level, tx, ty], |r| r.get(0))
            .optional()
            .map_err(|e| e.to_string())
    }

    /// Tile (`level`, `tx`, `ty`), if kept.
    pub fn tile(&self, level: u8, tx: u32, ty: u32) -> Result<Option<HeightTile>, String> {
        let row: Option<(f64, Vec<u8>)> = self
            .conn
            .prepare_cached(
                "SELECT dev, data FROM height_tile WHERE level = ?1 AND tx = ?2 AND ty = ?3",
            )
            .map_err(|e| e.to_string())?
            .query_row(params![level, tx, ty], |r| Ok((r.get(0)?, r.get(1)?)))
            .optional()
            .map_err(|e| e.to_string())?;
        row.map(|(dev, data)| {
            Ok(HeightTile {
                level,
                tx,
                ty,
                dev: dev as f32,
                h: decode(&data)?,
            })
        })
        .transpose()
    }

    /// Bytes the tiles hold.
    pub fn bytes(&self) -> Result<u64, String> {
        self.conn
            .query_row(
                "SELECT coalesce(sum(length(data)), 0) FROM height_tile",
                [],
                |r| r.get::<_, i64>(0),
            )
            .map(|b| b as u64)
            .map_err(|e| e.to_string())
    }

    /// Removes the height model; whether there was one.
    pub fn delete(&self) -> Result<bool, String> {
        let n = self
            .conn
            .execute("DELETE FROM height_model", [])
            .map_err(|e| e.to_string())?;
        self.conn
            .execute("DELETE FROM height_tile", [])
            .map_err(|e| e.to_string())?;
        Ok(n > 0)
    }

    /// Imports `sources` (scanned, sorted by name) as `plan` says; replaces
    /// the model kept. Stopped, nothing is kept.
    pub fn import(
        &mut self,
        sources: &[Source],
        plan: &Plan,
        source: &str,
        watch: &Watch<'_>,
    ) -> Result<Imported, String> {
        let started = Instant::now();
        let m = &plan.model;
        let conn = &mut self.conn;
        let e = |e: rusqlite::Error| e.to_string();
        conn.execute_batch(&format!(
            "DROP TABLE IF EXISTS {IMPORTING};
             CREATE TABLE {IMPORTING} (level INTEGER NOT NULL, tx INTEGER NOT NULL,
               ty INTEGER NOT NULL, dev REAL NOT NULL, lo REAL NOT NULL, hi REAL NOT NULL,
               data BLOB NOT NULL, PRIMARY KEY (level, tx, ty));"
        ))
        .map_err(e)?;
        let result = fill(conn, sources, plan, watch);
        let (counts, bytes, lo, hi) = match result {
            Ok(v) if !(watch.stopped)() && (watch.keeping)() => v,
            Ok(_) => {
                let _ = conn.execute_batch(&format!("DROP TABLE IF EXISTS {IMPORTING}"));
                return Err(crate::height::STOPPED.into());
            }
            Err(why) => {
                let _ = conn.execute_batch(&format!("DROP TABLE IF EXISTS {IMPORTING}"));
                return Err(why);
            }
        };
        (watch.stage)("putting the tiles in place", "", 0);
        let mut model = m.clone();
        model.source = source.to_owned();
        model.lo = lo;
        model.hi = hi;
        let tx = conn.transaction().map_err(e)?;
        tx.execute_batch(&format!(
            "DELETE FROM height_model; DROP TABLE height_tile;
             ALTER TABLE {IMPORTING} RENAME TO height_tile;"
        ))
        .map_err(e)?;
        tx.execute(
            "INSERT INTO height_model (id, source, crs, x0, y0, spacing, cols, rows, levels,
             near, far_level, far, lo, hi) VALUES (1, ?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10,
             ?11, ?12, ?13)",
            params![
                model.source,
                model.crs,
                model.x0,
                model.y0,
                model.spacing,
                model.cols,
                model.rows,
                model.levels,
                model.near,
                model.far_level,
                if model.far.is_finite() {
                    model.far
                } else {
                    1e300
                },
                model.lo,
                model.hi
            ],
        )
        .map_err(e)?;
        tx.commit().map_err(e)?;
        if !model.far.is_finite() {
            model.far = 1e300;
        }
        Ok(Imported {
            model,
            tiles: counts,
            bytes,
            files: plan.read.len(),
            took: started.elapsed(),
        })
    }
}

/// What a stopped import says.
pub const STOPPED: &str = "stopped: nothing was kept, the project is as it was";

/// Tiles encoded at once (on all threads), then stored.
const BATCH: usize = 64;

fn sql(c: &Connection, q: &str) -> Result<(), String> {
    c.execute_batch(q).map_err(|e| e.to_string())
}

/// Encodes `batch` (tiles filled) on all threads and stores it in the
/// import table: tiles without any data left out; counts by level, the
/// bytes and the lowest and highest height summed up.
fn store(
    conn: &Connection,
    batch: Vec<((u8, u32, u32), Vec<f32>)>,
    counts: &mut [usize],
    sums: &mut (u64, f64, f64),
    inserted: &mut usize,
    threads: usize,
) -> Result<(), String> {
    type Done = ((u8, u32, u32), f32, f32, f32, Vec<u8>);
    let encode_one = |(key, h): &((u8, u32, u32), Vec<f32>)| -> Option<Done> {
        let (mut lo, mut hi) = (f32::INFINITY, f32::NEG_INFINITY);
        for v in h.iter().filter(|v| !v.is_nan()) {
            lo = lo.min(*v);
            hi = hi.max(*v);
        }
        (lo <= hi).then(|| (*key, deviation(h), lo, hi, encode(h)))
    };
    let per = batch.len().div_ceil(threads).max(1);
    let done: Vec<Option<Done>> = std::thread::scope(|scope| {
        let parts: Vec<_> = batch
            .chunks(per)
            .map(|part| scope.spawn(move || part.iter().map(encode_one).collect::<Vec<_>>()))
            .collect();
        parts
            .into_iter()
            .flat_map(|p| p.join().unwrap_or_else(|e| std::panic::resume_unwind(e)))
            .collect()
    });
    let mut stmt = conn
        .prepare_cached(&format!(
            "INSERT INTO {IMPORTING} (level, tx, ty, dev, lo, hi, data)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)"
        ))
        .map_err(|e| e.to_string())?;
    // No data at all: not kept.
    for ((level, tx, ty), dev, lo, hi, data) in done.into_iter().flatten() {
        sums.0 += data.len() as u64;
        sums.1 = sums.1.min(f64::from(lo));
        sums.2 = sums.2.max(f64::from(hi));
        stmt.execute(params![
            level,
            tx,
            ty,
            f64::from(dev),
            f64::from(lo),
            f64::from(hi),
            data
        ])
        .map_err(|e| e.to_string())?;
        counts[level as usize] += 1;
        *inserted += 1;
        if inserted.is_multiple_of(2000) {
            sql(conn, "COMMIT; BEGIN")?;
        }
    }
    Ok(())
}

/// Reads the sources and writes the tiles to the import table: (tiles by
/// level, bytes, lowest and highest height).
#[allow(clippy::too_many_lines)]
fn fill(
    conn: &mut Connection,
    sources: &[Source],
    plan: &Plan,
    watch: &Watch<'_>,
) -> Result<(Vec<usize>, u64, f64, f64), String> {
    let m = &plan.model;
    // Each kept tile: how many read sources lie under it.
    let mut left: HashMap<(u8, u32, u32), usize> = HashMap::new();
    // Each source: the tiles over it.
    let mut over: Vec<Vec<(u8, u32, u32)>> = vec![Vec::new(); sources.len()];
    let mut is_read = vec![false; sources.len()];
    for &i in &plan.read {
        is_read[i] = true;
    }
    let rects = source_rects(sources);
    let index = SourceIndex::new(&rects);
    for (level, kept) in plan.tiles.iter().enumerate() {
        let level = level as u8;
        let d = 1u64 << level;
        for &(tx, ty) in kept {
            // The tile's samples on level 0: columns c0..=c1, rows r0..=r1.
            let c0 = u64::from(tx) * u64::from(CELLS) * d;
            let r0 = u64::from(ty) * u64::from(CELLS) * d;
            let (c1, r1) = (c0 + u64::from(CELLS) * d, r0 + u64::from(CELLS) * d);
            let mut n = 0;
            let (lo, hi) = m.tile_bounds(level, tx, ty);
            for i in index.hits(lo, hi) {
                let src = &sources[i];
                if !is_read[i] {
                    continue;
                }
                let (sc, sr) = plan.at[i];
                let (sc, sr) = (u64::from(sc), u64::from(sr));
                let (ec, er) = (sc + u64::from(src.cols), sr + u64::from(src.rows));
                if sc <= c1 && ec > c0 && sr <= r1 && er > r0 {
                    over[i].push((level, tx, ty));
                    n += 1;
                }
            }
            left.insert((level, tx, ty), n);
        }
    }
    let total_bytes: u64 = plan.read.iter().map(|&i| sources[i].bytes).sum();
    (watch.stage)("reading the height files", "bytes", total_bytes);
    let mut filling: HashMap<(u8, u32, u32), Filling> = HashMap::new();
    let mut counts = vec![0usize; m.levels as usize];
    // Bytes kept, lowest and highest height.
    let mut sums = (0u64, f64::INFINITY, f64::NEG_INFINITY);
    // Tiles filled, encoded and stored a batch at a time (encoded on all
    // threads).
    let mut finished: Vec<((u8, u32, u32), Vec<f32>)> = Vec::new();
    let mut read_bytes = 0u64;
    let next = AtomicUsize::new(0);
    let order = &plan.read;
    let threads = watch.threads();
    let mut insert_count = 0usize;
    // Written in transactions of some thousand tiles (the write-ahead log
    // stays small); this connection is used on this thread only.
    let conn: &Connection = conn;
    sql(conn, "BEGIN")?;
    let outcome: Result<(), String> = std::thread::scope(|scope| {
        let (send, recv) =
            std::sync::mpsc::sync_channel::<(usize, Result<Vec<f32>, String>)>(threads * 2);
        for _ in 0..threads {
            let send = send.clone();
            let next = &next;
            scope.spawn(move || {
                loop {
                    if (watch.stopped)() {
                        break;
                    }
                    let k = next.fetch_add(1, Ordering::Relaxed);
                    let Some(&i) = order.get(k) else {
                        break;
                    };
                    if send.send((i, read_heights(&sources[i]))).is_err() {
                        break;
                    }
                }
            });
        }
        drop(send);
        // Tiles finished, encoded on the reading threads' side: here.
        for (i, heights) in recv {
            if (watch.stopped)() {
                // The readers stop at their next file.
                next.store(usize::MAX / 2, Ordering::Relaxed);
                return Ok(());
            }
            let heights = match heights {
                Ok(h) => h,
                Err(why) => {
                    next.store(usize::MAX / 2, Ordering::Relaxed);
                    return Err(why);
                }
            };
            let src = &sources[i];
            let (sc, sr) = plan.at[i];
            for &(level, tx_, ty_) in &over[i] {
                let key = (level, tx_, ty_);
                let f = filling.entry(key).or_insert_with(|| Filling {
                    h: vec![f32::NAN; SIDE * SIDE],
                    rank: vec![0; SIDE * SIDE],
                    left: left[&key],
                });
                let d = 1u64 << level;
                let c0 = u64::from(tx_) * u64::from(CELLS) * d;
                let r0 = u64::from(ty_) * u64::from(CELLS) * d;
                for j in 0..SIDE as u64 {
                    let gr = r0 + j * d;
                    if gr < u64::from(sr) || gr >= u64::from(sr) + u64::from(src.rows) {
                        continue;
                    }
                    let row = (gr - u64::from(sr)) as usize * src.cols as usize;
                    for ii in 0..SIDE as u64 {
                        let gc = c0 + ii * d;
                        if gc < u64::from(sc) || gc >= u64::from(sc) + u64::from(src.cols) {
                            continue;
                        }
                        let v = heights[row + (gc - u64::from(sc)) as usize];
                        let k = j as usize * SIDE + ii as usize;
                        let rank = i as u32 + 1;
                        if !v.is_nan() && rank >= f.rank[k] {
                            f.h[k] = v;
                            f.rank[k] = rank;
                        }
                    }
                }
                f.left -= 1;
                if f.left == 0 {
                    let f = filling.remove(&key).expect("just filled");
                    finished.push((key, f.h));
                }
            }
            if finished.len() >= BATCH {
                let batch = std::mem::take(&mut finished);
                store(
                    conn,
                    batch,
                    &mut counts,
                    &mut sums,
                    &mut insert_count,
                    threads,
                )?;
            }
            read_bytes += src.bytes;
            (watch.done)(read_bytes);
        }
        let batch = std::mem::take(&mut finished);
        store(
            conn,
            batch,
            &mut counts,
            &mut sums,
            &mut insert_count,
            threads,
        )
    });
    sql(conn, "COMMIT")?;
    outcome?;
    let (bytes, lo, hi) = sums;
    if (watch.stopped)() {
        return Ok((counts, bytes, lo, hi));
    }
    if lo > hi {
        return Err("the height files hold no heights where the line is".into());
    }
    Ok((counts, bytes, lo, hi))
}
