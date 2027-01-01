// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! What a result leaves open, gathered so that a person can read it: **each
//! different thing once**, with the feet and the load cases it touches, and
//! four kinds apart (three decided 2026-12-24; the structure's own asked for
//! 2026-12-27):
//!
//! 1. [`Open::gaps`]: what keeps the foundation from passing, each with what
//!    to do about it ([`Lack::todo`]);
//! 2. [`Open::here`]: what is NOT ON THE SAFE SIDE because of how this
//!    foundation, its ground or this check are;
//! 3. [`Open::structure`]: what the structure's own calculation leaves out of
//!    the loads it hands over: put right there, not in the foundation;
//! 4. [`Open::method`]: what the methods leave out whatever they calculate,
//!    the same for every foundation.
//!
//! It only orders what is said: how a check came out
//! ([`crate::check::Outcome`]) is not from here, and nothing passes by it.

use std::collections::{BTreeSet, HashMap, HashSet};

use ohl_foundation_calc::hold::FACE;
use ohl_foundation_calc::report::beside_one;
use ohl_foundation_calc::result::{MethodResult, NOT_COMPLETE, Results, Side};
use ohl_foundation_calc::{ON_FIRM_FEET, SAME_FOOTINGS, slope};
use ohl_foundation_model::loads::{CaseLoads, SupportLoads};
use serde::{Deserialize, Serialize, Serializer};

use crate::RIGID;
use crate::check::{Checked, Judged, Outcome, UNSAFE};
use crate::stands;
use ohl_document::notes::{About, Category};
use ohl_foundation_calc::feet::Places;

