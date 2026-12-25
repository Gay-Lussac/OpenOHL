// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The slope as a whole: a body of ground that slides with the foundation on
//! it. How many times stronger the ground is than the worst such body needs,
//! F, by E. Spencer's method (*Géotechnique* 17, 1967), for every foot under
//! every load case; 1 is equilibrium itself. No limit is put on it here.
//!
//! The ground is cut into upright strips as wide as a foot's foundation,
//! along the fall and every 15° beside it; nothing holds a body at its sides.
//! What stands on a strip loads it with its share. In each strip the worst
//! body is found on a fixed grid (`worst`): through the slope without the
//! structure's loads, and with those of every load case.
//!
//! It takes seconds to minutes, so it is asked for by itself
//! ([`calculate`]), stops when told, and is no part of [`crate::calculate`].

// (Steps of a grid, counts of slices: far below what an f64 holds.)
#![allow(clippy::cast_precision_loss)]

pub(crate) mod said;
mod section;
mod slices;
mod strips;
#[cfg(test)]
mod tests;
mod worst;

use std::f64::consts::PI;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

use ohl_core::budget::{Budget, Stop};
use ohl_foundation_model::foundation::FoundationType;
use ohl_foundation_model::ground::GroundProfile;
use ohl_foundation_model::loads::{FootLoad, SupportLoads};
use serde::Serialize;

pub use self::slices::Unsolved;
use self::slices::{Pull, Solved};
use self::strips::{Strip, Strips};
pub use self::worst::Tally;
use self::worst::{Found, Grid, Look, Room, USED};
use crate::methods::{neutral, not_safe, not_safe_here, safe};
use crate::result::{Assumption, CaseResult, Kind, MethodResult};
use crate::{Input, column, framed, sites, slipped, strength_left, value};

/// The id of its method, for a design code's plugin.
pub const ID: &str = "slope";
/// Its title.
pub const TITLE: &str = "The slope as a whole, with the foundation on it";
const SOURCE: &str = "E. Spencer, Géotechnique 17, 1967, 11-26 (upright slices, forces and moments \
                      in equilibrium); FHWA NHI-06-088, 2006, chapter 6";

/// What the search itself can be off by, of F: the last halving of its grid
/// changes F by less.
pub const FOUND_TO: f64 = USED.until;

/// The body that slides first of those looked at.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Body {
    /// F: how many times stronger the ground is than the body needs.
    pub factor: f64,
    /// By Bishop's formula: Spencer's method has no answer for this body, and
    /// this is lower than every one it has.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub by_bishop: bool,
    /// The way it slides, clockwise from the line ahead, rad.
    pub way: f64,
    /// The feet that stand on it, wholly or in part.
    pub feet: Vec<String>,
    /// How wide the strip is, m.
    pub width: f64,
    /// Its base, uphill first: along the way it slides from beside the
    /// structure's middle, and up from the surface there, m.
    pub base: Vec<[f64; 2]>,
    /// The layer whose underside it follows (none: it is round).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub follows: Option<String>,
    /// With the undrained strengths, where a layer has both.
    pub undrained: bool,
    /// The slope of the forces between its slices, rad.
    pub inclination: f64,
    /// The ground uphill of here has cracked and does not hold it, m along
    /// (none: no crack).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub crack: Option<f64>,
    /// F on the first grid, before its last halving, after it.
    pub steps: [f64; 3],
    /// Bishop's F of a round body, before its corners were moved.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bishop: Option<f64>,
    /// How many bodies right beside it have an answer, and how many not.
    pub beside: [usize; 2],
    /// It reaches as far as was looked, and may go on.
    pub at_edge: bool,
    /// What it takes to draw it.
    #[serde(skip)]
    pub drawn: Drawn,
}

/// The ground round a body, cut upright along the way it slides. Heights and
/// places as in [`Body::base`].
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Drawn {
    /// Where the places along are counted from: right of the structure's
    /// middle and ahead of it, m.
    pub from: [f64; 2],
    /// The edges of its slices, on its base.
    pub slices: Vec<[f64; 2]>,
    /// The surface.
    pub surface: Vec<[f64; 2]>,
    /// The undersides of the layers but the last, by the ground's numbers.
    pub under: Vec<Vec<[f64; 2]>>,
    /// The water (empty: none found).
    pub water: Vec<[f64; 2]>,
    /// The feet on the strip: which, from where to where, and the height of
    /// their underside, m.
    pub feet: Vec<(usize, [f64; 3])>,
}

