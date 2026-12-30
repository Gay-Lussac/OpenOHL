// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The **dynamic method** of the ice shedding check (roadmap O13,
//! 2026-12-27): the wire followed over time from the moment its ice falls
//! ([`ohl_ice_drop`]). Built, in active development, not approved yet.
//!
//! - **Which spans shed.** For every section and iced case: each span
//!   alone, and every span at once. (The rule's `shedding` names one of
//!   these two; both are always calculated.) For each distance checked, each
//!   height and each pull the worst is taken, with the spans that shed and
//!   the moment. Where the objects on a span (marker balls, weights) carry
//!   ice, each is calculated twice: their ice falls with the wire's, or
//!   stays.
//! - **The distance** to another wire is the least at any moment, axis to
//!   axis, less what the wire can move between two looks and less what a
//!   division twice as fine still changed; then less both outer radii as in
//!   the simplified method. The other wires hang at rest with their ice.
//! - **Nothing is left out in silence.** A calculation without a result (a
//!   section it does not take, a result that did not prove itself, the time
//!   limit) leaves a note that begins NOT CHECKED: the check is then NOT ALL
//!   CHECKED, whatever its rows say.
//! - Several calculations run at once, each alone on its core: the results
//!   are the same to the last digit whatever the number of cores.

use std::borrow::Cow;
use std::collections::BTreeSet;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use ohl_cables::Cable;
use ohl_core::budget::{Budget, CancelToken, Stop};
use ohl_ice_drop::{Beside, Jump, NoResult, ObjectIce, Options, Prepared, jump_beside, prepare};
use ohl_line::solve::{SectionShape, SpanCases};
use ohl_line::{Line, Section, Stringing};
use ohl_weather::WeatherCase;
use serde::{Deserialize, Serialize};

pub use ohl_ice_drop::Damping;

use super::{
    Around, Ask, IceSheddingReport, IceSheddingRow, JumpedSpan, Method, NEXT_CLOSER, NOT_LISTED,
};
use crate::checks::{Wire, wires_of};
use crate::geometry::{P3, closest_between_segments, distance};
use crate::not_checked::{MARK, Why, note};

/// The spans that shed their ice in one calculation.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Shed {
    /// The spans, from 0.
    pub spans: Vec<usize>,
    /// Every span of the section.
    #[serde(default)]
    pub every: bool,
    /// The ice on the objects of these spans stays.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub objects_keep_ice: bool,
}

impl Shed {
    /// "span 3 alone", "every span", with "(its objects keep their ice)".
    pub fn words(&self) -> String {
        let spans: Vec<String> = self.spans.iter().map(|s| (s + 1).to_string()).collect();
        let what = match self.spans.as_slice() {
            _ if self.every => "every span".to_owned(),
            [_] => format!("span {} alone", spans[0]),
            _ => format!("spans {}", spans.join(", ")),
        };
        if self.objects_keep_ice {
            format!("{what} (the objects keep their ice)")
        } else {
            what
        }
    }
}

/// Which spans shed, and the moment.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct When {
    /// The spans that shed.
    pub shed: Shed,
    /// Seconds after the drop.
    pub time: f64,
}

/// The largest of something over every calculation.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Most {
    /// Its value.
    pub value: f64,
    /// When.
    pub when: When,
}

impl Most {
    /// `value` taken where it is larger.
    fn take(&mut self, value: f64, shed: &Shed, time: f64) {
        if value > self.value {
            *self = Self {
                value,
                when: When {
                    shed: shed.clone(),
                    time,
                },
            };
        }
    }
}

/// The jump of one span.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct SpanMost {
    /// The span, from 0.
    pub span: usize,
    /// The greatest height above its place with the ice, m.
    pub rise: Most,
    /// The farthest aside from its place with the ice, in plan, m: as
    /// calculated, for information (the distances have their own proof).
    pub sideways: Most,
    /// The wire's largest pull with the ice, N (one wire).
    pub pull_iced: f64,
    /// Its largest pull over time, N (one wire). None: in a calculation it
    /// did not prove itself, so the largest is not known.
    pub pull: Option<Most>,
}

/// The pull of one string.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct StringMost {
    /// Its structure.
    pub structure: String,
    /// Its label there.
    pub label: String,
    /// It holds a dead end.
    pub dead_end: bool,
    /// Its pull with the ice, N (the whole phase's).
    pub iced: f64,
    /// Its largest pull over time, N (the whole phase's). None: not known,
    /// as [`SpanMost::pull`].
    pub pull: Option<Most>,
    /// Its force on what it hangs on then, N: east, north, up.
    pub force: Option<P3>,
}

/// Where a span followed over time comes nearest to another wire.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ComesNearest {
    /// The wire of the span at that moment.
    pub points: Vec<P3>,
    /// The nearest places: on it, on the other wire.
    pub places: [P3; 2],
    /// The other wire's section.
    pub other: String,
    /// Its span, from 0.
    pub other_span: usize,
    /// The distance, m, and what is asked: the row's.
    pub after: f64,
    /// Required, m.
    pub required: f64,
    /// Which spans shed, and the moment.
    pub when: When,
}

impl ComesNearest {
    /// Whether the clearance is kept.
    pub fn passes(&self) -> bool {
        self.after >= self.required
    }
}

/// One calculation of a section.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Calculated {
    /// The spans that shed.
    pub shed: Shed,
    /// Why it has no result (none: it has one).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub no_result: Option<String>,
    /// How long the wire was followed, s.
    pub seconds: f64,
    /// Bars in its longest span.
    pub bars: usize,
    /// How much the greatest height still changed with a division twice as
    /// fine, a share (added to every height).
    pub change: f64,
    /// How much a distance still changed at most, m (taken off each).
    pub distance_change: f64,
}

/// A section followed over time, in one case of one rule.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct SectionJump {
    /// Index of the rule.
    pub rule: usize,
    /// The iced case.
    pub case: String,
    /// The section.
    pub section: String,
    /// Its spans.
    pub spans: Vec<SpanMost>,
    /// Its strings.
    pub strings: Vec<StringMost>,
    /// The calculations made.
    pub calculated: Vec<Calculated>,
}

