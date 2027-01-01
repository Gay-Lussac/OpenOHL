// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! **The points a run checks the wires against**, read from a point cloud
//! for the rules to points, the same for the windows of OHL-Design and for
//! `ohl line` (2026-12-30; before, the command held every one).
//!
//! Not every point is held (2026-12-27: 13 bytes each, 28 GB for five
//! routes of a dense survey): the vertical clearances take them a stretch
//! at a time as they are read, for every position of the wires
//! ([`RunPoints::by_stretches`]); the temperature window, whose positions
//! follow from what was found before, holds them where they are few, else
//! those along the section it searches ([`RunPoints::beside`]).

use std::collections::HashMap;
use std::path::Path;
use std::time::{Duration, Instant};

use ohl_clearance::stretches::{Squares, Stretch};
use ohl_core::budget::{Budget, CancelToken};
use ohl_lidar::Corridor;
use ohl_pointcloud::{Gaps, PointSource, ReadProgress};

use crate::packed_points::{Lattice, PackedPoints};
use crate::vegetation_batches::{metres, millimetres};

/// A point and its class.
pub type Point = ([f64; 3], u8);

/// The points of a stretch ([`RunPoints::by_stretches`]): 55 MB.
pub const STRETCH: usize = 1 << 22;

/// Gives `visit` the points of `points` of the classes asked for.
pub fn feed(points: &[Point], classes: &[u8], visit: &mut dyn FnMut(f64, f64, f64, u8)) {
    for (p, c) in points {
        if classes.contains(c) {
            visit(p[0], p[1], p[2], *c);
        }
    }
}

/// How many points a run checked: LiDAR points (none: not read) and coded
/// points of the survey file.
pub fn counted(lidar: Option<u64>, coded: usize) -> Vec<String> {
    let lidar = lidar.map(|n| format!("{n} LiDAR points of the rules' classes checked"));
    let coded =
        (coded > 0).then(|| format!("{coded} coded survey point(s) of the rules' classes checked"));
    lidar.into_iter().chain(coded).collect()
}

/// Where the points are read from; opened by each reading.
#[derive(Debug, Clone, Copy)]
pub enum Cloud<'a> {
    /// A project's point cloud (`FILE#cloud-name`) or a COPC file.
    Spec(&'a str),
    /// The same, the project file opened to read it only
    /// ([`ohl_pointcloud::of_spec::open_whole_read_only`]).
    ReadOnly(&'a str),
    /// A folder of LAS/LAZ tiles, or one of them.
    Tiles(&'a Path),
}

impl Cloud<'_> {
    /// Opens it, whole.
    pub fn open(&self) -> Result<Box<dyn PointSource>, String> {
        match self {
            Self::Spec(spec) => Ok(ohl_pointcloud::of_spec::open_whole(spec)?),
            Self::ReadOnly(spec) => Ok(ohl_pointcloud::of_spec::open_whole_read_only(spec)?),
            Self::Tiles(dir) => Ok(Box::new(ohl_pointcloud::TileSource {
                tiles: ohl_lidar::tiles_in(dir).map_err(|e| e.to_string())?,
                scheme: None,
            })),
        }
    }
}

/// Why not every point was checked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Unfinished {
    /// The time limit: the first `checked` points of the reading were.
    Limit {
        /// How many.
        checked: u64,
        /// The limit it had.
        limit: Duration,
        /// In words.
        said: String,
    },
    /// Stopped, or an error.
    Failed(String),
}

impl From<String> for Unfinished {
    fn from(e: String) -> Self {
        Self::Failed(e)
    }
}

impl From<Unfinished> for String {
    fn from(e: Unfinished) -> Self {
        match e {
            Unfinished::Limit { said, .. } | Unfinished::Failed(said) => said,
        }
    }
}

/// What a thread gave (its panic goes on here).
fn joined<T>(thread: std::thread::ScopedJoinHandle<'_, T>) -> T {
    (thread.join()).unwrap_or_else(|e| std::panic::resume_unwind(e))
}

/// The spans whose points are read together ([`RunPoints::beside`]): those of
/// the sections between the same two structures (the phases of a route).
pub struct Beside {
    /// The group of each section.
    of: HashMap<String, usize>,
    /// The chords of each group in plan.
    groups: Vec<Vec<Vec<[f64; 2]>>>,
}

