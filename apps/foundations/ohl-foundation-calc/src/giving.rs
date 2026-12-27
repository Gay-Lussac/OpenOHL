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
//!
//! **A footing at its resistance** ([`Law::holds`]) takes no more and goes on
//! moving: elastic, then flat, by the resistances of the calculator without
//! any factor. How its base then holds it sideways has no single answer:
//! [`Sideways`] are the two ends. Whether the feet of a structure can carry
//! a load case at all is asked apart from how they move, by statics alone
//! ([`carried_up_to`]).
//!
//! **Footings tied by beams** move each other: every load goes through the
//! frame of [`crate::frame`], its corners soft and stiff as the state says and
//! its beams once uncracked and once cracked ([`State`]). One pulled with all
//! it holds hands the rest to the others inside the frame, so that
//! [`Law::holds`] has no limit to give.
//!
//! **Ground that has slipped** (`strength_left`): a soft foot stands on what
//! is left of its strength, a stiff one on all of it, so that one foot
//! slipped among sound ones is among the states.

use std::borrow::Cow;

use ohl_foundation_model::foundation::FoundationType;
use ohl_foundation_model::ground::GroundProfile;
pub use ohl_foundation_model::loads::ON_GIVING;
use ohl_foundation_model::loads::{CaseLoads, Foot, FootLoad, StandsOn, SupportLoads};

use crate::carried::Strength;
use crate::column::Column;
use crate::footings::{AtBase, Held};
use crate::methods;
use crate::movement::{HalfSpace, gaping, rise, sides};
use crate::on_piles::OnPiles;
use crate::result::Kind;
use crate::search::{Case, Search, Structure, Worst};
use crate::site::Site;
use crate::springs::{Body, Load};
use crate::tied::Ties;
use crate::uphill::{self, Push};
use crate::{Input, apart, column, framed, reaches, sites, slipped};

/// How a foot moves: shifted, m, and turned, rad, along x, y, z (x right of
/// the line, y ahead, z up).
pub type Movement = [f64; 6];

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

/// One of the ways the ground under the feet and what ties them can be.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct State {
    /// Per foot whether its ground gives as much as it can, not as little.
    pub soft: Vec<bool>,
    /// The beams between the footings are cracked.
    pub cracked: bool,
    /// Under footings that beams tie: not all that gives is at the end `soft`
    /// says; that is then of settling and rising alone.
    pub apart: Option<Apart>,
}

/// Per foot whether its tilt, its shift and the ground under the halves of
/// the beams at it give as much as they can.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Apart {
    /// It tilts easily.
    pub tilts: Vec<bool>,
    /// It is easily pushed aside.
    pub shifts: Vec<bool>,
    /// The beams at it are on soft ground.
    pub beams: Vec<bool>,
}

impl State {
    /// Without beams, or with uncracked ones.
    pub fn of(soft: &[bool]) -> Self {
        Self {
            soft: soft.to_vec(),
            cracked: false,
            apart: None,
        }
    }

    /// The same as the loads of a solve say it.
    pub fn stands(&self) -> StandsOn {
        let of = |f: fn(&Apart) -> &Vec<bool>| (self.apart.as_ref().map_or(&self.soft, f)).clone();
        StandsOn {
            settles: self.soft.clone(),
            tilts: of(|a| &a.tilts),
            shifts: of(|a| &a.shifts),
            beams: of(|a| &a.beams),
            cracked: self.cracked,
        }
    }
}

impl From<&StandsOn> for State {
    fn from(s: &StandsOn) -> Self {
        let alike = [&s.tilts, &s.shifts, &s.beams]
            .iter()
            .all(|v| **v == s.settles);
        Self {
            soft: s.settles.clone(),
            cracked: s.cracked,
            apart: (!alike).then(|| Apart {
                tilts: s.tilts.clone(),
                shifts: s.shifts.clone(),
                beams: s.beams.clone(),
            }),
        }
    }
}

/// How many states a structure on `feet` feet is solved in on `foundation`;
/// `stiffest`: a highest stiffness of the ground is given. Of footings that
/// beams tie those of [`Law::states`] and [`SEARCHED`].
pub fn states_to_solve(foundation: &FoundationType, feet: usize, stiffest: bool) -> usize {
    if foundation.slab.is_some() {
        return 1;
    }
    // (How stiff piles can be at most nothing says.)
    let piles = (foundation.footing.as_ref()).is_some_and(|f| !f.piles.is_empty());
    let one = solved_in(
        feet,
        stiffest && !piles,
        foundation.frame.as_ref().map(|f| f.cracked_share.is_some()),
    );
    one.len()
        + if foundation.frame.is_some() {
            SEARCHED
        } else {
            0
        }
}

/// So many of all combinations a load case on tied footings is solved in
/// besides its ends: what the time before a run is said with. Measured at most
/// 35 for the load cases of a pylon of 312 members, 50 on the mean in 50
/// invented frames (`search/full.rs`); how many it was, the run says.
pub const SEARCHED: usize = 40;