/// What is wrong with a damping of one's own (none: nothing).
pub fn damping_problem(d: &Damping) -> Option<String> {
    if !(d.share >= 0.0 && d.share < 1.0) {
        return Some("a damping from 0 to below 100 % of the critical one".into());
    }
    d.source.trim().is_empty().then(|| {
        "its damping has no source: say where the value comes from, or leave the damping out (no \
         damping, the jump the highest)"
            .into()
    })
}

/// How many calculations a check makes, and about how long they take.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Planned {
    /// The sections followed, each counted in every case and rule.
    pub sections: usize,
    /// The calculations: each span alone, and every span.
    pub calculations: usize,
    /// Seconds on this machine: about from, to.
    pub seconds: [f64; 2],
}

impl Planned {
    /// Of the calculations of each section, and the seconds of one.
    fn of(sections: impl Iterator<Item = (usize, [f64; 2])>) -> Option<Self> {
        let cores = ohl_core::parallel::count() as f64;
        let mut out = Self::default();
        let mut longest = [0.0_f64; 2];
        for (n, seconds) in sections.filter(|s| s.0 > 0) {
            out.sections += 1;
            out.calculations += n;
            for k in [0, 1] {
                out.seconds[k] += n as f64 * seconds[k] / cores;
                longest[k] = longest[k].max(seconds[k]);
            }
        }
        out.seconds = [0, 1].map(|k| out.seconds[k].max(longest[k]));
        (out.calculations > 0).then_some(out)
    }

    /// The same where a run took `pace` times the longest time expected of
    /// it: about that, a third less to a half more.
    pub fn at_pace(self, pace: f64) -> Self {
        let seconds = self.seconds[1] * pace;
        Self {
            seconds: [seconds / 1.5, seconds * 1.5],
            ..self
        }
    }

    /// "35 jumps over time in 7 sections: about 20 s to 2 min".
    pub fn words(&self) -> String {
        let s = |n: usize| if n == 1 { "" } else { "s" };
        format!(
            "{} jump{} over time (each span alone, and every span) in {} section{}: about {} to {}",
            self.calculations,
            s(self.calculations),
            self.sections,
            s(self.sections),
            time_words(self.seconds[0]),
            time_words(self.seconds[1])
        )
    }

    /// A time limit that stops only what takes far longer than expected.
    pub fn time_limit(&self) -> Duration {
        Duration::from_secs(600).max(Duration::from_secs_f64(5.0 * self.seconds[1]))
    }
}

/// "40 s", "3 min", "1.5 h".
pub fn time_words(seconds: f64) -> String {
    match seconds {
        s if s < 90.0 => format!("{:.0} s", s.max(1.0).ceil()),
        s if s < 5400.0 => format!("{:.0} min", (s / 60.0).ceil()),
        s => format!("{:.1} h", s / 3600.0),
    }
}

/// How far a check has got with the jumps over time, shared with who shows
/// it.
#[derive(Debug, Default)]
pub struct Progress {
    done: AtomicUsize,
    total: AtomicUsize,
    /// The work done and to do, by the time each is expected to take.
    work: AtomicU64,
    work_total: AtomicU64,
    since: Mutex<Option<Instant>>,
}

/// What a [`Progress`] says at one moment.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Now {
    /// The calculations done.
    pub done: usize,
    /// All of them.
    pub total: usize,
    /// The share of the work done, 0 to 1.
    pub share: f64,
    /// Since the first began.
    pub elapsed: Duration,
}

impl Now {
    /// Seconds left at the pace so far (none: too early to say).
    pub fn left(&self) -> Option<f64> {
        (self.share > 0.02 && self.done < self.total)
            .then(|| self.elapsed.as_secs_f64() * (1.0 - self.share) / self.share)
    }

    /// "12 of 35 jumps over time, about 40 s left".
    pub fn words(&self) -> String {
        let left = self
            .left()
            .map_or(String::new(), |s| format!(", about {} left", time_words(s)));
        format!("{} of {} jumps over time{left}", self.done, self.total)
    }
}

impl Progress {
    fn begin(&self, jobs: &[Job<'_>]) {
        self.total.store(jobs.len(), Ordering::Relaxed);
        let all: f64 = jobs.iter().map(|j| j.seconds[1]).sum();
        self.work_total.store(milli(all), Ordering::Relaxed);
        if let Ok(mut s) = self.since.lock() {
            *s = Some(Instant::now());
        }
    }

    fn one(&self, job: &Job<'_>) {
        self.work
            .fetch_add(milli(job.seconds[1]), Ordering::Relaxed);
        self.done.fetch_add(1, Ordering::Relaxed);
    }

    /// How far it has got (none: no jump over time has begun).
    pub fn now(&self) -> Option<Now> {
        let since = self.since.lock().ok().and_then(|s| *s)?;
        let work = self.work_total.load(Ordering::Relaxed).max(1);
        Some(Now {
            done: self.done.load(Ordering::Relaxed),
            total: self.total.load(Ordering::Relaxed),
            share: (self.work.load(Ordering::Relaxed) as f64 / work as f64).min(1.0),
            elapsed: since.elapsed(),
        })
    }
}

fn milli(seconds: f64) -> u64 {
    (1000.0 * seconds).ceil() as u64
}

/// An iced case of a rule.
struct Group<'a> {
    rule: usize,
    case: &'a WeatherCase,
    bare: WeatherCase,
    label: String,
    /// The line with the rule's calculation.
    line: Arc<Cow<'a, Line>>,
    iced: &'a [SectionShape],
    wires: Vec<Wire>,
}

/// A distance to check.
struct Pair {
    /// The span of the section.
    span: usize,
    /// Its place in the group's wires, and the other wire's.
    wire: usize,
    other: usize,
    /// The other hangs in a neighbouring span.
    next: bool,
    required: f64,
    kv: Option<f64>,
    /// Axis to axis, with the ice, m.
    before: f64,
}

/// A section to follow.
struct Task<'a> {
    group: &'a Group<'a>,
    section: &'a Section,
    cable: &'a Cable,
    /// Its spans whose distances and heights are asked: their places in the
    /// group's wires.
    spans: Vec<usize>,
    pairs: Vec<Pair>,
    shed: Vec<Shed>,
    /// Seconds one calculation takes, about from, to.
    seconds: [f64; 2],
}

