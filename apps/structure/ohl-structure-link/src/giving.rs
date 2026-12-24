// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! A structure on feet that give (2026-12-23, in active development): the
//! ground under it is handed in as a law ([`GivingGround`]: how far every
//! foot moves under the loads on all of them), and structure and ground are
//! solved in turn until both agree.
//!
//! **Springs whose ground end moves, not imposed movements.** In every round
//! each direction a support holds is a spring of the compliance `d` (m/N),
//! with its ground end at
//!
//! \\( g = u_g(F) - d\,F \\)
//!
//! from the loads `F` of the round before and the movement `u_g` the ground
//! gives under them. Settled, the foot stands where the ground puts it under
//! the load the structure hands it, whatever `d` is, and whether or not one
//! foot's load moves another. The spring only decides how fast that is
//! reached: with `d` the sum of the sizes of a row of the ground's
//! compliance the rounds shrink for an elastic structure on elastic ground,
//! however stiff the structure is. Movements imposed one after the other
//! grow without end as soon as the structure is stiffer than the ground.
//!
//! **A foot at its limit** ([`GivingGround::holds`]) goes on moving under the
//! load it reached: elastic, then flat. Its spring becomes a very soft one
//! that carries that load where the foot stands, moved after it in every
//! round, so that the foot follows the structure and the other feet take the
//! rest. A foot that the structure holds back again is elastic again: the
//! load case is put on once, and what a foot keeps of loads that come and go
//! is not in it.
//!
//! **Feet that move each other** ([`GivingGround::apart`] is false) take one
//! spring per direction only slowly to rest: the loads of the rounds before
//! say where they end (`Ahead`), and the next round begins there. Where that
//! finds no rest the plain rounds are gone through as well.
//!
//! Without a law every result is what it was, bit for bit.

/// The name of every foot alike in measured movements.
pub use ohl_structures_fe::feet::ALL as ALL_FEET;

use ohl_core::budget::Budget;
use ohl_loads::pole::PoleCase;
use ohl_structures_fe::pole::{
    PoleLoading, ShaftAnswer, ShaftCode, ShaftInput, ShaftResult, pole_checks, pole_demand,
};
use ohl_structures_fe::{Loads, MemberKind, Model, Options, Pole, Prescribed, Solution, solve};

use crate::support_solves::{GroundForces, ground_forces};

/// How the feet stand under loads on them.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Moved {
    /// Per foot: shifted (m) and turned (rad) along x, y, z, structure axes
    /// (x right of the line, y ahead, z up).
    pub feet: Vec<[f64; 6]>,
    /// Why this is no answer although a movement is given to go on from: a
    /// foot is loaded beyond what the law holds for. Settled there, the load
    /// case has no result.
    pub beyond: Option<String>,
}

/// The least and the most of the load on the ground per direction, N and
/// N·m; infinite: no limit.
pub type Limits = [[f64; 2]; 6];

/// No limit in any direction.
pub const NO_LIMITS: Limits = [[f64::NEG_INFINITY, f64::INFINITY]; 6];

/// The ground under a structure's feet, for one solve.
pub trait GivingGround: Sync {
    /// How the feet move under `loads`: per foot the force (N) and the
    /// moment (N·m) **on the ground**, structure axes, in the order of
    /// [`Giving::feet`]. It has to give a movement for loads beyond its
    /// limits too, and say so ([`Moved::beyond`]): rounds pass there.
    fn moves(&self, loads: &[[f64; 6]]) -> Result<Moved, String>;

    /// The least and the most each foot takes in each direction, the others
    /// loaded as in `loads`: there it goes on moving under that load. None:
    /// no foot has a limit (what is beyond the law, [`Moved::beyond`] says).
    fn holds(&self, _loads: &[[f64; 6]]) -> Result<Option<Vec<Limits>>, String> {
        Ok(None)
    }

    /// Whether no foot's load moves another foot.
    fn apart(&self) -> bool {
        false
    }

    /// The loads the rounds begin with, where they are known nearly: fewer
    /// rounds, and settled is what agrees as without them. None: those on
    /// feet that do not move.
    fn begins(&self) -> Option<Vec<[f64; 6]>> {
        None
    }
}

/// The ground under the feet of the load cases of a run.
#[derive(Clone, Copy)]
pub struct Giving<'a> {
    /// The structure's supports, in the order of the laws (a pole: any one
    /// name).
    pub feet: &'a [String],
    /// Per load case of the run ([`crate::RunInput::cases`]) its ground;
    /// none: on its supports as written. What is measured of a foot
    /// ([`crate::RunInput::feet`]) is not taken where a law is given: it
    /// belongs into it.
    pub under: &'a [Option<&'a dyn GivingGround>],
}