/// What came of one foot under one load case, or without the structure's
/// loads.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Outcome {
    /// The body with the lowest F (none: nothing pushes any body to slide,
    /// or it is open).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub body: Option<Body>,
    /// Why there is no answer.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub open: Option<String>,
    /// The bodies looked at.
    pub tally: Tally,
}

impl Outcome {
    /// Its F; none: nothing slides, or it is open.
    pub fn factor(&self) -> Option<f64> {
        (self.open.is_none()).then(|| Some(self.body.as_ref()?.factor))?
    }

    /// For ordering, the worst lowest: open before every F, nothing that
    /// slides after them.
    fn rank(&self) -> f64 {
        match self.open {
            Some(_) => f64::NEG_INFINITY,
            None => self.factor().unwrap_or(f64::INFINITY),
        }
    }

    /// The worse of it and `other`, with the bodies of both counted.
    fn or_worse(self, other: Self) -> Self {
        let mut tally = self.tally;
        tally.and(&other.tally);
        let worse = if other.rank() < self.rank() {
            other
        } else {
            self
        };
        Self { tally, ..worse }
    }
}

/// One foot.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct OnFoot {
    /// Its name.
    pub foot: String,
    /// With its foundation but without the structure's loads.
    pub without: Outcome,
    /// Under each load case.
    pub cases: Vec<Outcome>,
}

impl OnFoot {
    /// What counts in load case `k`: the worse of with its loads and without
    /// them, and whether it is the second.
    pub fn counts(&self, k: usize) -> (&Outcome, bool) {
        let (with, without) = (&self.cases[k], &self.without);
        if without.rank() < with.rank() {
            (without, true)
        } else {
            (with, false)
        }
    }

    /// The load case (none: without the loads) with the lowest F, and its
    /// body.
    pub fn lowest(&self) -> Option<(Option<usize>, &Body)> {
        let all = (self.cases.iter().enumerate()).map(|(k, o)| (Some(k), o));
        (std::iter::once((None, &self.without)).chain(all))
            .filter_map(|(k, o)| Some((k, o.body.as_ref().filter(|_| o.open.is_none())?)))
            .min_by(|a, b| a.1.factor.total_cmp(&b.1.factor))
    }
}

/// The slope as a whole.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Slope {
    /// Why it was stopped before its end. **Then no F here is a result**: it
    /// is the lowest found so far.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stopped: Option<String>,
    /// Why it was not calculated; empty: it was.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub missing: Vec<String>,
    /// The slope by itself, anywhere on the surface given: no foundation, no
    /// loads.
    pub by_itself: Outcome,
    /// Per foot (a slab: one).
    pub feet: Vec<OnFoot>,
    /// All bodies looked at.
    pub tally: Tally,
    /// What it assumes.
    pub assumptions: Vec<Assumption>,
    /// What applies to all of it.
    pub notes: Vec<String>,
}

/// How a search is made: when it stops, and who is told how far it is (done,
/// of so many).
#[derive(Clone, Copy)]
pub struct Run<'a> {
    /// Its time limit, and Stop.
    pub budget: &'a Budget,
    /// Told from any thread.
    pub progress: &'a (dyn Fn(usize, usize) + Sync),
}

/// `input` as it is calculated: with the strength left after a slip, a slab
/// as one footing under all feet.
fn taken<T>(input: &Input, f: impl FnOnce(&Input) -> Result<T, String>) -> Result<T, String> {
    let weaker = slipped(input.foundation, input.ground);
    let (foundation, ground) = (weaker.as_ref())
        .map_or((input.foundation, input.ground), |(foundation, ground)| {
            (foundation, ground)
        });
    let input = Input {
        foundation,
        ground,
        ..*input
    };
    if let Some(foundation) = foundation.slab_as_footing() {
        let loads = framed::on_one(input.loads)?;
        return f(&Input {
            foundation: &foundation,
            loads: &loads,
            ..input
        });
    }
    f(&input)
}

/// One search: a strip, and what loads it (none: only the foundations'
/// weight; the slope by itself: not even they).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Task {
    strip: usize,
    undrained: bool,
    case: Option<usize>,
}

