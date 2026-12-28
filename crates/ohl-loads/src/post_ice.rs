// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Where a fixed post's **own ice relieves its base** (2026-12-26). The ice
//! on a post is taken as heavy as it can be (`ohl_line::insulator_ice`).
//! Where the wires pull the post up, or bend a level post upwards, that
//! weight works against them: with less ice the structure carries more there.
//! The structure loads hold one load per point, so it is said, with the
//! values, and not computed a second time.

use std::collections::BTreeMap;

use ohl_line::{Line, Point};
use ohl_weather::WeatherCase;

use crate::{AttachmentLoad, LoadCase};

/// A value at a post's base: with the post's ice as the loads have it, and
/// the largest with less of it.
type Pair = [f64; 2];

/// A post whose base carries more with less ice on the post.
#[derive(Debug, Clone, Default)]
struct Relief {
    /// The pull up, N (below 0: down).
    up: Option<Pair>,
    /// The horizontal force, N.
    across: Option<Pair>,
    /// The moment, N·m.
    moment: Option<Pair>,
}

/// The posts of a case whose own ice relieves their bases, by structure and
/// post; the worst over the case's solves.
#[derive(Debug, Clone, Default)]
pub(crate) struct Relieved(BTreeMap<(String, String), Relief>);

/// The larger of two pairs, by its value with less ice.
fn worse(into: &mut Option<Pair>, from: Option<Pair>) {
    if let Some(b) = from
        && into.is_none_or(|a| b[1] > a[1])
    {
        *into = Some(b);
    }
}

fn size(v: Point) -> f64 {
    v.iter().map(|x| x * x).sum::<f64>().sqrt()
}

