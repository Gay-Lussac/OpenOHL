// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! What a structure stands on, beside feet that do not move (2026-12-23, in
//! active development): feet that were measured to have moved
//! ([`FootMovements`], a file of its own for a structure that is in no
//! line), and a foundation that gives under the loads ([`Giving`]), settled
//! together with the structure (`ohl_structure_link::giving`).
//!
//! **The loads on feet that do not move always stay.** What a foundation
//! that gives makes of them comes beside them, as solves of the same cases,
//! so that a giving foundation can never pass where a stiff one fails.
//!
//! **A measured movement and giving ground together.** Where the feet were
//! measured they stood under the loads of that day, and a part of what was
//! measured is what the ground gave under those. How much is not known: the
//! structure is solved with the whole of it added and with it less all that
//! the ground gives under the loads of the survey, and without it. Between
//! the first two the forces go in a straight line for ground that gives in
//! proportion, so the truth lies between them.

use std::collections::BTreeMap;
use std::time::{Duration, Instant};

use ohl_core::budget::Budget;
use ohl_foundation_calc::giving::{
    self as calc, BEYOND, EVERY_STATE, Law, NOT_EVERY_STATE, ON_GIVING, Sideways, State,
    carried_up_to,
};
use ohl_foundation_calc::search;
use ohl_foundation_model::foundation::FoundationType;
use ohl_foundation_model::ground::GroundProfile;
use ohl_foundation_model::loads::{CaseLoads, FailedCase, Foot, FootLoad, StandsOn, SupportLoads};
use ohl_foundation_model::problem::Problem;
use ohl_structure_link::giving::{
    FeetMoved, Giving as Under, GivingGround, Limits, Moved, Settled, feet_moved, measured_at,
};
use ohl_structure_link::plugin_check::LIMIT_EXCEEDED;
use ohl_structure_link::{CaseToRun, RunInput, StructureCase, StructureRun, analyse_structure_on};
use ohl_structure_loads::PlacedFeet;
use serde::{Deserialize, Serialize};

use crate::{JointOptions, Solve, of_weight, solves};

#[cfg(test)]
mod tests;

/// `format` of a file of foot movements.
pub const MOVEMENTS_FILE_FORMAT: &str = "ohl-foot-movements";
/// Newest format version read.
pub const MOVEMENTS_FILE_VERSION: u32 = 1;

/// What the measured movements are counted from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Since {
    /// From where the feet stood when the structure was erected: they strain
    /// it.
    #[default]
    Erection,
    /// From where they were meant to stand, and they stood off that before
    /// the structure was bolted together: it was fitted to them, and is not
    /// strained.
    Bolting,
    /// From a first survey some time after: what they moved before is not
    /// known.
    FirstSurvey,
}

/// The measured movements of the feet of a structure that is in no line
/// (TOML, `.ohlfm`): of a place, not of a foundation type.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FootMovements {
    /// `"ohl-foot-movements"`.
    pub format: String,
    /// Format version.
    pub version: u32,
    /// Whose feet, in words.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub structure: String,
    /// What they are counted from.
    #[serde(default)]
    pub since: Since,
    /// The load case the structure stood under when they were measured
    /// (none: its own weight alone).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub surveyed_under: Option<String>,
    /// The movements, as a line keeps them (`foot_movements`): m and
    /// degrees, x right of the line, y ahead, z up; of each foot's steel, or
    /// of the point in `measured_at`.
    pub movements: PlacedFeet,
    /// The feet measured on their concrete, and where (a foot not here:
    /// measured on the steel).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub measured_at: Vec<MeasuredAt>,
}

/// The point measured on a foot's concrete.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MeasuredAt {
    /// The foot, as the movements name it.
    pub joint: String,
    /// From the foot's joint, m: x right of the line, y ahead, z up.
    pub point: [f64; 3],
}

impl FootMovements {
    /// None measured yet.
    pub fn new(structure: &str) -> Self {
        Self {
            format: MOVEMENTS_FILE_FORMAT.into(),
            version: MOVEMENTS_FILE_VERSION,
            structure: structure.into(),
            ..Self::default()
        }
    }

    /// Parses and checks a file.
    pub fn parse(text: &str) -> Result<Self, String> {
        let m: Self = toml::from_str(text).map_err(|e| e.to_string())?;
        ohl_core::files::check_header(
            Some(&m.format),
            Some(m.version),
            MOVEMENTS_FILE_FORMAT,
            MOVEMENTS_FILE_VERSION,
            "foot movements",
        )?;
        m.check()?;
        Ok(m)
    }

    /// Whether nothing in it is a problem.
    pub fn check(&self) -> Result<(), String> {
        (self.problems().first()).map_or(Ok(()), |p| Err(p.to_string()))
    }

    /// All its values that cannot be: every value has to be a number, every
    /// foot given once, and every point measured one of a foot that moved.
    pub fn problems(&self) -> Vec<Problem> {
        let mut out = Vec::new();
        let mut say = |at: String, of: String, text: &str| {
            out.push(Problem {
                at,
                with: Vec::new(),
                of,
                text: text.to_owned(),
            });
        };
        let feet = &self.movements.feet;
        if feet.is_empty() {
            say("movements.feet".into(), String::new(), "no foot has moved");
        }
        for (k, f) in feet.iter().enumerate() {
            let way = |key: &str| format!("movements.feet.{k}.{key}");
            let of = format!("foot {}", f.joint);
            if f.joint.trim().is_empty() {
                say(way("joint"), String::new(), "a foot without a name");
            } else if feet[..k].iter().any(|g| g.joint == f.joint) {
                say(way("joint"), of.clone(), "given twice");
            }
            for (key, all) in [
                ("translation", &f.translation[..]),
                ("tilt_deg", &f.tilt_deg[..]),
            ] {
                if !all.iter().all(|v| v.is_finite()) {
                    say(way(key), of.clone(), "not a number");
                }
            }
        }
        for (k, m) in self.measured_at.iter().enumerate() {
            let way = |key: &str| format!("measured_at.{k}.{key}");
            let of = format!("the point measured on foot {}", m.joint);
            if m.joint == ohl_structure_link::giving::ALL_FEET {
                say(
                    way("joint"),
                    of.clone(),
                    "a point is of one foot, not of all",
                );
            } else if !feet.iter().any(|f| f.joint == m.joint) {
                say(
                    way("joint"),
                    of.clone(),
                    "no movement of this foot is given",
                );
            } else if self.measured_at[..k].iter().any(|n| n.joint == m.joint) {
                say(way("joint"), of.clone(), "given twice");
            }
            if !m.point.iter().all(|v| v.is_finite()) {
                say(way("point"), of, "not a number");
            }
        }
        out
    }

    /// The file's text.
    pub fn to_toml(&self) -> Result<String, String> {
        self.check()?;
        toml::to_string_pretty(self).map_err(|e| e.to_string())
    }

    /// The movements of the steel feet that strain the structure; none:
    /// nothing does. The foot stands off the point measured by −r, and moves
    /// with it as one stiff body: t + θ × (−r).
    pub fn of_the_steel(&self) -> Option<PlacedFeet> {
        if self.since == Since::Bolting {
            return None;
        }
        let mut out = self.movements.clone();
        for f in &mut out.feet {
            if let Some(m) = self.measured_at.iter().find(|m| m.joint == f.joint) {
                let back = m.point.map(|v| 0.0 - v);
                f.translation = ohl_structure_link::giving::one_body(f.displacement(), back);
            }
        }
        out.feet.retain(|f| f.displacement() != [0.0; 6]);
        (!out.feet.is_empty()).then_some(out)
    }

    /// What has to be said of them.
    pub(crate) fn notes(&self) -> Vec<String> {
        let mut out = Vec::new();
        match self.since {
            Since::Erection => {}
            Since::Bolting => out.push(FITTED.to_owned()),
            Since::FirstSurvey => out.push(BEFORE.to_owned()),
        }
        if !self.measured_at.is_empty() && self.since != Since::Bolting {
            out.push(ON_CONCRETE.to_owned());
        }
        out
    }
}

const FITTED: &str = "the feet stood off their places before the structure was bolted together: it \
     was fitted to them, and those movements put no force in it; they are not in its loads";

const BEFORE: &str = "NOT ON THE SAFE SIDE: the feet's movements are counted from a first survey. \
     Left out: what they moved between the erection and that survey. Why it can be unsafe: it \
     strains the structure as much as what was measured. What makes it safe: the feet's places \
     against each other as built, from the drawings or by measuring the members' lengths";

const ON_CONCRETE: &str = "NOT ON THE SAFE SIDE: feet measured on their concrete: the steel is \
     taken to have moved with it as one stiff body. Left out: a leg that slips in its concrete. \
     Why it can be unsafe: that foot then stands somewhere else. What makes it safe: measuring on \
     the steel";

/// Said with measured movements, whoever measured them.
pub const RESISTANCE_LEFT: &str = "NOT ON THE SAFE SIDE: the foundation is calculated with the full \
     strength of its ground though it has moved. Left out: what a slip took of it. Why it can be \
     unsafe: ground that has slipped or been loosened can hold less a second time. What makes it \
     safe: the strength left after the slip, given with the ground (page Ground layers, *Strength \
     left after a slip*): from a test on ground that has slipped, or a load test on the moved foundation";

