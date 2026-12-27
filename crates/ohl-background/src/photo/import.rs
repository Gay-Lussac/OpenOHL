// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Pictures already on the disk made into photo tiles.
//!
//! 1. [`PhotoFiles::scan`] reads each picture's place and size (its header
//!    only).
//! 2. [`PhotoFiles::plan`] says which pictures are read and how many tiles
//!    are made: a picture gives tiles at the level nearest its own pixels
//!    within [`Wanted::reach`] of the lines, and tiles of the far level
//!    everywhere. A far tile is made of the coarsest pictures that show
//!    all there is of it: a country's coarse set is read, not the fine one once more.
//! 3. [`PhotoPlan::estimate`] decodes and encodes a few of these very
//!    pictures: the size and the time follow from them, not from a table.
//! 4. [`PhotoStore::import`] reads the pictures side by side, one
//!    transaction a picture, then makes each coarser level of the finer
//!    one ([`PhotoStore::import`] says what a stop leaves).
//!
//! **Going on.** A picture is recorded once its every tile is kept, with a
//! fingerprint of which those were. The next plan leaves out what is
//! recorded and unchanged: after a stop, a power cut or with new files,
//! further lines or a wider corridor, only what is missing is read. Tiles
//! whose finer ones changed wait in a table of their own until they are
//! made again.
//!
//! **Memory.** As many pictures are decoded at once as fit in
//! [`DECODED_BYTES`]; tiles that lie on several pictures wait for the last
//! of them, and pictures are read in an order that keeps neighbours
//! together.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant, UNIX_EPOCH};

use rusqlite::params;

use super::{Key, LEVELS, PhotoModel, PhotoStore, Picture, Rect, SIDE, children, parent, sql};
use crate::height::{Segment, SourceIndex, Watch, cells_near, rect_segment, segments, threads};
use crate::{TILE, room};

/// Decoded pictures held at once at most, bytes (3 GB: eight pictures of
/// 10 000 × 10 000 pixels). One is always read, however large.
pub const DECODED_BYTES: u64 = 3 << 30;

/// Tiles of a coarser level made at once.
const BATCH: usize = 512;

/// A georeferenced picture on the disk.
#[derive(Debug, Clone, PartialEq)]
pub struct PhotoFile {
    /// The file.
    pub path: PathBuf,
    /// Its place and pixel.
    pub georef: crate::Georef,
    /// Pixels across.
    pub width: u32,
    /// Pixels down.
    pub height: u32,
    /// Its system's EPSG code, when it names one.
    pub epsg: Option<u16>,
    /// Its size, bytes.
    pub bytes: u64,
    /// When it was last changed, s since 1970.
    pub modified: i64,
    /// The value that stands for "no picture", when it names one.
    pub nodata: Option<u8>,
}

impl PhotoFile {
    /// Reads `path`'s header.
    pub fn scan(path: &Path) -> Result<Self, String> {
        let at = |e: &dyn std::fmt::Display| format!("{}: {e}", path.display());
        let meta = std::fs::metadata(path).map_err(|e| at(&e))?;
        let (georef, epsg) = crate::georef_of(path)?;
        let (mut nodata, mut size) = (None, None);
        if is_tiff(path) {
            let file = std::fs::File::open(path).map_err(|e| at(&e))?;
            let mut d =
                tiff::decoder::Decoder::new(std::io::BufReader::new(file)).map_err(|e| at(&e))?;
            size = Some(d.dimensions().map_err(|e| at(&e))?);
            nodata = d
                .get_tag_ascii_string(tiff::tags::Tag::GdalNodata)
                .ok()
                .and_then(|s| s.trim().trim_end_matches('\0').parse::<f64>().ok())
                .filter(|v| (0.0..=255.0).contains(v) && v.fract() == 0.0)
                .map(|v| v as u8);
        }
        let (width, height) = match size {
            Some(s) => s,
            None => image::image_dimensions(path).map_err(|e| at(&e))?,
        };
        let most = crate::MAX_IMAGE_SIDE;
        if width == 0 || height == 0 || width > most || height > most {
            return Err(at(&format!(
                "{width} × {height} pixels: 1 to {most} a side are read"
            )));
        }
        let modified = meta
            .modified()
            .ok()
            .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
            .map_or(0, |d| d.as_secs() as i64);
        Ok(Self {
            path: path.to_path_buf(),
            georef,
            width,
            height,
            epsg,
            bytes: meta.len(),
            modified,
            nodata,
        })
    }

    /// Its name without its folder: what tells it when the disk is found
    /// under another path the next time.
    fn name(&self) -> String {
        self.path
            .file_name()
            .map_or_else(String::new, |n| n.to_string_lossy().into_owned())
    }

    /// Decodes it, with where it has no picture (transparent, or the value
    /// it names).
    pub fn read(&self) -> Result<Picture, String> {
        let img = crate::decode_any(&self.path)?;
        let (w, h) = (img.width() as usize, img.height() as usize);
        if (w, h) != (self.width as usize, self.height as usize) {
            return Err(format!(
                "{}: changed while it was read",
                self.path.display()
            ));
        }
        let mut gaps = None;
        let rgb = if img.color().has_alpha() {
            let rgba = img.into_rgba8().into_raw();
            let see: Vec<u8> = rgba
                .as_chunks::<4>()
                .0
                .iter()
                .map(|p| u8::from(p[3] == 0))
                .collect();
            gaps = see.contains(&1).then_some(see);
            let px = rgba.as_chunks::<4>().0.iter();
            px.flat_map(|p| [p[0], p[1], p[2]]).collect()
        } else {
            img.into_rgb8().into_raw()
        };
        if let Some(v) = self.nodata {
            let px = rgb.as_chunks::<3>().0.iter();
            let mut g: Vec<u8> = px.map(|p| u8::from(*p == [v; 3])).collect();
            if let Some(old) = &gaps {
                g.iter_mut().zip(old).for_each(|(g, o)| *g |= o);
            }
            gaps = g.contains(&1).then_some(g);
        }
        Ok(Picture { w, h, rgb, gaps })
    }
}

fn is_tiff(p: &Path) -> bool {
    p.extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("tif") || e.eq_ignore_ascii_case("tiff"))
}

/// The pictures among `paths`: files as given, folders' files (one level
/// down too), sorted by name.
pub fn photo_files(paths: &[PathBuf]) -> Vec<PathBuf> {
    crate::height::files_of(paths, &|p| {
        is_tiff(p)
            || p.extension().is_some_and(|e| {
                ["jpg", "jpeg", "png"]
                    .iter()
                    .any(|x| e.eq_ignore_ascii_case(x))
            })
    })
}

