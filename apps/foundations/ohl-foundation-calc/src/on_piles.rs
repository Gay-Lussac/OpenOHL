// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! A footing on micropiles as the structure's calculation takes it
//! ([`crate::giving`]): how the foot moves under its load where everything
//! that gives does so as much as it can, and what is beyond what the piles
//! hold.

use ohl_foundation_model::loads::FootLoad;

use crate::bending::{self, Softest};
use crate::carried::Strength;
use crate::giving::Movement;
use crate::group::Group;
use crate::piled::Piled;
use crate::site::Site;

/// A footing on micropiles under one foot.
pub(crate) struct OnPiles<'a> {
    site: Site<'a>,
    /// From the foot down to the underside, m.
    height: f64,
    /// Per state of the water the pad and its piles, and how the pad stands
    /// under the weights alone.
    waters: Vec<(Piled, Group, [f64; 6])>,
    softest: Softest,
    /// Per pile the least of what the ground, its steel and its grout hold,
    /// pulled and pushed, N.
    holds: Vec<[f64; 2]>,
    /// What all of it holds against an upright pull, N.
    pub uplift: f64,
    /// The ground under the pad is counted on: the piles alone do not hold
    /// it upright.
    pub on_bed: bool,
}

impl<'a> OnPiles<'a> {
    /// The error says what is missing.
    pub fn new(site: Site<'a>) -> Result<Self, String> {
        let words = |m: ohl_foundation_model::origin::Missing| m.to_string();
        let piled: Vec<Piled> = (Piled::waters(&site).map_err(words)?.into_iter())
            .map(|(_, p)| p)
            .collect();
        let plan = piled[0].plan();
        let softest = Softest::new(&site, &plan).map_err(words)?;
        let steel = (bending::buckling(&site, &piled[0]).map_err(words)?).carries;
        let holds = (piled[0].bonds().zip(&steel))
            .map(|(bond, steel)| [0, 1].map(|i| bond[i].min(steel[i])))
            .collect();
        let uplift = (site.waters().zip(&piled))
            .map(|(s, p)| Ok(p.uplift(s).map_err(words)?.0))
            .collect::<Result<Vec<f64>, String>>()?;
        let bare = Group {
            bed: None,
            ..piled[0].group().clone()
        };
        let on_bed = !softest.stands(&bare);
        if on_bed && piled[0].group().bed.is_none() {
            return Err(
                "its piles alone do not hold it upright, and nothing is known of the ground under \
                        its pad (a subgrade modulus, page Ground layers; that it carries its \
                        share, page Measures, *The ground under the pad*, `pad_carries`)"
                    .into(),
            );
        }
        let waters = (site.waters().zip(piled))
            .map(|(s, p)| {
                let group = if on_bed {
                    p.group().clone()
                } else {
                    bare.clone()
                };
                let alone = (softest.moved(&group, &p.load(s, &FootLoad::default())))
                    .map_err(|why| format!("under its own weight: {why}"))?;
                Ok((p, group, alone.movement))
            })
            .collect::<Result<_, String>>()?;
        Ok(Self {
            height: site.foot + site.top + site.depth,
            waters,
            softest,
            holds,
            uplift: uplift.into_iter().fold(f64::INFINITY, f64::min),
            on_bed,
            site,
        })
    }

    /// How the foot moves under `load`, counted from where the weights alone
    /// have it; and why that is no answer, where the piles do not hold it.
    pub fn moves(&self, load: &FootLoad) -> Result<(Movement, Option<String>), String> {
        let mut beyond = (load.uplift() > self.uplift).then(|| {
            format!(
                "pulled by {:.0} kN, and it holds {:.0} kN",
                load.uplift() / 1e3,
                self.uplift / 1e3
            )
        });
        let mut out = [0.0_f64; 6];
        for (site, (p, group, before)) in self.site.waters().zip(&self.waters) {
            let at = p.load(site, load);
            let shares = match self.softest.moved(group, &at) {
                Ok(s) => s,
                // (Rounds of structure and ground pass here: a movement all
                // the same, in proportion.)
                Err(why) => {
                    let s = self.softest.in_proportion(group, &at)?;
                    beyond.get_or_insert(why);
                    s
                }
            };
            if let Some(why) = p.beyond(&shares, &self.holds) {
                beyond.get_or_insert(why);
            }
            let [right, ahead, down, x, y, z] =
                std::array::from_fn(|i| shares.movement[i] - before[i]);
            let up = self.height;
            let foot = [right + y * up, ahead - x * up, 0.0 - down, x, y, z];
            for (o, m) in out.iter_mut().zip(foot) {
                if m.abs() > o.abs() {
                    *o = m;
                }
            }
        }
        Ok((out, beyond))
    }

    /// The most that can press on it, whatever else acts, N: all piles at
    /// what each holds and the ground under the whole pad besides, which is
    /// more than they do together.
    pub fn pressed(&self) -> f64 {
        let ground = Strength::of(self.site.waters()).unwrap_or_default();
        self.holds.iter().map(|h| h[1]).sum::<f64>() + ground.evenly(&self.site)
    }
}