/// `ties`: beams tie the footings, and whether they are calculated cracked
/// too. Then the ends of all of them, from where the worst is searched.
fn solved_in(feet: usize, stiffest: bool, ties: Option<bool>) -> Vec<State> {
    let all = if ties.is_some() {
        vec![vec![true; feet], vec![false; feet]]
    } else {
        states(feet)
    };
    (all.into_iter())
        // (Stiff feet that do not move at all are those calculated already.)
        .filter(|s| stiffest || s.contains(&true))
        .flat_map(|soft| {
            let whole = State::of(&soft);
            let cracked = (ties == Some(true)).then_some(State {
                cracked: true,
                ..State::of(&soft)
            });
            [Some(whole), cracked].into_iter().flatten()
        })
        .collect()
}

/// A structure on tied footings, ready to be searched.
pub struct Searches<'l>(pub(crate) Search<'l, 'l>);

impl Searches<'_> {
    /// Per load case the states to solve in full beside those it is solved in.
    pub fn worst(&self, cases: &[Case]) -> Vec<Vec<Worst>> {
        self.0.worst(cases)
    }

    /// About what is on the feet of `case` in `state` once structure and
    /// ground agree, the structure taken in proportion, with `alone` on feet
    /// that do not move in place of its own loads. None: not found.
    pub fn settled(&self, case: &Case, state: &State, alone: &[FootLoad]) -> Option<Vec<FootLoad>> {
        self.0.settled(case, state, alone)
    }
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
    ground: Strength,
    /// The ground beside, where the base holds nothing: the words say why
    /// there is none.
    beside: Result<Body, String>,
}

enum Of<'a> {
    /// A pole or one block: the site, and its loads file with the one foot.
    Leans(Box<Site<'a>>, SupportLoads),
    /// The footings, and after a slip the same in ground that has not
    /// slipped.
    Pads(Vec<Pad<'a>>, Option<Vec<Pad<'a>>>),
    /// Footings on micropiles, the same.
    Piled(Vec<OnPiles<'a>>, Option<Vec<OnPiles<'a>>>),
    /// Pads, tied by beams.
    Tied(Vec<Pad<'a>>, Option<Vec<Pad<'a>>>, Box<Ties<'a>>),
}

/// How the bases of a structure's footings hold them sideways once one is at
/// its resistance: friction has no single answer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sideways {
    /// As below its resistance: until it slides or lifts, then the ground
    /// beside.
    AsBefore,
    /// The base holds, whatever presses on it.
    Held,
    /// The base slides: only the ground beside holds the footing, or where
    /// nothing is known of that the friction at what presses there.
    Slides,
}

impl Sideways {
    /// As before, and the two ends.
    pub const ALL: [Self; 3] = [Self::AsBefore, Self::Held, Self::Slides];

    /// In words, after a state of the feet.
    pub fn words(self) -> &'static str {
        match self {
            Self::AsBefore => "",
            Self::Held => "bases held sideways",
            Self::Slides => "bases sliding",
        }
    }
}

/// How a structure's foundation moves under the loads on all its feet.
pub struct Law<'a> {
    foundation: &'a FoundationType,
    ground: &'a GroundProfile,
    /// The names of the feet.
    names: Vec<&'a str>,
    /// The push of the ground uphill per foot (none: level ground).
    pushes: Vec<Option<Push>>,
    /// A pole's is not known: a value of the ground is missing.
    push_missing: bool,
    /// One slab under all feet: a loads file with them, to be summed up.
    slab: Option<SupportLoads>,
    of: Of<'a>,
}

/// What a law says for one set of loads.
pub struct Moved {
    /// Per foot.
    pub feet: Vec<Movement>,
    /// A foot is loaded beyond what its ground holds: the movements go on
    /// as if it held, and are no answer.
    pub beyond: Option<String>,
    /// The tied footings pressed with all their ground carries: the beams hand
    /// the rest to the others.
    pub full: Vec<Full>,
}

/// A tied footing pressed with all its ground carries.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Full {
    /// The place of its foot.
    pub foot: usize,
    /// What it takes besides its weight, N, without any factor.
    pub load: f64,
    /// How far it goes down from where it reached that, m.
    pub on: f64,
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
    let none = loads_file(feet);
    if let Some(footing) = foundation.slab_as_footing() {
        let one = framed::on_one(&none)?;
        reaches(&footing, &none)?;
        return law_of(&footing, ground, &one, Some(&none), f);
    }
    law_of(foundation, ground, &none, None, f)
}