/// What an import keeps.
#[derive(Debug, Clone, PartialEq)]
pub struct Wanted {
    /// The lines in plan (none: no corridor, only the coarse photo).
    pub lines: Vec<Vec<[f64; 2]>>,
    /// Full detail within this distance of the lines, m (infinite:
    /// everywhere).
    pub reach: f64,
    /// Everywhere else a pixel of about this size, m.
    pub far_px: f64,
    /// JPEG quality of the tiles (1–100).
    pub quality: u8,
}

/// Pictures read by their headers, ready to be planned.
#[derive(Debug)]
pub struct PhotoFiles {
    /// The pictures, in name order: where two overlap, the later one is
    /// seen.
    pub files: Vec<PhotoFile>,
    /// Pictures left out: another one, later in name order, shows the same
    /// place with the same pixels (an older year).
    pub older: usize,
    rects: Vec<Rect>,
}

impl PhotoFiles {
    /// Reads the headers of `paths` ([`photo_files`]) for a background in
    /// `crs`. A picture that names another system is refused.
    pub fn scan(paths: &[PathBuf], crs: &str) -> Result<Self, String> {
        if paths.is_empty() {
            return Err("no pictures (.tif, .tiff, .jpg, .png) among those given".into());
        }
        let per = paths.len().div_ceil(threads());
        let read = |part: &[PathBuf]| part.iter().map(|p| PhotoFile::scan(p)).collect::<Vec<_>>();
        let all: Vec<_> = std::thread::scope(|s| {
            let parts: Vec<_> = paths
                .chunks(per)
                .map(|part| s.spawn(move || read(part)))
                .collect();
            parts.into_iter().flat_map(joined).collect()
        });
        let all = all.into_iter().collect::<Result<Vec<_>, _>>()?;
        let code = crs
            .strip_prefix("EPSG:")
            .and_then(|c| c.trim().parse::<u16>().ok());
        if let Some(want) = code
            && let Some((f, c)) = all
                .iter()
                .find_map(|f| f.epsg.filter(|c| *c != want).map(|c| (f, c)))
        {
            return Err(format!(
                "{}: in EPSG:{c}, the lines in EPSG:{want}: convert the pictures first",
                f.path.display()
            ));
        }
        // The place to a millimetre and the size: the last by name stays.
        let mm = |v: f64| (v * 1e3).round() as i64;
        let place = |f: &PhotoFile| {
            let (lo, hi) = f.georef.bounds(f.width, f.height);
            let at = [mm(lo[0]), mm(lo[1]), mm(hi[0]), mm(hi[1])];
            (at, f.width, f.height)
        };
        let last: HashMap<_, usize> = all.iter().enumerate().map(|(i, f)| (place(f), i)).collect();
        let n = all.len();
        let files: Vec<PhotoFile> = all
            .into_iter()
            .enumerate()
            .filter_map(|(i, f)| (last[&place(&f)] == i).then_some(f))
            .collect();
        Ok(Self {
            older: n - files.len(),
            rects: files
                .iter()
                .map(|f| f.georef.bounds(f.width, f.height))
                .collect(),
            files,
        })
    }

    /// The grid these pictures are cut on: the one kept, else one from the
    /// finest of them, its corner north-west of them all.
    fn grid(&self, crs: &str, kept: Option<&PhotoModel>) -> Result<PhotoModel, String> {
        if let Some(m) = kept {
            if m.crs != crs {
                return Err(format!(
                    "the photos kept are in {}, the lines in {crs}: make a new background file",
                    if m.crs.is_empty() {
                        "no system"
                    } else {
                        &m.crs
                    }
                ));
            }
            return Ok(m.clone());
        }
        let first = self
            .files
            .iter()
            .min_by(|a, b| a.georef.px.total_cmp(&b.georef.px))
            .ok_or("no pictures")?;
        let px = first.georef.px;
        let west = self.rects.iter().map(|r| r.0[0]);
        let north = self.rects.iter().map(|r| r.1[1]);
        let west = west.fold(f64::INFINITY, f64::min);
        let north = north.fold(f64::NEG_INFINITY, f64::max);
        let back = |v: f64| (v / px - 1e-3).ceil().max(0.0) * px;
        Ok(PhotoModel {
            crs: crs.to_owned(),
            x0: first.georef.x0 - back(first.georef.x0 - west),
            y0: first.georef.y0 + back(north - first.georef.y0),
            px,
            finest: 0,
            coarsest: 0,
            reach: 0.0,
            far_level: 0,
        })
    }

    /// Plans an import into `store` for lines in `crs`.
    pub fn plan(
        &self,
        store: Option<&PhotoStore>,
        crs: &str,
        want: &Wanted,
    ) -> Result<PhotoPlan<'_>, String> {
        if !(want.reach >= 0.0 && want.far_px > 0.0 && want.far_px.is_finite()) {
            return Err("the corridor and the pixel beyond it: metres, not less than 0".into());
        }
        if !(1..=100).contains(&want.quality) {
            return Err("the picture quality: 1 to 100".into());
        }
        let kept = store.map(PhotoStore::model).transpose()?.flatten();
        let mut model = self.grid(crs, kept.as_ref())?;
        let class: Vec<i8> = self
            .files
            .iter()
            .map(|f| model.level_near(f.georef.px))
            .collect();
        let segs = segments(&want.lines);
        let reach = if segs.is_empty() { 0.0 } else { want.reach };
        model.far_level = model.level_near(want.far_px);
        model.reach = if reach.is_finite() { reach } else { 1e300 };
        let mut cut = Cut {
            set: self,
            index: SourceIndex::new(&self.rects),
            near: Pieces::new(segs, reach),
            class,
            model,
            reach,
        };
        let done = store
            .map(|s| s.done_files())
            .transpose()?
            .unwrap_or_default();
        // Every picture's tiles, side by side; then those that are missing.
        let n = self.files.len();
        let which: Vec<(u64, u64)> = side_by_side(n, |i| cut.fingerprint(i));
        let is_done: Vec<bool> = self
            .files
            .iter()
            .zip(&which)
            .map(|(f, w)| {
                let k = (f.name(), f.bytes as i64, f.modified);
                w.0 == 0 || done.get(&k) == Some(w)
            })
            .collect();
        let parts: Vec<Part> = side_by_side(n, |i| cut.part(i, &is_done));
        let mut read: Vec<usize> = Vec::new();
        let mut counts: BTreeMap<(i8, i8), u64> = BTreeMap::new();
        let mut above: BTreeSet<Key> = BTreeSet::new();
        for (i, p) in parts.iter().enumerate() {
            if p.any {
                read.push(i);
            }
            for (k, c) in &p.counts {
                *counts.entry(*k).or_default() += c;
            }
            above.extend(&p.parents);
        }
        // The levels: from the finest tile made to the one where at most
        // four hold everything.
        let all = self.rects.iter().fold(None, |a: Option<Rect>, r| {
            Some(a.map_or(*r, |a| {
                (
                    [a.0[0].min(r.0[0]), a.0[1].min(r.0[1])],
                    [a.1[0].max(r.1[0]), a.1[1].max(r.1[1])],
                )
            }))
        });
        let (mut lo, mut hi) = all.ok_or("no pictures")?;
        if let Some(old) = &kept
            && let Some(s) = store
            && let Some(r) = s.extent(old)?
        {
            lo = [lo[0].min(r.0[0]), lo[1].min(r.0[1])];
            hi = [hi[0].max(r.1[0]), hi[1].max(r.1[1])];
        }
        let m = &mut cut.model;
        let finest = counts.keys().map(|k| k.1).min().unwrap_or(m.far_level);
        let extent = (hi[0] - lo[0]).max(hi[1] - lo[1]);
        let coarsest_made = counts.keys().map(|k| k.1).max().unwrap_or(m.far_level);
        let mut top = coarsest_made;
        while f64::from(TILE) * m.px_of(top) < extent && top < *LEVELS.end() {
            top += 1;
        }
        (m.finest, m.coarsest) = match &kept {
            Some(k) => (k.finest.min(finest), k.coarsest.max(top)),
            None => (finest, top),
        };
        // The coarser tiles made of finer ones, each counted once.
        let mut coarser: BTreeMap<i8, u64> = BTreeMap::new();
        while let Some(k) = above.pop_first() {
            if k.0 > m.coarsest {
                continue;
            }
            if !m.of_finer(k.0) {
                continue;
            }
            *coarser.entry(k.0).or_default() += 1;
            above.insert(parent(k));
        }
        read.sort_by_key(|&i| {
            // Along a curve that keeps neighbours together (Morton).
            let r = self.rects[i];
            let step = (r.1[0] - r.0[0]).max(1e-9);
            let cell = |v: f64| ((v / step).max(0.0) as u64).min(0xffff_ffff);
            (
                cut.class[i],
                morton(cell(r.0[0] - lo[0]), cell(hi[1] - r.1[1])),
            )
        });
        Ok(PhotoPlan {
            waiting: store.map(PhotoStore::todo).transpose()?.unwrap_or(0),
            kept: is_done.iter().filter(|d| **d).count(),
            cut,
            which,
            is_done,
            read,
            counts,
            coarser,
            quality: want.quality,
        })
    }
}

