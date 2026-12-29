// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Footings tied to a frame by beams ([`crate::frame`]) put to work under a
//! structure's load cases.
//!
//! All four feet of a load case go into one solve, for every pair of ends of
//! what is not known well (`State`). Each footing is then held against
//! **its share**, what the frame leaves it, by the methods of a separate
//! footing; the structure as a whole against the loads of its legs, because
//! forces between footings cancel there.

use std::ops::Range;

use ohl_core::units::{Length, STANDARD_GRAVITY};
use ohl_foundation_model::foundation::{self, FoundationType, TiedFeet};
use ohl_foundation_model::loads::{CaseLoads, FootLoad, StandsOn, SupportLoads};
use ohl_foundation_model::origin::Missing;
use ohl_foundation_model::units::WATER;

use crate::carried::{Lowered, Strength};
use crate::column::SAID;
use crate::footings::{self, Held};
use crate::frame::{
    Base, Beam, Bed, Corner, Forces, Frame, Load, Pulled, STIFFER, Solved, Station, Warm,
};
use crate::methods::{Method, neutral, not_safe, safe};
use crate::movement::{self, HalfSpace, Moves};
use crate::result::{
    Assumption, BeamBent, BeamEnd, BeamForces, CaseResult, Demand, FootResult, Kind, MethodResult,
    Value,
};
use crate::search::in_parallel;
use crate::site::Site;
use crate::tied::Ties;
use crate::wide::{self, Tilted};
use crate::{Input, value};

/// The method of the forces in the beams.
pub const FORCES: &str = "frame-forces";
/// That of the ground below them.
pub const BEARING: &str = "frame-bearing";

/// The corners of a frame in plan by x and y, and the beams between them where
/// all four are tied.
const CORNERS: [[bool; 2]; 4] = [[false, false], [true, false], [true, true], [false, true]];
const BEAMS: [([usize; 2], bool); 4] = [
    ([0, 1], false),
    ([1, 2], true),
    ([3, 2], false),
    ([0, 3], true),
];

/// Which feet the beams of `f` tie.
pub(crate) fn tied_by(f: &FoundationType) -> TiedFeet {
    f.frame
        .as_ref()
        .map_or(TiedFeet::All, foundation::Frame::tied)
}

/// The beams of `f` between its corners, and whether each runs along the line.
pub(crate) fn beams(f: &FoundationType) -> impl Iterator<Item = ([usize; 2], bool)> + use<> {
    let ties = tied_by(f);
    BEAMS.into_iter().filter(move |(_, ahead)| ties.has(*ahead))
}

/// The corners that beams tie to one body.
pub(crate) fn bodies(ties: TiedFeet) -> Vec<Vec<usize>> {
    match ties {
        TiedFeet::All => vec![vec![0, 1, 2, 3]],
        TiedFeet::Along => vec![vec![0, 3], vec![1, 2]],
        TiedFeet::Across => vec![vec![0, 1], vec![3, 2]],
    }
}

/// How far the feet may be from the corners of a rectangle, m.
const OFF: f64 = 1e-3;

/// One of the ends between which the truth lies.
#[derive(Debug, Clone, Copy, PartialEq)]
struct State {
    /// Per foot of the loads where the groundwater stands, one of its
    /// [`Tied::waters`]: at its highest, down at its underside (not where it
    /// stands no higher anyway) or at a level in between.
    water: [usize; 4],
    /// Per foot of the loads the ground under it as stiff as it can be, not as
    /// soft.
    stiff: [bool; 4],
    /// The beams cracked.
    cracked: bool,
    base: Base,
    /// Not all of the ground at one end, but as the structure stood on it when
    /// it gave these loads ([`CaseLoads::stands`]).
    own: bool,
    /// The footings that would press more on their ground than it carries at
    /// what it does, and the beams handing the rest to the others.
    full: bool,
}

impl State {
    /// `ground` and `water`: how they are in this state, in words.
    fn words(&self, ground: &str, water: &str) -> String {
        format!(
            "ground {ground}, beams {}, {}, water {water}",
            if self.cracked { "cracked" } else { "uncracked" },
            match self.base {
                Base::Slides => "the frame sliding on its base",
                Base::Holds => "each base holding by its friction",
                Base::Gives(_) => "each base giving with its ground",
            },
        ) + if self.full { FULL } else { "" }
    }
}

/// Said of a state in which one gives way to the ground's resistance.
const FULL: &str = ", a footing at all its ground carries, the beams handing on the rest";

/// A state with what came out of it: per foot of the loads its share.
struct Done {
    state: State,
    solved: Solved,
    /// Per foot its load on the footing, at the foot's height.
    shares: Vec<FootLoad>,
    /// Per foot whether its base holds sideways in this state (always, where
    /// the frame slides).
    holds: Vec<bool>,
    /// A footing presses more on its ground than that carries, and nothing
    /// takes over from it.
    alone: bool,
    /// What the beams bring to each corner, where they are the footing.
    ends: [Vec<BeamEnd>; 4],
    /// How the ground presses under each of them then, station by station, and
    /// the largest twist it can have.
    tilted: Vec<Vec<Tilted>>,
    most: Vec<f64>,
}

/// Every state of one load case.
struct Case {
    /// (Without what lies along the beams, once the two below are read off it:
    /// that is most of it.)
    done: Vec<Done>,
    /// Why one has no answer.
    open: Option<String>,
    /// The forces in the beams and the pressure under them (none: nothing
    /// carries them).
    forces: Option<CaseResult>,
    bearing: Option<CaseResult>,
}

/// A frame in a state, and its beams made ready for every load case (or why
/// they cannot be).
type Stood = (State, Frame, Ready);
type Ready = Result<Warm, String>;

/// A solve with the beams as they were made ready.
fn from<T>(ready: &Ready, solve: impl FnOnce(&mut Warm) -> Result<T, String>) -> Result<T, String> {
    solve(&mut ready.clone()?)
}

/// The water at its highest, of [`Tied::waters`].
const HIGH: usize = 0;
/// Down at the underside.
const LOW: usize = 1;
type Waters<'s, 'a> = [Vec<&'s Site<'a>>; 4];
/// By where the water stands, per beam under its first and its second half,
/// the pressure the ground carries, Pa.
type Carries = Vec<[[f64; 2]; 4]>;