impl Beside {
    /// Of the sections of `line`.
    pub fn of(line: &ohl_line::Line) -> Self {
        let mut ends: HashMap<[&str; 2], usize> = HashMap::new();
        let (mut of, mut groups) = (HashMap::new(), Vec::new());
        for (s, chords) in line.sections.iter().zip(Corridor::chords(line)) {
            let mut key =
                [s.points.first(), s.points.last()].map(|p| p.map_or("", |p| p.structure.as_str()));
            key.sort_unstable();
            let k = *ends.entry(key).or_insert(groups.len());
            if k == groups.len() {
                groups.push(Vec::new());
            }
            groups[k].push(chords);
            of.insert(s.id.clone(), k);
        }
        Self { of, groups }
    }

    /// The number and the chords of the spans read with section `id`.
    #[allow(clippy::type_complexity)]
    pub fn along(&self, id: &str) -> Result<(usize, &[Vec<[f64; 2]>]), String> {
        let k = (self.of.get(id)).ok_or_else(|| format!("{id}: no spans to read points along"))?;
        Ok((*k, &self.groups[*k]))
    }

    /// The chords of each group.
    pub fn groups(&self) -> &[Vec<Vec<[f64; 2]>>] {
        &self.groups
    }
}

/// The points of a run: every position is checked against them. The point
/// cloud is read once the wires are solved, as far as the rules look from
/// them where they swing.
pub struct RunPoints<'a> {
    cloud: Option<Cloud<'a>>,
    wanted: &'a [u8],
    /// The model's corridor, m: the least that is read.
    corridor: f64,
    /// How far beside the spans' chords the cloud is read, m (none: not
    /// yet).
    read: Option<f64>,
    /// The classes of noise: no sign that a place was scanned.
    noise: Vec<u8>,
    /// Where the cloud has no points along the spans, and how far beside
    /// their chords that was looked for, m.
    gaps: Option<(f64, Gaps)>,
    /// How many LiDAR points were read.
    lidar: Option<u64>,
    /// The LiDAR points held: all of them, or those along the sections
    /// searched last, the last one's at the end (by the caller's number).
    points: Held,
    /// The coded points of the survey file.
    coded: Vec<Point>,
    /// The points of a stretch and the most held.
    sizes: (usize, usize),
    /// The places without points are looked for ([`RunPoints::gaps`]).
    looks: bool,
    /// The points are taken as whole millimetres from here (none: as the
    /// cloud gives them).
    origin: Option<[f64; 3]>,
}

/// What [`RunPoints::read_to`] keeps.
enum Held {
    All(PackedPoints),
    Beside(Vec<(usize, PackedPoints)>),
}

/// What a reading of the points stops at: the time limit of `count` points
/// ([`ohl_clearance::zone::time_limit`]) or Stop.
pub struct ReadLimit<'a> {
    /// How many points there are.
    pub count: u64,
    /// The limit instead of that of their count (none: that one).
    pub most: Option<Duration>,
    /// How many positions of the wires are checked against them as they
    /// are read.
    pub positions: u32,
    /// Stop.
    pub cancel: &'a CancelToken,
    /// Told how far it has got.
    pub progress: Option<&'a ReadProgress>,
}

impl<'a> RunPoints<'a> {
    /// The points of the classes `wanted`: the coded ones of a survey file
    /// (`coded`), and the point cloud's when read, within `corridor` m of
    /// the spans' chords at least; `noise`: the classes of noise. A stretch
    /// holds the first of `sizes` points, and at most the second of them
    /// are held at once (more than one section's always are).
    pub fn new(
        cloud: Option<Cloud<'a>>,
        coded: Vec<Point>,
        wanted: &'a [u8],
        corridor: f64,
        noise: Vec<u8>,
        sizes: (usize, usize),
    ) -> Self {
        Self {
            cloud,
            wanted,
            corridor,
            read: None,
            noise,
            gaps: None,
            lidar: None,
            points: Held::All(PackedPoints::default()),
            coded,
            sizes,
            looks: true,
            origin: None,
        }
    }

