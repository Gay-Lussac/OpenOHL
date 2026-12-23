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
//! Without a law every result is what it was, bit for bit.

/// The name of every foot alike in measured movements.
pub use ohl_structures_fe::feet::ALL as ALL_FEET;

use ohl_core::budget::Budget;
use ohl_loads::pole::PoleCase;
use ohl_structures_fe::pole::{
    PoleLoading, ShaftAnswer, ShaftCode, ShaftInput, ShaftResult, pole_checks, pole_demand,
};
use ohl_structures_fe::{Loads, Model, Options, Pole, Prescribed, Solution, solve};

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

/// The ground under a structure's feet, for one solve.
pub trait GivingGround: Sync {
    /// How the feet move under `loads`: per foot the force (N) and the
    /// moment (N·m) **on the ground**, structure axes, in the order of
    /// [`Giving::feet`]. It has to give a movement for loads beyond its
    /// limits too, and say so ([`Moved::beyond`]): rounds pass there.
    fn moves(&self, loads: &[[f64; 6]]) -> Result<Moved, String>;

    /// Whether no foot's load moves another foot.
    fn apart(&self) -> bool {
        false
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
) -> Result<(Vec<f64>, Vec<f64>), String> {
    let [force, moment] = largest(loads);
    let (mut own, mut all) = (vec![0.0; held.len()], vec![0.0; held.len()]);
    let mut push = |which: &dyn Fn(&Held) -> bool, dof: usize| -> Result<(), String> {
        let step = 1e-4 * if dof < 3 { force } else { moment };
        let mut more = loads.to_vec();
        for h in held.iter().filter(|h| which(h)) {
            more[h.foot][dof] += step;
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

/// `model` standing on springs and where their ground ends are, settled
/// under `loads` on `ground`; the supports are `feet`.
pub(crate) fn settle(
    model: &Model,
    loads: &Loads,
    feet: &[String],
    ground: &dyn GivingGround,
    budget: &Budget,
) -> Result<(Model, Vec<Prescribed>, Settled), String> {
    let mut nodes = Vec::with_capacity(feet.len());
    for f in feet {
        let n = (model.nodes.iter().position(|n| n.id == *f))
            .ok_or_else(|| format!("foot {f}: no joint of that name in the model"))?;
        nodes.push(n);
    }
    for (n, node) in model.nodes.iter().enumerate() {
        if node.spring.iter().any(|k| *k != 0.0) {
            return Err(format!(
                "joint {} stands on a spring of the structure's own file: that is a ground that \
                 gives already, and a second one under it would count twice; take the spring out \
                 to calculate it on giving feet",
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
    let held: Vec<Held> = (nodes.iter().enumerate())
        .flat_map(|(foot, &node)| (0..6).map(move |dof| Held { node, foot, dof }))
        .filter(|h| model.nodes[h.node].fixed[h.dof] && (h.dof < 3 || model.frame_at(h.node)))
        .collect();
    let options = Options {
        nonlinear: model.analysis.nonlinear,
        stabilise: model.analysis.stabilise,
        ..Options::default()
    };
    let solved = |m: &Model, l: &Loads| {
        solve(m, l, &options, budget)
            .map_err(|e| format!("did not solve: {}", ohl_structures_fe::refusal_text(m, &e)))
    };
    // Once on feet that do not move.
    let mut on = on_ground(&solved(model, loads)?, &nodes);
    let mut moved = ground.moves(&on)?;
    let mut on_springs = model.clone();
    let mut with = loads.clone();
    let mut run = budget.start();
    // What the springs are softer than the ground asks for: more after a
    // round that missed by more than the one before (a foot that begins to
    // lift is softer than it was).
    let mut softer = 1.0;
    let mut before = f64::INFINITY;
    let mut misfit = [f64::INFINITY; 2];
    for round in 1..=ROUNDS {
        run.step().map_err(|e| e.to_string())?;
        let (own, all) = compliance(ground, &held, &on, &moved.feet)?;
        let mut ends = vec![[0.0; 6]; feet.len()];
        for (h, c) in held.iter().zip(&all) {
            let c = softer * c;
            let gives = c > 1e-16;
            let node = &mut on_springs.nodes[h.node];
            // (One that gives nothing stays held, moved as the others' loads
            // move it.)
            node.fixed[h.dof] = !gives;
            node.spring[h.dof] = if gives { 1.0 / c } else { 0.0 };
            ends[h.foot][h.dof] =
                moved.feet[h.foot][h.dof] - if gives { c * on[h.foot][h.dof] } else { 0.0 };
        }
        with.prescribed = (nodes.iter().zip(&ends))
            .filter(|(_, d)| **d != [0.0; 6])
            .map(|(node, displacement)| Prescribed {
                node: *node,
                displacement: *displacement,
            })
            .collect();
        let s = solved(&on_springs, &with)?;
        let now = on_ground(&s, &nodes);
        let then = ground.moves(&now)?;
        // Where the structure's foot is against where the ground has it.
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
            let c = softer * all[i];
            let gives = c > 1e-16;
            let foot = ends[h.foot][h.dof] + if gives { c * now[h.foot][h.dof] } else { 0.0 };
            let miss = (foot - then.feet[h.foot][h.dof]).abs();
            let force = if own[i] > 1e-16 { miss / own[i] } else { 0.0 };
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
        if worst <= 1.0 {
            if let Some(why) = then.beyond {
                return Err(why);
            }
            let settled = Settled {
                feet: then.feet,
                rounds: round,
                misfit,
            };
            return Ok((on_springs, with.prescribed, settled));
        }
        softer = if worst > before {
            f64::min(2.0 * softer, 64.0)
        } else {
            f64::max(softer / 1.2, 1.0)
        };
        before = worst;
        (on, moved) = (now, then);
    }
    Err(not_settled(misfit, ROUNDS))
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