/// How a load case came to rest on its giving feet.
#[derive(Debug, Clone, PartialEq)]
pub struct Settled {
    /// Per foot of [`Giving::feet`] how it moved ([`Moved::feet`]).
    pub feet: Vec<[f64; 6]>,
    /// The rounds it took.
    pub rounds: u32,
    /// How far the structure's feet and the ground's still miss each other,
    /// m, and what force that is, N.
    pub misfit: [f64; 2],
    /// The feet that go on moving under the most they take.
    pub full: Vec<Full>,
    /// Where some do: which reaches its limit first (none there: not found).
    pub first: Option<First>,
}

/// A foot at its limit in one direction.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Full {
    /// Its place in [`Giving::feet`].
    pub foot: usize,
    /// The direction: x, y, z, about x, y, z.
    pub dof: usize,
    /// The load on the ground it stays at, N or N·m.
    pub load: f64,
    /// How far it moved on from where it reached that load, m or rad.
    pub on: f64,
}

/// The foot that reaches its limit first when all loads but the structure's
/// own weight grow together from nothing.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct First {
    /// Its place in [`Giving::feet`].
    pub foot: usize,
    /// The direction.
    pub dof: usize,
    /// The share of those loads there, on the low side; 0: under the own
    /// weight already.
    pub share: f64,
}

/// The most rounds.
const ROUNDS: u32 = 200;
/// Settled: the misfit under this share of the largest movement and of the
/// largest force on a foot …
const SHARE: f64 = 1e-3;
/// … or under this movement, m, and this turn, rad.
const LEAST: [f64; 2] = [1e-5, 1e-6];
/// The leaning of a pole, tangent, from which the calculation with small
/// angles says nothing any more.
const FALLS: f64 = 0.2;

/// A foot at its limit that goes farther than this, m or rad: nothing holds
/// it any more, as far as a calculation with small movements can say.
const GONE: f64 = 1.0;
/// How near the share at which a foot reaches its limit is looked for.
const NEAR: f64 = 0.01;

/// Said where the rounds do not end.
fn not_settled(misfit: [f64; 2], rounds: u32) -> String {
    format!(
        "did not settle on giving feet: the feet of the structure and the ground under them still \
         miss each other by {:.2} mm or {:.2} kN after {rounds} rounds, so there is no result",
        misfit[0] * 1e3,
        misfit[1] / 1e3
    )
}

/// A direction a support holds.
struct Held {
    node: usize,
    foot: usize,
    dof: usize,
}

/// The loads on the ground from the reactions of `s`.
fn on_ground(s: &Solution, nodes: &[usize]) -> Vec<[f64; 6]> {
    nodes
        .iter()
        .map(|n| {
            s.reactions
                .iter()
                .find(|r| r.node == *n)
                .map_or([0.0; 6], |r| {
                    let ([x, y, z], [a, b, c]) = (r.force, r.moment);
                    [x, y, z, a, b, c].map(|v| 0.0 - v)
                })
        })
        .collect()
}

/// The largest of the forces and of the moments, N and N·m, the moments never
/// under a tenth of a metre times the force.
fn largest(loads: &[[f64; 6]]) -> [f64; 2] {
    let of = |r: std::ops::Range<usize>| {
        (loads.iter().flat_map(|l| l[r.clone()].to_vec())).fold(0.0, |a: f64, v| a.max(v.abs()))
    };
    let force = of(0..3).max(1.0);
    [force, of(3..6).max(0.1 * force)]
}

/// Per direction held what the ground there gives per load at `loads` (m/N,
/// rad/(N·m)): its own, and the sum over the loads of every direction, a metre
/// for a radian.
fn compliance(
    ground: &dyn GivingGround,
    held: &[Held],
    loads: &[[f64; 6]],
    at: &[[f64; 6]],
    flat: &[Option<Flat>],
) -> Result<(Vec<f64>, Vec<f64>), String> {
    let [force, moment] = largest(loads);
    let (mut own, mut all) = (vec![0.0; held.len()], vec![0.0; held.len()]);
    let mut push = |which: &dyn Fn(&Held) -> bool, dof: usize| -> Result<(), String> {
        let step = 1e-4 * if dof < 3 { force } else { moment };
        let mut more = loads.to_vec();
        for (h, flat) in held.iter().zip(flat).filter(|(h, _)| which(h)) {
            // (From its limit back.)
            let back = flat.is_some_and(|f| f.side == 1);
            more[h.foot][dof] += if back { -step } else { step };
        }
        let moved = ground.moves(&more)?.feet;
        for (i, h) in held.iter().enumerate() {
            let c = (moved[h.foot][h.dof] - at[h.foot][h.dof]).abs() / step;
            all[i] += c;
            if h.dof == dof && which(h) {
                own[i] = c;
            }
        }
        Ok(())
    };
    if ground.apart() {
        for dof in (0..6).filter(|d| held.iter().any(|h| h.dof == *d)) {
            push(&|h| h.dof == dof, dof)?;
        }
    } else {
        for h in held {
            push(&|x| x.node == h.node && x.dof == h.dof, h.dof)?;
        }
    }
    Ok((own, all))
}

