// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! **The points a run checks the wires against**, gathered in one place for
//! the vertical clearances, the clearance zones and the temperature window:
//! the classes its point rules take ([`classes`]), the LiDAR points of the
//! point cloud and the coded points of the survey file ([`RunPoints`]), and
//! what is said of the points it was not given ([`notes`]). (The clearance
//! zones read the point cloud around the wires themselves,
//! [`ohl_pointcloud::visit_around_with`].)
//!
//! Not every point is held (2026-12-27: 13 bytes each, 28 GB for five
//! routes of a dense survey): the vertical clearances take them a stretch
//! at a time as they are read, for every position of the wires
//! ([`RunPoints::by_stretches`]); the temperature window, whose positions
//! follow from what was found before, holds them where they are few, else
//! those along the section it searches ([`RunPoints::beside`]).

use std::time::Instant;

use ohl_clearance::stretches::{Squares, Stretch};
use ohl_clearance::{Rule, Target, WiresChecked};
use ohl_core::budget::{Budget, CancelToken};
use ohl_lidar::Corridor;
use ohl_pointcloud::{Gaps, Grid, ReadProgress};

use crate::model::Survey;
use crate::packed_points::PackedPoints;

/// A point and its class.
pub(crate) type Point = ([f64; 3], u8);

/// Whether a rule applies in a run: in one of its weather cases `cases`, to
/// one of the wires it checks.
pub(crate) fn applies<'a>(
    cases: &'a [String],
    wires: &'a WiresChecked<'a>,
) -> impl Fn(&Rule) -> bool + 'a {
    |r| wires.takes(r) && cases.iter().any(|c| ohl_clearance::applies(r, c))
}

/// The classes the point rules of `rules` that `applies` take, each once;
/// `of_rule`: the classes of each rule, by its place.
pub(crate) fn classes(
    rules: &[Rule],
    of_rule: &[Vec<u8>],
    applies: impl Fn(&Rule) -> bool,
) -> Vec<u8> {
    let mut wanted: Vec<u8> = rules
        .iter()
        .zip(of_rule)
        .filter(|(r, _)| matches!(r.target, Target::Points { .. }) && applies(r))
        .flat_map(|(_, c)| c.iter().copied())
        .collect();
    wanted.sort_unstable();
    wanted.dedup();
    wanted
}

/// Whether a ground rule of `rules` that `applies` is checked: the coded
/// points that stay ground are then checked as ground.
pub(crate) fn ground(rules: &[Rule], applies: impl Fn(&Rule) -> bool) -> bool {
    rules
        .iter()
        .any(|r| matches!(r.target, Target::Ground) && applies(r))
}

/// How many points a run checked: LiDAR points (none: not read) and coded
/// points of the survey file.
pub(crate) fn counted(lidar: Option<u64>, coded: usize) -> Vec<String> {
    let lidar = lidar.map(|n| format!("{n} LiDAR points of the rules' classes checked"));
    let coded =
        (coded > 0).then(|| format!("{coded} coded survey point(s) of the rules' classes checked"));
    lidar.into_iter().chain(coded).collect()
}

/// The survey file's coded points (O28) of the classes `wanted`:
/// targets of the point rules as the LiDAR points are, one rule set for
/// both.
pub(crate) fn coded(survey: Option<&Survey>, wanted: &[u8]) -> Vec<Point> {
    survey
        .map_or(&[][..], |s| s.split.targets.as_slice())
        .iter()
        .filter(|t| wanted.contains(&t.class))
        .map(|t| (t.xyz, t.class))
        .collect()
}

/// The points of the classes `wanted` of a cloud's `counts` (by class,
/// [`crate::model::Model::class_counts`]): what the time limit of a run
/// grows with.
pub(crate) fn count(counts: &[(u8, u64)], wanted: &[u8]) -> u64 {
    let of = counts.iter().filter(|(c, _)| wanted.contains(c));
    of.map(|(_, n)| n).sum()
}

/// Gives `visit` the points of `points` of the classes asked for.
pub(crate) fn feed(points: &[Point], classes: &[u8], visit: &mut dyn FnMut(f64, f64, f64, u8)) {
    for (p, c) in points {
        if classes.contains(c) {
            visit(p[0], p[1], p[2], *c);
        }
    }
}