/// `feet` without a load.
fn loads_file(feet: &[Foot]) -> SupportLoads {
    SupportLoads {
        format: String::new(),
        version: 0,
        software: String::new(),
        structure: String::new(),
        feet: feet.to_vec(),
        cases: vec![CaseLoads {
            stands: None,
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
    }
}

/// The law of `foundation` under the feet of `loads`, or as one footing under
/// all those of `slab`.
fn law_of<T>(
    foundation: &FoundationType,
    ground: &GroundProfile,
    loads: &SupportLoads,
    slab: Option<&SupportLoads>,
    f: impl FnOnce(&Law) -> T,
) -> Result<T, String> {
    let feet = &loads.feet;
    let id = &foundation.id;
    let input = Input {
        foundation,
        ground,
        loads,
        rotation_limit: None,
        software: "",
    };
    let columns = column::columns(&input)?;
    // (Ground that has slipped, and beside it the same before that.)
    let weaker = slipped(foundation, ground);
    let after = Input {
        foundation: weaker.as_ref().map_or(foundation, |w| &w.0),
        ground: weaker.as_ref().map_or(ground, |w| &w.1),
        ..input
    };
    let columns_after = weaker
        .as_ref()
        .map(|_| column::columns(&after))
        .transpose()?;
    fn under<'a>(input: &Input<'a>, columns: &'a [Column]) -> Result<Vec<Site<'a>>, String> {
        let mut all = sites(input, columns)?;
        if input.foundation.frame.is_some() {
            framed::prepare(&mut all, input)?;
        }
        Ok(all)
    }
    let whole = (weaker.as_ref())
        .map(|_| under(&input, &columns))
        .transpose()?;
    let mut sites = under(&after, columns_after.as_ref().unwrap_or(&columns))?;
    let on_piles = sites.iter().any(|s| !s.piles().is_empty());
    // (A pole in clay needs no weight of the ground but for this.)
    let (pushes, push_missing) = match uphill::pushes(&sites, &after) {
        Ok(all) => (all, false),
        Err(_) if foundation.footing.is_none() => (Vec::new(), true),
        Err(m) => return Err(uphill::not_known(&m)),
    };
    let pushes = (feet.iter())
        .map(|f| pushes.iter().find(|p| p.foot == f.id).cloned())
        .collect();
    let of = if on_piles {
        apart(&input)?;
        fn piles(s: Vec<Site<'_>>) -> Result<Vec<OnPiles<'_>>, String> {
            s.into_iter().map(OnPiles::new).collect()
        }
        let of = |e| format!("foundation {id}: how its micropiles give is not known: {e}");
        let whole = whole.map(piles).transpose().map_err(of)?;
        Of::Piled(piles(sites).map_err(of)?, whole)
    } else if foundation.footing.is_some() {
        apart(&input)?;
        fn pads(s: Vec<Site<'_>>) -> Result<Vec<Pad<'_>>, String> {
            s.into_iter().map(Pad::new).collect()
        }
        let ties = (foundation.frame.as_ref())
            .map(|_| Ties::new(&sites, whole.as_deref(), &after))
            .transpose()?;
        let (pads, whole) = (pads(sites)?, whole.map(pads).transpose()?);
        match ties {
            Some(t) => Of::Tied(pads, whole, Box::new(t)),
            None => Of::Pads(pads, whole),
        }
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
        foundation: after.foundation,
        ground: after.ground,
        names: feet.iter().map(|f| f.id.as_str()).collect(),
        pushes,
        push_missing,
        slab: slab.cloned(),
        of,
    }))
}

impl Law<'_> {
    /// Whether every foot has a highest stiffness of its ground; without one
    /// a stiff foot does not move at all.
    pub fn stiffest_given(&self) -> bool {
        match &self.of {
            Of::Leans(..) => true,
            Of::Piled(..) => false,
            // (After a slip a stiff foot differs from one that does not give
            // in what it holds, too.)
            Of::Pads(p, _) | Of::Tied(p, ..) => p.iter().all(|p| p.stiff.is_some()),
        }
    }

    /// The states to solve the structure in.
    pub fn states(&self) -> Vec<State> {
        if let Some(all) = &self.slab {
            return vec![State::of(&vec![true; all.feet.len()])];
        }
        let ties = self.ties().map(Ties::cracks);
        solved_in(self.names.len(), self.stiffest_given(), ties)
    }

    fn ties(&self) -> Option<&Ties<'_>> {
        match &self.of {
            Of::Tied(_, _, t) => Some(t),
            _ => None,
        }
    }

    /// The worst combinations of what tied footings can stand on for a
    /// structure ([`crate::search`]); none: nothing ties them.
    ///
    /// # Errors
    ///
    /// The structure is not one on four feet, or a beam has no stiffness.
    pub fn search<'l>(&'l self, structure: Structure<'l>) -> Option<Result<Searches<'l>, String>> {
        let ties = self.ties()?;
        Some(Search::new(ties, &self.pushes, structure).map(Searches))
    }

    /// Whether beams tie the feet, so that a load on one moves the others
    /// and one that holds no more hands the rest to them.
    pub fn tied(&self) -> bool {
        matches!(self.of, Of::Tied(..))
    }

    /// Whether a load on one foot moves the others: beams or a slab.
    pub fn together(&self) -> bool {
        self.tied() || self.slab.is_some()
    }

    /// The footing under foot `k`, soft or stiff.
    fn pad(&self, k: usize, soft: bool) -> Option<&Pad<'_>> {
        match &self.of {
            Of::Leans(..) | Of::Piled(..) => None,
            Of::Pads(p, whole) | Of::Tied(p, whole, _) => {
                (whole.as_ref().filter(|_| !soft)).unwrap_or(p).get(k)
            }
        }
    }

    /// `loads` with the push of the ground uphill.
    fn pushed<'l>(&self, loads: &'l [FootLoad]) -> Cow<'l, [FootLoad]> {
        if self.pushes.iter().all(Option::is_none) {
            return Cow::Borrowed(loads);
        }
        (loads.iter().zip(&self.pushes))
            .map(|(l, p)| p.as_ref().map_or(*l, |p| p.with(l, 1.0)))
            .collect()
    }

    /// How the feet move under `loads` in `state`: the soft ones on ground
    /// that gives as much as it can, the others on ground that gives as little.
    ///
    /// `at_limits`: how the bases hold sideways where a foot is at its
    /// resistance, the loads being within [`Law::holds`]; none: a foot
    /// loaded beyond what it holds is no answer ([`Moved::beyond`]). Not
    /// asked of feet that beams tie.
    pub fn moves(
        &self,
        state: &State,
        loads: &[FootLoad],
        at_limits: Option<Sideways>,
    ) -> Result<Moved, String> {
        if let Some(all) = &self.slab {
            let mut all = all.clone();
            all.cases[0].feet = loads.to_vec();
            let one = framed::on_one(&all)?;
            let on = self.pushed(&one.cases[0].feet);
            let moved = self.each_moves(&[true], &on, None)?;
            let ([x, y, z, a, b, c], middle) = (moved.feet[0], one.feet[0].position);
            // (One stiff body: t + θ × r.)
            let feet = (all.feet.iter())
                .map(|f| {
                    let [right, ahead] = [0, 1].map(|i| f.position[i] - middle[i]);
                    let up = z + a * ahead - b * right;
                    [x - c * ahead, y + c * right, up, a, b, c]
                })
                .collect();
            return Ok(Moved { feet, ..moved });
        }
        let loads: &[FootLoad] = &self.pushed(loads);
        let soft = &state.soft;
        if let Of::Tied(_, _, ties) = &self.of {
            return self.tied_move(ties, state, loads);
        }
        if let Of::Leans(site, file) = &self.of {
            let mut file = file.clone();
            file.cases[0].feet = loads.to_vec();
            let input = Input {
                foundation: self.foundation,
                ground: self.ground,
                loads: &file,
                rotation_limit: None,
                software: "",
            };
            return Ok(Moved {
                feet: vec![leans(site, &input)?],
                beyond: None,
                full: Vec::new(),
            });
        }
        self.each_moves(soft, loads, at_limits)
    }

    /// The footing on micropiles under foot `k`, soft or stiff.
    fn on_piles(&self, k: usize, soft: bool) -> Option<&OnPiles<'_>> {
        match &self.of {
            Of::Piled(p, whole) => (whole.as_ref().filter(|_| !soft)).unwrap_or(p).get(k),
            _ => None,
        }
    }

    /// The same of separate footings, `loads` with the ground's push.
    fn each_moves(
        &self,
        soft: &[bool],
        loads: &[FootLoad],
        at_limits: Option<Sideways>,
    ) -> Result<Moved, String> {
        let mut beyond = Vec::new();
        let mut feet = Vec::with_capacity(loads.len());
        for (k, (load, soft)) in loads.iter().zip(soft).enumerate() {
            let named = |why: String| format!("foot {}: {why}", self.names[k]);
            if let Some(p) = self.on_piles(k, *soft) {
                let (moved, why) = p.moves(load).map_err(named)?;
                // (A stiff one: how stiff piles can be is not known.)
                feet.push(if *soft { moved } else { [0.0; 6] });
                beyond.extend(why.map(|w| named(format!("{w}. {BEYOND}"))));
                continue;
            }
            let Some(pad) = self.pad(k, *soft) else {
                return Err(named("no footing under it".into()));
            };
            feet.push(match at_limits {
                Some(how) => pad.at_limits(load, *soft, how).map_err(named)?,
                None if *soft => pad.soft(load).map_err(named)?,
                None => pad.stiff(load),
            });
            let why = match at_limits {
                Some(_) => pad.tips(load),
                None => pad.beyond(load).map(|w| format!("{w}. {BEYOND}")),
            };
            beyond.extend(why.map(named));
        }
        Ok(Moved {
            feet,
            beyond: (!beyond.is_empty()).then(|| beyond.join("; ")),
            full: Vec::new(),
        })
    }

    /// The same of footings that beams tie.
    fn tied_move(&self, ties: &Ties, state: &State, loads: &[FootLoad]) -> Result<Moved, String> {
        let rests = ties.rests(state, loads)?;
        let mut beyond: Vec<String> = (rests.shares.iter().zip(&state.soft).enumerate())
            .filter_map(|(k, (share, soft))| {
                // (Pulled with all it holds or pressed with all its ground
                // carries, the beams have the rest: what is left is too much of
                // that, or a sideways force and a moment nothing holds.)
                let why = (self.pad(k, *soft)?)
                    .beyond(share)
                    .filter(|_| share.uplift() <= 0.0)?;
                let rigid = if *soft || self.stiffest_given() {
                    String::new()
                } else {
                    format!(" {RIGID}")
                };
                Some(format!("foot {}: {why}{rigid}. {BEYOND}", self.names[k]))
            })
            .collect();
        if rests.slides {
            beyond.push(format!(
                "every base of the frame slides, and only the ground beside would hold it. {BEYOND}"
            ));
        }
        Ok(Moved {
            feet: rests.feet,
            beyond: (!beyond.is_empty()).then(|| beyond.join("; ")),
            full: rests.full,
        })
    }

    /// The least and the most each foot takes per direction with `loads` on
    /// the feet, on the ground, x right of the line, y ahead, z up; none: a
    /// foundation without other feet to take over (a pole, one block, a
    /// slab), or whose beams do that ([`Law::tied`]); on micropiles, which
    /// have no result beyond what they hold.
    pub fn holds(
        &self,
        soft: &[bool],
        loads: &[FootLoad],
        how: Sideways,
    ) -> Option<Vec<[[f64; 2]; 6]>> {
        if self.together() || matches!(self.of, Of::Piled(..)) {
            return None;
        }
        let pushed = self.pushed(loads);
        (pushed.iter().zip(soft).enumerate())
            .map(|(k, (load, soft))| {
                let mut out = self.pad(k, *soft)?.limits(load, how);
                // (What the ground's push takes of the friction, all of it at
                // most; where it would help it does not count.)
                for (i, out) in out.iter_mut().take(2).enumerate() {
                    let own = load.force[i] - loads[k].force[i];
                    out[0] = (out[0] - own.min(0.0)).min(0.0);
                    out[1] = (out[1] - own.max(0.0)).max(0.0);
                }
                Some(out)
            })
            .collect()
    }

    /// The most each foot can be pressed (below 0) and pulled, N, whatever
    /// else acts on it: pressed in its middle and not pushed sideways. None:
    /// a pole, one block, a slab, feet tied by beams.
    pub fn upright(&self, soft: &[bool]) -> Option<Vec<[f64; 2]>> {
        if self.together() {
            return None;
        }
        (soft.iter().enumerate())
            .map(|(k, soft)| {
                if let Some(p) = self.on_piles(k, *soft) {
                    return Some([0.0 - p.pressed(), p.uplift]);
                }
                let pad = self.pad(k, *soft)?;
                Some([0.0 - pad.ground.evenly(&pad.site), pad.holds])
            })
            .collect()
    }

    /// What it takes for granted.
    pub fn taken(&self) -> Vec<&'static str> {
        let uphill = (self.pushes.iter().any(Option::is_some)).then_some(UPHILL);
        let of = match &self.of {
            Of::Leans(..) => vec![LEANS],
            Of::Piled(p, whole) => {
                let mut out = vec![PILED, PILES_SETTLE, PILES_HOLD];
                out.push(if self.slab.is_some() {
                    ON_SLAB
                } else {
                    PILES_STIFF
                });
                out.extend(p.iter().any(|p| p.on_bed).then_some(PILES_ON_BED));
                out.extend(whole.is_some().then_some(SLIPPED));
                out
            }
            Of::Pads(p, whole) | Of::Tied(p, whole, _) => {
                let mut out = match &self.of {
                    Of::Tied(_, _, ties) => {
                        let beams = if ties.cracks() { CRACKED } else { WHOLE };
                        vec![TIED, NEIGHBOURS, beams, TIED_LIMITS, TOGETHER]
                    }
                    _ if self.slab.is_some() => {
                        let mut out = vec![PADS, ON_SLAB];
                        out.extend(whole.is_some().then_some(SLIPPED_ALL));
                        out.extend(
                            p.iter()
                                .any(|p| p.ground.0.is_empty())
                                .then_some(NO_STRENGTH),
                        );
                        return out.into_iter().chain(uphill).collect();
                    }
                    _ => vec![PADS, NEIGHBOURS, AT_LIMITS],
                };
                if whole.is_some() {
                    out.push(SLIPPED);
                }
                out.push(if self.stiffest_given() { STIFF } else { HELD });
                if p.iter().any(|p| p.ground.0.is_empty()) {
                    out.push(NO_STRENGTH);
                }
                out
            }
        };
        let missing = self.push_missing.then_some(UPHILL_MISSING);
        of.into_iter().chain(uphill).chain(missing).collect()
    }
}