/// Says in `loads` what strength the slipped ground has left, where `ground`
/// gives it, in place of [`RESISTANCE_LEFT`].
pub fn strength_known(loads: &mut SupportLoads, ground: &GroundProfile) {
    if ground.strength_left.is_some() {
        loads.notes.retain(|n| n != RESISTANCE_LEFT);
    }
}

/// The same, wherever movements are given.
pub const CREEP: &str = "Creeping ground: only the measured movement is in. It can go on after the \
     survey.";

/// Said where a structure stands on feet that move.
pub const WIRES: &str = "NOT ON THE SAFE SIDE: the wires' loads are those on a structure that has \
     not moved. Left out: what its lean and settlement do to the wires. A dead end that leans the \
     way its wires pull slackens them, and its own load gets smaller; a structure between two \
     spans slackens the wires on one side and tightens them on the other; one that leans against \
     the pull tightens them. In every case the sag changes, so clearances to the ground and to the \
     sides can get worse, and the neighbouring structures take over what this one gives up. What \
     makes it safe: the line solved again with this structure on its moved feet";

/// Whether the `k`-th of the `notes` of some loads is of how the feet stand or
/// give, and so of the foundation under them; every other one is of the
/// structure's own calculation. What a solve on giving feet says comes after
/// [`GIVES`], all of it.
pub(crate) fn is_of_the_feet(notes: &[String], k: usize) -> bool {
    const OWN: [&str; 7] = [
        FITTED,
        BEFORE,
        ON_CONCRETE,
        RESISTANCE_LEFT,
        CREEP,
        WIRES,
        NO_SURVEY,
    ];
    OWN.contains(&notes[k].as_str()) || notes[..=k].iter().any(|n| n == GIVES)
}

/// The foundation a structure stands on, giving under its loads.
#[derive(Clone, Copy)]
pub struct Giving<'a> {
    /// The foundation under its feet.
    pub foundation: &'a FoundationType,
    /// The ground it stands in.
    pub ground: &'a GroundProfile,
    /// Told how many of how many runs of the structure are done.
    pub progress: Option<&'a (dyn Fn(usize, usize) + Sync)>,
}

/// What a structure stands on, beside feet that do not move.
#[derive(Clone, Copy, Default)]
pub struct Stands<'a> {
    /// Its feet as measured, for a structure in no line (one in a line has
    /// them there).
    pub moved: Option<&'a FootMovements>,
    /// Its foundation, giving under the loads (none: it does not).
    pub giving: Option<Giving<'a>>,
}

/// The search for the worst of what tied footings can stand on
/// ([`ohl_foundation_calc::search`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Searched {
    /// The load cases searched.
    pub cases: usize,
    /// The solves in full it asked for, load cases times the states of each.
    pub solves: usize,
    /// The most of one load case.
    pub most: usize,
    /// How long the search took, without those.
    pub took: Duration,
}

/// What came of a structure on giving feet, beside its loads.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct OnGiving {
    /// The states of the feet solved, in words.
    pub states: Vec<String>,
    /// The load cases asked for.
    pub cases: usize,
    /// In how many states each was solved.
    pub each: BTreeMap<String, usize>,
    /// Of tied footings what the search for the worst found, and what it took.
    pub searched: Option<Searched>,
    /// The most rounds a load case took to settle.
    pub most_rounds: u32,
    /// The time of the structure on feet that do not move, and of all of
    /// these.
    pub took: [Duration; 2],
    /// Per member whose usage changes, the largest change first.
    pub members: Vec<MemberChange>,
    /// Per foot where its load changes most.
    pub feet: Vec<FootChange>,
    /// The names of the feet.
    pub names: Vec<String>,
    /// Per load case and state how the feet moved.
    pub moved: Vec<CaseMoved>,
    /// So many load cases, each in each state, were solved.
    pub asked: usize,
    /// So many of those have no result (each with its reason among the
    /// loads' failed ones): the changes above do not know them.
    pub without: usize,
    /// The feet at their resistance, per load case, state and way the bases
    /// hold sideways.
    pub limits: Vec<AtLimit>,
    /// The load cases that nothing holds.
    pub fails: Vec<CaseFails>,
    /// The loads on the feet of the solves with a foot at its resistance: not
    /// among those the ground is judged by, but the steel and the concrete
    /// inside take them ([`ohl_foundation_calc::within`]).
    pub at_limit: Vec<CaseLoads>,
}

/// A load case the feet cannot carry.
#[derive(Debug, Clone, PartialEq)]
pub struct CaseFails {
    /// The load case.
    pub case: String,
    /// Why, in words.
    pub why: String,
    /// The first state of the feet in which, in words.
    pub state: String,
    /// In how many.
    pub states: usize,
}

impl CaseFails {
    /// In words, without the load case; `of`: so many states there are.
    pub fn words(&self, of: usize) -> String {
        if self.states == of {
            return self.why.clone();
        }
        let state = short_state(&self.state);
        format!("{} ({state}; {} of {of} states)", self.why, self.states)
    }
}

/// How a foot is at its resistance.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Way {
    /// Pulled out of the ground.
    Pulled,
    /// Pressed into it.
    Pressed,
    /// Pushed over it.
    Pushed,
}

impl Way {
    fn words(self) -> &'static str {
        match self {
            Self::Pulled => "pulled with all it holds",
            Self::Pressed => "pressed with all the ground carries",
            Self::Pushed => "pushed sideways with all its base holds",
        }
    }
}

/// A foot at its resistance in a load case and state: it takes no more and
/// goes on moving, the other feet take the rest.
#[derive(Debug, Clone, PartialEq)]
pub struct AtLimit {
    /// The load case.
    pub case: String,
    /// The state of the feet, in words.
    pub state: String,
    /// The foot.
    pub foot: String,
    /// How.
    pub way: Way,
    /// What it takes, N, the calculator's resistance without any factor.
    pub load: f64,
    /// How far it moves on from where it reached that, m.
    pub on: f64,
    /// The foot that reaches its resistance first when all loads but the own
    /// weight grow together, and at what share of them (none: not found).
    pub first: Option<(String, f64)>,
    /// So many times those loads the feet can carry by statics (infinite: any
    /// size, or not asked).
    pub until: f64,
}

/// The feet of one load case at their resistance, over all states.
#[derive(Debug, Clone, PartialEq)]
pub struct CaseAtLimit<'a> {
    /// The load case.
    pub case: &'a str,
    /// The foot that reaches it at the smallest share.
    pub foot: &'a str,
    /// How, with what load, and the farthest it moves on, m.
    pub way: Way,
    /// N.
    pub load: f64,
    /// The farthest it moves on, m.
    pub on: f64,
    /// The smallest share of the loads at which a foot gets there (none: not
    /// found).
    pub share: Option<f64>,
    /// In which state, in words, and in how many there are such feet.
    pub state: &'a str,
    /// How many.
    pub states: usize,
    /// All feet that get there in some state.
    pub feet: Vec<&'a str>,
    /// The least of [`AtLimit::until`].
    pub until: f64,
}

/// A state of the feet as it is shown where all are on giving feet.
pub fn short_state(state: &str) -> &str {
    (state.strip_prefix(ON_GIVING)).map_or(state, |s| s.trim_start_matches(", "))
}

/// "0.83", or that it is under the own weight already.
fn at_share(share: f64) -> String {
    if share <= 0.0 {
        "under the own weight already".into()
    } else {
        format!("at {share:.2} of the loads beside the own weight")
    }
}

/// How far a foot moves in a load case, over all states.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Reach<'a> {
    /// The load case.
    pub case: &'a str,
    /// The foot.
    pub foot: &'a str,
    /// The lowest and the highest it gets, m (up).
    pub up: [f64; 2],
    /// The farthest to the side, m.
    pub aside: f64,
    /// The most it tilts, rad.
    pub tilt: f64,
}

/// So many of the members changed most are said.
pub const MOST_CHANGED: usize = 10;

impl CaseAtLimit<'_> {
    /// In words, without the load case.
    pub fn words(&self, of: usize) -> String {
        let first = (self.share).map_or(String::new(), |s| format!("; reached {}", at_share(s)));
        let others: Vec<&str> = (self.feet.iter().copied())
            .filter(|f| *f != self.foot)
            .collect();
        let others = match others.len() {
            0 => String::new(),
            1 => format!("; in some state foot {} too", others[0]),
            _ => format!("; in some state feet {} too", others.join(", ")),
        };
        let until = if self.until.is_finite() {
            format!(
                "; by statics the feet carry up to {:.2} times those loads",
                self.until
            )
        } else {
            String::new()
        };
        format!(
            "foot {} is {} ({:.0} kN, without any factor), moves on by {:.0} mm, and the other \
             feet take the rest ({}; {} of {of} states){first}{others}{until}",
            self.foot,
            self.way.words(),
            self.load / 1e3,
            1e3 * self.on,
            short_state(self.state),
            self.states,
        )
    }
}

