// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The foundation in its ground as the methods take it: the part of the
//! depth counted on, the width, the layers it stands in with the lowest of
//! their values.

use std::f64::consts::PI;

use ohl_core::units::{Length, STANDARD_GRAVITY};
use ohl_foundation_model::foundation::{Contact, Fill, FoundationType};
use ohl_foundation_model::ground::{GroundProfile, Layer};
use ohl_foundation_model::loads::{Foot, FootLoad};
use ohl_foundation_model::origin::Missing;
use ohl_foundation_model::piles::PileRow;
use ohl_foundation_model::units::WATER;

use crate::beam::{Beam, Stretch};
use crate::bearing::Ground;
use crate::broms;
use crate::downhill::{self, Falls};
use crate::footings;
use crate::movement::HalfSpace;
use crate::pile_axis::Round;
use crate::result::Demand;
use crate::springs::Side;
use crate::uplift::Part;

/// Sides of the polygon a round base is calculated as: inscribed, 0.2 % of
/// its area less, the safe side.
const ROUND: u32 = 60;

/// The foundation in its ground.
#[derive(Debug, Clone)]
pub struct Site<'a> {
    foundation: &'a FoundationType,
    pub(crate) ground: &'a GroundProfile,
    /// Depth of the surface counted on, below the real one, m.
    pub top: f64,
    /// Depth below it, m.
    pub depth: f64,
    /// The smallest width, m.
    pub width: f64,
    /// Its extents right of the line and along it, m.
    pub plan: [f64; 2],
    /// Round in plan.
    pub round: bool,
    /// A pole set in the ground itself.
    pub embedded: bool,
    /// Which of the structure's feet it carries.
    pub index: usize,
    /// The smallest distance in plan from its pad to another foot's, m
    /// (none: there is no other).
    pub clear: Option<f64>,
    /// The way out from the middle of the structure, right of the line and
    /// along it: ± 1 (a foot on an axis: 1).
    outwards: [f64; 2],
    /// The foot above the real surface, m.
    pub foot: f64,
    /// The groundwater below the real surface, m.
    pub water: Option<f64>,
    /// What the sides of a block stand against, where that is not said to
    /// be the ground itself.
    pub contact: Option<String>,
    /// A pole's bending stiffness at its ground line, from the loads, N·m².
    head_stiffness: Option<f64>,
    /// What was taken, in words.
    pub notes: Vec<String>,
    /// The same footing or block with the groundwater down at its underside
    /// (none: it never stands higher, or this is a pole).
    pub low: Option<Box<Self>>,
    /// The same footing with the groundwater at levels in between, from high
    /// to low (of a frame alone, where it stands as high under every foot).
    pub(crate) levels: Vec<Self>,
    /// Half the weight of the beams that meet in it, with the ground on
    /// them, N: of what hangs free, and of what lies on the ground.
    pub hangs: f64,
    /// The second.
    pub lies: f64,
    /// What of the pad's perimeter those beams take, m.
    pub tied: f64,
    /// Per row of its piles what the ground holds on each along its axis, N
    /// (none: the ground is the same beside the foot as below it).
    pub(crate) along: Option<Vec<Vec<Result<f64, Missing>>>>,
    /// The structure's ground and where the foot is in it, m (none: that is
    /// the same beside the foot as below it, or it has no piles).
    pub(crate) whole: Option<(&'a GroundProfile, [f64; 3])>,
}

/// The ground under a base.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Under {
    /// Weight per volume, N/m³.
    pub weight: f64,
    /// Effective vertical stress beside the base, Pa.
    pub stress: f64,
    /// Friction angle φ', rad.
    pub friction_angle: Option<f64>,
    /// Cohesion c', Pa (not given: 0).
    pub cohesion: f64,
    /// Undrained shear strength, Pa.
    pub undrained: Option<f64>,
    /// The base's width, m.
    width: f64,
    /// The ground falls away beside it.
    falls: Option<Falls>,
}

impl Under {
    /// It with a cohesion (Pa) and a friction angle (rad), and the slope that
    /// counts; the error says that no method reaches.
    pub fn ground(&self, cohesion: f64, friction_angle: f64) -> Result<Ground, Missing> {
        let slope = (self.falls)
            .map_or(Ok(0.0), |f| f.under(self.width, friction_angle))
            .map_err(|what| Missing {
                what,
                of: "the ground under the base".into(),
            })?;
        Ok(Ground {
            weight: self.weight,
            stress: self.stress,
            cohesion,
            friction_angle,
            slope,
        })
    }

    /// The drained and the undrained strength, each where it is given.
    pub fn strengths(&self) -> Result<[Option<Ground>; 2], Missing> {
        Ok([
            (self.friction_angle.map(|a| self.ground(self.cohesion, a))).transpose()?,
            (self.undrained.map(|c| self.ground(c, 0.0))).transpose()?,
        ])
    }
}

/// The ground beside a pad, pushed by it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Beside {
    /// The whole passive force on the pad's smaller side, N.
    pub whole: f64,
    /// Where it acts, above the underside, m.
    pub arm: f64,
    /// From the depth the ground may be dug away to down to the underside,
    /// m.
    pub height: f64,
    /// That depth, below the real surface, m.
    pub gone: f64,
}

/// A part of the ground under a pad, one layer, either above or below the
/// water.
#[derive(Debug, Clone, PartialEq)]
pub struct Below {
    /// Its top and underside below the pad's underside, m.
    pub from: f64,
    /// Its underside.
    pub to: f64,
    /// Effective weight per volume, N/m³.
    pub weight: f64,
    /// Whether the layer has a friction angle.
    pub friction: bool,
    /// Its undrained shear strength, Pa.
    pub undrained: Option<f64>,
}

/// The lower of what a layer carries as sand and as clay, at two ends: of
/// two straight lines the lower at either end is not above the lower in
/// between.
fn lower(sand: Option<[f64; 2]>, clay: Option<[f64; 2]>) -> Option<[f64; 2]> {
    match (sand, clay) {
        (Some(a), Some(b)) => Some([a[0].min(b[0]), a[1].min(b[1])]),
        (a, b) => a.or(b),
    }
}

/// The value at `z` of the line through `points` that holds at `mid`: the
/// first value above the first point, the last below the last.
fn line_through(points: &[(f64, f64)], mid: f64, z: f64) -> f64 {
    let next = points.partition_point(|p| p.0 <= mid);
    match (next.checked_sub(1).map(|k| points[k]), points.get(next)) {
        (Some((a, va)), Some(&(b, vb))) => va + (z - a) / (b - a) * (vb - va),
        (Some((_, v)), None) | (None, Some(&(_, v))) => v,
        (None, None) => 0.0,
    }
}