/// The bits of `x` and `y` by turns.
fn morton(x: u64, y: u64) -> u64 {
    (0..32).fold(0, |m, b| {
        m | ((x >> b) & 1) << (2 * b) | ((y >> b) & 1) << (2 * b + 1)
    })
}

fn joined<T>(t: std::thread::ScopedJoinHandle<'_, T>) -> T {
    t.join().unwrap_or_else(|e| std::panic::resume_unwind(e))
}

/// `f` of 0 to before `n` on all threads, in order.
fn side_by_side<T: Send>(n: usize, f: impl Fn(usize) -> T + Sync) -> Vec<T> {
    let next = AtomicUsize::new(0);
    let mut out: Vec<(usize, T)> = std::thread::scope(|s| {
        let run = || {
            let mut mine = Vec::new();
            loop {
                let i = next.fetch_add(1, Ordering::Relaxed);
                if i >= n {
                    return mine;
                }
                mine.push((i, f(i)));
            }
        };
        let all: Vec<_> = (0..threads().min(n)).map(|_| s.spawn(run)).collect();
        all.into_iter().flat_map(joined).collect()
    });
    out.sort_by_key(|(i, _)| *i);
    out.into_iter().map(|(_, t)| t).collect()
}

/// The lines' pieces by place.
struct Pieces {
    all: Vec<Segment>,
    cell: f64,
    cells: HashMap<[i64; 2], Vec<u32>>,
}

impl Pieces {
    fn new(all: Vec<Segment>, reach: f64) -> Self {
        let cell = if reach.is_finite() {
            reach.max(1000.0)
        } else {
            1e9
        };
        let mut cells: HashMap<[i64; 2], Vec<u32>> = HashMap::new();
        for (i, s) in all.iter().enumerate() {
            let c = |k: usize, far: bool| {
                let (a, b) = (s.0[k], s.1[k]);
                ((if far { a.max(b) } else { a.min(b) }) / cell).floor() as i64
            };
            for x in c(0, false)..=c(0, true) {
                for y in c(1, false)..=c(1, true) {
                    cells.entry([x, y]).or_default().push(i as u32);
                }
            }
        }
        Self { all, cell, cells }
    }

    /// Those within `reach` of `r`.
    fn near(&self, r: Rect, reach: f64) -> Vec<Segment> {
        let c = |v: f64| (v / self.cell).floor() as i64;
        let mut hits: BTreeSet<u32> = BTreeSet::new();
        for x in c(r.0[0] - reach)..=c(r.1[0] + reach) {
            for y in c(r.0[1] - reach)..=c(r.1[1] + reach) {
                hits.extend(self.cells.get(&[x, y]).into_iter().flatten());
            }
        }
        hits.into_iter()
            .map(|i| self.all[i as usize])
            .filter(|s| rect_segment(r.0, r.1, s.0, s.1) <= reach)
            .collect()
    }
}

/// Whether `r` is covered by `by` (a millionth of it left aside at its
/// edges).
fn covered(r: Rect, by: &[Rect]) -> bool {
    let e = 1e-6 * (r.1[0] - r.0[0]);
    let mut left = vec![([r.0[0] + e, r.0[1] + e], [r.1[0] - e, r.1[1] - e])];
    for b in by {
        let mut next = Vec::new();
        for (lo, hi) in left {
            if b.0[0] >= hi[0] || b.1[0] <= lo[0] || b.0[1] >= hi[1] || b.1[1] <= lo[1] {
                next.push((lo, hi));
                continue;
            }
            // What stands out west, east, then south and north between.
            let (w, x) = (b.0[0].max(lo[0]), b.1[0].min(hi[0]));
            if lo[0] < w {
                next.push((lo, [w, hi[1]]));
            }
            if x < hi[0] {
                next.push(([x, lo[1]], hi));
            }
            if lo[1] < b.0[1] {
                next.push(([w, lo[1]], [x, b.0[1]]));
            }
            if b.1[1] < hi[1] {
                next.push(([w, b.1[1]], [x, hi[1]]));
            }
        }
        if next.is_empty() {
            return true;
        }
        left = next;
    }
    false
}

/// How the pictures are cut: which tiles each gives.
struct Cut<'a> {
    set: &'a PhotoFiles,
    index: SourceIndex<'a>,
    near: Pieces,
    /// The level nearest each picture's own pixels.
    class: Vec<i8>,
    model: PhotoModel,
    reach: f64,
}