/// So many rounds are looked back on.
const BACK: usize = 8;

/// What a structure does when one foot after the other is moved, without any
/// loads and in proportion ([`feet_moved`]).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct FeetMoved {
    /// Per foot moved, six each (by 1 m along x, y, z, by 1 rad about them),
    /// what every foot then puts on the ground, N and N·m. A direction no
    /// support holds: nothing.
    pub loads: Vec<Vec<[f64; 6]>>,
    /// The members.
    pub members: Vec<String>,
    /// Per foot moved as `loads` the axial force in each, N (pulled: above 0).
    pub axial: Vec<Vec<f64>>,
}

/// What the structure of `input` does when its supports `feet` are moved one
/// by one: its stiffness as its foundation meets it. Second-order effects are
/// left out; a member that takes a pull alone counts as one that takes both.
///
/// # Errors
///
/// The model does not build or solve, or has no joint of a foot's name.
pub fn feet_moved(
    input: &crate::RunInput,
    feet: &[String],
    options: crate::JointOptions,
    budget: &Budget,
) -> Result<FeetMoved, String> {
    let mut model = crate::run::model_on(input).0?;
    if options.any() {
        model.analysis.end_releases = options.end_releases;
        model.analysis.bolt_slip = options.bolt_slip;
        ohl_structures_fe::joint_stiffness::apply(&mut model);
    }
    let nodes = (feet.iter())
        .map(|f| {
            (model.nodes.iter().position(|n| n.id == *f))
                .ok_or_else(|| format!("foot {f}: no joint of that name in the model"))
        })
        .collect::<Result<Vec<_>, _>>()?;
    let of = Options {
        nonlinear: false,
        stabilise: model.analysis.stabilise,
        ..Options::default()
    };
    for m in &mut model.members {
        if m.kind == MemberKind::Tension {
            m.kind = MemberKind::Truss;
        }
    }
    let none = || (vec![[0.0; 6]; feet.len()], vec![0.0; model.members.len()]);
    let moved = crate::in_case_order(6 * feet.len(), crate::threads(6 * feet.len()), |k| {
        let (node, dof) = (nodes[k / 6], k % 6);
        if !model.nodes[node].fixed[dof] || (dof >= 3 && !model.frame_at(node)) {
            return Ok(none());
        }
        // (A small step, taken as so much of the whole: no joint is moved
        // farther than such a model may be.)
        let step = 1e-3;
        let mut displacement = [0.0; 6];
        displacement[dof] = step;
        let loads = Loads {
            prescribed: vec![Prescribed { node, displacement }],
            ..Loads::default()
        };
        let s = solve(&model, &loads, &of, budget)
            .map_err(|e| ohl_structures_fe::refusal_text(&model, &e))?;
        let on = (on_ground(&s, &nodes).into_iter())
            .map(|l| l.map(|v| v / step))
            .collect();
        Ok((on, s.members.iter().map(|m| m.axial / step).collect()))
    });
    let (loads, axial) = (moved.into_iter())
        .collect::<Result<Vec<_>, String>>()?
        .into_iter()
        .unzip();
    Ok(FeetMoved {
        loads,
        members: model.members.iter().map(|m| m.id.clone()).collect(),
        axial,
    })
}

/// Where rounds of loads on the feet end, from what the last ones made of
/// the loads they began with (the mixing that goes by the name of Anderson).
/// Only how fast the rounds end hangs on it: whether structure and ground
/// agree is looked at in every round as without it.
#[derive(Default)]
struct Ahead {
    /// Per round, the last one last: how much it changed its loads by, and
    /// the loads it gave.
    rounds: Vec<[Vec<f64>; 2]>,
}

impl Ahead {
    /// The loads to go on with after a round from `began` to `gave`.
    fn next(&mut self, began: &[f64], gave: &[f64]) -> Vec<f64> {
        let change: Vec<f64> = gave.iter().zip(began).map(|(g, b)| g - b).collect();
        self.rounds.push([change, gave.to_vec()]);
        if self.rounds.len() > BACK {
            self.rounds.remove(0);
        }
        let less =
            |a: &[f64], b: &[f64]| -> Vec<f64> { a.iter().zip(b).map(|(a, b)| a - b).collect() };
        let dot = |a: &[f64], b: &[f64]| a.iter().zip(b).map(|(a, b)| a * b).sum::<f64>();
        let take = |from: &mut Vec<f64>, share: f64, of: &[f64]| {
            for (f, o) in from.iter_mut().zip(of) {
                *f -= share * o;
            }
        };
        // The mean of the rounds whose changes cancel best: from the last
        // one, less what the differences between them can take away (made
        // square to each other one by one).
        let [mut left, mut out] = [
            &self.rounds[self.rounds.len() - 1][0],
            &self.rounds[self.rounds.len() - 1][1],
        ]
        .map(Clone::clone);
        let mut square: Vec<[Vec<f64>; 2]> = Vec::new();
        for w in self.rounds.windows(2).rev() {
            let [mut change, mut loads] = [0, 1].map(|i| less(&w[1][i], &w[0][i]));
            let size = dot(&change, &change);
            for [c, l] in &square {
                let share = dot(&change, c) / dot(c, c);
                take(&mut change, share, c);
                take(&mut loads, share, l);
            }
            // (One that says nothing new.)
            if dot(&change, &change) <= 1e-8 * size || size == 0.0 {
                continue;
            }
            let share = dot(&left, &change) / dot(&change, &change);
            take(&mut left, share, &change);
            take(&mut out, share, &loads);
            square.push([change, loads]);
        }
        out
    }
}

