// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! How a foundation moves under the loads on it, for the calculation of the
//! structure standing on it: the movements of [`crate::movement`] and of the
//! rotation methods as shifts and turns of the structure's feet.
//!
//! Between a ground that gives as much as it can and one that gives as little
//! lies the real one, another under each foot: [`states`] are the ends to
//! calculate. In both a foot's movement is its own load's alone; what the
//! feet settle each other by evens them out, and is left out.

use ohl_foundation_model::foundation::FoundationType;
use ohl_foundation_model::ground::GroundProfile;
use ohl_foundation_model::loads::{CaseLoads, Foot, FootLoad, SupportLoads};

use crate::footings::{AtBase, Carries, Held};
use crate::methods;
use crate::movement::{HalfSpace, gaping, rise, sides};
use crate::result::Kind;
use crate::site::Site;
use crate::springs::{Body, Load as Push};
use crate::{Input, apart, sites, water_down};

/// How a foot moves: shifted, m, and turned, rad, along x, y, z (x right of
/// the line, y ahead, z up).
pub type Movement = [f64; 6];

/// What the solves of a structure on giving feet begin with in the loads.
pub const ON_GIVING: &str = "on giving feet";

/// Up to that many feet every state is calculated, 16 for four.
pub const EVERY_STATE: usize = 4;

/// The states of `feet` feet to calculate, each foot soft (true) or stiff:
/// up to [`EVERY_STATE`] all of them; for more all soft, all stiff, each foot
/// soft among stiff ones and each stiff among soft ones (not every end:
/// [`NOT_EVERY_STATE`]). One foot: soft, as stiff ground only brings it
/// nearer to standing upright, which is calculated anyway.
pub fn states(feet: usize) -> Vec<Vec<bool>> {
    if feet == 1 {
        return vec![vec![true]];
    }
    if feet <= EVERY_STATE {
        return (0..1_usize << feet)
            .rev()
            .map(|s| (0..feet).map(|k| s >> k & 1 == 1).collect())
            .collect();
    }
    let but = |one: usize, soft: bool| (0..feet).map(|k| (k == one) != soft).collect();
    [vec![true; feet], vec![false; feet]]
        .into_iter()
        .chain((0..feet).map(|k| but(k, false)))
        .chain((0..feet).map(|k| but(k, true)))
        .collect()
}

/// Said for a structure on more feet than [`EVERY_STATE`].
pub const NOT_EVERY_STATE: &str = "NOT ON THE SAFE SIDE: of the ways in which the ground can be \
     soft under some feet and stiff under others only these are calculated: all soft, all stiff, \
     each foot soft among stiff ones, each stiff among soft ones; two or more feet between can \
     strain a member more; safe once those are calculated too, or with every foot on ground of \
     the same stiffness";

/// A footing under one foot.
struct Pad<'a> {
    site: Site<'a>,
    /// From the foot down to the underside, m.
    height: f64,
    /// From the real surface down to it, m.
    deep: f64,
    soft: HalfSpace,
    stiff: Option<HalfSpace>,
    /// The least that weighs it down, and that holds it against a pull, N.
    weight: f64,
    holds: f64,
    /// Per state of the water its weight and what the ground carries; empty:
    /// no strength given.
    ground: Vec<(f64, Carries)>,
    /// The ground beside, where the base holds nothing: the words say why
    /// there is none.
    beside: Result<Body, String>,
}

enum Of<'a> {
    /// A pole or one block: the site, and its loads file with the one foot.
    Leans(Box<Site<'a>>, SupportLoads),
    Pads(Vec<Pad<'a>>),
}

/// How a structure's foundation moves under the loads on all its feet.
pub struct Law<'a> {
    foundation: &'a FoundationType,
    ground: &'a GroundProfile,
    /// The names of the feet.
    names: Vec<&'a str>,
    of: Of<'a>,
}

/// What a law says for one set of loads.
pub struct Moved {
    /// Per foot.
    pub feet: Vec<Movement>,
    /// A foot is loaded beyond what its ground holds: the movements go on
    /// as if it held, and are no answer.
    pub beyond: Option<String>,
}

