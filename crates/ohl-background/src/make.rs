// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! A server's background file made of files already on its disk (roadmap
//! O50): what `ohl network background import` and OHL-Server's window both
//! do. Everything is looked at first and said ([`Found`]); nothing is
//! written before the answer to that, nor where the disk has not the room.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use crate::corridor::Corridor;
use crate::height::{self, HeightStore, Watch};
use crate::photo::import::{NOTHING_YET, PhotoFiles, STOPPED, Wanted, photo_files};
use crate::photo::{self, Credit, PhotoStore};
use crate::room::{self, size};

/// What goes into a background file.
#[derive(Debug, Clone, PartialEq)]
pub struct Wish {
    /// The background file (`.ohlbg`; made when it is not there).
    pub file: PathBuf,
    /// Aerial photos: files, or folders of them and one folder down.
    pub photos: Vec<PathBuf>,
    /// Height files, likewise.
    pub heights: Vec<PathBuf>,
    /// The width of the corridor in full detail around the lines, km (none:
    /// everywhere).
    pub corridor: Option<f64>,
    /// Beyond it: pixels of about this size, heights no closer than this, m.
    pub beyond: f64,
    /// JPEG quality of the photo tiles, 1 to 100.
    pub quality: u8,
    /// Who made the photos (none: as it is in the file).
    pub photo_credit: Option<String>,
    /// Who made the heights (none: as it is in the file).
    pub height_credit: Option<String>,
}

impl Default for Wish {
    fn default() -> Self {
        Self {
            file: PathBuf::new(),
            photos: Vec::new(),
            heights: Vec::new(),
            corridor: Some(1.0),
            beyond: 2.0,
            quality: crate::QUALITY,
            photo_credit: None,
            height_credit: None,
        }
    }
}

impl Wish {
    /// Whether its numbers make sense.
    pub fn check(&self) -> Result<(), String> {
        let width = self.corridor.unwrap_or(1.0);
        if !(width >= 0.0 && width.is_finite() && self.beyond > 0.0 && self.beyond.is_finite()) {
            return Err(
                "the corridor: kilometres, 0 or more; beyond it: metres, more than 0".into(),
            );
        }
        if !(1..=100).contains(&self.quality) {
            return Err("the picture quality: 1 to 100".into());
        }
        Ok(())
    }

    fn reach(&self) -> f64 {
        self.corridor.map_or(f64::INFINITY, |km| km * 500.0)
    }
}

/// The heights found.
#[derive(Debug, Clone, PartialEq)]
pub struct Heights {
    /// Files read.
    pub files: usize,
    /// Their bytes.
    pub read_bytes: u64,
    /// Between two heights, m.
    pub spacing: f64,
    /// Tiles made.
    pub tiles: usize,
    /// What they take, about, bytes.
    pub bytes: u64,
    /// How long it takes, about.
    pub time: Duration,
}

/// The photos found.
#[derive(Debug, Clone, PartialEq)]
pub struct Photos {
    /// Pictures there.
    pub files: usize,
    /// Those to read.
    pub read: usize,
    /// Their bytes.
    pub read_bytes: u64,
    /// Those done before.
    pub kept: usize,
    /// Older ones of the same place, left out.
    pub older: usize,
    /// Tiles in full detail, and the size of their pixels, m.
    pub near: (u64, f64),
    /// Tiles beyond the corridor, likewise.
    pub far: (u64, f64),
    /// Coarser tiles made of these.
    pub coarser: u64,
    /// What they take and how long, measured on some of them (none: nothing
    /// left to do).
    pub estimate: Option<photo::import::Estimate>,
}

/// What was found, before anything is written.
#[derive(Debug, Clone, PartialEq)]
pub struct Found {
    /// About the lines, in words.
    pub note: Option<String>,
    /// The heights.
    pub heights: Option<Heights>,
    /// The photos.
    pub photos: Option<Photos>,
    /// Whether the disk has the room: a word where it is not known.
    pub room: Result<Option<&'static str>, String>,
}

impl Found {
    /// What it takes, about, bytes.
    pub fn bytes(&self) -> u64 {
        let photos = self.photos.as_ref().and_then(|p| p.estimate);
        self.heights.as_ref().map_or(0, |h| h.bytes) + photos.map_or(0, |e| e.bytes)
    }

    /// How long it takes, about.
    pub fn time(&self) -> Duration {
        let photos = self.photos.as_ref().and_then(|p| p.estimate);
        self.heights.as_ref().map_or(Duration::ZERO, |h| h.time)
            + photos.map_or(Duration::ZERO, |e| e.time)
    }

    /// Whether everything wanted is in the file already.
    pub fn nothing_to_do(&self) -> bool {
        self.heights.is_none() && self.photos.as_ref().is_none_or(|p| p.estimate.is_none())
    }