/// A direction at its limit: which of the two, the load there, and where the
/// structure's foot stands.
#[derive(Debug, Clone, Copy)]
struct Flat {
    side: usize,
    load: f64,
    stands: f64,
}

/// A structure and the ground under it.
struct Settling<'a> {
    model: &'a Model,
    feet: &'a [String],
    ground: &'a dyn GivingGround,
    budget: &'a Budget,
    /// The feet's joints.
    nodes: Vec<usize>,
    held: Vec<Held>,
}

/// How it came to rest.
struct Rest {
    model: Model,
    ends: Vec<Prescribed>,
    settled: Settled,
    /// The largest share of its limit a foot takes, with the foot and the
    /// direction (none: no limit).
    nearest: Option<(f64, usize, usize)>,
}

/// `model` standing on springs and where their ground ends are, settled
/// under `loads` on `ground`; the supports are `feet`.
pub(crate) fn settle(
    model: &Model,
    loads: &Loads,
    feet: &[String],
    ground: &dyn GivingGround,
    budget: &Budget,
) -> Result<(Model, Vec<Prescribed>, Settled), String> {
    let x = Settling::new(model, feet, ground, budget)?;
    let mut rest = x.rest(loads)?;
    if !rest.settled.full.is_empty() {
        rest.settled.first = x.first(loads, &rest.settled.full);
    }
    Ok((rest.model, rest.ends, rest.settled))
}

/// `load` within `limits`.
fn within(load: f64, [least, most]: [f64; 2]) -> f64 {
    load.max(least).min(most)
}

impl<'a> Settling<'a> {
    fn new(
        model: &'a Model,
        feet: &'a [String],
        ground: &'a dyn GivingGround,
        budget: &'a Budget,
    ) -> Result<Self, String> {
        let mut nodes = Vec::with_capacity(feet.len());
        for f in feet {
            let n = (model.nodes.iter().position(|n| n.id == *f))
                .ok_or_else(|| format!("foot {f}: no joint of that name in the model"))?;
            nodes.push(n);
        }
        for (n, node) in model.nodes.iter().enumerate() {
            if node.spring.iter().any(|k| *k != 0.0) {
                return Err(format!(
                    "joint {} stands on a spring of the structure's own file: that is a ground \
                     that gives already, and a second one under it would count twice; take the \
                     spring out to calculate it on giving feet",
                    node.id
                ));
            }
            if node.is_support() && !nodes.contains(&n) {
                return Err(format!(
                    "joint {} is a support without a foundation under it",
                    node.id
                ));
            }
        }
        let held = (nodes.iter().enumerate())
            .flat_map(|(foot, &node)| (0..6).map(move |dof| Held { node, foot, dof }))
            .filter(|h| model.nodes[h.node].fixed[h.dof] && (h.dof < 3 || model.frame_at(h.node)))
            .collect();
        Ok(Self {
            model,
            feet,
            ground,
            budget,
            nodes,
            held,
        })
    }

    fn solved(&self, model: &Model, loads: &Loads) -> Result<Solution, String> {
        let options = Options {
            nonlinear: model.analysis.nonlinear,
            stabilise: model.analysis.stabilise,
            ..Options::default()
        };
        solve(model, loads, &options, self.budget).map_err(|e| {
            format!(
                "did not solve: {}",
                ohl_structures_fe::refusal_text(model, &e)
            )
        })
    }

