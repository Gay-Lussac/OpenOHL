// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! What the calculator gives: per foot the methods that apply, each with
//! its source, what it assumes, what is missing for it, and per load case
//! the demand, the resistance along it, their ratio and the values between.
//! No verdict: a ratio above 1 is a number like any other here, and a norm
//! plugin says what it means.

use ohl_foundation_model::inside::What;
use ohl_foundation_model::loads::{CaseLoads, FootLoad};
use ohl_foundation_model::plan::P;
use serde::Serialize;

use crate::beam::HeadStiffness;
use crate::column::Under;
use crate::slope::Slope;
use crate::{Input, downhill, frame, framed};

/// `format` of a results file.
pub const RESULTS_FORMAT: &str = "ohl-foundation-results";
/// Version of the results written.
pub const RESULTS_VERSION: u32 = 1;

/// How a treatment lies.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Side {
    /// Too little resistance or too much movement: the safe side.
    Safe,
    /// Neither, or by the source's own tests either way.
    Neutral,
    /// Can be too favourable.
    NotSafe,
}

/// Something a method takes for granted. One not on the safe side says what
/// is left out, why it can be unsafe and what makes it safe.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Assumption {
    /// In words.
    pub text: String,
    /// How it lies.
    pub side: Side,
    /// Said because of how this foundation, its ground or its loads are;
    /// false: the method takes it for granted whatever it calculates. (Not in
    /// files.)
    #[serde(skip)]
    pub here: bool,
}

/// A value in SI units.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Value {
    /// In words.
    pub name: String,
    /// As the source writes it.
    pub symbol: String,
    /// The value.
    pub value: f64,
    /// Its SI unit ("" none).
    pub unit: &'static str,
}

/// What a method finds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    /// The load at which the ground fails.
    Failure,
    /// The same, for comparison only: not on the safe side by its source.
    Comparison,
    /// The rotation under the loads; a ratio only where a largest rotation
    /// was given.
    Rotation,
    /// Forces for whoever designs a part whose strength is not calculated
    /// here: no resistance, no ratio.
    Forces,
}

/// The loads at the surface the method calculates with.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Demand {
    /// Horizontal force, N.
    pub horizontal: f64,
    /// Overturning moment, N·m.
    pub moment: f64,
    /// Push down, N (a pull up: negative), without the foundation's weight.
    pub vertical: f64,
}

/// One load case by one method.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct CaseResult {
    /// Its index in the loads.
    pub case: usize,
    /// Its title.
    pub title: String,
    /// The clause it was made for, in its maker's words.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub clause: String,
    /// The loads.
    pub demand: Demand,
    /// The horizontal force and the moment at the limit, in the demand's
    /// proportion (none: no load, or no limit given).
    pub resistance: Option<[f64; 2]>,
    /// Demand over resistance (none: no limit given).
    pub ratio: Option<f64>,
    /// The same without the ground beside the footing, where `ratio` counts
    /// it: the one that holds when that ground is gone or the footing must
    /// not move.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ratio_without_beside: Option<f64>,
    /// The foundation gives no resistance at all by this method: worse than
    /// any ratio (`ratio` is none).
    pub no_resistance: bool,
    /// The method has no answer for this load, and why: neither held nor
    /// not held by it (`ratio` is none). What it leaves open is said and
    /// has to be shown another way.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub open: Option<String>,
    /// The values between.
    pub values: Vec<Value>,
    /// What applies to this case.
    pub notes: Vec<String>,
    /// The stiffness at the head, for a structure standing on it (only by a
    /// method that finds one).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub head: Option<Head>,
    /// The pole from its head to its toe (only by a method that bends it).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub profile: Vec<Station>,
    /// The beams of a frame with their forces, in the one of its states with
    /// the largest bending moment (only by the method of the frame).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub beams: Vec<BeamForces>,
    /// The steel inside the concrete with what each piece takes (only by the
    /// methods of [`crate::hold`] and [`crate::sections`]).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub parts: Vec<PartForces>,
    /// The forces along what it is of (only by the methods of
    /// [`crate::sections`]).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub along: Vec<SectionForces>,
    /// What a pad has below and on it, in every state looked at (only by the
    /// methods of the ground under it and of its piles).
    #[serde(skip)]
    pub base: Vec<OnBase>,
    /// Where the beams of a frame are bent most, each beam in every state
    /// (only by the method of the frame).
    #[serde(skip)]
    pub bent: Vec<BeamBent>,
    /// What a block with bars has in it along its depth by the pressures of the
    /// ground, and where the methods find it turned most: with the push of the ground
    /// uphill at the surface and without it (only on a slope; [`crate::uphill`]).
    #[serde(skip)]
    pub turned: Vec<Turned>,
    /// The moments of a slab over its plan (only by the method of how it bends,
    /// in the case that governs).
    #[serde(skip)]
    pub over: Option<OverPlan>,
}