const LEANS: &str = "the foundation leans by the largest tilt its methods give for these loads, \
     put the way the overturning moment acts (safe side): the pole that bends in ground that gives \
     way, the stiff body on springs, a block as published too. How far it shifts sideways or \
     settles does nothing to a structure on one foot, and is left out";

const PILED: &str = "each footing on micropiles moves as a stiff pad on its piles, each a spring \
     along its axis and a beam in the ground across it that yields; the steel foot moves by the \
     shift of the underside and by the tilt times its height above it. A soft foot gives as much \
     as it can (safe side): only the piles' steel bends, their heads turn freely unless they are \
     said to turn only with the pad (page Measures, *Its head in the pad*: `head = \"fixed\"`), \
     the ground beside each has what is left in the shadow of the others whichever way they move, \
     and neither the ground under the pad nor that beside it holds anything";

const PILES_SETTLE: &str = "NOT ON THE SAFE SIDE: the ground the piles stand in settles when the group \
     presses on it, a pile slips along its grout before it gives way, steel that yields in bending bends \
     on, and ground creeps; none of it is calculated, and each moves a foot farther; safe on rock with \
     the piles under their resistance to axial force and bending together, or with a stiffness from a \
     load test at that load and the settlement of the group given as a movement of the feet";

const PILES_HOLD: &str = "a foot with a pile loaded beyond what the ground, its steel or its grout holds, \
     or pulled with more than all of them hold together, has no result: how the other piles and the \
     other feet take over is not calculated";