/// One calculation.
struct Job<'a> {
    task: usize,
    shed: &'a Shed,
    seconds: [f64; 2],
}

/// What one calculation gives.
struct Done {
    jump: Jump,
    curved: bool,
    stretched: bool,
}

fn dynamic<'a>(ask: &Ask<'a>) -> impl Iterator<Item = (usize, &'a super::IceSheddingRule)> {
    ask.rules
        .iter()
        .enumerate()
        .filter(|(_, r)| r.method == Method::Dynamic && r.problem().is_none())
}

/// The iced cases of the rules of this method, solved.
fn groups<'a>(ask: &Ask<'a>, notes: &mut Vec<String>) -> Vec<Group<'a>> {
    let mut lines: Vec<(crate::calculation::Calc, Arc<Cow<'a, Line>>)> = Vec::new();
    let mut out = Vec::new();
    for (k, rule) in dynamic(ask) {
        notes.extend(ask.unmeasured(rule));
        for case in ask.iced_cases(rule) {
            let label = crate::calculation::label(&case.name, rule.calculation);
            let Some(iced) = ask.find(&case.name, rule.calculation) else {
                notes.push(super::not_solved(&label));
                continue;
            };
            let bare = match rule.bare_case(case, ask.cases) {
                Ok(b) => b,
                Err(e) => {
                    // (The same for its other cases.)
                    notes.push(super::no_bare_case(&e));
                    break;
                }
            };
            notes.extend(ask.missing(rule, &label, iced));
            let line = match lines.iter().find(|l| l.0 == rule.calculation) {
                Some(l) => l.1.clone(),
                None => {
                    let l = Arc::new(crate::calculation::line_for(ask.line, rule.calculation));
                    lines.push((rule.calculation, l.clone()));
                    l
                }
            };
            out.push(Group {
                rule: k,
                case,
                bare,
                label,
                wires: wires_of(&line, iced, &[]),
                line,
                iced,
            });
        }
    }
    out
}

/// The spans of a section that shed together, one list a calculation: each
/// span alone, then every span; each again with the ice left on the objects,
/// where they carry some. Spans without any ice (a local factor 0) shed none.
fn patterns(section: &Section, cable: &Cable, case: &WeatherCase, spans: usize) -> Vec<Shed> {
    let iced: Vec<usize> = (0..spans)
        .filter(|&s| {
            section.ice_factor(s) > 0.0 && section.case_span(s).is_none_or(|c| c.ice > 0.0)
        })
        .collect();
    let mut out: Vec<Shed> = iced
        .iter()
        .map(|&s| Shed {
            spans: vec![s],
            ..Shed::default()
        })
        .collect();
    if iced.len() > 1 {
        out.push(Shed {
            every: iced.len() == spans,
            spans: iced,
            ..Shed::default()
        });
    }
    let on_objects = |s: &usize| {
        section
            .span_points
            .iter()
            .filter(|p| p.span == *s)
            .filter_map(|p| p.object.as_ref())
            .any(|o| o.forces(case, cable.diameter.si())[0] > o.weight)
    };
    let again: Vec<Shed> = out
        .iter()
        .filter(|p| p.spans.iter().any(on_objects))
        .map(|p| Shed {
            objects_keep_ice: true,
            ..p.clone()
        })
        .collect();
    out.extend(again);
    out
}

/// The sections to follow in `groups`, and the distances to check there.
fn tasks<'a>(ask: &Ask<'a>, groups: &'a [Group<'a>], notes: &mut Vec<String>) -> Vec<Task<'a>> {
    let mut out = Vec::new();
    let mut noted = BTreeSet::new();
    for g in groups {
        let rule = &ask.rules[g.rule];
        let around = Around::of(&g.wires);
        let mut beyond: Vec<f64> = Vec::new();
        let mut seen = BTreeSet::new();
        for section in &g.line.sections {
            // (A valid line has each id once.)
            if !seen.insert(section.id.as_str()) || !ask.asks(rule, section) {
                continue;
            }
            // (Not solved: said, `Ask::failed` or `Ask::missing`.)
            let Some(shape) = g.iced.iter().find(|s| s.section == section.id) else {
                continue;
            };
            let end = |j: usize| section.points.get(j).map_or("", |p| p.structure.as_str());
            let spans: Vec<usize> = g
                .wires
                .iter()
                .enumerate()
                .filter(|(_, w)| w.section == section.id)
                .filter(|(_, w)| {
                    let ends = [end(w.span), end(w.span + 1)];
                    ask.filter.takes_span(&section.id, ends, &g.case.name)
                })
                .map(|(n, _)| n)
                .collect();
            // (Only by an override of the user's.)
            if spans.is_empty() {
                continue;
            }
            let Some(cable) = ask.library.get(&section.cable) else {
                if noted.insert(section.cable.clone()) {
                    notes.push(format!(
                        "{MARK}: wire type {}: not in the library; its wires can come closer than \
                         required: give the library that has it",
                        section.cable
                    ));
                }
                continue;
            };
            let mut pairs = Vec::new();
            for &n in &spans {
                let w = &g.wires[n];
                // (Always some: a span has its two attachments.)
                for (other, next) in around.beside(w).into_iter().flatten() {
                    let o = &g.wires[other];
                    if !(ask.kept(&w.section) || ask.kept(&o.section)) {
                        continue;
                    }
                    // (Always some: a wire solved has both its ends.)
                    let Some(before) = super::polyline_distance(&w.points, &o.points) else {
                        continue;
                    };
                    let kv = rule
                        .pair_voltage
                        .of(w.potential.as_ref(), o.potential.as_ref());
                    match rule.distance.at(kv.unwrap_or(0.0)) {
                        Ok(required) => pairs.push(Pair {
                            span: w.span,
                            wire: n,
                            other,
                            next,
                            required,
                            kv,
                            before: before.0,
                        }),
                        Err(_) => beyond.extend(kv),
                    }
                }
            }
            // (A wire not asked for itself, with none kept beside it.)
            if pairs.is_empty() && !ask.kept(&section.id) {
                continue;
            }
            let shed = patterns(section, cable, g.case, shape.spans.len());
            if shed.is_empty() {
                notes.push(format!(
                    "\"{}\": section {}: no ice on any of its spans in this case, so none jumps",
                    g.label, section.id
                ));
                continue;
            }
            out.push(Task {
                group: g,
                section,
                cable,
                spans,
                pairs,
                shed,
                seconds: seconds(least_pull(shape), cable, shape.spans.len()),
            });
        }
        if let Some(kv) = beyond.iter().copied().reduce(f64::max) {
            notes.push(note(
                &rule.name,
                Why::Other(format!(
                    "\"{}\": {} pair(s) of wires up to {kv:.0} kV, above the last row of its \
                     distance table, have no distance required; they can come closer than such a \
                     voltage needs: give the table a row up to their voltage",
                    g.label,
                    beyond.len()
                )),
            ));
        }
    }
    out
}