/// What of a picture is to be made.
#[derive(Default)]
struct Part {
    /// It is read.
    any: bool,
    /// Tiles by (the picture's level, the tile's), each counted at the
    /// first picture it is made of.
    counts: BTreeMap<(i8, i8), u64>,
    parents: BTreeSet<Key>,
}

impl Cut<'_> {
    /// The pictures tile `key` is made of, in name order; none: it is not
    /// made of a picture but of finer tiles, or not at all.
    fn makers(&self, key: Key) -> Vec<usize> {
        let f = self.model.far_level;
        let r = self.model.tile_bounds(key);
        let e = 1e-6 * (r.1[0] - r.0[0]);
        let mut on = self
            .index
            .hits([r.0[0] + e, r.0[1] + e], [r.1[0] - e, r.1[1] - e]);
        let rects = |on: &[usize]| on.iter().map(|&i| self.set.rects[i]).collect::<Vec<_>>();
        if key.0 < f {
            on.retain(|&i| self.class[i] == key.0);
            return on;
        }
        if key.0 > f {
            // Coarser pictures, where no finer one gives the far level.
            let finer: Vec<usize> = on.iter().copied().filter(|&i| self.class[i] <= f).collect();
            if covered(r, &rects(&finer)) {
                return Vec::new();
            }
            on.retain(|&i| self.class[i] == key.0);
            return on;
        }
        on.retain(|&i| self.class[i] <= f && (self.reach.is_finite() || self.class[i] == f));
        let classes: BTreeSet<i8> = on.iter().map(|&i| self.class[i]).collect();
        for c in classes.iter().rev() {
            let of: Vec<usize> = on
                .iter()
                .copied()
                .filter(|&i| self.class[i] == *c)
                .collect();
            // At the pictures' outer edge none covers it whole: enough is
            // to show all that the others show of it.
            let by = rects(&of);
            let shows = |b: Rect| {
                let part = (
                    [b.0[0].max(r.0[0]), b.0[1].max(r.0[1])],
                    [b.1[0].min(r.1[0]), b.1[1].min(r.1[1])],
                );
                covered(part, &by)
            };
            if on
                .iter()
                .all(|&i| self.class[i] == *c || shows(self.set.rects[i]))
            {
                return of;
            }
        }
        on
    }

    /// The tiles picture `i` gives, each with the pictures it is made of.
    fn tiles(&self, i: usize) -> Vec<(Key, Vec<usize>)> {
        let (r, s, f) = (self.set.rects[i], self.class[i], self.model.far_level);
        let mut keys: Vec<Key> = Vec::new();
        let mut take = |level: i8, cells: Vec<[i64; 2]>| {
            keys.extend(cells.iter().filter_map(|c| {
                Some((level, i32::try_from(c[0]).ok()?, i32::try_from(c[1]).ok()?))
            }));
        };
        let whole = |level: i8| {
            let (from, to) = self.model.tiles_on(level, r);
            (from[1]..to[1])
                .flat_map(|y| (from[0]..to[0]).map(move |x| [x, y]))
                .collect::<Vec<_>>()
        };
        if s < f {
            if self.reach.is_infinite() {
                take(s, whole(s));
            } else {
                // Chosen in whole squares of the last level before the far
                // one: no tile between is made of a part of its finer ones,
                // which would show the corridor's edge inside it.
                let last = f - 1;
                let mut squares = Vec::new();
                // (A tile sticks out of its picture.)
                let edge = 2.0 * f64::from(TILE) * self.model.px_of(last);
                let near = self.near.near(r, self.reach + edge);
                let bounds = |c: [i64; 2]| self.model.tile_bounds((last, c[0] as i32, c[1] as i32));
                let block = self.model.tiles_on(last, r);
                cells_near(&bounds, block, &near, self.reach, &mut squares);
                let squares: HashSet<[i64; 2]> = squares.into_iter().collect();
                let up = (last - s) as u32;
                let mut cells = whole(s);
                cells.retain(|c| squares.contains(&[c[0] >> up, c[1] >> up]));
                take(s, cells);
            }
        }
        if s >= f || self.reach.is_finite() {
            take(s.max(f), whole(s.max(f)));
        }
        keys.into_iter()
            .map(|k| (k, self.makers(k)))
            .filter(|(_, m)| m.contains(&i))
            .collect()
    }

    /// How many tiles picture `i` gives, and a fingerprint of which.
    fn fingerprint(&self, i: usize) -> (u64, u64) {
        let tiles = self.tiles(i);
        let sum = tiles.iter().fold(0u64, |sum, ((l, x, y), _)| {
            // Any order gives the same (splitmix64 of the key's bits).
            let mut z = (*l as u64) << 56 ^ u64::from(*x as u32) << 28 ^ u64::from(*y as u32);
            z = z.wrapping_add(0x9e37_79b9_7f4a_7c15);
            z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
            z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
            sum.wrapping_add(z ^ (z >> 31))
        });
        (tiles.len() as u64, sum)
    }

    /// The tiles of picture `i` still to be made: those of which a picture
    /// is not done.
    fn missing(&self, i: usize, done: &[bool]) -> Vec<(Key, Vec<usize>)> {
        let r = self.set.rects[i];
        // The pictures beside it, a far tile's width around.
        let e = f64::from(TILE) * self.model.px_of(self.class[i].max(self.model.far_level));
        let beside = self
            .index
            .hits([r.0[0] - e, r.0[1] - e], [r.1[0] + e, r.1[1] + e]);
        if beside.iter().all(|&j| done[j]) {
            return Vec::new();
        }
        let mut tiles = self.tiles(i);
        tiles.retain(|(_, makers)| makers.iter().any(|&j| !done[j]));
        tiles
    }

    fn part(&self, i: usize, done: &[bool]) -> Part {
        let mut p = Part::default();
        for (k, makers) in self.missing(i, done) {
            p.any = true;
            if makers[0] == i {
                *p.counts.entry((self.class[i], k.0)).or_default() += 1;
                p.parents.insert(parent(k));
            }
        }
        p
    }

    /// Tile `key` of picture `i`, decoded as `pic`, reduced by `2^halves`.
    fn piece(&self, i: usize, pic: &Picture, halves: u32, key: Key) -> Picture {
        let g = &self.set.files[i].georef;
        let (lo, hi) = self.set.rects[i];
        let d = f64::from(1u32 << halves);
        let (px, py) = (g.px * d, g.py * d);
        let step = self.model.px_of(key.0);
        let (at, top) = self.model.tile_bounds(key);
        let x = |c: usize| at[0] + (c as f64 + 0.5) * step;
        let y = |r: usize| top[1] - (r as f64 + 0.5) * step;
        let cols: Vec<usize> = (0..SIDE)
            .filter(|&c| x(c) >= lo[0] && x(c) < hi[0])
            .collect();
        let rows: Vec<usize> = (0..SIDE)
            .filter(|&r| y(r) > lo[1] && y(r) <= hi[1])
            .collect();
        let mut out = Picture::empty(SIDE, SIDE);
        let mut set = |r: usize, c: usize, v: [u8; 3]| {
            let k = r * SIDE + c;
            out.rgb[3 * k..3 * k + 3].copy_from_slice(&v);
            if let Some(g) = &mut out.gaps {
                g[k] = 0;
            }
        };
        let get = |r: usize, c: usize| {
            let k = r * pic.w + c;
            (!pic.gap(k)).then(|| [pic.rgb[3 * k], pic.rgb[3 * k + 1], pic.rgb[3 * k + 2]])
        };
        let same = (step / px - 1.0).abs() < 1e-4 && (step / py - 1.0).abs() < 1e-4;
        for &r in &rows {
            let v = (hi[1] - y(r)) / py;
            for &c in &cols {
                let u = (x(c) - lo[0]) / px;
                let nearest = || {
                    let row = (v as usize).min(pic.h - 1);
                    get(row, (u as usize).min(pic.w - 1))
                };
                let value = if same {
                    nearest()
                } else {
                    // Between the four pixels around it.
                    let (a, b) = ((u - 0.5).max(0.0), (v - 0.5).max(0.0));
                    let (c0, r0) = ((a as usize).min(pic.w - 1), (b as usize).min(pic.h - 1));
                    let (c1, r1) = ((c0 + 1).min(pic.w - 1), (r0 + 1).min(pic.h - 1));
                    let (s, t) = ((a - c0 as f64).min(1.0), (b - r0 as f64).min(1.0));
                    match (get(r0, c0), get(r0, c1), get(r1, c0), get(r1, c1)) {
                        (Some(p), Some(q), Some(m), Some(n)) => Some(std::array::from_fn(|k| {
                            let v = |p: [u8; 3]| f64::from(p[k]);
                            let north = v(p) * (1.0 - s) + v(q) * s;
                            let south = v(m) * (1.0 - s) + v(n) * s;
                            (north * (1.0 - t) + south * t).round() as u8
                        })),
                        _ => nearest(),
                    }
                };
                if let Some(v) = value {
                    set(r, c, v);
                }
            }
        }
        out
    }

    /// How often picture `i` is halved for tiles of `level`: until one more
    /// time would make its pixels larger than about theirs.
    fn halves(&self, i: usize, level: i8) -> u32 {
        u32::from(level.saturating_sub(self.class[i]).max(0) as u8)
    }
}

