// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! What a result leaves open, gathered so that a person can read it: **each
//! different thing once**, with the feet and the load cases it touches, and
//! three kinds apart (decided 2026-12-24):
//!
//! 1. [`Open::gaps`]: what keeps the foundation from passing, each with what
//!    to do about it ([`Lack::todo`]);
//! 2. [`Open::here`]: what is NOT ON THE SAFE SIDE because of how this
//!    foundation, its ground, its loads or this check are;
//! 3. [`Open::method`]: what the methods leave out whatever they calculate,
//!    the same for every foundation.
//!
//! It only orders what is said: how a check came out
//! ([`crate::check::Outcome`]) is not from here, and nothing passes by it.

use std::collections::{BTreeSet, HashMap};

use ohl_foundation_calc::hold::FACE;
use ohl_foundation_calc::result::{MethodResult, NOT_COMPLETE, Results, Side};
use ohl_foundation_calc::{ON_FIRM_FEET, SAME_FOOTINGS, slope};
use ohl_foundation_model::loads::{CaseLoads, SupportLoads};
use serde::{Deserialize, Serialize, Serializer};

use crate::RIGID;
use crate::check::{Checked, Judged, Outcome, UNSAFE};

/// Over what keeps a foundation from passing.
pub const SETTLE: &str = "To settle, no pass before";
/// Over what is not on the safe side because of what is calculated.
pub const HERE: &str = "NOT ON THE SAFE SIDE here";
/// Over what the methods leave out whatever they calculate.
pub const METHOD: &str = "NOT ON THE SAFE SIDE with these methods, whatever is calculated";

/// What kind of thing keeps a foundation from passing; the first weigh most.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Lack {
    /// A load above what a method gives, that the code does not count.
    Above,
    /// Loads that are not all there: with them everything else can differ.
    Incomplete,
    /// A load case the structure has no result for.
    Unsolved,
    /// A clause that could not be judged.
    Clause,
    /// A method without an answer for a load.
    NoAnswer,
    /// Something the code asks for that is not there.
    Asked,
    /// A value of the foundation or the ground a method needs.
    Missing,
    /// A part, a foot or a piece of ground the code gives no verdict on.
    NoVerdict,
    /// The ground, not confirmed for the structure.
    Unconfirmed,
    /// Nothing more could be judged.
    Broken,
}

impl Lack {
    /// What to do about it.
    pub fn todo(self) -> &'static str {
        match self {
            Self::Above => {
                "make the foundation hold it, or show by hand that this way to fail does not count"
            }
            Self::Clause => "give what its words ask for, or show the clause by hand",
            Self::NoAnswer => "show it another way: by hand, by a test, or with another foundation",
            Self::Asked => {
                "make the load case in OHL-Structure (Load cases from a design code), or give the \
                 value it names"
            }
            Self::Missing => "give the values it names, of the foundation or of the ground",
            Self::Incomplete => {
                "give the missing loads in OHL-Structure, then run again (without them the forces \
                 are too low)"
            }
            Self::Unsolved => "look at this load case in OHL-Structure",
            Self::NoVerdict => "show it by hand, or by a design code that judges it",
            Self::Unconfirmed => {
                "look whether this ground is the one under the structure, then confirm it"
            }
            Self::Broken => "read why, and pick another design code if this one is not for it",
        }
    }
}

/// Something a check could not judge.
#[derive(Debug, Clone, PartialEq)]
pub struct NotJudged {
    /// In full, with where and when; files have this.
    pub words: String,
    /// Which kind.
    pub lack: Lack,
    /// The same without where and when: alike for every foot and load case.
    pub what: String,
    /// The foot (none: not of one).
    pub foot: Option<String>,
    /// The load case.
    pub case: Option<String>,
    /// How far the load is above, demand over resistance.
    pub ratio: Option<f64>,
}

impl NotJudged {
    /// `words`, of no foot and no load case.
    pub fn new(lack: Lack, words: String) -> Self {
        Self {
            what: words.clone(),
            words,
            lack,
            foot: None,
            case: None,
            ratio: None,
        }
    }