/// The largest bending moments of a slab at every place of it, whichever state
/// of the ground they are from.
#[derive(Debug, Clone, PartialEq)]
pub struct OverPlan {
    /// Where its elements begin and end across and along the line, from its
    /// middle, m.
    pub lines: [Vec<f64>; 2],
    /// Its chimneys: the foot, the middle, half the side, m.
    pub chimneys: Vec<(String, [f64; 2], f64)>,
    /// The moments that stretch the underside across and along the line, and
    /// the top the same, N·m per metre, in every element: along the line first,
    /// then across; none under a chimney.
    pub moments: [Vec<Option<f64>>; 4],
}

/// The moment and the shear at one depth of a block under one load.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Turned {
    /// The load, with whatever acts on the block beside.
    pub load: FootLoad,
    /// The moment, N·m.
    pub moment: f64,
    /// Below the depth the method counts from, m.
    pub z: f64,
    /// The shear force there, N.
    pub shear: f64,
}

/// The forces in one section of a chimney, a block, a pad or a beam.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct SectionForces {
    /// Where, m: in a chimney or a block below its top, in a pad out from the
    /// chimney's face.
    pub at: f64,
    /// Axial force, N, pulled above 0.
    pub axial: f64,
    /// Shear force, N.
    pub shear: f64,
    /// Bending moment, N·m; in a pad above 0 where it pulls the lower bars.
    pub moment: f64,
}

/// What a pad has below and on it under one load, about the middle of its
/// underside.
#[derive(Debug, Clone, PartialEq)]
pub struct OnBase {
    /// The load of the foot, or a footing's share in a frame, with whatever
    /// acts on the footing beside.
    pub load: FootLoad,
    /// What the moment at the chimney's foot is larger by than `load` alone
    /// makes it, N·m about x and y: `load` has the push of the ground uphill
    /// at the leg's foot, and turned back so that it is right at the underside
    /// ([`crate::uphill`]; 0 on level ground).
    pub leans: [f64; 2],
    /// The push on the ground, N, all weights with it (below 0: so much is
    /// missing to hold it down).
    pub down: f64,
    /// The moment that tips it right of the line and along it, N·m.
    pub moment: [f64; 2],
    /// The weight of the pad and of the ground on it, less the water's, Pa.
    pub over: f64,
    /// Its piles.
    pub piles: Vec<OnHead>,
    /// The beams that end at it, where those are the footing
    /// ([`crate::wide`]).
    pub beams: Vec<BeamEnd>,
}

/// What a beam brings to the corner it ends at, about the middle of its end.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BeamEnd {
    /// It runs along x (0) or y (1).
    pub axis: usize,
    /// The way it leaves the corner: 1 or −1 along that.
    pub out: f64,
    /// Its width, m.
    pub width: f64,
    /// What it pushes the corner up with, N.
    pub up: f64,
    /// Its bending moment there, above 0 where its underside is stretched, and
    /// the level one, N·m.
    pub moment: [f64; 2],
    /// Its axial force, N, pulled above 0.
    pub axial: f64,
    /// Its level shear force, N.
    pub level: f64,
    /// The moment it turns the corner with about its own axis, N·m.
    pub twist: f64,
    /// The largest twist it can have, N·m.
    pub most: f64,
}

