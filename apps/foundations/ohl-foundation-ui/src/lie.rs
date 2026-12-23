// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! How the ground lies under a structure's feet, for the drawings: the
//! heights of its planes in the structure's own coordinates.

use std::borrow::Cow;

use ohl_foundation_calc::column::stand_higher;
use ohl_foundation_model::bodies::{Body, Part, Shape};
use ohl_foundation_model::boreholes::Borehole;
use ohl_foundation_model::foundation::FoundationType;
use ohl_foundation_model::ground::{GroundProfile, Plane};

/// The lowest of `feet`.
pub(crate) fn lowest(feet: &[[f64; 3]]) -> usize {
    let z = |k: &usize| feet[*k][2];
    (0..feet.len())
        .min_by(|a, b| z(a).total_cmp(&z(b)))
        .unwrap_or(0)
}

/// The ground at its height.
pub(crate) struct Lie<'a> {
    ground: Option<&'a GroundProfile>,
    /// The surface in the structure's middle, m.
    middle: f64,
    /// How much more each foot stands above its surface than given, m.
    higher: Vec<f64>,
}

impl<'a> Lie<'a> {
    /// `ground` under `feet` of a foundation standing `above` m out of it.
    /// Where the surface does not slope, or not said where to, it is drawn
    /// level at the foot `at`.
    pub fn new(
        ground: Option<&'a GroundProfile>,
        foundation: Option<&FoundationType>,
        feet: &[[f64; 3]],
        at: usize,
    ) -> Self {
        let above = foundation.map_or(0.0, FoundationType::above_ground);
        let rises = |[x, y, _]: [f64; 3]| Some(ground?.surface_at([x, y]).unwrap_or(0.0));
        let slopes = (feet.iter()).any(|f| rises(*f).is_some_and(|z| z.abs() > 0.0));
        let level = feet.get(at).copied().unwrap_or_default();
        let middle = if slopes {
            (feet.iter())
                .map(|f| f[2] - rises(*f).unwrap_or(0.0))
                .fold(f64::INFINITY, f64::min)
        } else {
            level[2] - rises(level).unwrap_or(0.0)
        };
        let tied = foundation.is_some_and(|f| f.frame.is_some() || f.slab.is_some());
        let higher = match ground.filter(|_| !tied) {
            Some(g) => stand_higher(g, feet),
            None => vec![0.0; feet.len()],
        };
        Self {
            ground,
            middle: middle - above,
            higher,
        }
    }

    /// The height of `plane` at `at` in plan, m; none: there is none.
    pub fn height_of(&self, plane: Plane, at: [f64; 2]) -> Option<f64> {
        let Some(g) = self.ground else {
            return (plane == Plane::Surface).then_some(self.middle);
        };
        // (Not known where it falls to: level.)
        let level = match plane {
            Plane::Surface => Some(0.0),
            Plane::Underside(k) => g.layers.get(k).and_then(|l| l.to).map(|t| -t.si()),
            Plane::Water => {
                let w = g.water.as_ref();
                w.and_then(|w| w.depth.as_ref()).map(|d| -d.value.si())
            }
        };
        Some(self.middle + g.height_of(plane, at).or(level)?)
    }

    /// The surface at `at`, m.
    pub fn surface(&self, at: [f64; 2]) -> f64 {
        self.height_of(Plane::Surface, at).unwrap_or(self.middle)
    }

    /// The ground straight down at `at` (as given where that is not known;
    /// none: no ground).
    pub fn under(&self, at: [f64; 2]) -> Option<Cow<'a, GroundProfile>> {
        let g = self.ground?;
        Some(g.under(at).map_or(Cow::Borrowed(g), Cow::Owned))
    }

    /// The boreholes and where they are in plan (none: not known, or none).
    pub fn boreholes(&self) -> impl Iterator<Item = ([f64; 2], &'a Borehole)> {
        let g = self.ground;
        let at = g.and_then(GroundProfile::boreholes_at).unwrap_or_default();
        at.into_iter().zip(g.map_or(&[][..], |g| &g.boreholes))
    }

    /// The bodies of `foundation` under `feet`, each as deep below its own
    /// surface as given, and up to its foot.
    pub fn bodies(
        &self,
        foundation: &FoundationType,
        feet: &[[f64; 3]],
        pole: Option<f64>,
    ) -> Vec<Body> {
        if self.higher.iter().all(|h| *h == 0.0) {
            return foundation.bodies(feet, pole);
        }
        let lower: Vec<[f64; 3]> = (feet.iter().zip(&self.higher))
            .map(|([x, y, z], h)| [*x, *y, z - h])
            .collect();
        let mut out = foundation.bodies(&lower, pole);
        for b in &mut out {
            let more = b.foot.and_then(|k| self.higher.get(k)).copied();
            let more = more.filter(|_| b.part == Part::Chimney).unwrap_or(0.0);
            match &mut b.shape {
                Shape::Box { max, .. } => max[2] += more,
                Shape::Round { from, to, .. } => {
                    let top = if from[2] > to[2] { from } else { to };
                    top[2] += more;
                }
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A surface falling 1 in 10 to the right under two feet at one height,
    /// 6 m apart: 0.6 m between them. The one on the left stands as given.
    #[test]
    fn a_foot_down_the_slope_has_the_longer_chimney() {
        let text = |slope: f64, more: &str| {
            format!(
                "id = \"G\"\norigin = \"report\"\nslope = \"{} deg\"\n{more}\n[water]\ndepth = \
                 \"1 m\"\nslope = \"0 deg\"\n[[layer]]\nname = \"a\"\nto = \"2 m\"\n[[layer]]\nname = \
                 \"b\"\n",
                slope.atan().to_degrees()
            )
        };
        let right = "slope_direction = \"90 deg\"";
        let g = GroundProfile::parse(&text(0.1, right)).unwrap();
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../../examples/foundations/pad-footing.ohlfo");
        let f = FoundationType::parse(&std::fs::read_to_string(path).unwrap()).unwrap();
        let (feet, above) = ([[-3.0, 0.0, 0.0], [3.0, 0.0, 0.0]], f.above_ground());
        let lie = Lie::new(Some(&g), Some(&f), &feet, 1);
        let near = |a: f64, b: f64| assert!((a - b).abs() < 1e-9, "{a} {b}");
        near(lie.surface([-3.0, 0.0]), -above);
        near(lie.surface([3.0, 0.0]), -above - 0.6);
        // The water is level, 1 m below the middle: there the surface lies
        // 0.3 m below that on the left.
        near(
            lie.height_of(Plane::Water, [3.0, 0.0]).unwrap(),
            -above - 1.3,
        );
        let ends = |k: usize, part: Part| {
            let bodies = lie.bodies(&f, &feet, None);
            let b = bodies.iter().find(|b| b.foot == Some(k) && b.part == part);
            let Shape::Box { min, max } = b.unwrap().shape else {
                panic!("round");
            };
            [min[2], max[2]]
        };
        let (left, down) = (ends(0, Part::Chimney), ends(1, Part::Chimney));
        near(left[1], 0.0);
        near(down[1], 0.0);
        near(left[0] - down[0], 0.6);
        near(ends(0, Part::Pad)[0] - ends(1, Part::Pad)[0], 0.6);
        // Not said where it falls to: level at the foot looked at.
        let g = GroundProfile::parse(&text(0.0, "")).unwrap();
        let lie = Lie::new(Some(&g), Some(&f), &feet, 1);
        near(lie.surface([-3.0, 0.0]), -above);
        assert_eq!(lie.bodies(&f, &feet, None), f.bodies(&feet, None));
    }
}