    /// `what` it is wherever it is said.
    pub fn alike(self, what: String) -> Self {
        Self { what, ..self }
    }

    /// Of foot `foot` in load case `case`.
    pub fn at(self, foot: Option<&str>, case: Option<&str>) -> Self {
        Self {
            foot: foot.map(str::to_owned),
            case: case.map(str::to_owned),
            ..self
        }
    }
}

impl std::fmt::Display for NotJudged {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.words)
    }
}

impl std::ops::Deref for NotJudged {
    type Target = str;

    fn deref(&self) -> &str {
        &self.words
    }
}

impl Serialize for NotJudged {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(&self.words)
    }
}

/// One thing said, once.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Point {
    /// What, without where and when.
    pub text: String,
    /// The methods it is said by.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub methods: Vec<String>,
    /// The same with another reason of the kind.
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub more: BTreeSet<String>,
    /// What keeps it from passing (none: it does not).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lack: Option<Lack>,
    /// The feet it is said of.
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub feet: BTreeSet<String>,
    /// The load cases.
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub cases: BTreeSet<String>,
    /// The largest demand over resistance among them.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ratio: Option<f64>,
    /// The members, joints and points of the structure it is said of.
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub parts: BTreeSet<String>,
    /// It is said with other numbers too.
    #[serde(default)]
    pub others: bool,
    /// What it is told apart by.
    key: String,
}

/// What a result leaves open.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Open {
    /// What keeps it from passing, what weighs most first.
    pub gaps: Vec<Point>,
    /// NOT ON THE SAFE SIDE because of what this foundation is.
    pub here: Vec<Point>,
    /// What the methods leave out whatever they calculate.
    pub method: Vec<Point>,
    /// All feet and all load cases there are.
    pub of: [usize; 2],
}

/// How a row of the load table says what it is of.
const PARTS: [&str; 3] = ["member ", "joint ", "point "];

/// `text` cut after `n` letters, with "…".
pub fn clipped(text: &str, n: usize) -> String {
    let one = text.lines().next().unwrap_or_default();
    if one.chars().count() <= n {
        one.to_owned()
    } else {
        one.chars().take(n - 1).collect::<String>() + "\u{2026}"
    }
}

/// "foot A", "feet A, C", "all 4 feet"; `names`: each of them, whatever their
/// number.
fn some(set: &BTreeSet<String>, of: usize, [one, many]: [&str; 2], names: bool) -> Option<String> {
    // (A load case's name can have commas in it.)
    let mark = if one == "foot" { "" } else { "\"" };
    let all: Vec<String> = set.iter().map(|s| format!("{mark}{s}{mark}")).collect();
    match all.len() {
        0 => None,
        1 if of == 1 && one == "foot" => None,
        1 => Some(format!("{one} {}", all[0])),
        2 if of == 2 => Some(format!("both {many}")),
        n if n >= of => Some(format!("all {n} {many}")),
        n if n <= 3 || names => Some(format!("{many} {}", all.join(", "))),
        n => Some(format!("{n} of {of} {many}")),
    }
}

impl Open {
    /// Where and when `p` is said, in words: "feet A, C; 3 of 12 load cases"
    /// (empty: of the whole). `names`: each load case by its name.
    pub fn at(&self, p: &Point, names: bool) -> String {
        let cases = some(&p.cases, self.of[1], ["load case", "load cases"], names);
        [some(&p.feet, self.of[0], ["foot", "feet"], true), cases]
            .into_iter()
            .flatten()
            .collect::<Vec<_>>()
            .join("; ")
    }