/// Seconds a span takes for each time step a swing needs (the speed of a
/// pull along the wire over that of a wave across it): from, to, as measured
/// on the example line and longer ones (one core of 2024). A wire that goes
/// slack takes the longest; a busy machine up to twice as long again
/// (2026-12-28).
const SECONDS: [f64; 2] = [0.004, 0.05];

/// About how long one calculation of a section takes: `spans` spans, the
/// wire pulled by `pull`, N.
fn seconds(pull: f64, cable: &Cable, spans: usize) -> [f64; 2] {
    let steps = (cable.axial_stiffness().si() / pull).sqrt();
    let steps = if steps.is_finite() { steps } else { 0.0 };
    SECONDS.map(|s| s * steps * spans as f64)
}

/// The least pull of a section as solved, N.
fn least_pull(shape: &SectionShape) -> f64 {
    let pulls = shape.spans.iter().map(|s| s.horizontal_tension);
    pulls.filter(|h| *h > 0.0).fold(f64::INFINITY, f64::min)
}

/// About the pull a section was strung with, N: enough to tell how long a
/// calculation takes, for nothing else.
fn strung_pull(section: &Section, cable: &Cable) -> f64 {
    fn of(s: &Stringing, cable: &Cable) -> Option<f64> {
        match s {
            Stringing::Tension {
                horizontal_tension, ..
            } => Some(*horizontal_tension),
            Stringing::CatenaryConstant { constant, .. } => Some(constant * cable.weight().si()),
            Stringing::UnstressedLengths { sagged, .. } => of(sagged.as_deref()?, cable),
            Stringing::Sag { .. } => None,
        }
    }
    of(&section.stringing, cable)
        .filter(|h| *h > 0.0)
        // (A usual share of what the wire breaks at.)
        .unwrap_or_else(|| 0.2 * cable.rated_tensile_strength.si())
}

fn jobs<'a>(tasks: &'a [Task<'a>]) -> Vec<Job<'a>> {
    tasks
        .iter()
        .enumerate()
        .flat_map(|(task, t)| {
            t.shed.iter().map(move |shed| Job {
                task,
                shed,
                seconds: t.seconds,
            })
        })
        .collect()
}

/// What the rules of the dynamic method have to calculate, and about how
/// long it takes, before any of it is begun (none: no such rule, or nothing
/// for it).
pub fn planned(ask: &Ask<'_>) -> Option<Planned> {
    let read = ask.line.reading_wires();
    let ask = &Ask {
        line: &read,
        ..*ask
    };
    let mut notes = Vec::new();
    let groups = groups(ask, &mut notes);
    let tasks = tasks(ask, &groups, &mut notes);
    Planned::of(tasks.iter().map(|t| (t.shed.len(), t.seconds)))
}

/// The same before the line is solved ([`Ask::solved`] is not looked at),
/// from the pull each section was strung with: for whoever sets up a check.
pub fn expected(ask: &Ask<'_>) -> Option<Planned> {
    let read = ask.line.reading_wires();
    let ask = &Ask {
        line: &read,
        ..*ask
    };
    let mut all = Vec::new();
    for (_, rule) in dynamic(ask) {
        let at: BTreeSet<&str> = (ask.line.sections.iter())
            .filter(|s| ask.kept(&s.id))
            .flat_map(|s| s.points.iter().map(|p| p.structure.as_str()))
            .collect();
        for section in &ask.line.sections {
            // (One not kept only beside one that is.)
            let beside = || {
                let mut points = section.points.iter();
                points.any(|p| at.contains(p.structure.as_str()))
            };
            if !ask.asks(rule, section) || !(ask.kept(&section.id) || beside()) {
                continue;
            }
            let Some(cable) = ask.library.get(&section.cable) else {
                continue;
            };
            let spans = section.points.len().saturating_sub(1);
            let each = seconds(strung_pull(section, cable), cable, spans);
            for case in ask.iced_cases(rule) {
                all.push((patterns(section, cable, case, spans).len(), each));
            }
        }
    }
    Planned::of(all.into_iter())
}

/// Another wire at rest.
struct Still<'a> {
    points: &'a [P3],
    /// Around each of its pieces: the lowest and the highest corner.
    boxes: Vec<[P3; 2]>,
}

fn around_piece(a: P3, b: P3) -> [P3; 2] {
    [0, 1].map(|k| {
        let of = if k == 0 { f64::min } else { f64::max };
        [of(a[0], b[0]), of(a[1], b[1]), of(a[2], b[2])]
    })
}

impl<'a> Still<'a> {
    fn of(points: &'a [P3]) -> Self {
        Self {
            points,
            boxes: points
                .windows(2)
                .map(|w| around_piece(w[0], w[1]))
                .collect(),
        }
    }

    /// Its distance from the bar `a`–`b`, with the nearest places.
    fn distance(&self, a: P3, b: P3) -> (f64, [P3; 2]) {
        let [low, high] = around_piece(a, b);
        let mut best = (f64::INFINITY, [a, a]);
        for (w, [from, to]) in self.points.windows(2).zip(&self.boxes) {
            let gap: f64 = (0..3)
                .map(|k| (low[k] - to[k]).max(from[k] - high[k]).max(0.0).powi(2))
                .sum();
            if gap >= best.0 * best.0 {
                continue;
            }
            let (p, q) = closest_between_segments(a, b, w[0], w[1]);
            let d = distance(p, q);
            if d < best.0 {
                best = (d, [p, q]);
            }
        }
        best
    }
}