    /// The same with stretches and room of `sizes`.
    pub fn sized(mut self, sizes: (usize, usize)) -> Self {
        self.sizes = sizes;
        self
    }

    /// The same with the cloud's points in whole millimetres from `origin`
    /// ([`millimetres`]), and the places without points not looked for: as
    /// `ohl line` has read the cloud once before.
    pub fn in_millimetres(mut self, origin: [f64; 3]) -> Self {
        (self.origin, self.looks) = (Some(origin), false);
        self
    }

    /// The same, the cloud read before as far as `width` m beside the spans'
    /// chords and its points more than are held: they are read again along
    /// each section ([`RunPoints::beside`]).
    pub fn along_each(mut self, width: f64) -> Self {
        (self.read, self.points) = (Some(width), Held::Beside(Vec::new()));
        self
    }

    /// Whether a point cloud is read for the rules.
    pub fn reads_cloud(&self) -> bool {
        self.cloud.is_some() && !self.wanted.is_empty()
    }

    /// How far beside the chords the places without points are still to be
    /// looked for ([`RunPoints::gaps`]), `width` m asked: none: looked as far.
    fn look_to(&self, width: f64) -> Option<f64> {
        let farther = (self.gaps.as_ref()).is_none_or(|(looked, _)| width > *looked);
        (self.looks && farther).then_some(width)
    }

    /// The places without points in `area`.
    fn places_without(
        &self,
        spec: Cloud,
        area: &Corridor,
        stop: &ReadLimit,
    ) -> Result<Gaps, String> {
        let budget = Budget::new()
            .time_limit(ohl_clearance::zone::time_limit(stop.count))
            .cancel_token(stop.cancel.clone());
        spec.open()?.gaps(area, &self.noise, &budget)
    }

    /// Reads the LiDAR points in `area`, in their order; how many.
    fn read(
        &self,
        spec: Cloud,
        area: &Corridor,
        stop: &ReadLimit,
        progress: Option<&ReadProgress>,
        take: &mut dyn FnMut(Option<Lattice>, Point),
    ) -> Result<u64, Unfinished> {
        // (The points are checked as they are read: each position as long
        // as the reading.)
        let limit = (stop.most)
            .unwrap_or_else(|| ohl_clearance::zone::time_limit(stop.count) * stop.positions.max(1));
        let started = Instant::now();
        if let Some(p) = progress {
            // Each read counts from nothing.
            for a in [&p.total, &p.done, &p.visited] {
                a.store(0, std::sync::atomic::Ordering::Relaxed);
            }
        }
        let read = spec.open().and_then(|source| {
            // (The points in whole millimetres: their own steps.)
            let grid = match self.origin {
                Some(origin) => Some(Lattice::Millimetres(origin)),
                None => source.grid().map(Lattice::Grid),
            };
            source.visit_with(
                Some(area),
                Some(self.wanted),
                &Budget::new()
                    .time_limit(limit)
                    .cancel_token(stop.cancel.clone()),
                progress,
                &mut |x, y, z, c| {
                    let p = match self.origin {
                        Some(origin) => metres(millimetres([x, y, z], origin), origin),
                        None => [x, y, z],
                    };
                    take(grid, (p, c));
                },
            )
        });
        read.map(|stats| stats.points_visited).map_err(|e| {
            if stop.cancel.is_cancelled() || started.elapsed() < limit {
                return Unfinished::Failed(e);
            }
            let each = ohl_clearance::zone::time_limit_text(stop.count);
            let words = match (stop.most, stop.positions) {
                (Some(most), _) => format!("{} s", most.as_secs()),
                (None, 0 | 1) => each,
                (None, n) => format!("{each} for each of {n} positions"),
            };
            Unfinished::Limit {
                checked: 0,
                limit,
                said: format!(
                    "{e} — the time limit of {words} was reached: fewer rules, routes or \
                     sections make the check faster"
                ),
            }
        })
    }