impl OnGiving {
    /// The load cases with a foot at its resistance, that reached first
    /// before the others.
    pub fn at_limits(&self) -> Vec<CaseAtLimit<'_>> {
        let mut out: Vec<CaseAtLimit> = Vec::new();
        let mut of: Vec<Vec<&str>> = Vec::new();
        let share = |a: &AtLimit| a.first.as_ref().map(|f| f.1);
        // The foot itself where it is the first; a smaller share first, then
        // the farther move.
        let before = |a: &AtLimit| {
            let first = a.first.as_ref().is_some_and(|f| f.0 == a.foot);
            (share(a).unwrap_or(1.0), !first, -a.on)
        };
        let mut all: Vec<&AtLimit> = self.limits.iter().collect();
        all.sort_by(|a, b| {
            let (a, b) = (before(a), before(b));
            (a.0.total_cmp(&b.0))
                .then(a.1.cmp(&b.1))
                .then(a.2.total_cmp(&b.2))
        });
        for a in all {
            // (With held and with sliding bases it is one state.)
            let state = (a.state.rsplit_once(", bases ")).map_or(a.state.as_str(), |s| s.0);
            if let Some(k) = out.iter().position(|c| c.case == a.case) {
                let c = &mut out[k];
                if !c.feet.contains(&a.foot.as_str()) {
                    c.feet.push(&a.foot);
                }
                if a.foot == c.foot && a.way == c.way {
                    c.on = c.on.max(a.on);
                }
                c.until = c.until.min(a.until);
                if !of[k].contains(&state) {
                    of[k].push(state);
                }
            } else {
                of.push(vec![state]);
                out.push(CaseAtLimit {
                    case: &a.case,
                    foot: &a.foot,
                    way: a.way,
                    load: a.load,
                    on: a.on,
                    share: share(a),
                    state: &a.state,
                    states: 0,
                    feet: vec![&a.foot],
                    until: a.until,
                });
            }
        }
        for (c, of) in out.iter_mut().zip(&of) {
            c.states = of.len();
        }
        out
    }

    /// How far each foot moves in each load case.
    pub fn reach(&self) -> Vec<Reach<'_>> {
        let mut out: Vec<Reach> = Vec::new();
        for m in &self.moved {
            for (foot, u) in self.names.iter().zip(&m.feet) {
                let [aside, tilt] = [u[0].hypot(u[1]), u[3].hypot(u[4])];
                match (out.iter_mut()).find(|r| r.case == m.case && r.foot == foot) {
                    Some(r) => {
                        r.up = [r.up[0].min(u[2]), r.up[1].max(u[2])];
                        (r.aside, r.tilt) = (r.aside.max(aside), r.tilt.max(tilt));
                    }
                    None => out.push(Reach {
                        case: &m.case,
                        foot,
                        up: [u[2]; 2],
                        aside,
                        tilt,
                    }),
                }
            }
        }
        out
    }

    /// The largest change of a member and of a foot's load, in words.
    pub fn effect(&self) -> [String; 2] {
        let member = self.members.first().map_or_else(
            || "no member is used more".to_owned(),
            |m| {
                let [a, b] = [m.rigid, m.giving].map(MemberChange::percent);
                let state = short_state(&m.state);
                format!("{} from {a} to {b} ({}, {state})", m.member, m.case)
            },
        );
        let most = (self.feet.iter())
            .max_by(|a, b| differ(&a.rigid, &a.giving).total_cmp(&differ(&b.rigid, &b.giving)));
        let foot = most.map_or_else(
            || "no foot's load changes".to_owned(),
            |f| {
                let kn = |l: &FootLoad| l.force.map(|v| format!("{:.1}", v / 1e3)).join(", ");
                let knm = |l: &FootLoad| l.moment.map(|v| format!("{:.1}", v / 1e3)).join(", ");
                let turns = f.rigid.moment != [0.0; 3] || f.giving.moment != [0.0; 3];
                let moment = if turns {
                    format!(
                        "; moment from ({}) to ({}) kN m",
                        knm(&f.rigid),
                        knm(&f.giving)
                    )
                } else {
                    String::new()
                };
                format!(
                    "foot {} from ({}) to ({}) kN{moment} ({}, {})",
                    f.foot,
                    kn(&f.rigid),
                    kn(&f.giving),
                    f.case,
                    short_state(&f.state)
                )
            },
        );
        [member, foot]
    }

    /// What the user has to know first, in words: the load cases nothing
    /// holds, and the results missing.
    pub fn outcome(&self) -> Vec<String> {
        let mut out: Vec<String> = (self.fails.iter())
            .map(|f| format!("{}: {}", f.case, f.words(self.states_of(&f.case))))
            .collect();
        let (without, asked) = (self.without, self.asked);
        if self.nothing() {
            out.push(
                "NOT ON THE SAFE SIDE: no load case has a result on giving feet: nothing is known \
                 of how the foundation's giving changes members and feet; each case says why"
                    .into(),
            );
        } else if without > 0 {
            out.push(format!(
                "NOT ON THE SAFE SIDE: {without} of {asked} results on giving feet are missing \
                 (load cases times states of the feet), and the largest changes do not know them; \
                 each case says why"
            ));
        }
        out
    }

    /// The members changed most that are pulled on the one feet and pressed
    /// on the others, or whose check does not allow their force, in words.
    pub fn bars(&self) -> Vec<String> {
        (self.members.iter().take(MOST_CHANGED))
            .filter_map(MemberChange::why)
            .collect()
    }

    /// The load cases with feet at their resistance, in words.
    pub fn limits_in_words(&self) -> Vec<String> {
        (self.at_limits().iter())
            .map(|c| format!("{}: {}", c.case, c.words(self.states_of(c.case))))
            .collect()
    }

    /// All of these, in the order they are shown.
    pub fn findings(&self) -> Vec<String> {
        [self.outcome(), self.bars(), self.limits_in_words()].concat()
    }

    /// Whether no load case has a result.
    pub fn nothing(&self) -> bool {
        self.without > 0 && self.without == self.asked
    }

    /// The largest changes, in words; none: nothing is known of them.
    pub fn changes(&self) -> Vec<String> {
        if self.nothing() {
            return Vec::new();
        }
        let [member, foot] = self.effect();
        vec![
            format!("largest change of a member's usage: {member}"),
            format!("largest change of a foot's load: {foot}"),
        ]
    }

    /// In how many states the load case was solved.
    pub fn states_of(&self, case: &str) -> usize {
        self.each.get(case).copied().unwrap_or(0)
    }

    /// In how many states a load case was solved, in the mean.
    pub fn states_each(&self) -> usize {
        self.asked.div_ceil(self.cases.max(1))
    }

    /// How it was calculated: states, rounds and time.
    pub fn effort(&self) -> String {
        let [once, all] = self.took.map(|t| t.as_secs_f64());
        format!(
            "on giving feet: {} of the feet, at most {} rounds until structure and ground agree, \
             {all:.1} s (on feet that do not move: {once:.1} s)",
            match (self.states.len(), &self.searched) {
                (_, Some(s)) => format!(
                    "the ends and the worst of all {} combinations (searched in {:.1} s: at most {} \
                     for a load case, {} in all)",
                    search::COMBINATIONS,
                    s.took.as_secs_f64(),
                    s.most,
                    s.solves
                ),
                (1, _) => "1 state".into(),
                (n, _) => format!("{n} states"),
            },
            self.most_rounds
        )
    }

    /// What came of it, the answers first.
    pub fn short(&self) -> Vec<String> {
        let mut out = self.findings();
        out.extend(self.changes());
        out.push(self.effort());
        out
    }

    /// The same, and the members changed most.
    pub fn lines(&self) -> Vec<String> {
        let mut out = self.findings();
        out.extend(self.changes());
        out.extend(self.members.iter().skip(1).take(MOST_CHANGED - 1).map(|m| {
            let [a, b] = [m.rigid, m.giving].map(MemberChange::percent);
            let state = short_state(&m.state);
            format!("  {} from {a} to {b} ({}, {state})", m.member, m.case)
        }));
        out.push(self.effort());
        out
    }
}

/// A member's largest usage over the load cases, on feet that do not move
/// and over every state of giving ones as well.
#[derive(Debug, Clone, PartialEq)]
pub struct MemberChange {
    /// The member, or the pole.
    pub member: String,
    /// On feet that do not move (or moved as measured).
    pub rigid: f64,
    /// The larger of that and of all states.
    pub giving: f64,
    /// Where: the load case and the state.
    pub case: String,
    /// The state, in words.
    pub state: String,
    /// Its axial force in that load case on feet that do not move and on
    /// giving ones, N, a pull above 0 (none: a pole).
    pub force: Option<[f64; 2]>,
    /// What governs it there, in the words of its check.
    pub governs: String,
}

