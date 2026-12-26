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

use ohl_clearance::{Rule, Target};
use ohl_core::budget::Budget;
use ohl_lidar::Corridor;
use ohl_pointcloud::ReadProgress;

use crate::model::Survey;

/// A point and its class.
pub(crate) type Point = ([f64; 3], u8);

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

/// The points of a run, read once: every position is checked against them.
pub(crate) struct RunPoints {
    /// The LiDAR points, then the coded ones.
    points: Vec<Point>,
    /// The LiDAR points read (none: no point cloud, or no class asked for).
    lidar: Option<u64>,
    /// How many of them are coded points of the survey file.
    coded: usize,
    /// There is a point cloud.
    cloud: bool,
}

impl RunPoints {
    /// Reads the points of the classes `wanted`: the point cloud's within
    /// `corridor`, the survey file's all.
    pub fn read(
        cloud: Option<&str>,
        survey: Option<&Survey>,
        wanted: &[u8],
        corridor: impl FnOnce() -> Corridor,
        budget: &Budget,
        progress: Option<&ReadProgress>,
    ) -> Result<Self, String> {
        let mut points: Vec<Point> = Vec::new();
        let mut lidar = None;
        if let Some(spec) = cloud.filter(|_| !wanted.is_empty()) {
            let source = ohl_pointcloud::open_source(spec)?;
            let stats = source.visit_with(
                Some(&corridor()),
                Some(wanted),
                budget,
                progress,
                &mut |x, y, z, c| points.push(([x, y, z], c)),
            )?;
            lidar = Some(stats.points_visited);
        }
        let coded = coded(survey, wanted);
        let n = coded.len();
        points.extend(coded);
        Ok(Self {
            points,
            lidar,
            coded: n,
            cloud: cloud.is_some(),
        })
    }

    /// Whether the point rules have points to check against (none: they
    /// say so).
    pub fn any(&self) -> bool {
        self.cloud || self.coded > 0
    }

    /// How many it has, in notes ([`counted`]).
    pub fn counted(&self) -> Vec<String> {
        counted(self.lidar, self.coded)
    }

    /// Gives `visit` the points of the classes asked for.
    pub fn feed(&self, classes: &[u8], visit: &mut dyn FnMut(f64, f64, f64, u8)) {
        feed(&self.points, classes, visit);
    }
}