/// What the time of a run goes with, before its loads are known: the searches
/// it makes under so many `feet` and load `cases`, times the layers each looks
/// along. (Directions beside the fall for the way a load case pushes are
/// counted as two more.)
pub fn size(foundation: &FoundationType, ground: &GroundProfile, feet: usize, cases: usize) -> f64 {
    let feet = if foundation.slab.is_some() { 1 } else { feet };
    let both = (ground.layers.iter())
        .any(|l| l.friction_angle.is_some() && l.undrained_strength.is_some());
    let kinds = if both { 2 } else { 1 };
    let searches = 11 + feet * 13 * (1 + cases);
    (searches * kinds * ground.layers.len().max(1)) as f64
}

/// The strips under the feet, each foundation as the other methods have it.
fn strips<'a>(input: &Input<'a>) -> Result<Strips<'a>, String> {
    input.foundation.check()?;
    input.ground.check()?;
    input.loads.check()?;
    if input.foundation.footing.is_none() && input.loads.feet.len() != 1 {
        return Err("a pole or a block stands under one foot".into());
    }
    let columns = column::columns(input)?;
    let mut sites = sites(input, &columns)?;
    if input.foundation.frame.is_some() {
        framed::prepare(&mut sites, input)?;
    }
    Strips::new(input, &sites)
}

/// The slope as a whole for the foundations and loads of `input`.
pub fn calculate(input: &Input, run: Run) -> Slope {
    calculate_on(input, run, &USED)
}

fn calculate_on(input: &Input, run: Run, grid: &Grid) -> Slope {
    let of_none = |why: String| Slope {
        stopped: None,
        missing: vec![why],
        by_itself: Outcome::default(),
        feet: Vec::new(),
        tally: Tally::default(),
        assumptions: Vec::new(),
        notes: Vec::new(),
    };
    let mut out =
        taken(input, |input| Ok(search(input, &strips(input)?, run, grid))).unwrap_or_else(of_none);
    if input.ground.taken_times.is_none() && input.ground.strength_left.is_some() {
        out.notes.insert(0, strength_left(input.ground));
    }
    out
}

fn search(input: &Input, strips: &Strips, run: Run, grid: &Grid) -> Slope {
    let tasks = strips.tasks(input.loads);
    let [next, done, whole] = [const { AtomicUsize::new(0) }; 3];
    let (off, why) = (AtomicBool::new(false), Mutex::new(None));
    let threads = std::thread::available_parallelism().map_or(1, usize::from);
    let work = || {
        let mut room = Room::default();
        let mut mine = Vec::new();
        let clock = run.budget.start();
        let go = || {
            if off.load(Ordering::Relaxed) {
                return false;
            }
            let Err(stop) = clock.check() else {
                return true;
            };
            off.store(true, Ordering::Relaxed);
            if let Ok(mut why) = why.lock() {
                why.get_or_insert(match stop {
                    Stop::Cancelled { .. } => "stopped".to_owned(),
                    Stop::TimeLimit { limit, .. } => {
                        format!("its time limit of {:.0} s is over", limit.as_secs_f64())
                    }
                    other @ Stop::IterationLimit { .. } => other.to_string(),
                });
            }
            false
        };
        while go() {
            let k = next.fetch_add(1, Ordering::Relaxed);
            let Some(task) = tasks.get(k) else { break };
            let found = strips.search(task, input.loads, grid, &mut room, &go);
            // (Not cut short.)
            if !off.load(Ordering::Relaxed) {
                whole.fetch_add(1, Ordering::Relaxed);
            }
            mine.push((k, found));
            (run.progress)(done.fetch_add(1, Ordering::Relaxed) + 1, tasks.len());
        }
        mine
    };
    (run.progress)(0, tasks.len());
    let mut found: Vec<(usize, Found)> = std::thread::scope(|s| {
        let all: Vec<_> = (0..threads.min(tasks.len()).max(1))
            .map(|_| s.spawn(work))
            .collect();
        (all.into_iter())
            .flat_map(|t| t.join().unwrap_or_else(|e| std::panic::resume_unwind(e)))
            .collect()
    });
    found.sort_by_key(|f| f.0);
    let stopped =
        (why.into_inner().ok().flatten()).filter(|_| whole.load(Ordering::Relaxed) < tasks.len());
    let mut tally = Tally::default();
    for (_, f) in &found {
        tally.and(&f.tally);
    }
    let outcome = |foot: Option<usize>, case: Option<usize>| {
        let of = (found.iter()).filter(|(k, _)| {
            let t = &tasks[*k];
            strips.all[t.strip].foot == foot && t.case == case
        });
        strips.outcome(of.map(|(k, f)| (&tasks[*k], f)), input)
    };
    let by_itself = outcome(None, None);
    let feet = (input.loads.feet.iter().enumerate())
        .map(|(k, foot)| OnFoot {
            foot: foot.id.clone(),
            without: outcome(Some(k), None),
            cases: (0..input.loads.cases.len())
                .map(|c| outcome(Some(k), Some(c)))
                .collect(),
        })
        .collect();
    let mut out = Slope {
        stopped,
        missing: Vec::new(),
        by_itself,
        feet,
        tally,
        assumptions: assumptions(input),
        notes: strips.notes.clone(),
    };
    let more = out.bodies_said();
    out.notes.extend(more);
    out
}