    /// Reads the point cloud within `width` m of the spans' chords (how far
    /// the rules look, [`ohl_clearance::reach::read_width`]), the model's
    /// corridor at least (`along`: the corridor of a width), and gives
    /// `check` every point once, a stretch at a time in the cloud's order,
    /// the survey file's coded points after them. Where the cloud has no
    /// points within `width` is looked for too ([`RunPoints::gaps`]).
    /// An error (also of `check`): not every point was given; at the time
    /// limit every point of the stretches given was checked.
    ///
    /// While a stretch is checked the next is read, and the places without
    /// points looked for: expected cost, the longest of the three (about a
    /// second per 10⁷ points decoded; the look about a tenth of the reading
    /// or, with few points, more than it). Memory: that of three stretches.
    /// Stop works in a stretch too.
    pub fn by_stretches(
        &mut self,
        width: f64,
        along: impl Fn(f64) -> Corridor,
        stop: &ReadLimit,
        check: &mut dyn FnMut(&Stretch) -> Result<(), String>,
    ) -> Result<(), Unfinished> {
        let mut given = 0;
        let mut hand = |(points, squares): (PackedPoints, Squares)| {
            let go = || match stop.cancel.is_cancelled() {
                true => Err("stopped".to_owned()),
                false => Ok(()),
            };
            given += points.len() as u64;
            check(&Stretch {
                feed: &|classes, visit| points.feed_while(classes, &go, visit),
                squares: &squares,
            })
        };
        let mut last = None;
        if let Some(spec) = self.cloud.filter(|_| self.reads_cloud()) {
            let look = self.look_to(width);
            let looked = look.map(&along);
            let before = self.read.unwrap_or(self.corridor);
            let far = ohl_clearance::reach::read_again(width, before).unwrap_or(before);
            let area = along(far);
            (self.lidar, self.read) = (None, None);
            let this = &*self;
            let (gaps, read, checked) = std::thread::scope(|s| {
                let gaps = looked
                    .as_ref()
                    .map(|area| s.spawn(move || this.places_without(spec, area, stop)));
                // (A stretch waits until the one before it was checked.)
                let (give, take) = std::sync::mpsc::sync_channel(0);
                let area = &area;
                let read = s.spawn(move || this.read_in_stretches(spec, area, stop, &give));
                let mut checked = Ok(());
                for stretch in take {
                    checked = hand(stretch);
                    if checked.is_err() {
                        break;
                    }
                }
                (gaps.map(joined), joined(read), checked)
            });
            if let (Some(w), Some(found)) = (look, gaps) {
                self.gaps = Some((w, found?));
            }
            let (points, rest) = match (read, &checked) {
                (Err(Unfinished::Limit { limit, said, .. }), Ok(())) => {
                    return Err(Unfinished::Limit {
                        checked: given,
                        limit,
                        said,
                    });
                }
                (read, _) => read?,
            };
            checked?;
            (self.lidar, self.read) = (Some(points), Some(far));
            last = rest;
        }
        let (mut points, mut squares) = last.unwrap_or_default();
        for p in &self.coded {
            squares.add(p.0[0], p.0[1]);
            points.push(*p);
        }
        if points.is_empty() {
            return Ok(());
        }
        Ok(hand((points, squares))?)
    }

    /// Reads the points in `area` and gives them on a stretch at a time;
    /// how many, and the last ones, less than a stretch. Where nobody takes
    /// them any more (a stretch could not be checked) the others are let go.
    #[allow(clippy::type_complexity)]
    fn read_in_stretches(
        &self,
        spec: Cloud,
        area: &Corridor,
        stop: &ReadLimit,
        give: &std::sync::mpsc::SyncSender<(PackedPoints, Squares)>,
    ) -> Result<(u64, Option<(PackedPoints, Squares)>), Unfinished> {
        let mut begun: Option<(PackedPoints, Squares)> = None;
        let mut taken = true;
        let read = self.read(spec, area, stop, stop.progress, &mut |grid, p| {
            if !taken {
                return;
            }
            let (points, squares) =
                begun.get_or_insert_with(|| (PackedPoints::new(grid), Squares::default()));
            squares.add(p.0[0], p.0[1]);
            points.push(p);
            if points.len() >= self.sizes.0 {
                taken = begun.take().is_none_or(|full| give.send(full).is_ok());
            }
        })?;
        Ok((read, begun))
    }

