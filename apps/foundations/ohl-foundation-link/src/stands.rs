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
    self as calc, EVERY_STATE, Law, NOT_EVERY_STATE, ON_GIVING, states,
};
use ohl_foundation_model::foundation::FoundationType;
use ohl_foundation_model::ground::GroundProfile;
use ohl_foundation_model::loads::{CaseLoads, FailedCase, Foot, FootLoad, SupportLoads};
use ohl_foundation_model::problem::Problem;
use ohl_structure_link::giving::{Giving as Under, GivingGround, Moved, measured_at};
use ohl_structure_link::{RunInput, StructureCase, StructureRun, analyse_structure_on};
use ohl_structure_loads::PlacedFeet;
use serde::{Deserialize, Serialize};

use crate::{JointOptions, Solve, of_weight, solves};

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
     safe: a strength found after the movement, or a load test on the moved foundation";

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

/// What came of a structure on giving feet, beside its loads.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct OnGiving {
    /// The states of the feet solved, in words.
    pub states: Vec<String>,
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

impl OnGiving {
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
                format!("{} from {a} to {b} ({}, {})", m.member, m.case, m.state)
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
                    f.state
                )
            },
        );
        [member, foot]
    }

    /// What came of it, in a few lines.
    pub fn short(&self) -> Vec<String> {
        let [once, all] = self.took.map(|t| t.as_secs_f64());
        let mut out = vec![format!(
            "on giving feet: {} states of the feet, at most {} rounds until structure and \
                 ground agree, {all:.1} s (on feet that do not move: {once:.1} s)",
            self.states.len(),
            self.most_rounds
        )];
        let (without, asked) = (self.without, self.asked);
        if without > 0 && without == asked {
            out.push(
                "NOT ON THE SAFE SIDE: no load case has a result on giving feet: nothing is known \
                 of how the foundation's giving changes members and feet; each case says why"
                    .into(),
            );
            return out;
        }
        if without > 0 {
            out.push(format!(
                "NOT ON THE SAFE SIDE: {without} of {asked} results on giving feet are missing \
                 (load cases times states of the feet), and the largest changes do not know them; \
                 each case says why"
            ));
        }
        let [member, foot] = self.effect();
        out.push(format!("largest change of a foot's load: {foot}"));
        out.push(format!("largest change of a member's usage: {member}"));
        out
    }

    /// The same, and the members changed most.
    pub fn lines(&self) -> Vec<String> {
        let mut out = self.short();
        out.extend(self.members.iter().skip(1).take(MOST_CHANGED - 1).map(|m| {
            let [a, b] = [m.rigid, m.giving].map(MemberChange::percent);
            format!("  {} from {a} to {b} ({}, {})", m.member, m.case, m.state)
        }));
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
}

