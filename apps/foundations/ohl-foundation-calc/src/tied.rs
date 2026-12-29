// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Footings tied by beams as the structure's calculation takes them
//! ([`crate::giving`]): the frame of [`crate::frame`] with the ground under
//! each corner as soft or as stiff as it can be, another under each, every
//! base giving sideways as its ground does. A load on one foot moves all four.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock};

use nalgebra::{SMatrix, SVector};
use ohl_foundation_model::loads::FootLoad;

use crate::Input;
use crate::carried::{Lowered, Strength};
use crate::footings::Held;
use crate::frame::{Base, Bed, Corner, Frame, InBeams, Load, Pulled, Solved, Warm};
use crate::framed::{
    Sections, at_foot, at_underside, beams, beds_of, between, bodies, friction, on_corners, tied_by,
};
use crate::giving::{Apart, Full, Movement, State};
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
    /// Of the ground under it.
    strength: Strength,
}

/// Of the ground under a footing the beds of the two beams at it, across the
/// line and along it.
type Beds = [Vec<Bed>; 2];

/// A frame before the structure is on it: its beams made ready, and how it
/// stands.
struct Ready {
    frame: Frame,
    warm: Warm,
    alone: Solved,
}

/// One, made by the first that asks for it.
type Once = Arc<OnceLock<Result<Ready, String>>>;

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
    /// Per state ([`number`]) that was asked for.
    ready: Mutex<HashMap<usize, Once>>,
}

/// Per corner whether its settlement, its tilt, its shift and the ground under
/// its halves of the beams are soft.
pub(crate) type Ends = [[bool; 4]; 4];

/// A number for each of the 2 · 2¹⁶ states: from the lowest bit on the ends of
/// [`Ends`] corner by corner, then the beams cracked.
pub(crate) fn number(ends: &Ends, cracked: bool) -> usize {
    (ends.iter().flatten().enumerate()).fold(usize::from(cracked) << 16, |n, (i, s)| {
        n | usize::from(*s) << i
    })
}

/// The other way round.
pub(crate) fn numbered(n: usize) -> (Ends, bool) {
    let ends = std::array::from_fn(|of| std::array::from_fn(|c| n >> (4 * of + c) & 1 == 1));
    (ends, n >> 16 & 1 == 1)
}

/// How the feet of a frame came to rest.
pub(crate) struct Rests {
    /// Per foot.
    pub feet: Vec<Movement>,
    /// Per foot what its footing hands to the ground, at the foot's height.
    pub shares: Vec<FootLoad>,
    /// Every base of one body has slid.
    pub slides: bool,
    /// Those pressed with all their ground carries.
    pub full: Vec<Full>,
}