const PILES_STIFF: &str = "a stiff foot on micropiles does not move at all, as nothing says how stiff piles \
     can be at most: safe side, the differences between the feet come out too large";

const PILES_ON_BED: &str = "NOT ON THE SAFE SIDE: the piles alone do not hold a footing upright, so the \
     ground under its pad is counted on with its subgrade modulus; ground that settles away leaves \
     nothing there, and whether it carries its share is not looked at here; safe with piles in two rows \
     each way, or with the lowest modulus expected and a check of the pad";

const PADS: &str = "each footing settles, rises, tilts and shifts as a stiff body under its own \
     foot's loads; the steel foot moves by the shift of the underside and by the tilt times its \
     height above it. Shift: Pais and Kausel 1988 in NIST GCR 12-917-21 (2012), table 2-2a, for a \
     pad on the surface, over the part of the base still pressed. A footing whose base slides, holds \
     no moment, or presses too much at its edge while the leg pulls, moves between the springs of \
     the ground beside it";

const TIED: &str = "the footings and the beams between them are solved together: each footing \
     settles, rises, tilts and shifts as a stiff body under what the beams leave it, each half of a \
     beam on the ground of the footing beside it. Shift: Pais and Kausel 1988 in NIST GCR 12-917-21 \
     (2012), table 2-2a, for a pad on the surface, over the part of the base still pressed, up to the \
     friction of what presses there; the ground beside is left out (safe side). What the beams' own \
     weight bends them is there before the structure and strains it no more";