    /// `p` in one line, with where; `names` as in [`Open::at`].
    pub fn line(&self, p: &Point, names: bool) -> String {
        let few = |all: &[&str], n: usize, between: &str| {
            let first = all[..all.len().min(n)].join(between);
            match all.len().saturating_sub(n) {
                0 => first,
                more => format!("{first} and {more} more"),
            }
        };
        let mut out = String::new();
        if !p.methods.is_empty() {
            let all: Vec<&str> = p.methods.iter().map(String::as_str).collect();
            out = few(&all, if names { usize::MAX } else { 2 }, "; ") + ": ";
        }
        out += &p.text;
        if !p.more.is_empty() {
            let all: Vec<&str> = p.more.iter().map(String::as_str).collect();
            out += &match names {
                true => format!("; {}", few(&all, 5, "; ")),
                false => format!("; and {} more like it", all.len()),
            };
        }
        if let Some(r) = p.ratio {
            if r.is_finite() {
                let most = if p.others { "at most " } else { "" };
                out += &format!("; demand over what it holds: {most}{r:.2}");
            }
        } else if p.others {
            out += " (elsewhere with other numbers)";
        }
        if !p.parts.is_empty() {
            let all: Vec<&str> = p.parts.iter().map(String::as_str).collect();
            out += &format!(" ({})", few(&all, 3, ", "));
        }
        match self.at(p, names) {
            at if at.is_empty() => out,
            at => format!("{out} [{at}]"),
        }
    }

    /// The same of what is to settle, with what to do about it.
    pub fn to_settle(&self, p: &Point, names: bool) -> String {
        match p.lack {
            Some(l) => format!("{}. What to do: {}", self.line(p, names), l.todo()),
            None => self.line(p, names),
        }
    }

    /// The three kinds with something in them, each under its heading, in
    /// lines; `names` as in [`Open::at`].
    pub fn lists(&self, names: bool) -> Vec<(&'static str, Vec<String>)> {
        [
            (SETTLE, &self.gaps),
            (HERE, &self.here),
            (METHOD, &self.method),
        ]
        .into_iter()
        .filter(|(_, all)| !all.is_empty())
        .map(|(title, all)| {
            let lines = all.iter().map(|p| self.to_settle(p, names)).collect();
            (title, lines)
        })
        .collect()
    }

    /// What is said, without where in the structure and when: enough to say it
    /// of many structures ([`across`]).
    pub fn bare(&self) -> Self {
        let bare = |all: &[Point]| all.iter().map(Point::bare).collect();
        Self {
            gaps: bare(&self.gaps),
            here: bare(&self.here),
            method: bare(&self.method),
            of: [0, 0],
        }
    }

    /// Nothing at all.
    pub fn is_empty(&self) -> bool {
        self.gaps.is_empty() && self.here.is_empty() && self.method.is_empty()
    }

    /// The ground nobody confirmed for the structure: one more thing to
    /// settle. (How a check came out does not count it.)
    pub fn unconfirmed(&mut self, ground: &str) {
        let text = format!("the ground {ground} is not confirmed for this structure");
        self.gaps.push(Point::of(text, Some(Lack::Unconfirmed)));
        self.sort();
    }

    fn sort(&mut self) {
        // (By how much they weigh, then by how much they touch.)
        let touches = |p: &Point| p.feet.len().max(1) * p.cases.len().max(1);
        self.gaps
            .sort_by_key(|p| (p.lack, std::cmp::Reverse(touches(p))));
    }
}

/// What several structures leave open, each different thing once with the
/// structures (by number) it is said of: what weighs most first, then what
/// touches the most of them.
///
/// Expected cost: linear in `all`.
pub fn across<'a>(
    all: impl IntoIterator<Item = (usize, &'a Point)>,
) -> Vec<(Point, BTreeSet<usize>)> {
    let mut out: Vec<(Point, BTreeSet<usize>)> = Vec::new();
    let mut at: HashMap<(Option<Lack>, &str), usize> = HashMap::new();
    for (k, p) in all {
        let n = *at.entry((p.lack, &p.key)).or_insert_with(|| {
            out.push((p.bare(), BTreeSet::new()));
            out.len() - 1
        });
        let (one, of) = &mut out[n];
        one.others |= p.others || p.text != one.text || p.ratio != one.ratio;
        one.ratio = larger(one.ratio, p.ratio);
        one.more.extend(p.more.iter().cloned());
        p.methods.iter().for_each(|m| one.by(m));
        of.insert(k);
    }
    out.sort_by_key(|(p, of)| (p.lack, std::cmp::Reverse(of.len())));
    out
}