    /// Which directions are at their limits with `on` on the ground, the
    /// feet standing at `stands` (none: not known yet), from those that were
    /// (`flat`). `on` is put within the limits. Then how far the ground lets
    /// the feet go there, and whether a direction changed.
    fn limit(
        &self,
        on: &mut [[f64; 6]],
        flat: &mut [Option<Flat>],
        stands: Option<&[f64]>,
    ) -> Result<(Moved, bool), String> {
        let Some(limits) = self.ground.holds(on)? else {
            return Ok((self.ground.moves(on)?, false));
        };
        let of = |h: &Held| limits[h.foot][h.dof];
        for (h, f) in self.held.iter().zip(flat.iter()) {
            let load = &mut on[h.foot][h.dof];
            *load = f.map_or(within(*load, of(h)), |f| of(h)[f.side]);
        }
        let moved = self.ground.moves(on)?;
        let mut changed = false;
        for (k, h) in self.held.iter().enumerate() {
            let ends = moved.feet[h.foot][h.dof];
            let limit = of(h);
            let foot = stands.map_or(ends, |s| s[k]);
            flat[k] = match flat[k] {
                // Held back from there by the structure: elastic again (one
                // that takes nothing at all has nowhere to go back to).
                Some(f) if limit[0] < limit[1] && back(f.side, foot, ends) => {
                    changed = true;
                    None
                }
                Some(f) => Some(Flat {
                    load: limit[f.side],
                    stands: foot,
                    ..f
                }),
                None => None,
            };
        }
        Ok((moved, changed))
    }

    /// The structure at rest under `loads`. Feet that move each other are
    /// first tried with [`Ahead`]; where that finds no rest the plain rounds
    /// have the last word, so that looking ahead never costs a result.
    fn rest(&self, loads: &Loads) -> Result<Rest, String> {
        if !self.ground.apart()
            && let Ok(rest) = self.rounds(loads, true)
        {
            return Ok(rest);
        }
        self.rounds(loads, false)
    }

    /// The rounds of [`Self::rest`], looking ahead or not.
    fn rounds(&self, loads: &Loads, looks: bool) -> Result<Rest, String> {
        let (nodes, held) = (&self.nodes, &self.held);
        let mut flat: Vec<Option<Flat>> = vec![None; held.len()];
        // Once on feet that do not move.
        let mut on = match self.ground.begins() {
            Some(on) => on,
            None => on_ground(&self.solved(self.model, loads)?, nodes),
        };
        self.reached(&on, &mut flat, None)?;
        let (mut moved, _) = self.limit(&mut on, &mut flat, None)?;
        let mut on_springs = self.model.clone();
        let mut with = loads.clone();
        let mut run = self.budget.start();
        // What the springs are softer than the ground asks for: more after a
        // round that missed by more than the one before (a foot that begins
        // to lift is softer than it was).
        let mut softer = 1.0;
        let mut before = f64::INFINITY;
        let mut misfit = [f64::INFINITY; 2];
        let mut ahead = Ahead::default();
        // What the round before gave, where the loads now are looked ahead to.
        let mut behind: Option<(Vec<[f64; 6]>, Moved)> = None;
        for round in 1..=ROUNDS {
            run.step().map_err(|e| e.to_string())?;
            let (own, all) = compliance(self.ground, held, &on, &moved.feet, &flat)?;
            let sizes = largest(&on);
            // How much each direction gives per load in this round.
            let gives: Vec<f64> = (held.iter().zip(&all).zip(&flat))
                .map(|((h, c), flat)| match flat {
                    Some(_) => (GONE / sizes[usize::from(h.dof >= 3)]).max(100.0 * c),
                    None => softer * c,
                })
                .collect();
            let mut ends = vec![[0.0; 6]; self.feet.len()];
            for ((h, &c), flat) in held.iter().zip(&gives).zip(&flat) {
                let moves = c > 1e-16;
                let node = &mut on_springs.nodes[h.node];
                // (One that gives nothing stays held, moved as the others'
                // loads move it.)
                node.fixed[h.dof] = !moves;
                node.spring[h.dof] = if moves { 1.0 / c } else { 0.0 };
                let (stands, load) = flat.map_or_else(
                    || (moved.feet[h.foot][h.dof], on[h.foot][h.dof]),
                    |f| (f.stands, f.load),
                );
                ends[h.foot][h.dof] = stands - if moves { c * load } else { 0.0 };
            }
            with.prescribed = (nodes.iter().zip(&ends))
                .filter(|(_, d)| **d != [0.0; 6])
                .map(|(node, displacement)| Prescribed {
                    node: *node,
                    displacement: *displacement,
                })
                .collect();
            let s = match self.solved(&on_springs, &with) {
                Ok(s) => s,
                // (Looked ahead too far: on from what the round before gave.)
                Err(_) if behind.is_some() => {
                    (on, moved) = behind.take().unwrap_or_default();
                    ahead = Ahead::default();
                    continue;
                }
                Err(e) => return Err(tips(&e)),
            };
            let now = on_ground(&s, nodes);
            let feet: Vec<f64> = (held.iter().zip(&gives))
                .map(|(h, c)| {
                    let c = if *c > 1e-16 { *c } else { 0.0 };
                    ends[h.foot][h.dof] + c * now[h.foot][h.dof]
                })
                .collect();
            let mut taken = now.clone();
            let more = self.reached(&now, &mut flat, Some(&feet))?;
            let (then, fewer) = self.limit(&mut taken, &mut flat, Some(&feet))?;
            if let Some((h, _)) = (held.iter().zip(&flat))
                .find(|(_, f)| f.is_some_and(|f| !f.stands.is_finite() || f.stands.abs() > GONE))
            {
                return Err(gone(&self.feet[h.foot], h.dof));
            }
            // Where the structure's foot is against where the ground has it;
            // of one at its limit the load against that limit.
            let sizes = largest(&now);
            let most = |r: std::ops::Range<usize>| {
                (then.feet.iter().flat_map(|f| f[r.clone()].to_vec()))
                    .fold(0.0, |a: f64, v| a.max(v.abs()))
            };
            let far = [most(0..3), most(3..6)];
            let mut worst: f64 = 0.0;
            misfit = [0.0; 2];
            for (i, h) in held.iter().enumerate() {
                let k = usize::from(h.dof >= 3);
                let (miss, force) = if let Some(f) = flat[i] {
                    (0.0, (now[h.foot][h.dof] - f.load).abs())
                } else {
                    let miss = (feet[i] - then.feet[h.foot][h.dof]).abs();
                    (miss, if own[i] > 1e-16 { miss / own[i] } else { 0.0 })
                };
                worst = worst
                    .max(miss / LEAST[k].max(SHARE * far[k]))
                    .max(force / (SHARE * sizes[k]));
                if k == 0 {
                    misfit = [misfit[0].max(miss), misfit[1].max(force)];
                }
            }
            if !worst.is_finite() {
                break;
            }
            if worst <= 1.0 && !more && !fewer {
                if let Some(why) = then.beyond {
                    return Err(why);
                }
                let nearest = self.nearest(&taken)?;
                let mut settled = Settled {
                    feet: then.feet,
                    rounds: round,
                    misfit,
                    full: Vec::new(),
                    first: None,
                };
                for (h, f) in held.iter().zip(&flat) {
                    if let Some(f) = f {
                        let at = &mut settled.feet[h.foot][h.dof];
                        settled.full.push(Full {
                            foot: h.foot,
                            dof: h.dof,
                            load: f.load,
                            on: (f.stands - *at).abs(),
                        });
                        *at = f.stands;
                    }
                }
                return Ok(Rest {
                    model: on_springs,
                    ends: with.prescribed,
                    settled,
                    nearest,
                });
            }
            // (Another foot at its limit is another ground: no measure of
            // how the rounds go; nor are the loads looked ahead to, whose
            // rounds go to and fro on their way.)
            if more || fewer || looks {
                before = f64::INFINITY;
            } else {
                softer = if worst > before {
                    f64::min(2.0 * softer, 64.0)
                } else {
                    f64::max(softer / 1.2, 1.0)
                };
                before = worst;
            }
            let next = (looks && flat.iter().all(Option::is_none))
                .then(|| self.ahead(&mut ahead, &on, &taken))
                .flatten();
            behind = next.is_some().then(|| (taken.clone(), then.clone()));
            (on, moved) = next.unwrap_or((taken, then));
        }
        Err(not_settled(misfit, ROUNDS))
    }