const ON_SLAB: &str = "the slab is one stiff footing under all feet, on the soft end of its ground (safe \
     side: on stiffer ground the structure stands more upright, which is calculated too): it sinks and \
     leans, and the structure with it, unstrained. NOT ON THE SAFE SIDE: that the slab bends, and that \
     the ground is softer under one side than under the other, is left out; the first strains the \
     structure, the second lets it lean more; safe with the slab calculated as a plate on the \
     ground, soft under one side, and the feet's movements given as measured ones";

const SLIPPED_ALL: &str = "the ground has slipped: the slab stands on the strength that is left";

const CRACKED: &str = "every state of the feet is looked at with uncracked and with cracked beams; no \
     proof covers beams in between, or cracked on one side alone";

const WHOLE: &str = "NOT ON THE SAFE SIDE: the beams are calculated uncracked only, as no share of \
     their stiffness left once cracked is given (page Measures, *Stiffness left once cracked*: \
     `cracked_share`); cracked ones let the feet move more against each other; safe once it is \
     given";

pub(crate) const TOGETHER: &str = "under every footing settlement, tilt, shift and the ground \
     under the beams are soft or stiff each by itself: of all 131 072 combinations the worst are \
     searched for this structure in every load case and solved in full. NOT ON THE SAFE SIDE: a \
     worse one can be left. In 50 invented frames, a seventh of all combinations solved, such a \
     one put up to 5 % of the largest force on a foot more on one, 11 % with no highest stiffness \
     of the ground given; up to 19 and 41 % more were under the footings and in the beams, 14 % of \
     what it resists in a member. As far as that shows safe with 5 or 11 % of that force more on \
     every foot, and those shares more there; a highest stiffness (page Ground layers, *Stiffness, \
     highest*: `stiffness_upper`) close to the lowest makes it small";

const TIED_LIMITS: &str = "a footing pulled with all it holds, or pressed with all the ground under it \
     carries (the calculator's resistances, without any factor), takes no more, and the beams hand the \
     rest to the others; the beams are taken to hold what that asks of them. NOT ON THE SAFE SIDE there: \
     left out are strength lost after the peak, creep, loads that come and go, and that a footing whose \
     ground gives way can also stand with less on it than calculated; each of them lets it move farther \
     or hands the others more; safe with every footing under its resistance. One that would sink on by about \
     ten times what it had settled up to there has no result";