/// What of the frame is the same in every load case.
struct Tied<'s, 'a> {
    /// Per foot its site with the water at its highest, down at the underside
    /// (the same where it stands no higher anyway) and at the levels in
    /// between.
    waters: Waters<'s, 'a>,
    /// What the ground under each carries.
    strengths: [Vec<Strength>; 4],
    /// The feet's names.
    names: [&'s str; 4],
    /// Per corner the foot on it.
    feet: [usize; 4],
    /// Which of them the beams tie.
    tied: TiedFeet,
    /// The beams' width where they are the footing, m ([`wide`]).
    wide: Option<f64>,
    frames: Vec<Stood>,
    /// The same with the ground as a load case says; why there is none.
    /// None: no load case says any.
    ties: Option<Result<Ties<'a>, String>>,
    cases: Vec<Case>,
    /// What the ground carries under the beams, and the values taken for it;
    /// what is missing. None: they do not lie on it.
    carries: Option<Result<(Carries, Vec<Value>), Missing>>,
    /// What was taken, for the results.
    inputs: Vec<Value>,
    /// What has to be given for the ends left out.
    without: Vec<String>,
}

/// The results of a foundation with a frame.
pub(crate) struct Results {
    pub feet: Vec<FootResult>,
    pub movement: MethodResult,
    pub frame: Vec<MethodResult>,
    pub not_calculated: Vec<String>,
}

/// The feet by corner, where they stand on those of a rectangle along and
/// across the line, all at one height.
pub(crate) fn on_corners(loads: &SupportLoads) -> Result<[usize; 4], String> {
    let feet = &loads.feet;
    let refuse = |why: &str| {
        Err(format!(
            "structure {}: a frame ties four feet at the corners of a rectangle along and across \
             the line; {why}",
            loads.structure
        ))
    };
    if feet.len() != 4 {
        return refuse(&format!("it stands on {}", feet.len()));
    }
    let ends = |i: usize| {
        let of = feet.iter().map(|f| f.position[i]);
        (
            of.clone().fold(f64::INFINITY, f64::min),
            of.fold(f64::NEG_INFINITY, f64::max),
        )
    };
    let (x, y, z) = (ends(0), ends(1), ends(2));
    if z.1 - z.0 > OFF {
        return refuse("its feet stand at different heights");
    }
    let mut out = [usize::MAX; 4];
    for (at, [right, ahead]) in out.iter_mut().zip(CORNERS) {
        let to = [if right { x.1 } else { x.0 }, if ahead { y.1 } else { y.0 }];
        let near = |k: &usize| (0..2).all(|i| (feet[*k].position[i] - to[i]).abs() <= OFF);
        match (0..4).find(near) {
            Some(k) => *at = k,
            None => return refuse("its feet do not"),
        }
    }
    Ok(out)
}

/// Whether a foundation with a frame can be calculated under `loads`, and
/// what of its beams hangs on each footing or lies on the ground, put on the
/// `sites`.
pub(crate) fn prepare(sites: &mut [Site], input: &Input) -> Result<(), String> {
    on_corners(input.loads)?;
    let footing = input.foundation.footing.as_ref();
    if footing.is_some_and(|f| !f.piles.is_empty()) {
        return Err(format!(
            "foundation {}: a frame on footings with micropiles is not calculated yet",
            input.foundation.id
        ));
    }
    for site in sites {
        weights(site, input)?;
        for other in (site.low.as_deref_mut().into_iter()).chain(&mut site.levels) {
            weights(other, input)?;
        }
    }
    Ok(())
}

fn weights(site: &mut Site, input: &Input) -> Result<(), String> {
    // (A weight missing is said by the methods.)
    let (mut hangs, mut lies) = (0.0, 0.0);
    let ties = tied_by(site.foundation());
    for ahead in [false, true].into_iter().filter(|a| ties.has(*a)) {
        for b in beds_of(site, input, ahead, None)?.unwrap_or_default() {
            let half = b.weight * (b.to - b.from) / 2.0;
            *if b.springs > 0.0 {
                &mut lies
            } else {
                &mut hangs
            } += half;
        }
    }
    (site.hangs, site.lies) = (hangs, lies);
    // (One beam each way, or one alone.)
    let beams = if ties == TiedFeet::All { 2.0 } else { 1.0 };
    site.tied = (site.foundation().frame.as_ref()).map_or(0.0, |f| beams * f.width.si());
    Ok(())
}

/// Where a beam leaves a footing, from its middle, m; and whether that is at
/// the pad's face or, above the pad, at the chimney's.
fn leaves(site: &Site, ahead: bool) -> (f64, bool) {
    let Some(f) = &site.foundation().frame else {
        return (0.0, true);
    };
    let (top, chimney) = site.chimney();
    let at_pad = f.underside.si() > site.top + top + 1e-9;
    let side = if at_pad {
        site.plan[usize::from(ahead)]
    } else {
        chimney
    };
    (side / 2.0, at_pad)
}

/// The axis of a beam above the underside of the footing at `site`, m.
fn axis(site: &Site) -> f64 {
    (site.foundation().frame.as_ref()).map_or(0.0, |f| {
        site.top + site.depth - f.underside.si() + f.height.si() / 2.0
    })
}

/// The parts of a beam from face to face as if the ground at `site` were
/// under all of it ([`between`]), its springs by the ground's stiffness in one dimension (`upper`: the highest; none: 1 N/m² for any,
/// only to tell what lies from what hangs). A weight missing: an error inside.
pub(crate) fn beds_of(
    site: &Site,
    input: &Input,
    ahead: bool,
    upper: Option<bool>,
) -> Result<Result<Vec<Bed>, Missing>, String> {
    let Some(f) = &site.foundation().frame else {
        return Ok(Ok(Vec::new()));
    };
    let of = |k: fn(f64, f64) -> f64, start: f64| {
        (input.loads.feet.iter())
            .map(|f| f.position[usize::from(ahead)])
            .fold(start, k)
    };
    let apart = of(f64::max, f64::NEG_INFINITY) - of(f64::min, f64::INFINITY);
    let (stiff, at_pad) = leaves(site, ahead);
    let long = apart - 2.0 * stiff;
    let over = site.plan[usize::from(ahead)] / 2.0 - stiff;
    if long - 2.0 * over <= 1e-6 {
        return Err(format!(
            "foundation {}: no beam fits between its footings, {apart:.2} m from middle to middle",
            input.foundation.id
        ));
    }
    Ok((|| {
        let (width, under) = (f.width.si(), f.underside.si());
        let top = under - f.height.si();
        let below = |z: f64| (z - site.top).max(0.0);
        let density = (input.foundation.concrete.as_ref())
            .and_then(|c| c.density)
            .ok_or_else(|| Missing {
                what: "density of its concrete".into(),
                of: format!("foundation {}", input.foundation.id),
            })?;
        let wet = under - site.water.unwrap_or(f64::INFINITY).clamp(top, under);
        let concrete = width * (f.height.si() * density.si() * STANDARD_GRAVITY - wet * WATER.si());
        let above = width * site.over(below(top))?;
        // (Over a pad the ground is in the footing's weight, and the beam
        // takes the place of some.)
        let instead = width * (site.over(below(under))? - site.over(below(top))?);
        // (On falling ground it can stand free.)
        let springs = if !f.on_ground || under <= 0.0 {
            0.0
        } else if let Some(upper) = upper {
            let ground = if upper {
                site.stiffest(below(under))?
            } else {
                site.half_space_below(below(under))?.0
            };
            let long = long - 2.0 * over;
            ground.upright([width, long]) / long
        } else {
            1.0
        };
        let on_pad = |from: f64, to: f64| Bed {
            from,
            to,
            springs: 0.0,
            weight: (concrete - instead).max(0.0),
        };
        let free = Bed {
            from: over,
            to: long - over,
            springs,
            weight: concrete + above,
        };
        Ok(if at_pad || over < 1e-9 {
            vec![Bed {
                from: 0.0,
                to: long,
                ..free
            }]
        } else {
            vec![on_pad(0.0, over), free, on_pad(long - over, long)]
        })
    })())
}

/// A beam between two footings from what it would be with the ground of the
/// one and of the other: up to its middle on the one's, from there on the
/// other's. And whether they differ.
pub(crate) fn between(one: Vec<Bed>, other: Vec<Bed>) -> (Vec<Bed>, bool) {
    if one == other {
        return (one, false);
    }
    let half = one.last().map_or(0.0, |b| b.to) / 2.0;
    let first = (one.into_iter().filter(|b| b.from < half)).map(|b| Bed {
        to: b.to.min(half),
        ..b
    });
    let second = (other.into_iter().filter(|b| b.to > half)).map(|b| Bed {
        from: b.from.max(half),
        ..b
    });
    (first.chain(second).collect(), true)
}

/// The torsion constant of a rectangle, m⁴: the exact series for a prism
/// twisted without its ends being held (own derivation, Prandtl's stress
/// function).
fn torsion(one: f64, other: f64) -> f64 {
    use std::f64::consts::PI;
    let (a, b) = (one.max(other), one.min(other));
    let sum: f64 = (0..60)
        .map(|k| {
            let n = 2.0 * f64::from(k) + 1.0;
            (n * PI * a / (2.0 * b)).tanh() / n.powi(5)
        })
        .sum();
    a * b.powi(3) / 3.0 * (1.0 - 192.0 * b / (PI.powi(5) * a) * sum)
}

/// What the beams of a frame have over their section, uncracked.
pub(crate) struct Sections {
    /// Their bending stiffness upright and level, N·m².
    bends: [f64; 2],
    /// Along the axis, N.
    axial: f64,
    /// Against twist, N·m².
    twist: f64,
}

impl Sections {
    pub fn of(input: &Input) -> Result<Self, Missing> {
        let missing = |what: &str| Missing {
            what: what.into(),
            of: format!("frame of foundation {}", input.foundation.id),
        };
        let f = (input.foundation.frame.as_ref()).ok_or_else(|| missing("beams"))?;
        let elasticity = (f.elasticity.as_ref())
            .ok_or_else(|| missing("elasticity of its concrete"))?
            .value
            .si();
        let (width, height) = (f.width.si(), f.height.si());
        Ok(Self {
            bends: [
                elasticity * width * height.powi(3) / 12.0,
                elasticity * height * width.powi(3) / 12.0,
            ],
            axial: elasticity * (width * height),
            twist: elasticity / 2.0 * torsion(width, height),
        })
    }