    /// The loads after a round from `began` to `gave` where the rounds before
    /// say they end, and how the ground moves there; none: it gives no
    /// movement under those.
    fn ahead(
        &self,
        ahead: &mut Ahead,
        began: &[[f64; 6]],
        gave: &[[f64; 6]],
    ) -> Option<(Vec<[f64; 6]>, Moved)> {
        let of = |loads: &[[f64; 6]]| -> Vec<f64> {
            self.held.iter().map(|h| loads[h.foot][h.dof]).collect()
        };
        let next = ahead.next(&of(began), &of(gave));
        let mut on = gave.to_vec();
        for (h, v) in self.held.iter().zip(next) {
            on[h.foot][h.dof] = v;
        }
        let moved = self.ground.moves(&on).ok()?;
        Some((on, moved))
    }

    /// Marks the directions whose load on the ground is beyond its limit now;
    /// whether one was not before.
    fn reached(
        &self,
        on: &[[f64; 6]],
        flat: &mut [Option<Flat>],
        stands: Option<&[f64]>,
    ) -> Result<bool, String> {
        let Some(limits) = self.ground.holds(on)? else {
            return Ok(false);
        };
        let mut more = false;
        for (k, h) in self.held.iter().enumerate() {
            let ([least, most], load) = (limits[h.foot][h.dof], on[h.foot][h.dof]);
            // (A hair beyond is what the rounds leave.)
            let hair = 1e-9 * (load.abs() + 1.0);
            if flat[k].is_none() && (load > most + hair || load < least - hair) {
                more = true;
                let side = usize::from(load > most);
                flat[k] = Some(Flat {
                    side,
                    load: [least, most][side],
                    stands: stands.map_or(0.0, |s| s[k]),
                });
            }
        }
        Ok(more)
    }