/// What the head of a pile does to the pad it is in.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct OnHead {
    /// Where, from the pad's middle: right of the line and along it.
    pub at: P,
    /// What it pushes up with, N (a pull: below 0).
    pub up: f64,
    /// What it pushes the pad with right and along the line, N, at the
    /// underside.
    pub aside: [f64; 2],
    /// How far it presses off its middle, right and along the line, times what
    /// it presses with: the moment a head held in the pad hands over, N·m.
    pub turns: [f64; 2],
}

/// A beam where it is bent most, in one state of its frame.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BeamBent {
    /// The feet it ties, by index.
    pub feet: [usize; 2],
    /// From the face of its first footing, m.
    pub at: f64,
    /// It is where it meets the first of them, or the second.
    pub meets: Option<usize>,
    /// Axial force, N, pulled above 0.
    pub axial: f64,
    /// Shear force up and down, and level, N.
    pub shear: [f64; 2],
    /// Bending moment, above 0 where its underside is stretched, and the
    /// level one, N·m.
    pub moment: [f64; 2],
    /// Twisting moment, N·m.
    pub twist: f64,
}

/// What a piece of steel inside the concrete takes under one load case.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct PartForces {
    /// What it is.
    #[serde(serialize_with = "in_words")]
    pub what: What,
    /// Its number among those alike under the same foot, from 1, as it is
    /// drawn.
    pub number: usize,
    /// Its share of the force along the leg or the pole, N, pulled above 0;
    /// of a cleat's bolt its own pull.
    pub pull: f64,
    /// Across it, N.
    pub shear: f64,
    /// Its pressure on the concrete, Pa (none: not found here).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pressure: Option<f64>,
    /// The one its method asks for is the largest here.
    pub governs: bool,
}

fn in_words<S: serde::Serializer>(w: &What, s: S) -> Result<S::Ok, S::Error> {
    s.serialize_str(w.words())
}

/// A beam of a frame, all forces of one load case and one state.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct BeamForces {
    /// The feet it ties, from the first to the second.
    pub feet: [String; 2],
    /// Its length between where it leaves both footings, m.
    pub length: f64,
    /// Axial force, N, pulled above 0.
    pub axial: f64,
    /// Twisting moment, N·m.
    pub twist: f64,
    /// Level shear force, N.
    pub level_shear: f64,
    /// Along it.
    pub stations: Vec<frame::Station>,
}

/// The stiffness of the foundation at the real surface, both horizontal
/// directions the same (a round pole): force and moment there are the
/// matrix [force_per_shift, force_per_lean; force_per_lean,
/// moment_per_lean] times shift and lean, the moment and the lean positive
/// where they tip the pole the way the force pushes. In ground that has
/// yielded it is the loads over the movement they made, for this load case
/// alone: a further small load meets less.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Head {
    /// The push down it holds for, N.
    pub down: f64,
    /// The matrix.
    #[serde(flatten)]
    pub stiffness: HeadStiffness,
}

/// The pole at a depth, structure axes: x right of the line, y ahead;
/// moments and rotations about them.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Station {
    /// Below the real surface, m.
    pub depth: f64,
    /// Shift in x and y, m.
    pub shift: [f64; 2],
    /// Rotation about x and y (tangents, small).
    pub rotation: [f64; 2],
    /// Bending moment about x and y, on the part below from the one above,
    /// N·m.
    pub moment: [f64; 2],
    /// Horizontal force in x and y, the same way, N.
    pub shear: [f64; 2],
    /// The pressure on the ground at its side, over the width, Pa.
    pub pressure: f64,
    /// The most the ground carries there, over the width, Pa (none: a
    /// strength or weight is missing).
    pub carried: Option<f64>,
}

