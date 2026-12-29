// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The ground along the axis of each micropile, where it is not the same
//! everywhere: a raked pile ends metres beside the foot, under a surface and
//! in layers that lie otherwise there.
//!
//! At the length s from its head a pile is at x(s) in plan and
//!
//! d(s) = D + s·cos ρ + z_s(x(s)) − z_s(x_foot)
//!
//! below the surface there, D the depth of the pad's underside, ρ the rake and
//! z_s the height of the surface. The layers at x(s) are those a foot there
//! would stand in ([`GroundProfile::under`]).

use std::f64::consts::{FRAC_PI_8, PI};

use ohl_foundation_model::boreholes::Between;
use ohl_foundation_model::ground::GroundProfile;
use ohl_foundation_model::origin::Missing;
use ohl_foundation_model::piles::PileRow;

use crate::beam::Beam;
use crate::column::looked_to;

/// The ground is looked at every so many metres along a raked pile, and at
/// least so often in plan; between two such places every underside is taken
/// straight.
const STEP: f64 = 0.25;
const IN_PLAN: f64 = 0.1;

/// The ground of a structure, as the piles of one foot see it.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Round<'a> {
    pub ground: &'a GroundProfile,
    /// The foot's middle, right of the line and ahead of the structure's, m.
    pub foot: [f64; 2],
    /// The pad's underside below the surface there, m.
    pub depth: f64,
}

/// A place on a pile's axis and the ground straight through it.
struct Place {
    ground: GroundProfile,
    /// How it lies between the boreholes (none: there are none).
    between: Option<Between>,
    /// It below the surface there, m.
    depth: f64,
}

/// Where a pile ends.
pub(crate) struct Toe {
    /// Below the surface there, m.
    pub depth: f64,
    /// How deep the ground was looked at there, m.
    pub looked_to: f64,
    /// How far beside the boreholes that is, m.
    pub beside: f64,
}

impl Place {
    /// How far the underside of layer `k` lies below it, m.
    fn above(&self, k: usize) -> f64 {
        let to = self.ground.layers[k].to;
        to.map_or(f64::INFINITY, |t| t.si() - self.depth)
    }

    /// How deep it is in the ground that counts, m.
    fn deep(&self) -> f64 {
        let top = self.ground.not_counted_to.as_ref();
        self.depth - top.map_or(0.0, |d| d.value.si())
    }

    /// The bond strength from here to `b`, Pa: the mean, with the undersides
    /// straight between the two, in each layer the lower of its values at both.
    fn mean_to(&self, b: &Self) -> Result<f64, Missing> {
        // (The last layer goes on.)
        let last = self.ground.layers.len() - 1;
        let ends = |k: usize| [self.above(k), b.above(k)];
        let deep = [self.deep(), b.deep()];
        let at = |[x, y]: [f64; 2], t: f64| if x == y { x } else { x + t * (y - x) };
        let zero = |[x, y]: [f64; 2]| Some(x / (x - y)).filter(|t| *t > 0.0 && *t < 1.0);
        let mut cuts = vec![0.0, 1.0];
        cuts.extend((0..last).map(ends).chain([deep]).filter_map(zero));
        cuts.sort_by(f64::total_cmp);
        let mut sum = 0.0;
        for w in cuts.windows(2) {
            let (long, mid) = (w[1] - w[0], f64::midpoint(w[0], w[1]));
            // (Out of the ground, or in what does not count, nothing holds.)
            if long < 1e-12 || at(deep, mid) <= 0.0 {
                continue;
            }
            let k = (0..last).find(|k| at(ends(*k), mid) > 0.0).unwrap_or(last);
            sum += long * self.holds(k)?.min(b.holds(k)?);
        }
        Ok(sum)
    }

    /// The bond strength of layer `k`, Pa.
    fn holds(&self, k: usize) -> Result<f64, Missing> {
        let of = self.ground.layers[k].bond_strength.as_ref();
        of.map(|b| b.value.si()).ok_or_else(|| Missing {
            what: "bond strength on a micropile".into(),
            of: self.ground.layer_name(k),
        })
    }

    /// The same in the one layer it is in.
    fn here(&self) -> Result<f64, Missing> {
        if self.deep() <= 0.0 {
            return Ok(0.0);
        }
        let last = self.ground.layers.len() - 1;
        self.holds((0..last).find(|k| self.above(*k) > 0.0).unwrap_or(last))
    }
}