    /// Reads the point cloud as far as [`RunPoints::by_stretches`] and holds
    /// its points for [`RunPoints::feed`] where they are at most as many as
    /// it has room for ([`RunPoints::new`]); more are counted only, and then
    /// read again along each section ([`RunPoints::beside`]).
    pub fn read_to(
        &mut self,
        width: f64,
        along: impl Fn(f64) -> Corridor,
        stop: &ReadLimit,
    ) -> Result<(), String> {
        let Some(spec) = self.cloud.filter(|_| self.reads_cloud()) else {
            return Ok(());
        };
        if let Some(w) = self.look_to(width) {
            self.gaps = Some((w, self.places_without(spec, &along(w), stop)?));
        }
        let width = ohl_clearance::reach::read_again(width, self.corridor).unwrap_or(self.corridor);
        let most = self.sizes.1;
        let mut points = Some(PackedPoints::default());
        let read = self.read(spec, &along(width), stop, stop.progress, &mut |grid, p| {
            let Some(held) = &mut points else { return };
            if held.is_empty() {
                *held = PackedPoints::new(grid);
            }
            held.push(p);
            if held.len() > most {
                points = None;
            }
        })?;
        self.points = points.map_or(Held::Beside(Vec::new()), Held::All);
        (self.lidar, self.read) = (Some(read), Some(width));
        Ok(())
    }

    /// The points along the spans with the chords `chords` are asked for
    /// next ([`RunPoints::feed`]), as far beside them as the cloud was read:
    /// read, unless they are held. `key`: the caller's number of them.
    pub fn beside(
        &mut self,
        key: usize,
        chords: &[Vec<[f64; 2]>],
        stop: &ReadLimit,
    ) -> Result<(), String> {
        let (Held::Beside(held), Some(width), Some(spec)) =
            (&mut self.points, self.read, self.cloud)
        else {
            return Ok(());
        };
        let mut held = std::mem::take(held);
        let own = match held.iter().position(|h| h.0 == key) {
            Some(k) => held.remove(k).1,
            None => {
                // Room for them: the ones asked for longest ago let go.
                let all = |held: &[(usize, PackedPoints)]| -> usize {
                    held.iter().map(|h| h.1.len()).sum()
                };
                while all(&held) > self.sizes.1 / 2 {
                    held.remove(0);
                }
                let mut points = PackedPoints::default();
                self.read(
                    spec,
                    &Corridor::new(chords, width),
                    stop,
                    None,
                    &mut |grid, p| {
                        if points.is_empty() {
                            points = PackedPoints::new(grid);
                        }
                        points.push(p);
                    },
                )?;
                points
            }
        };
        held.push((key, own));
        self.points = Held::Beside(held);
        Ok(())
    }

    /// Where the point cloud has no points as far as the rules look (none:
    /// not read).
    pub fn gaps(&self) -> Option<&Gaps> {
        self.gaps.as_ref().map(|(_, g)| g)
    }

    /// Whether the point rules have points to check against (none: they
    /// say so).
    pub fn any(&self) -> bool {
        self.cloud.is_some() || !self.coded.is_empty()
    }

    /// How many it has, and how far beside the spans they were read where
    /// that is farther than the model's corridor, in notes.
    pub fn said(&self) -> Vec<String> {
        let mut said = counted(self.lidar, self.coded.len());
        said.extend(self.read.and_then(|read| {
            let words = format!("{} m otherwise: the model's corridor", self.corridor);
            let n = ohl_clearance::reach::read_within(read, self.corridor, &words)?;
            Some(format!("LiDAR points: {n}"))
        }));
        said
    }

    /// Gives `visit` the points held of the classes asked for
    /// ([`RunPoints::read_to`], [`RunPoints::beside`]).
    /// An error: those along the section were not read (never checked
    /// against none).
    pub fn feed(
        &self,
        classes: &[u8],
        visit: &mut dyn FnMut(f64, f64, f64, u8),
    ) -> Result<(), String> {
        let points = match &self.points {
            Held::All(points) => points,
            Held::Beside(held) => {
                let last = held.last();
                &last.ok_or("the points along the section were not read")?.1
            }
        };
        points.feed(classes, visit);
        feed(&self.coded, classes, visit);
        Ok(())
    }
}