/// One method.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct MethodResult {
    /// Its short name in files.
    pub id: &'static str,
    /// Its name.
    pub title: &'static str,
    /// Where it is from, with the equations.
    pub source: &'static str,
    /// What it finds.
    pub kind: Kind,
    /// Why it was not calculated; empty: it was.
    pub missing: Vec<String>,
    /// The values taken for it.
    pub inputs: Vec<Value>,
    /// What it assumes.
    pub assumptions: Vec<Assumption>,
    /// Per load case.
    pub cases: Vec<CaseResult>,
    /// The index in `cases` of the one that governs: without resistance
    /// first, then the largest ratio, or the largest rotation without one.
    pub governing: Option<usize>,
}

/// The foundation of one foot.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct FootResult {
    /// The foot.
    pub foot: String,
    /// The methods.
    pub methods: Vec<MethodResult>,
    /// Per load case of the loads: the method (index in `methods`) with the
    /// lowest resistance, the one that counts: a failure method, or one of
    /// the rotation that finds no equilibrium ([`MethodResult::gives_way`]).
    /// None: none could be calculated.
    pub lowest: Vec<Option<usize>>,
    /// The method and case (indices) that govern among these.
    pub governing: Option<(usize, usize)>,
}

/// What the foundation of one foot has inside.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct InsideResult {
    /// The foot.
    pub foot: String,
    /// Each a force or a stress for whoever designs it: no resistance.
    pub methods: Vec<MethodResult>,
}

/// A calculation.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Results {
    /// [`RESULTS_FORMAT`].
    pub format: &'static str,
    /// [`RESULTS_VERSION`].
    pub version: u32,
    /// The program.
    pub software: String,
    /// The structure, the foundation and the ground, by id.
    pub structure: String,
    /// The foundation.
    pub foundation: String,
    /// The ground.
    pub ground: String,
    /// What the limits of use of rules are put on (the longest edge, the
    /// slope, the depth over the width): data, not compared with any.
    pub measures: Vec<Value>,
    /// The ground under each foot, where it is not the same under all or a
    /// foot stands higher above it than given; empty: it is as given.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub under: Vec<Under>,
    /// The push of the ground uphill on the foundation of each foot, in every
    /// load case beside the structure's loads (level ground: none).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub from_uphill: Vec<crate::uphill::Push>,
    /// Per foot.
    pub feet: Vec<FootResult>,
    /// The structure with all its feet together (separate footings only):
    /// it never counts instead of the feet, only beside them.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub whole: Option<MethodResult>,
    /// How the structure leans and its feet move against each other
    /// (separate footings only).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub movement: Option<MethodResult>,
    /// The frame that ties the footings: the forces in its beams, and the
    /// ground below them.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub frame: Vec<MethodResult>,
    /// Per foot how the leg or the pole is held in the concrete and what its
    /// chimney, pad or block takes ([`crate::within::add`]).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub inside: Vec<InsideResult>,
    /// The slope as a whole, with the foundation on it: only where it was
    /// asked for ([`Results::with_slope`]).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub slope: Option<Slope>,
    /// What applies to all of it.
    pub notes: Vec<String>,
    /// What is not calculated and can matter.
    pub not_calculated: Vec<String>,
    /// What has to be confirmed at the site.
    pub to_confirm: Vec<String>,
}

impl FootResult {
    /// The methods of one foot under `cases` load cases, with what counts.
    /// The lowest resistance does: per load case the method that finds no
    /// equilibrium at all, else the failure method with the largest ratio;
    /// then the load case where that is worst.
    pub(crate) fn new(foot: &str, methods: Vec<MethodResult>, cases: usize) -> Self {
        let severity = |(m, c): (usize, usize)| methods[m].cases[c].severity();
        let worse = |a: (usize, usize), b: (usize, usize)| {
            if severity(b) > severity(a) { b } else { a }
        };
        let lowest: Vec<Option<usize>> = (0..cases)
            .map(|c| {
                (methods.iter().enumerate())
                    .filter(|(_, m)| {
                        (m.cases.get(c)).is_some_and(|c| m.kind == Kind::Failure || m.gives_way(c))
                    })
                    .map(|(m, _)| (m, c))
                    .reduce(worse)
                    .map(|(m, _)| m)
            })
            .collect();
        let governing = (lowest.iter().enumerate())
            .filter_map(|(c, m)| m.map(|m| (m, c)))
            .reduce(worse);
        Self {
            foot: foot.to_owned(),
            methods,
            lowest,
            governing,
        }
    }