impl Point {
    fn bare(&self) -> Self {
        Self {
            feet: BTreeSet::new(),
            cases: BTreeSet::new(),
            parts: BTreeSet::new(),
            // (Files have no number without an end.)
            ratio: self.ratio.filter(|r| r.is_finite()),
            ..self.clone()
        }
    }

    /// It is said by `method` too.
    fn by(&mut self, method: &str) {
        if !self.methods.iter().any(|m| m == method) {
            self.methods.push(method.to_owned());
        }
    }

    fn of(text: String, lack: Option<Lack>) -> Self {
        Self {
            key: text.clone(),
            text,
            methods: Vec::new(),
            more: BTreeSet::new(),
            lack,
            feet: BTreeSet::new(),
            cases: BTreeSet::new(),
            parts: BTreeSet::new(),
            ratio: None,
            others: false,
        }
    }
}

/// Puts `text` among `all`, of `foot` in `case`. `numbers`: it is the same
/// thing with other numbers (never so for what names a clause: that is a
/// number too).
fn say(
    all: &mut Vec<Point>,
    lack: Option<Lack>,
    text: &str,
    numbers: bool,
    foot: Option<&str>,
    case: Option<&str>,
) -> usize {
    let key: String = match numbers {
        true => text.chars().filter(|c| !c.is_ascii_digit()).collect(),
        false => text.to_owned(),
    };
    let k = match all.iter().position(|p| p.key == key && p.lack == lack) {
        Some(k) => k,
        None => {
            all.push(Point {
                key,
                ..Point::of(text.to_owned(), lack)
            });
            all.len() - 1
        }
    };
    let p = &mut all[k];
    p.others |= p.text != text;
    p.feet.extend(foot.map(str::to_owned));
    p.cases.extend(case.map(str::to_owned));
    k
}

fn mark(text: &str) -> String {
    match text.contains(UNSAFE) {
        true => text.to_owned(),
        false => format!("{UNSAFE}: {text}"),
    }
}

/// The methods of `r` with their foot.
fn methods(r: &Results) -> impl Iterator<Item = (Option<&str>, &MethodResult)> {
    let of_feet = (r.feet.iter()).flat_map(|f| f.methods.iter().map(|m| (Some(&*f.foot), m)));
    let together = (r.whole.iter().chain(&r.movement).chain(&r.frame)).map(|m| (None, m));
    let inside = (r.inside.iter()).flat_map(|f| f.methods.iter().map(|m| (Some(&*f.foot), m)));
    of_feet.chain(together).chain(inside)
}

/// What `r` says is NOT ON THE SAFE SIDE.
fn marked(r: &Results, out: &mut Open) {
    let of_slope = r.slope.iter().flat_map(|s| &s.notes);
    for n in r.notes.iter().chain(&r.not_calculated).chain(of_slope) {
        // (Of the loads: said by them.)
        if n == ON_FIRM_FEET && out.method.iter().any(|p| p.text == RIGID) {
            continue;
        }
        if n.contains(UNSAFE) {
            // (A check's results say what its loads do too: once, of the method.)
            let all = match n == ON_FIRM_FEET || n == RIGID {
                true => &mut out.method,
                false => &mut out.here,
            };
            say(all, None, n, false, None, None);
        }
    }
    for (foot, m) in methods(r) {
        for c in &m.cases {
            // (Loads that are missing are something to settle.)
            let own = |n: &&String| n.contains(UNSAFE) && !n.starts_with(NOT_COMPLETE);
            for n in c.notes.iter().filter(own) {
                let k = say(&mut out.here, None, n, true, foot, Some(&c.title));
                out.here[k].by(m.title);
            }
        }
    }
}