impl MemberChange {
    /// For a member that is pulled on the one feet and pressed on the
    /// others, or whose check does not allow it at all: what happens to it,
    /// in words.
    pub fn why(&self) -> Option<String> {
        let [fixed, giving] = self.force?;
        if fixed * giving >= 0.0 && self.giving.is_finite() {
            return None;
        }
        let says = |f: f64| {
            let how = if f < 0.0 { "pressed" } else { "pulled" };
            format!("{how} with {:.1} kN", f.abs() / 1e3)
        };
        let both = format!(
            "{} is {} on feet that do not move and {} on giving ones ({}, {})",
            self.member,
            says(fixed),
            says(giving),
            self.case,
            short_state(&self.state)
        );
        // (What the check says besides stands in brackets of its own.)
        let strength = self.governs.split(" [").next().unwrap_or_default().trim();
        if self.giving.is_finite() {
            return Some(format!("{both}; its check: {strength}"));
        }
        let limit = (self.governs.split_once(LIMIT_EXCEEDED))
            .and_then(|(_, l)| l.split([']', '\u{2014}']).next());
        Some(match limit {
            Some(l) => format!(
                "{both}. Its check does not allow that, however small the force: {}. (By strength \
                 alone: {strength}.) What can be done: a stockier section, or a point more that \
                 holds it between its ends",
                l.trim()
            ),
            None => format!("{both}; there its check leaves it no resistance: {strength}"),
        })
    }

    /// "72.1 %"; its check may not allow the force at all, however small (a
    /// long thin bar that is pressed now).
    pub fn percent(usage: f64) -> String {
        if !usage.is_finite() {
            return "not allowed".into();
        }
        format!("{:.1} %", 100.0 * usage)
    }
}

/// Where a foot's load changes most.
#[derive(Debug, Clone, PartialEq)]
pub struct FootChange {
    /// The foot.
    pub foot: String,
    /// The load case.
    pub case: String,
    /// The state, in words.
    pub state: String,
    /// The load there, on feet that do not move.
    pub rigid: FootLoad,
    /// And on giving ones.
    pub giving: FootLoad,
}

/// How the feet moved in one load case and state.
#[derive(Debug, Clone, PartialEq)]
pub struct CaseMoved {
    /// The load case.
    pub case: String,
    /// The state, in words.
    pub state: String,
    /// Per foot shifted, m, and turned, rad, along x, y, z.
    pub feet: Vec<[f64; 6]>,
    /// The rounds it took.
    pub rounds: u32,
}

/// What the structure was run with, for running it again.
pub(crate) struct Again<'a, 'r> {
    pub input: &'r RunInput<'a>,
    /// So many of its cases are the ones asked for; the rest its own weight
    /// alone.
    pub asked: usize,
    pub budget: &'r Budget,
    pub options: JointOptions,
    /// Its run on feet that do not move, and how long that took.
    pub rigid: &'r StructureRun,
    pub took: Duration,
    /// What it puts on its feet under its own weight alone.
    pub alone: &'r [(f64, Vec<Solve>)],
    /// Its feet as measured, and the case they were measured under.
    pub measured: Option<&'a PlacedFeet>,
    pub surveyed_under: Option<&'a str>,
    /// The loads are so many times those of the cases.
    pub times: f64,
}

/// The names of a case's solves with and without the measured movements.
pub(crate) const ON_MOVED: &str = "on its moved feet";
/// The second.
pub(crate) const NOT_MOVED: &str = "without the foot movements";

/// How a measured movement is put on giving feet.
struct Slip {
    words: &'static str,
    /// The solve on feet that do not give it is compared with.
    beside: &'static str,
    feet: Vec<[f64; 6]>,
    /// Less what the feet give under these loads, those of the survey.
    less: Option<Vec<FootLoad>>,
}

/// The ground as the structure's calculation asks it.
struct Ground<'l, 'a> {
    law: &'l Law<'a>,
    state: State,
    slip: Vec<[f64; 6]>,
    /// Feet at their resistance go on moving, the bases so.
    at_limits: Option<Sideways>,
    /// About what is on the feet in the end.
    begins: Option<Vec<[f64; 6]>>,
}

fn on_feet(loads: &[[f64; 6]]) -> Vec<FootLoad> {
    (loads.iter())
        .map(|&[x, y, z, a, b, c]| FootLoad {
            force: [x, y, z],
            moment: [a, b, c],
        })
        .collect()
}

impl<'l, 'a> Ground<'l, 'a> {
    /// `law` in `state` under feet that have moved by `slip`.
    fn new(law: &'l Law<'a>, state: &State, slip: &Slip) -> Result<Self, String> {
        let mut ground = Self {
            law,
            state: state.clone(),
            slip: slip.feet.clone(),
            at_limits: None,
            begins: None,
        };
        if let Some(survey) = &slip.less {
            let there = (ground.gives(survey))
                .map_err(|e| format!("the feet under the loads of the survey: {e}"))?;
            for (s, m) in ground.slip.iter_mut().zip(&there.feet) {
                for (s, m) in s.iter_mut().zip(m) {
                    *s -= m;
                }
            }
        }
        Ok(ground)
    }

    fn gives(&self, loads: &[FootLoad]) -> Result<calc::Moved, String> {
        self.law.moves(&self.state, loads, self.at_limits)
    }
}

impl GivingGround for Ground<'_, '_> {
    fn moves(&self, loads: &[[f64; 6]]) -> Result<Moved, String> {
        let mut m = self.gives(&on_feet(loads))?;
        for (f, slip) in m.feet.iter_mut().zip(&self.slip) {
            for (f, s) in f.iter_mut().zip(slip) {
                *f += s;
            }
        }
        Ok(Moved {
            feet: m.feet,
            beyond: m.beyond,
        })
    }

    fn holds(&self, loads: &[[f64; 6]]) -> Result<Option<Vec<Limits>>, String> {
        Ok((self.at_limits).and_then(|how| self.law.holds(&self.state.soft, &on_feet(loads), how)))
    }

    fn apart(&self) -> bool {
        !self.law.together()
    }

    fn begins(&self) -> Option<Vec<[f64; 6]>> {
        self.begins.clone()
    }
}

/// The names of the feet for a state in words: without the part before the
/// first dash where all have the same and are still told apart by two parts.
fn short_names(feet: &[Foot]) -> Vec<&str> {
    let cut: Option<Vec<(&str, &str)>> = (feet.iter()).map(|f| f.id.split_once('-')).collect();
    cut.filter(|c| c.iter().all(|(a, rest)| *a == c[0].0 && rest.contains('-')))
        .map_or_else(
            || feet.iter().map(|f| f.id.as_str()).collect(),
            |c| c.into_iter().map(|(_, rest)| rest).collect(),
        )
}

/// A state of the feet in words, the beams apart.
fn state_words(state: &State, feet: &[Foot]) -> String {
    let Some(a) = &state.apart else {
        return words(&state.soft, feet);
    };
    let names = short_names(feet);
    let of = |what: &str, soft: &[bool]| {
        let which: Vec<&str> = (soft.iter().zip(&names))
            .filter(|(s, _)| **s)
            .map(|(_, f)| *f)
            .collect();
        match which.len() {
            0 => format!("{what} none"),
            n if n == feet.len() => format!("{what} all"),
            _ => format!("{what} {}", which.join(" ")),
        }
    };
    format!(
        "soft to {}; {}; {}; {}",
        of("settle", &state.soft),
        of("tilt", &a.tilts),
        of("shift", &a.shifts),
        of("under the beams", &a.beams)
    )
}

/// The states of the feet in words.
fn words(soft: &[bool], feet: &[Foot]) -> String {
    let of: Vec<&str> = (soft.iter().zip(short_names(feet)))
        .filter(|(s, _)| **s)
        .map(|(_, f)| f)
        .collect();
    match of.len() {
        _ if feet.len() == 1 => String::new(),
        0 => "all stiff".into(),
        n if n == feet.len() => "all soft".into(),
        _ => format!("soft: {}", of.join(", ")),
    }
}

fn joined(words: &[&str]) -> String {
    let said: Vec<&str> = words.iter().copied().filter(|w| !w.is_empty()).collect();
    said.join(", ")
}

/// Solves the structure of `x` on the giving foundation of `g` in every
/// state, its loads put beside those in `out`.
pub(crate) fn on_giving(x: &Again, g: &Giving, out: &mut SupportLoads) -> Result<OnGiving, String> {
    let feet = out.feet.clone();
    calc::with_law(g.foundation, g.ground, &feet, |law| {
        states_of(x, g, law, &feet, out)
    })?
}