    /// The largest share of its limit a foot takes.
    fn nearest(&self, on: &[[f64; 6]]) -> Result<Option<(f64, usize, usize)>, String> {
        let limits = self.ground.holds(on)?;
        Ok(limits.and_then(|limits| {
            (self.held.iter())
                .filter_map(|h| {
                    let load = on[h.foot][h.dof];
                    let limit = limits[h.foot][h.dof][usize::from(load > 0.0)];
                    (load != 0.0 && limit.is_finite()).then(|| (load / limit, h.foot, h.dof))
                })
                .max_by(|a, b| a.0.total_cmp(&b.0))
        }))
    }

    /// Which foot reaches its limit first, all `loads` but the own weight
    /// growing together from nothing; `full`: those at their limits under
    /// all of them. None: not found.
    fn first(&self, loads: &Loads, full: &[Full]) -> Option<First> {
        let part = |share: f64| {
            let mut l = loads.clone();
            for n in &mut l.nodal {
                n.force = n.force.map(|v| share * v);
                n.moment = n.moment.map(|v| share * v);
            }
            self.rest(&l)
        };
        // Not reached yet at `low`, reached at `high`, by that foot.
        let (mut low, mut high) = (0.0, 1.0);
        let mut there = *full.first()?;
        let mut last: Option<(f64, f64)> = None;
        let mut share: f64 = 0.0;
        while high - low > NEAR {
            match part(share) {
                Ok(r) if r.settled.full.is_empty() => {
                    low = share;
                    let mut to = 0.5 * (low + high);
                    if let Some((near, foot, dof)) = r.nearest {
                        if 1.0 - near < NEAR {
                            return Some(First { foot, dof, share });
                        }
                        // Straight on from the last two shares, to a hair
                        // short of the limit.
                        if let Some((s, n)) = last.filter(|(_, n)| near > *n) {
                            let on = share + (1.0 - near) * (share - s) / (near - n) - 0.25 * NEAR;
                            if on > low && on < high {
                                to = on.max(low + 0.5 * NEAR);
                            }
                        }
                        last = Some((share, near));
                    }
                    share = to;
                }
                Ok(r) => {
                    there = *r.settled.full.first()?;
                    high = share;
                    if share == 0.0 {
                        break;
                    }
                    share = 0.5 * (low + high);
                }
                Err(_) if share == 0.0 => return None,
                Err(_) => {
                    high = share;
                    share = 0.5 * (low + high);
                }
            }
        }
        Some(First {
            foot: there.foot,
            dof: there.dof,
            share: low,
        })
    }
}

/// Whether a foot at the limit `side` stands short of where the ground lets
/// it go under that load, `ends`.
fn back(side: usize, foot: f64, ends: f64) -> bool {
    let hair = 1e-3 * ends.abs() + 1e-7;
    if side == 1 {
        foot < ends - hair
    } else {
        foot > ends + hair
    }
}

/// Said where the structure solves on feet that do not move, and not on
/// springs as soft as its ground is (`why`, its first words).
fn tips(why: &str) -> String {
    let why = why.split(';').next().unwrap_or(why);
    format!(
        "no equilibrium found on giving feet: on feet that do not move the structure stands, on \
         its ground it tips over or buckles before the two agree ({why})"
    )
}

/// Said where a foot at its limit is held by nothing any more.
fn gone(foot: &str, dof: usize) -> String {
    let way = match dof {
        0 | 1 => "slides",
        2 => "rises or sinks",
        _ => "turns",
    };
    format!(
        "no equilibrium found on giving feet: foot {foot}, at the most its ground holds, {way} on \
         by more than {GONE} {}, and the other feet do not take over what it no longer takes",
        if dof < 3 { "m" } else { "rad" }
    )
}

/// Answers for any shaft without judging it: the forces alone are asked.
struct Unjudged;

impl ShaftCode for Unjudged {
    fn check_shaft(&self, input: &ShaftInput) -> Result<ShaftAnswer, String> {
        let one = ShaftResult {
            section: 0,
            usage: 0.0,
            capacity: 1.0,
            check: String::new(),
            basis: String::new(),
            not_safe: None,
        };
        Ok(ShaftAnswer {
            title: String::new(),
            results: vec![one; input.cases.len()],
        })
    }
}

/// What `on` puts on its ground line when the pole leans by `lean` there
/// (its axis's move per metre of height), with its P-Delta. Err: it
/// buckles, or its solve failed.
pub(crate) fn ground_leaning(
    on: &PoleCase,
    pole: &Pole,
    lean: [f64; 2],
    budget: &Budget,
) -> Result<GroundForces, String> {
    let iced = on.iced(pole);
    let loading = PoleLoading {
        name: "",
        loads: &on.loads,
        wind: on.wind.map(|w| w * iced),
        strength: on.strength,
        self_weight: on.self_weight,
        lean,
    };
    let demand = pole_demand(pole, &loading, true, budget);
    let times = pole_checks(pole, vec![demand], &Unjudged)
        .pop()
        .ok_or("no answer for the pole")??
        .amplification;
    if !times.is_finite() {
        return Err("the pole buckles under its vertical loads: no force at its foot".into());
    }
    Ok(ground_forces(&PoleCase { lean, ..on.clone() }, pole, times))
}