/// What the methods of all `results` take for granted that is not on the safe
/// side: what several leave out alike stands once, with all of them.
fn assumed(results: &[&Results], out: &mut Open) {
    struct Shared<'a> {
        text: &'a str,
        of: Vec<&'static str>,
        here: bool,
        feet: BTreeSet<&'a str>,
    }
    let mut shared: Vec<Shared> = Vec::new();
    for (foot, m) in results.iter().flat_map(|r| methods(r)) {
        for a in m.assumptions.iter().filter(|a| a.side == Side::NotSafe) {
            let k = (shared.iter().position(|s| s.text == a.text)).unwrap_or_else(|| {
                shared.push(Shared {
                    text: &a.text,
                    of: Vec::new(),
                    here: a.here,
                    feet: BTreeSet::new(),
                });
                shared.len() - 1
            });
            let s = &mut shared[k];
            if !s.of.contains(&m.title) {
                s.of.push(m.title);
            }
            s.feet.extend(foot);
        }
    }
    for s in shared {
        let to = if s.here {
            &mut out.here
        } else {
            &mut out.method
        };
        let k = say(to, None, &mark(s.text), s.here, None, None);
        s.of.iter().for_each(|m| to[k].by(m));
        // (What holds for a method holds under every foot.)
        if s.here {
            to[k].feet.extend(s.feet.into_iter().map(str::to_owned));
        }
    }
}

/// The verdicts that could not be given: one text for all places and load
/// cases it is said of.
fn clauses(verdicts: &[Judged], out: &mut Open) {
    for v in verdicts.iter().filter(|v| v.kept.is_none()) {
        let words = v.words.trim();
        let words = match &v.case {
            Some(c) => words.replace(&format!("\"{c}\""), "the load case"),
            None => words.to_owned(),
        };
        let head = format!("{} {}", v.clause, v.title);
        // (The clause's own numbers tell it from another one.)
        let key: String = words.chars().filter(|c| !c.is_ascii_digit()).collect();
        let key = format!("{head}: {key}");
        let foot = v.place.strip_prefix("foot ");
        let all = &mut out.gaps;
        let k = match all.iter().position(|p| p.key == key) {
            Some(k) => k,
            None => {
                let text = match words.is_empty() {
                    true => format!("{head}: not judged, and no word why"),
                    false => format!("{head}: {words}"),
                };
                all.push(Point {
                    key,
                    ..Point::of(text, Some(Lack::Clause))
                });
                all.len() - 1
            }
        };
        let p = &mut all[k];
        p.others |= !p.text.ends_with(&words);
        p.feet.extend(foot.map(str::to_owned));
        p.cases.extend(v.case.clone());
    }
}

/// The loads missing in `c`: one thing for each kind of reason (a library that
/// is not there says so of every member), with the parts it is said of.
fn incomplete(c: &CaseLoads, gaps: &mut Vec<Point>) {
    let split = |i: &String| {
        let (part, why) = i.split_once(": ")?;
        let part = (PARTS.iter().any(|p| part.starts_with(p))).then(|| part.trim().to_owned())?;
        Some((part, why.to_owned()))
    };
    let of_parts = c.incomplete.iter().any(|i| split(i).is_some());
    for i in &c.incomplete {
        // (The solve counts the rows that are named one by one.)
        if of_parts && i.starts_with("NOT ALL CHECKED") {
            continue;
        }
        let (part, why) = split(i).map_or((None, i.clone()), |(p, w)| (Some(p), w));
        let kind = why.split(": ").next().unwrap_or(&why);
        let key = format!("loads: {kind}");
        let k = match gaps.iter().position(|p| p.key == key) {
            Some(k) => k,
            None => {
                let text = format!("loads are missing: {why}");
                gaps.push(Point {
                    key,
                    ..Point::of(text, Some(Lack::Incomplete))
                });
                gaps.len() - 1
            }
        };
        let p = &mut gaps[k];
        if !p.text.ends_with(&why) {
            p.more.insert(why);
        }
        p.cases.insert(c.title());
        p.parts.extend(part.filter(|p| p.contains(' ')));
    }
}