impl MemberChange {
    /// "72.1 %"; its check may give it no resistance at all for a force (a
    /// long thin bar that is pressed now).
    pub fn percent(usage: f64) -> String {
        if !usage.is_finite() {
            return "no resistance".into();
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
    soft: Vec<bool>,
    slip: Vec<[f64; 6]>,
}

impl Ground<'_, '_> {
    fn gives(&self, loads: &[FootLoad]) -> Result<calc::Moved, String> {
        self.law.moves(&self.soft, loads)
    }
}

impl GivingGround for Ground<'_, '_> {
    fn moves(&self, loads: &[[f64; 6]]) -> Result<Moved, String> {
        let loads: Vec<FootLoad> = (loads.iter())
            .map(|&[x, y, z, a, b, c]| FootLoad {
                force: [x, y, z],
                moment: [a, b, c],
            })
            .collect();
        let mut m = self.gives(&loads)?;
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

    fn apart(&self) -> bool {
        true
    }
}

/// The states of the feet in words.
fn words(soft: &[bool], feet: &[Foot]) -> String {
    let of: Vec<&str> = (soft.iter().zip(feet))
        .filter(|(s, _)| **s)
        .map(|(_, f)| f.id.as_str())
        .collect();
    match of.len() {
        _ if feet.len() == 1 => String::new(),
        0 => "every foot stiff".into(),
        n if n == feet.len() => "every foot soft".into(),
        _ => format!("soft under {}", of.join(", ")),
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
    let mut all = states(feet.len());
    // (Stiff feet that do not move at all are those calculated already.)
    if !law.stiffest_given() {
        all.retain(|s| s.contains(&true));
    }
    out.notes.push(GIVES.to_owned());
    out.notes
        .push(if feet.len() > 1 { EVERY_END } else { ONE_END }.to_owned());
    out.notes.extend(law.taken().into_iter().map(str::to_owned));
    if feet.len() > EVERY_STATE {
        out.notes.push(NOT_EVERY_STATE.to_owned());
    }
    let names: Vec<String> = feet.iter().map(|f| f.id.clone()).collect();
    let runs = all.len() * slips.len();
    let mut done = OnGiving {
        names: names.clone(),
        ..OnGiving::default()
    };
    let mut usage = Usages::default();
    usage.take(&x.rigid.cases[..x.asked], None);
    // The loads on feet that do not give, to compare with.
    let rigid = out.cases.clone();
    for soft in &all {
        for slip in &slips {
            if let Some(tell) = g.progress {
                tell(done.states.len(), runs);
            }
            let mut ground = Ground {
                law,
                soft: soft.clone(),
                slip: slip.feet.clone(),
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
            let state = joined(&[ON_GIVING, &words(soft, feet), slip.words]);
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
            put(x, slip, &state, &run, &rigid, out, &mut done);
            usage.take(&run.cases[..x.asked], Some(&state));
            done.states.push(state);
        }
    }
    if let Some(tell) = g.progress {
        tell(runs, runs);
    }
    done.took = [x.took, started.elapsed()];
    done.members = usage.changes();
    Ok(done)
}

/// Said with the loads.
const GIVES: &str = "every load case is solved on feet that do not move and on the foundation \
     giving under them, until structure and ground agree; whichever is worse for a member or for \
     the foundation counts";
const EVERY_END: &str = "every foot is taken on the soft end of the ground and on the stiff one, in \
     combination with the others (safe side)";
const ONE_END: &str = "the ground under the one foot is taken at its soft end (safe side); on the \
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

/// The solves of one state into the loads.
fn put(
    x: &Again,
    slip: &Slip,
    state: &str,
    run: &StructureRun,
    rigid: &[CaseLoads],
    out: &mut SupportLoads,
    done: &mut OnGiving,
) {
    let (own, alone) = run.cases.split_at(x.asked);
    let alone: Vec<(f64, Vec<Solve>)> = (x.input.cases[x.asked..].iter().zip(alone))
        .filter_map(|(w, c)| Some((w.self_weight, solves(c, &out.feet).ok()?)))
        .collect();
    for (c, asked) in own.iter().zip(x.input.cases) {
        done.asked += 1;
        let list = match solves(c, &out.feet) {
            Ok(list) => list,
            Err(why) => {
                done.without += 1;
                out.failed.push(FailedCase {
                    case: format!("{} ({state})", c.name),
                    why,
                });
                continue;
            }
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
            let named = joined(&[&solve, slip.beside]);
            let one = rigid.iter().find(|r| r.case == c.name && r.solve == named);
            let (clause, own_factor, incomplete) = one.map_or_else(Default::default, |r| {
                (r.clause.clone(), r.own_factor, r.incomplete.clone())
            });
            if let Some(r) = one {
                change(&mut done.feet, state, r, &loads, &out.feet);
            }
            out.cases.push(CaseLoads {
                case: c.name.clone(),
                clause,
                own_factor,
                of_weight: of_weight(&alone, asked.self_weight, &solve, loads.len()),
                solve: joined(&[state, &solve]),
                feet: loads,
                incomplete,
                notes,
            });
        }
    }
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
struct Usages(BTreeMap<String, MemberChange>);

impl Usages {
    /// Those of `cases`; `state`: on giving feet.
    fn take(&mut self, cases: &[StructureCase], state: Option<&str>) {
        for c in cases {
            let members = (c.fe.iter().flatten().flat_map(|r| &r.members))
                .filter_map(|m| Some((m.id.as_str(), m.usage?)));
            let pole = (c.pole.iter().flatten()).map(|p| ("the pole", p.usage));
            for (id, usage) in members.chain(pole) {
                let m = (self.0.entry(id.to_owned())).or_insert_with(|| MemberChange {
                    member: id.to_owned(),
                    rigid: 0.0,
                    giving: 0.0,
                    case: String::new(),
                    state: String::new(),
                });
                // (One that is no number is the largest.)
                if usage.total_cmp(&m.giving).is_gt() {
                    m.giving = usage;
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
        let mut out: Vec<MemberChange> = (self.0.into_values())
            .filter(|m| m.giving > m.rigid)
            .collect();
        out.sort_by(|a, b| (b.giving - b.rigid).total_cmp(&(a.giving - a.rigid)));
        out
    }
}
