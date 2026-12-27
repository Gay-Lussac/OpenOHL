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

use std::time::Instant;

use ohl_clearance::{Rule, Target, WiresChecked};
use ohl_core::budget::{Budget, CancelToken};
use ohl_lidar::Corridor;
use ohl_pointcloud::{Gaps, ReadProgress};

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

/// The points of a run: every position is checked against them. The point
/// cloud is read once the wires are solved, as far as the rules look from
/// them where they swing ([`RunPoints::read_to`]).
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
    /// The LiDAR points, and how many were read.
    points: PackedPoints,
    lidar: Option<u64>,
    /// The coded points of the survey file.
    coded: Vec<Point>,
}

/// What a reading of the points stops at: the time limit of `count` points
/// ([`ohl_clearance::zone::time_limit`]) or Stop.
pub(crate) struct ReadLimit<'a> {
    pub count: u64,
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
            points: PackedPoints::default(),
            lidar: None,
            coded: coded(survey, wanted),
        }
    }

    /// Whether a point cloud is read for the rules.
    pub fn reads_cloud(&self) -> bool {
        self.cloud.is_some() && !self.wanted.is_empty()
    }

    /// Reads the point cloud within `width` m of the spans' chords (how far
    /// the rules look, [`ohl_clearance::reach::read_width`]), the model's
    /// corridor at least: `along` the corridor of a width. Nothing where it
    /// was read as far. Where it has no points within `width` is looked for
    /// too ([`RunPoints::gaps`]).
    ///
    /// Expected cost: about a second per 10⁷ points decoded, seldom twice;
    /// the look for places without points about a tenth of it.
    pub fn read_to(
        &mut self,
        width: f64,
        along: impl Fn(f64) -> Corridor,
        stop: &ReadLimit,
    ) -> Result<(), String> {
        let Some(spec) = self.cloud.filter(|_| self.reads_cloud()) else {
            return Ok(());
        };
        if self.gaps.as_ref().is_none_or(|(looked, _)| width > *looked) {
            let budget = Budget::new()
                .time_limit(ohl_clearance::zone::time_limit(stop.count))
                .cancel_token(stop.cancel.clone());
            let found =
                ohl_pointcloud::open_source(spec)?.gaps(&along(width), &self.noise, &budget)?;
            self.gaps = Some((width, found));
        }
        let farther = ohl_clearance::reach::read_again(width, self.read.unwrap_or(self.corridor));
        let Some(width) = farther.or(self.read.is_none().then_some(self.corridor)) else {
            return Ok(());
        };
        let limit = ohl_clearance::zone::time_limit(stop.count);
        let started = Instant::now();
        // (Those read less far are let go first: read again, all of them.)
        self.points = PackedPoints::default();
        (self.lidar, self.read) = (None, None);
        let mut points = PackedPoints::default();
        if let Some(p) = stop.progress {
            // Each read counts from nothing.
            for a in [&p.total, &p.done, &p.visited] {
                a.store(0, std::sync::atomic::Ordering::Relaxed);
            }
        }
        let read = ohl_pointcloud::open_source(spec).and_then(|source| {
            points = PackedPoints::new(source.grid());
            source.visit_with(
                Some(&along(width)),
                Some(self.wanted),
                &Budget::new()
                    .time_limit(limit)
                    .cancel_token(stop.cancel.clone()),
                stop.progress,
                &mut |x, y, z, c| points.push(([x, y, z], c)),
            )
        });
        let stats = read.map_err(|e| {
            if !stop.cancel.is_cancelled() && started.elapsed() >= limit {
                format!(
                    "{e} — the time limit of {} was reached: fewer rules, routes or sections \
                     make the check faster",
                    ohl_clearance::zone::time_limit_text(stop.count)
                )
            } else {
                e
            }
        })?;
        self.points = points;
        self.lidar = Some(stats.points_visited);
        self.read = Some(width);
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

    /// Gives `visit` the points of the classes asked for.
    pub fn feed(&self, classes: &[u8], visit: &mut dyn FnMut(f64, f64, f64, u8)) {
        self.points.feed(classes, visit);
        feed(&self.coded, classes, visit);
    }
}