impl Strips<'_> {
    /// The worst body in the strip of `task` under its loads.
    fn search(
        &self,
        task: &Task,
        loads: &SupportLoads,
        grid: &Grid,
        room: &mut Room,
        go: &dyn Fn() -> bool,
    ) -> Found {
        let strip = &self.all[task.strip];
        let stands = strip.stands(self, task.case.map(|c| &loads.cases[c].feet[..]));
        let holds = strip.holds();
        let mut out = Found::default();
        let along = (0..self.layers.len() - 1)
            .filter(|k| !self.layers[*k].top)
            .map(Some);
        for along in std::iter::once(None).chain(along) {
            let mut reach = strip.reach;
            for wider in 0..3 {
                let me = holds.map(|k| stands[k]);
                let look = Look {
                    section: &strip.sections[usize::from(task.undrained)],
                    begins: [me.map_or(reach[1], |f| f.from), reach[0]],
                    ends: [me.map_or(reach[0], |f| f.to), reach[1]],
                    stands: &stands,
                    holds,
                    pull: Pull::CracksFull,
                    lowest: f64::NEG_INFINITY,
                };
                let found = look.worst(grid, along, room, go);
                let edge = found.worst.as_ref().is_some_and(|w| w.at_edge);
                out.take(found);
                if !edge || wider == 2 || !go() {
                    break;
                }
                reach = reach.map(|v| 1.6 * v);
            }
        }
        out
    }

    /// What the searches of one foot under one load case come to.
    fn outcome<'t>(
        &self,
        of: impl Iterator<Item = (&'t Task, &'t Found)>,
        input: &Input,
    ) -> Outcome {
        let mut out = Outcome::default();
        let mut lowest: Option<(&Task, &Found, f64)> = None;
        let mut answers = false;
        for (t, f) in of {
            out.tally.and(&f.tally);
            answers |= f.worst.is_some();
            let own = [
                f.worst.as_ref().map(|w| w.solved.factor),
                f.doubt.as_ref().map(|d| d.factor),
            ];
            if let Some(own) = own.into_iter().flatten().reduce(f64::min)
                && lowest.is_none_or(|l| own < l.2)
            {
                lowest = Some((t, f, own));
            }
        }
        let Some((task, found, factor)) = lowest else {
            if out.tally.open() > 0 {
                out.open = Some(format!(
                    "none of the {} bodies looked at has an answer, and {} of them could slide ({})",
                    out.tally.bodies,
                    out.tally.open(),
                    why_not(&out.tally)
                ));
            }
            return out;
        };
        let body = self.body(task, found, factor, input);
        if !answers {
            out.open = Some(format!(
                "none of the {} bodies looked at has an answer ({}); by Bishop's formula, which \
                 asks for less, the lowest of the round ones comes to F = {factor:.2}, and lower \
                 ones can be missed",
                out.tally.bodies,
                why_not(&out.tally)
            ));
        } else if !body.by_bishop && body.beside[0] == 0 {
            out.open = Some(format!(
                "the body with the lowest F, {factor:.2}, has none beside it with an answer: it \
                 can be one of the method's own making, and what lies lower is not known"
            ));
        }
        out.body = Some(body);
        out
    }

    fn body(&self, task: &Task, found: &Found, factor: f64, input: &Input) -> Body {
        let strip = &self.all[task.strip];
        let doubt = (found.doubt.as_ref()).filter(|d| d.factor <= factor);
        let worst = found.worst.as_ref().filter(|_| doubt.is_none());
        let base = (doubt.map(|d| &d.base))
            .or(worst.map(|w| &w.base))
            .cloned()
            .unwrap_or_default();
        let loads = task.case.map(|c| &input.loads.cases[c].feet[..]);
        let stands = strip.stands(self, loads);
        let section = &strip.sections[usize::from(task.undrained)];
        let (mut cuts, mut slices) = (Vec::new(), Vec::new());
        section.cut(&base, worst::FINE as f64, &stands, &mut cuts, &mut slices);
        let (first, last) = (base[0][0], base[base.len() - 1][0]);
        let solved = worst.map(|w| w.solved);
        let crack = (solved.filter(|s| s.from > 0))
            .and_then(|s| slices.get(s.from))
            .map(|k| k.s - k.half);
        Body {
            factor,
            by_bishop: doubt.is_some(),
            way: strip.way.rem_euclid(2.0 * PI),
            feet: (strip.on.iter().zip(&stands))
                .filter(|(_, f)| f.from < last && f.to > first)
                .map(|(o, _)| input.loads.feet[o.foot].id.clone())
                .collect(),
            width: strip.width,
            follows: worst
                .and_then(|w| w.along)
                .map(|k| self.layers[k].name.clone()),
            undrained: task.undrained,
            inclination: solved.map_or(0.0, |s: Solved| s.inclination),
            crack,
            steps: worst.map_or([factor; 3], |w| w.steps),
            bishop: worst.and_then(|w| w.bishop),
            beside: worst.map_or([0, 0], |w| w.beside),
            at_edge: worst.is_some_and(|w| w.at_edge),
            drawn: self.drawn(strip, section, &cuts, &base),
            base,
        }
    }

    fn drawn(
        &self,
        strip: &Strip,
        section: &section::Section,
        cuts: &[f64],
        base: &[[f64; 2]],
    ) -> Drawn {
        let (first, last) = (base[0][0], base[base.len() - 1][0]);
        // (As much ground beside it as half its length.)
        let beside = 0.5 * (last - first);
        let (a, b) = (first - beside, last + beside);
        let mut at = vec![a, b];
        at.extend(section.at.iter().map(|k| k.s).filter(|s| *s > a && *s < b));
        at.sort_by(f64::total_cmp);
        let line = |of: &dyn Fn(f64) -> f64| at.iter().map(|s| [*s, of(*s)]).collect::<Vec<_>>();
        let of_layers = (0..self.layers.len() - 1).filter(|k| !self.layers[*k].top);
        Drawn {
            from: strip.from,
            slices: cuts.iter().map(|s| [*s, on(base, *s)]).collect(),
            surface: line(&|s| section.surface(s)),
            under: of_layers.map(|k| line(&|s| section.under(k, s))).collect(),
            water: if self.water {
                line(&|s| section.water(s))
            } else {
                Vec::new()
            },
            feet: (strip.on.iter())
                .map(|o| (o.foot, [o.from, o.to, o.base]))
                .collect(),
        }
    }
}