/// Hands the law of `foundation` in `ground` under `feet` to `f`. The error
/// says what is missing, or that such a foundation is not calculated yet.
pub fn with_law<T>(
    foundation: &FoundationType,
    ground: &GroundProfile,
    feet: &[Foot],
    f: impl FnOnce(&Law) -> T,
) -> Result<T, String> {
    foundation.check()?;
    ground.check()?;
    let id = &foundation.id;
    let later = |what: &str| {
        Err(format!(
            "foundation {id}: how {what} gives is not yet handed to the structure's calculation; \
             solve the structure on feet that do not move"
        ))
    };
    if foundation.slab.is_some() {
        return later("a slab under all legs");
    }
    if foundation.frame.is_some() {
        return later("a frame of beams between the footings");
    }
    let loads = SupportLoads {
        format: String::new(),
        version: 0,
        software: String::new(),
        structure: String::new(),
        feet: feet.to_vec(),
        cases: vec![CaseLoads {
            case: String::new(),
            solve: String::new(),
            clause: String::new(),
            own_factor: None,
            feet: vec![FootLoad::default(); feet.len()],
            of_weight: Vec::new(),
            incomplete: Vec::new(),
            notes: Vec::new(),
        }],
        failed: Vec::new(),
        notes: Vec::new(),
    };
    let input = Input {
        foundation,
        ground,
        loads: &loads,
        rotation_limit: None,
        software: "",
    };
    let low = water_down(&input);
    let mut sites = sites(&input, low.as_ref())?;
    if sites.iter().any(|s| !s.piles().is_empty()) {
        return later("a footing on micropiles");
    }
    let of = if foundation.footing.is_some() {
        apart(&input)?;
        let pads = sites.into_iter().map(Pad::new).collect::<Result<_, _>>()?;
        Of::Pads(pads)
    } else {
        let site = sites.pop().filter(|_| sites.is_empty()).ok_or_else(|| {
            format!(
                "foundation {id} takes one foot, and the structure stands on {}",
                feet.len()
            )
        })?;
        Of::Leans(Box::new(site), loads.clone())
    };
    Ok(f(&Law {
        foundation,
        ground,
        names: feet.iter().map(|f| f.id.as_str()).collect(),
        of,
    }))
}

impl Law<'_> {
    /// Whether every foot has a highest stiffness of its ground; without one
    /// a stiff foot does not move at all.
    pub fn stiffest_given(&self) -> bool {
        match &self.of {
            Of::Leans(..) => true,
            Of::Pads(p) => p.iter().all(|p| p.stiff.is_some()),
        }
    }

    /// How the feet move under `loads`, those `soft` on ground that gives as
    /// much as it can, the others on ground that gives as little.
    pub fn moves(&self, soft: &[bool], loads: &[FootLoad]) -> Result<Moved, String> {
        match &self.of {
            Of::Leans(site, file) => {
                let mut file = file.clone();
                file.cases[0].feet = loads.to_vec();
                let input = Input {
                    foundation: self.foundation,
                    ground: self.ground,
                    loads: &file,
                    rotation_limit: None,
                    software: "",
                };
                Ok(Moved {
                    feet: vec![leans(site, &input)?],
                    beyond: None,
                })
            }
            Of::Pads(pads) => {
                let mut beyond = Vec::new();
                let mut feet = Vec::with_capacity(pads.len());
                for ((pad, load), soft) in pads.iter().zip(loads).zip(soft) {
                    let named = |why: String| format!("foot {}: {why}", self.names[pad.site.index]);
                    feet.push(if *soft {
                        pad.soft(load).map_err(named)?
                    } else {
                        pad.stiff(load)
                    });
                    beyond.extend(pad.beyond(load).map(named));
                }
                Ok(Moved {
                    feet,
                    beyond: (!beyond.is_empty()).then(|| format!("{}. {LATER}", beyond.join("; "))),
                })
            }
        }
    }

    /// What it takes for granted.
    pub fn taken(&self) -> Vec<&'static str> {
        match &self.of {
            Of::Leans(..) => vec![LEANS],
            Of::Pads(p) => {
                let mut out = vec![PADS, NEIGHBOURS];
                out.push(if self.stiffest_given() { STIFF } else { HELD });
                if p.iter().any(|p| p.ground.is_empty()) {
                    out.push(NO_STRENGTH);
                }
                out
            }
        }
    }
}

const LEANS: &str = "the foundation leans by the largest tilt its methods give for these loads, \
     put the way the overturning moment acts (safe side): the pole that bends in ground that gives \
     way, the stiff body on springs, a block as published too. How far it shifts sideways or \
     settles does nothing to a structure on one foot, and is left out";

const PADS: &str = "each footing settles, rises, tilts and shifts as a stiff body under its own \
     foot's loads; the steel foot moves by the shift of the underside and by the tilt times its \
     height above it. Shift: Pais and Kausel 1988 in NIST GCR 12-917-21 (2012), table 2-2a, for a \
     pad on the surface, over the part of the base still pressed. A footing whose base slides, holds \
     no moment, or presses too much at its edge while the leg pulls, moves between the springs of \
     the ground beside it";