fn states_of(
    x: &Again,
    g: &Giving,
    law: &Law,
    feet: &[Foot],
    out: &mut SupportLoads,
) -> Result<OnGiving, String> {
    let started = Instant::now();
    let slips = slips(x, feet, out)?;
    let all = law.states();
    out.notes.push(GIVES.to_owned());
    out.notes
        .push(if all.len() > 1 { EVERY_END } else { ONE_END }.to_owned());
    out.notes.extend(law.taken().into_iter().map(str::to_owned));
    if feet.len() > EVERY_STATE {
        out.notes.push(NOT_EVERY_STATE.to_owned());
    }
    let names: Vec<String> = feet.iter().map(|f| f.id.clone()).collect();
    let mut runs = all.len() * slips.len();
    let mut done = OnGiving {
        names: names.clone(),
        cases: x.asked,
        ..OnGiving::default()
    };
    let mut usage = Usages::default();
    usage.take(&x.rigid.cases[..x.asked], None);
    // The loads on feet that do not give, to compare with.
    let rigid = out.cases.clone();
    // Per way the feet have moved and load case what came of the ends.
    let mut ends: Vec<Vec<Vec<End>>> = vec![vec![Vec::new(); x.asked]; slips.len()];
    for of in &all {
        for (slip, ends) in slips.iter().zip(&mut ends) {
            if let Some(tell) = g.progress {
                tell(done.states.len(), runs);
            }
            let mut ground = Ground::new(law, of, slip)?;
            let state = named(of, law, feet, all.len() == 1, slip);
            let under: Vec<Option<&dyn GivingGround>> = vec![Some(&ground); x.input.cases.len()];
            let run = analyse_structure_on(
                x.input,
                &Under {
                    feet: &names,
                    under: &under,
                },
                x.budget,
                x.options,
            )?;
            let alone = (x.input.cases[x.asked..].iter().zip(&run.cases[x.asked..]))
                .filter_map(|(w, c)| Some((w.self_weight, solves(c, feet).ok()?)))
                .collect();
            let stands = law.tied().then(|| of.stands());
            let stood = Stood {
                x,
                slip,
                state: &state,
                stands: stands.as_ref(),
                names: &names,
                rigid: &rigid,
                alone,
            };
            done.asked += x.asked;
            for ((c, asked), ends) in run.cases[..x.asked].iter().zip(x.input.cases).zip(ends) {
                *done.each.entry(c.name.clone()).or_default() += 1;
                stood.put(c, asked.self_weight, &state, true, out, &mut done);
                if law.tied() {
                    ends.extend(End::of(c, of, feet));
                    stood.pressed_full(law, of, c, feet, &mut done);
                }
            }
            stood.past(&run, &mut ground, out, &mut usage, &mut done)?;
            usage.take(&run.cases[..x.asked], Some(&state));
            done.states.push(state);
        }
    }
    if law.tied() {
        let s = Searching {
            x,
            law,
            feet,
            names: &names,
            rigid: &rigid,
            tell: g.progress,
        };
        runs = s.all(&slips, &ends, out, &mut usage, &mut done)?;
    }
    if let Some(tell) = g.progress {
        tell(runs, runs);
    }
    done.took = [x.took, started.elapsed()];
    done.members = usage.changes();
    // (A load case has loads or none, under one name. One without a result on
    // feet that do not move can have some on giving ones.)
    for f in &mut out.failed {
        if out.cases.iter().any(|c| c.case == f.case) {
            f.case += " (on feet that do not move)";
        }
    }
    // Per load case once what came of it in all its states.
    let on = |case: &str| format!("{case} ({ON_GIVING})");
    for f in &done.fails {
        out.failed.push(FailedCase {
            case: on(&f.case),
            why: f.words(done.states_of(&f.case)),
        });
    }
    let judged = if law.tied() { JUDGED } else { NOT_JUDGED };
    for c in done.at_limits() {
        out.failed.push(FailedCase {
            case: on(c.case),
            why: format!("{}. {judged}", c.words(done.states_of(c.case))),
        });
    }
    Ok(done)
}

/// The name of the solves of a state.
fn named(of: &State, law: &Law, feet: &[Foot], one: bool, slip: &Slip) -> String {
    // (One state: soft, and nothing to tell apart.)
    let soft = if one {
        String::new()
    } else {
        state_words(of, feet)
    };
    let beams = match of.cracked {
        _ if !law.tied() => "",
        true => "beams cracked",
        false => "beams uncracked",
    };
    joined(&[ON_GIVING, &soft, beams, slip.words])
}

/// A load case solved with all the ground of tied footings at one end.
#[derive(Clone)]
struct End {
    solved: search::Solved,
    /// The members: the axial force, N, and the usage.
    members: BTreeMap<String, (f64, Option<f64>)>,
}

/// The members of a solved case.
fn members(c: &StructureCase) -> BTreeMap<String, (f64, Option<f64>)> {
    (c.fe.iter().flatten().flat_map(|r| &r.members))
        .map(|m| (m.id.clone(), (m.axial, m.usage)))
        .collect()
}

impl End {
    fn of(c: &StructureCase, state: &State, feet: &[Foot]) -> Option<Self> {
        let (_, loads, _) = solves(c, feet).ok()?.into_iter().next()?;
        Some(Self {
            solved: search::Solved {
                state: state.clone(),
                loads,
                feet: settled(c)?.feet.clone(),
            },
            members: members(c),
        })
    }
}

/// Which load case, that as the search takes it, and what it found.
type Pair<'c> = (usize, &'c search::Case, &'c search::Worst);

/// So many load cases times states are solved in one go.
const AT_ONCE: usize = 128;

/// What is said of a load case where the search found no loads in `others` more
/// combinations than were solved in full.
fn unsettled(case: &str, others: usize) -> String {
    format!(
        "{case}: in {others} more combinations of the ground under the tied feet the search for the \
         worst found no balance of structure and ground, and they are not solved. NOT ON THE SAFE \
         SIDE: the ground may not hold a footing in one of them, or a worse force be in it; safe on \
         a ground, or with beams, where none is left"
    )
}

/// What is said of a load case that has results on giving feet, but none the
/// search could start from: a base went to and fro in every end.
fn not_searched(case: &str) -> String {
    format!(
        "{case}: with all the ground under the tied feet at one end the rounds do not end as they \
         are, only with the bases held or sliding, and from there the worst of the other \
         combinations is not searched. NOT ON THE SAFE SIDE: one of them can bring larger forces; \
         safe where no base comes near sliding, wider, deeper or with more weight on it"
    )
}

/// The loads of the end `e` were its feet not moved: what the movements put on
/// them taken off.
fn on_firm_feet(moved: &FeetMoved, e: &End) -> Vec<FootLoad> {
    (e.solved.loads.iter().enumerate())
        .map(|(k, l)| {
            let by = |i: usize| -> f64 {
                (moved.loads.iter().enumerate())
                    .map(|(j, on)| on[k][i] * e.solved.feet[j / 6][j % 6])
                    .sum()
            };
            FootLoad {
                force: std::array::from_fn(|i| l.force[i] - by(i)),
                moment: std::array::from_fn(|i| l.moment[i] - by(3 + i)),
            }
        })
        .collect()
}

/// The worst of what tied footings can stand on, searched and solved.
struct Searching<'s, 'a, 'r> {
    x: &'s Again<'a, 'r>,
    law: &'s Law<'s>,
    feet: &'s [Foot],
    names: &'s [String],
    rigid: &'s [CaseLoads],
    tell: Option<&'s (dyn Fn(usize, usize) + Sync)>,
}

/// The solve of `solves` that is on feet that have not moved, by the name it
/// has on giving ones.
fn unmoved(solve: &str) -> Option<&str> {
    if solve.ends_with(ON_MOVED) {
        return None;
    }
    let bare = solve.strip_suffix(NOT_MOVED).unwrap_or(solve);
    Some(bare.strip_suffix(", ").unwrap_or(bare))
}

impl<'s> Searching<'s, '_, '_> {
    /// What each member resists pulled and pressed in the load case `k`, N,
    /// by the forces and usages it has had in it; none of that sign: half of
    /// the other. 0: not known.
    fn resists(&self, k: usize, ends: &[End], ids: &[String]) -> Vec<[f64; 2]> {
        let fixed = members(&self.x.rigid.cases[k]);
        (ids.iter())
            .map(|id| {
                let mut of = [f64::INFINITY; 2];
                for m in std::iter::once(&fixed).chain(ends.iter().map(|e| &e.members)) {
                    let Some((force, Some(usage))) = m.get(id) else {
                        continue;
                    };
                    // (One not allowed so counts as used up.)
                    let usage = if usage.is_finite() { *usage } else { 1.0 };
                    if usage > 0.0 && *force != 0.0 {
                        let one = &mut of[usize::from(*force < 0.0)];
                        *one = one.min(force.abs() / usage);
                    }
                }
                let one = |a: f64, b: f64| match (a.is_finite(), b.is_finite()) {
                    (true, _) => a,
                    (_, true) => 0.5 * b,
                    _ => 0.0,
                };
                [one(of[0], of[1]), one(of[1], of[0])]
            })
            .collect()
    }

    /// The load cases as the search takes them, and which they are. One no end
    /// has settled of is left out: its ends are among the failed ones, or it is
    /// said ([`not_searched`]). One without a result on feet that do not move is failed too, and
    /// searched all the same: its loads there follow from an end.
    fn cases(
        &self,
        moved: &FeetMoved,
        slip: &Slip,
        ends: &[Vec<End>],
    ) -> Vec<(usize, search::Case)> {
        (ends.iter().enumerate())
            .filter_map(|(k, ends)| {
                let end = ends.first()?;
                let name = &self.x.input.cases[k].name;
                let fixed = (self.rigid.iter())
                    .find(|r| r.case == *name && unmoved(&r.solve).is_some())
                    .map_or_else(|| on_firm_feet(moved, end), |r| r.feet.clone());
                let resists = self.resists(k, ends, &moved.members);
                // What a member has on feet that do not move, by what it has
                // on those that did.
                let n = ends.len() as f64;
                let members = (moved.members.iter().enumerate().zip(resists))
                    .map(|((m, id), resists)| {
                        let force = (ends.iter())
                            .map(|e| {
                                let there = e.members.get(id).map_or(0.0, |m| m.0);
                                let by: f64 = (moved.axial.iter().enumerate())
                                    .map(|(i, a)| a[m] * e.solved.feet[i / 6][i % 6])
                                    .sum();
                                there - by
                            })
                            .sum::<f64>();
                        search::Member {
                            force: force / n,
                            resists,
                        }
                    })
                    .collect();
                Some((
                    k,
                    search::Case {
                        fixed,
                        slip: slip.feet.clone(),
                        less: slip.less.clone(),
                        members,
                        solved: ends.iter().map(|e| e.solved.clone()).collect(),
                    },
                ))
            })
            .collect()
    }