    /// The beam of `BEAMS` that leaves the footing at `site`, over `beds`
    /// ([`between`]), with the share `cracked` left of its stiffness (none:
    /// uncracked).
    pub fn beam(
        &self,
        (ends, ahead): ([usize; 2], bool),
        site: &Site,
        (beds, differ): &(Vec<Bed>, bool),
        cracked: Option<f64>,
    ) -> Beam {
        let left = cracked.unwrap_or(1.0);
        Beam {
            ends,
            ahead,
            stiff: leaves(site, ahead).0,
            height: axis(site),
            beds: beds.clone(),
            differ: *differ,
            bending: self.bends.map(|b| b * left),
            axial: self.axial * left,
            // (A cracked beam gives way to a twist.)
            twist: if cracked.is_none() { self.twist } else { 0.0 },
        }
    }
}

/// Whether the water can stand as high over the underside of each footing, and
/// how high it can over each, m.
fn level(waters: &Waters) -> (bool, [f64; 4]) {
    let over = waters.each_ref().map(|of| {
        let s = of[HIGH];
        let deep = s.top + s.depth;
        s.water.map_or(0.0, |w| (deep - w).max(0.0))
    });
    let least = over.iter().copied().fold(f64::INFINITY, f64::min);
    let most = over.iter().copied().fold(0.0, f64::max);
    (most - least < SAID, over)
}

/// Every way to pick some of the four feet, none first.
fn every_way() -> impl Iterator<Item = [bool; 4]> {
    (0..16_u8).map(|n| std::array::from_fn(|k| n >> k & 1 == 1))
}

/// Where the water stands under each foot in the states of a frame: high under
/// all and down under all that stand in it; where it does not stand as high
/// over the underside of each, also down under some alone, and where it does,
/// at the levels in between under all.
fn patterns(waters: &Waters) -> Vec<[usize; 4]> {
    let (level, over) = level(waters);
    let wet = over.map(|o| o > 0.0);
    let ends = every_way().filter(|low| {
        let alike = *low == [false; 4] || *low == wet;
        // (Never down where it is down already.)
        let there = low.iter().zip(wet).all(|(low, wet)| wet || !low);
        there && (alike || !level)
    });
    let between = (LOW + 1..waters[0].len()).map(|k| [k; 4]);
    (ends.map(|low| low.map(|low| if low { LOW } else { HIGH })))
        .chain(between)
        .collect()
}

/// Under which feet the ground is stiff in the states of a frame with this
/// `water`: under none and under all; every way round too where it is at its
/// highest under all four, or down under all that stand in it; where it is high
/// under some of them alone, also stiff just there, and soft just there. (With
/// every way for each water, the forces were at most 2 % larger.)
fn stiff_under(waters: &Waters, water: &[usize; 4]) -> Vec<[bool; 4]> {
    let ends = [[false; 4], [true; 4]];
    let wet = level(waters).1.map(|over| over > 0.0);
    // (Feet that stand in no water: either way.)
    let just = |stiff: &[bool; 4], at: usize| {
        (0..4).all(|k| !wet[k] || stiff[k] == (water[k] == at)) && !water.iter().any(|w| *w > LOW)
    };
    let each = [HIGH, LOW].map(|at| (0..4).all(|k| !wet[k] || water[k] == at));
    let some = every_way().filter(|stiff| {
        !ends.contains(stiff) && (each.contains(&true) || just(stiff, HIGH) || just(stiff, LOW))
    });
    ends.into_iter().chain(some).collect()
}

impl Done {
    /// The largest twist the beam `b` can have, where it is the footing.
    fn most_twist(&self, b: usize) -> Option<f64> {
        self.most.get(b).copied()
    }
}

impl<'s, 'a> Tied<'s, 'a> {
    fn new(sites: &'s [Site<'a>], input: &'s Input) -> Result<Self, Missing> {
        let loads = input.loads;
        let missing = |what: &str| Missing {
            what: what.into(),
            of: format!("frame of foundation {}", input.foundation.id),
        };
        let f = (input.foundation.frame.as_ref()).ok_or_else(|| missing("beams"))?;
        let sections = Sections::of(input)?;
        let feet = on_corners(loads).map_err(|_| missing("rectangle of feet"))?;
        let waters: Waters = std::array::from_fn(|k| {
            let site = &sites[k];
            let ends = [site, site.low.as_deref().unwrap_or(site)];
            ends.into_iter().chain(&site.levels).collect()
        });
        let (width, height) = (f.width.si(), f.height.si());
        let mut without = Vec::new();
        let stiffest: Result<Vec<_>, _> = sites.iter().map(|s| s.stiffest(s.depth)).collect();
        if let Err(m) = &stiffest {
            without.push(format!("{m}: calculated with the soft ground only"));
        }
        if f.cracked_share.is_none() {
            without.push(format!(
                "{}: calculated with uncracked beams only",
                missing(
                    "share of the stiffness left once the concrete has cracked (page Measures, \
                     *Stiffness left once cracked*: `cracked_share`)"
                )
            ));
        }
        let cracked = f.cracked_share.as_ref().map(|s| s.value);
        let mut frames = Vec::new();
        for water in patterns(&waters) {
            let at: [&Site; 4] = std::array::from_fn(|k| waters[k][water[k]]);
            let held = (at.iter().map(|s| Held::of(s))).collect::<Result<Vec<_>, _>>()?;
            for stiff in stiff_under(&waters, &water) {
                let all = stiffest.as_ref().ok();
                if all.is_none() && stiff != [false; 4] {
                    continue;
                }
                let mut ground = Vec::new();
                for (k, s) in at.iter().enumerate() {
                    ground.push(match all.filter(|_| stiff[k]) {
                        Some(all) => all[k],
                        None => s.half_space()?.0,
                    });
                }
                let mut beds = Vec::new();
                for (ends, ahead) in beams(input.foundation) {
                    let [one, other] = ends.map(|c| {
                        // (That beams fit was looked at first.)
                        beds_of(at[feet[c]], input, ahead, Some(stiff[feet[c]]))
                            .unwrap_or_else(|_| Ok(Vec::new()))
                    });
                    beds.push(between(one?, other?));
                }
                for share in [None, cracked]
                    .into_iter()
                    .take(1 + usize::from(cracked.is_some()))
                {
                    let frame = Frame {
                        corners: feet.map(|k| {
                            let (site, ground) = (at[k], ground[k]);
                            Corner {
                                at: [loads.feet[k].position[0], loads.feet[k].position[1]],
                                sides: site.plan,
                                upright: ground.upright(site.plan),
                                turning: ground.turning(site.plan),
                                weight: held[k].weight(),
                                holds: held[k].uplift(),
                                carries: f64::INFINITY,
                                depth: site.top + site.depth,
                                pulled: if stiff[k] {
                                    Pulled::AsPressed
                                } else {
                                    Pulled::Measured
                                },
                                rough: friction(site),
                                along: ground.along(site.plan),
                            }
                        }),
                        beams: (beams(input.foundation).zip(&beds))
                            .map(|((ends, ahead), beds)| {
                                sections.beam((ends, ahead), at[feet[ends[0]]], beds, share)
                            })
                            .collect(),
                    };
                    let warm = frame.warm();
                    for base in [Base::Slides, Base::Holds] {
                        let state = State {
                            water,
                            stiff,
                            cracked: share.is_some(),
                            base,
                            own: false,
                            full: false,
                        };
                        frames.push((state, frame.clone(), warm.clone()));
                    }
                }
            }
        }
        let mut inputs = vec![
            value("width of a beam", "", width, "m"),
            value("height of a beam", "", height, "m"),
            value(
                "bending stiffness of a beam upright, uncracked",
                "E I",
                sections.bends[0],
                "N·m²",
            ),
        ];
        if let Some(c) = cracked {
            inputs.push(value("share of it left once cracked", "", c, ""));
        }
        if let Some((_, frame, _)) = frames.first() {
            let b = &frame.beams[0];
            let softest = (frame.corners.iter()).map(|c| c.upright);
            let softest = softest.fold(f64::INFINITY, f64::min);
            for (ahead, what) in [(false, "across"), (true, "along")] {
                if let Some(b) = frame.beams.iter().find(|b| b.ahead == ahead) {
                    let name = format!("beam {what} the line between the footings");
                    inputs.push(value(&name, "", b.length(), "m"));
                }
            }
            let what = "load per settlement of a footing, soft ground";
            inputs.push(value(what, "K_z", softest, "N/m"));
            if f.on_ground {
                let springs = (frame.beams.iter())
                    .take(if b.differ { 4 } else { 1 })
                    .flat_map(|b| &b.beds)
                    .map(|b| b.springs)
                    .filter(|k| *k > 0.0);
                let springs = springs.reduce(f64::min).unwrap_or(0.0);
                let what = "springs below a beam per metre, soft ground";
                inputs.push(value(what, "", springs, "N/m²"));
            }
        }
        if let Some((_, frame, _)) = frames.iter().find(|(s, ..)| s.stiff == [true; 4]) {
            let what = "load per settlement of a footing, stiff ground";
            let stiffest = frame.corners.iter().map(|c| c.upright);
            inputs.push(value(what, "", stiffest.fold(0.0, f64::max), "N/m"));
        }
        let strengths = waters
            .each_ref()
            .map(|of| (of.iter()).map(|s| Strength::of(std::iter::once(*s)).unwrap_or_default()))
            .map(Iterator::collect);
        let mut out = Self {
            waters,
            strengths,
            names: std::array::from_fn(|k| loads.feet[k].id.as_str()),
            feet,
            tied: f.tied(),
            wide: wide::is_footing(input.foundation).then_some(width),
            frames,
            ties: (loads.cases.iter().any(|c| c.stands.is_some()))
                .then(|| Ties::new(sites, None, input)),
            cases: Vec::new(),
            carries: None,
            inputs,
            without,
        };
        out.carries = (f.on_ground).then(|| out.carried(width));
        let each: Vec<usize> = (0..loads.cases.len()).collect();
        let cases = in_parallel(&each, |k| {
            let (mut done, open) = out.case(&loads.cases[*k])?;
            let forces = Some(forces_of(&out, input, *k, &done, &open));
            let bearing = (out.carries.as_ref())
                .and_then(|c| c.as_ref().ok())
                .map(|(carries, _)| bearing_of(&out, input, *k, &done, &open, carries, width));
            for d in &mut done {
                (d.solved.beams, d.tilted) = (Vec::new(), Vec::new());
            }
            Ok(Case {
                done,
                open,
                forces,
                bearing,
            })
        });
        out.cases = cases.into_iter().collect::<Result<_, Missing>>()?;
        Ok(out)
    }

    /// What the ground carries under each beam, `width` wide.
    fn carried(&self, width: f64) -> Result<(Carries, Vec<Value>), Missing> {
        let mut inputs = Vec::new();
        let mut carries = vec![[[f64::INFINITY; 2]; 4]; self.waters[0].len()];
        for (at, of) in carries.iter_mut().enumerate() {
            for (of, beam) in of.iter_mut().zip(&self.frames[0].1.beams) {
                let pressed = |from: f64, to: f64| -> f64 {
                    (beam.beds.iter())
                        .filter(|b| b.springs > 0.0 && b.from >= from && b.to <= to)
                        .map(|b| b.to - b.from)
                        .sum()
                };
                let long = beam.length();
                let whole = pressed(0.0, long);
                let halves = [pressed(0.0, long / 2.0), pressed(long / 2.0, long)];
                for ((of, c), half) in of.iter_mut().zip(beam.ends).zip(halves) {
                    // (Out of the ground nothing presses.)
                    if beam.differ && half == 0.0 {
                        continue;
                    }
                    let site = self.waters[self.feet[c]][at];
                    let under =
                        (site.foundation().frame.as_ref()).map_or(0.0, |f| f.underside.si());
                    let depth = (under - site.top).max(0.0);
                    let (most, values) =
                        footings::strip(site.under(depth, width)?, [width, whole])?;
                    *of = most;
                    if inputs.is_empty() {
                        inputs = values;
                    }
                }
            }
        }
        Ok((carries, inputs))
    }

    /// A foot as it stands in a state.
    fn site(&self, state: &State, foot: usize) -> &'s Site<'a> {
        self.waters[foot][state.water[foot]]
    }

