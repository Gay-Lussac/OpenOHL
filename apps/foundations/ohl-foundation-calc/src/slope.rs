// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The slope as a whole: a body of ground that slides with the foundation on
//! it, or right beside it, with the ground it stands against. How many times
//! stronger the ground is than the worst such body needs, F, by E. Spencer's
//! method (*Géotechnique* 17, 1967), for every foot under every load case; 1
//! is equilibrium itself. No limit is put on it here.
//!
//! The ground is cut into upright strips as wide as a foot's foundation,
//! along the fall and every 15° beside it; nothing holds a body at its sides.
//! What stands on a strip loads it with its share. In each strip the worst
//! body is found on a fixed grid (`worst`): with the foundation on it, without
//! the structure's loads and with those of every load case; and with nothing
//! on it, as far from the foot as the ground it needs goes. What lies farther
//! away is looked for too, and only said.
//!
//! It takes seconds to minutes, so it is asked for by itself
//! ([`calculate`]), stops when told, and is no part of [`crate::calculate`].

// (Steps of a grid, counts of slices: far below what an f64 holds.)
#![allow(clippy::cast_precision_loss)]

mod once;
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
use std::time::Duration;

use ohl_core::budget::{Budget, Stop};
use ohl_foundation_model::foundation::FoundationType;
use ohl_foundation_model::ground::GroundProfile;
use ohl_foundation_model::loads::{CaseLoads, FootLoad, SupportLoads};
use ohl_foundation_model::relief::Relief;
use serde::Serialize;

use self::once::Once;
pub use self::once::SameLoads;
pub use self::slices::Unsolved;
use self::slices::{Pull, Solved};
use self::strips::{Strip, Strips};
pub use self::worst::Tally;
use self::worst::{Found, GLANCE, Grid, Look, Room, USED};
use crate::methods::{neutral, not_safe, not_safe_here, safe};
use crate::result::{Assumption, CaseResult, Kind, MethodResult};
use crate::{Input, column, framed, sites, slipped, strength_left, value};

/// The id of its method, for a design code's plugin.
pub const ID: &str = "slope";
/// Its title.
pub const TITLE: &str = "The slope as a whole, with the foundation on it or beside it";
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
    /// The foot it slides away beside (none: it has one on it, or is one of
    /// the slope by itself).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub near: Option<Near>,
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
    /// They stand steeper than any upright cut through this ground can carry,
    /// and than the slope by more than 10°: how steep the slope is, rad. F is
    /// then too low as a rule, and can be a false alarm.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub too_steep: Option<f64>,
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

/// A foot whose ground a body takes that slides without it.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Near {
    /// Its name.
    pub foot: String,
    /// The edges of its foundation, along as in [`Body::base`], m.
    pub edges: [f64; 2],
    /// How far to the right of its middle the body lies, looking the way it
    /// slides, m.
    pub aside: f64,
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

/// What a body is looked at under.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Under {
    /// Nothing: as if no foundation stood there.
    Nothing,
    /// The foundation, without the structure's loads.
    Foundation,
    /// It, with the loads of a load case.
    Case(usize),
}

/// How much steeper than the slope the forces between slices stand at least
/// where they are said to be too steep, rad.
const MORE_THAN_THE_SLOPE: f64 = 10.0 * PI / 180.0;

/// One foot.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct OnFoot {
    /// Its name.
    pub foot: String,
    /// Beside it: nothing on the body, which comes as near as the ground the
    /// foot needs goes.
    pub beside: Outcome,
    /// With its foundation but without the structure's loads.
    pub without: Outcome,
    /// Under each load case.
    pub cases: Vec<Outcome>,
}

impl OnFoot {
    /// What counts in load case `k`: the worst of with its loads, without them
    /// and beside the foot, and which it is.
    pub fn counts(&self, k: usize) -> (&Outcome, Under) {
        let mut worst = (&self.cases[k], Under::Case(k));
        for other in [
            (&self.without, Under::Foundation),
            (&self.beside, Under::Nothing),
        ] {
            if other.0.rank() < worst.0.rank() {
                worst = other;
            }
        }
        worst
    }

    /// Beside it, without the loads, and under each load case.
    fn all(&self) -> impl Iterator<Item = (Under, &Outcome)> {
        let cases = (self.cases.iter().enumerate()).map(|(k, o)| (Under::Case(k), o));
        [
            (Under::Nothing, &self.beside),
            (Under::Foundation, &self.without),
        ]
        .into_iter()
        .chain(cases)
    }

    /// The body with the lowest F, and what it is under.
    pub fn lowest(&self) -> Option<(Under, &Body)> {
        lowest_of(self.all())
    }

    /// The same of those with the foot on them.
    pub fn lowest_on(&self) -> Option<(Under, &Body)> {
        lowest_of(self.all().filter(|(u, _)| *u != Under::Nothing))
    }
}