pub(crate) fn cross(a: Point, b: Point) -> Point {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

impl Relieved {
    /// The posts of `line` in one solve of `case` (its wires' weather `w`),
    /// from the loads at the structures' points. Factored, as the
    /// structures' checks take them.
    ///
    /// The ice left is anything between none and all of it, its weight and
    /// the wind on it each for itself: the forces grow in proportion to
    /// both, so the largest of each value is at one of the four ends.
    pub(crate) fn add<'a>(
        &mut self,
        line: &Line,
        w: &WeatherCase,
        case: &LoadCase,
        loads: impl Iterator<Item = &'a AttachmentLoad> + Clone,
    ) {
        if !w.has_ice() {
            return;
        }
        let factors = [case.transverse, case.longitudinal, case.vertical];
        for structure in &line.structures {
            // The ice on its posts, by the point they stand on: what its
            // weight and the wind on it add there (force, moment).
            let mut ice: BTreeMap<&str, [(Point, Point); 2]> = BTreeMap::new();
            for post in &structure.strings {
                let Some(bare) = ohl_line::post::own_load_without_ice(line, structure, post, w)
                else {
                    continue;
                };
                let (Some((middle, iced)), Some(base)) = (
                    ohl_line::post::own_load(line, structure, post, w),
                    structure.point(&post.top),
                ) else {
                    continue;
                };
                let axes = |v| ohl_line::links::to_structure_axes(structure.orientation_deg, v);
                let lever = axes([0, 1, 2].map(|k| middle[k] - base.position[k]));
                let more = axes([0, 1, 2].map(|k| iced[k] - bare[k]));
                let of = ice.entry(&post.top).or_default();
                for (part, f) in of.iter_mut().zip([
                    [0.0, 0.0, more[2] * factors[2]],
                    [more[0] * factors[0], more[1] * factors[1], 0.0],
                ]) {
                    let m = cross(lever, f);
                    for k in 0..3 {
                        part.0[k] += f[k];
                        part.1[k] += m[k];
                    }
                }
            }
            for (base, parts) in ice {
                // All that acts on that point (right, ahead, up).
                let (mut force, mut moment) = ([0.0; 3], [0.0; 3]);
                let there = loads.clone();
                for l in there.filter(|l| l.structure == structure.id && l.point == base) {
                    let f = [l.factored[0], l.factored[1], -l.factored[2]];
                    let m = crate::capacity::lever_moment(l);
                    for k in 0..3 {
                        force[k] += f[k];
                        moment[k] += m[k];
                    }
                }
                let relief = relief(force, moment, &parts);
                if relief.up.or(relief.across).or(relief.moment).is_none() {
                    continue;
                }
                let posts = (structure.strings.iter())
                    .filter(|x| x.post && x.top == base && x.ice_diameter.is_some());
                for post in posts {
                    let key = (structure.id.clone(), post.label.clone());
                    self.put(key, &relief);
                }
            }
        }
    }

    fn put(&mut self, key: (String, String), relief: &Relief) {
        let e = self.0.entry(key).or_default();
        worse(&mut e.up, relief.up);
        worse(&mut e.across, relief.across);
        worse(&mut e.moment, relief.moment);
    }

    /// Those of another solve too.
    pub(crate) fn merge(&mut self, other: Relieved) {
        for (key, r) in other.0 {
            self.put(key, &r);
        }
    }

    /// Only those on the structures `keep` holds for.
    pub(crate) fn retain(&mut self, keep: impl Fn(&str) -> bool) {
        self.0.retain(|(structure, _), _| keep(structure));
    }

    /// In words (none: no post's ice relieves its base).
    pub(crate) fn note(&self) -> Option<String> {
        let mut posts: Vec<String> = (self.0.iter().take(10))
            .map(|((structure, post), r)| {
                let direction = |up: f64| if up > 0.0 { "up" } else { "down" };
                let values: Vec<String> = [
                    r.up.map(|[with, less]| {
                        format!("{:.0} N {}, {less:.0} N up", with.abs(), direction(with))
                    }),
                    r.across
                        .map(|[with, less]| format!("{with:.0} N across, {less:.0} N")),
                    r.moment
                        .map(|[with, less]| format!("{with:.0} N·m, {less:.0} N·m")),
                ]
                .into_iter()
                .flatten()
                .collect();
                format!("{post} on {structure} ({})", values.join("; "))
            })
            .collect();
        if self.0.len() > posts.len() {
            posts.push(format!("and {} more", self.0.len() - posts.len()));
        }
        (!posts.is_empty()).then(|| {
            format!(
                "NOT ON THE SAFE SIDE for the structure at the base of these fixed post \
                 insulators in this case: their own ice is taken as heavy as it can be, and here \
                 it works against the wires' pull, so with less ice on the post its base carries \
                 more than these loads have. Compute the case once more without the posts' ice \
                 diameter and take the worse. At the base with the ice, and the most with less \
                 of it (factored): {}",
                posts.join(", ")
            )
        })
    }
}

/// What a base carries more of with less of the ice `parts` (its weight's,
/// its wind's force and moment) than with all of it (`force`, `moment`).
fn relief(force: Point, moment: Point, parts: &[(Point, Point); 2]) -> Relief {
    let less = |of: Point, ice: [Point; 2], [weight, wind]: [bool; 2]| {
        [0, 1, 2].map(|k| {
            of[k] - if weight { ice[0][k] } else { 0.0 } - if wind { ice[1][k] } else { 0.0 }
        })
    };
    let ends = [[true, false], [false, true], [true, true]];
    let largest = |of: Point, ice: [Point; 2], value: &dyn Fn(Point) -> f64| -> Option<Pair> {
        let with = value(of);
        let most = (ends.iter().map(|e| value(less(of, ice, *e)))).fold(f64::MIN, f64::max);
        // (More than the sums' rounding.)
        let rounding = 1e-9 * (size(of) + size(ice[0]) + size(ice[1]));
        (most > with + rounding).then_some([with, most])
    };
    let forces = [parts[0].0, parts[1].0];
    Relief {
        // Less ice always pulls less down: only where that is a pull up.
        up: largest(force, forces, &|f| f[2]).filter(|[_, most]| *most > 1e-6),
        across: largest(force, forces, &|f| f[0].hypot(f[1])),
        moment: largest(moment, [parts[0].1, parts[1].1], &size),
    }
}