    /// The failure methods without an answer for load case `c`: what is open
    /// beside the one that governs there.
    pub fn open_beside(&self, c: usize) -> Vec<&'static str> {
        (self.methods.iter())
            .filter(|m| m.kind == Kind::Failure)
            .filter(|m| m.cases.get(c).is_some_and(|c| c.open.is_some()))
            .map(|m| m.title)
            .collect()
    }

    /// The load cases (indices) in which one method finds that the ground
    /// holds a pole or a block and another that it does not, that which
    /// governs first; the methods (indices) that hold it and those that do
    /// not. A footing's methods are other ways to fail: they do not answer
    /// the same question.
    pub fn disagree(&self) -> Vec<(usize, Vec<usize>, Vec<usize>)> {
        let first = self.governing.map(|g| g.1);
        let mut out: Vec<_> = (0..self.lowest.len())
            .filter_map(|c| {
                let (mut holds, mut not) = (Vec::new(), Vec::new());
                for (k, m) in self.methods.iter().enumerate() {
                    let Some(case) = m.cases.get(c) else { continue };
                    if m.gives_way(case) {
                        not.push(k);
                    } else if let Some(ratio) = case.ratio.filter(|_| ONE_QUESTION.contains(&m.id))
                    {
                        if ratio > 1.0 { &mut not } else { &mut holds }.push(k);
                    }
                }
                (!holds.is_empty() && !not.is_empty()).then_some((c, holds, not))
            })
            .collect();
        out.sort_by_key(|(c, ..)| Some(*c) != first);
        out
    }
}

/// The id of the method that asks whether the ground, pushing with all it
/// carries, holds a pole at all.
pub const EQUILIBRIUM: &str = "equilibrium";

/// The failure methods that all ask whether the ground holds a pole or a
/// block, by their ids.
const ONE_QUESTION: [&str; 4] = ["broms-sand", "broms-clay", "hays-clay", EQUILIBRIUM];

impl Results {
    /// The methods of the structure with all its feet.
    pub fn together(&self) -> impl Iterator<Item = &MethodResult> {
        self.whole.iter().chain(&self.movement).chain(&self.frame)
    }

    /// Whether what is inside the concrete is of the feet of one foundation
    /// under all of them (a slab), which has one place in [`Self::feet`].
    pub fn inside_is_of_one(&self) -> bool {
        self.feet.len() == 1 && self.inside.len() > 1
    }

    /// Puts `slope`, calculated for `input` as these are, beside the other
    /// methods of every foot: it is one more way to fail, and the lowest
    /// counts.
    pub fn with_slope(&mut self, slope: Slope, input: &Input) -> Result<(), String> {
        let on_one = (input.foundation.slab.as_ref())
            .map(|_| framed::on_one(input.loads))
            .transpose()?;
        let loads = on_one.as_ref().unwrap_or(input.loads);
        for (k, f) in self.feet.iter_mut().enumerate() {
            let cases = f.lowest.len();
            let mut methods = std::mem::take(&mut f.methods);
            methods.push(slope.method(k, loads));
            *f = FootResult::new(&f.foot, methods, cases);
        }
        if slope.finished() {
            self.slope_is_calculated();
        }
        self.slope = Some(slope);
        Ok(())
    }

    /// What says that the slope as a whole is not calculated goes.
    pub fn slope_is_calculated(&mut self) {
        (self.not_calculated).retain(|n| !n.starts_with(downhill::AS_A_WHOLE));
    }