    /// Searches every load case and solves it in full in the worst states
    /// found; how many states that is with those before, all load cases
    /// counted as one.
    fn all(
        &self,
        slips: &[Slip],
        ends: &[Vec<Vec<End>>],
        out: &mut SupportLoads,
        usage: &mut Usages,
        done: &mut OnGiving,
    ) -> Result<usize, String> {
        let x = self.x;
        let started = Instant::now();
        let moved = feet_moved(x.input, self.names, x.options, x.budget)?;
        let structure = search::Structure {
            loads: &moved.loads,
            axial: &moved.axial,
        };
        let Some(search) = self.law.search(structure) else {
            return Ok(done.states.len());
        };
        let search = search?;
        let mut said = Searched::default();
        let mut found = Vec::new();
        for (slip, ends) in slips.iter().zip(ends) {
            for (k, _) in ends.iter().enumerate().filter(|e| e.1.is_empty()) {
                let name = &x.input.cases[k].name;
                let why = not_searched(name);
                if (out.cases.iter()).any(|c| c.case == *name && c.solve.starts_with(ON_GIVING))
                    && !out.notes.contains(&why)
                {
                    out.notes.push(why);
                }
            }
            let (which, cases): (Vec<usize>, Vec<_>) =
                self.cases(&moved, slip, ends).into_iter().unzip();
            let worst = search.worst(&cases);
            said.cases += cases.len();
            for w in &worst {
                said.solves += w.len();
                said.most = said.most.max(w.len());
            }
            found.push((slip, which, cases, worst));
        }
        said.took = started.elapsed();
        let before = done.states.len();
        let runs = before + said.solves.div_ceil(x.asked.max(1));
        let mut solved = 0;
        for (slip, which, cases, worst) in &found {
            let pairs: Vec<Pair> = (which.iter().zip(cases).zip(worst))
                .flat_map(|((k, case), worst)| worst.iter().map(move |w| (*k, case, w)))
                .collect();
            for some in pairs.chunks(AT_ONCE) {
                if let Some(tell) = self.tell {
                    tell(before + solved / x.asked.max(1), runs);
                }
                let begun = Instant::now();
                let ready = search::in_parallel(some, |(_, case, worst)| {
                    self.ready(&search, slip, case, worst)
                });
                let ready = ready.into_iter().collect::<Result<Vec<_>, _>>()?;
                said.took += begun.elapsed();
                self.solve(slip, some, ready, out, usage, done)?;
                solved += some.len();
            }
        }
        done.searched = Some(said);
        Ok(runs)
    }

    /// The ground of a state with what is about on the feet in the end, and
    /// what the structure's own weight alone puts on them there.
    #[allow(clippy::type_complexity)]
    fn ready(
        &self,
        search: &calc::Searches,
        slip: &Slip,
        case: &search::Case,
        worst: &search::Worst,
    ) -> Result<(Ground<'s, 's>, Vec<(f64, Vec<Solve>)>), String> {
        let state = &worst.state;
        let mut ground = Ground::new(self.law, state, slip)?;
        ground.begins = worst.loads.as_ref().map(|l| {
            (l.iter())
                .map(|l| {
                    let ([x, y, z], [a, b, c]) = (l.force, l.moment);
                    [x, y, z, a, b, c]
                })
                .collect()
        });
        let alone = (self.x.alone.iter())
            .map(|(factor, solves)| {
                let solves = (solves.iter())
                    .filter_map(|(name, loads, _)| {
                        let name = unmoved(name)?;
                        let on = search.settled(case, state, loads)?;
                        Some((name.to_owned(), on, Vec::new()))
                    })
                    .collect();
                (*factor, solves)
            })
            .collect();
        Ok((ground, alone))
    }

    /// Solves the load cases of `pairs` each in its state.
    #[allow(clippy::type_complexity)]
    fn solve(
        &self,
        slip: &Slip,
        pairs: &[Pair],
        ready: Vec<(Ground, Vec<(f64, Vec<Solve>)>)>,
        out: &mut SupportLoads,
        usage: &mut Usages,
        done: &mut OnGiving,
    ) -> Result<(), String> {
        let x = self.x;
        let cases: Vec<CaseToRun> = (pairs.iter())
            .map(|(k, ..)| x.input.cases[*k].clone())
            .collect();
        let run = analyse_structure_on(
            &RunInput {
                cases: &cases,
                ..*x.input
            },
            &Under {
                feet: self.names,
                under: &(ready.iter())
                    .map(|(g, _)| Some(g as &dyn GivingGround))
                    .collect::<Vec<_>>(),
            },
            x.budget,
            x.options,
        )?;
        for (((c, asked), (.., worst)), (_, alone)) in
            run.cases.iter().zip(&cases).zip(pairs).zip(ready)
        {
            let state = named(&worst.state, self.law, self.feet, false, slip);
            let stands = worst.state.stands();
            done.asked += 1;
            *done.each.entry(c.name.clone()).or_default() += 1;
            if let Err(why) = solves(c, self.feet) {
                done.without += 1;
                out.failed.push(FailedCase {
                    case: format!("{} ({state})", c.name),
                    why,
                });
            }
            let stood = Stood {
                x,
                slip,
                state: &state,
                stands: Some(&stands),
                names: self.names,
                rigid: self.rigid,
                alone,
            };
            stood.put(c, asked.self_weight, &state, true, out, done);
            stood.pressed_full(self.law, &worst.state, c, self.feet, done);
            if worst.loads.is_none() && worst.others > 0 {
                let why = unsettled(&c.name, worst.others);
                if !out.notes.contains(&why) {
                    out.notes.push(why);
                }
            }
            usage.take(std::slice::from_ref(c), Some(&state));
            if !done.states.contains(&state) {
                done.states.push(state);
            }
        }
        Ok(())
    }
}

/// Why such a solve does not go into the foundation's check.
const NOT_JUDGED: &str = "The members count these solves. The foundation is not judged by them: a \
     foot at its resistance uses all of it, whatever is asked for beside; the loads on feet that \
     do not move are judged. Which foot gets there first depends on the ground values: it is no \
     prediction of which one gives way. Safe once no foot gets there";

/// The same of tied footings, whose loads do.
const JUDGED: &str = "The members, the footings and the beams between them count these solves, but the \
     load case is no pass: a footing at its resistance uses all of it, whatever is asked for beside. \
     Which one gets there depends on the ground values: it is no prediction of which one gives way. \
     Safe once no footing gets there";

/// One foot: nothing takes over what it cannot.
const ALONE: &str = "It has one foot, and no other can take over. What can be done: set it deeper or \
     wider, with concrete round it or as a block; where values of the ground are assumed or \
     typical ones, have it tested";

/// A structure solved in one state of its giving feet.
struct Stood<'s, 'a, 'r> {
    x: &'s Again<'a, 'r>,
    slip: &'s Slip,
    state: &'s str,
    /// What tied footings stand on.
    stands: Option<&'s StandsOn>,
    names: &'s [String],
    /// The loads on feet that do not give.
    rigid: &'s [CaseLoads],
    /// What the structure's own weight alone puts on its feet in this state,
    /// per factor on it.
    alone: Vec<(f64, Vec<Solve>)>,
}

/// What came of a load case with its bases holding so.
struct Went {
    how: Sideways,
    came: Result<StructureCase, String>,
}

/// Whether a foot of the settled case is at its resistance.
fn at_its_resistance(c: &StructureCase) -> bool {
    settled(c).is_some_and(|s| !s.full.is_empty())
}

/// Said where only the two ends of how the bases hold have a result.
const TO_AND_FRO: &str = "in some states a base goes to and fro between holding and sliding, and the \
     rounds do not end; it is solved held sideways and sliding instead, between which it lies, and \
     the worse counts";