impl Round<'_> {
    /// Whether a pile beside the foot's middle can stand in other ground than
    /// one below it.
    pub fn differs(ground: &GroundProfile) -> bool {
        ground.lies_uneven() || ground.slope.as_ref().is_some_and(|s| s.value.si() > 0.0)
    }

    /// The ways the surface can fall to: none where that is known, or it does
    /// not fall; else 16 all round.
    fn ways(&self) -> Vec<Option<f64>> {
        let steep = self.ground.slope.as_ref().map_or(0.0, |s| s.value.si());
        match self.ground.surface_at(self.foot) {
            None if steep > 0.0 => (0..16).map(|k| Some(FRAC_PI_8 * f64::from(k))).collect(),
            _ => vec![None],
        }
    }

    /// The place `aside` of the foot's middle (right, ahead) and `down` below
    /// the pad's underside, the surface falling to `way`.
    fn place(&self, aside: [f64; 2], down: f64, way: Option<f64>) -> Result<Place, Missing> {
        let at = [0, 1].map(|i| self.foot[i] + aside[i]);
        let rises = match way {
            Some(way) => {
                let steep = self
                    .ground
                    .slope
                    .as_ref()
                    .map_or(0.0, |s| s.value.si().tan());
                let (right, ahead) = way.sin_cos();
                -steep * (aside[0] * right + aside[1] * ahead)
            }
            // (Boreholes without heights: only the depths count.)
            None => (self.ground.surface_at(at))
                .zip(self.ground.surface_at(self.foot))
                .map_or(0.0, |(a, b)| a - b),
        };
        let (ground, between) = self.ground.under_of(at).map_err(|what| Missing {
            what,
            of: "the ground along a micropile".into(),
        })?;
        Ok(Place {
            ground,
            between,
            depth: self.depth + down + rises,
        })
    }

    /// What the ground holds on a pile of `row` along its axis, N; `head`: from
    /// the pad's middle, m, `axis`: the way it goes, right, ahead and down.
    pub fn bond(&self, row: &PileRow, head: [f64; 2], axis: [f64; 3]) -> Result<f64, Missing> {
        let (long, bonded) = (row.length.si(), row.bond_length.si());
        let leans = axis[0].hypot(axis[1]);
        let parts = if leans > 1e-9 {
            (bonded / STEP).max(bonded * leans / IN_PLAN).ceil()
        } else {
            1.0
        };
        let part = bonded / parts;
        let holes = leans > 1e-9 && !self.ground.boreholes.is_empty();
        let mut least = f64::INFINITY;
        for way in self.ways() {
            let place = |k: f64| {
                let s = long - bonded + k * part;
                self.place([0, 1].map(|i| head[i] + s * axis[i]), s * axis[2], way)
            };
            let (mut from, mut sum, mut k) = (place(0.0)?, 0.0, 0.0);
            while k < parts {
                k += 1.0;
                let to = place(k)?;
                let mut mean = from.mean_to(&to)?;
                if holes {
                    // (Between boreholes another layer can be the weaker one
                    // from one place to the next.)
                    mean = mean.min(from.here()?).min(to.here()?);
                }
                sum += part * mean;
                from = to;
            }
            least = least.min(sum);
        }
        Ok(PI * row.diameter.si() * least)
    }

    /// A pile of `row` as a beam in the ground along its axis, for each way the
    /// surface can fall to. `there`: from so many to so many m along it in ground
    /// that is everywhere as at one place, the underside so many m deep in it.
    /// Between two places the softer and weaker of both.
    pub fn beams(
        &self,
        row: &PileRow,
        head: [f64; 2],
        axis: [f64; 3],
        there: impl Fn(&GroundProfile, f64, [f64; 2]) -> Result<Beam, Missing>,
    ) -> Result<Vec<(Option<f64>, Beam)>, Missing> {
        let long = row.length.si();
        let leans = axis[0].hypot(axis[1]);
        let place = |s: f64, way| {
            let place = self.place([0, 1].map(|i| head[i] + s * axis[i]), s * axis[2], way)?;
            Ok::<_, Missing>((place.depth - s * axis[2], place.ground))
        };
        let of = |way| {
            let mut from = place(0.0, way)?;
            if leans <= 1e-9 {
                return Ok((way, there(&from.1, from.0, [0.0, long])?));
            }
            let parts = (long / STEP).max(long * leans / IN_PLAN).ceil();
            let (mut stretches, mut k) = (Vec::new(), 0.0);
            while k < parts {
                let ends = [k, k + 1.0].map(|k| long * k / parts);
                let to = place(ends[1], way)?;
                let [a, b] = [&from, &to].map(|(deep, ground)| there(ground, *deep, ends));
                stretches.extend(a?.weaker(&b?, ends));
                (from, k) = (to, k + 1.0);
            }
            let down = 0.0;
            Ok((way, Beam { stretches, down }))
        };
        self.ways().into_iter().map(of).collect()
    }

    /// Where a pile of `row` ends, at the deepest it can.
    pub fn toe(&self, row: &PileRow, head: [f64; 2], axis: [f64; 3]) -> Option<Toe> {
        let s = row.length.si();
        let at = |way| self.place([0, 1].map(|i| head[i] + s * axis[i]), s * axis[2], way);
        (self.ways().into_iter().filter_map(|way| at(way).ok()))
            .max_by(|a, b| a.depth.total_cmp(&b.depth))
            .map(|p| Toe {
                depth: p.depth,
                looked_to: looked_to(&p.ground, p.between.as_ref()),
                beside: p.between.map_or(0.0, |b| b.beside),
            })
    }
}