    /// A state in words.
    fn words(&self, state: &State) -> String {
        let named = |of: &dyn Fn(usize) -> bool| -> Option<String> {
            let named: Vec<&str> = (0..4).filter(|k| of(*k)).map(|k| self.names[k]).collect();
            (!named.is_empty()).then(|| named.join(", "))
        };
        let ground = match (named(&|k| !state.stiff[k]), named(&|k| state.stiff[k])) {
            _ if state.own => "as the structure stood on it".to_owned(),
            (Some(soft), Some(stiff)) => format!("soft under {soft} and stiff under {stiff}"),
            (None, _) => "stiff".to_owned(),
            _ => "soft".to_owned(),
        };
        if state.water[0] > LOW {
            let s = self.site(state, 0);
            let over = s.top + s.depth - s.water.unwrap_or(s.top + s.depth);
            return state.words(&ground, &format!("{over:.2} m over the undersides"));
        }
        // (Dry it is in every state.)
        let wet = |k: usize| self.waters[k][HIGH].water.is_some();
        let high = named(&|k| wet(k) && state.water[k] == HIGH);
        let down = named(&|k| wet(k) && state.water[k] == LOW);
        let water = match (high, down) {
            (Some(high), Some(down)) => {
                format!("at its highest under {high}, down at the underside under {down}")
            }
            (None, Some(_)) => "down at the underside".to_owned(),
            _ => "at its highest".to_owned(),
        };
        state.words(&ground, &water)
    }

    /// The frame on what the structure stood on, with the water high and low,
    /// sliding and held.
    fn own(&self, stands: &StandsOn) -> Result<Vec<Stood>, String> {
        let ties = match &self.ties {
            Some(t) => t.as_ref().map_err(Clone::clone)?,
            None => return Ok(Vec::new()),
        };
        let of = crate::giving::State::from(stands);
        let frame = ties.frame(ties.ends(&of), of.cracked);
        Ok((self.frames.iter())
            .filter(|(s, ..)| s.stiff == [false; 4] && !s.cracked)
            .map(|(s, with, _)| {
                let mut frame = frame.clone();
                for (c, w) in frame.corners.iter_mut().zip(&with.corners) {
                    (c.weight, c.holds, c.rough) = (w.weight, w.holds, w.rough);
                }
                // (The beams weigh what they do with this water.)
                for (b, w) in frame.beams.iter_mut().zip(&with.beams) {
                    // (In halves where only one end is in it.)
                    b.beds = (b.beds.iter())
                        .flat_map(|bed| {
                            (w.beds.iter()).map(|w| Bed {
                                from: bed.from.max(w.from),
                                to: bed.to.min(w.to),
                                weight: w.weight,
                                ..*bed
                            })
                        })
                        .filter(|bed| bed.to - bed.from > 1e-9)
                        .collect();
                    b.differ |= w.differ;
                }
                let state = State {
                    cracked: of.cracked,
                    own: true,
                    ..*s
                };
                let warm = frame.warm();
                (state, frame, warm)
            })
            .collect())
    }

    /// One load case in every state, or on what the structure stood on when it
    /// gave the loads; in two only where neither has an answer.
    fn case(&self, c: &CaseLoads) -> Result<(Vec<Done>, Option<String>), Missing> {
        let (mut done, mut open): (Vec<Done>, Option<String>) = (Vec::new(), None);
        let own = match &c.stands {
            Some(s) => match self.own(s) {
                Ok(own) => own,
                Err(why) => return Ok((done, Some(why))),
            },
            None => Vec::new(),
        };
        let frames = if c.stands.is_some() {
            &own
        } else {
            &self.frames
        };
        for (k, (state, frame, warm)) in frames.iter().enumerate() {
            // (Neither sliding nor holding with the first beams on the first
            // ground: a load that hardly any state holds, and the search is
            // long. The case stays open, whatever the others would give.)
            if k == 2 && done.is_empty() {
                open = open.map(|why| why + "; its other states are not calculated");
                break;
            }
            let loads = (self.feet).map(|k| at_underside(self.site(state, k), &c.feet[k]));
            let solved = match from(warm, |w| frame.solve_from(w, &loads, state.base)) {
                Ok(s) => s,
                // (More than the friction holds: the frame slides, and that
                // state was the one before.)
                Err(_) if state.base == Base::Holds && slides(frame, &done, &loads, self.tied) => {
                    continue;
                }
                Err(why) => {
                    let why = self.way_out(&why, state, frame);
                    open.get_or_insert(format!("{why} ({})", self.words(state)));
                    continue;
                }
            };
            let one = self.shared(*state, solved, frame)?;
            let handed = self.handed_on(frame, warm, &loads, &one);
            let last = done.len();
            done.push(one);
            // (One that is pressed too much fails in the state before; this one
            // is what the others and the beams get then.)
            let full = State {
                full: true,
                ..*state
            };
            match handed {
                None => {}
                Some(Ok(solved)) => done.push(self.shared(full, solved, frame)?),
                // (That footing fails by its own ratio.)
                Some(Err(_)) => done[last].alone = true,
            }
        }
        Ok((done, open))
    }

    /// What each footing gets in a state.
    fn shared(&self, state: State, solved: Solved, frame: &Frame) -> Result<Done, Missing> {
        let mut shares = vec![FootLoad::default(); 4];
        let mut holds = vec![true; 4];
        for (corner, k) in self.feet.into_iter().enumerate() {
            let site = self.site(&state, k);
            shares[k] = at_foot(site, &solved.corners[corner].load);
            holds[k] =
                state.base == Base::Slides || footings::holds_sideways(site, &shares[k], SLIPS)?;
        }
        let mut ends = <[Vec<BeamEnd>; 4]>::default();
        let (mut tilted, mut most) = (Vec::new(), Vec::new());
        if let Some(width) = self.wide {
            ends = wide::ends(&frame.beams, &solved, width);
            for (b, of) in frame.beams.iter().zip(&solved.beams) {
                let its = wide::tilted(b, of, &solved, width);
                most.push(wide::most_twist(b, of, &solved, &its));
                tilted.push(its);
            }
        }
        Ok(Done {
            state,
            solved,
            shares,
            holds,
            alone: false,
            ends,
            tilted,
            most,
        })
    }

    /// The frame where the footings that press more on their ground in `one`
    /// than it carries take what it does; none: no footing does. The error
    /// says why there is no equilibrium then.
    fn handed_on(
        &self,
        frame: &Frame,
        warm: &Ready,
        loads: &[Load; 4],
        one: &Done,
    ) -> Option<Result<Solved, String>> {
        let mut frame = frame.clone();
        let mut last: Option<Solved> = None;
        for _ in 0..TURNS {
            let now = last.as_ref().unwrap_or(&one.solved);
            let mut less = false;
            for (c, k) in self.feet.into_iter().enumerate() {
                let strength = &self.strengths[k][one.state.water[k]];
                let site = self.site(&one.state, k);
                match strength.lowers(site, &mut frame.corners[c], &now.corners[c].load) {
                    Lowered::No => {}
                    Lowered::Less => less = true,
                    Lowered::Lost => return Some(Err(NO_OTHER.into())),
                }
            }
            if !less {
                return last.map(Ok);
            }
            match from(warm, |w| frame.solve_from(w, loads, one.state.base)) {
                Ok(s) => last = Some(s),
                Err(why) => return Some(Err(why)),
            }
        }
        Some(Err(NO_OTHER.into()))
    }

    /// `why` a state has no answer, with what helps there instead of what helps
    /// any frame.
    fn way_out(&self, why: &str, state: &State, frame: &Frame) -> String {
        let short = frame
            .beams
            .iter()
            .map(Beam::length)
            .fold(f64::MAX, f64::min);
        let way = if short < SHORT {
            format!(
                "the feet nearly touch, and the {short:.2} m of beam between them are too short \
                 to be calculated as a beam: a way out is narrower feet and beams, or one slab \
                 under all legs"
            )
        } else if self.tied == TiedFeet::All || !state.cracked {
            return why.to_owned();
        } else {
            let other = if self.tied == TiedFeet::Along {
                "across"
            } else {
                "along"
            };
            let wide = frame.corners[0].sides[0].min(frame.corners[0].sides[1]);
            format!(
                "two feet tied alone keep each other from tipping sideways by the beam's twist \
                 only, and a cracked beam is given none, so that a foot that is pulled can tip \
                 over the beam's edge: a way out is to tie the feet {other} the line instead, or \
                 feet and beams wider than {wide:.1} m"
            )
        };
        match why.split_once(STIFFER) {
            Some((before, after)) => format!("{before}{way}{after}"),
            None => format!("{why}; {way}"),
        }
    }

    /// The corner a foot is on.
    fn corner(&self, foot: usize) -> usize {
        self.feet.iter().position(|k| *k == foot).unwrap_or(0)
    }
}

/// Whether the loads push the frame along harder than the friction under all
/// its bases holds, by what presses on them in the last of `done`.
/// (Of two pairs one is enough: `ties`.)
fn slides(frame: &Frame, done: &[Done], loads: &[Load; 4], ties: TiedFeet) -> bool {
    let last = done.iter().rfind(|d| !d.state.full);
    bodies(ties).into_iter().any(|of| {
        let along = [0, 1].map(|i| of.iter().map(|c| loads[*c].force[i]).sum::<f64>());
        let holds = |c: &usize, d: &Done| {
            let (corner, s) = (&frame.corners[*c], &d.solved.corners[*c]);
            corner.rough * (corner.weight + s.load.down).max(0.0)
        };
        let most: f64 = last.map_or(0.0, |d| of.iter().map(|c| holds(c, d)).sum());
        along[0].hypot(along[1]) >= SLIPS * most
    })
}

/// A beam shorter than this between its feet is hardly one, m.
const SHORT: f64 = 0.1;

/// Turns of finding what the ground carries under each footing.
const TURNS: usize = 60;
/// Where the beams find nothing that takes over from a footing.
const NO_OTHER: &str = "a footing presses more on its ground than that carries, and the beams do not \
                        bring the rest to the others";