impl Stood<'_, '_, '_> {
    /// What of the cases without a result in `run`: those that statics leaves
    /// possible solved again with feet that go on moving at their
    /// resistance, the bases in every way ([`Sideways`]); of the others that
    /// they fail.
    fn past(
        &self,
        run: &StructureRun,
        ground: &mut Ground,
        out: &mut SupportLoads,
        usage: &mut Usages,
        done: &mut OnGiving,
    ) -> Result<(), String> {
        let mut again: Vec<(usize, String, f64)> = Vec::new();
        for (k, c) in run.cases[..self.x.asked].iter().enumerate() {
            let Err(why) = solves(c, &out.feet) else {
                continue;
            };
            match self.carried(c, &why, ground, &out.feet) {
                Carried::No(why) => {
                    done.without += 1;
                    match done.fails.iter_mut().find(|f| f.case == c.name) {
                        Some(f) => f.states += 1,
                        None => done.fails.push(CaseFails {
                            case: c.name.clone(),
                            why,
                            state: self.state.to_owned(),
                            states: 1,
                        }),
                    }
                }
                Carried::UpTo(until) => again.push((k, why, until)),
                Carried::NotAsked => {
                    done.without += 1;
                    out.failed.push(FailedCase {
                        case: format!("{} ({})", c.name, self.state),
                        why,
                    });
                }
            }
        }
        if again.is_empty() {
            return Ok(());
        }
        let cases: Vec<CaseToRun> = (again.iter())
            .map(|(k, ..)| self.x.input.cases[*k].clone())
            .collect();
        // Per load case what came of it with the bases in every way.
        let mut ways: Vec<Vec<Went>> = again.iter().map(|_| Vec::new()).collect();
        for how in Sideways::ALL {
            ground.at_limits = Some(how);
            let one: &dyn GivingGround = ground;
            let run = analyse_structure_on(
                &RunInput {
                    cases: &cases,
                    ..*self.x.input
                },
                &Under {
                    feet: self.names,
                    under: &vec![Some(one); cases.len()],
                },
                self.x.budget,
                self.x.options,
            )?;
            for (ways, c) in ways.iter_mut().zip(run.cases) {
                let came = solves(&c, &out.feet).map(|_| c);
                ways.push(Went { how, came });
            }
        }
        ground.at_limits = None;
        for (ways, (k, why, until)) in ways.into_iter().zip(again) {
            let name = &self.x.input.cases[k].name;
            let known = |why: &str| {
                if until.is_finite() {
                    format!(
                        "{why}. By statics the feet carry up to {until:.2} times the loads beside \
                         the own weight, so whether the structure stands is not known"
                    )
                } else {
                    why.to_owned()
                }
            };
            let went = |how: Sideways| ways.iter().any(|w| w.how == how && w.came.is_ok());
            // (The way in between can go to and fro between the base and the
            // ground beside: its two ends say what it lies between.)
            let ends = went(Sideways::Held) && went(Sideways::Slides);
            // A foot that was beyond what it holds has to be at it now: else
            // the two do not agree.
            let answered = if why.contains(BEYOND) {
                ways.iter()
                    .any(|w| w.came.as_ref().is_ok_and(at_its_resistance))
            } else {
                ends || went(Sideways::AsBefore)
            };
            if !answered {
                done.without += 1;
                let of_a_way = ways.iter().find_map(|w| w.came.as_ref().err());
                out.failed.push(FailedCase {
                    case: format!("{name} ({})", self.state),
                    why: known(of_a_way.unwrap_or(&why)),
                });
                continue;
            }
            for Went { how, came } in ways {
                let state = joined(&[self.state, how.words()]);
                match came {
                    Ok(c) => {
                        if let Some(s) = settled(&c) {
                            self.at_limits(name, &state, s, until, done);
                        }
                        let judged = !at_its_resistance(&c);
                        self.put(
                            &c,
                            self.x.input.cases[k].self_weight,
                            &state,
                            judged,
                            out,
                            done,
                        );
                        usage.take(std::slice::from_ref(&c), Some(&state));
                    }
                    Err(_) if how == Sideways::AsBefore && ends => {
                        if !out.notes.iter().any(|n| n == TO_AND_FRO) {
                            out.notes.push(TO_AND_FRO.to_owned());
                        }
                    }
                    Err(e) => out.failed.push(FailedCase {
                        case: format!("{name} ({state})"),
                        why: known(&e),
                    }),
                }
            }
        }
        Ok(())
    }

    /// The loads of the settled case `c` beside those in `out`, and where a
    /// foot's changes most; not `judged`: those stay out of the loads the
    /// foundation is checked with, and are kept beside them.
    fn put(
        &self,
        c: &StructureCase,
        self_weight: f64,
        state: &str,
        judged: bool,
        out: &mut SupportLoads,
        done: &mut OnGiving,
    ) {
        let Ok(list) = solves(c, &out.feet) else {
            return;
        };
        let full = if judged {
            String::new()
        } else {
            self.at_their_resistance(c)
        };
        if let Some(s) = settled(c) {
            done.most_rounds = done.most_rounds.max(s.rounds);
            done.moved.push(CaseMoved {
                case: c.name.clone(),
                state: state.to_owned(),
                feet: s.feet.clone(),
                rounds: s.rounds,
            });
        }
        for (solve, loads, notes) in list {
            // The same case and joint options on feet that do not give.
            let named = joined(&[&solve, self.slip.beside]);
            let one = (self.rigid.iter()).find(|r| r.case == c.name && r.solve == named);
            let (clause, own_factor, incomplete) = one.map_or_else(Default::default, |r| {
                (r.clause.clone(), r.own_factor, r.incomplete.clone())
            });
            if let Some(r) = one {
                change(&mut done.feet, state, r, &loads, &out.feet);
            }
            let loads = CaseLoads {
                case: c.name.clone(),
                clause,
                own_factor,
                of_weight: of_weight(&self.alone, self_weight, &solve, loads.len()),
                solve: joined(&[state, &full, &solve]),
                feet: loads,
                incomplete,
                notes,
                stands: self.stands.cloned(),
            };
            if judged {
                out.cases.push(loads);
            } else {
                done.at_limit.push(loads);
            }
        }
    }

    /// Which feet of the settled case are at their resistance, in words.
    fn at_their_resistance(&self, c: &StructureCase) -> String {
        let mut feet: Vec<usize> = (settled(c).iter())
            .flat_map(|s| s.full.iter().map(|f| f.foot))
            .collect();
        feet.sort_unstable();
        feet.dedup();
        let names: Vec<&str> = feet.iter().map(|k| self.names[*k].as_str()).collect();
        match names[..] {
            [one] => format!("foot {one} at its resistance"),
            _ => format!("feet {} at their resistance", names.join(", ")),
        }
    }

    /// Whether the feet can carry the load case `c`, which has no result
    /// because of `why`.
    fn carried(&self, c: &StructureCase, why: &str, ground: &Ground, feet: &[Foot]) -> Carried {
        let named = joined(&[self.slip.beside]);
        let of_case = || self.rigid.iter().filter(|r| r.case == c.name);
        let Some(fixed) = (of_case().find(|r| r.solve == named)).or_else(|| of_case().next())
        else {
            return Carried::NotAsked;
        };
        // (What the beams between the footings can hand over, and what presses
        // on a slab, statics of the legs alone does not say.)
        if ground.law.together() {
            return Carried::NotAsked;
        }
        let Some(limits) = ground.law.upright(&ground.state.soft) else {
            // One foot: what its ground does not hold, nothing holds.
            if !why.contains(NOT_HELD) && !why.contains("no equilibrium") {
                return Carried::NotAsked;
            }
            let upright = ground.gives(&fixed.feet).is_err();
            let when = if upright {
                "already with the structure upright"
            } else {
                "once the structure leans on it"
            };
            return Carried::No(format!(
                "fails under this load case, {when}: {why}. {ALONE}"
            ));
        };
        // Feet at one height and without moments: only then the vertical
        // forces are all that statics has to share out.
        let level = feet.iter().map(|f| f.position[2]);
        let apart =
            level.clone().fold(f64::NEG_INFINITY, f64::max) - level.fold(f64::INFINITY, f64::min);
        let turned = |l: &FootLoad| l.moment.iter().any(|m| m.abs() > 1.0);
        if apart > 1e-3 || fixed.feet.iter().any(turned) {
            return Carried::UpTo(f64::INFINITY);
        }
        let at: Vec<[f64; 2]> = feet
            .iter()
            .map(|f| [f.position[0], f.position[1]])
            .collect();
        let up = |l: &[FootLoad]| l.iter().map(|l| l.force[2]).collect::<Vec<_>>();
        let known = fixed.of_weight.len() == fixed.feet.len();
        let of_weight = if known {
            up(&fixed.of_weight)
        } else {
            vec![0.0; feet.len()]
        };
        let until = carried_up_to(&at, &of_weight, &up(&fixed.feet), &limits);
        if until >= 1.0 {
            return Carried::UpTo(until);
        }
        let beside = if known {
            "beside the own weight"
        } else {
            "with the own weight"
        };
        let most = |k: usize| {
            limits
                .iter()
                .map(|l| l[k].abs())
                .fold(f64::INFINITY, f64::min)
                / 1e3
        };
        Carried::No(format!(
            "fails under this load case: by statics alone, however the structure shares them out, \
     its feet carry {until:.2} of its loads {beside}. A foot holds {:.0} kN pulled and \
     {:.0} kN pressed evenly, without any factor. What can be done: larger or deeper \
     footings; where values of the ground are assumed or typical ones, have it tested",
            most(1),
            most(0)
        ))
    }

    /// The tied footings pressed with all their ground carries in the settled
    /// case `c`, solved with the ground of `state`.
    fn pressed_full(
        &self,
        law: &Law,
        state: &State,
        c: &StructureCase,
        feet: &[Foot],
        done: &mut OnGiving,
    ) {
        let first = (solves(c, feet).ok()).and_then(|s| s.into_iter().next());
        let Some(Ok(moved)) = first.map(|(_, loads, _)| law.moves(state, &loads, None)) else {
            return;
        };
        done.limits.extend(moved.full.iter().map(|f| AtLimit {
            case: c.name.clone(),
            state: self.state.to_owned(),
            foot: self.names[f.foot].clone(),
            way: Way::Pressed,
            load: f.load,
            on: f.on,
            first: None,
            until: f64::INFINITY,
        }));
    }

    /// The feet at their resistance in the load case `case`.
    fn at_limits(&self, case: &str, state: &str, s: &Settled, until: f64, done: &mut OnGiving) {
        let first = (s.first).map(|f| (self.names[f.foot].clone(), f.share));
        for (k, foot) in self.names.iter().enumerate() {
            let of = |dofs: std::ops::Range<usize>| {
                (s.full.iter())
                    .filter(|f| f.foot == k && dofs.contains(&f.dof))
                    .fold(None, |a: Option<[f64; 2]>, f| {
                        let [load, on] = a.unwrap_or_default();
                        // (Sideways two directions of one force.)
                        let load = if f.dof == 2 {
                            f.load
                        } else {
                            load.hypot(f.load)
                        };
                        Some([load, on.hypot(f.on)])
                    })
            };
            let pushed = of(0..2).map(|v| (Way::Pushed, v));
            let upright = of(2..3).map(|v| {
                let way = if v[0] > 0.0 {
                    Way::Pulled
                } else {
                    Way::Pressed
                };
                (way, v)
            });
            for (way, [load, on]) in upright.into_iter().chain(pushed) {
                done.limits.push(AtLimit {
                    case: case.to_owned(),
                    state: state.to_owned(),
                    foot: foot.clone(),
                    way,
                    load: load.abs(),
                    on,
                    first: first.clone(),
                    until,
                });
            }
        }
    }
}