/// An import planned.
pub struct PhotoPlan<'a> {
    cut: Cut<'a>,
    /// Each picture's tiles: how many, and their fingerprint.
    which: Vec<(u64, u64)>,
    is_done: Vec<bool>,
    /// The pictures read, in this order.
    read: Vec<usize>,
    /// Tiles made of pictures, by (the picture's level, the tile's).
    counts: BTreeMap<(i8, i8), u64>,
    /// Tiles made of finer ones, by level.
    coarser: BTreeMap<i8, u64>,
    /// Tiles an import before left to be made of finer ones.
    waiting: u64,
    /// Pictures with nothing left to make.
    pub kept: usize,
    quality: u8,
}

impl std::fmt::Debug for PhotoPlan<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PhotoPlan")
            .field("model", &self.cut.model)
            .field("read", &self.read.len())
            .field("tiles", &self.counts)
            .field("coarser", &self.coarser)
            .finish_non_exhaustive()
    }
}

impl PhotoPlan<'_> {
    /// The grid as it will be.
    pub fn model(&self) -> &PhotoModel {
        &self.cut.model
    }

    /// Pictures read.
    pub fn files(&self) -> usize {
        self.read.len()
    }

    /// Their bytes on the disk.
    pub fn file_bytes(&self) -> u64 {
        self.read.iter().map(|&i| self.cut.set.files[i].bytes).sum()
    }

    /// Tiles made of pictures: in full detail near the lines, and coarser.
    pub fn tiles(&self) -> (u64, u64) {
        let f = self.cut.model.far_level;
        let of = |near: bool| {
            let k = self.counts.iter().filter(|(k, _)| (k.1 < f) == near);
            k.map(|(_, n)| n).sum()
        };
        (of(true), of(false))
    }

    /// Tiles made of finer ones.
    pub fn coarser(&self) -> u64 {
        self.coarser.values().sum::<u64>() + self.waiting
    }

    /// Whether everything wanted is kept already.
    pub fn nothing_to_do(&self) -> bool {
        self.read.is_empty() && self.waiting == 0
    }

    /// What it adds and how long it takes, from a few of these pictures
    /// decoded and encoded now (some seconds).
    pub fn estimate(&self) -> Result<Estimate, String> {
        let mut e = Estimate::default();
        let mut cpu = 0.0f64;
        // Bytes read off the pictures' disk, and the time: one after the
        // other, however many threads there are.
        let mut fetched = (0.0f64, 0.0f64);
        // One tile made of finer ones, s, and its bytes by picture level.
        let mut merge = Vec::new();
        for class in self
            .read
            .iter()
            .map(|&i| self.cut.class[i])
            .collect::<BTreeSet<_>>()
        {
            let of: Vec<usize> = self
                .read
                .iter()
                .copied()
                .filter(|&i| self.cut.class[i] == class)
                .collect();
            let pixels = |i: usize| {
                let f = &self.cut.set.files[i];
                f64::from(f.width) * f64::from(f.height)
            };
            // Three pictures along the way, not the first and last: those lie
            // at the edge more often.
            let picks: BTreeSet<usize> = (1..=3).map(|k| of[(of.len() - 1) * k / 4]).collect();
            let (mut seen, mut decoding) = (0.0, 0.0);
            // By the tile's level: tiles, bytes, s.
            let mut made: BTreeMap<i8, (f64, f64, f64)> = BTreeMap::new();
            for i in picks {
                let file = &self.cut.set.files[i];
                let started = Instant::now();
                let bytes = std::fs::File::open(&file.path)
                    .and_then(|mut f| std::io::copy(&mut f, &mut std::io::sink()))
                    .map_err(|e| format!("{}: {e}", file.name()))?;
                fetched.0 += bytes as f64;
                fetched.1 += started.elapsed().as_secs_f64();
                let started = Instant::now();
                let mut pic = file.read()?;
                decoding += started.elapsed().as_secs_f64();
                seen += pixels(i);
                e.sampled += 1;
                let tiles = self.cut.missing(i, &self.is_done);
                let levels: BTreeSet<i8> = tiles.iter().map(|t| t.0.0).collect();
                let mut halved = 0;
                for level in levels {
                    let started = Instant::now();
                    while halved < self.cut.halves(i, level) {
                        pic = pic.half();
                        halved += 1;
                    }
                    let halving = started.elapsed().as_secs_f64();
                    decoding += halving;
                    let here: Vec<Key> =
                        tiles.iter().map(|t| t.0).filter(|k| k.0 == level).collect();
                    for k in here.iter().step_by(here.len().div_ceil(24)) {
                        let started = Instant::now();
                        let tile = self.cut.piece(i, &pic, halved, *k);
                        let data = super::encode(&tile, self.quality)?;
                        let took = started.elapsed().as_secs_f64();
                        let m = made.entry(level).or_default();
                        // (A tile partly on the picture is not one of its
                        // size.)
                        let whole = tile.gaps.as_ref().is_none_or(|g| !g.contains(&1));
                        if let Some(d) = data.filter(|_| whole) {
                            *m = (m.0 + 1.0, m.1 + d.len() as f64, m.2 + took);
                            let started = Instant::now();
                            let half = super::decode(&d)?.half();
                            let quarter = started.elapsed().as_secs_f64();
                            let mut four = Picture::empty(SIDE, SIDE);
                            for (_, q) in children(*k) {
                                four.lay(&half, q[0] * SIDE / 2, q[1] * SIDE / 2);
                            }
                            let started = Instant::now();
                            let d = super::encode(&four, self.quality)?;
                            let last = started.elapsed().as_secs_f64();
                            merge.push((4.0 * quarter + last, d.map_or(0, |d| d.len()) as f64));
                        }
                    }
                }
            }
            cpu += decoding / f64::max(seen, 1.0) * of.iter().map(|&i| pixels(i)).sum::<f64>();
            for ((c, level), n) in &self.counts {
                if *c == class {
                    let m = made.get(level).copied().unwrap_or_default();
                    let (bytes, took) = if m.0 > 0.0 {
                        (m.1 / m.0, m.2 / m.0)
                    } else {
                        (GUESS.0, GUESS.1)
                    };
                    e.bytes += (*n as f64 * bytes) as u64;
                    cpu += *n as f64 * took;
                }
            }
        }
        let n = merge.len().max(1) as f64;
        let mean = |f: fn(&(f64, f64)) -> f64| merge.iter().map(f).sum::<f64>() / n;
        let (took, bytes) = if merge.is_empty() {
            (3.0 * GUESS.1, GUESS.0)
        } else {
            (mean(|m| m.0), mean(|m| m.1))
        };
        e.bytes += (self.coarser() as f64 * bytes) as u64;
        // What the file's pages leave empty beside a tile.
        e.bytes += (self.counts.values().sum::<u64>() + self.coarser()) * LOST;
        cpu += self.coarser() as f64 * took;
        // The threads share the memory and the disk: they do less than so
        // many times one's work.
        let side = self.readers() as f64 * SHARED;
        let reading = self.file_bytes() as f64 * fetched.1 / fetched.0.max(1.0);
        let secs = (cpu / side.max(1.0))
            .max(e.bytes as f64 / WRITTEN)
            .max(reading);
        e.time = Duration::from_secs_f64(secs);
        Ok(e)
    }

    /// Pictures decoded at once.
    fn readers(&self) -> usize {
        let largest = self
            .read
            .iter()
            .map(|&i| &self.cut.set.files[i])
            .map(|f| u64::from(f.width) * u64::from(f.height) * 3)
            .max()
            .unwrap_or(1);
        usize::try_from(DECODED_BYTES / largest.max(1))
            .unwrap_or(1)
            .clamp(1, threads())
    }
}