/// Said then of everything else in the frame.
const LEFT_ALONE: &str = "NOT ON THE SAFE SIDE: a footing presses more on its ground than that \
     carries, and the beams do not bring the rest to the others: the structure goes over or down \
     there, and what the other footings and the beams get then is not calculated; safe once every \
     footing is under its resistance";

/// What is said of a load case where nothing takes over from a footing.
fn left_alone(done: &[Done]) -> Option<String> {
    done.iter().any(|d| d.alone).then(|| LEFT_ALONE.to_owned())
}

/// A base that takes this share of its friction slips already.
const SLIPS: f64 = 0.999;

/// The friction under a pad over what presses there: by the lowest friction
/// angle; none given: all of it, more than any ground holds, so that the two
/// ends lie farther apart.
pub(crate) fn friction(site: &Site) -> f64 {
    (site.under_base().ok())
        .and_then(|u| u.friction_angle)
        .map_or(1.0, f64::tan)
}

/// The load of a leg at the middle of its footing's underside.
pub(crate) fn at_underside(site: &Site, l: &FootLoad) -> Load {
    let [x, y] = site.moment_at(l, site.depth);
    Load {
        force: [l.force[0], l.force[1]],
        down: -l.force[2],
        moment: [x, y, l.moment[2]],
    }
}

/// The other way round: a load at the underside as one at the foot.
pub(crate) fn at_foot(site: &Site, l: &Load) -> FootLoad {
    let force = FootLoad {
        force: [l.force[0], l.force[1], -l.down],
        moment: [0.0; 3],
    };
    let of = site.moment_at(&force, site.depth);
    FootLoad {
        moment: [l.moment[0] - of[0], l.moment[1] - of[1], l.moment[2]],
        ..force
    }
}

/// Said with every method of a footing that a frame ties.
fn its_share() -> Assumption {
    neutral(
        "the load is this footing's share: what the frame leaves it of all four legs' loads, not \
         the load of its own leg; every state of the frame is calculated and the worst counts, \
         named with the load case",
    )
}

/// Said with the two methods that jump from one level of the water to the next.
fn nine_levels() -> Assumption {
    not_safe(
        "the water is taken at nine levels from its highest down to the underside; just before a \
         footing comes up or slips little presses on its base, and for that little it tips sooner \
         and loads the ground more: between two levels the ratio can be higher (up to 8 % for the \
         largest of 100 load cases tried with 33 levels, more in one with a small ratio); safe \
         with a margin of a tenth on it",
    )
}

/// The methods it is said with.
const BEARS: &str = "footing-bearing";
const TIPS: &str = "footing-tipping";
/// The method of a pull, whose ratio a frame keeps from growing.
const UPLIFT: &str = "uplift";
/// From this ratio on a footing of a frame counts as holding all it can.
const ALL_IT_CAN: f64 = 0.999;
const AT_ITS_MOST: &str = "NOT ON THE SAFE SIDE: the footing holds all it can and comes up, and \
                           the beams hand what its leg pulls more to the other footings: the ratio \
                           stays at 1 however large the pull; safe with a resistance divided by a \
                           factor, or with a margin in \"The structure as a whole\"";

/// The feet of a frame that hold all they can against a pull, each with the
/// first load case of it. Their ratio stands at 1 whatever the load, so a
/// limit of 1 says nothing about them.
pub fn at_their_most(r: &crate::result::Results) -> Vec<(&str, &str)> {
    if r.frame.is_empty() {
        return Vec::new();
    }
    (r.feet.iter())
        .filter_map(|f| {
            let pulled = f.methods.iter().find(|m| m.id == UPLIFT)?;
            let c = (pulled.cases.iter()).find(|c| c.ratio.is_some_and(|r| r > ALL_IT_CAN))?;
            Some((f.foot.as_str(), c.title.as_str()))
        })
        .collect()
}

/// The one of `runs` that counts per load case of `some`: the results of a
/// method by the state of the water, with the case and the state of each.
fn worst(
    tied: &Tied,
    input: &Input,
    foot: usize,
    some: &Range<usize>,
    runs: Vec<(MethodResult, Vec<(usize, State)>)>,
) -> Option<MethodResult> {
    let mut out: Option<MethodResult> = None;
    let mut best: Vec<Option<(CaseResult, State, usize)>> = vec![None; some.len()];
    // (What bends the pad is not always the state that counts here.)
    let mut base = vec![Vec::new(); best.len()];
    for (mut m, of) in runs {
        for (mut c, (k, state)) in std::mem::take(&mut m.cases).into_iter().zip(of) {
            c.case = k;
            let k = k - some.start;
            let ends = (tied.cases[k + some.start].done.iter())
                .find(|d| d.state == state)
                .map(|d| &d.ends[tied.corner(foot)]);
            for on in &mut c.base {
                on.beams = ends.cloned().unwrap_or_default();
            }
            base[k].append(&mut c.base);
            let more = best[k].as_ref().is_none_or(|(was, ..)| {
                let ((a, x), (b, y)) = (footings::rank(was), footings::rank(&c));
                b > a || (b == a && y > x * footings::SAME)
            });
            let n = best[k].as_ref().map_or(0, |b| b.2) + 1;
            if more {
                best[k] = Some((c, state, n));
            } else if let Some(b) = &mut best[k] {
                b.2 = n;
            }
        }
        out.get_or_insert(m);
    }
    let mut out = out?;
    out.assumptions.insert(0, its_share());
    if tied.waters[foot].len() > 1 + LOW && [BEARS, TIPS].contains(&out.id) {
        out.assumptions.push(nine_levels());
    }
    if !out.missing.is_empty() {
        return Some(out);
    }
    let site = tied.waters[foot][0];
    out.cases = (best.into_iter().zip(base).zip(some.clone()))
        .map(|((best, base), k)| {
            let open = tied.cases[k].open.as_ref();
            match best {
                Some((mut c, state, n)) if open.is_none() || c.severity() > 1.0 => {
                    if out.id == UPLIFT && c.ratio.is_some_and(|r| r > ALL_IT_CAN) {
                        c.notes.push(AT_ITS_MOST.to_owned());
                    }
                    c.notes
                        .push(format!("the worst of {n} states: {}", tied.words(&state)));
                    c.notes.extend(left_alone(&tied.cases[k].done));
                    c.base = base;
                    c.title = input.loads.cases[k].title();
                    c.clause.clone_from(&input.loads.cases[k].clause);
                    c
                }
                _ => without(site, input, k, open),
            }
        })
        .collect();
    Some(out)
}

/// A load case the frame has no answer for.
fn without(site: &Site, input: &Input, k: usize, why: Option<&String>) -> CaseResult {
    let c = &input.loads.cases[k];
    let mut r = CaseResult::new(k, c, site.demand(&c.feet[site.index]).0);
    r.open = Some(why.map_or_else(
        || "no state of the frame has an answer".to_owned(),
        |w| format!("the frame: {w}"),
    ));
    r
}

/// Everything of a foundation with a frame, footing by footing and together.
pub(crate) fn all(sites: &[Site], input: &Input) -> Results {
    let mut left_out = vec![
        "NOT ON THE SAFE SIDE: the strength of the frame's beams, their reinforcement and their \
         joints with the footings is not calculated; they can fail before the ground does, and the \
         calculation hands them all they are stiff enough for; safe once they are designed for the \
         forces given (\"Forces in the frame's beams\")"
            .to_owned(),
    ];
    let on_ground = (input.foundation.frame.as_ref()).is_some_and(|f| f.on_ground);
    if on_ground {
        left_out.push(
            "NOT ON THE SAFE SIDE: the ground below the beams is counted on, and it can shrink, \
             settle away or be dug out; then footings and beams get more; safe once it is \
             calculated with beams over a gap or soft fill too (page Measures, *The beams lie on*: \
             `on_ground = false`)"
                .to_owned(),
        );
    }
    if on_ground && !wide::is_footing(input.foundation) {
        left_out.push(
            "NOT ON THE SAFE SIDE: the twist the ground puts into a beam that tilts is not \
             calculated; its springs hold it up and not against a tilt, and the feet take all of \
             that; safe with every beam designed for the tipping moment of its foot as twist too"
                .to_owned(),
        );
    }
    let wide = |f: &FoundationType| {
        let (beam, foot) = (f.frame.as_ref()?, f.footing.as_ref()?);
        let chimney = foot.chimney_width.or(foot.chimney_diameter)?;
        Some(beam.width > chimney)
    };
    if wide(input.foundation) == Some(true) {
        left_out.push(
            "NOT ON THE SAFE SIDE: how a beam wider than its chimney bends across its width is not \
             calculated, nor how the chimney punches through it; both can fail before the beam \
             does along its length; safe once it is designed as a cantilever from the chimney's \
             face, and against punching, for the pressure under it"
                .to_owned(),
        );
    }
    let two_by_two = tied_by(input.foundation) != TiedFeet::All;
    if two_by_two && crate::pairs::on_one_base(input.foundation).is_none() {
        left_out.push(
            "NOT ON THE SAFE SIDE: two feet and their beam as one body are not calculated; the \
             beam does not lie on the ground as deep as the feet, and each foot is held against \
             its own share alone; safe with a beam on the ground as deep as its feet"
                .to_owned(),
        );
    }
    match Tied::new(sites, input) {
        Ok(tied) => {
            left_out.extend(tied.without.iter().map(|w| ends_left_out(w)));
            with(tied, input, left_out)
        }
        Err(m) => missing(sites, input, &m, left_out),
    }
}

/// Said where one of two ends cannot be calculated.
fn ends_left_out(what: &str) -> String {
    format!(
        "NOT ON THE SAFE SIDE: {what}; the other end can bend the beams more or load a footing \
         more; safe once it is given"
    )
}