/// What a check says of the points it was not given: LiDAR points
/// `withheld` (O41), coded survey points that no rule applying in a weather
/// case checked takes (`wanted`: the classes they take; `ground`: a ground
/// rule is among them), survey points turned off or filtered out (O37):
/// never gone silently.
pub(crate) fn notes(
    withheld: &[(u8, u64)],
    survey: Option<&Survey>,
    wanted: &[u8],
    ground: bool,
) -> Vec<String> {
    let mut notes: Vec<String> =
        crate::lidar_edit::withheld_note(withheld, |c| wanted.contains(&c))
            .into_iter()
            .collect();
    if let Some(s) = survey {
        notes.extend(ohl_lidar::survey::unchecked_notes(
            &s.split.targets,
            wanted,
            ground,
        ));
        notes.extend(s.left_out_note());
    }
    notes
}

/// The points of a stretch ([`RunPoints::by_stretches`]): 55 MB.
const STRETCH: usize = 1 << 22;

/// The most points held at once for the temperature window
/// ([`RunPoints::read_to`]): 220 MB. More than one section's always are.
const HELD: usize = 1 << 24;

#[cfg(test)]
thread_local! {
    /// The points of a stretch and the most held, of one test.
    pub(crate) static SIZES: std::cell::Cell<Option<(usize, usize)>> =
        const { std::cell::Cell::new(None) };
}

/// [`STRETCH`] and [`HELD`].
pub(crate) fn sizes() -> (usize, usize) {
    #[cfg(test)]
    if let Some(s) = SIZES.get() {
        return s;
    }
    (STRETCH, HELD)
}

/// What a thread gave (its panic goes on here).
fn joined<T>(thread: std::thread::ScopedJoinHandle<'_, T>) -> T {
    (thread.join()).unwrap_or_else(|e| std::panic::resume_unwind(e))
}

/// The points of a run: every position is checked against them. The point
/// cloud is read once the wires are solved, as far as the rules look from
/// them where they swing.
pub(crate) struct RunPoints<'a> {
    cloud: Option<&'a str>,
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
    /// The points of a stretch and the most held ([`sizes`]).
    sizes: (usize, usize),
}

/// What [`RunPoints::read_to`] keeps.
enum Held {
    All(PackedPoints),
    Beside(Vec<(usize, PackedPoints)>),
}

/// What a reading of the points stops at: the time limit of `count` points
/// ([`ohl_clearance::zone::time_limit`]) or Stop.
pub(crate) struct ReadLimit<'a> {
    pub count: u64,
    /// How many positions of the wires are checked against them as they
    /// are read.
    pub positions: u32,
    pub cancel: &'a CancelToken,
    pub progress: Option<&'a ReadProgress>,
}

impl<'a> RunPoints<'a> {
    /// The points of the classes `wanted`: the survey file's all, the point
    /// cloud's when read, within `corridor` m of the spans' chords at least;
    /// `scheme`: the points' classes.
    pub fn new(
        cloud: Option<&'a str>,
        survey: Option<&Survey>,
        wanted: &'a [u8],
        corridor: f64,
        scheme: &ohl_lidar::ClassScheme,
    ) -> Self {
        Self {
            cloud,
            wanted,
            corridor,
            read: None,
            noise: scheme.codes_with_role("noise"),
            gaps: None,
            lidar: None,
            points: Held::All(PackedPoints::default()),
            coded: coded(survey, wanted),
            sizes: sizes(),
        }
    }

    /// The same with stretches and room of `sizes` ([`sizes`], asked where
    /// the run was started).
    pub fn sized(mut self, sizes: (usize, usize)) -> Self {
        self.sizes = sizes;
        self
    }

    /// Whether a point cloud is read for the rules.
    pub fn reads_cloud(&self) -> bool {
        self.cloud.is_some() && !self.wanted.is_empty()
    }