const NEIGHBOURS: &str = "what the feet settle each other by is left out: it evens them out, and a \
     structure on a square base leans less by it (safe side); one whose feet stand much closer in \
     one direction than in the other can lean up to about a tenth more in the other";

const STIFF: &str = "a stiff foot has the highest stiffness to be expected of its ground and, \
     pulled, rises as little as it would settle; the footing's depth in the ground, which makes it \
     stiffer still, is left out: safe with a highest stiffness (`stiffness_upper`) that covers it";

const HELD: &str = "a stiff foot does not move at all, as no highest stiffness of the ground is \
     given (`stiffness_upper`): safe side, the differences between the feet come out too large";

const NO_STRENGTH: &str = "NOT ON THE SAFE SIDE: the ground's strength is not given, so whether it \
     still holds a foot at the load found is not looked at here, and its movement would be larger \
     beyond that; safe once a friction angle or an undrained shear strength is given";

/// Said with a foot loaded beyond what holds it.
const LATER: &str = "How a foot goes on moving beyond that, and what the others then take, is not \
     calculated yet: no result on giving feet; the loads on feet that do not move are checked. \
     Which foot gets there first depends on the ground values assumed: it is no prediction of \
     which one gives way";

/// The tilt of a pole or a block: the largest of its methods', the way the
/// overturning moment acts.
fn leans(site: &Site, input: &Input) -> Result<Movement, String> {
    let load = input.loads.cases[0].feet[0];
    let [x, y] = site.moment_at(&load, site.depth);
    if x.hypot(y) == 0.0 {
        return Ok([0.0; 6]);
    }
    let mut largest: Option<f64> = None;
    let mut missing = Vec::new();
    for m in methods::rotations(site, input) {
        debug_assert_eq!(m.kind, Kind::Rotation);
        missing.extend(m.missing.iter().cloned());
        let Some(c) = m.cases.first() else { continue };
        if c.no_resistance {
            return Err(format!(
                "the ground does not hold the foundation under the loads of the leaning structure \
                 ({})",
                c.notes.last().map_or(m.title, |n| n.as_str())
            ));
        }
        largest = largest.into_iter().chain(c.tilt()).reduce(f64::max);
    }
    let tilt = largest.ok_or_else(|| {
        format!(
            "how far it leans is not known: missing {}",
            missing.join(", ")
        )
    })?;
    let by = tilt / x.hypot(y);
    Ok([0.0, 0.0, 0.0, x * by, y * by, 0.0])
}

impl<'a> Pad<'a> {
    fn new(site: Site<'a>) -> Result<Self, String> {
        let words = |m: ohl_foundation_model::origin::Missing| m.to_string();
        let (soft, _) = site.half_space().map_err(words)?;
        let held = (site.waters().map(Held::of)).collect::<Result<Vec<_>, _>>();
        let held = held.map_err(words)?;
        let least = |f: fn(&Held) -> f64| held.iter().map(f).fold(f64::INFINITY, f64::min);
        let ground = (site.waters().zip(&held))
            .map(|(s, h)| Ok((h.weight(), Carries::of(s)?.0)))
            .collect::<Result<_, ohl_foundation_model::origin::Missing>>()
            .unwrap_or_default();
        Ok(Self {
            height: site.foot + site.top + site.depth,
            deep: site.top + site.depth,
            soft,
            stiff: site.stiffest(site.depth).ok(),
            weight: least(Held::weight),
            holds: least(Held::uplift),
            ground,
            beside: site
                .dug_away()
                .and_then(|gone| sides(&site, gone).map_err(words)),
            site,
        })
    }

    /// The foot's movement from the underside's shift and tips, both right of
    /// the line and along it, and its rise.
    fn foot(&self, shift: [f64; 2], tips: [f64; 2], up: f64) -> Movement {
        let [x, y] = [0, 1].map(|i| shift[i] + tips[i] * self.height);
        [x, y, up, -tips[1], tips[0], 0.0]
    }

    fn stiff(&self, load: &FootLoad) -> Movement {
        let Some(ground) = self.stiff else {
            return [0.0; 6];
        };
        let plan = self.site.plan;
        let b = AtBase::new(&self.site, load, 0.0);
        let (along, turning) = (ground.along(plan), ground.turning(plan));
        self.foot(
            [0, 1].map(|i| b.push[i] / along[i]),
            [0, 1].map(|i| b.moment[i] / turning[i]),
            -b.down / ground.upright(plan),
        )
    }