/// Depths in order, those closer than a micrometre as one: 1.5 × 0.8 m is
/// not quite 1.2 m, and a part that thin breaks the arithmetic.
fn in_order(cuts: &mut Vec<f64>) {
    cuts.sort_by(f64::total_cmp);
    cuts.dedup_by(|a, b| *a - *b < 1e-6);
}

impl<'a> Site<'a> {
    /// The foundation under `foot` in the ground; the error says what
    /// cannot be calculated here.
    pub fn new(
        foundation: &'a FoundationType,
        ground: &'a GroundProfile,
        foot: &Foot,
    ) -> Result<Self, String> {
        let mut notes = Vec::new();
        let (plan, round, embedded, above) = if let Some(e) = &foundation.embedded {
            let pole = match (e.diameter, foot.diameter) {
                (Some(d), _) => d.si(),
                (None, Some(d)) => {
                    notes.push(format!(
                        "the pole's diameter in the ground taken as at the ground line, {d:.3} m"
                    ));
                    d
                }
                (None, None) => {
                    return Err(format!(
                        "foundation {}: no diameter given, and none with the loads",
                        foundation.id
                    ));
                }
            };
            let hole = e.hole_diameter.map(Length::si).unwrap_or(pole);
            if hole < pole {
                return Err(format!(
                    "foundation {}: the hole, {hole:.3} m, is narrower than the pole, {pole:.3} m",
                    foundation.id
                ));
            }
            let d = if e.fill == Some(Fill::Concrete) {
                notes.push(format!(
                    "the concrete in the hole counts: width {hole:.3} m, the hole's diameter"
                ));
                hole
            } else {
                if hole > pole {
                    notes.push(format!(
                        "NOT ON THE SAFE SIDE: the hole's fill ({}) is taken as strong as the \
                         ground around it, and the pole's own diameter counts; a loosely filled \
                         hole gives way before the ground does; safe with a fill tamped to at \
                         least the ground's strength, or with the fill's own values given for \
                         the ground",
                        match e.fill {
                            Some(Fill::Excavated) => "the ground dug out",
                            Some(Fill::Gravel) => "gravel",
                            _ => "not given",
                        }
                    ));
                }
                pole
            };
            ([d, d], true, true, 0.0)
        } else if let Some(b) = &foundation.block {
            let (plan, round) = match (b.length, b.width, b.diameter) {
                // Length along the line (y), width across it (x).
                (Some(l), Some(w), _) => ([w.si(), l.si()], false),
                (_, _, Some(d)) => ([d.si(); 2], true),
                _ => return Err(format!("foundation {}: no plan", foundation.id)),
            };
            (plan, round, false, b.above_ground.si())
        } else if let Some(f) = &foundation.footing {
            let plan = [f.width.si(), f.length.si()];
            (plan, false, false, f.above_ground.si())
        } else {
            return Err(format!("foundation {}: no shape", foundation.id));
        };
        let pit = (foundation.footing.as_ref())
            .filter(|f| f.fill.is_none())
            .map(|f| {
                let how = match f.contact {
                    Some(Contact::CastAgainstGround) => {
                        "the pad is cast against the ground, but the pit above it is filled again"
                    }
                    Some(Contact::Backfilled) => "the pit is filled again",
                    None => {
                        "it is not given what the pad stands against (page Measures, *Its sides \
                         stand against*: `contact`), and the pit is filled again"
                    }
                };
                format!(
                    "NOT ON THE SAFE SIDE: {how}, and the fill's own weight and friction angle are \
                     not given (page Measures, *Fill of the pit*: `[footing.fill]`); the ground's \
                     are taken, and a fill is lighter and looser: it holds less against a pull; \
                     safe once the fill's values are given"
                )
            });
        let contact = foundation.block.as_ref().and_then(|b| match b.contact {
            Some(Contact::CastAgainstGround) => None,
            Some(Contact::Backfilled) => Some(
                "NOT ON THE SAFE SIDE: the pit beside the block is filled again, and the sides \
                 are calculated with the values of the ground; the fill is looser, the block \
                 rotates more and holds less; safe with the fill's own values given for the \
                 ground beside the block, or cast against the ground"
                    .to_owned(),
            ),
            None => Some(
                "NOT ON THE SAFE SIDE: it is not given whether the concrete is cast against the \
                 ground or the pit filled again (page Measures, *Its sides stand against*: \
                 `contact`); the sides are calculated with the values of the ground, and a fill is \
                 looser; safe once it is cast against the ground and said so"
                    .to_owned(),
            ),
        });
        let contact = contact.or(pit);
        let top = ground.not_counted_to.as_ref().map_or(0.0, |d| d.value.si());
        let depth = foundation.depth() - top;
        if depth <= 0.0 {
            return Err(format!(
                "foundation {} ends in the {top:.2} m of ground not counted on",
                foundation.id
            ));
        }
        if top > 0.0 {
            notes.push(format!(
                "the ground is counted on from {top:.2} m below the surface"
            ));
        }
        let water = ground.water_taken(foundation.depth());
        notes.extend(water.note);
        Ok(Self {
            foundation,
            ground,
            top,
            depth,
            width: plan[0].min(plan[1]),
            plan,
            round,
            embedded,
            index: 0,
            clear: None,
            outwards: [0, 1].map(|i| if foot.position[i] < -1e-6 { -1.0 } else { 1.0 }),
            foot: above,
            contact,
            head_stiffness: foot.bending_stiffness,
            water: water.depth.filter(|w| *w < foundation.depth()),
            notes,
            low: None,
            levels: Vec::new(),
            hangs: 0.0,
            lies: 0.0,
            tied: 0.0,
            along: None,
            whole: None,
        })
    }