/// How far the wire of a calculation may start from the check's, m: 1 cm, or
/// 0.1 % of the sag.
fn may_be_off(sag: f64) -> f64 {
    (1e-3 * sag).max(0.01)
}

fn calculate(
    ask: &Ask<'_>,
    task: &Task<'_>,
    shed: &Shed,
    budget: &Budget,
) -> Result<Done, NoResult> {
    let g = task.group;
    let iced = SpanCases::uniform(g.case.clone());
    let after = shed
        .spans
        .iter()
        .fold(iced.clone(), |c, &s| c.with_span(s, g.bare.clone()));
    let options = Options {
        damping: ask.rules[g.rule].damping.clone(),
        objects: if shed.objects_keep_ice {
            ObjectIce::Stays
        } else {
            ObjectIce::Falls
        },
        ..Options::default()
    };
    let prepared: Prepared = prepare(
        &g.line,
        task.section,
        task.cable,
        &iced,
        &after,
        &options,
        budget,
    )?;
    // (Each span has the temperature of the iced case in both.)
    for shape in [&prepared.iced, &prepared.after] {
        let why = crate::implausible::section(&g.line, task.section, ask.library, g.case, shape);
        if let Some(why) = why {
            return Err(NoResult::Refused(format!(
                "section {}: {why}",
                task.section.id
            )));
        }
    }
    for &n in &task.spans {
        let w = &g.wires[n];
        let own = &prepared.iced.spans[w.span];
        let off = if own.points.len() == w.points.len() {
            own.points
                .iter()
                .zip(&w.points)
                .map(|(a, b)| distance(*a, *b))
                .fold(0.0, f64::max)
        } else {
            f64::INFINITY
        };
        if off > may_be_off(own.sag) {
            return Err(NoResult::NotProven(format!(
                "span {}: solved alone the wire with its ice hangs {:.1} cm from where it hangs \
                 with the other sections. Take the simplified method for this section",
                w.span + 1,
                100.0 * off
            )));
        }
    }
    let stills: Vec<Still<'_>> = task
        .pairs
        .iter()
        .map(|p| Still::of(&g.wires[p.other].points))
        .collect();
    let measures: Vec<_> = stills
        .iter()
        .map(|s| move |a: P3, b: P3| s.distance(a, b))
        .collect();
    let beside: Vec<Beside<'_>> = task
        .pairs
        .iter()
        .zip(&measures)
        .map(|(p, distance)| Beside {
            span: p.span,
            distance,
        })
        .collect();
    let jump = jump_beside(&prepared, &options, &beside, budget)?;
    Ok(Done {
        jump,
        curved: prepared.curved,
        stretched: prepared.stretched,
    })
}

/// Tells the thread that asks for the time limit to end, however this one
/// ends.
struct AtEnd<'a>(&'a AtomicBool);

impl Drop for AtEnd<'_> {
    fn drop(&mut self) {
        self.0.store(true, Ordering::Release);
    }
}

