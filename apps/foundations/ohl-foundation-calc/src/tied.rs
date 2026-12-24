// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Footings tied by beams as the structure's calculation takes them
//! ([`crate::giving`]): the frame of [`crate::frame`] with the ground under
//! each corner as soft or as stiff as it can be, another under each, every
//! base giving sideways as its ground does. A load on one foot moves all four.

use std::sync::OnceLock;

use ohl_foundation_model::loads::FootLoad;

use crate::Input;
use crate::footings::Held;
use crate::frame::{Base, Bed, Corner, Frame, Load, Pulled, Solved, Warm};
use crate::framed::{
    BEAMS, Sections, at_foot, at_underside, beds_of, between, friction, on_corners,
};
use crate::giving::{Movement, State, Unlike};
use crate::movement::HalfSpace;
use crate::site::Site;

/// So many times as stiff as soft ground is what stands for one that does
/// not give, where no highest stiffness is given.
const STANDS: f64 = 1e3;
/// Turns of finding what of the bases is still pressed.
const TURNS: usize = 400;
/// A smaller part of its side than this never counts as pressed.
const LEAST: f64 = 0.05;
/// How near that is found.
const NEAR: f64 = 1e-7;
/// … and the friction left, over what the weight on the base gives.
const LITTLE: f64 = 1e-6;

/// A corner soft or stiff.
struct Stands<'a> {
    site: Site<'a>,
    ground: HalfSpace,
    corner: Corner,
}

/// Of the ground under a footing the beds of the two beams at it, across the
/// line and along it.
type Beds = [Vec<Bed>; 2];

/// A frame before the structure is on it: its beams made ready, and how it
/// stands.
struct Ready {
    frame: Frame,
    warm: Warm,
    stands: [Movement; 4],
}

