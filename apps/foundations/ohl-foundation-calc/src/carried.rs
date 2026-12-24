// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! How far a footing can be pressed until the ground under it gives way: the
//! calculator's resistance ([`crate::footings`]) without any factor, beside
//! the sideways force and the moment it has. Shared by separate footings and
//! by tied ones ([`crate::giving`], [`crate::framed`]).

use ohl_foundation_model::loads::FootLoad;
use ohl_foundation_model::origin::Missing;

use crate::footings::{AtBase, Carries, Held};
use crate::frame::{Corner, Load};
use crate::framed::at_foot;
use crate::site::Site;

/// The share of what the ground carries at which a tied footing counts as
/// being at its resistance: what the frame gives it beyond, so that it still
/// has a movement (`frame`), never gets it above all of that.
const TAKES: f64 = 0.99;
/// How far it may go down, over what it had at all its ground carries: past
/// that nothing takes over from it.
const FAR: f64 = 10.0;

/// The strength of the ground under a footing, per state of the water with
/// what weighs the footing down, N; empty: none given.
#[derive(Default)]
pub(crate) struct Strength(pub Vec<(f64, Carries)>);

impl Strength {
    /// Of `waters`, the same site in every state of the water.
    pub fn of<'s, 'a: 's>(waters: impl Iterator<Item = &'s Site<'a>>) -> Result<Self, Missing> {
        waters
            .map(|s| Ok((Held::of(s)?.weight(), Carries::of(s)?.0)))
            .collect::<Result<_, _>>()
            .map(Self)
    }

    /// The most that can press on it in its middle, not pushed sideways, N.
    pub fn evenly(&self, site: &Site) -> f64 {
        let even = AtBase {
            down: 1.0,
            push: [0.0; 2],
            moment: [0.0; 2],
        };
        (self.0.iter())
            .map(|(weight, ground)| ground.most(site.plan, &even) - weight)
            .fold(f64::INFINITY, f64::min)
            .max(0.0)
    }

    /// The push on the ground under it and what that carries, where the push
    /// is the larger, N.
    pub fn too_much(&self, site: &Site, load: &FootLoad) -> Option<[f64; 2]> {
        self.0.iter().find_map(|(weight, ground)| {
            let b = AtBase::new(site, load, *weight);
            let most = ground.most(site.plan, &b);
            (b.down > 0.0 && b.down > most).then(|| [b.down, most.max(0.0)])
        })
    }

    /// The most that can press on it beside the sideways force and the
    /// moment of `load`, N; none: those are too much whatever presses.
    pub fn pressed(&self, site: &Site, load: &FootLoad) -> Option<f64> {
        const STEPS: u32 = 60;
        let most = self.evenly(site);
        if !most.is_finite() {
            return Some(most);
        }
        let holds = |down: f64| {
            let mut l = *load;
            l.force[2] = 0.0 - down;
            self.too_much(site, &l).is_none()
        };
        if holds(most) {
            return Some(most);
        }
        let (mut low, step) = (most, most / f64::from(STEPS));
        // (Pressed less it tips, pressed more the ground gives way: the
        // upper end of what lies between.)
        for _ in 0..STEPS {
            low = (low - step).max(0.0);
            if holds(low) {
                let mut high = low + step;
                for _ in 0..40 {
                    let mid = 0.5 * (low + high);
                    if holds(mid) {
                        low = mid;
                    } else {
                        high = mid;
                    }
                }
                return Some(low);
            }
        }
        None
    }

    /// Lets a tied footing under `load` at its underside take less from now on,
    /// where its ground carries less than that. Weights and load together and
    /// the moment get less by the same share, so that it is pressed as far off
    /// its middle as before; as it goes down on that the beams tip it farther,
    /// and it takes less of the moment alone: ground that gives way holds that
    /// no better than the load. Never more again, so that the turns that ask
    /// for it end.
    pub fn lowers(&self, site: &Site, corner: &mut Corner, load: &Load) -> Lowered {
        const STEPS: u32 = 60;
        // (Pulled its ground may give way under one edge: that is no push.)
        let over = |l: &Load| self.too_much(site, &at_foot(site, l)).is_some();
        if load.down <= 0.0 || !over(load) {
            return Lowered::No;
        }
        if corner.far(load.down) > FAR {
            return Lowered::Lost;
        }
        let weight = corner.weight;
        let presses = weight + load.down;
        let by = |share: f64, tips: f64| Load {
            down: share * presses - weight,
            moment: [
                share * tips * load.moment[0],
                share * tips * load.moment[1],
                load.moment[2],
            ],
            ..*load
        };
        // The largest share of it that its ground carries.
        let most = |of: &dyn Fn(f64) -> Load| {
            let holds = |share: f64| {
                let l = of(share);
                l.down > 0.0 && !over(&l)
            };
            let step = 1.0 / f64::from(STEPS);
            let mut low = (1..STEPS)
                .rev()
                .map(|n| f64::from(n) * step)
                .find(|share| holds(*share))?;
            let mut high = low + step;
            for _ in 0..30 {
                let mid = 0.5 * (low + high);
                if holds(mid) {
                    low = mid;
                } else {
                    high = mid;
                }
            }
            Some(TAKES * low)
        };
        let softer = |corner: &mut Corner, share: f64| {
            for t in &mut corner.turning {
                *t *= share;
            }
        };
        // At its resistance already, and tipped farther by going down: its
        // moment is what it takes less of.
        if corner.carries.is_finite()
            && let Some(tips) = most(&|tips| by(1.0, tips))
        {
            softer(corner, tips);
            return Lowered::Less;
        }
        if let Some(share) = most(&|share| by(share, 1.0)) {
            softer(corner, share);
            corner.carries = corner.carries.min(by(share, 1.0).down);
            return Lowered::Less;
        }
        // (Too far off its middle, or pushed aside too much.)
        if most(&|share| by(share, 0.0)).is_none() {
            return Lowered::Lost;
        }
        softer(corner, 0.5);
        corner.carries = corner.carries.min(load.down);
        Lowered::Less
    }
}

/// What came of asking a tied footing's ground whether it carries its load.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Lowered {
    /// It does.
    No,
    /// It does not, and takes less from now on.
    Less,
    /// It does not, and takes nothing that would hold: pushed aside too much
    /// for any load, or sinking on and on.
    Lost,
}