fn lowest_of<'a>(all: impl Iterator<Item = (Under, &'a Outcome)>) -> Option<(Under, &'a Body)> {
    all.filter_map(|(u, o)| Some((u, o.body.as_ref().filter(|_| o.open.is_none())?)))
        .min_by(|a, b| a.1.factor.total_cmp(&b.1.factor))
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
    /// The load cases that have the loads of one before them, to the last
    /// digit: searched once with it, their results are its own.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub same_loads: Vec<SameLoads>,
    /// What it assumes.
    pub assumptions: Vec<Assumption>,
    /// What applies to all of it.
    pub notes: Vec<String>,
    /// What of the [`size`] it had was searched to its end: what its time goes
    /// with. 0: too little of it to say so.
    #[serde(skip)]
    pub worked: f64,
}

/// How a search is made: when it stops, and who is told how far it is (done,
/// of so many).
#[derive(Clone, Copy)]
pub struct Run<'a> {
    /// Stop, and its time limit where none follows from `slower`.
    pub budget: &'a Budget,
    /// The time limit follows the estimate ([`allowed`]) of what is searched
    /// here, on a computer that takes so many times as long as the one it was
    /// measured on. None: the limit of `budget`.
    pub slower: Option<f64>,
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

/// One search: a strip, and what loads it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Task {
    strip: usize,
    undrained: bool,
    under: Under,
}

/// What the time of a run goes with, before its loads are known: the searches
/// it makes under so many `feet` and load `cases`, times the layers each looks
/// along. With nothing on the slope it searches once more round each bank.
/// (Directions beside the fall for the way a load case pushes are
/// counted as two more.)
pub fn size(foundation: &FoundationType, ground: &GroundProfile, feet: usize, cases: usize) -> f64 {
    let feet = if foundation.slab.is_some() { 1 } else { feet };
    let both = (ground.layers.iter())
        .any(|l| l.friction_angle.is_some() && l.undrained_strength.is_some());
    let kinds = if both { 2 } else { 1 };
    let layers = ground.layers.len().max(1);
    if let Some(r) = strips::relief(ground) {
        let (ways, banks) = strips::banks_round(r);
        let searches = (1 + feet) * (ways + banks) + feet * ways * (1 + cases);
        // (Beside the feet: once more round each bank there too.)
        let across = strips::across(feet) * (ways + banks) as f64 / ways as f64;
        return (searches as f64 + across) * (kinds * layers) as f64;
    }
    let line = (ground.surface.as_ref())
        .map(|s| s.line((ground.slope.as_ref()).map_or(0.0, |s| s.value.si())))
        .unwrap_or_default();
    let banks = strips::banks_in(&line);
    let searches = 11 * (1 + feet) * (1 + banks) + feet * 13 * (1 + cases);
    (searches * kinds * layers) as f64
}

/// The same of `input`, whose loads are known: those searched once count once.
pub fn size_of(input: &Input) -> f64 {
    let once = Once::of(input.loads);
    let feet = input.loads.feet.len();
    size(input.foundation, input.ground, feet, once.different())
}

/// Seconds one search takes one core, along one layer; and how much of the
/// others a computer's cores bring. (Measured, 2026-12-25.)
const SEARCH: f64 = 0.17;
const SHARED: f64 = 0.8;

/// Seconds a search of this [`size`] takes on the computer it was measured on,
/// with as many cores as this one has.
pub fn seconds(size: f64) -> f64 {
    let cores = std::thread::available_parallelism().map_or(1, usize::from);
    size * SEARCH / (1.0 + SHARED * (cores as f64 - 1.0))
}

/// How many times the estimate a search may take, and how long it always may:
/// other work on the computer makes it slower, and one cut short is lost.
const ALLOWED: f64 = 4.0;
const ALWAYS: Duration = Duration::from_secs(300);

/// The time limit of a search estimated to take `seconds`.
pub fn allowed(seconds: f64) -> Duration {
    Duration::try_from_secs_f64((ALLOWED * seconds).ceil()).map_or(ALWAYS, |d| d.max(ALWAYS))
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
        same_loads: Vec::new(),
        assumptions: Vec::new(),
        notes: Vec::new(),
        worked: 0.0,
    };
    let mut out =
        taken(input, |input| search(input, strips(input)?, run, grid)).unwrap_or_else(of_none);
    if input.ground.taken_times.is_none() && input.ground.strength_left.is_some() {
        out.notes.insert(0, strength_left(input.ground));
    }
    out
}

/// The least share of a search that says how long the whole takes.
const ENOUGH: f64 = 0.1;