/// What came of `results` under `loads`, checked by a norm or not, leaves
/// open.
///
/// `results`: the calculation without a factor (none: only what `checked`
/// says).
pub fn open(results: Option<&Results>, loads: &SupportLoads, checked: Option<&Checked>) -> Open {
    let mut out = Open {
        of: [loads.feet.len(), loads.cases.len()],
        ..Open::default()
    };
    if let Some(c) = checked {
        for n in &c.not_judged {
            let (foot, case) = (n.foot.as_deref(), n.case.as_deref());
            // (Why a method has no answer is said with the numbers of the case.)
            let numbers = n.lack == Lack::NoAnswer;
            let k = say(&mut out.gaps, Some(n.lack), &n.what, numbers, foot, case);
            let p = &mut out.gaps[k];
            p.others |= p.ratio.is_some() && n.ratio.is_some() && p.ratio != n.ratio;
            p.ratio = larger(p.ratio, n.ratio);
        }
        clauses(&c.verdicts, &mut out);
        if out.gaps.is_empty() && c.outcome == Outcome::NotJudged {
            let text = "the design code gives no verdict at all".to_owned();
            out.gaps.push(Point::of(text, Some(Lack::NoVerdict)));
        }
    } else if let Some(results) = results {
        // (Tests to compare with are nothing that has to be shown.)
        for (foot, m) in methods(results).filter(|(_, m)| !m.missing.is_empty() && m.id != FACE) {
            let text = format!("{}: not calculated: {}", m.title, m.missing.join("; "));
            let cut_short =
                (results.slope.as_ref()).is_some_and(|s| m.id == slope::ID && s.missing.is_empty());
            let lack = if cut_short {
                Lack::NoAnswer
            } else {
                Lack::Missing
            };
            say(&mut out.gaps, Some(lack), &text, false, foot, None);
        }
        // (What is marked is said with its kind.)
        let gap = |n: &&String| *n != SAME_FOOTINGS && !n.contains(UNSAFE);
        for n in results.not_calculated.iter().filter(gap) {
            say(&mut out.gaps, Some(Lack::Missing), n, false, None, None);
        }
        for f in &results.feet {
            for (k, c) in loads.cases.iter().enumerate() {
                for title in f.open_beside(k) {
                    let text = format!("{title}: no answer");
                    let (foot, case) = (Some(&*f.foot), c.title());
                    let all = &mut out.gaps;
                    say(all, Some(Lack::NoAnswer), &text, false, foot, Some(&case));
                }
            }
        }
        // (A check lists them itself.)
        for f in &loads.failed {
            let all = &mut out.gaps;
            let lack = Some(Lack::Unsolved);
            say(all, lack, &f.why, false, None, Some(&f.case));
        }
    }
    for c in &loads.cases {
        incomplete(c, &mut out.gaps);
    }
    // What stands before its own numbers first; what a code says of itself
    // whatever it checks last.
    for n in loads.notes.iter().filter(|n| n.contains(UNSAFE)) {
        let all = match n == RIGID {
            true => &mut out.method,
            false => &mut out.here,
        };
        say(all, None, n, false, None, None);
    }
    for c in &loads.cases {
        for n in c.notes.iter().filter(|n| n.contains(UNSAFE)) {
            say(&mut out.here, None, n, true, None, Some(&c.title()));
        }
    }
    let of_code = (checked.iter()).flat_map(|c| &c.situations);
    let mut all: Vec<&Results> = results.into_iter().collect();
    all.extend(of_code.filter_map(|s| s.results.as_ref()));
    assumed(&all, &mut out);
    all.iter().for_each(|r| marked(r, &mut out));
    if let Some(c) = checked {
        for s in &c.situations {
            // (That the feet do not move is of the method: said once, there.)
            let own = |n: &&String| n.contains(UNSAFE) && *n != RIGID;
            for n in s.notes.iter().filter(own) {
                let k = say(&mut out.here, None, n, false, None, None);
                (out.here[k].cases).extend(s.cases.iter().map(|c| c.case.clone()));
            }
        }
        for v in &c.verdicts {
            if let Some(n) = &v.not_safe {
                let foot = v.place.strip_prefix("foot ");
                say(&mut out.here, None, n, true, foot, v.case.as_deref());
            }
        }
        for n in &c.not_safe {
            say(&mut out.here, None, n, false, None, None);
        }
    }
    // (A factor's case is one of the structure's more.)
    let cases = |all: &[Point]| all.iter().map(|p| p.cases.len()).max().unwrap_or(0);
    out.of[1] = (out.of[1]).max(cases(&out.gaps)).max(cases(&out.here));
    out.sort();
    out
}