const NEIGHBOURS: &str = "what the feet settle each other by is left out: it evens them out, and a \
     structure on a square base leans less by it (safe side); one whose feet stand much closer in \
     one direction than in the other can lean up to about a tenth more in the other";

const STIFF: &str = "a stiff foot has the highest stiffness to be expected of its ground and, \
     pulled, rises as little as it would settle; the footing's depth in the ground, which makes it \
     stiffer still, is left out: safe with a highest stiffness (page Ground layers, *Stiffness, \
     highest*: `stiffness_upper`) that covers it";

const HELD: &str = "a stiff foot does not move at all, as no highest stiffness of the ground is \
     given (page Ground layers, *Stiffness, highest*: `stiffness_upper`): safe side, the \
     differences between the feet come out too large";

const NO_STRENGTH: &str = "NOT ON THE SAFE SIDE: the ground's strength is not given, so whether it \
     still holds a foot at the load found is not looked at here, and its movement would be larger \
     beyond that; safe once a friction angle or an undrained shear strength is given";

const UPHILL: &str = "the ground uphill pushes the foundations downhill all the time, and that is among \
     the loads that move them, not among what the structure gives them. NOT ON THE SAFE SIDE where a \
     load case pushes uphill: it takes a part of that; safe with load cases that push both ways. NOT ON \
     THE SAFE SIDE where the ground alone pushes a footing away: the legs then hold it back, and that \
     is not among their forces; safe with every footing held by its base against the ground's push";

const UPHILL_MISSING: &str = "NOT ON THE SAFE SIDE: the ground uphill pushes the foundation downhill all \
     the time, and that is left out here, as the ground's weight is not given; safe once it is";

/// Said of a stiff foot that takes too much where no highest stiffness is
/// given.
const RIGID: &str = "(its ground is taken as good as rigid, as no highest stiffness is given: safe \
     side, it draws more to it than ground does; a highest stiffness given says how much: page \
     Ground layers, *Stiffness, highest*, `stiffness_upper`)";

/// Said with a foot loaded beyond what holds it.
pub const BEYOND: &str = "Settled so there is no result";

const AT_LIMITS: &str = "a foot at its resistance (the calculator's, without any factor) takes no \
     more and goes on moving, the other feet take the rest; its base then as before, held sideways \
     and sliding, and the worst counts. NOT ON THE SAFE SIDE there: left out are strength lost \
     after the peak, creep, loads that come and go, and water pressed out of clay under a quick \
     load; each of them moves the foot farther or lets it hold less; safe with every foot under \
     its resistance, or with the strength left after a slip given (page Ground layers, *Strength \
     left after a slip*: `strength_left`)";

const SLIPPED: &str = "the ground has slipped: a soft foot stands on the strength that is left, a \
     stiff one on all of it, so that one foot slipped among sound ones is calculated too";