/// Every method with what is missing for the frame: without its forces no
/// footing has a load to be held against.
fn missing(sites: &[Site], input: &Input, m: &Missing, not_calculated: Vec<String>) -> Results {
    let none = SupportLoads {
        cases: Vec::new(),
        ..input.loads.clone()
    };
    let empty = Input {
        loads: &none,
        ..*input
    };
    let said = |mut r: MethodResult| {
        if r.missing.is_empty() {
            r.missing = vec![m.to_string()];
        }
        (r.inputs, r.cases) = (Vec::new(), Vec::new());
        r
    };
    let feet = (sites.iter().zip(&input.loads.feet))
        .map(|(site, foot)| {
            let mut methods: Vec<MethodResult> =
                (STANDS.iter()).map(|f| said(f(site, &empty))).collect();
            for r in &mut methods {
                r.assumptions.insert(0, its_share());
            }
            methods.push(said(moves(site, input).run(|_| 0.0, || Err(m.clone()))));
            FootResult::new(&foot.id, methods, input.loads.cases.len())
        })
        .collect();
    let mut frame = vec![said(
        forces_method(Differs::Nowhere, wide::is_footing(input.foundation))
            .run(|_| 0.0, || Err(m.clone())),
    )];
    if input.foundation.frame.as_ref().is_some_and(|f| f.on_ground) {
        frame.push(said(
            bearing_method(wide::is_footing(input.foundation)).run(|_| 0.0, || Err(m.clone())),
        ));
    }
    Results {
        feet,
        movement: said(leaning(input).run(|_| 0.0, || Err(m.clone()))),
        frame,
        not_calculated,
    }
}

/// The ways a footing fails.
const STANDS: [fn(&Site, &Input) -> MethodResult; 4] = [
    footings::pulled_up,
    footings::bearing,
    footings::sliding,
    footings::tipping,
];
/// The third.
const SLIDING: usize = 2;

/// Load cases taken in one go.
const SOME: usize = 16;

/// The method `m` of [`STANDS`] for a footing, in the load cases `some`.
fn stands(
    tied: &Tied,
    input: &Input,
    foot: usize,
    m: usize,
    some: &Range<usize>,
) -> Option<MethodResult> {
    let loads = input.loads;
    // (By where the water stands under it; the others' is in its share.)
    let runs = (0..tied.waters[foot].len())
        .filter(|at| tied.frames.iter().any(|(s, ..)| s.water[foot] == *at))
        .map(|at| {
            let mut site = tied.waters[foot][at].clone();
            (site.low, site.levels) = (None, Vec::new());
            let (mut cases, mut of) = (Vec::new(), Vec::new());
            for k in some.clone() {
                for d in &tied.cases[k].done {
                    let state = d.state;
                    // (Sliding is of the frame that slides.)
                    let counts = state.water[foot] == at
                        && d.holds[foot]
                        && (m != SLIDING || state.base == Base::Slides);
                    if counts {
                        // (Its names are put on the one that counts.)
                        cases.push(CaseLoads {
                            case: String::new(),
                            solve: String::new(),
                            clause: String::new(),
                            own_factor: None,
                            feet: d.shares.clone(),
                            of_weight: Vec::new(),
                            incomplete: loads.cases[k].incomplete.clone(),
                            notes: Vec::new(),
                            stands: None,
                        });
                        of.push((k, state));
                    }
                }
            }
            let shares = SupportLoads {
                cases,
                ..loads.clone()
            };
            let input = Input {
                loads: &shares,
                ..*input
            };
            (STANDS[m](&site, &input), of)
        })
        .collect();
    worst(tied, input, foot, some, runs)
}

fn with(mut tied: Tied, input: &Input, not_calculated: Vec<String>) -> Results {
    let loads = input.loads;
    let n = loads.cases.len();
    let parts: Vec<(usize, usize, Range<usize>)> = (0..4)
        .flat_map(|foot| (0..STANDS.len()).map(move |m| (foot, m)))
        .flat_map(|(foot, m)| {
            let from = (0..n.max(1)).step_by(SOME);
            from.map(move |k| (foot, m, k..(k + SOME).min(n)))
        })
        .collect();
    let mut methods: [Vec<MethodResult>; 4] = Default::default();
    let done = in_parallel(&parts, |(foot, m, some)| {
        stands(&tied, input, *foot, *m, some)
    });
    for ((foot, _, some), of) in parts.iter().zip(done) {
        let Some(mut of) = of else { continue };
        match methods[*foot].last_mut() {
            Some(last) if some.start > 0 => last.cases.append(&mut of.cases),
            _ => methods[*foot].push(of),
        }
    }
    let mut moved = in_parallel(&[0, 1, 2, 3, 4], |foot| match foot {
        4 => structure(&tied, input),
        foot => movement_of(&tied, input, *foot),
    });
    let movement = moved.remove(4);
    let feet = (methods.into_iter().zip(moved).zip(&loads.feet))
        .map(|((mut methods, moved), foot)| {
            for m in &mut methods {
                m.govern(|_| 0.0);
            }
            methods.push(moved);
            FootResult::new(&foot.id, methods, n)
        })
        .collect();
    let mut frame = vec![forces(&mut tied)];
    frame.extend(bearing(&mut tied));
    Results {
        feet,
        movement,
        frame,
        not_calculated,
    }
}

/// Said with the movements of a frame.
fn soft_only() -> Assumption {
    neutral(
        "from the frame calculated as one, in its states with the soft ground: stiffer ground \
         moves less under the same loads",
    )
}

fn moves(site: &Site, input: &Input) -> Method {
    let mut assumptions = vec![its_share(), soft_only()];
    assumptions.extend(movement::assumed_in_frame(site, input));
    Method {
        id: movement::FOOTING,
        title: movement::TITLE,
        source: movement::SOURCE,
        kind: Kind::Rotation,
        assumptions,
    }
}

/// How far the other pressed feet settle `foot` on its `ground`, m (none: it
/// has none).
fn by_others(ground: Option<&HalfSpace>, input: &Input, foot: usize, d: &Done) -> f64 {
    let Some(ground) = ground else { return 0.0 };
    let at = |k: usize| input.loads.feet[k].position;
    (0..4)
        .filter(|k| *k != foot)
        .map(|k| {
            let away = (at(k)[0] - at(foot)[0]).hypot(at(k)[1] - at(foot)[1]);
            ground.beside(d.shares[k].compression(), away)
        })
        .sum()
}

/// Why the movements of a load case are open: `open`, or a footing goes on down
/// with nothing taking over.
fn no_other(done: &[Done], open: &Option<String>) -> Option<String> {
    let alone = done.iter().any(|d| d.alone);
    open.clone().or_else(|| alone.then(|| NO_OTHER.to_owned()))
}

/// How far each footing settles and tilts in the frame.
fn movement_of(tied: &Tied, input: &Input, foot: usize) -> MethodResult {
    let site = tied.waters[foot][0];
    let corner = tied.corner(foot);
    let ground = site.half_space().ok().map(|(g, _)| g);
    moves(site, input).run(movement::tilt, || {
        let cases = (tied.cases.iter().enumerate())
            .map(|(k, Case { done, open, .. })| {
                let soft: Vec<&Done> = done.iter().filter(|d| d.state.stiff != [true; 4]).collect();
                let open = &no_other(done, open);
                if open.is_some() || soft.is_empty() {
                    return without(site, input, k, open.as_ref());
                }
                let c = &input.loads.cases[k];
                let mut r = CaseResult::new(k, c, site.demand(&c.feet[foot]).0);
                let mut most = -1.0;
                let states = (soft.iter())
                    .map(|d| {
                        let m = d.solved.corners[corner].movement;
                        let more = by_others(ground.as_ref(), input, foot, d);
                        let more = if m[2] > 0.0 { more } else { 0.0 };
                        let tilts = m[3].hypot(m[4]);
                        // (Named where none before tilted as much.)
                        let named = tilts > most;
                        most = f64::max(most, tilts);
                        Moves {
                            settles: Some(m[2] + more),
                            tilts: Some(tilts),
                            values: (more > 0.0)
                                .then(|| movement::by_others(more))
                                .into_iter()
                                .collect(),
                            notes: named
                                .then(|| format!("the largest tilt: {}", tied.words(&d.state)))
                                .into_iter()
                                .collect(),
                            ..Moves::default()
                        }
                    })
                    .collect();
                movement::largest(states, input, &mut r);
                r
            })
            .collect();
        Ok((Vec::new(), cases))
    })
}

fn leaning(input: &Input) -> Method {
    let mut out = movement::structure_method(input);
    out.assumptions.insert(
        0,
        neutral(
            "the movements of the footings are those of the frame calculated as one, all four of \
             one state together, not those of separate footings",
        ),
    );
    out.assumptions.insert(1, soft_only());
    out
}

fn structure(tied: &Tied, input: &Input) -> MethodResult {
    let grounds = (tied.waters.each_ref()).map(|w| w[HIGH].half_space().ok().map(|(g, _)| g));
    leaning(input).run(movement::tilt, || {
        let cases = (tied.cases.iter().enumerate())
            .map(|(k, Case { done, open, .. })| {
                let mut r = movement::of_all(input.loads, k);
                let soft: Vec<&Done> = done.iter().filter(|d| d.state.stiff != [true; 4]).collect();
                let open = &no_other(done, open);
                if open.is_some() || soft.is_empty() {
                    r.open = Some(
                        (open.clone()).unwrap_or("no state of the frame has an answer".into()),
                    );
                    return r;
                }
                let downs: Vec<Vec<f64>> = (soft.iter())
                    .flat_map(|d| {
                        let own: Vec<f64> = (0..4)
                            .map(|f| d.solved.corners[tied.corner(f)].movement[2])
                            .collect();
                        let all = (0..4)
                            .map(|f| {
                                let more = by_others(grounds[f].as_ref(), input, f, d);
                                own[f] + if own[f] > 0.0 { more } else { 0.0 }
                            })
                            .collect();
                        [own, all]
                    })
                    .collect();
                movement::leans_by(input, &downs, &mut r);
                r
            })
            .collect();
        Ok((Vec::new(), cases))
    })
}