    /// In words, line by line.
    pub fn describe(&self) -> Vec<String> {
        let mut out: Vec<String> = self.note.iter().cloned().collect();
        if let Some(h) = &self.heights {
            out.push(format!(
                "heights: {} files ({}), a height every {} m; about {} and {} ({} tiles)",
                h.files,
                size(h.read_bytes),
                h.spacing,
                size(h.bytes),
                time(h.time),
                h.tiles
            ));
        }
        if let Some(p) = &self.photos {
            out.push(format!(
                "photos: {} files, {} of them to read ({}), {} done before, {} older ones of the \
                 same place left out",
                p.files,
                p.read,
                size(p.read_bytes),
                p.kept,
                p.older
            ));
            out.push(format!(
                "        {} tiles with pixels of {} m near the lines, {} of {} m, {} coarser",
                p.near.0, p.near.1, p.far.0, p.far.1, p.coarser
            ));
            out.push(match &p.estimate {
                None => "        nothing left to do".into(),
                Some(e) => format!(
                    "        about {} and {} on this computer (measured on {} of these pictures)",
                    size(e.bytes),
                    time(e.time),
                    e.sampled
                ),
            });
        }
        out
    }
}

/// What was made.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Made {
    /// The heights.
    pub heights: Option<height::Imported>,
    /// The photos.
    pub photos: Option<photo::import::Imported>,
    /// Why it stopped before the end, if it did.
    pub stopped: Option<String>,
}

impl Made {
    /// In words, line by line.
    pub fn describe(&self) -> Vec<String> {
        let heights = self.heights.iter().map(|h| {
            format!(
                "heights: {} tiles, {}, in {}",
                h.tiles.iter().sum::<usize>(),
                size(h.bytes),
                time(h.took)
            )
        });
        let photos = self.photos.iter().map(|p| {
            format!(
                "photos: {} files read, {} tiles, {}, in {} (at most {} tiles waited for a \
                 neighbour)",
                p.files,
                p.tiles.values().sum::<u64>(),
                size(p.bytes),
                time(p.took),
                p.waited
            )
        });
        heights.chain(photos).collect()
    }

    /// The pictures not read, and why.
    pub fn failed(&self) -> &[(String, String)] {
        self.photos.as_ref().map_or(&[], |p| &p.failed)
    }

    /// Why not everything wanted is there, if it is not.
    pub fn wrong(&self) -> Option<String> {
        self.stopped.clone().or_else(|| {
            let n = self.failed().len();
            (n > 0).then(|| {
                format!(
                    "{n} pictures were not read: their place is empty or coarse. The same import \
                     again tries them again"
                )
            })
        })
    }
}

/// How far a stage is ([`Watch::stage`], [`Watch::done`]).
#[derive(Debug, Clone)]
pub struct Progress {
    /// What is being done.
    pub stage: String,
    unit: &'static str,
    whole: u64,
    /// Done so far, of the stage's whole.
    pub done: u64,
    since: Instant,
}

impl Progress {
    /// A stage begun now, with its whole (0: not known).
    pub fn new(stage: &str, unit: &'static str, whole: u64) -> Self {
        Self {
            stage: stage.to_owned(),
            unit,
            whole,
            done: 0,
            since: Instant::now(),
        }
    }

    /// The part done, 0 to 1 (none: not known).
    pub fn part(&self) -> Option<f64> {
        (self.whole > 0).then(|| (self.done as f64 / self.whole as f64).clamp(0.0, 1.0))
    }

    /// "45.0 % (1.20 GB of 2.67 GB), about 2 min 5 s left"; none where the
    /// whole is not known.
    pub fn words(&self) -> Option<String> {
        let part = self.part()?;
        let of = |v: u64| match self.unit {
            "bytes" => size(v),
            _ => format!("{v}"),
        };
        let mut out = format!(
            "{:.1} % ({} of {})",
            100.0 * part,
            of(self.done),
            of(self.whole)
        );
        if part > 0.0 {
            let left = self.since.elapsed().mul_f64((1.0 - part) / part);
            out += &format!(", about {} left", time(left));
        }
        Some(out)
    }
}

/// "2 h 10 min", "45 s".
pub fn time(t: Duration) -> String {
    let s = t.as_secs_f64().round().max(1.0) as u64;
    match s {
        s if s >= 86_400 => format!("{} d {} h", s / 86_400, s % 86_400 / 3600),
        s if s >= 3600 => format!("{} h {} min", s / 3600, s % 3600 / 60),
        s if s >= 60 => format!("{} min {} s", s / 60, s % 60),
        s => format!("{s} s"),
    }
}