/// The height of a base at `s`.
fn on(base: &[[f64; 2]], s: f64) -> f64 {
    ohl_foundation_model::ground::height_on(base, s)
}

impl Found {
    /// `o` beside it: the lower of each counts.
    fn take(&mut self, o: Self) {
        self.tally.and(&o.tally);
        let lower = |a: Option<f64>, b: Option<f64>| match (a, b) {
            (Some(a), Some(b)) => b < a,
            (a, _) => a.is_none(),
        };
        let of = |f: &Self| f.worst.as_ref().map(|w| w.solved.factor);
        if lower(of(self), of(&o)) {
            self.worst = o.worst;
        }
        let of = |d: &Option<worst::Doubt>| d.as_ref().map(|d| d.factor);
        if lower(of(&self.doubt), of(&o.doubt)) {
            self.doubt = o.doubt;
        }
    }
}

/// Why bodies have no answer, with how many each.
fn why_not(t: &Tally) -> String {
    let words = [
        (Unsolved::NoEquilibrium, "no equilibrium found"),
        (
            Unsolved::TooSteep,
            "a base too steep against the forces beside it",
        ),
        (Unsolved::Pulls, "too much of the base would have to pull"),
        (
            Unsolved::Outside,
            "the forces between the slices far outside the body",
        ),
    ];
    let all: Vec<String> = (words.iter())
        .filter(|(why, _)| t.of(*why) > 0)
        .map(|(why, words)| format!("{} {words}", t.of(*why)))
        .collect();
    all.join(", ")
}