fn search(input: &Input, mut strips: Strips, run: Run, grid: &Grid) -> Result<Slope, String> {
    let once = Once::of(input.loads);
    let size = size_of(input);
    let budget = match run.slower {
        Some(slower) => (run.budget.clone()).time_limit(allowed(slower * seconds(size))),
        None => run.budget.clone(),
    };
    let (off, why) = (AtomicBool::new(false), Mutex::new(None));
    let threads = std::thread::available_parallelism().map_or(1, usize::from);
    let clock = budget.start();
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
    // Each of `many` on the cores there are, in order; those not begun when it
    // stops are missing.
    let each = |many: usize, look: &(dyn Fn(usize, &mut Room) -> Found + Sync)| {
        let next = AtomicUsize::new(0);
        let work = || {
            let (mut room, mut mine) = (Room::default(), Vec::new());
            while go() {
                let k = next.fetch_add(1, Ordering::Relaxed);
                if k >= many {
                    break;
                }
                mine.push((k, look(k, &mut room)));
            }
            mine
        };
        let mut found: Vec<(usize, Found)> = std::thread::scope(|s| {
            let all: Vec<_> = (0..threads.min(many)).map(|_| s.spawn(work)).collect();
            (all.into_iter())
                .flat_map(|t| t.join().unwrap_or_else(|e| std::panic::resume_unwind(e)))
                .collect()
        });
        found.sort_by_key(|f| f.0);
        found
    };
    // Coarsely across the ways through the feet, then the lowest like these.
    let mut tally = Tally::default();
    let across = strips.beside_the_feet()?;
    if !across.is_empty() {
        let found = each(across.len(), &|k, room| {
            strips.free(&across[k], &GLANCE, room, &go)
        });
        let mut lowest = Vec::new();
        for (k, f) in &found {
            tally.and(&f.tally);
            lowest.extend(f.factor().map(|f| (f, &across[*k])));
        }
        lowest.sort_by(|a, b| a.0.total_cmp(&b.0));
        let lowest: Vec<&Strip> = lowest.into_iter().map(|l| l.1).collect();
        strips.through(&lowest)?;
    }
    let tasks = strips.tasks(input.loads, &once);
    let [done, whole] = [const { AtomicUsize::new(0) }; 2];
    (run.progress)(0, tasks.len());
    let found = each(tasks.len(), &|k, room| {
        let task = &tasks[k];
        let strip = &strips.all[task.strip];
        let found = strips.search(strip, task, &input.loads.cases, grid, room, &go);
        // (Not cut short.)
        if !off.load(Ordering::Relaxed) {
            whole.fetch_add(1, Ordering::Relaxed);
        }
        (run.progress)(done.fetch_add(1, Ordering::Relaxed) + 1, tasks.len());
        found
    });
    let whole = whole.into_inner();
    let stopped = (why.into_inner().ok().flatten()).filter(|_| whole < tasks.len());
    let share = whole as f64 / tasks.len().max(1) as f64;
    for (k, f) in &found {
        // (For each of the load cases it stands for, as if each were searched.)
        let times = match tasks[*k].under {
            Under::Case(c) => once.times(c),
            Under::Nothing | Under::Foundation => 1,
        };
        (0..times).for_each(|_| tally.and(&f.tally));
    }
    let outcome = |foot: Option<usize>, under: Under| {
        let of = (found.iter()).filter(|(k, _)| {
            let t = &tasks[*k];
            strips.all[t.strip].foot == foot && t.under == under
        });
        strips.outcome(of.map(|(k, f)| (&tasks[*k], f)), input)
    };
    let by_itself = outcome(None, Under::Nothing);
    let feet = (input.loads.feet.iter().enumerate())
        .map(|(k, foot)| {
            let mut beside = outcome(Some(k), Under::Nothing);
            strips.found_elsewhere(&mut beside, &by_itself, k, input);
            // (One that slides already is said as it is.)
            if beside.open.is_none() && beside.factor().is_none_or(|f| f >= 1.0) {
                beside.open = strips.terrain_ends(k);
            }
            let mut cases: Vec<Outcome> = Vec::with_capacity(input.loads.cases.len());
            for c in 0..input.loads.cases.len() {
                let first = once.first(c);
                cases.push(match first == c {
                    true => outcome(Some(k), Under::Case(c)),
                    false => cases[first].clone(),
                });
            }
            OnFoot {
                foot: foot.id.clone(),
                beside,
                without: outcome(Some(k), Under::Foundation),
                cases,
            }
        })
        .collect();
    let mut out = Slope {
        stopped,
        missing: Vec::new(),
        by_itself,
        feet,
        tally,
        same_loads: once.named(input.loads),
        assumptions: assumptions(input, &strips),
        notes: strips.notes.clone(),
        worked: if share < ENOUGH { 0.0 } else { share * size },
    };
    let farther = out.farther().and_then(Body::false_alarm);
    let farther = out.farther_away().into_iter().chain(farther).collect();
    let same = once::said(&out.same_loads).into_iter().collect();
    let more = [out.bodies_said(), same, farther];
    out.notes.extend(more.into_iter().flatten());
    Ok(out)
}