/// Said by the calculator where the one foot of a structure is not held.
const NOT_HELD: &str = "the ground does not hold the foundation";

/// Whether the feet can carry a load case.
enum Carried {
    /// By statics up to so many times its loads beside the own weight
    /// (infinite: nothing said).
    UpTo(f64),
    /// No, and why.
    No(String),
    /// It has no result for another reason.
    NotAsked,
}

/// Said with the loads.
/// The first said of a solve on giving feet.
pub const GIVES: &str = "every load case is solved on feet that do not move and on the foundation \
     giving under them, until structure and ground agree; whichever is worse for a member or for \
     the foundation counts";
const EVERY_END: &str = "every foot is taken on the soft end of the ground and on the stiff one, in \
     combination with the others (safe side)";
const ONE_END: &str = "the ground under the one foot, or the one slab, is taken at its soft end (safe side); on the \
     stiff end the structure stands as on a foot that does not move, which is calculated too";

/// How the measured movements go on the giving feet.
fn slips(x: &Again, feet: &[Foot], out: &mut SupportLoads) -> Result<Vec<Slip>, String> {
    let still = vec![[0.0; 6]; feet.len()];
    let Some(measured) = x.measured else {
        return Ok(vec![Slip {
            words: "",
            beside: "",
            feet: still,
            less: None,
        }]);
    };
    let names: Vec<String> = feet.iter().map(|f| f.id.clone()).collect();
    let at: Vec<[f64; 3]> = feet.iter().map(|f| f.position).collect();
    let moved = measured_at(measured, &names, &at, x.rigid.pole.is_some())?;
    let survey = match x.surveyed_under {
        Some(case) => Some(
            (out.cases.iter())
                .find(|c| c.case == case && !c.solve.ends_with(ON_MOVED))
                .map(|c| times(&c.feet, 1.0 / x.times))
                .ok_or_else(|| {
                    format!(
                        "the feet were measured under load case \"{case}\", which is not solved"
                    )
                })?,
        ),
        // Its own weight, taken without the factor on it.
        None => (x.alone.iter()).find_map(|(factor, solves)| {
            let (_, loads, _) = solves.iter().find(|s| !s.0.ends_with(ON_MOVED))?;
            // (No weight in the model: it can stand among the loads instead.)
            let weighs = loads.iter().any(|f| f.force[2] != 0.0);
            weighs.then(|| times(loads, 1.0 / factor))
        }),
    };
    let mut slips = vec![Slip {
        words: "moved as measured and giving besides",
        beside: ON_MOVED,
        feet: moved.clone(),
        less: None,
    }];
    if let Some(survey) = survey {
        slips.push(Slip {
            words: "moved as measured, less what they gave on that day",
            beside: ON_MOVED,
            feet: moved,
            less: Some(survey),
        });
        out.notes.push(SURVEY.to_owned());
    } else {
        out.notes.push(NO_SURVEY.to_owned());
    }
    slips.push(Slip {
        words: "without the measured movements",
        beside: NOT_MOVED,
        feet: still,
        less: None,
    });
    Ok(slips)
}

const SURVEY: &str = "a part of the movement measured is what the ground gave under the loads of \
     that day, and how much is not known: calculated with the whole of it and the giving added, \
     with it less all that the feet give under the loads of the survey, and without it; the truth \
     lies between the first two, and the worst counts (safe side for ground that gives in \
     proportion to its load)";

const NO_SURVEY: &str = "NOT ON THE SAFE SIDE: a part of the movement measured is what the ground \
     gave under the loads of that day, and those are not known (the structure is solved without \
     its own weight, and no load case of the survey is named). The whole of it is added to the \
     giving, which is mostly, not always, the larger strain; safe once the load case of the survey \
     is named";

fn times(loads: &[FootLoad], k: f64) -> Vec<FootLoad> {
    (loads.iter())
        .map(|l| FootLoad {
            force: l.force.map(|v| v * k),
            moment: l.moment.map(|v| v * k),
        })
        .collect()
}

fn settled(c: &StructureCase) -> Option<&ohl_structure_link::giving::Settled> {
    match (&c.fe, &c.pole) {
        (Some(Ok(r)), _) => r.settled.as_ref(),
        (_, Some(Ok(p))) => p.settled.as_ref(),
        _ => None,
    }
}

/// How much two loads on a foot differ: the force, and the moment as by a
/// force a metre away, N.
fn differ(a: &FootLoad, b: &FootLoad) -> f64 {
    let size = |a: [f64; 3], b: [f64; 3]| (0..3).map(|k| (a[k] - b[k]).powi(2)).sum::<f64>().sqrt();
    size(a.force, b.force) + size(a.moment, b.moment)
}

fn change(
    all: &mut Vec<FootChange>,
    state: &str,
    one: &CaseLoads,
    now: &[FootLoad],
    feet: &[Foot],
) {
    for ((foot, rigid), giving) in feet.iter().zip(&one.feet).zip(now) {
        let new = FootChange {
            foot: foot.id.clone(),
            case: one.case.clone(),
            state: state.to_owned(),
            rigid: *rigid,
            giving: *giving,
        };
        match all.iter_mut().find(|f| f.foot == foot.id) {
            Some(f) if differ(&f.rigid, &f.giving) >= differ(rigid, giving) => {}
            Some(f) => *f = new,
            None => all.push(new),
        }
    }
}

/// Per member its largest usage and where.
#[derive(Default)]
struct Usages {
    of: BTreeMap<String, MemberChange>,
    /// The force of a member in a load case on feet that do not move, N.
    fixed: BTreeMap<(String, String), f64>,
}

impl Usages {
    /// Those of `cases`; `state`: on giving feet.
    fn take(&mut self, cases: &[StructureCase], state: Option<&str>) {
        for c in cases {
            let members = (c.fe.iter().flatten().flat_map(|r| &r.members))
                .filter_map(|m| Some((m.id.as_str(), m.usage?, Some(m.axial), &m.governs)));
            let pole = (c.pole.iter().flatten()).map(|p| ("the pole", p.usage, None, &p.governs));
            for (id, usage, force, governs) in members.chain(pole) {
                let here = (id.to_owned(), c.name.clone());
                if let (None, Some(force)) = (state, force) {
                    self.fixed.insert(here.clone(), force);
                }
                let m = (self.of.entry(id.to_owned())).or_insert_with(|| MemberChange {
                    member: id.to_owned(),
                    rigid: 0.0,
                    giving: 0.0,
                    case: String::new(),
                    state: String::new(),
                    force: None,
                    governs: String::new(),
                });
                // (Not allowed in more than one state: that with the largest
                // force.)
                let worse = !usage.is_finite()
                    && !m.state.is_empty()
                    && (force.zip(m.force)).is_some_and(|(f, g)| f.abs() > g[1].abs());
                // (One that is no number is the largest.)
                if usage.total_cmp(&m.giving).is_gt() || worse {
                    m.giving = usage;
                    m.governs.clone_from(governs);
                    m.force = force.and_then(|f| Some([*self.fixed.get(&here)?, f]));
                    m.case.clone_from(&c.name);
                    m.state = state.unwrap_or_default().to_owned();
                    if state.is_none() {
                        m.rigid = usage;
                    }
                }
            }
        }
    }

    fn changes(self) -> Vec<MemberChange> {
        let mut out: Vec<MemberChange> = (self.of.into_values())
            .filter(|m| m.giving > m.rigid)
            .collect();
        out.sort_by(|a, b| (b.giving - b.rigid).total_cmp(&(a.giving - a.rigid)));
        out
    }
}