    /// How far beside the chords the places without points are still to be
    /// looked for ([`RunPoints::gaps`]), `width` m asked: none: looked as far.
    fn look_to(&self, width: f64) -> Option<f64> {
        (self.gaps.as_ref())
            .is_none_or(|(looked, _)| width > *looked)
            .then_some(width)
    }

    /// The places without points in `area`.
    fn places_without(
        &self,
        spec: &str,
        area: &Corridor,
        stop: &ReadLimit,
    ) -> Result<Gaps, String> {
        let budget = Budget::new()
            .time_limit(ohl_clearance::zone::time_limit(stop.count))
            .cancel_token(stop.cancel.clone());
        ohl_pointcloud::of_spec::open_whole(spec)?.gaps(area, &self.noise, &budget)
    }

    /// Reads the LiDAR points in `area`, in their order; how many.
    fn read(
        &self,
        spec: &str,
        area: &Corridor,
        stop: &ReadLimit,
        progress: Option<&ReadProgress>,
        take: &mut dyn FnMut(Option<Grid>, Point),
    ) -> Result<u64, String> {
        // (The points are checked as they are read: each position as long
        // as the reading.)
        let limit = ohl_clearance::zone::time_limit(stop.count) * stop.positions.max(1);
        let started = Instant::now();
        if let Some(p) = progress {
            // Each read counts from nothing.
            for a in [&p.total, &p.done, &p.visited] {
                a.store(0, std::sync::atomic::Ordering::Relaxed);
            }
        }
        let read = ohl_pointcloud::of_spec::open_whole(spec).and_then(|source| {
            let grid = source.grid();
            source.visit_with(
                Some(area),
                Some(self.wanted),
                &Budget::new()
                    .time_limit(limit)
                    .cancel_token(stop.cancel.clone()),
                progress,
                &mut |x, y, z, c| take(grid, ([x, y, z], c)),
            )
        });
        read.map(|stats| stats.points_visited).map_err(|e| {
            if !stop.cancel.is_cancelled() && started.elapsed() >= limit {
                let each = ohl_clearance::zone::time_limit_text(stop.count);
                let limit = match stop.positions {
                    0 | 1 => each,
                    n => format!("{each} for each of {n} positions"),
                };
                format!(
                    "{e} — the time limit of {limit} was reached: fewer rules, routes or \
                     sections make the check faster"
                )
            } else {
                e
            }
        })
    }

    /// Reads the point cloud within `width` m of the spans' chords (how far
    /// the rules look, [`ohl_clearance::reach::read_width`]), the model's
    /// corridor at least (`along`: the corridor of a width), and gives
    /// `check` every point once, a stretch at a time in the cloud's order,
    /// the survey file's coded points after them. Where the cloud has no
    /// points within `width` is looked for too ([`RunPoints::gaps`]).
    /// An error (also of `check`): not every point was given.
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
    ) -> Result<(), String> {
        let mut hand = |(points, squares): (PackedPoints, Squares)| {
            let go = || match stop.cancel.is_cancelled() {
                true => Err("stopped".to_owned()),
                false => Ok(()),
            };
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
            let (points, rest) = read?;
            checked?;
            (self.lidar, self.read) = (Some(points), Some(far));
            last = rest;
        }
        let (mut points, mut squares) = last.unwrap_or_default();
        for p in &self.coded {
            squares.add(p.0[0], p.0[1]);
            points.push(*p);
        }
        if points.len() == 0 {
            return Ok(());
        }
        hand((points, squares))
    }

    /// Reads the points in `area` and gives them on a stretch at a time;
    /// how many, and the last ones, less than a stretch. Where nobody takes
    /// them any more (a stretch could not be checked) the others are let go.
    #[allow(clippy::type_complexity)]
    fn read_in_stretches(
        &self,
        spec: &str,
        area: &Corridor,
        stop: &ReadLimit,
        give: &std::sync::mpsc::SyncSender<(PackedPoints, Squares)>,
    ) -> Result<(u64, Option<(PackedPoints, Squares)>), String> {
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
    /// its points for [`RunPoints::feed`] where they are at most [`HELD`];
    /// more are counted only, and then read again along each section
    /// ([`RunPoints::beside`]).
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
            if held.len() == 0 {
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
                        if points.len() == 0 {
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