    fn soft(&self, load: &FootLoad) -> Result<Movement, String> {
        let plan = self.site.plan;
        let pull = load.uplift();
        let up = if pull > 0.0 {
            self.deep * rises(pull / self.holds)
        } else {
            -load.compression() / self.soft.upright(plan)
        };
        let b = AtBase::new(&self.site, load, self.weight);
        if b.push == [0.0; 2] && b.moment == [0.0; 2] {
            return Ok(self.foot([0.0; 2], [0.0; 2], up));
        }
        let far = |m: &Movement| m[0].hypot(m[1]);
        // (What of a pulled foot's weights still presses can be too much for
        // the ground there: the ground beside is left to hold it then.)
        let gives_way = pull > 0.0 && self.too_much(load).is_some();
        let on_base = (self.on_base(&b).filter(|_| !gives_way)).map(|(s, t)| self.foot(s, t, up));
        let beside = self.between(load).map(|(s, t)| self.foot(s, t, up));
        match (on_base, beside) {
            (Some(a), Ok(b)) => Ok(if far(&b) < far(&a) { b } else { a }),
            (Some(a), Err(_)) => Ok(a),
            (None, Ok(b)) => Ok(b),
            (None, Err(why)) => Err(format!(
                "its base does not hold it (nothing presses there, it slides, or the edge gives way), \
                 and the ground beside does not either: {why}"
            )),
        }
    }

    /// Shift and tips of the underside on the ground below alone; none: it
    /// slides, or does not press.
    fn on_base(&self, b: &AtBase) -> Option<([f64; 2], [f64; 2])> {
        let plan = self.site.plan;
        if b.down <= 0.0 {
            return None;
        }
        let off = b.off();
        let more = gaping(plan, off)?;
        let along = b.push[0].hypot(b.push[1]);
        if (self.ground.iter()).any(|(_, g)| along > g.along(plan, b)) {
            return None;
        }
        // What of each side is still pressed, as of a strip on springs.
        let pressed = [0, 1].map(|i| plan[i].min(3.0 * (plan[i] / 2.0 - off[i].abs())));
        let (k, turning) = (self.soft.along(pressed), self.soft.turning(plan));
        Some((
            [0, 1].map(|i| b.push[i] / k[i]),
            [0, 1].map(|i| b.moment[i] / turning[i] * more[i]),
        ))
    }

    /// The same between the springs of the ground beside alone.
    fn between(&self, load: &FootLoad) -> Result<([f64; 2], [f64; 2]), String> {
        let body = self.beside.as_ref().map_err(Clone::clone)?;
        let state = body.solve(&Push {
            force: [load.force[0], load.force[1]],
            down: 0.0,
            moment: self.site.moment_at(load, self.site.depth),
        })?;
        let (at, above) = (
            state.shift(self.site.depth),
            state.shift(self.site.depth - 1.0),
        );
        Ok((at, [0, 1].map(|i| above[i] - at[i])))
    }

    /// Why the ground does not hold it under `load`, by the resistances the
    /// calculator gives, without any factor.
    fn beyond(&self, load: &FootLoad) -> Option<String> {
        let pull = load.uplift();
        if pull > self.holds {
            return Some(format!(
                "pulled by {:.0} kN, and it holds {:.0} kN",
                pull / 1e3,
                self.holds / 1e3
            ));
        }
        if pull > 0.0 {
            return None;
        }
        self.too_much(load).map(|[down, most]| {
            format!(
                "pressed on the ground with {:.0} kN, which carries {:.0} kN there",
                down / 1e3,
                most / 1e3
            )
        })
    }

    /// The push on the ground under it and what that carries, where the push
    /// is the larger, N.
    fn too_much(&self, load: &FootLoad) -> Option<[f64; 2]> {
        self.ground.iter().find_map(|(weight, ground)| {
            let b = AtBase::new(&self.site, load, *weight);
            let most = ground.most(self.site.plan, &b);
            (b.down > 0.0 && b.down > most).then(|| [b.down, most.max(0.0)])
        })
    }
}

/// The rise over the depth at a share of the resistance, straight on beyond
/// all of it.
fn rises(share: f64) -> f64 {
    let at = |s: f64| rise(s).unwrap_or(f64::INFINITY);
    if share <= 1.0 {
        at(share)
    } else {
        at(1.0) + (share - 1.0) * (at(1.0) - at(1.0 - 1e-6)) / 1e-6
    }
}