/// The lean at which the pole and the ground under it agree, and how it came
/// to rest there. One foot, so only its lean loads the pole: its vertical
/// loads then stand off the foot. Each round's movement is imposed: it
/// shrinks by the vertical load times its height over the ground's moment
/// per turn, and where that is 1 or more there is no equilibrium at all.
pub(crate) fn settle_pole(
    on: &PoleCase,
    pole: &Pole,
    ground: &dyn GivingGround,
    budget: &Budget,
) -> Result<([f64; 2], Settled), String> {
    let mut lean = [0.0; 2];
    let mut run = budget.start();
    let mut last = [f64::INFINITY; 2];
    for round in 1..=ROUNDS {
        run.step().map_err(|e| e.to_string())?;
        let g = ground_leaning(on, pole, lean, budget)?;
        let ([x, y, z], [a, b, c]) = (g.force, g.amplified_moment());
        let moved = ground.moves(&[[x, y, z, a, b, c]])?;
        let foot = *moved.feet.first().ok_or("no foot under the pole")?;
        let next = [foot[4], -foot[3]];
        let size = next[0].hypot(next[1]);
        let miss = (next[0] - lean[0]).hypot(next[1] - lean[1]);
        if !size.is_finite() || size > FALLS {
            return Err(format!(
                "no equilibrium on giving ground: the pole leans further with every round \
                 ({:.1}° after {round}), because its vertical loads then bend it more than the \
                 ground pushes back",
                size.atan().to_degrees()
            ));
        }
        if miss <= LEAST[1].max(SHARE * size) {
            if let Some(why) = moved.beyond {
                return Err(why);
            }
            let settled = Settled {
                feet: moved.feet,
                rounds: round,
                misfit: [miss * pole.height(), 0.0],
                full: Vec::new(),
                first: None,
            };
            return Ok((next, settled));
        }
        last = [miss * pole.height(), 0.0];
        lean = next;
    }
    Err(not_settled(last, ROUNDS))
}

/// How the `measured` movements move each of `feet` (named, with where they
/// stand): shifted and turned, structure axes. Every foot alike ("all"): the
/// structure as one body about its origin. A pole's one foot is its base.
/// Err: a movement of a foot that is not there.
pub fn measured_at(
    measured: &ohl_structure_loads::PlacedFeet,
    feet: &[String],
    at: &[[f64; 3]],
    pole: bool,
) -> Result<Vec<[f64; 6]>, String> {
    use ohl_structures_fe::feet::{ALL, BASE, rigid_at};
    let mut out = vec![[0.0; 6]; feet.len()];
    for f in &measured.feet {
        let d = f.displacement();
        if f.joint == ALL {
            for (o, at) in out.iter_mut().zip(at) {
                let [x, y, z] = if pole {
                    [d[0], d[1], d[2]]
                } else {
                    rigid_at(d, *at)
                };
                *o = [x, y, z, d[3], d[4], d[5]];
            }
        } else if pole && f.joint == BASE {
            out[0] = d;
        } else {
            let k = (feet.iter().position(|n| *n == f.joint && !pole))
                .ok_or_else(|| format!("a movement of foot {}, which is not there", f.joint))?;
            out[k] = d;
        }
    }
    Ok(out)
}

/// How the point `r` m off a point moves when that one is shifted and turned
/// by `moved` and both belong to one stiff body.
pub fn one_body(moved: [f64; 6], r: [f64; 3]) -> [f64; 3] {
    ohl_structures_fe::feet::rigid_at(moved, r)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Rounds that come 5, 8 and 95 % of the way short each time, tied to
    /// each other: by themselves they need 270 for a millionth.
    #[test]
    fn looking_ahead_ends_where_the_rounds_do() {
        let round = |x: &[f64]| {
            let [a, b, c] = [x[0] - 1.0, x[1] - 2.0, x[2] + 3.0];
            vec![
                1.0 + 0.95 * a + 0.3 * b,
                2.0 - 0.08 * b + 0.1 * c,
                -3.0 + 0.05 * c,
            ]
        };
        let off = |x: &[f64]| (x[0] - 1.0).abs() + (x[1] - 2.0).abs() + (x[2] + 3.0).abs();
        let mut ahead = Ahead::default();
        let mut x = vec![0.0; 3];
        for _ in 0..5 {
            let gave = round(&x);
            x = ahead.next(&x, &gave);
        }
        assert!(off(&x) < 1e-6, "{x:?}");
        // One that has arrived stays.
        let gave = round(&x);
        assert!(off(&ahead.next(&x, &gave)) < 1e-6);
        let mut plain = vec![0.0; 3];
        for _ in 0..100 {
            plain = round(&plain);
        }
        assert!(off(&plain) > 1e-3);
    }
}