    /// The foundation as it stands under this foot.
    pub(crate) fn foundation(&self) -> &'a FoundationType {
        self.foundation
    }

    /// It with the groundwater at its highest, and down at its underside.
    pub fn waters(&self) -> impl Iterator<Item = &Self> {
        std::iter::once(self).chain(self.low.as_deref())
    }

    /// The layers it stands in: index, from and to below the surface
    /// counted on, m.
    pub fn layers(&self) -> Vec<(usize, f64, f64)> {
        self.layers_between(0.0, self.depth)
    }

    /// The layers between two depths below the surface counted on.
    fn layers_between(&self, start: f64, end: f64) -> Vec<(usize, f64, f64)> {
        let (start, end) = (self.top + start, self.top + end);
        let last = self.ground.layers.len() - 1;
        let mut from = 0.0;
        let mut out = Vec::new();
        for (k, l) in self.ground.layers.iter().enumerate() {
            // (The last layer goes on.)
            let to = if k == last {
                end
            } else {
                l.to.map_or(end, |t| t.si().min(end))
            };
            let a = f64::max(from, start);
            if to > a {
                out.push((k, a - self.top, to - self.top));
            }
            from = to;
        }
        out
    }

    /// The ground under the base down to its smaller side below it: the
    /// lowest weight and strengths there; a strength is none where a layer
    /// has none. The effective stress beside the base.
    pub fn under_base(&self) -> Result<Under, Missing> {
        let half = if self.round {
            self.width / 2.0
        } else {
            self.plan[0].hypot(self.plan[1]) / 2.0
        };
        self.under_of(self.depth, self.width, half)
    }

    /// The same under a strip `width` wide `depth` m below the surface
    /// counted on.
    pub fn under(&self, depth: f64, width: f64) -> Result<Under, Missing> {
        self.under_of(depth, width, width / 2.0)
    }

    /// `half`: from its middle to the edge downhill, m, where the depth
    /// counts.
    fn under_of(&self, depth: f64, width: f64, half: f64) -> Result<Under, Missing> {
        let falls = self.falls();
        // (With level ground round it the depth is the same at the edge.)
        let beside = (falls.filter(|f| f.level.is_none()))
            .map_or(depth, |f| (depth - half * f.angle.tan()).max(0.0));
        let layers = self.layers_between(depth, depth + width);
        let lowest = |of: fn(&Layer) -> Option<f64>| {
            layers
                .iter()
                .map(|(k, _, _)| of(&self.ground.layers[*k]))
                .try_fold(f64::INFINITY, |a, v| v.map(|v| a.min(v)))
        };
        // The water anywhere in that depth: the ground weighs as under it.
        let end = self.top + depth + width;
        let wet = self.ground.water_taken(end).depth.is_some_and(|w| w < end);
        let mut weight = f64::INFINITY;
        for (k, _, _) in &layers {
            weight = weight.min(self.ground.weight(*k, wet)?);
        }
        Ok(Under {
            weight,
            stress: self.stress(beside)?,
            friction_angle: lowest(|l| l.friction_angle.as_ref().map(|v| v.value.si())),
            cohesion: lowest(|l| Some(l.cohesion.as_ref().map_or(0.0, |v| v.value.si())))
                .unwrap_or(0.0),
            undrained: lowest(|l| l.undrained_strength.as_ref().map(|v| v.value.si())),
            width,
            falls,
        })
    }

    /// The ground falls away beside it (none: level, or the slope is not
    /// given, which is said).
    pub fn falls(&self) -> Option<Falls> {
        let angle = self.ground.slope.as_ref()?.value.si();
        (angle > 0.0).then(|| Falls {
            angle,
            level: self.ground.level_beside.as_ref().map(|l| l.value.si()),
        })
    }

    /// Nobody said whether the surface slopes.
    pub fn slope_not_given(&self) -> bool {
        self.ground.slope.is_none()
    }

    /// The ground as it stands in it.
    pub(crate) fn profile(&self) -> &GroundProfile {
        self.ground
    }

    /// The way its surface falls to, right of the line and along it.
    pub(crate) fn way(&self) -> Option<[f64; 2]> {
        (self.ground.slope_direction.as_ref()).map(|a| a.value.si().sin_cos().into())
    }

    /// The slope where it starts near enough to count beside the foundation.
    pub fn falls_beside(&self) -> Option<Falls> {
        self.falls().filter(|f| !f.far(self.width))
    }

    /// What the slope leaves of the resistance of layer `k` to the side, as
    /// sand and as clay; the error says that no source reaches.
    fn left_beside(&self, k: usize) -> Result<[f64; 2], Missing> {
        let Some(f) = self.falls_beside() else {
            return Ok([1.0; 2]);
        };
        let l = &self.ground.layers[k];
        let sand = (l.friction_angle.as_ref()).map(|a| f.sand(self.width, a.value.si()));
        let clay = (l.undrained_strength.as_ref()).map(|_| f.clay(self.width));
        let of = |v: Option<Result<f64, String>>| v.transpose();
        (|| {
            Ok(match (of(sand)?, of(clay)?) {
                (None, None) => [f.unknown(self.width)?; 2],
                (a, b) => [a.or(b).unwrap_or(0.0), b.or(a).unwrap_or(0.0)],
            })
        })()
        .map_err(|what| Missing {
            what,
            of: self.ground.layer_name(k),
        })
    }

    /// The same at `z` m below the surface counted on.
    pub fn left_at(&self, z: f64) -> Option<[f64; 2]> {
        self.left_beside(self.ground.layer_at(self.top + z)).ok()
    }

    /// The lowest of them over its depth, as sand and as clay, and in which
    /// layers.
    pub fn least_beside(&self) -> Result<[(f64, usize); 2], Missing> {
        let mut out = [(f64::INFINITY, 0); 2];
        for (k, _, _) in self.layers() {
            for (out, s) in out.iter_mut().zip(self.left_beside(k)?) {
                if s < out.0 {
                    *out = (s, k);
                }
            }
        }
        Ok(out)
    }

    /// The least of the resistance of clay to a pull that the slope leaves.
    pub fn clay_pulled(&self) -> f64 {
        self.falls_beside()
            .map_or(1.0, |f| f.clay_pulled(self.width))
    }

    /// The depth of the pad's top below the surface counted on, and the
    /// width of the chimney above it (a round one's springs stand square to
    /// its side), m.
    pub fn chimney(&self) -> (f64, f64) {
        let Some(f) = &self.foundation.footing else {
            return (0.0, 0.0);
        };
        let round = f.chimney_diameter.map(|d| PI / 4.0 * d.si());
        let width = f.chimney_width.map(Length::si).or(round);
        let top = (self.depth - f.pad_height.si()).max(0.0);
        (top, width.unwrap_or(0.0))
    }

    /// The ground under the base as one elastic body: the lowest moduli of
    /// all layers there, and in which it is softest.
    pub fn half_space(&self) -> Result<(HalfSpace, String), Missing> {
        self.half_space_below(self.depth)
    }

    /// The same by the highest moduli of all layers, from the highest
    /// stiffness to be expected; between boreholes of every layer that can be
    /// there, not only of the weaker one taken: this is the end that makes
    /// feet differ, and the weaker one is soft.
    pub fn stiffest(&self, depth: f64) -> Result<HalfSpace, Missing> {
        let mut out: Option<HalfSpace> = None;
        for (k, _, _) in self.layers_between(depth, f64::INFINITY) {
            let layer = &self.ground.layers[k];
            let own = (&layer.stiffness_upper, &layer.poisson_ratio);
            let own = std::iter::once((self.ground.layer_name(k), own));
            let instead = (layer.instead.iter())
                .filter(|i| i.to > self.top + depth)
                .map(|i| {
                    (
                        format!("layer {}", i.name),
                        (&i.stiffness_upper, &i.poisson_ratio),
                    )
                });
            for (of, (upper, poisson)) in own.chain(instead) {
                let missing = |what: &str| Missing {
                    what: what.into(),
                    of: of.clone(),
                };
                let upper = (upper.as_ref()).ok_or_else(|| {
                    missing(
                        "highest stiffness to be expected (page Ground layers, *Stiffness, \
                             highest*: `stiffness_upper`)",
                    )
                })?;
                let poisson = (poisson.as_ref()).ok_or_else(|| missing("Poisson's ratio"))?;
                let own = HalfSpace::new(upper.value.si(), poisson.value);
                out = Some(out.map_or(own, |all| all.stiffer(own)));
            }
        }
        out.ok_or_else(|| Missing {
            what: "layer".into(),
            of: "the ground under the base".into(),
        })
    }

    /// The same as [`Self::half_space`] from `depth` m below the surface
    /// counted on.
    pub fn half_space_below(&self, depth: f64) -> Result<(HalfSpace, String), Missing> {
        let mut out: Option<(HalfSpace, HalfSpace, usize)> = None;
        for (k, _, _) in self.layers_between(depth, f64::INFINITY) {
            let layer = &self.ground.layers[k];
            let missing = |what: &str| Missing {
                what: what.into(),
                of: self.ground.layer_name(k),
            };
            let stiffness = (layer.stiffness.as_ref())
                .ok_or_else(|| missing("stiffness in one-dimensional compression"))?;
            let poisson =
                (layer.poisson_ratio.as_ref()).ok_or_else(|| missing("Poisson's ratio"))?;
            let own = HalfSpace::new(stiffness.value.si(), poisson.value);
            out = Some(match out {
                Some((all, softest, at)) if softest.plane() <= own.plane() => {
                    (all.softer(own), softest, at)
                }
                Some((all, ..)) => (all.softer(own), own, k),
                None => (own, own, k),
            });
        }
        let (all, _, k) = out.ok_or_else(|| Missing {
            what: "layer".into(),
            of: "the ground under the base".into(),
        })?;
        Ok((all, self.ground.layer_name(k)))
    }

    /// The rows of micropiles under its pad.
    pub fn piles(&self) -> &[PileRow] {
        (self.foundation.footing.as_ref()).map_or(&[], |f| &f.piles)
    }

    /// Whether the ground under its pad is counted on.
    pub fn pad_carries(&self) -> bool {
        (self.foundation.footing.as_ref()).is_none_or(|f| f.pad_carries != Some(false))
    }

    /// `v` as given for the leg ahead on the right, for this one: right of
    /// the line and along it.
    pub fn mirrored(&self, v: [f64; 2]) -> [f64; 2] {
        [0, 1].map(|i| v[i] * self.outwards[i])
    }

    /// The way the piles of `row` go here, a unit vector: right, ahead, down.
    pub fn axis(&self, row: &PileRow) -> [f64; 3] {
        let [a, b, down] = row.axis();
        let [a, b] = self.mirrored([a, b]);
        [a, b, down]
    }

    /// It has piles, and `ground`, the structure's, can be another where they
    /// stand than below its middle.
    pub(crate) fn differs_round(&self, ground: &GroundProfile) -> bool {
        !self.piles().is_empty() && Round::differs(ground)
    }

    /// What the ground holds on each of its piles along its axis; `ground`: that
    /// of the structure, `foot`: where the foot is in it, m.
    pub(crate) fn bonds_along(
        &self,
        ground: &GroundProfile,
        foot: [f64; 3],
    ) -> Option<Vec<Vec<Result<f64, Missing>>>> {
        if !self.differs_round(ground) {
            return None;
        }
        let round = self.all_round(ground, foot);
        let of = |row: &PileRow| {
            let bond = |at: &[Length; 2]| {
                round.bond(row, self.mirrored(at.map(Length::si)), self.axis(row))
            };
            row.at.iter().map(bond).collect()
        };
        Some(self.piles().iter().map(of).collect())
    }

    /// The pile of `row` with its head there as a beam in the ground along its
    /// own axis, as [`Self::beam_of_pile`]: one for each way the surface can
    /// fall to, and that way (nothing: the ground is the same everywhere).
    pub(crate) fn beams_along(
        &self,
        row: &PileRow,
        head: &[Length; 2],
        parts: &[(f64, f64, f64)],
    ) -> Result<Vec<(Option<f64>, Beam)>, Missing> {
        let Some((ground, foot)) = self.whole else {
            return Ok(Vec::new());
        };
        let bare = Site {
            low: None,
            levels: Vec::new(),
            along: None,
            notes: Vec::new(),
            ..self.clone()
        };
        let head = self.mirrored(head.map(Length::si));
        (self.all_round(ground, foot)).beams(row, head, self.axis(row), |ground, depth, ends| {
            let there = Site {
                ground,
                depth: depth - self.top,
                ..bare.clone()
            };
            there.beam_within(row, parts, ends)
        })
    }

    /// The structure's `ground` as its piles see it.
    pub(crate) fn all_round<'g>(&self, ground: &'g GroundProfile, foot: [f64; 3]) -> Round<'g> {
        Round {
            ground,
            foot: [foot[0], foot[1]],
            depth: self.top + self.depth,
        }
    }

    /// The most the ground holds on the bond length of a pile, N: over the
    /// layers it goes through, their bond strength times the side of the
    /// drilled hole (FHWA NHI-05-039, equation 5-9).
    pub fn bond(&self, row: &PileRow) -> Result<f64, Missing> {
        let down = row.axis()[2];
        let end = self.depth + row.length.si() * down;
        let start = end - row.bond_length.si() * down;
        let around = PI * row.diameter.si();
        (self.layers_between(start, end).into_iter()).try_fold(0.0, |sum, (k, from, to)| {
            let of = self.ground.layers[k].bond_strength.as_ref();
            let bond = of.ok_or_else(|| Missing {
                what: "bond strength on a micropile".into(),
                of: self.ground.layer_name(k),
            })?;
            Ok(sum + bond.value.si() * around * (to - from) / down)
        })
    }

    /// The ground from the underside down to `reach` m below it, cut at the
    /// layers and at the water; with it what was taken for the water, in
    /// words.
    pub fn below(&self, reach: f64) -> Result<(Vec<Below>, Option<String>), Missing> {
        let water = self.ground.water_taken(self.top + self.depth + reach);
        let level = water.depth.map_or(f64::INFINITY, |w| w - self.top);
        let mut out = Vec::new();
        for (k, from, to) in self.layers_between(self.depth, self.depth + reach) {
            let layer = &self.ground.layers[k];
            let split = level.clamp(from, to);
            for (a, b, wet) in [(from, split, false), (split, to, true)] {
                if b - a > 1e-9 {
                    out.push(Below {
                        from: a - self.depth,
                        to: b - self.depth,
                        weight: self.ground.weight(k, wet)?,
                        friction: layer.friction_angle.is_some(),
                        undrained: layer.undrained_strength.as_ref().map(|v| v.value.si()),
                    });
                }
            }
        }
        Ok((out, water.note))
    }

    /// The lowest value of the layers it stands in, and in which.
    pub fn lowest(
        &self,
        what: &str,
        of: impl Fn(&Layer) -> Option<f64>,
    ) -> Result<(f64, usize), Missing> {
        let mut out = (f64::INFINITY, 0);
        for (k, _, _) in self.layers() {
            let v = of(&self.ground.layers[k]).ok_or_else(|| Missing {
                what: what.into(),
                of: self.ground.layer_name(k),
            })?;
            if v < out.0 {
                out = (v, k);
            }
        }
        Ok(out)
    }

    /// The lowest weight per volume over the depth, the water taken off
    /// where it stands, N/m³.
    pub fn weight(&self) -> Result<f64, Missing> {
        let mut out = f64::INFINITY;
        for (k, from, to) in self.layers() {
            let water = self.water.map_or(f64::INFINITY, |w| w - self.top);
            if from < water {
                out = out.min(self.ground.weight(k, false)?);
            }
            if to > water {
                out = out.min(self.ground.weight(k, true)?);
            }
        }
        Ok(out)
    }

    /// The effective vertical stress `z` m below the surface counted on, Pa
    /// (the ground not counted on weighs nothing).
    pub fn stress(&self, z: f64) -> Result<f64, Missing> {
        let of = |d| self.ground.effective_stress(d, self.water);
        Ok(of(self.top + z)? - of(self.top)?)
    }

    /// The layer at `z` m below the surface counted on.
    pub fn layer_at(&self, z: f64) -> &Layer {
        &self.ground.layers[self.ground.layer_at(self.top + z)]
    }

    /// The foundation's weight, less the water it displaces, N.
    pub fn own_weight(&self) -> Result<f64, Missing> {
        self.foundation.weight(self.water)
    }

    /// Whether it is a footing, one of several under a structure.
    pub fn pad(&self) -> bool {
        self.foundation.footing.is_some()
    }

    /// What the pad of a footing stands against, as given.
    pub fn filled(&self) -> Option<Contact> {
        self.foundation.footing.as_ref().and_then(|f| f.contact)
    }

    /// The effective vertical stress in the pit's fill `z` m below the
    /// surface counted on, Pa; none: its own values are not given.
    fn fill_stress(&self, z: f64) -> Option<(f64, f64)> {
        let fill = self.foundation.footing.as_ref()?.fill.as_ref()?;
        let dry = (self.water.unwrap_or(f64::INFINITY) - self.top).clamp(0.0, z);
        let stress = fill.weight_at(false) * dry + fill.weight_at(true) * (z - dry);
        Some((stress, fill.friction_angle.value.si()))
    }

    /// The effective weight of the ground, or of the pit's fill where its
    /// values are given, down to `z` m below the surface counted on, Pa.
    pub fn over(&self, z: f64) -> Result<f64, Missing> {
        match self.fill_stress(z) {
            Some((s, _)) => Ok(s),
            None => self.stress(z),
        }
    }

    /// The weight of the ground on a footing's pad beside its chimney, N,
    /// the water it displaces taken off: the fill's where it is given.
    pub fn ground_on_pad(&self) -> Result<f64, Missing> {
        let Some(f) = &self.foundation.footing else {
            return Ok(0.0);
        };
        let z = (self.depth - f.pad_height.si()).max(0.0);
        Ok(self.over(z)? * (self.plan[0] * self.plan[1] - f.chimney_area()))
    }

    /// The weight of a footing's pad and of the ground on it beside its
    /// chimney, less the water they displace, Pa.
    pub fn over_the_pad(&self) -> Result<f64, Missing> {
        let Some(f) = &self.foundation.footing else {
            return Ok(0.0);
        };
        let high = f.pad_height.si();
        let density = (self.foundation.concrete.as_ref()).and_then(|c| c.density);
        let own = density.map_or(0.0, |d| d.si() * STANDARD_GRAVITY * high);
        let base = self.top + self.depth;
        let wet = (base - self.water.unwrap_or(f64::INFINITY)).clamp(0.0, high);
        Ok(self.over((self.depth - high).max(0.0))? + own - wet * WATER.si())
    }

    /// `of` a friction angle times the effective vertical stress beside the
    /// footing, over its depth: the lower of the ground's and the fill's,
    /// 0 in a layer without a friction angle. After a slip so much less, the
    /// earth pressure not taken as larger because the friction angle is
    /// smaller.
    pub fn friction_beside(&self, of: fn(f64) -> f64) -> Result<Vec<Part>, Missing> {
        let left = self.ground.taken_times.unwrap_or(1.0);
        if left == 1.0 {
            return self.beside(0.0, 0.0, &of);
        }
        let whole = |a: f64| (a.tan() / left).atan();
        self.beside(0.0, 0.0, &|a| left * of(whole(a)))
    }

    /// The same from `from` m below the surface counted on, the ground above
    /// `gone` m taken off.
    fn beside(&self, from: f64, gone: f64, of: &dyn Fn(f64) -> f64) -> Result<Vec<Part>, Missing> {
        let off = self.stress(gone)?;
        let fill_off = self.fill_stress(gone).map_or(0.0, |(s, _)| s);
        let mut cuts: Vec<f64> = (self.layers().iter().map(|l| l.1))
            .chain(self.water.map(|w| w - self.top))
            .chain([from, self.depth])
            .filter(|z| (from..=self.depth).contains(z))
            .collect();
        in_order(&mut cuts);
        footings::parts(&cuts, |mid, ends| {
            let ground = match &self.layer_at(mid).friction_angle {
                Some(a) => {
                    let k = of(a.value.si());
                    [
                        k * (self.stress(ends[0])? - off),
                        k * (self.stress(ends[1])? - off),
                    ]
                }
                None => return Ok([0.0; 2]),
            };
            // (Two straight lines: the lower at either end is not above the
            // lower in between.)
            Ok([0, 1].map(|e| match self.fill_stress(ends[e]) {
                Some((s, a)) => ground[e].min(of(a) * (s - fill_off)),
                None => ground[e],
            }))
        })
    }

    /// The least friction on a side of the footing pulled up where the ground
    /// falls away by `slope` (rad) from it, N per metre of its perimeter:
    /// [`downhill::rubs`] of the ground's vertical stress, the lower of the
    /// ground's and the fill's at each depth. Every side counts as the one
    /// downhill, as deep as the lowest corner: with the layers and the water
    /// falling as the surface does, or level, the lower of the two.
    pub fn friction_falling(&self, slope: f64) -> Result<f64, Missing> {
        let level = self.ground.level_beside.is_some();
        let corner = self.plan[0].hypot(self.plan[1]) / 2.0;
        let less = if level { 0.0 } else { corner * slope.tan() };
        if less >= self.depth {
            return Ok(0.0);
        }
        let along = self.rubbed(slope, 0.0, self.depth - less)?;
        Ok(along.min(self.rubbed(slope, less, self.depth)?))
    }

    /// The same between two depths below the surface counted on, the ground
    /// above the first taken off.
    fn rubbed(&self, slope: f64, from: f64, end: f64) -> Result<f64, Missing> {
        let off = self.stress(from)?;
        let fill_off = self.fill_stress(from).map_or(0.0, |(s, _)| s);
        // (After a slip as [`Self::friction_beside`].)
        let left = self.ground.taken_times.unwrap_or(1.0);
        let of = |stress: f64, angle: f64, cohesion: f64| {
            let a = (angle.tan() / left).atan();
            let less = downhill::cohesion_takes(cohesion / left, a);
            left * (downhill::rubs(slope, a) * stress - less)
        };
        let mut cuts: Vec<f64> = (self.layers().iter().map(|l| l.1))
            .chain(self.water.map(|w| w - self.top))
            .chain([from, end])
            .filter(|z| (from..=end).contains(z))
            .collect();
        in_order(&mut cuts);
        cuts.windows(2).try_fold(0.0, |sum, w| {
            let layer = self.layer_at(0.5 * (w[0] + w[1]));
            let Some(angle) = layer.friction_angle.as_ref().map(|a| a.value.si()) else {
                return Ok(sum);
            };
            let cohesion = layer.cohesion.as_ref().map_or(0.0, |c| c.value.si());
            let at = |z: f64| {
                let ground = of(self.stress(z)? - off, angle, cohesion);
                Ok(match self.fill_stress(z) {
                    Some((s, a)) => ground.min(of(s - fill_off, a, 0.0)),
                    None => ground,
                })
            };
            let ([a, b], h) = ([at(w[0])?, at(w[1])?], w[1] - w[0]);
            // (Nothing where the ground holds itself up.)
            Ok(sum
                + match (a > 0.0, b > 0.0) {
                    (true, true) => 0.5 * (a + b) * h,
                    (false, false) => 0.0,
                    _ => 0.5 * a.max(b).powi(2) / (a - b).abs() * h,
                })
        })
    }

    /// The layers beside it without a friction angle.
    pub fn without_friction(&self) -> Vec<String> {
        (self.layers().iter())
            .filter(|(k, _, _)| self.ground.layers[*k].friction_angle.is_none())
            .map(|(k, _, _)| self.ground.layer_name(*k))
            .collect()
    }

    /// The depth below the surface counted on down to which the ground beside
    /// a footing may be dug away, m; the error says why nothing is left.
    pub fn dug_away(&self) -> Result<f64, String> {
        let ground = self.ground;
        let dug = (ground.dug_away_to.as_ref())
            .or(ground.not_counted_to.as_ref())
            .ok_or(
                "it is not given how deep it may be dug away one day (page Ground layers, *May be \
                 dug away down to*: `dug_away_to`; 0 m where it stays)",
            )?;
        let gone = (dug.value.si() - self.top).max(0.0);
        if gone >= self.depth {
            return Err("it may be dug away down to the underside".into());
        }
        Ok(gone)
    }

    /// What the ground beside the pad of a pressed footing holds against it;
    /// the error says why it is not counted.
    ///
    /// Rankine's passive pressure on the pad's smaller side alone, the
    /// chimney left out: \\( K_p \sigma'_v \\), and
    /// \\( \sigma'_v + 2 c_u \\) where a layer has an undrained strength
    /// too and that is lower; the fill's where it is lower. The ground above
    /// the depth it may be dug away to weighs nothing.
    pub fn beside_pad(&self) -> Result<Beside, String> {
        let Some(f) = &self.foundation.footing else {
            return Err("it is no footing".into());
        };
        if self.foundation.frame.is_some() {
            return Err(
                "beams tie the footing to the others, and how much of that ground they \
                        leave free is not looked at"
                    .into(),
            );
        }
        let ground = self.ground;
        let gone = self.dug_away()?;
        if f.contact != Some(Contact::CastAgainstGround) && f.fill.is_none() {
            return Err(
                "the pad is not said to be cast against it (page Measures, *Its sides stand \
                 against*: `contact`), and the values of the pit's fill are not given (page \
                 Measures, *Fill of the pit*: `[footing.fill]`)"
                    .into(),
            );
        }
        if ground.slope.is_none() || self.falls_beside().is_some() {
            return Err(
                "the surface is not level, or not given as level: ground falling away holds \
                 less, and no source read says how much less beside a pad"
                    .into(),
            );
        }
        let angles = (self.layers_between(gone, self.depth).into_iter())
            .filter_map(|(k, _, _)| ground.layers[k].friction_angle.as_ref())
            .chain(f.fill.iter().map(|f| &f.friction_angle))
            .map(|a| a.value.si());
        let steepest = angles.fold(0.0, f64::max);
        // The wedge pushed up reaches the surface that far from the pad.
        let height = self.depth - gone;
        let wedge = height * broms::passive(steepest).sqrt();
        if let Some(clear) = self.clear
            && clear < wedge
        {
            return Err(format!(
                "the ground it would push up reaches {wedge:.1} m, and the next footing is \
                 {clear:.1} m away"
            ));
        }
        let from = (self.depth - f.pad_height.si()).max(gone);
        let mut parts = (self.beside(from, gone, &broms::passive)).map_err(|m| m.to_string())?;
        let off = self.stress(gone).map_err(|m| m.to_string())?;
        for p in &mut parts {
            let layer = self.layer_at(0.5 * (p.from + p.to));
            if let Some(cu) = &layer.undrained_strength {
                for (z, v) in [p.from, p.to].into_iter().zip(&mut p.friction) {
                    let stress = self.stress(z).map_err(|m| m.to_string())? - off;
                    *v = v.min(stress + 2.0 * cu.value.si());
                }
            }
        }
        let whole = crate::uplift::side_friction(self.width, &parts);
        if whole <= 0.0 {
            return Err("no layer beside the pad has a friction angle".into());
        }
        // About the underside: each part a rectangle and a triangle.
        let about: f64 = (parts.iter())
            .map(|p| {
                let (h, [a, b]) = (p.to - p.from, p.friction);
                let up = self.depth - p.to;
                h * (a * (up + h / 2.0) + (b - a) / 2.0 * (up + h / 3.0))
            })
            .sum();
        Ok(Beside {
            whole,
            arm: about * self.width / whole,
            height,
            gone: self.top + gone,
        })
    }

    /// The subgrade modulus of the layers: the same all through one, or
    /// growing from zero at the surface counted on to the value given at
    /// 2 m and on.
    pub fn springs(&self) -> Result<Vec<Side>, Missing> {
        self.layers()
            .into_iter()
            .map(|(k, from, to)| self.side(k, from, to))
            .collect()
    }

    /// Layer `k` beside the foundation, less what a slope takes of it: the
    /// tests on slopes give their share for every movement.
    fn side(&self, k: usize, from: f64, to: f64) -> Result<Side, Missing> {
        let level = self.modulus_of(k, from, to)?;
        let [sand, clay] = self.left_beside(k)?;
        let left = sand.min(clay);
        Ok(Side {
            constant: left * level.constant,
            growth: left * level.growth,
            ..level
        })
    }

    /// The subgrade modulus of layer `k` as given.
    fn modulus_of(&self, k: usize, from: f64, to: f64) -> Result<Side, Missing> {
        let l = &self.ground.layers[k];
        let (constant, growth) = match (&l.subgrade_constant, &l.subgrade_at_2m) {
            (Some(c), _) => (c.value.si(), 0.0),
            (None, Some(g)) => (0.0, g.value.si() / 2.0),
            (None, None) => {
                return Err(Missing {
                    what: "subgrade modulus".into(),
                    of: self.ground.layer_name(k),
                });
            }
        };
        Ok(Side {
            from,
            to,
            constant,
            growth,
        })
    }

    /// The lowest growth of the subgrade modulus with the depth, N/m⁴, where
    /// a method knows no other.
    pub fn lowest_growth(&self) -> Result<f64, Missing> {
        let of = |l: &Layer| l.subgrade_at_2m.as_ref().map(|v| v.value.si() / 2.0);
        let lowest = self.lowest("subgrade modulus at 2 m", of)?.0;
        let [sand, clay] = self.least_beside()?;
        Ok(lowest * sand.0.min(clay.0))
    }

    /// The pole as a beam from the real surface to its toe, its bending
    /// stiffness and the ground's springs in the same stretches; the error
    /// names the value missing. The width is the one the springs push
    /// against; what the ground carries at most: [`Site::carries_beside`].
    pub fn beam(&self, down: f64) -> Result<Beam, Missing> {
        let points = self.bending_stiffness()?;
        let total = self.top + self.depth;
        let sides = self.springs()?;
        let mut cuts: Vec<f64> = (points.iter().map(|p| p.0))
            .chain(sides.iter().map(|s| self.top + s.from))
            .chain(self.water)
            .chain([0.0, self.top + broms::LEFT_OUT * self.width, total])
            .filter(|z| (0.0..=total).contains(z))
            .collect();
        in_order(&mut cuts);
        let width = self.push_width()[0];
        let stretches = (cuts.windows(2))
            .map(|w| {
                let (from, to) = (w[0], w[1]);
                let mid = 0.5 * (from + to);
                let side =
                    (sides.iter()).find(|s| (self.top + s.from..self.top + s.to).contains(&mid));
                let spring = |z: f64| side.map_or(0.0, |s| s.modulus(z - self.top) * width);
                Stretch {
                    from,
                    to,
                    bending: [from, to].map(|z| line_through(&points, mid, z)),
                    springs: [from, to].map(spring),
                    limits: self.carries_beside(mid, [from, to]),
                }
            })
            .collect();
        Ok(Beam { stretches, down })
    }

    /// A micropile with no other near it as a beam from the pad's underside
    /// to its toe, `parts` of it (from, to along it, m; bending stiffness,
    /// N·m²), without a push. The ground beside it as beside an upright pole
    /// of the hole's width: the layers' subgrade modulus over π/4 of it, and
    /// at most what Broms gives, the ground above the underside weighing
    /// nothing.
    pub fn beam_of_pile(&self, row: &PileRow, parts: &[(f64, f64, f64)]) -> Result<Beam, Missing> {
        self.beam_within(row, parts, [0.0, row.length.si()])
    }

    /// The same from `ends[0]` to `ends[1]` m along it alone.
    fn beam_within(
        &self,
        row: &PileRow,
        parts: &[(f64, f64, f64)],
        ends: [f64; 2],
    ) -> Result<Beam, Missing> {
        let (down, long, wide) = (row.axis()[2], ends[1], row.diameter.si());
        let (ground, _) = self.below(long * down)?;
        let mut cuts: Vec<f64> = (ground.iter().flat_map(|b| [b.from / down, b.to / down]))
            .chain(parts.iter().flat_map(|p| [p.0, p.1]))
            .chain([broms::LEFT_OUT * wide / down, -self.depth / down])
            .chain(ends)
            .filter(|s| (ends[0]..=ends[1]).contains(s))
            .collect();
        in_order(&mut cuts);
        // The weight of the ground from the underside down to `z`.
        let stress = |z: f64| -> f64 {
            (ground.iter())
                .map(|b| b.weight * (z.min(b.to) - b.from).max(0.0))
                .sum()
        };
        let stretches = (cuts.windows(2))
            .map(|w| {
                let mid = 0.5 * (w[0] + w[1]);
                let z = [w[0] * down, w[1] * down];
                let bending = (parts.iter())
                    .find(|p| (p.0..p.1).contains(&mid))
                    .map_or(0.0, |p| p.2);
                // (Beside a foot on a slope: out of the ground.)
                if self.depth + mid * down <= 0.0 {
                    return Ok(Stretch {
                        from: w[0],
                        to: w[1],
                        bending: [bending; 2],
                        springs: [0.0; 2],
                        limits: Some([0.0; 2]),
                    });
                }
                let k = self.ground.layer_at(self.top + self.depth + mid * down);
                let side = self.side(k, 0.0, 0.0)?;
                let layer = &self.ground.layers[k];
                let left = self.left_beside(k)?;
                let sand = (layer.friction_angle.as_ref()).map(|a| {
                    z.map(|z| left[0] * broms::sand_carries(a.value.si(), stress(z), wide))
                });
                let clay = (layer.undrained_strength.as_ref())
                    .map(|c| [left[1] * broms::clay_carries(c.value.si(), mid * down, wide); 2]);
                Ok(Stretch {
                    from: w[0],
                    to: w[1],
                    bending: [bending; 2],
                    springs: z.map(|z| side.modulus(self.depth + z) * PI / 4.0 * wide),
                    limits: lower(sand, clay),
                })
            })
            .collect::<Result<Vec<_>, Missing>>()?;
        Ok(Beam {
            stretches,
            down: 0.0,
        })
    }

    /// The most the ground beside a pole carries per metre of depth, N/m, at
    /// the ends of a part of it (depths below the real surface; `mid` in
    /// between, within one layer and either above or below the water):
    /// Broms' for sand and for clay, the lower where a layer has both
    /// strengths, less what a slope takes of them. None: it has none, or no
    /// weight, or it slopes more than the sources reach.
    pub fn carries_beside(&self, mid: f64, ends: [f64; 2]) -> Option<[f64; 2]> {
        let below = mid - self.top;
        if below < 0.0 {
            return Some([0.0; 2]);
        }
        let k = self.ground.layer_at(mid);
        let layer = &self.ground.layers[k];
        let left = self.left_beside(k).ok()?;
        let sand = (layer.friction_angle.as_ref()).and_then(|a| {
            let stress = |z: f64| self.stress((z - self.top).max(0.0)).ok();
            let of = |s| left[0] * broms::sand_carries(a.value.si(), s, self.width);
            Some([of(stress(ends[0])?), of(stress(ends[1])?)])
        });
        let clay = (layer.undrained_strength.as_ref())
            .map(|c| [left[1] * broms::clay_carries(c.value.si(), below, self.width); 2]);
        lower(sand, clay)
    }

    /// The most the ground beside a pole carries, by depth below the surface
    /// counted on, as a beam of no meaning besides (its stiffness and springs
    /// are 1); the error names the strength or the weight missing.
    pub fn ground_beside(&self) -> Result<Beam, Missing> {
        let mut cuts: Vec<f64> = (self.layers().iter().map(|l| l.1))
            .chain(self.water.map(|w| w - self.top))
            .chain([0.0, broms::LEFT_OUT * self.width, self.depth])
            .filter(|z| (0.0..=self.depth).contains(z))
            .collect();
        in_order(&mut cuts);
        let stretches = (cuts.windows(2))
            .map(|w| {
                let ends = [w[0], w[1]].map(|z| self.top + z);
                let mid = 0.5 * (ends[0] + ends[1]);
                let limits = match self.carries_beside(mid, ends) {
                    Some(l) => l,
                    None => {
                        // (Which of them is missing.)
                        self.weight()?;
                        self.left_beside(self.ground.layer_at(mid))?;
                        return Err(Missing {
                            what: "friction angle or undrained shear strength".into(),
                            of: (self.ground).layer_name(self.ground.layer_at(mid)),
                        });
                    }
                };
                Ok(Stretch {
                    from: w[0],
                    to: w[1],
                    bending: [1.0; 2],
                    springs: [1.0; 2],
                    limits: Some(limits),
                })
            })
            .collect::<Result<Vec<_>, Missing>>()?;
        Ok(Beam {
            stretches,
            down: 0.0,
        })
    }

    /// The pole's bending stiffness by depth below the real surface, N·m².
    pub fn bending_stiffness(&self) -> Result<Vec<(f64, f64)>, Missing> {
        let given = (self.foundation.embedded.iter()).flat_map(|e| &e.bending_stiffness);
        let given: Vec<(f64, f64)> = given.map(|s| (s.at.si(), s.value.si())).collect();
        if !given.is_empty() {
            return Ok(given);
        }
        self.head_stiffness
            .map(|v| vec![(0.0, v)])
            .ok_or_else(|| Missing {
                what: "bending stiffness of the pole".into(),
                of: format!("foundation {} and the loads on it", self.foundation.id),
            })
    }

    /// Whether the bending stiffness is the structure's at its ground line.
    pub fn stiffness_of_structure(&self) -> bool {
        (self.foundation.embedded.iter()).all(|e| e.bending_stiffness.is_empty())
    }

    /// The subgrade modulus under the base, N/m³: the lower of the layer it
    /// stands in and the one it stands on, at its depth.
    pub fn base_modulus(&self) -> Result<f64, Missing> {
        let end = self.top + self.depth;
        let of = |z| {
            let side = self.modulus_of(self.ground.layer_at(z), 0.0, 0.0)?;
            Ok(side.modulus(self.depth))
        };
        Ok(f64::min(of(end)?, of(end + 1e-6)?))
    }

    /// The base's outline, x right of the line and y along it, m.
    pub fn outline(&self) -> Vec<[f64; 2]> {
        let [x, y] = self.plan.map(|v| v / 2.0);
        if self.round {
            (0..ROUND)
                .map(|k| {
                    let a = 2.0 * PI * f64::from(k) / f64::from(ROUND);
                    [x * a.cos(), x * a.sin()]
                })
                .collect()
        } else {
            vec![[-x, -y], [x, -y], [x, y], [-x, y]]
        }
    }

    /// The widths the sides push with, right of the line and along it, m: a
    /// round side's springs stand square to it, without friction: π/4 of
    /// its diameter.
    pub fn push_width(&self) -> [f64; 2] {
        if self.round {
            [PI / 4.0 * self.plan[0]; 2]
        } else {
            [self.plan[1], self.plan[0]]
        }
    }

    /// The moment about x and y at `z` m below the surface counted on.
    pub fn moment_at(&self, load: &FootLoad, z: f64) -> [f64; 2] {
        load.moment_at(self.foot + self.top + z)
    }

    /// The loads at the surface counted on, force and moment taken as
    /// acting the same way, and whether they do not.
    pub fn demand(&self, load: &FootLoad) -> (Demand, bool) {
        let m = self.moment_at(load, 0.0);
        let (horizontal, moment) = (load.horizontal(), m[0].hypot(m[1]));
        // The way the moment (mx, my) overturns: (my, −mx).
        let along = load.force[0] * m[1] - load.force[1] * m[0];
        let apart = along < (1.0 - 1e-6) * horizontal * moment;
        (
            Demand {
                horizontal,
                moment,
                vertical: load.compression() - load.uplift(),
            },
            apart,
        )
    }
}