/// A tile's bytes and seconds where none could be measured.
const GUESS: (f64, f64) = (45_000.0, 0.002);

/// Bytes of the file's pages left empty for each tile (measured: the test
/// `photo_rates`).
const LOST: u64 = 1_000;

/// The share of one thread's rate each of several keeps.
const SHARED: f64 = 0.8;

/// Bytes written a second at most.
const WRITTEN: f64 = 400e6;

/// What an import will add and take.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Estimate {
    /// Bytes the file grows by.
    pub bytes: u64,
    /// The time on this computer.
    pub time: Duration,
    /// Pictures it was measured on.
    pub sampled: usize,
}

/// What an import did.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Imported {
    /// Pictures read.
    pub files: usize,
    /// Tiles written, by level (one made anew counts again).
    pub tiles: BTreeMap<i8, u64>,
    /// Their bytes.
    pub bytes: u64,
    /// Pictures that could not be read, and why: their place stays empty
    /// or coarse, and the next import tries them again.
    pub failed: Vec<(String, String)>,
    /// Why it stopped before the end; what was made is kept.
    pub stopped: Option<String>,
    /// Tiles held in memory at once at most, waiting for a picture beside.
    pub waited: usize,
    /// The time it took.
    pub took: Duration,
}

/// What a stopped import says.
pub const STOPPED: &str = "stopped: the tiles made are kept, the next import goes on from there";

/// What a reader hands over: a picture's tiles, encoded.
struct Read {
    file: usize,
    /// Tiles it gives, whoever finishes them.
    gives: i64,
    done: Vec<(Key, Option<Vec<u8>>, Vec<usize>)>,
    failed: Option<String>,
}

/// A tile on several pictures: what came, and how many are missing.
struct Open {
    left: usize,
    parts: Vec<(usize, Picture)>,
}

impl PhotoStore {
    /// The pictures done: name, bytes, changed → their tiles.
    #[allow(clippy::type_complexity)]
    fn done_files(&self) -> Result<HashMap<(String, i64, i64), (u64, u64)>, String> {
        let mut st = self
            .conn
            .prepare("SELECT name, bytes, modified, tiles, which FROM photo_file")
            .map_err(sql)?;
        let rows = st
            .query_map([], |r| {
                Ok((
                    (r.get(0)?, r.get(1)?, r.get(2)?),
                    (r.get::<_, i64>(3)? as u64, r.get::<_, i64>(4)? as u64),
                ))
            })
            .map_err(sql)?;
        rows.collect::<Result<_, _>>().map_err(sql)
    }

    /// Where the tiles of the coarsest level lie.
    fn extent(&self, m: &PhotoModel) -> Result<Option<Rect>, String> {
        let row: [Option<i32>; 4] = self
            .conn
            .query_row(
                "SELECT min(tx), min(ty), max(tx), max(ty) FROM photo_tile WHERE level = ?1",
                params![m.far_level],
                |r| Ok([r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?]),
            )
            .map_err(sql)?;
        let [Some(x0), Some(y0), Some(x1), Some(y1)] = row else {
            return Ok(None);
        };
        let (a, b) = (
            m.tile_bounds((m.far_level, x0, y1)),
            m.tile_bounds((m.far_level, x1, y0)),
        );
        Ok(Some((a.0, b.1)))
    }