/// How the ground differs from footing to footing in the states of a frame.
#[derive(Clone, Copy)]
enum Differs {
    /// Nowhere: nothing says how stiff it can be.
    Nowhere,
    /// At both ends of water that stands as high over the underside of each.
    Level,
    /// With the water at its highest under all and down under all, and in step
    /// with it where it is high under some alone.
    Uneven,
}

/// That one footing can stand softer than the next.
fn one_soft(differs: Differs) -> Assumption {
    not_safe(match differs {
        Differs::Level => {
            "soft ground under some footings only is not calculated at the levels of the water in \
             between; with the water at its highest and down at the underside it is, each way \
             round; with both at once the forces in the beams were up to a tenth more in 600 load \
             cases tried; safe with a margin of a tenth on them"
        }
        Differs::Uneven => {
            "soft ground under some footings only is not calculated with every way the water can \
             stand; with the water at its highest under all and down at the underside under all it \
             is, each way round; where it is high under some alone, soft under those alone or \
             stiff under those alone; with every way of both at once the largest forces of 100 load \
             cases tried were up to 2 % more, tipping and the pressure on the ground 8 %; safe \
             with a margin of a tenth on them"
        }
        Differs::Nowhere => {
            "soft ground under one footing and stiff ground under the next is not calculated; one \
             that stands softer or stiffer than the others bends the beams without any load from \
             the structure, and can double their forces and the pressure under a footing; safe once \
             it is calculated with a highest stiffness (page Ground layers, *Stiffness, highest*: \
             `stiffness_upper`)"
        }
    })
}

/// `wide`: the beams are the footing.
fn forces_method(differs: Differs, wide: bool) -> Method {
    let mut method = Method {
        id: FORCES,
        title: "Forces in the frame's beams",
        source: "stiff pads on the ground and beams between them in equilibrium, own derivation: \
                 the beams after Euler and Bernoulli, on springs after Winkler; the pads as in \
                 \"Settlement, rise and tilt of the footing\"",
        kind: Kind::Forces,
        assumptions: vec![
            neutral(
                "all four legs' loads of a load case act together in one calculation, never the \
                 largest of each; the axial force and the moment of the structure's legs go in at \
                 the top of the chimneys",
            ),
            neutral(
                "each value is the largest of all states (ground soft and stiff, under each footing \
                 by itself too, beams cracked and uncracked, the frame sliding on its base and each base holding, the water at \
                 nine levels from high to low, or high and low, each way round, under each footing \
                 where it does not stand as high over the underside of each): two of them need not \
                 act together; the axial force with the largest \
                 bending moment is given beside it",
            ),
            neutral(
                "a pulled footing rises by the softest of the measured curves with the soft \
                 ground, and as stiffly as it settles with the stiff one, never holding more than \
                 its resistance",
            ),
            neutral(
                "cracked beams keep the given share of their stiffness, bent and stretched, and \
                 none against twist; uncracked ones have half their elasticity against twist, the \
                 most concrete can have",
            ),
            not_safe(
                "a footing that presses more on its ground than that carries, without any factor, \
                 fails; the beams and the other footings are calculated with it at all it carries as \
                 well, the beams handing on the rest: left out is that it can hold less once the \
                 ground has given way; safe with every footing under its resistance",
            ),
            safe(
                "what the beams' shear deformation gives way is not counted: up to a tenth of the \
                  stiffness of a short one, less than the range between cracked and uncracked",
            ),
            not_safe(
                "pads and beams stand on springs that do not know of each other: ground pressed by \
                 a pad settles beside it too, under the beam's end and under the next pad; the \
                 beams can get other moments; safe with a soft and a stiff value of the ground \
                 far enough apart",
            ),
            not_safe(
                "the pads are calculated as on the surface; their depth and the ground beside make \
                 them stiffer; safe with a highest stiffness (page Ground layers, *Stiffness, \
                 highest*: `stiffness_upper`) that covers it",
            ),
            one_soft(differs),
            not_safe(
                "the beams' concrete shrinks and creeps, and the ground settles with time; not \
                 calculated; safe with reinforcement for it",
            ),
        ],
    };
    if wide {
        method.assumptions.push(safe(
            "the twist of a beam is a bound, more than any state gives it: all that tips either of \
             its corners about its axis, as if the ground under that took none of it, and half of \
             what the ground under the beam turns it with as it tilts",
        ));
    }
    method
}

/// A force with where it is.
type Most = Option<(f64, String, f64)>;

fn larger(most: &mut Most, v: f64, place: impl FnOnce() -> String, axial: f64) {
    if v > 0.0 && most.as_ref().is_none_or(|m| v > m.0 * footings::SAME) {
        *most = Some((v, place(), axial));
    }
}

fn forces(tied: &mut Tied) -> MethodResult {
    let rank = |c: &CaseResult| c.value("M").unwrap_or(0.0);
    let cases = (tied.cases.iter_mut()).filter_map(|c| c.forces.take());
    let cases = cases.collect();
    let ends = [[false; 4], [true; 4]];
    let differs = if (tied.frames.iter()).all(|(s, ..)| ends.contains(&s.stiff)) {
        Differs::Nowhere
    } else if level(&tied.waters).0 {
        Differs::Level
    } else {
        Differs::Uneven
    };
    forces_method(differs, tied.wide.is_some()).run(rank, || Ok((tied.inputs.clone(), cases)))
}

/// The forces in the beams under load case `k`.
fn forces_of(
    tied: &Tied,
    input: &Input,
    k: usize,
    done: &[Done],
    open: &Option<String>,
) -> CaseResult {
    let loads = input.loads;
    let id = |corner: usize| loads.feet[tied.feet[corner]].id.as_str();
    let mut r = movement::of_all(loads, k);
    r.open.clone_from(open);
    r.notes.extend(left_alone(done));
    // Moment below and above, shear, pulled, pushed, twist, level.
    let mut most: [Most; 7] = Default::default();
    let mut drawn: Option<(f64, &Done)> = None;
    for d in done {
        let mut here = 0.0_f64;
        let its = d.solved.beams.iter().zip(beams(input.foundation));
        for (b, (of, (ends, _))) in its.enumerate() {
            let twist = d.most_twist(b).unwrap_or(of.twist);
            let its = bent(ends.map(|c| tied.feet[c]), of);
            r.bent
                .extend(its.into_iter().map(|b| BeamBent { twist, ..b }));
            let name = || format!("beam {}–{}", id(ends[0]), id(ends[1]));
            for s in &of.stations {
                let at = || format!("{}, {:.2} m from {}", name(), s.at, id(ends[0]));
                larger(&mut most[0], s.moment, at, of.axial);
                larger(&mut most[1], -s.moment, at, of.axial);
                larger(&mut most[2], s.shear.abs(), at, of.axial);
                larger(&mut most[6], s.level.abs(), at, of.axial);
                here = here.max(s.moment.abs());
            }
            larger(&mut most[3], of.axial, name, of.axial);
            larger(&mut most[4], -of.axial, name, of.axial);
            larger(&mut most[5], twist.abs(), name, of.axial);
        }
        if drawn.is_none_or(|(was, _)| here > was * footings::SAME) {
            drawn = Some((here, d));
        }
    }
    if let Some((m, _)) = drawn {
        r.values
            .push(value("largest bending moment in a beam", "M", m, "N·m"));
    }
    let names = [
        ("bending moment, underside stretched", "M+", "N·m"),
        ("bending moment, upper side stretched", "M−", "N·m"),
        ("shear force", "V", "N"),
        ("axial force, pulled", "N+", "N"),
        ("axial force, pushed", "N−", "N"),
        ("twisting moment", "T", "N·m"),
        ("level bending moment", "M_h", "N·m"),
    ];
    for (i, (m, (what, symbol, unit))) in most.iter().zip(names).enumerate() {
        if let Some((v, place, axial)) = m {
            let name = format!("{what} ({place})");
            r.values.push(value(&name, symbol, *v, unit));
            if i < 2 {
                let what = "axial force with it, pulled above 0";
                r.values.push(value(what, "", *axial, "N"));
            }
        }
    }
    // What the frame does with each leg's load.
    for (f, foot) in loads.feet.iter().enumerate() {
        let down = |d: &Done| -d.shares[f].force[2];
        let least = done.iter().map(down).fold(f64::INFINITY, f64::min);
        let largest = done.iter().map(down).fold(f64::NEG_INFINITY, f64::max);
        if least.is_finite() {
            let of = &foot.id;
            let leg = -loads.cases[k].feet[f].force[2];
            r.values.extend([
                value(&format!("foot {of}: its leg pushes down"), "", leg, "N"),
                value(&format!("foot {of}: its share, from"), "", least, "N"),
                value("to", "", largest, "N"),
            ]);
        }
    }
    if let Some((_, d)) = drawn {
        r.notes.push(format!(
            "the largest bending moment: {}",
            tied.words(&d.state)
        ));
        r.beams = (d
            .solved
            .beams
            .iter()
            .zip(beams(input.foundation))
            .enumerate())
        .map(|(b, (of, (ends, _)))| BeamForces {
            feet: ends.map(|c| id(c).to_owned()),
            length: of.stations.last().map_or(0.0, |s| s.at),
            axial: of.axial,
            twist: d.most_twist(b).unwrap_or(of.twist),
            level_shear: of.level_shear,
            stations: thinned(&of.stations),
        })
        .collect();
    }
    r
}

