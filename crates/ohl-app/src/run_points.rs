// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! **The points a run checks the wires against**, gathered in one place for
//! the vertical clearances, the clearance zones and the temperature window:
//! the classes its point rules take ([`classes`]), the LiDAR points of the
//! point cloud and the coded points of the survey file ([`of_run`]; read as
//! `ohl line` reads them, [`ohl_io::rule_points`]), and what is said of the
//! points it was not given ([`notes`]). (The clearance zones read the point
//! cloud around the wires themselves, [`ohl_pointcloud::visit_around_with`].)

use ohl_clearance::{Rule, Target, WiresChecked};
use ohl_io::rule_points::{Cloud, STRETCH};
pub(crate) use ohl_io::rule_points::{Point, ReadLimit, RunPoints, counted, feed};

use crate::model::Survey;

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

/// The points of a run of the classes `wanted`: the survey file's all, the
/// point cloud's when read, within `corridor` m of the spans' chords at
/// least; `scheme`: the points' classes.
pub(crate) fn of_run<'a>(
    cloud: Option<&'a str>,
    survey: Option<&Survey>,
    wanted: &'a [u8],
    corridor: f64,
    scheme: &ohl_lidar::ClassScheme,
) -> RunPoints<'a> {
    RunPoints::new(
        cloud.map(Cloud::Spec),
        coded(survey, wanted),
        wanted,
        corridor,
        scheme.codes_with_role("noise"),
        sizes(),
    )
}