    /// Runs `plan`. One transaction a picture: a stop, a full disk or a
    /// crash leaves whole tiles and a list of what is done, and the next
    /// plan goes on from there.
    pub fn import(&mut self, plan: &PhotoPlan<'_>, watch: &Watch<'_>) -> Result<Imported, String> {
        let started = Instant::now();
        let mut out = Imported::default();
        self.begin(&plan.cut.model)?;
        (watch.stage)("reading the pictures", "bytes", plan.file_bytes());
        self.pictures(plan, watch, &mut out)?;
        if out.stopped.is_none() {
            self.coarser(plan, watch, &mut out)?;
        }
        self.conn
            .execute_batch("PRAGMA wal_checkpoint(TRUNCATE);")
            .map_err(sql)?;
        out.took = started.elapsed();
        Ok(out)
    }

    /// Writes the grid; where the coarsest level went up, its tiles wait to
    /// be made.
    fn begin(&mut self, m: &PhotoModel) -> Result<(), String> {
        let old = self.model()?;
        let tx = self.conn.transaction().map_err(sql)?;
        tx.execute(
            "INSERT INTO photo_model (id, crs, x0, y0, px, finest, coarsest, reach, far_level)
             VALUES (1, ?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)
             ON CONFLICT(id) DO UPDATE SET finest = excluded.finest,
                 coarsest = excluded.coarsest, reach = excluded.reach,
                 far_level = excluded.far_level",
            params![
                m.crs,
                m.x0,
                m.y0,
                m.px,
                m.finest,
                m.coarsest,
                m.reach,
                m.far_level
            ],
        )
        .map_err(sql)?;
        if let Some(old) = old.filter(|o| o.coarsest < m.coarsest) {
            let keys: Vec<Key> = {
                let mut st = tx
                    .prepare("SELECT level, tx, ty FROM photo_tile WHERE level = ?1")
                    .map_err(sql)?;
                let rows = st
                    .query_map(params![old.coarsest], |r| {
                        Ok((r.get(0)?, r.get(1)?, r.get(2)?))
                    })
                    .map_err(sql)?;
                rows.collect::<Result<_, _>>().map_err(sql)?
            };
            for k in keys {
                wait_for(&tx, parent(k))?;
            }
        }
        tx.commit().map_err(sql)
    }

    /// The tiles made of pictures.
    fn pictures(
        &mut self,
        plan: &PhotoPlan<'_>,
        watch: &Watch<'_>,
        out: &mut Imported,
    ) -> Result<(), String> {
        let cut = &plan.cut;
        let open: Mutex<HashMap<Key, Open>> = Mutex::new(HashMap::new());
        let most = AtomicUsize::new(0);
        let next = AtomicUsize::new(0);
        let readers = plan.readers();
        // Tiles of a picture still without their data, and whether the
        // picture itself came: done when both are.
        let mut owed: HashMap<usize, i64> = HashMap::new();
        let mut came: HashMap<usize, bool> = HashMap::new();
        let place = self.conn.path().map(PathBuf::from).unwrap_or_default();
        let mut looked = Instant::now();
        let mut bytes = 0u64;
        let conn = &mut self.conn;
        let outcome = std::thread::scope(|scope| -> Result<(), String> {
            let (send, recv) = std::sync::mpsc::sync_channel::<Read>(readers);
            for _ in 0..readers {
                let send = send.clone();
                let (open, most, next) = (&open, &most, &next);
                scope.spawn(move || {
                    while !(watch.stopped)() {
                        let k = next.fetch_add(1, Ordering::Relaxed);
                        let Some(&i) = plan.read.get(k) else { break };
                        let Some(read) = read_one(plan, i, open, most, watch) else {
                            break;
                        };
                        if send.send(read).is_err() {
                            break;
                        }
                    }
                });
            }
            drop(send);
            let halt = || next.store(usize::MAX / 2, Ordering::Relaxed);
            for read in recv {
                let kept = (|| -> Result<(), String> {
                    let tx = conn.transaction().map_err(sql)?;
                    for (key, data, makers) in &read.done {
                        put(&tx, *key, data.as_deref(), out)?;
                        if key.0 > cut.model.finest && cut.model.of_finer(key.0) {
                            // Finer tiles may lie on it: laid over it later.
                            wait_for(&tx, *key)?;
                        }
                        if key.0 < cut.model.coarsest {
                            wait_for(&tx, parent(*key))?;
                        }
                        for m in makers {
                            *owed.entry(*m).or_default() -= 1;
                        }
                    }
                    *owed.entry(read.file).or_default() += read.gives;
                    came.insert(read.file, read.failed.is_none());
                    let over = |i: &usize| owed.get(i) == Some(&0) && came.contains_key(i);
                    let all: Vec<usize> = came.keys().copied().filter(|i| over(i)).collect();
                    for i in all {
                        if came.remove(&i) == Some(true) {
                            let f = &cut.set.files[i];
                            let (n, which) = plan.which[i];
                            tx.execute(
                                "INSERT OR REPLACE INTO photo_file
                                 (name, bytes, modified, tiles, which)
                                 VALUES (?1, ?2, ?3, ?4, ?5)",
                                params![
                                    f.name(),
                                    f.bytes as i64,
                                    f.modified,
                                    n as i64,
                                    which as i64
                                ],
                            )
                            .map_err(sql)?;
                        }
                    }
                    tx.commit().map_err(sql)
                })();
                if let Err(e) = kept {
                    halt();
                    return Err(e);
                }
                let f = &cut.set.files[read.file];
                out.files += 1;
                if let Some(why) = read.failed {
                    out.failed.push((f.name(), why));
                }
                bytes += f.bytes;
                (watch.done)(bytes);
                if looked.elapsed() > Duration::from_secs(5) {
                    looked = Instant::now();
                    if room::free(&place).is_some_and(|b| !room::fits(b, 0)) {
                        halt();
                        out.stopped = Some(format!(
                            "stopped: the disk is nearly full ({} are left free). The tiles made \
                             are kept; the next import goes on from there",
                            room::size(room::RESERVE)
                        ));
                        // Those under way are let go.
                        return Ok(());
                    }
                }
            }
            Ok(())
        });
        outcome?;
        out.waited = most.load(Ordering::Relaxed);
        if (watch.stopped)() && out.stopped.is_none() {
            out.stopped = Some(STOPPED.into());
        }
        Ok(())
    }