/// What it assumes.
fn assumptions(input: &Input) -> Vec<Assumption> {
    let mut out = vec![
        safe(
            "each strip is as wide as one foot's foundation and slides by itself: the ground at \
             its sides does not hold it, though it would",
        ),
        safe(
            "a base that would have to pull at the head of the body cracks, the crack full of \
             water",
        ),
        safe("the water stands at its highest, its pressure by the full depth below it"),
        neutral(
            "one inclination of the forces between all slices (Spencer): F is within some percent \
             of methods that let it change along the body",
        ),
        not_safe(
            "the worst body is looked for on a grid: a finer one found an F lower by up to 1 %, by \
             up to 2 % under a foot pulled almost out of its ground; safe with that much more",
        ),
        not_safe(
            "layers and seams that no borehole met are not in it: a thin weak one can decide where \
             the slope slides; safe once the ground is looked at down to below the body drawn",
        ),
        not_safe(
            "earthquakes and digging or washing out at the foot of the slope are not in it, both \
             lower F; safe with the surface as it will be at its worst, and an earthquake checked \
             by itself",
        ),
        not_safe(
            "ground that slides slowly already, or slid once, has less strength than an \
             undisturbed sample; safe with `strength_left`",
        ),
    ];
    let ground = input.ground;
    if (ground.surface.as_ref()).is_some_and(|s| s.points.is_empty()) {
        out.push(not_safe_here(
            "the surface is taken as even over the lengths given (`downhill`, `uphill`): where it \
             gets steeper below the foundation (an edge, a cut, a stream bank) F is lower; safe \
             with its `points`",
        ));
    }
    if ground.surface.is_none() {
        out.push(not_safe_here(
            "the ground is taken as level all round: a bank or a cut beside it is not known; safe \
             once `surface` is given",
        ));
    }
    let f = input.foundation;
    if f.embedded.is_some() {
        out.push(not_safe_here(
            "only bodies that pass below the pole's end are looked at: one that shears the pole \
             off higher up is not; safe where the pole bears the shear force there",
        ));
    }
    if f.footing.as_ref().is_some_and(|f| !f.piles.is_empty()) {
        out.push(safe(
            "micropiles neither hold the body nor take the loads deeper, though they do both",
        ));
    }
    out
}

impl Slope {
    /// The worse of it and `other`, the same foundation and loads in ground
    /// with other values, foot by foot and load case by load case.
    #[must_use]
    pub fn or_worse(mut self, other: Self) -> Self {
        self.tally.and(&other.tally);
        self.stopped = self.stopped.or(other.stopped);
        self.by_itself = self.by_itself.or_worse(other.by_itself);
        for text in other.missing {
            if !self.missing.contains(&text) {
                self.missing.push(text);
            }
        }
        for (mine, its) in self.feet.iter_mut().zip(other.feet) {
            mine.without = std::mem::take(&mut mine.without).or_worse(its.without);
            for (mine, its) in mine.cases.iter_mut().zip(its.cases) {
                *mine = std::mem::take(mine).or_worse(its);
            }
        }
        for text in other.notes {
            if !self.notes.contains(&text) {
                self.notes.push(text);
            }
        }
        self
    }

    /// Whether it was calculated to its end.
    pub fn finished(&self) -> bool {
        self.missing.is_empty() && self.stopped.is_none()
    }

    /// The lowest F of all feet: which foot, under which load case (none:
    /// without the structure's loads), and the body.
    pub fn lowest(&self) -> Option<(usize, Option<usize>, &Body)> {
        (self.feet.iter().enumerate())
            .filter_map(|(k, f)| f.lowest().map(|(c, b)| (k, c, b)))
            .min_by(|a, b| a.2.factor.total_cmp(&b.2.factor))
    }

    /// The feet and load cases (none: without the loads) that are open.
    pub fn open(&self) -> impl Iterator<Item = (&str, Option<usize>, &str)> {
        self.feet.iter().flat_map(|f| {
            let all = (f.cases.iter().enumerate()).map(|(k, o)| (Some(k), o));
            (std::iter::once((None, &f.without)).chain(all))
                .filter_map(|(k, o)| Some((f.foot.as_str(), k, o.open.as_deref()?)))
        })
    }