/// Where the beam between `feet` is bent most, up and down and level, and
/// sheared most; and both its ends.
fn bent(feet: [usize; 2], of: &Forces) -> Vec<BeamBent> {
    let by: [fn(&Station) -> f64; 5] = [
        |s| s.moment,
        |s| -s.moment,
        |s| s.level,
        |s| -s.level,
        |s| s.shear.abs(),
    ];
    let mut at: Vec<usize> = (by.iter())
        .filter_map(|f| {
            (0..of.stations.len())
                .max_by(|a, b| f(&of.stations[*a]).total_cmp(&f(&of.stations[*b])))
        })
        .collect();
    let last = of.stations.len().saturating_sub(1);
    if !at.is_empty() {
        at.extend([0, last]);
    }
    at.sort_unstable();
    at.dedup();
    (at.into_iter().map(|k| (k, of.stations[k])))
        .map(|(k, s)| BeamBent {
            feet,
            at: s.at,
            meets: [0, last].iter().position(|end| *end == k),
            axial: of.axial,
            shear: [s.shear, of.level_shear],
            moment: [s.moment, s.level],
            twist: of.twist,
        })
        .collect()
}

/// About a dozen places along a beam, both ends and the largest moments
/// among them.
fn thinned(all: &[Station]) -> Vec<Station> {
    let step = (all.len() / 12).max(1);
    let most = |sign: f64| {
        (0..all.len()).reduce(|a, b| {
            if sign * all[b].moment > sign * all[a].moment {
                b
            } else {
                a
            }
        })
    };
    let keep = [most(1.0), most(-1.0), Some(all.len() - 1)];
    (all.iter().enumerate())
        .filter(|(k, _)| k % step == 0 || keep.contains(&Some(*k)))
        .map(|(_, s)| *s)
        .collect()
}

/// `wide`: the beams are the footing.
fn bearing_method(wide: bool) -> Method {
    let mut method = Method {
        id: BEARING,
        title: "Ground under the frame's beams: Vesić, a strip",
        source: "A. S. Vesić in EPRI EL-2870 (1983), section 7, equations 7-2 to 7-4 and 7-26 to \
                 7-31",
        kind: Kind::Failure,
        assumptions: vec![
            safe(
                "the largest pressure anywhere under a beam over what the ground carries under the \
                 whole beam pressed evenly: ground that gives way there hands its load on",
            ),
            safe("no depth factors, the lowest strengths down to the beam's width below it"),
            safe(
                "every state of the frame is calculated, and the largest pressure counts; the \
                 beam's own weight and the ground on it are in it",
            ),
            not_safe(if wide {
                "what the corners press beside a beam is not in it; safe with their own ground held"
            } else {
                "a twisted beam presses more on one edge, and what the pads press beside it is not \
                 in it; safe with the pads' own ground held and beams without much twist"
            }),
        ],
    };
    if wide {
        method.assumptions.extend([
            safe(
                "the beam tilts with its corners, as far as those do with all that tips them on \
                 the ground under them alone, though the beam's own ground helps to hold them; the \
                 push counts on the width b' that has it in its middle",
            ),
            safe(
                "that width carries b'/b of the pressure the whole one does: only the share of the \
                 ground's own weight goes with the width",
            ),
        ]);
    }
    method
}

fn bearing(tied: &mut Tied) -> Option<MethodResult> {
    let cases = (tied.cases.iter_mut()).filter_map(|c| c.bearing.take());
    let cases = cases.collect();
    let carries = tied.carries.as_ref()?;
    Some(bearing_method(tied.wide.is_some()).run(
        |_| 0.0,
        || carries.clone().map(|(_, inputs)| (inputs, cases)),
    ))
}

/// The pressure under the beams, `width` wide, under load case `k`.
fn bearing_of(
    tied: &Tied,
    input: &Input,
    k: usize,
    done: &[Done],
    open: &Option<String>,
    carries: &Carries,
    width: f64,
) -> CaseResult {
    let loads = input.loads;
    let id = |corner: usize| loads.feet[tied.feet[corner]].id.as_str();
    let mut r = movement::of_all(loads, k);
    let mut worst: Option<(f64, f64, f64, usize, State, Option<Tilted>)> = None;
    for d in done {
        for (b, of) in d.solved.beams.iter().enumerate() {
            let beam = &tied.frames[0].1.beams[b];
            // (By the water at the end each half is at.)
            let carries: [f64; 2] = std::array::from_fn(|half| {
                let foot = tied.feet[beam.ends[half]];
                carries[d.state.water[foot]][b][half]
            });
            let mut look = |most: f64, from: f64, to: f64| {
                // (The first of the largest.)
                let mut own = (0.0, 0.0, None);
                for (n, s) in of.stations.iter().enumerate() {
                    if s.at < from || s.at > to {
                        continue;
                    }
                    let p = s.presses.max(0.0) / width;
                    let tilt = d.tilted.get(b).and_then(|t| t.get(n)).copied();
                    let ratio = p / most * tilt.map_or(1.0, |t| t.times(width));
                    if ratio > own.0 || (n == 0 && tilt.is_some()) {
                        own = (ratio, p, tilt);
                    }
                }
                let (ratio, p, tilt) = own;
                if worst.is_none_or(|w| ratio > w.0 * footings::SAME) {
                    worst = Some((ratio, p, most, b, d.state, tilt));
                }
            };
            let half = beam.length() / 2.0;
            look(carries[0], 0.0, half);
            look(carries[1], half, f64::INFINITY);
        }
    }
    match worst {
        Some((ratio, p, most, b, state, tilt)) if open.is_none() || ratio > 1.0 => {
            r.ratio = Some(ratio);
            let ends = tied.frames[0].1.beams[b].ends;
            let name = format!(
                "largest pressure under a beam ({}–{})",
                id(ends[0]),
                id(ends[1])
            );
            r.values.extend([
                value(&name, "p", p, "Pa"),
                value("pressure the ground carries", "", most, "Pa"),
            ]);
            if let Some(t) = tilt {
                r.values.extend([
                    value("it tilts: the push is off its middle by", "e", t.off, "m"),
                    value(
                        "width with the push in its middle",
                        "b'",
                        width - 2.0 * t.off,
                        "m",
                    ),
                ]);
            }
            r.notes
                .push(format!("the worst of the states: {}", tied.words(&state)));
            r.notes.extend(left_alone(done));
        }
        _ => {
            r.open = Some(open.clone().unwrap_or("no answer".into()));
        }
    }
    r
}

/// A slab under all four legs as one stiff footing: its loads summed at its
/// middle, at the height of the feet.
pub fn on_one(loads: &SupportLoads) -> Result<SupportLoads, String> {
    let corners = on_corners(loads).map_err(|e| e.replace("a frame ties", "a slab carries"))?;
    let at = |k: usize| loads.feet[k].position;
    let (a, b) = (at(corners[0]), at(corners[2]));
    let middle = [0, 1].map(|i| (a[i] + b[i]) / 2.0);
    let summed = |feet: &[FootLoad]| {
        let mut sum = FootLoad::default();
        for (l, f) in feet.iter().zip(&loads.feet) {
            let [x, y] = [0, 1].map(|i| f.position[i] - middle[i]);
            for i in 0..3 {
                sum.force[i] += l.force[i];
                sum.moment[i] += l.moment[i];
            }
            sum.moment[0] += y * l.force[2];
            sum.moment[1] -= x * l.force[2];
            sum.moment[2] += x * l.force[1] - y * l.force[0];
        }
        sum
    };
    let mut foot = loads.feet[0].clone();
    let ids: Vec<&str> = loads.feet.iter().map(|f| f.id.as_str()).collect();
    foot.id = ids.join("+");
    foot.position = [middle[0], middle[1], a[2]];
    Ok(SupportLoads {
        feet: vec![foot],
        cases: (loads.cases.iter())
            .map(|c| CaseLoads {
                feet: vec![summed(&c.feet)],
                of_weight: if c.of_weight.is_empty() {
                    Vec::new()
                } else {
                    vec![summed(&c.of_weight)]
                },
                ..c.clone()
            })
            .collect(),
        ..loads.clone()
    })
}

/// Whether the legs stand on a slab of these sides, m.
pub(crate) fn stand_on(loads: &SupportLoads, sides: [Length; 2]) -> bool {
    (0..2).all(|i| {
        let of = || loads.feet.iter().map(|f| f.position[i]);
        let apart = of().fold(f64::NEG_INFINITY, f64::max) - of().fold(f64::INFINITY, f64::min);
        apart < sides[i].si()
    })
}

/// The demand on all feet together, for [`movement::of_all`].
pub(crate) fn demand_of(loads: &SupportLoads, k: usize) -> Demand {
    let c = &loads.cases[k];
    let sum = c.sum();
    // About the middle of the feet, at their height.
    #[allow(clippy::cast_precision_loss)]
    let n = loads.feet.len() as f64;
    let middle = [0, 1, 2].map(|i| loads.feet.iter().map(|f| f.position[i]).sum::<f64>() / n);
    let mut about = [0.0; 2];
    for (foot, f) in loads.feet.iter().zip(&c.feet) {
        let [x, y, z] = [0, 1, 2].map(|i| foot.position[i] - middle[i]);
        about[0] += y * f.force[2] - z * f.force[1] + f.moment[0];
        about[1] += z * f.force[0] - x * f.force[2] + f.moment[1];
    }
    Demand {
        horizontal: sum[0].hypot(sum[1]),
        moment: about[0].hypot(about[1]),
        vertical: -sum[2],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Against the values every table of torsion has: 0.1406 of a square,
    /// 0.229 for a side twice the other, and a third for a thin strip.
    #[test]
    fn the_torsion_of_a_rectangle() {
        for (a, share) in [(1.0, 0.1406), (2.0, 0.2287), (100.0, 0.3312)] {
            assert!((torsion(a, 1.0) / a - share).abs() < 1e-3, "{a}");
        }
        assert!((torsion(0.6, 0.8) - torsion(0.8, 0.6)).abs() < 1e-15);
    }
}