/// Makes the calculations, several at once. The time limit and Stop of
/// `budget` hold for all of them together, and inside each.
fn calculate_all(
    ask: &Ask<'_>,
    tasks: &[Task<'_>],
    jobs: &[Job<'_>],
    progress: &Progress,
    budget: &Budget,
) -> Result<Vec<Result<Done, NoResult>>, String> {
    let run = budget.start();
    let token = CancelToken::new();
    let own = Budget::new().cancel_token(token.clone());
    let ended = AtomicBool::new(false);
    let stopped: Mutex<Option<Stop>> = Mutex::new(None);
    let halt = |e: Stop| {
        if let Ok(mut s) = stopped.lock() {
            s.get_or_insert(e);
        }
        token.cancel();
    };
    if let Err(e) = run.check() {
        halt(e);
    }
    progress.begin(jobs);
    let done = std::thread::scope(|s| {
        s.spawn(|| {
            while !ended.load(Ordering::Acquire) {
                if let Err(e) = run.check() {
                    halt(e);
                    break;
                }
                std::thread::sleep(Duration::from_millis(20));
            }
        });
        let _end = AtEnd(&ended);
        ohl_core::parallel::each_part(jobs, |j| {
            let stop = || NoResult::Stopped(Stop::Cancelled { iterations: 0 });
            if token.is_cancelled() {
                return Err(stop());
            }
            let made = calculate(ask, &tasks[j.task], j.shed, &own);
            progress.one(j);
            // (A solve that is stopped says so in its own words.)
            made.map_err(|e| if token.is_cancelled() { stop() } else { e })
        })
    });
    match stopped.into_inner().ok().flatten() {
        Some(e @ Stop::Cancelled { .. }) => Err(format!("ice shedding check stopped: {e}")),
        Some(e) => {
            // The time limit: what is not calculated is named as such.
            Ok(done
                .into_iter()
                .map(|d| match d {
                    Err(NoResult::Stopped(_)) => Err(NoResult::Stopped(e.clone())),
                    d => d,
                })
                .collect())
        }
        None => Ok(done),
    }
}

/// Why a calculation has no result, in words.
fn why(e: &NoResult) -> String {
    match e {
        NoResult::Stopped(Stop::TimeLimit { limit, .. }) => format!(
            "the time limit of {} ran out; check fewer sections or cases at once",
            time_words(limit.as_secs_f64())
        ),
        NoResult::Stopped(s) => s.to_string(),
        NoResult::Refused(m) | NoResult::NotProven(m) => m.clone(),
    }
}

/// Checks the rules of the dynamic method into `report`.
pub(super) fn check(
    ask: &Ask<'_>,
    report: &mut IceSheddingReport,
    progress: &Progress,
    budget: &Budget,
) -> Result<(), String> {
    if dynamic(ask).next().is_none() {
        return Ok(());
    }
    let groups = groups(ask, &mut report.notes);
    let tasks = tasks(ask, &groups, &mut report.notes);
    let jobs = jobs(&tasks);
    let done = calculate_all(ask, &tasks, &jobs, progress, budget)?;
    let mut said = Said::default();
    let mut unchanged = vec![[0, 0]; groups.len()];
    let mut done = done.into_iter();
    for t in &tasks {
        let runs: Vec<_> = t.shed.iter().zip(done.by_ref()).collect();
        let g = t.group;
        let place = groups
            .iter()
            .position(|x| std::ptr::eq(x, g))
            .unwrap_or_default();
        said.hear(t, &runs);
        if runs.iter().all(|r| r.1.is_err()) {
            report.notes.extend(not_calculated(ask, t, &runs));
            report.over_time.push(SectionJump {
                rule: g.rule,
                case: g.case.name.clone(),
                section: t.section.id.clone(),
                calculated: calculated(&runs),
                ..SectionJump::default()
            });
            continue;
        }
        let rows = rows(ask, t, &runs, &mut unchanged[place]);
        for &n in &t.spans {
            let w = &g.wires[n];
            let of_span: Vec<&Row<'_>> = rows.iter().filter(|r| r.row.span == w.span).collect();
            let short = of_span.iter().any(|r| !r.row.passes());
            if short || ask.kept(&w.section) {
                // Near a structure it can be nearest to a wire of the next
                // span, and swing far aside elsewhere: the wires beside it
                // in its own span come first.
                let tightest = (of_span.iter()).min_by(|a, b| {
                    let margin = a.row.margin().total_cmp(&b.row.margin());
                    a.next.cmp(&b.next).then(margin)
                });
                let drawn = of_span.iter().filter(|r| {
                    let first = tightest.is_some_and(|t| std::ptr::eq(*t, **r));
                    first || !r.row.passes()
                });
                report.jumped.push(JumpedSpan {
                    rule: g.rule,
                    case: g.label.clone(),
                    section: w.section.clone(),
                    span: w.span,
                    points: envelope(w.span, &runs),
                    short,
                    nearest: drawn.map(|r| r.comes_nearest()).collect(),
                });
            }
        }
        report.rows.extend(rows.into_iter().map(|r| r.row));
        report.over_time.push(section_jump(t, &runs));
        report.notes.extend(not_calculated(ask, t, &runs));
    }
    for (g, [close, short]) in groups.iter().zip(unchanged) {
        if close > 0 {
            report.notes.push(format!(
                "\"{}\": {close} {NOT_LISTED}: the jump \
                 over time brings them less than 1 mm closer than with the ice{}",
                g.label,
                if short > 0 {
                    format!(
                        "; {short} of them closer than required already then, before any jump: \
                         check them with the clearance checks between wires"
                    )
                } else {
                    String::new()
                }
            ));
        }
    }
    report.notes.extend(said.notes(ask));
    Ok(())
}

type Run<'a> = (&'a Shed, Result<Done, NoResult>);

fn calculated(runs: &[Run<'_>]) -> Vec<Calculated> {
    runs.iter()
        .map(|(shed, r)| {
            let shed = (*shed).clone();
            match r {
                Ok(d) => Calculated {
                    shed,
                    no_result: None,
                    seconds: d.jump.proof.seconds,
                    bars: d.jump.proof.bars,
                    change: d.jump.proof.change,
                    distance_change: d.jump.proof.nearest_change,
                },
                Err(e) => Calculated {
                    shed,
                    no_result: Some(why(e)),
                    ..Calculated::default()
                },
            }
        })
        .collect()
}

/// The notes of what was not calculated: the spans that shed, and why.
fn not_calculated(ask: &Ask<'_>, t: &Task<'_>, runs: &[Run<'_>]) -> Vec<String> {
    let mut reasons: Vec<(String, Vec<String>)> = Vec::new();
    for (shed, r) in runs {
        let Err(e) = r else { continue };
        let e = why(e);
        match reasons.iter_mut().find(|x| x.0 == e) {
            Some(x) => x.1.push(shed.words()),
            None => reasons.push((e, vec![shed.words()])),
        }
    }
    let none = runs.iter().all(|r| r.1.is_err());
    reasons
        .into_iter()
        .map(|(reason, sheds)| {
            // (None at all: nothing is shown of the section.)
            let left = if none {
                "No distance of this section was checked"
            } else {
                "The wire can come closer than shown: the rows hold the worst of the others \
                 only, and no pull is shown"
            };
            note(
                &ask.rules[t.group.rule].name,
                Why::Other(format!(
                    "\"{}\": section {}: the jump over time with {} shedding has no result: \
                     {reason}. {left}",
                    t.group.label,
                    t.section.id,
                    sheds.join(", "),
                )),
            )
        })
        .collect()
}

/// A row of a section.
struct Row<'r> {
    row: IceSheddingRow,
    /// The wire of the span at that moment.
    shape: &'r [P3],
    /// The other wire hangs in a neighbouring span.
    next: bool,
}

impl Row<'_> {
    fn comes_nearest(&self) -> ComesNearest {
        let r = &self.row;
        ComesNearest {
            points: self.shape.to_vec(),
            places: r.points,
            other: r.other.clone(),
            other_span: r.other_span,
            after: r.after,
            required: r.required,
            when: r.over_time.clone().unwrap_or_default(),
        }
    }
}

/// The rows of a section: for each distance the worst calculation.
fn rows<'r>(
    ask: &Ask<'_>,
    t: &Task<'_>,
    runs: &'r [Run<'_>],
    unchanged: &mut [usize; 2],
) -> Vec<Row<'r>> {
    let g = t.group;
    let bare_radius = t.cable.diameter.si() / 2.0;
    let mut out = Vec::new();
    for (k, p) in t.pairs.iter().enumerate() {
        let (w, o) = (&g.wires[p.wire], &g.wires[p.other]);
        // A span that sheds is bare; one that does not keeps its ice.
        let bare = Wire {
            surface_radius: bare_radius,
            ..w.clone()
        };
        let mut worst: Option<(f64, f64, &Shed, &Jump)> = None;
        for (shed, r) in runs {
            let Ok(d) = r else { continue };
            let own = if shed.spans.contains(&p.span) {
                bare.outer_radius()
            } else {
                w.outer_radius()
            };
            let axes = d.jump.nearest[k].distance;
            let after = (axes - own - o.outer_radius()).max(0.0);
            if worst.as_ref().is_none_or(|x| after < x.0) {
                worst = Some((after, axes, shed, &d.jump));
            }
        }
        let Some((after, axes, shed, jump)) = worst else {
            continue;
        };
        let nearest = &jump.nearest[k];
        let span = &jump.spans[p.span];
        let row = IceSheddingRow {
            rule: g.rule,
            case: g.case.name.clone(),
            bare: g.bare.name.clone(),
            calculation: ask.rules[g.rule].calculation,
            section: w.section.clone(),
            span: w.span,
            other: o.section.clone(),
            other_span: o.span,
            rise: span.rise_at_rest,
            jump: span.rise,
            before: (p.before - w.outer_radius() - o.outer_radius()).max(0.0),
            after,
            required: p.required,
            kv: p.kv,
            at: along_plan(&w.points, nearest.places[0]),
            points: nearest.places,
            over_time: Some(When {
                shed: shed.clone(),
                time: nearest.time,
            }),
        };
        if p.next && axes >= p.before - NEXT_CLOSER {
            unchanged[0] += 1;
            unchanged[1] += usize::from(!row.passes());
            continue;
        }
        out.push(Row {
            row,
            shape: &nearest.shape,
            next: p.next,
        });
    }
    out
}