/// Makes `wish` around the lines of `corridor`, in `crs`: looks at the files,
/// says what it found to `go_on`, and goes on when that says so and the disk
/// has the room. None: `go_on` said no. An error: nothing was written, or
/// what is wrong with the file.
pub fn make(
    wish: &Wish,
    crs: &str,
    corridor: Corridor,
    watch: &Watch<'_>,
    go_on: &mut dyn FnMut(&Found) -> bool,
) -> Result<Option<Made>, String> {
    wish.check()?;
    let reach = wish.reach();
    let mut note = corridor.note().filter(|_| reach.is_finite());
    let lines = corridor.lines;
    if lines.is_empty() && reach.is_finite() {
        note = Some("no lines there yet: no corridor, only the coarse tiles".into());
    }
    // Both are looked at first: nothing is written before the disk is known
    // to have the room for all of it.
    let heights = heights(wish, crs, &lines, watch)?;
    let set = if wish.photos.is_empty() {
        None
    } else {
        Some(PhotoFiles::scan(&photo_files(&wish.photos), crs, watch)?)
    };
    let had = if wish.file.is_file() {
        PhotoStore::read_only(&wish.file)?
    } else {
        None
    };
    let want = Wanted {
        lines,
        reach,
        far_px: wish.beyond,
        quality: wish.quality,
    };
    (watch.stage)("laying out the tiles", "", 0);
    let photos = set
        .as_ref()
        .map(|s| s.plan(had.as_ref(), crs, &want, watch));
    let photos = photos.transpose()?;
    let mut found = Found {
        note,
        heights: heights.as_ref().map(|(sources, plan)| {
            // (The time is that of all the threads there are.)
            let (bytes, all) = plan.estimate(sources);
            let time = all.mul_f64(height::threads() as f64 / watch.threads() as f64);
            Heights {
                files: plan.read.len(),
                read_bytes: plan.source_bytes(sources),
                spacing: plan.model.spacing,
                tiles: plan.tile_count(),
                bytes,
                time,
            }
        }),
        photos: None,
        room: Ok(None),
    };
    if let (Some(set), Some(plan)) = (&set, &photos) {
        let m = plan.model();
        let (near, far) = plan.tiles();
        found.photos = Some(Photos {
            files: set.files.len() + set.older,
            read: plan.files(),
            read_bytes: plan.file_bytes(),
            kept: plan.kept,
            older: set.older,
            near: (near, m.px_of(m.finest)),
            far: (far, m.px_of(m.far_level)),
            coarser: plan.coarser(),
            estimate: if plan.nothing_to_do() {
                None
            } else {
                Some(plan.estimate(watch)?)
            },
        });
    }
    drop(had);
    found.room = room::check(&wish.file, found.bytes());
    if (watch.stopped)() {
        return Err(NOTHING_YET.into());
    }
    if !go_on(&found) {
        return Ok(None);
    }
    // (Others may have filled the disk while this was read.)
    room::check(&wish.file, found.bytes())?;
    let mut out = Made::default();
    if let Some((sources, plan)) = &heights {
        let from = plan.read.first().map(|&i| sources[i].path.as_path());
        let from = from.and_then(Path::parent).and_then(Path::file_name);
        let from = from.map(|n| n.to_string_lossy().into_owned());
        let mut store = HeightStore::open(&wish.file)?;
        match store.import(sources, plan, &from.unwrap_or_default(), watch) {
            Ok(done) => out.heights = Some(done),
            Err(e) if e == height::STOPPED => {
                out.stopped = Some("stopped: no heights and no photos were added".into());
                return Ok(Some(out));
            }
            Err(e) => return Err(e),
        }
    }
    let mut store = PhotoStore::open(&wish.file)?;
    let credits = [
        (Credit::Photo, &wish.photo_credit),
        (Credit::Heights, &wish.height_credit),
    ];
    for (of, text) in credits {
        if let Some(t) = text {
            store.set_credit(of, t)?;
        }
    }
    if let Some(plan) = photos.filter(|p| !p.nothing_to_do()) {
        if (watch.stopped)() {
            out.stopped = Some(STOPPED.into());
            return Ok(Some(out));
        }
        let done = store.import(&plan, watch)?;
        out.stopped.clone_from(&done.stopped);
        out.photos = Some(done);
    }
    Ok(Some(out))
}

type HeightsPlanned = (Vec<height::Source>, height::Plan);

fn heights(
    wish: &Wish,
    crs: &str,
    lines: &[Vec<[f64; 2]>],
    watch: &Watch<'_>,
) -> Result<Option<HeightsPlanned>, String> {
    if wish.heights.is_empty() {
        return Ok(None);
    }
    let files = height::height_files(&wish.heights);
    if files.is_empty() {
        return Err("no height files (.tif, .tiff, .asc) among those given".into());
    }
    (watch.stage)("looking at the height files", "files", files.len() as u64);
    let mut sources = Vec::with_capacity(files.len());
    for f in &files {
        if (watch.stopped)() {
            return Err(NOTHING_YET.into());
        }
        sources.push(height::scan(f)?);
        (watch.done)(sources.len() as u64);
    }
    height::same_system(&sources, crs)?;
    // Beyond the corridor: the first level not closer than asked. (No lines:
    // that level everywhere, as far as the files reach.)
    let step = sources[0].spacing;
    let far_level = (wish.beyond / step).log2().ceil().clamp(0.0, 20.0) as u8;
    let extent = height::Extent {
        near: wish.reach(),
        far_level,
        far: f64::INFINITY,
    };
    let far_away = [vec![[1e12, 0.0]]];
    let lines = if lines.is_empty() { &far_away } else { lines };
    let plan = height::plan(&sources, crs, lines, extent)?;
    Ok(Some((sources, plan)))
}