/// Over the loads above what a method gives, with [`UNCHECKED`] what keeps a
/// foundation from passing.
pub const OVER: &str = "Limits exceeded, no pass before";
/// Over what is not checked.
pub const UNCHECKED: &str = "Not checked, no pass before";
/// Over what is not on the safe side because of what is calculated.
pub const HERE: &str = "NOT ON THE SAFE SIDE here";
/// Over what the structure's own calculation says of its loads.
pub const STRUCTURE: &str = "NOT ON THE SAFE SIDE, of the structure's loads";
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
    /// NOT ON THE SAFE SIDE because of how the structure was calculated.
    pub structure: Vec<Point>,
    /// What the methods leave out whatever they calculate.
    pub method: Vec<Point>,
    /// All feet and all load cases there are.
    pub of: [usize; 2],
    /// Where the feet stand.
    pub places: Places,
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
/// number; `named`: how one of them is written.
fn some(
    set: &BTreeSet<String>,
    of: usize,
    [one, many]: [&str; 2],
    names: bool,
    named: impl Fn(&str) -> String,
) -> Option<String> {
    let all: Vec<String> = set.iter().map(|s| named(s)).collect();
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
    /// Where and when `p` is said, in words: "feet A (behind, left), C (ahead,
    /// right); 3 of 12 load cases"
    /// (empty: of the whole). `names`: each load case by its name.
    pub fn at(&self, p: &Point, names: bool) -> String {
        // (A load case's name can have commas in it.)
        let quoted = |s: &str| format!("\"{}\"", self.places.said(s));
        let cases = ["load case", "load cases"];
        let cases = some(&p.cases, self.of[1], cases, names, quoted);
        let feet = ["foot", "feet"];
        let feet = some(&p.feet, self.of[0], feet, true, |s| self.places.named(s));
        [feet, cases]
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
        out += &self.places.said(&p.text);
        if !p.more.is_empty() {
            let all: Vec<String> = p.more.iter().map(|m| self.places.said(m)).collect();
            let all: Vec<&str> = all.iter().map(String::as_str).collect();
            out += &match names {
                true => format!("; {}", few(&all, 5, "; ")),
                false => format!("; and {} more like it", all.len()),
            };
        }
        if let Some(r) = p.ratio {
            if r.is_finite() {
                let most = if p.others { "at most " } else { "" };
                out += &format!("; demand over what it holds: {most}{}", beside_one(r));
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

    /// The same of what keeps it from passing, with what to do about it.
    pub fn to_settle(&self, p: &Point, names: bool) -> String {
        match p.lack {
            Some(l) => format!("{}. What to do: {}", self.line(p, names), l.todo()),
            None => self.line(p, names),
        }
    }

    /// The kinds with something in them, each under its heading, in
    /// lines; `names` as in [`Open::at`].
    pub fn lists(&self, names: bool) -> Vec<(&'static str, Vec<String>)> {
        [
            (OVER, self.over().collect::<Vec<_>>()),
            (UNCHECKED, self.unchecked().collect()),
            (HERE, self.here.iter().collect()),
            (STRUCTURE, self.structure.iter().collect()),
            (METHOD, self.method.iter().collect()),
        ]
        .into_iter()
        .filter(|(_, all)| !all.is_empty())
        .map(|(title, all)| {
            let lines = all.iter().map(|p| self.to_settle(p, names)).collect();
            (title, lines)
        })
        .collect()
    }

    /// Of what keeps it from passing the loads above what holds them.
    pub fn over(&self) -> impl Iterator<Item = &Point> {
        self.gaps.iter().filter(|p| p.is_over())
    }

    /// Of what keeps it from passing what is not checked.
    pub fn unchecked(&self) -> impl Iterator<Item = &Point> {
        self.gaps.iter().filter(|p| !p.is_over())
    }

    /// Everything with its category, the worst first: what is above its limit or
    /// not judged, then what is not on the safe side by where that comes from.
    /// The one place that decides it, for the windows and the printed report.
    pub fn told(&self) -> Vec<(Category, &Point)> {
        let gaps = self.gaps.iter().map(|p| match p.is_over() {
            true => (Category::Over, p),
            false => (Category::NotChecked, p),
        });
        let kinds = [
            (&self.here, About::Foundation),
            (&self.structure, About::LoadsGiven),
            (&self.method, About::Methods),
        ];
        let not_safe = kinds
            .into_iter()
            .flat_map(|(all, of)| all.iter().map(move |p| (Category::NotSafe(of), p)));
        gaps.chain(not_safe).collect()
    }

    /// What is said, without where in the structure and when: enough to say it
    /// of many structures ([`across`]). What is of the structure's loads is
    /// with what is of the foundation, as in the files kept of a line.
    pub fn bare(&self) -> Self {
        let bare = |all: &[Point]| all.iter().map(Point::bare).collect();
        Self {
            gaps: bare(&self.gaps),
            here: (self.not_safe()).map(Point::bare).collect(),
            structure: Vec::new(),
            method: bare(&self.method),
            of: [0, 0],
            places: Places::default(),
        }
    }

    /// What is NOT ON THE SAFE SIDE of this foundation and of the structure's
    /// loads, in this order.
    pub fn not_safe(&self) -> impl Iterator<Item = &Point> {
        self.here.iter().chain(&self.structure)
    }

    /// Nothing at all.
    pub fn is_empty(&self) -> bool {
        self.gaps.is_empty() && self.not_safe().next().is_none() && self.method.is_empty()
    }

    /// All that is said in other words: what `say` makes of each text. What is
    /// a corner by `places` is another thing than a pad, of many structures too.
    pub fn in_words(&mut self, places: &Places, say: impl Fn(&str) -> String) {
        let kinds = [
            &mut self.gaps,
            &mut self.here,
            &mut self.structure,
            &mut self.method,
        ];
        for p in kinds.into_iter().flatten() {
            p.text = say(&p.text);
            p.key = places.called(&p.key);
            p.methods.iter_mut().for_each(|m| *m = say(m));
            p.more = p.more.iter().map(|m| say(m)).collect();
        }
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

    /// A load above what holds it: a limit exceeded, not something that was
    /// not checked.
    pub fn is_over(&self) -> bool {
        self.lack == Some(Lack::Above)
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

/// What `text` is told apart by where its numbers do not count.
fn without_numbers(text: &str) -> String {
    text.chars().filter(|c| !c.is_ascii_digit()).collect()
}

/// What the structure's own calculation says of its loads: the results repeat
/// it, and it has a list of its own wherever it is said.
#[derive(Default)]
struct OfStructure {
    /// Said of all load cases.
    whole: HashSet<String>,
    /// Said of one, its numbers not counted.
    of_cases: HashSet<String>,
}

impl OfStructure {
    fn new<'a>(all: impl IntoIterator<Item = &'a SupportLoads>) -> Self {
        let mut out = Self::default();
        for loads in all {
            // (How the feet stand and give is of the foundation under them.)
            let own = (loads.notes.iter().enumerate())
                .filter(|(k, n)| *n != RIGID && !stands::is_of_the_feet(&loads.notes, *k));
            out.whole.extend(own.map(|(_, n)| n.clone()));
            (out.of_cases).extend(
                (loads.cases.iter())
                    .flat_map(|c| &c.notes)
                    .map(|n| without_numbers(n)),
            );
        }
        out
    }

    /// The list `note` belongs to where it is not of the methods.
    fn list<'a>(&self, note: &str, out: &'a mut Open) -> &'a mut Vec<Point> {
        match self.whole.contains(note) || self.of_cases.contains(&without_numbers(note)) {
            true => &mut out.structure,
            false => &mut out.here,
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
    let key = match numbers {
        true => without_numbers(text),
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
fn marked(r: &Results, structure: &OfStructure, out: &mut Open) {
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
                false => structure.list(n, out),
            };
            say(all, None, n, false, None, None);
        }
    }
    for (foot, m) in methods(r) {
        for c in &m.cases {
            // (Loads that are missing are something not checked.)
            let own = |n: &&String| n.contains(UNSAFE) && !n.starts_with(NOT_COMPLETE);
            for n in c.notes.iter().filter(own) {
                let all = structure.list(n, out);
                let k = say(all, None, n, true, foot, Some(&c.title));
                all[k].by(m.title);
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
    // (That the feet do not move is said of the whole result, not of a method.)
    let of_all = out.method.iter().any(|p| p.text == RIGID)
        || (results.iter()).any(|r| r.not_calculated.iter().any(|n| n == ON_FIRM_FEET));
    let once = |text: &str| !of_all || text != ON_FIRM_FEET;
    for (foot, m) in results.iter().flat_map(|r| methods(r)) {
        let own = (m.assumptions.iter()).filter(|a| a.side == Side::NotSafe && once(&a.text));
        for a in own {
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
    let all = std::iter::once(loads).chain(checked.map(|c| &c.loads));
    apart(results, loads, checked, &OfStructure::new(all))
}

/// The same with what is of the `structure` given.
fn apart(
    results: Option<&Results>,
    loads: &SupportLoads,
    checked: Option<&Checked>,
    structure: &OfStructure,
) -> Open {
    let mut out = Open {
        of: [loads.feet.len(), loads.cases.len()],
        places: Places::of(&loads.feet),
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
    // What the structure's run says it did not look at, of every case: never
    // a pass (2026-12-29; before, not said).
    let of_all = |n: &&String| crate::left_out(n) && !n.contains(UNSAFE);
    for n in loads.notes.iter().filter(of_all) {
        let lack = Some(Lack::Incomplete);
        say(&mut out.gaps, lack, n, false, None, None);
    }
    // What stands before its own numbers first; what a code says of itself
    // whatever it checks last.
    for n in loads.notes.iter().filter(|n| n.contains(UNSAFE)) {
        let all = match n == RIGID {
            true => &mut out.method,
            false => structure.list(n, &mut out),
        };
        say(all, None, n, false, None, None);
    }
    for c in &loads.cases {
        for n in c.notes.iter().filter(|n| n.contains(UNSAFE)) {
            let all = structure.list(n, &mut out);
            say(all, None, n, true, None, Some(&c.title()));
        }
    }
    let of_code = (checked.iter()).flat_map(|c| &c.situations);
    let mut all: Vec<&Results> = results.into_iter().collect();
    all.extend(of_code.filter_map(|s| s.results.as_ref()));
    assumed(&all, &mut out);
    (all.iter()).for_each(|r| marked(r, structure, &mut out));
    if let Some(c) = checked {
        for s in &c.situations {
            // (That the feet do not move is of the method: said once, there.)
            let own = |n: &&String| n.contains(UNSAFE) && *n != RIGID;
            for n in s.notes.iter().filter(own) {
                let all = structure.list(n, &mut out);
                let k = say(all, None, n, false, None, None);
                (all[k].cases).extend(s.cases.iter().map(|c| c.case.clone()));
            }
        }
        for v in &c.verdicts {
            if let Some(n) = &v.not_safe {
                let foot = v.place.strip_prefix("foot ");
                let all = structure.list(n, &mut out);
                say(all, None, n, true, foot, v.case.as_deref());
            }
        }
        for n in &c.not_safe {
            say(structure.list(n, &mut out), None, n, false, None, None);
        }
    }
    // (A factor's case is one of the structure's more.)
    let cases = |all: &[Point]| all.iter().map(|p| p.cases.len()).max().unwrap_or(0);
    out.of[1] = [&out.gaps, &out.here, &out.structure]
        .into_iter()
        .fold(out.of[1], |n, all| n.max(cases(all)));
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
    use std::path::Path;

    use ohl_foundation_calc::{Input, calculate};
    use ohl_foundation_model::foundation::FoundationType;
    use ohl_foundation_model::ground::GroundProfile;
    use ohl_foundation_model::loads::{Foot, FootLoad, LOADS_FILE_FORMAT, LOADS_FILE_VERSION};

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

    /// What is of the structure's loads is apart from what is of the
    /// foundation, and together they are what one list held before: nothing is
    /// lost and nothing is said twice.
    #[test]
    fn what_the_structure_leaves_out_has_a_list_of_its_own() {
        let example = |name: &str| {
            let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../examples/foundations");
            std::fs::read_to_string(dir.join(name)).unwrap()
        };
        let foundation = FoundationType::parse(&example("pad-footing.ohlfo")).unwrap();
        let ground = GroundProfile::parse(&example("gravel.ohlgr")).unwrap();
        let foot = |id: &str, x: f64| Foot {
            id: id.into(),
            position: [x, 0.0, 0.0],
            diameter: None,
            bending_stiffness: None,
        };
        let miss = |by: &str| format!("NOT ON THE SAFE SIDE: the forces miss {by} kN of the loads");
        let case = |name: &str, notes: Vec<String>| {
            let on = |z: f64| FootLoad {
                force: [5e3, 0.0, z],
                moment: [0.0; 3],
            };
            CaseLoads {
                stands: None,
                case: name.into(),
                solve: String::new(),
                clause: String::new(),
                own_factor: None,
                feet: vec![on(60e3), on(-120e3)],
                of_weight: Vec::new(),
                incomplete: Vec::new(),
                notes,
            }
        };
        let bars = "NOT ON THE SAFE SIDE: 2 bars have no section";
        let gives = "NOT ON THE SAFE SIDE: said of the ground that gives";
        let loads = SupportLoads {
            format: LOADS_FILE_FORMAT.into(),
            version: LOADS_FILE_VERSION,
            software: "test".into(),
            structure: "T1".into(),
            feet: vec![foot("a", -4.0), foot("b", 4.0)],
            cases: vec![
                case("wind", vec![miss("1.5")]),
                case("ice", vec![miss("2.5"), "no wind in it".into()]),
            ],
            failed: Vec::new(),
            notes: [
                bars,
                "solved as given",
                RIGID,
                stands::WIRES,
                stands::GIVES,
                gives,
            ]
            .map(str::to_owned)
            .to_vec(),
        };
        let input = Input {
            foundation: &foundation,
            ground: &ground,
            loads: &loads,
            rotation_limit: None,
            software: "test",
        };
        let r = calculate(&input).unwrap();
        let now = open(Some(&r), &loads, None);
        let before = apart(Some(&r), &loads, None, &OfStructure::default());
        let texts = |all: &[Point]| all.iter().map(|p| p.text.clone()).collect::<Vec<_>>();
        assert_eq!(texts(&now.structure), [bars.to_owned(), miss("1.5")]);
        assert_eq!(now.structure[1].cases.len(), 2);
        for own in [stands::WIRES, gives] {
            assert!(texts(&now.here).contains(&own.to_owned()), "{own}");
        }
        assert!(before.structure.is_empty() && before.here.len() > now.here.len());
        assert_eq!((&now.gaps, &now.method), (&before.gaps, &before.method));
        let sorted = |all: Vec<&Point>| {
            let mut all: Vec<Point> = all.into_iter().cloned().collect();
            all.sort_by(|a, b| a.text.cmp(&b.text));
            all
        };
        assert_eq!(
            sorted(now.not_safe().collect()),
            sorted(before.here.iter().collect())
        );
        // What the run did not look at is not checked, no pass.
        let mut left = loads.clone();
        let cases = "NOT CHECKED: load case(s) ice 2 of T1's groups not in the library";
        left.notes.push(cases.to_owned());
        let left = open(Some(&r), &left, None);
        assert_eq!(left.gaps.len(), now.gaps.len() + 1);
        assert!(texts(&left.gaps).contains(&cases.to_owned()));
        // In what is kept of a line they are one list as before.
        assert_eq!(
            sorted(now.bare().here.iter().collect()),
            sorted(before.bare().here.iter().collect())
        );
        assert!(now.bare().structure.is_empty());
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
                    UNCHECKED,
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