impl Strips<'_> {
    /// The worst body in `strip`, the one of `task`, under its loads.
    fn search(
        &self,
        strip: &Strip,
        task: &Task,
        loads: &[CaseLoads],
        grid: &Grid,
        room: &mut Room,
        go: &dyn Fn() -> bool,
    ) -> Found {
        let stands = strip.stands(self, task.under, loads);
        // (With nothing on it: it comes near enough to the foot.)
        let free = task.under == Under::Nothing;
        let holds = strip.holds().filter(|_| !free);
        let near = strip.near(self).filter(|_| free);
        let me = holds.map(|k| [stands[k].from, stands[k].to]);
        let mut out = Found::default();
        // (A bank much shorter than the rest falls between the steps of the
        // grid: once more round each.)
        let banks = strip.banks.iter().filter(|_| free).map(Some);
        for bank in std::iter::once(None).chain(banks) {
            let along = (0..self.layers.len() - 1)
                .filter(|k| !self.layers[*k].top)
                .map(Some);
            for along in std::iter::once(None).chain(along) {
                let mut reach = bank.map_or(strip.reach, |b| b.reach);
                for wider in 0..3 {
                    // (The last place a body begins at, and the first it ends
                    // at.)
                    let [mut begins, mut ends] = me
                        .or(near.map(|[from, to]| [to, from]))
                        .unwrap_or([reach[1], reach[0]]);
                    if free {
                        let [upper, lower] = bank.map_or([reach[0], reach[1]], |b| b.at);
                        (begins, ends) = (begins.min(lower), ends.max(upper));
                        if begins <= reach[0] || ends >= reach[1] {
                            break;
                        }
                    }
                    let look = Look {
                        section: &strip.sections[usize::from(task.undrained)],
                        begins: [begins, reach[0]],
                        ends: [ends, reach[1]],
                        stands: &stands,
                        holds,
                        under: (free && self.layers[0].top).then_some(0),
                        before: near.map(|n| n[1]),
                        pull: Pull::CracksFull,
                        lowest: f64::NEG_INFINITY,
                    };
                    let found = look.worst(grid, along, room, go);
                    let edge = found.worst.as_ref().is_some_and(|w| w.at_edge);
                    out.take(found);
                    if !edge || wider == 2 || !go() {
                        break;
                    }
                    // (Along a terrain it ends where that does.)
                    if strip.ends.is_some() && bank.is_none() {
                        break;
                    }
                    let wide = 0.3 * (reach[1] - reach[0]);
                    reach = [reach[0] - wide, reach[1] + wide];
                    if strip.ends.is_some() {
                        let all = strip.reach;
                        reach = [reach[0].max(all[0]), reach[1].min(all[1])];
                    }
                }
            }
        }
        out
    }

    /// The worst body with nothing on `strip`, by all strengths.
    fn free(&self, strip: &Strip, grid: &Grid, room: &mut Room, go: &dyn Fn() -> bool) -> Found {
        let mut out = Found::default();
        for undrained in self.kinds() {
            let task = Task {
                strip: 0,
                undrained: *undrained,
                under: Under::Nothing,
            };
            out.take(self.search(strip, &task, &[], grid, room, go));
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
                 asks for less, the lowest of the round ones comes to F = {}, and lower \
                 ones can be missed",
                out.tally.bodies,
                why_not(&out.tally),
                f_of(factor)
            ));
        } else if !body.by_bishop && body.beside[0] == 0 {
            out.open = Some(format!(
                "the body with the lowest F, {}, has none beside it with an answer: it \
                 can be one of the method's own making, and what lies lower is not known",
                f_of(factor)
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
        let stands = strip.stands(self, task.under, &input.loads.cases);
        let section = &strip.sections[usize::from(task.undrained)];
        let (mut cuts, mut slices) = (Vec::new(), Vec::new());
        section.cut(&base, worst::FINE as f64, &stands, &mut cuts, &mut slices);
        let (first, last) = (base[0][0], base[base.len() - 1][0]);
        let solved = worst.map(|w| w.solved);
        let crack = (solved.filter(|s| s.from > 0))
            .and_then(|s| slices.get(s.from))
            .map(|k| k.s - k.half);
        let near = (task.under == Under::Nothing)
            .then(|| self.near(strip, input))
            .flatten();
        let from = crack.unwrap_or(first);
        let falls = ((section.surface(from) - section.surface(last)) / (last - from)).atan();
        let strongest = (section.soils.iter()).fold([0.0_f64; 2], |[c, f], s| {
            [c.max(s.cohesion), f.max(s.friction)]
        });
        let too_steep = solved
            .filter(|s| s.inclination > falls + MORE_THAN_THE_SLOPE)
            .filter(|s| slices::beyond(&mut slices, s, strongest))
            .map(|_| falls);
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
            too_steep,
            crack,
            steps: worst.map_or([factor; 3], |w| w.steps),
            bishop: worst.and_then(|w| w.bishop),
            beside: worst.map_or([0, 0], |w| w.beside),
            at_edge: worst.is_some_and(|w| w.at_edge),
            drawn: self.drawn(strip, section, &cuts, &base, near.as_ref()),
            near,
            base,
        }
    }

    /// The foot of `strip`, for a body with nothing on it.
    fn near(&self, strip: &Strip, input: &Input) -> Option<Near> {
        let own = &strip.on[strip.holds()?];
        Some(Near {
            foot: input.loads.feet[own.foot].id.clone(),
            edges: [own.from, own.to],
            aside: strip.aside.unwrap_or(0.0),
        })
    }

    /// The worst body of the slope by itself, where it takes ground that
    /// `foot` needs and is lower than what was found `beside` it: the surface
    /// is the same everywhere across its fall, so the body can slide there.
    fn found_elsewhere(
        &self,
        beside: &mut Outcome,
        by_itself: &Outcome,
        foot: usize,
        input: &Input,
    ) {
        if by_itself.rank() >= beside.rank() {
            return;
        }
        let Some(body) = by_itself.body.as_ref().filter(|_| by_itself.open.is_none()) else {
            return;
        };
        let strip = (self.all.iter())
            .find(|s| s.foot == Some(foot) && s.way.rem_euclid(2.0 * PI) == body.way);
        if let Some((strip, by)) = strip.and_then(|s| Some((s, self.same_height(s)?)))
            && let Some([from, to]) = strip.near(self)
            && body.crack.unwrap_or(body.base[0][0]) + by <= to
            && body.base[body.base.len() - 1][0] + by >= from
            && self.beside(strip, body.drawn.from)
        {
            let mut body = body.moved(by);
            if strip.ends.is_some() {
                // (It stays where it is: the terrain is another one here.)
                let (sin, cos) = strip.way.sin_cos();
                let [x, y] = [0, 1].map(|k| body.drawn.from[k] - strip.from[k]);
                body.near = self.near(strip, input).map(|n| Near {
                    aside: x * cos - y * sin,
                    ..n
                });
                beside.body = Some(body);
                return;
            }
            let section = &strip.sections[usize::from(body.undrained)];
            let cuts: Vec<f64> = body.drawn.slices.iter().map(|p| p[0]).collect();
            body.near = self.near(strip, input);
            body.width = strip.width;
            body.drawn = self.drawn(strip, section, &cuts, &body.base, body.near.as_ref());
            beside.body = Some(body);
        }
    }

    fn drawn(
        &self,
        strip: &Strip,
        section: &section::Section,
        cuts: &[f64],
        base: &[[f64; 2]],
        near: Option<&Near>,
    ) -> Drawn {
        let (first, last) = (base[0][0], base[base.len() - 1][0]);
        // (As much ground beside it as half its length, and the foot whose
        // ground it takes.)
        let beside = 0.5 * (last - first);
        let [from, to] = near.map_or([first, last], |n| n.edges);
        let (a, b) = (
            (first - beside).min(from - 1.0),
            (last + beside).max(to + 1.0),
        );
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
            feet: strip.feet(),
        }
    }
}