    /// The tiles made of finer ones, level by level.
    fn coarser(
        &mut self,
        plan: &PhotoPlan<'_>,
        watch: &Watch<'_>,
        out: &mut Imported,
    ) -> Result<(), String> {
        let m = &plan.cut.model;
        (watch.stage)("making the coarser levels", "tiles", plan.coarser());
        let mut made = 0u64;
        for level in m.finest..=m.coarsest {
            if !m.of_finer(level) {
                self.conn
                    .execute("DELETE FROM photo_todo WHERE level = ?1", params![level])
                    .map_err(sql)?;
                continue;
            }
            loop {
                if (watch.stopped)() {
                    out.stopped = Some(STOPPED.into());
                    return Ok(());
                }
                let keys: Vec<Key> = {
                    let mut st = self
                        .conn
                        .prepare_cached(
                            "SELECT level, tx, ty FROM photo_todo WHERE level = ?1
                             ORDER BY tx, ty LIMIT ?2",
                        )
                        .map_err(sql)?;
                    let rows = st
                        .query_map(params![level, BATCH as i64], |r| {
                            Ok((r.get(0)?, r.get(1)?, r.get(2)?))
                        })
                        .map_err(sql)?;
                    rows.collect::<Result<_, _>>().map_err(sql)?
                };
                if keys.is_empty() {
                    break;
                }
                // Read here, worked on side by side, written here.
                let mut given = Vec::with_capacity(keys.len());
                for k in &keys {
                    let own = self.data(*k)?;
                    let mut finer = Vec::new();
                    for (c, q) in children(*k) {
                        if let Some(d) = self.data(c)? {
                            finer.push((d, q));
                        }
                    }
                    given.push((own, finer));
                }
                let tiles = side_by_side(keys.len(), |i| {
                    let (own, finer) = &given[i];
                    merged(own.as_deref(), finer, plan.quality)
                });
                let tx = self.conn.transaction().map_err(sql)?;
                for (k, tile) in keys.iter().zip(tiles) {
                    if let Some(data) = tile? {
                        made += 1;
                        put(&tx, *k, Some(&data), out)?;
                        if level < m.coarsest {
                            wait_for(&tx, parent(*k))?;
                        }
                    }
                    tx.execute(
                        "DELETE FROM photo_todo WHERE level = ?1 AND tx = ?2 AND ty = ?3",
                        params![k.0, k.1, k.2],
                    )
                    .map_err(sql)?;
                }
                tx.commit().map_err(sql)?;
                (watch.done)(made);
            }
        }
        // (Beyond the coarsest level: none is drawn.)
        self.conn
            .execute("DELETE FROM photo_todo", [])
            .map_err(sql)?;
        Ok(())
    }
}

/// Writes a tile; one that shows nothing is removed.
fn put(
    tx: &rusqlite::Connection,
    key: Key,
    data: Option<&[u8]>,
    out: &mut Imported,
) -> Result<(), String> {
    let Some(data) = data else {
        tx.prepare_cached("DELETE FROM photo_tile WHERE level = ?1 AND tx = ?2 AND ty = ?3")
            .and_then(|mut s| s.execute(params![key.0, key.1, key.2]))
            .map_err(sql)?;
        return Ok(());
    };
    tx.prepare_cached(
        "INSERT INTO photo_tile (level, tx, ty, data) VALUES (?1, ?2, ?3, ?4)
         ON CONFLICT(level, tx, ty) DO UPDATE SET data = excluded.data",
    )
    .and_then(|mut s| s.execute(params![key.0, key.1, key.2, data]))
    .map_err(sql)?;
    *out.tiles.entry(key.0).or_default() += 1;
    out.bytes += data.len() as u64;
    Ok(())
}

/// Notes that tile `key` is to be made of the finer ones on it.
fn wait_for(tx: &rusqlite::Connection, key: Key) -> Result<(), String> {
    tx.prepare_cached("INSERT OR IGNORE INTO photo_todo (level, tx, ty) VALUES (?1, ?2, ?3)")
        .and_then(|mut s| s.execute(params![key.0, key.1, key.2]))
        .map(|_| ())
        .map_err(sql)
}

/// A tile with its finer ones laid over it; `None`: it stays as it is.
fn merged(
    own: Option<&[u8]>,
    finer: &[(Vec<u8>, [usize; 2])],
    quality: u8,
) -> Result<Option<Vec<u8>>, String> {
    if finer.is_empty() {
        return Ok(None);
    }
    let finer = finer
        .iter()
        .map(|(d, q)| Ok((super::decode(d)?, q)))
        .collect::<Result<Vec<_>, String>>()?;
    let whole = finer.len() == 4 && finer.iter().all(|(p, _)| p.gaps.is_none());
    let mut tile = match own {
        Some(d) if !whole => super::decode(d)?,
        _ => Picture::empty(SIDE, SIDE),
    };
    for (p, q) in finer {
        tile.lay(&p.half(), q[0] * SIDE / 2, q[1] * SIDE / 2);
    }
    super::encode(&tile, quality)
}

/// Reads picture `i` and cuts what is missing of it; `None`: stopped.
fn read_one(
    plan: &PhotoPlan<'_>,
    i: usize,
    open: &Mutex<HashMap<Key, Open>>,
    most: &AtomicUsize,
    watch: &Watch<'_>,
) -> Option<Read> {
    let mut tiles = plan.cut.missing(i, &plan.is_done);
    // Finer first: the picture is halved as it goes.
    tiles.sort_by_key(|t| t.0);
    let (mut pic, mut failed) = match plan.cut.set.files[i].read() {
        Ok(p) => (Some(p), None),
        Err(e) => (None, Some(e)),
    };
    let mut halved = 0;
    let mut out = Read {
        file: i,
        gives: tiles.len() as i64,
        done: Vec::new(),
        failed: None,
    };
    for (key, makers) in tiles {
        if (watch.stopped)() {
            return None;
        }
        if pic.is_none() && makers.len() == 1 {
            // What was kept there of an older picture stays.
            out.gives -= 1;
            continue;
        }
        let tile = pic.as_mut().map(|p| {
            while halved < plan.cut.halves(i, key.0) {
                *p = p.half();
                halved += 1;
            }
            plan.cut.piece(i, p, halved, key)
        });
        let tile = if makers.len() == 1 {
            tile.unwrap_or_else(|| Picture::empty(SIDE, SIDE))
        } else {
            let mut held = open.lock().unwrap_or_else(|e| e.into_inner());
            let o = held.entry(key).or_insert_with(|| Open {
                left: makers.len(),
                parts: Vec::new(),
            });
            o.left -= 1;
            o.parts.extend(tile.map(|t| (i, t)));
            if o.left > 0 {
                most.fetch_max(held.len(), Ordering::Relaxed);
                continue;
            }
            let o = held.remove(&key);
            drop(held);
            let mut parts = o.map(|o| o.parts).unwrap_or_default();
            parts.sort_by_key(|p| p.0);
            let mut all = Picture::empty(SIDE, SIDE);
            for (_, p) in &parts {
                all.lay(p, 0, 0);
            }
            all
        };
        match super::encode(&tile, plan.quality) {
            Ok(data) => out.done.push((key, data, makers)),
            Err(e) => {
                failed.get_or_insert(e);
                out.done.push((key, None, makers));
            }
        }
    }
    out.failed = failed;
    Some(out)
}