/// The share of a load case's loads up to which feet can carry it at all, by
/// statics alone: whether vertical forces on them exist that are each between
/// its `limits` (N, up on the ground; pressed below 0) and together the same
/// as `of_weight` and that share of the rest of `loads`. 0: not even the own
/// weight; infinite: however large they get.
///
/// `at`: the feet in plan. The sums of forces each within its limits fill a
/// body whose faces belong to the lines through two feet: the feet on one
/// side of such a line all at their one limit, those on the other at the
/// other. The loads are carried as long as they are on the inner side of
/// every face.
pub fn carried_up_to(
    at: &[[f64; 2]],
    of_weight: &[f64],
    loads: &[f64],
    limits: &[[f64; 2]],
) -> f64 {
    let size = (at.iter().flatten()).fold(1.0, |a: f64, v| a.max(v.abs()));
    let mut lines: Vec<Vec<f64>> = Vec::new();
    for (i, a) in at.iter().enumerate() {
        for b in &at[..i] {
            let [x, y] = [b[0] - a[0], b[1] - a[1]];
            let long = x.hypot(y);
            if long < 1e-9 * size {
                continue;
            }
            // How far each foot stands off the line, and along it.
            let off = |f: &[f64; 2]| (x * (f[1] - a[1]) - y * (f[0] - a[0])) / long;
            lines.push(at.iter().map(off).collect());
            // (Every foot on one line: about each of its feet.)
            if lines
                .last()
                .is_some_and(|l| l.iter().all(|v| v.abs() < 1e-9 * size))
            {
                lines.pop();
                for c in [a, b] {
                    let along = |f: &[f64; 2]| (x * (f[0] - c[0]) + y * (f[1] - c[1])) / long;
                    lines.push(at.iter().map(along).collect());
                }
            }
        }
    }
    if lines.is_empty() {
        lines.push(vec![1.0; at.len()]);
    }
    let mut share = f64::INFINITY;
    for line in &lines {
        for side in [1.0, -1.0] {
            let sum = |v: &[f64]| (line.iter().zip(v)).map(|(l, v)| side * l * v).sum::<f64>();
            let most: f64 = (line.iter().zip(limits))
                .map(|(l, [least, most])| match side * l {
                    l if l.abs() < 1e-9 * size => 0.0,
                    l if l > 0.0 => l * most,
                    l => l * least,
                })
                .sum();
            let weight = sum(of_weight);
            let rest = sum(loads) - weight;
            // (What the arithmetic leaves of a foot just at its limit.)
            let hair = 1e-9 * (weight.abs() + rest.abs());
            if weight > most + hair {
                return 0.0;
            }
            if rest > hair {
                share = share.min((most - weight).max(0.0) / rest);
            }
        }
    }
    share
}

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
                "the ground does not hold the foundation, by \"{}\"{}",
                m.title,
                (c.notes.last()).map_or(String::new(), |n| {
                    format!(" ({})", n.replace("NOT CALCULATED: ", ""))
                })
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
        let ground = Strength::of(site.waters()).unwrap_or_default();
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
        let gives_way = pull > 0.0 && self.ground.too_much(&self.site, load).is_some();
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
        let along = b.push[0].hypot(b.push[1]);
        let slides = || (self.ground.0.iter()).any(|(_, g)| along > g.along(plan, b));
        if b.down <= 0.0 || slides() {
            return None;
        }
        self.on_ground(b)
    }

    /// The same as if it did not slide.
    fn on_ground(&self, b: &AtBase) -> Option<([f64; 2], [f64; 2])> {
        let plan = self.site.plan;
        if b.down <= 0.0 {
            return None;
        }
        let off = b.off();
        let more = gaping(plan, off)?;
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
        let state = body.solve(&Load {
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

    /// The same where a foot is at its resistance, the bases holding
    /// sideways as `how` says.
    fn at_limits(&self, load: &FootLoad, soft: bool, how: Sideways) -> Result<Movement, String> {
        if !soft && how != Sideways::Slides {
            return Ok(self.stiff(load));
        }
        let up = match (load.uplift(), soft) {
            (pull, true) if pull > 0.0 => self.deep * rises((pull / self.holds).min(1.0)),
            (_, true) => -load.compression() / self.soft.upright(self.site.plan),
            (_, false) => self.stiff(load)[2],
        };
        let b = AtBase::new(&self.site, load, self.weight);
        let on_base = || self.on_ground(&b);
        let beside = || self.between(load).ok();
        let held = match how {
            Sideways::AsBefore => return self.soft(load),
            Sideways::Held => on_base().or_else(beside),
            Sideways::Slides => beside().or_else(on_base),
        };
        match held {
            Some((shift, tips)) => Ok(self.foot(shift, tips, up)),
            // Lifted, and nothing known of the ground beside: held it stays
            // where it is, sliding it takes nothing.
            None if load.moment == [0.0; 3] => Ok(self.foot([0.0; 2], [0.0; 2], up)),
            None => Err(
                "at its resistance nothing presses under it any more, and what the ground beside \
                 holds of its moment is not known"
                    .into(),
            ),
        }
    }

    /// The least and the most it takes per direction beside the rest of
    /// `load`.
    fn limits(&self, load: &FootLoad, how: Sideways) -> [[f64; 2]; 6] {
        let mut out = [[f64::NEG_INFINITY, f64::INFINITY]; 6];
        let pressed = (self.ground.pressed(&self.site, load))
            .unwrap_or_else(|| self.ground.evenly(&self.site));
        out[2] = [0.0 - pressed, self.holds];
        if how == Sideways::Slides && self.beside.is_err() && !self.ground.0.is_empty() {
            let mut there = *load;
            there.force[2] = load.force[2].clamp(out[2][0], out[2][1]);
            let friction = (self.ground.0.iter())
                .map(|(weight, ground)| {
                    let b = AtBase::new(&self.site, &there, *weight);
                    if b.down > 0.0 {
                        ground.along(self.site.plan, &b).max(0.0)
                    } else {
                        0.0
                    }
                })
                .fold(f64::INFINITY, f64::min);
            let along = load.force[0].hypot(load.force[1]);
            for (out, pushed) in out.iter_mut().zip(&load.force[..2]) {
                // (The way it is pushed.)
                let share = if along > 0.0 {
                    pushed.abs() / along
                } else {
                    1.0
                };
                *out = [0.0 - friction * share, friction * share];
            }
        }
        out
    }

    /// Why no push down at all holds it under the sideways force and the
    /// moment of a pressed foot.
    fn tips(&self, load: &FootLoad) -> Option<String> {
        (load.compression() > 0.0 && self.ground.pressed(&self.site, load).is_none()).then(|| {
            "it tips or its edge gives way under its sideways force and moment, whatever presses \
             on it; how the structure holds it back then is not calculated"
                .to_owned()
        })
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
        self.ground.too_much(&self.site, load).map(|[down, most]| {
            format!(
                "pressed on the ground with {:.0} kN, which carries {:.0} kN there",
                down / 1e3,
                most / 1e3
            )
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