/// The frame for every state of its corners and beams.
pub(crate) struct Ties<'a> {
    /// Per corner the foot on it.
    feet: [usize; 4],
    /// Per corner stiff, soft.
    stands: [[Stands<'a>; 2]; 4],
    beds: [[Beds; 2]; 4],
    /// From the underside up to the foot, per foot, m.
    heights: Vec<f64>,
    sections: Sections,
    /// The share of the beams' stiffness left once cracked.
    cracked: Option<f64>,
    /// Per state: those with one end for each footing, and [`Unlike::ALL`].
    ready: Vec<OnceLock<Result<Ready, String>>>,
}

/// Per corner whether its settlement, its tilt, its shift and the ground under
/// its halves of the beams are soft.
type Ends = [[bool; 4]; 4];

/// How the feet of a frame came to rest.
pub(crate) struct Rests {
    /// Per foot.
    pub feet: Vec<Movement>,
    /// Per foot what its footing hands to the ground, at the foot's height.
    pub shares: Vec<FootLoad>,
    /// Every base has slid.
    pub slides: bool,
}

impl<'a> Ties<'a> {
    /// `sites` with the ground a soft foot stands on, `whole` with that of a
    /// stiff one (none: the same).
    pub fn new(
        sites: &[Site<'a>],
        whole: Option<&[Site<'a>]>,
        input: &Input,
    ) -> Result<Self, String> {
        let words = |m: ohl_foundation_model::origin::Missing| m.to_string();
        let feet = on_corners(input.loads)?;
        let stands = |k: usize, soft: bool| -> Result<(Stands<'a>, Beds), String> {
            let site = &whole.filter(|_| !soft).unwrap_or(sites)[k];
            let (low, _) = site.half_space().map_err(words)?;
            let highest = site.stiffest(site.depth).ok().filter(|_| !soft);
            let ground = highest.unwrap_or(low);
            let times = if soft || highest.is_some() {
                1.0
            } else {
                STANDS
            };
            let held = (site.waters().map(Held::of)).collect::<Result<Vec<_>, _>>();
            let held = held.map_err(words)?;
            let least = |f: fn(&Held) -> f64| held.iter().map(f).fold(f64::INFINITY, f64::min);
            let at = input.loads.feet[k].position;
            let corner = Corner {
                at: [at[0], at[1]],
                sides: site.plan,
                upright: times * ground.upright(site.plan),
                turning: ground.turning(site.plan).map(|v| times * v),
                weight: least(Held::weight),
                holds: least(Held::uplift),
                depth: site.top + site.depth,
                pulled: if soft {
                    Pulled::Measured
                } else {
                    Pulled::AsPressed
                },
                rough: site.waters().map(friction).fold(f64::INFINITY, f64::min),
                along: ground.along(site.plan).map(|v| times * v),
            };
            let bed = |ahead| {
                beds_of(site, input, ahead, Some(highest.is_some())).and_then(|b| b.map_err(words))
            };
            let beds = [bed(false)?, bed(true)?];
            Ok((
                Stands {
                    site: site.clone(),
                    ground,
                    corner,
                },
                beds,
            ))
        };
        let mut corners = Vec::new();
        for k in feet {
            corners.push([stands(k, false)?, stands(k, true)?]);
        }
        let corners: [_; 4] = (corners.try_into()).map_err(|_| "no four corners".to_owned())?;
        let mut beds = Vec::new();
        let stands = corners.map(|both| {
            let [(stiff, a), (soft, b)] = both;
            beds.push([a, b]);
            [stiff, soft]
        });
        let cracked = (input.foundation.frame.as_ref())
            .and_then(|f| f.cracked_share.as_ref())
            .map(|s| s.value);
        Ok(Self {
            feet,
            stands,
            beds: beds.try_into().map_err(|_| "no four corners".to_owned())?,
            heights: sites.iter().map(|s| s.foot + s.top + s.depth).collect(),
            sections: Sections::of(input).map_err(words)?,
            cracked,
            ready: (0..32 + Unlike::ALL.len())
                .map(|_| OnceLock::new())
                .collect(),
        })
    }

    /// Whether the beams can be cracked: the share left is given.
    pub fn cracks(&self) -> bool {
        self.cracked.is_some()
    }

    /// The states in which not all that gives under a footing is at one end.
    pub fn unlike(&self) -> impl Iterator<Item = State> {
        Unlike::ALL.into_iter().map(|of| {
            let [down, ..] = of.soft();
            let mut soft = vec![false; down.len()];
            for (foot, down) in self.feet.iter().zip(down) {
                soft[*foot] = down;
            }
            State {
                soft,
                cracked: of.cracked() && self.cracks(),
                unlike: Some(of),
            }
        })
    }

    fn ends(&self, state: &State) -> Ends {
        (state.unlike).map_or_else(|| [self.feet.map(|k| state.soft[k]); 4], Unlike::soft)
    }

    /// What stands under a corner where it is soft or not.
    fn stand(&self, corner: usize, soft: [bool; 4]) -> &Stands<'a> {
        &self.stands[corner][usize::from(soft[corner])]
    }

    fn frame(&self, [down, turned, aside, below]: Ends, cracked: bool) -> Frame {
        Frame {
            corners: std::array::from_fn(|c| Corner {
                turning: self.stand(c, turned).corner.turning,
                along: self.stand(c, aside).corner.along,
                ..self.stand(c, down).corner
            }),
            beams: (BEAMS.into_iter())
                .map(|(ends, ahead)| {
                    let [one, other] = ends
                        .map(|c| self.beds[c][usize::from(below[c])][usize::from(ahead)].clone());
                    self.sections.beam(
                        (ends, ahead),
                        &self.stand(ends[0], down).site,
                        &between(one, other),
                        self.cracked.filter(|_| cracked),
                    )
                })
                .collect(),
        }
    }

    /// The frame in equilibrium under `loads`, one per corner; and whether
    /// every base slides.
    fn solve(
        &self,
        mut frame: Frame,
        mut warm: Warm,
        aside: [bool; 4],
        loads: &[Load; 4],
    ) -> Result<(Solved, bool), String> {
        let mut most = [f64::INFINITY; 4];
        for _ in 0..TURNS {
            let s = frame.solve_from(&mut warm, loads, Base::Gives(most))?;
            // (Less of a base pressed: it gives more sideways, and its
            // friction holds less. Never more again, so that the turns end,
            // and at one place for the same loads.)
            let mut less = false;
            let mut slides = true;
            for (c, share) in s.corners.iter().enumerate() {
                let (l, corner) = (&share.load, &mut frame.corners[c]);
                let presses = (corner.weight + l.down).max(0.0);
                let on = [0, 1].map(|i| corner.along[i] * share.movement[i]);
                let rubs = corner.rough * presses;
                slides &= on[0].hypot(on[1]) > rubs;
                if rubs < most[c] * (1.0 - NEAR) - LITTLE * corner.rough * corner.weight {
                    // (Only where it is asked for more.)
                    let third = corner.sides[0].min(corner.sides[1]) / 3.0;
                    let firm = corner.along[0].min(corner.along[1]) * third;
                    if on[0].hypot(on[1]).max(firm * share.movement[5].abs()) > rubs {
                        most[c] = rubs;
                        less = true;
                    }
                }
                if !aside[c] || presses <= 0.0 {
                    continue;
                }
                let moment = [l.moment[1], l.moment[0]];
                let pressed = [0, 1].map(|i| {
                    let side = corner.sides[i];
                    side.min(3.0 * (side / 2.0 - (moment[i] / presses).abs()))
                        .max(LEAST * side)
                });
                let along = self.stand(c, aside).ground.along(pressed);
                for (now, then) in corner.along.iter_mut().zip(along) {
                    if then < *now * (1.0 - NEAR) {
                        *now = then;
                        less = true;
                    }
                }
            }
            if !less {
                return Ok((s, slides));
            }
        }
        Err("what of the bases under the frame is still pressed is not found".into())
    }

    /// How the foot on each corner moves.
    fn moved(&self, s: &Solved) -> [Movement; 4] {
        std::array::from_fn(|c| {
            let [right, ahead, down, x, y, z] = s.corners[c].movement;
            let up = self.heights[self.feet[c]];
            [right + y * up, ahead - x * up, 0.0 - down, x, y, z]
        })
    }

    /// The feet under `loads` on them, counted from how they stand with the
    /// beams' weight alone.
    pub fn rests(&self, state: &State, loads: &[FootLoad]) -> Result<Rests, String> {
        let ends = self.ends(state);
        let [down, _, aside, _] = ends;
        let number = state.unlike.map_or_else(
            || {
                let first = usize::from(state.cracked);
                (state.soft.iter().rev()).fold(first, |n, s| 2 * n + usize::from(*s))
            },
            |of| 32 + of.number(),
        );
        let ready = self.ready[number].get_or_init(|| {
            let frame = self.frame(ends, state.cracked);
            let warm = frame.warm()?;
            let none = [Load::default(); 4];
            let (alone, _) = self.solve(frame.clone(), warm.clone(), aside, &none)?;
            Ok(Ready {
                frame,
                warm,
                stands: self.moved(&alone),
            })
        });
        let Ready {
            frame,
            warm,
            stands: before,
        } = ready.as_ref().map_err(Clone::clone)?;
        let on =
            std::array::from_fn(|c| at_underside(&self.stand(c, down).site, &loads[self.feet[c]]));
        let (s, slides) = self.solve(frame.clone(), warm.clone(), aside, &on)?;
        let moved = self.moved(&s);
        let mut out = Rests {
            feet: vec![[0.0; 6]; 4],
            shares: vec![FootLoad::default(); 4],
            slides,
        };
        for (c, k) in self.feet.into_iter().enumerate() {
            out.feet[k] = std::array::from_fn(|i| moved[c][i] - before[c][i]);
            out.shares[k] = at_foot(&self.stand(c, down).site, &s.corners[c].load);
        }
        Ok(out)
    }
}