    /// Only the methods with the ids `keep` (empty: all), for whoever asks
    /// for those; the error names one that is not here.
    pub fn only(mut self, keep: &[String]) -> Result<Self, String> {
        if keep.is_empty() {
            return Ok(self);
        }
        let inside = || self.inside.iter().flat_map(|f| &f.methods);
        let all = || {
            (self.feet.iter().flat_map(|f| &f.methods))
                .chain(self.together())
                .chain(inside())
        };
        if let Some(k) = keep.iter().find(|k| !all().any(|m| m.id == **k)) {
            let mut ids: Vec<&str> = all().map(|m| m.id).collect();
            ids.sort_unstable();
            ids.dedup();
            return Err(format!(
                "no method \"{k}\" for this foundation (there are: {})",
                ids.join(", ")
            ));
        }
        let kept = |m: &MethodResult| keep.iter().any(|k| m.id == *k);
        self.feet = (self.feet.into_iter())
            .map(|f| {
                let cases = f.lowest.len();
                FootResult::new(&f.foot, f.methods.into_iter().filter(kept).collect(), cases)
            })
            .collect();
        self.whole = self.whole.filter(kept);
        self.movement = self.movement.filter(kept);
        self.frame.retain(kept);
        for f in &mut self.inside {
            f.methods.retain(kept);
        }
        self.inside.retain(|f| !f.methods.is_empty());
        Ok(self)
    }
}

impl MethodResult {
    /// Whether it finds that nothing holds the load of its case `c`: the
    /// foundation gives no resistance, or there is no equilibrium to take a
    /// rotation from. (One turned farther than a limit given is held.)
    pub fn gives_way(&self, c: &CaseResult) -> bool {
        c.no_resistance
            && match self.kind {
                Kind::Failure => true,
                Kind::Rotation => c.tilt().is_none(),
                Kind::Comparison | Kind::Forces => false,
            }
    }

    /// Finds `governing`: without resistance, the largest ratio, or the
    /// largest value of `rank` for a method without ratios.
    pub(crate) fn govern(&mut self, rank: impl Fn(&CaseResult) -> f64) {
        self.governing = (0..self.cases.len()).reduce(|a, b| {
            let of = |k: usize| {
                let c = &self.cases[k];
                if c.no_resistance {
                    f64::INFINITY
                } else {
                    c.ratio.unwrap_or_else(|| rank(c))
                }
            };
            if of(b) > of(a) { b } else { a }
        });
    }
}

/// What a note on loads that are not all there begins with.
pub const NOT_COMPLETE: &str = "NOT ON THE SAFE SIDE: the loads of this case are not complete";

impl CaseResult {
    /// Case `k` of the loads without a result yet; what is missing in its
    /// loads is said.
    pub(crate) fn new(k: usize, c: &CaseLoads, demand: Demand) -> Self {
        let said = |m: &String| {
            format!(
                "{NOT_COMPLETE} ({m}); the forces are too low by them; safe once every load has \
                 its value"
            )
        };
        Self {
            case: k,
            title: c.title(),
            clause: c.clause.clone(),
            demand,
            resistance: None,
            ratio: None,
            ratio_without_beside: None,
            no_resistance: false,
            open: None,
            values: Vec::new(),
            notes: c.incomplete.iter().map(said).collect(),
            head: None,
            profile: Vec::new(),
            beams: Vec::new(),
            parts: Vec::new(),
            along: Vec::new(),
            base: Vec::new(),
            bent: Vec::new(),
            turned: Vec::new(),
            over: None,
        }
    }

    /// The value called `symbol`.
    pub fn value(&self, symbol: &str) -> Option<f64> {
        self.values
            .iter()
            .find(|v| v.symbol == symbol)
            .map(|v| v.value)
    }

    /// The tangent of the tilt a method of the rotation gives, of a
    /// foundation or of the structure.
    pub fn tilt(&self) -> Option<f64> {
        self.value("tan α").or_else(|| self.value("tan ω"))
    }

    /// Its ratio for ordering: infinite without resistance.
    pub fn severity(&self) -> f64 {
        if self.no_resistance {
            f64::INFINITY
        } else {
            self.ratio.unwrap_or(0.0)
        }
    }
}