/// How the bases of a frame at rest hold it.
pub(crate) struct Bases {
    /// Every one of one body has slid.
    pub slides: bool,
    /// Per corner what it was let take, N ([`Corner::carries`]).
    carries: [f64; 4],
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
                carries: f64::INFINITY,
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
                    strength: Strength::of(site.waters()).unwrap_or_default(),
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
            ready: Mutex::default(),
        })
    }

    /// Whether the beams can be cracked: the share left is given.
    pub fn cracks(&self) -> bool {
        self.cracked.is_some()
    }

    /// Which ends a state is, by corner.
    pub fn ends(&self, state: &State) -> Ends {
        let of = |feet: &[bool]| self.feet.map(|k| feet[k]);
        let down = of(&state.soft);
        (state.apart.as_ref()).map_or([down; 4], |a| {
            [down, of(&a.tilts), of(&a.shifts), of(&a.beams)]
        })
    }

    /// The state with these ends.
    pub fn state(&self, ends: &Ends, cracked: bool) -> State {
        let [soft, tilts, shifts, beams] = ends.map(|of| {
            let mut feet = vec![false; 4];
            for (foot, soft) in self.feet.iter().zip(of) {
                feet[*foot] = soft;
            }
            feet
        });
        let alike = [&tilts, &shifts, &beams].iter().all(|v| **v == soft);
        State {
            soft,
            cracked,
            apart: (!alike).then_some(Apart {
                tilts,
                shifts,
                beams,
            }),
        }
    }

    /// What stands under a corner where it is soft or not.
    fn stand(&self, corner: usize, soft: [bool; 4]) -> &Stands<'a> {
        &self.stands[corner][usize::from(soft[corner])]
    }

    pub fn frame(&self, [down, turned, aside, below]: Ends, cracked: bool) -> Frame {
        Frame {
            corners: std::array::from_fn(|c| Corner {
                turning: self.stand(c, turned).corner.turning,
                along: self.stand(c, aside).corner.along,
                ..self.stand(c, down).corner
            }),
            beams: beams(self.stands[0][0].site.foundation())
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

    /// The frame in equilibrium under `loads`, one per corner, its ends soft
    /// or stiff as in `ends`; a corner pressed with more than its ground
    /// carries takes no more, and the beams hand on the rest.
    fn solve(
        &self,
        mut frame: Frame,
        mut warm: Warm,
        [down, _, aside, _]: Ends,
        loads: &[Load; 4],
    ) -> Result<(Solved, Bases), String> {
        let mut most = [f64::INFINITY; 4];
        for _ in 0..TURNS {
            let s = frame.solve_from(&mut warm, loads, Base::Gives(most))?;
            // (Less of a base pressed: it gives more sideways, and its
            // friction holds less. Never more again, so that the turns end,
            // and at one place for the same loads.)
            let mut less = false;
            // (Of all of them before one is lost: that ends the round.)
            let slides: [bool; 4] = std::array::from_fn(|c| {
                let (share, corner) = (&s.corners[c], &frame.corners[c]);
                let on = [0, 1].map(|i| corner.along[i] * share.movement[i]);
                on[0].hypot(on[1]) > corner.rough * (corner.weight + share.load.down).max(0.0)
            });
            for (c, share) in s.corners.iter().enumerate() {
                let (l, corner) = (&share.load, &mut frame.corners[c]);
                let presses = (corner.weight + l.down).max(0.0);
                let on = [0, 1].map(|i| corner.along[i] * share.movement[i]);
                let rubs = corner.rough * presses;
                if rubs < most[c] * (1.0 - NEAR) - LITTLE * corner.rough * corner.weight {
                    // (Only where it is asked for more.)
                    let third = corner.sides[0].min(corner.sides[1]) / 3.0;
                    let firm = corner.along[0].min(corner.along[1]) * third;
                    if on[0].hypot(on[1]).max(firm * share.movement[5].abs()) > rubs {
                        most[c] = rubs;
                        less = true;
                    }
                }
                let stands = self.stand(c, down);
                match (stands.strength).lowers(&stands.site, corner, l) {
                    Lowered::No => {}
                    Lowered::Less => less = true,
                    // (More than it carries as it is: that is said of it.)
                    Lowered::Lost => {
                        let carries = frame.corners.map(|c| c.carries);
                        let slides = self.a_body(slides);
                        return Ok((s, Bases { slides, carries }));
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
                let carries = frame.corners.map(|c| c.carries);
                let slides = self.a_body(slides);
                return Ok((s, Bases { slides, carries }));
            }
        }
        Err("what of the bases under the frame is still pressed is not found".into())
    }

    /// Whether every base of one of the bodies the beams tie `slides`.
    fn a_body(&self, slides: [bool; 4]) -> bool {
        (bodies(tied_by(self.stands[0][0].site.foundation())).iter())
            .any(|of| of.iter().all(|c| slides[*c]))
    }

    /// How the foot on each corner moves.
    fn moved(&self, s: &Solved) -> [Movement; 4] {
        std::array::from_fn(|c| {
            let [right, ahead, down, x, y, z] = s.corners[c].movement;
            let up = self.heights[self.feet[c]];
            [right + y * up, ahead - x * up, 0.0 - down, x, y, z]
        })
    }

    /// The frame of a state made ready.
    fn ready(&self, state: &State) -> Once {
        let ends = self.ends(state);
        let one = {
            let mut all = self.ready.lock().unwrap_or_else(|e| e.into_inner());
            Arc::clone(all.entry(number(&ends, state.cracked)).or_default())
        };
        one.get_or_init(|| {
            let frame = self.frame(ends, state.cracked);
            let warm = frame.warm()?;
            let none = [Load::default(); 4];
            let (alone, _) = self.solve(frame.clone(), warm.clone(), ends, &none)?;
            Ok(Ready { frame, warm, alone })
        });
        one
    }

    /// The corners in a state under `loads` on the feet, and with the beams'
    /// weight alone; how the bases hold.
    pub fn solved(
        &self,
        state: &State,
        loads: &[FootLoad],
    ) -> Result<([Solved; 2], Bases), String> {
        let ends = self.ends(state);
        let down = ends[0];
        let ready = self.ready(state);
        let Some(Ok(Ready { frame, warm, alone })) = ready.get() else {
            return Err(match ready.get() {
                Some(Err(why)) => why.clone(),
                _ => "the frame is not ready".into(),
            });
        };
        let on =
            std::array::from_fn(|c| at_underside(&self.stand(c, down).site, &loads[self.feet[c]]));
        let (s, bases) = self.solve(frame.clone(), warm.clone(), ends, &on)?;
        Ok(([s, alone.clone()], bases))
    }

    /// The feet under `loads` on them, counted from how they stand with the
    /// beams' weight alone.
    pub fn rests(&self, state: &State, loads: &[FootLoad]) -> Result<Rests, String> {
        let [down, ..] = self.ends(state);
        let ([s, alone], bases) = self.solved(state, loads)?;
        let (moved, before) = (self.moved(&s), self.moved(&alone));
        let mut out = Rests {
            feet: vec![[0.0; 6]; 4],
            shares: vec![FootLoad::default(); 4],
            slides: bases.slides,
            full: Vec::new(),
        };
        for (c, k) in self.feet.into_iter().enumerate() {
            out.feet[k] = std::array::from_fn(|i| moved[c][i] - before[c][i]);
            let share = &s.corners[c];
            let stands = self.stand(c, down);
            out.shares[k] = at_foot(&stands.site, &share.load);
            if bases.carries[c].is_finite() {
                out.full.push(Full {
                    foot: k,
                    load: share.load.down,
                    on: (share.movement[2] - share.load.down / stands.corner.upright).max(0.0),
                });
            }
        }
        Ok(out)
    }

    /// The shorter side of its pads, m.
    pub fn side(&self) -> f64 {
        let sides = self.stands[0][0].corner.sides;
        sides[0].min(sides[1])
    }

    /// How every foot moves per movement of the corners, foot by foot.
    pub fn feet_per_corner(&self) -> SMatrix<f64, 24, 24> {
        let mut out = SMatrix::zeros();
        for (c, k) in self.feet.into_iter().enumerate() {
            let (up, foot, at) = (self.heights[k], 6 * k, 6 * c);
            for (i, j, v) in [
                (0, 0, 1.0),
                (0, 4, up),
                (1, 1, 1.0),
                (1, 3, -up),
                (2, 2, -1.0),
                (3, 3, 1.0),
                (4, 4, 1.0),
                (5, 5, 1.0),
            ] {
                out[(foot + i, at + j)] = v;
            }
        }
        out
    }

    /// What the ground under a corner resists each of its movements with, in
    /// proportion: stiff, soft.
    pub fn springs(&self, corner: usize) -> [[f64; 6]; 2] {
        [0, 1].map(|soft| {
            let c = &self.stands[corner][soft].corner;
            let third = c.sides[0].min(c.sides[1]) / 3.0;
            let twist = c.along[0].min(c.along[1]) * third * third;
            // (About x it tilts along the line.)
            [
                c.along[0],
                c.along[1],
                c.upright,
                c.turning[1],
                c.turning[0],
                twist,
            ]
        })
    }

    /// The beams in proportion, per state of the ground under them (bit by
    /// corner: soft), uncracked and cracked.
    pub fn beams(&self) -> Result<Vec<(SMatrix<f64, 24, 24>, InBeams)>, String> {
        let mut out = Vec::new();
        for cracked in [false, true]
            .into_iter()
            .take(1 + usize::from(self.cracks()))
        {
            for beds in 0..16 {
                let (ends, _) = numbered(beds << 12);
                out.push(self.frame(ends, cracked).beams_in_proportion()?);
            }
        }
        Ok(out)
    }
}

/// The movements or loads of the corners, one after the other.
pub(crate) fn all_corners(
    s: &Solved,
    of: impl Fn(&crate::frame::Share) -> [f64; 6],
) -> SVector<f64, 24> {
    let all = s.corners.each_ref().map(of);
    SVector::from_fn(|i, _| all[i / 6][i % 6])
}