/// The fraction of a span in plan where `at` is.
fn along_plan(points: &[P3], at: P3) -> f64 {
    let (f, l) = (points[0], points[points.len() - 1]);
    let d = [l[0] - f[0], l[1] - f[1]];
    let long = d[0] * d[0] + d[1] * d[1];
    if long > 0.0 {
        (((at[0] - f[0]) * d[0] + (at[1] - f[1]) * d[1]) / long).clamp(0.0, 1.0)
    } else {
        0.0
    }
}

/// Places along a span of the envelope drawn.
const DRAWN: usize = 64;

/// The greatest height of each place of a span in any calculation, over the
/// place it had with the ice.
fn envelope(span: usize, runs: &[Run<'_>]) -> Vec<P3> {
    let mut out: Vec<P3> = Vec::new();
    for (_, r) in runs {
        let Ok(d) = r else { continue };
        let s = &d.jump.spans[span];
        let last = s.iced.len() - 1;
        for k in 0..=DRAWN {
            let x = k as f64 / DRAWN as f64 * last as f64;
            let i = (x.floor() as usize).min(last - 1);
            let u = x - i as f64;
            let between = |a: f64, b: f64| a + u * (b - a);
            let z = between(s.highest[i].0, s.highest[i + 1].0);
            match out.get_mut(k) {
                Some(p) => p[2] = p[2].max(z),
                None => out.push([
                    between(s.iced[i][0], s.iced[i + 1][0]),
                    between(s.iced[i][1], s.iced[i + 1][1]),
                    z,
                ]),
            }
        }
    }
    out
}

/// The heights and pulls of a section: the worst of its calculations.
fn section_jump(t: &Task<'_>, runs: &[Run<'_>]) -> SectionJump {
    let mut spans: Vec<SpanMost> = Vec::new();
    let mut strings: Vec<StringMost> = Vec::new();
    let made: Vec<(&Shed, &Jump)> = runs
        .iter()
        .filter_map(|(s, r)| r.as_ref().ok().map(|d| (*s, &d.jump)))
        .collect();
    // A pull not proven in one of them can be the largest.
    let proven = made.len() == runs.len()
        && made
            .iter()
            .all(|(_, j)| j.spans.iter().all(|s| s.pull.is_some()));
    for (shed, j) in made {
        for (k, s) in j.spans.iter().enumerate() {
            if spans.len() == k {
                spans.push(SpanMost {
                    span: k,
                    pull_iced: s.pull_iced,
                    pull: proven.then(Most::default),
                    ..SpanMost::default()
                });
            }
            let m = &mut spans[k];
            m.rise.take(s.rise, shed, s.rise_time);
            for (aside, time) in &s.sideways {
                m.sideways.take(*aside, shed, *time);
            }
            if let (Some(m), Some((pull, time))) = (&mut m.pull, s.pull) {
                m.take(pull, shed, time);
            }
        }
        for (k, s) in j.strings.iter().enumerate() {
            if strings.len() == k {
                strings.push(StringMost {
                    structure: s.structure.clone(),
                    label: s.label.clone(),
                    dead_end: s.dead_end,
                    iced: s.iced,
                    pull: proven.then(Most::default),
                    force: None,
                });
            }
            let m = &mut strings[k];
            if let (Some(most), Some(peak)) = (&mut m.pull, s.most)
                && peak.pull > most.value
            {
                most.take(peak.pull, shed, peak.time);
                m.force = Some(peak.force);
            }
        }
    }
    let asked: BTreeSet<usize> = t.spans.iter().map(|&n| t.group.wires[n].span).collect();
    spans.retain(|s| asked.contains(&s.span));
    SectionJump {
        rule: t.group.rule,
        case: t.group.case.name.clone(),
        section: t.section.id.clone(),
        spans,
        strings,
        calculated: calculated(runs),
    }
}

/// What the calculations say of themselves, gathered over all of them.
#[derive(Default)]
struct Said {
    /// Jumps with a result.
    made: usize,
    /// Rules, by index, with a jump calculated.
    rules: BTreeSet<usize>,
    bundles: bool,
    curved: BTreeSet<String>,
    stretched: BTreeSet<String>,
    slack: BTreeSet<String>,
    no_pulls: BTreeSet<String>,
    /// Several spans at once, followed for a short time only.
    short_all: BTreeSet<String>,
    /// One span, for the shortest time only.
    short_one: BTreeSet<String>,
    /// The heights, the pulls still grew late: the largest shares. Not of
    /// the short times above, said apart.
    late: [(f64, BTreeSet<String>); 2],
    /// The largest last changes: of a height (a share), of a distance (m).
    change: f64,
    distance_change: f64,
}