    /// It in short, to stand beside every verdict: the lowest F with where it
    /// is, the one of the slope by itself, and before them what is wrong
    /// ([`Self::beside_the_verdict`]). `loads`: those it was calculated with.
    pub fn in_short(&self, loads: &SupportLoads) -> String {
        let mut out = Vec::new();
        out.extend(self.beside_the_verdict());
        if self.finished() {
            let of =
                |f: Option<f64>| f.map_or("nothing slides".to_owned(), |f| format!("F = {f:.2}"));
            out.push(match self.lowest() {
                Some((k, case, b)) => format!(
                    "The slope as a whole: F = {:.2} at its lowest (foot {}, {}), by itself {}; F \
                     is how many times stronger the ground is than the worst body needs, 1 is \
                     equilibrium, no limit is put on it here",
                    b.factor,
                    self.feet[k].foot,
                    case.map_or("without the structure's loads".to_owned(), |c| format!(
                        "load case \"{}\"",
                        loads.cases[c].title()
                    )),
                    of(self.by_itself.factor())
                ),
                None if self.open().next().is_some() => return out.join(". "),
                None => format!(
                    "The slope as a whole: nothing pushes a body with a foot on it to slide; the \
                     slope by itself: {}",
                    of(self.by_itself.factor())
                ),
            });
        }
        out.join(". ")
    }

    /// What has to stand beside every verdict, in words: the slope moves (F
    /// below 1), or the foundation makes it worse, or it is open; none:
    /// nothing of that.
    pub fn beside_the_verdict(&self) -> Option<String> {
        if let Some(why) = self.missing.first() {
            return Some(format!(
                "NOT ON THE SAFE SIDE: the slope as a whole is not calculated ({why}); it can \
                 slide with a foundation that holds in it; safe once it is"
            ));
        }
        if let Some(why) = &self.stopped {
            let so_far = self.lowest().map_or(String::new(), |(_, _, b)| {
                format!("; the lowest F found so far is {:.2}", b.factor)
            });
            return Some(format!(
                "NOT ON THE SAFE SIDE: the search for the worst body of the slope is not finished \
                 ({why}){so_far}, and a lower one can follow; safe once it runs to its end"
            ));
        }
        let itself = self.by_itself.factor();
        let lowest = self.lowest();
        let mut out = Vec::new();
        if let Some((_, _, b)) = lowest.filter(|l| l.2.factor < 1.0) {
            out.push(format!(
                "THE SLOPE SLIDES with the foundation on it: F = {:.2}, below 1, the ground is \
                 weaker than the body needs",
                b.factor
            ));
        } else if let Some(f) = itself.filter(|f| *f < 1.0) {
            out.push(format!(
                "THE SLOPE SLIDES by itself: F = {f:.2}, below 1, beside the foundation"
            ));
        }
        if let (Some((_, _, b)), Some(f)) = (lowest, itself)
            && b.factor < f * (1.0 - FOUND_TO)
        {
            out.push(format!(
                "the foundation makes the slope worse: F = {:.2} with it, {f:.2} by itself",
                b.factor
            ));
        }
        let mut open = self.open();
        if let Some((foot, _, why)) = open.next() {
            let more = match open.count() {
                0 => String::new(),
                n => format!("; and {n} more"),
            };
            out.push(format!(
                "NOT ON THE SAFE SIDE: the slope as a whole is open at foot {foot}: {why}{more}; \
                 safe once it is shown another way"
            ));
        }
        (!out.is_empty()).then(|| out.join(". "))
    }

    /// How many bodies were looked at, and what of those without an answer.
    fn bodies_said(&self) -> Vec<String> {
        let mut out = Vec::new();
        let t = &self.tally;
        let mut all = format!("{} bodies looked at", t.bodies);
        if t.of(Unsolved::Rests) > 0 {
            all += &format!(", {} of them pushed by nothing", t.of(Unsolved::Rests));
        }
        if t.open() > 0 {
            all += &format!(", {} without an answer ({})", t.open(), why_not(t));
        }
        out.push(all);
        let Some((_, _, b)) = self.lowest() else {
            return out;
        };
        if b.by_bishop {
            out.push(
                "the lowest F is Bishop's, of a round body Spencer's method has no answer for: \
                 every F of Spencer's is higher, so this one counts (safe side)"
                    .to_owned(),
            );
        } else if b.beside[1] > 0 {
            out.push(format!(
                "NOT ON THE SAFE SIDE: {} of the {} bodies right beside the worst one have no \
                 answer; one of them can be lower; safe where Bishop's formula and the body drawn \
                 give no reason to think so",
                b.beside[1],
                b.beside[0] + b.beside[1]
            ));
        }
        if b.at_edge {
            out.push(
                "NOT ON THE SAFE SIDE: the worst body reaches as far as was looked; a longer one \
                 can be lower; safe with a `surface` given farther"
                    .to_owned(),
            );
        }
        out
    }