/// The larger of two, of which each may be none.
fn larger(a: Option<f64>, b: Option<f64>) -> Option<f64> {
    match (a, b) {
        (Some(a), Some(b)) => Some(a.max(b)),
        (a, b) => a.or(b),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn many_structures_say_a_thing_once() {
        let point = |text: &str, lack, ratio, foot: &str| Point {
            key: text.chars().filter(|c| !c.is_ascii_digit()).collect(),
            ratio,
            feet: [foot.to_owned()].into(),
            methods: vec![format!("method {foot}")],
            ..Point::of(text.to_owned(), lack)
        };
        let above = |t: &str, r| point(t, Some(Lack::Above), Some(r), "A");
        let missing = point("no value 1", Some(Lack::Missing), None, "B");
        let all = [
            (0, missing.clone()),
            (0, above("too much, 3 m deep", 1.2)),
            (2, above("too much, 4 m deep", 1.7)),
            (1, missing.clone()),
            (2, missing.clone()),
        ];
        let said = across(all.iter().map(|(k, p)| (*k, p)));
        // What weighs most first, though it touches fewer.
        assert_eq!(said.len(), 2);
        let (p, of) = &said[0];
        assert_eq!((p.ratio, p.others), (Some(1.7), true));
        assert_eq!(of, &BTreeSet::from([0, 2]));
        assert!(p.feet.is_empty(), "a foot of one is none of the other");
        let line = Open::default().to_settle(p, true);
        assert!(
            line.starts_with(
                "method A: too much, 3 m deep; demand over what it holds: at most 1.70. What to do"
            ),
            "{line}"
        );
        assert_eq!((said[1].0.others, said[1].1.len()), (false, 3));
        // The same words of another kind are another thing.
        let other = point("no value 1", None, None, "B");
        assert_eq!(across([(0, &missing), (0, &other)]).len(), 2);
    }

    #[test]
    fn what_is_said_of_many_load_cases_stands_once() {
        let mut o = Open {
            of: [4, 6],
            ..Open::default()
        };
        for (t, case) in [
            ("over 80 %", "a"),
            ("over 72 %", "b"),
            ("over 80 %", "c"),
            ("over 9 %", "d"),
        ] {
            say(&mut o.here, None, t, true, Some("A"), Some(case));
        }
        // Two clauses are two things open.
        for t in ["no load case for E 6", "no load case for E 7"] {
            for foot in ["A", "B"] {
                say(&mut o.gaps, Some(Lack::Clause), t, false, Some(foot), None);
            }
        }
        assert_eq!(
            o.lists(true),
            [
                (
                    SETTLE,
                    ["6", "7"]
                        .map(|k| format!(
                            "no load case for E {k} [feet A, B]. What to do: {}",
                            Lack::Clause.todo()
                        ))
                        .to_vec()
                ),
                (
                    HERE,
                    vec![
                        "over 80 % (elsewhere with other numbers) [foot A; load cases \"a\", \"b\", \"c\", \"d\"]"
                            .to_owned()
                    ]
                ),
            ]
        );
        assert!(
            o.line(&o.here[0], false)
                .ends_with("[foot A; 4 of 6 load cases]")
        );
    }
}