impl Said {
    fn hear(&mut self, t: &Task<'_>, runs: &[Run<'_>]) {
        use ohl_ice_drop::follow::{PERIODS, SAME};
        let id = t.section.id.clone();
        for (shed, r) in runs {
            let Ok(d) = r else { continue };
            let (j, p) = (&d.jump, &d.jump.proof);
            self.made += 1;
            self.rules.insert(t.group.rule);
            self.bundles |= t.section.bundle > 1;
            let put = |to: &mut BTreeSet<String>, is: bool| {
                if is {
                    to.insert(id.clone());
                }
            };
            put(&mut self.curved, d.curved);
            put(&mut self.stretched, d.stretched);
            put(&mut self.slack, j.spans.iter().any(|s| s.slack));
            put(&mut self.no_pulls, j.spans.iter().any(|s| s.pull.is_none()));
            let several = shed.spans.len() > 1;
            let short_all = several && p.periods < PERIODS[PERIODS.len() - 1];
            let short_one = !several && p.periods <= PERIODS[0];
            put(&mut self.short_all, short_all);
            put(&mut self.short_one, short_one);
            for (late, grew) in self.late.iter_mut().zip([p.late, p.late_pull]) {
                if grew > SAME && !short_all && !short_one {
                    put(&mut late.1, true);
                    late.0 = late.0.max(grew);
                }
            }
            self.change = self.change.max(p.change);
            self.distance_change = self.distance_change.max(p.nearest_change);
        }
    }

    fn notes(&self, ask: &Ask<'_>) -> Vec<String> {
        if self.made == 0 {
            return Vec::new();
        }
        let [rigid, _, gusts, strikes, hangs] = ohl_ice_drop::LEFT_OUT;
        let mut out = vec![
            "Followed over time: each span of a section shedding alone, and every span at once. \
             Each distance, height and pull is the worst of them, with the spans that shed."
                .to_owned(),
            rigid.into(),
            "NOT ON THE SAFE SIDE: all the ice of a span falls at the same moment. Left out: ice \
             that falls in pieces, runs off along the span, or falls from some spans of a section \
             and not from others sets other swings going, and one place can come higher. To be \
             safe: a margin on the distance."
                .into(),
            "NOT ON THE SAFE SIDE: one wire moves at a time, the others hang at rest with their \
             ice (for a wire above, that is on the safe side). Left out: a wire below that sheds \
             at the same moment jumps towards the one that moves. To be safe: a margin on the \
             distance."
                .into(),
            gusts.into(),
            strikes.into(),
            hangs.into(),
        ];
        if self.bundles {
            out.push(
                "The wires of a bundle move as one; the radius of the bundle is taken off every \
                 distance."
                    .into(),
            );
        }
        for (_, rule) in dynamic(ask).filter(|(k, _)| self.rules.contains(k)) {
            out.push(match &rule.damping {
                None => format!(
                    "\"{}\": no damping: air and strands that rub would take some of the swing \
                     away. Conservative.",
                    rule.name
                ),
                Some(d) => format!(
                    "\"{}\": damping of your own: {} % of the critical one at the slowest swing \
                     ({}). It lowers the jump: the result is as good as this value.",
                    rule.name,
                    percent(d.share),
                    d.source.trim()
                ),
            });
        }
        if !self.stretched.is_empty() {
            out.push(format!(
                "The ice pulls the wires of {} past what they have carried before: they keep a \
                 longer length after the drop.",
                super::names(&self.stretched)
            ));
        }
        if !self.no_pulls.is_empty() {
            out.push(format!(
                "No pulls are shown for {}: the jerks of a wire that was slack still changed them \
                 with a finer division of the wire. The heights and distances are proven.",
                super::names(&self.no_pulls)
            ));
        }
        let with_pulls = |of: &BTreeSet<String>| -> BTreeSet<String> {
            of.difference(&self.no_pulls).cloned().collect()
        };
        let slack = with_pulls(&self.slack);
        if !slack.is_empty() {
            out.push(format!(
                "NOT ON THE SAFE SIDE for the pulls of {}: the wire goes slack for a moment, then \
                 tightens with a jerk. The pulls are means over {} s. Left out: the peak of a \
                 shorter jerk. To be safe: a margin on these pulls.",
                super::names(&slack),
                ohl_ice_drop::follow::PULLS_OVER
            ));
        }
        let curved = with_pulls(&self.curved);
        if !curved.is_empty() {
            out.push(format!(
                "NOT ON THE SAFE SIDE for the pulls of {}: a pull above the one with the ice \
                 stretches the wire up its curve, as the first such ice does. Left out: a wire \
                 that has carried more before is stiffer, and pulled up to 12 % harder in our \
                 trials. To be safe: a margin of 12 % on these pulls.",
                super::names(&curved)
            ));
        }
        if !self.short_one.is_empty() {
            out.push(format!(
                "NOT ON THE SAFE SIDE: in {} a span shedding alone was followed for {} times the \
                 slowest swing only: a longer time did not prove itself. Left out: a later swing \
                 that comes higher (by up to 6 % in our trials). To be safe: a margin of 10 % of \
                 the jump on the distance.",
                super::names(&self.short_one),
                ohl_ice_drop::follow::PERIODS[0]
            ));
        }
        if !self.short_all.is_empty() {
            out.push(format!(
                "NOT ON THE SAFE SIDE: in {} every span shedding was followed for a short time \
                 only. Left out: without damping the swings pass from one span to another later \
                 on, and one can come higher; no calculation follows that for long. Each span \
                 shedding alone is calculated too, but stands for it only where the spans are \
                 equal: in our trials with unequal spans, 11 of 30 came higher with every span \
                 shedding. To be safe: a margin on the distance.",
                super::names(&self.short_all)
            ));
        }
        let [heights, pulls] = &self.late;
        let late = |of: &BTreeSet<String>, what: &str, share: f64| {
            format!(
                "NOT ON THE SAFE SIDE: in {} the {what} still grew in the second half of the time \
                 followed, by up to {:.0} % of the largest one. Without damping the swings can \
                 meet still better later; damping takes them away in a real line. To be safe: a \
                 margin of the same size.",
                super::names(of),
                (100.0 * share).ceil()
            )
        };
        if !heights.1.is_empty() {
            out.push(late(&heights.1, "height", heights.0));
        }
        let shown = with_pulls(&pulls.1);
        if !shown.is_empty() {
            out.push(late(&shown, "largest pull", pulls.0));
        }
        out.push(format!(
            "The heights hold what a division of the wire twice as fine still changed (up to \
             {:.1} %), and the distances are less what it changed (up to {:.2} m) and less what \
             the wire can move between two looks. How far aside a span comes is shown as \
             calculated, for information.",
            100.0 * self.change,
            self.distance_change
        ));
        out
    }
}

/// A share in percent, without the last digits of the division.
pub fn percent(share: f64) -> f64 {
    (share * 1e11).round() / 1e9
}

#[cfg(test)]
mod tests;