    /// It as a method of one foot, for a design code's plugin: its ratio is
    /// 1 / F, the share of the ground's strength that is used. `loads`: those
    /// it was calculated with.
    pub fn method(&self, foot: usize, loads: &SupportLoads) -> MethodResult {
        let mut missing = self.missing.clone();
        missing.extend((self.stopped.as_ref()).map(|w| {
            format!(
                "the search for the worst body is not finished ({w}); run it again with a longer \
                 time limit"
            )
        }));
        let mut assumptions = self.assumptions.clone();
        assumptions.push(neutral(
            "the ratio is 1 / F: the share of the ground's strength that is used, not one of the load",
        ));
        let mut out = MethodResult {
            id: ID,
            title: TITLE,
            source: SOURCE,
            kind: Kind::Failure,
            missing,
            inputs: Vec::new(),
            assumptions,
            cases: Vec::new(),
            governing: None,
        };
        let Some(of) = self.feet.get(foot).filter(|_| out.missing.is_empty()) else {
            return out;
        };
        out.cases = (loads.cases.iter().enumerate())
            .map(|(k, c)| {
                let load = c.feet[foot];
                let [x, y] = load.moment_at(0.0);
                let demand = crate::result::Demand {
                    horizontal: load.horizontal(),
                    moment: x.hypot(y),
                    vertical: -load.force[2],
                };
                let mut case = CaseResult::new(k, c, demand);
                let (counts, without) = of.counts(k);
                case.open.clone_from(&counts.open);
                let Some(body) = (counts.body.as_ref()).filter(|_| counts.open.is_none()) else {
                    if counts.open.is_none() {
                        case.ratio = Some(0.0);
                        case.notes.push("nothing pushes a body to slide".to_owned());
                    }
                    return case;
                };
                case.ratio = Some(1.0 / body.factor);
                case.values = body.values(self);
                if without {
                    case.notes.push(
                        "the lowest F is the one without the structure's loads: they press the \
                         body to its place"
                            .to_owned(),
                    );
                }
                case.notes.push(body.words());
                case
            })
            .collect();
        out.govern(|_| 0.0);
        out
    }
}

impl Body {
    /// What it is, in words: which feet stand on it, how wide it is, where it
    /// goes.
    pub fn words(&self) -> String {
        let (first, last) = (self.base[0], self.base[self.base.len() - 1]);
        let feet = match &self.feet[..] {
            [] => "no foot on it".to_owned(),
            [f] => format!("foot {f} on it"),
            all => format!("feet {} on it", all.join(", ")),
        };
        let shape = match &self.follows {
            Some(l) => format!("along the underside of {l}"),
            None => "round".to_owned(),
        };
        let strength = if self.undrained {
            ", by the undrained strengths"
        } else {
            ""
        };
        format!(
            "the worst body: {feet}, {:.1} m wide, {:.1} m long and up to {:.1} m deep, sliding \
             towards {:.0}° from the line ahead, {shape}{strength}",
            self.width,
            last[0] - first[0],
            self.deepest(),
            self.way.to_degrees()
        )
    }

    /// The deepest its base lies below the surface, m.
    fn deepest(&self) -> f64 {
        (self.drawn.slices.iter())
            .map(|p| on(&self.drawn.surface, p[0]) - p[1])
            .fold(0.0, f64::max)
    }

    fn values(&self, of: &Slope) -> Vec<crate::result::Value> {
        let mut out = vec![value(
            "how many times stronger the ground is than the body needs",
            "F",
            self.factor,
            "",
        )];
        if let Some(f) = of.by_itself.factor() {
            out.push(value("the same of the slope by itself", "F₀", f, ""));
        }
        if let Some(f) = self.bishop {
            out.push(value("by Bishop's formula, round body", "F_B", f, ""));
        }
        out.push(value(
            "the way it slides, from the line ahead",
            "",
            self.way,
            "rad",
        ));
        out.push(value("width of the strip", "b", self.width, "m"));
        out.push(value("deepest below the surface", "", self.deepest(), "m"));
        out
    }
}

/// The way a load pushes level, clockwise from the line ahead, rad; none: it
/// does not.
fn pushes(load: &FootLoad) -> Option<f64> {
    let [right, ahead] = [load.force[0], load.force[1]];
    (right.hypot(ahead) > 1.0).then(|| right.atan2(ahead))
}