/// The height of a base at `s`.
fn on(base: &[[f64; 2]], s: f64) -> f64 {
    ohl_foundation_model::ground::height_on(base, s)
}

impl Found {
    /// The lowest F, by Bishop's formula where that is lower.
    fn factor(&self) -> Option<f64> {
        let worst = self.worst.as_ref().map(|w| w.solved.factor);
        let doubt = self.doubt.as_ref().map(|d| d.factor);
        worst.into_iter().chain(doubt).reduce(f64::min)
    }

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

/// F, as it is written beside 1: one below it never reads 1.00.
pub fn f_of(factor: f64) -> String {
    ohl_document::limit::shown_least(factor, 1.0, 2)
}

/// The symbols of the values that are an F ([`f_of`]).
pub(crate) const FACTORS: [&str; 3] = ["F", "F₀", "F_B"];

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

/// Said where layers are taken along with a surface that is the line's
/// terrain.
fn as_deep_everywhere(ground: &GroundProfile, relief: &Relief) -> Option<Assumption> {
    let drilled = !ground.boreholes.is_empty();
    if drilled && ground.boreholes.iter().all(|b| b.surface.is_some()) {
        return Some(safe(
            "between boreholes with heights each layer lies as deep below the line's terrain as \
             below theirs, or at the height it has there: the weaker one counts",
        ));
    }
    let own = |k: usize| ground.layers[k].slope.is_some();
    let last = ground.layers.len().saturating_sub(1);
    let water = ground.water.as_ref().is_some_and(|w| w.depth.is_some());
    let along = drilled
        || !(0..last).all(own)
        || (water && ground.water.as_ref().is_some_and(|w| w.slope.is_none()));
    let level = relief.is_level();
    (along && !level).then(|| {
        not_safe_here(
            "the layers and the groundwater lie as deep below the line's terrain as the ground's \
             file has them below its surface, also down a bank and where the terrain is as high as \
             nobody drilled: a weak layer or water that comes out of a bank is then missed; safe \
             with boreholes that give the height of the surface (page Ground layers, *Height of \
             the surface*: `surface`), or with a slope given for every underside and for the water \
             (page Ground layers, *Underside slopes by*: `slope`, *It slopes by*: `slope`; 0 deg: \
             level)",
        )
    })
}

/// What it assumes.
fn assumptions(input: &Input, strips: &Strips) -> Vec<Assumption> {
    let mut out = vec![
        safe(
            "each strip is as wide as one foot's foundation and slides by itself: the ground at \
             its sides does not hold it, though it would",
        ),
        safe(
            "ground beside a foundation that slides without it counts like the ground it stands \
             on, as if no concrete were in its way",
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
            "the worst body is looked for on a grid: far finer ones found an F lower by up to 1 % \
             with a foot on the body, by up to 2 % beside it, by up to 10 % beside it at a bank \
             steeper than 45°; safe with that much more",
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
             undisturbed sample; safe with the strength left after a slip given (page Ground \
             layers, *Strength left after a slip*: `strength_left`)",
        ),
    ];
    let ground = input.ground;
    if (ground.surface.as_ref()).is_some_and(|s| s.points.is_empty()) {
        out.push(not_safe_here(
            "the surface is taken as even over the lengths given (page Ground layers, *Downhill*: \
             `downhill`, *Uphill*: `uphill`): where it gets steeper below the foundation (an edge, \
             a cut, a stream bank) F is lower; safe with its points given (page Ground layers, \
             *Points, uphill first*: `points`)",
        ));
    }
    if let Some(r) = strips::relief(ground) {
        out.extend(strips.with_any_terrain().iter().map(|t| not_safe(t)));
        out.extend(as_deep_everywhere(ground, r));
    } else if ground.surface.is_none() {
        out.push(not_safe_here(
            "the ground is taken as level all round: a bank or a cut beside it is not known; safe \
             once the surface is given (page Ground layers, *The surface along its fall*: \
             `surface`)",
        ));
    }
    if !ground.boreholes.is_empty() || ground.layers.iter().any(|l| l.slope.is_some()) {
        out.push(not_safe_here(
            "the layers are not the same everywhere: ground that slides left or right of the \
             strips through the feet is not looked at, and can be weaker; safe with the weakest \
             profile taken everywhere",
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
        self.worked += other.worked;
        self.by_itself = self.by_itself.or_worse(other.by_itself);
        for text in other.missing {
            if !self.missing.contains(&text) {
                self.missing.push(text);
            }
        }
        for (mine, its) in self.feet.iter_mut().zip(other.feet) {
            mine.beside = std::mem::take(&mut mine.beside).or_worse(its.beside);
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

    /// The lowest F of all feet: which foot, what the body is under, and the
    /// body.
    pub fn lowest(&self) -> Option<(usize, Under, &Body)> {
        self.lowest_by(OnFoot::lowest)
    }

    /// The same of the bodies with a foot on them.
    pub fn lowest_on(&self) -> Option<(usize, Under, &Body)> {
        self.lowest_by(OnFoot::lowest_on)
    }

    fn lowest_by<'a>(
        &'a self,
        of: impl Fn(&'a OnFoot) -> Option<(Under, &'a Body)>,
    ) -> Option<(usize, Under, &'a Body)> {
        (self.feet.iter().enumerate())
            .filter_map(|(k, f)| of(f).map(|(u, b)| (k, u, b)))
            .min_by(|a, b| a.2.factor.total_cmp(&b.2.factor))
    }

    /// The feet, and what they are under, that are open.
    pub fn open(&self) -> impl Iterator<Item = (&str, Under, &str)> {
        self.feet.iter().flat_map(|f| {
            f.all()
                .filter_map(|(u, o)| Some((f.foot.as_str(), u, o.open.as_deref()?)))
        })
    }

    /// The worst body of the slope by itself where it is lower than all that
    /// count: it lies farther from every foot than the ground the foot needs.
    pub fn farther(&self) -> Option<&Body> {
        let least = self.lowest().map_or(f64::INFINITY, |l| l.2.factor);
        // (Open beside a foot: it can be the one there.)
        let open =
            self.by_itself.open.is_some() || self.feet.iter().any(|f| f.beside.open.is_some());
        (self.by_itself.body.as_ref()).filter(|b| !open && b.factor < least)
    }

    /// It in short, to stand beside every verdict: the lowest F with where it
    /// is, the one with a foot on the body, and before them what is wrong
    /// ([`Self::beside_the_verdict`]). `loads`: those it was calculated with.
    pub fn in_short(&self, loads: &SupportLoads) -> String {
        let mut out = Vec::new();
        out.extend(self.beside_the_verdict());
        if !self.finished() {
            return out.join(". ");
        }
        let on = (self.lowest_on()).map(|(k, u, b)| {
            format!(
                "{} with foot {} on it, {}",
                f_of(b.factor),
                self.feet[k].foot,
                u.words(loads)
            )
        });
        let mut said = match (self.lowest(), on) {
            (Some((_, Under::Nothing, b)), on) => format!(
                "F = {} at its lowest, {}; {}",
                f_of(b.factor),
                b.place(),
                on.unwrap_or_else(|| "with a foot on it nothing slides".to_owned())
            ),
            (Some(_), Some(on)) => {
                let beside = (self.feet.iter())
                    .filter_map(|f| f.beside.factor())
                    .reduce(f64::min);
                let beside = beside.map_or("without one nothing slides".into(), |f| {
                    format!("{} without a foundation", f_of(f))
                });
                format!("F = {on}, at its lowest; {beside}")
            }
            _ if self.open().next().is_some() => return out.join(". "),
            _ => "nothing pushes a body to slide that a foot stands on or needs".to_owned(),
        };
        if let Some(b) = self.farther() {
            said += &format!("; {} farther away than counts", f_of(b.factor));
        }
        let bodies = [self.lowest().map(|l| l.2), self.farther()];
        for b in bodies
            .into_iter()
            .flatten()
            .filter(|b| b.too_steep.is_some())
        {
            said += &format!(
                "; F = {} can be a false alarm, see the notes",
                f_of(b.factor)
            );
        }
        out.push(format!(
            "The slope as a whole: {said}. F is how many times stronger the ground is than the \
             worst body needs, 1 is equilibrium, no limit is put on it here"
        ));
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
                format!("; the lowest F found so far is {}", f_of(b.factor))
            });
            return Some(format!(
                "NOT ON THE SAFE SIDE: the search for the worst body of the slope is not finished \
                 ({why}){so_far}, and a lower one can follow; safe once it runs to its end"
            ));
        }
        let mut out = Vec::new();
        let slides = |b: &Body, place: String| {
            format!(
                "THE SLOPE SLIDES {place}: F = {}, below 1, the ground is weaker than the body \
                 needs",
                f_of(b.factor)
            )
        };
        if let Some((_, _, b)) = self.lowest().filter(|l| l.2.factor < 1.0) {
            out.push(slides(b, b.place()));
        } else if let Some(b) = self.farther().filter(|b| b.factor < 1.0) {
            out.push(slides(b, b.away()));
        }
        if let (Some((_, _, b)), Some(f)) = (self.lowest_on(), self.by_itself.factor())
            && b.factor < f * (1.0 - FOUND_TO)
        {
            out.push(format!(
                "the foundation makes the slope worse: F = {} with it, {} by itself",
                f_of(b.factor),
                f_of(f)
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

    /// What is said of the slope farther from the feet than counts for them.
    fn farther_away(&self) -> Option<String> {
        if self.stopped.is_some() {
            return None;
        }
        if let Some(why) = &self.by_itself.open {
            return Some(format!(
                "NOT ON THE SAFE SIDE: farther from the feet than counts for them the slope by \
                 itself is open: {why}; safe once it is shown another way"
            ));
        }
        let b = self.farther()?;
        Some(format!(
            "NOT ON THE SAFE SIDE: {} the slope has a lower F, {:.2}, and it does not count for \
             any foot; ground that slides there can work its way back to them; safe where the \
             bank there is kept from sliding",
            b.away(),
            b.factor
        ))
    }

    /// How many bodies were looked at, and what of those without an answer.
    fn bodies_said(&self) -> Vec<String> {
        let mut out = Vec::new();
        let t = &self.tally;
        let mut all = format!("{} bodies looked at", t.bodies);
        if !self.same_loads.is_empty() {
            all += " (once for each load case, also where some have the same loads)";
        }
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
        out.extend(b.false_alarm());
        if b.at_edge {
            out.push(
                "NOT ON THE SAFE SIDE: the worst body reaches as far as was looked; a longer one \
                 can be lower; safe with the surface given farther (page Ground layers, *The \
                 surface along its fall*: `surface`)"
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
                case.notes
                    .extend(self.same_loads.iter().filter(|s| s.at == k).map(|s| {
                        format!(
                            "the same loads as load case \"{}\", searched once with it",
                            s.as_in
                        )
                    }));
                let (counts, under) = of.counts(k);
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
                let more = match under {
                    Under::Case(_) => None,
                    Under::Foundation => Some(
                        "the lowest F is the one without the structure's loads: they press the \
                         body to its place",
                    ),
                    Under::Nothing => {
                        let on = [&of.cases[k], &of.without].map(Outcome::factor);
                        if let Some(f) = on.into_iter().flatten().reduce(f64::min) {
                            let what = "the same with the foot on the body";
                            case.values.insert(1, value(what, "F₁", f, ""));
                        }
                        Some(
                            "the lowest F is of ground that slides without the foot, and takes \
                             what it stands on or against",
                        )
                    }
                };
                case.notes.extend(more.map(str::to_owned));
                case.notes.push(body.words());
                case
            })
            .collect();
        out.govern(|_| 0.0);
        out
    }
}

impl Under {
    /// It in words, of a foot.
    pub fn words(self, loads: &SupportLoads) -> String {
        match self {
            Self::Nothing => "without the foundation".to_owned(),
            Self::Foundation => "without the structure's loads".to_owned(),
            Self::Case(c) => (loads.cases.get(c)).map_or(String::new(), |c| {
                format!("under load case \"{}\"", c.title())
            }),
        }
    }
}

impl Body {
    /// What it is, in words: which feet stand on it or where it lies beside
    /// one, how wide it is, where it goes.
    pub fn words(&self) -> String {
        format!("the worst body {}, {}", self.place(), self.shape())
    }

    /// Which feet stand on it, or where it lies beside one, in words.
    pub fn place(&self) -> String {
        let Some(Near { foot, edges, aside }) = &self.near else {
            return match &self.feet[..] {
                [] => "with no foot on it".to_owned(),
                [f] => format!("with foot {f} on it"),
                all => format!("with feet {} on it", all.join(", ")),
            };
        };
        let [first, last] = self.ends();
        let side = match (aside.abs() >= 1.0, *aside > 0.0) {
            (false, _) => String::new(),
            (_, right) => format!(
                ", {:.1} m to the {} of its middle",
                aside.abs(),
                if right { "right" } else { "left" }
            ),
        };
        if first >= edges[1] {
            let gap = first - edges[1];
            format!("beside foot {foot}, from {gap:.1} m in front of it on{side}")
        } else if last <= edges[0] {
            let gap = edges[0] - last;
            format!("beside foot {foot}, down to {gap:.1} m behind it{side}")
        } else if aside.abs() > 0.5 * (edges[1] - edges[0]) {
            format!("beside foot {foot}{side}")
        } else {
            format!("where foot {foot} stands, as if it were not there")
        }
    }

    /// Where it lies from the middle of the structure, in words, for one that
    /// lies farther from the feet than counts.
    pub fn away(&self) -> String {
        let side = |s: f64| match s < 0.0 {
            true => format!("{:.0} m uphill", -s),
            false => format!("{s:.0} m downhill"),
        };
        let [first, last] = self.ends().map(side);
        format!(
            "away from the feet, from {first} to {last} of the structure's middle (along the way \
             it slides)"
        )
    }

    /// How wide, long and deep it is, and where it goes, in words.
    pub fn shape(&self) -> String {
        let [first, last] = self.ends();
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
            "{:.1} m wide, {:.1} m long and up to {:.1} m deep, sliding towards {:.0}° from the \
             line ahead, {shape}{strength}",
            self.width,
            last - first,
            self.deepest(),
            self.way.to_degrees()
        )
    }

    /// That its F can be a false alarm, and why.
    fn false_alarm(&self) -> Option<String> {
        let falls = self.too_steep?;
        Some(format!(
            "F = {} {} can be a false alarm: the forces between the slices of this body stand at \
             {:.0}°, where the ground there falls by {:.0}° and no upright cut through it can carry \
             them; Spencer's method has them so for long bodies that end in a steep bank, and F is \
             then too low as a rule (safe side); it counts all the same; look at the body, and have \
             the bank shown by a method that lets these forces change along it",
            f_of(self.factor),
            self.place(),
            self.inclination.to_degrees(),
            falls.to_degrees()
        ))
    }

    /// Where it begins and ends, m along.
    fn ends(&self) -> [f64; 2] {
        [self.base[0][0], self.base[self.base.len() - 1][0]]
    }

    /// It so much farther along, m (of what is drawn only its slices).
    fn moved(&self, by: f64) -> Self {
        let mut out = self.clone();
        let points = out.base.iter_mut().chain(&mut out.drawn.slices);
        points.for_each(|p| p[0] += by);
        out.crack = out.crack.map(|c| c + by);
        out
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
