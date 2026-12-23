// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! An answer as the panel shows it: what is open and what is NOT ON THE SAFE
//! SIDE, gathered from every place it is said, and the rows of the table.

use ohl_foundation_calc::hold::FACE;
use ohl_foundation_calc::hold::report::largest;
use ohl_foundation_calc::report::{disagree, ratio, shown, summary};
use ohl_foundation_calc::result::{CaseResult, MethodResult, Results, Side};
use ohl_foundation_calc::sections::BEAM;
use ohl_foundation_link::check::{Calculated, Judged, Outcome};
use ohl_foundation_link::check_report::{amount, kept, outcome, usage};
use ohl_foundation_model::inside::What;
use ohl_foundation_model::loads::FootLoad;

use crate::work::Answer;

const UNSAFE: &str = "NOT ON THE SAFE SIDE";

/// A row of the table: a clause judged, or without a norm what governs a
/// foot.
pub(crate) struct Row {
    /// "foot A", "every foot", "the whole structure".
    pub place: String,
    /// The clause and what it asks; without a norm the method.
    pub what: String,
    pub case: String,
    pub usage: String,
    pub verdict: &'static str,
    /// Whether it is kept (outer none: no verdict was asked for).
    pub kept: Option<Option<bool>>,
    /// Everything said of it.
    pub words: String,
    /// The feet it is of.
    pub feet: Vec<usize>,
    /// It is what a piece of steel or the concrete takes: the name of the
    /// value (none: of the ground or of a design code).
    pub inside: Option<String>,
    /// It is of how the leg or the pole is held in the concrete.
    pub of_hold: bool,
    /// The pieces inside the concrete that take the most.
    pub pieces: Vec<(What, usize)>,
}

/// The pieces that take the most in `c`.
fn most(c: &CaseResult) -> Vec<(What, usize)> {
    (c.parts.iter().filter(|p| p.governs))
        .map(|p| (p.what, p.number))
        .collect()
}

/// An answer, gathered once.
pub(crate) struct Shown {
    pub answer: Answer,
    /// What it came to, in words, and by a norm.
    pub outcome: String,
    pub came_to: Option<Outcome>,
    /// Something is defined that the code asked does not judge.
    pub beside: bool,
    /// What is not judged or not calculated.
    pub open: Vec<String>,
    /// What makes it too favourable.
    pub not_safe: Vec<String>,
    /// What is said of the calculation besides.
    pub notes: Vec<String>,
    /// The values the site has still to confirm.
    pub confirm: Vec<String>,
    pub rows: Vec<Row>,
    /// Where the methods do not agree on whether the ground holds, per foot.
    pub disagree: Vec<String>,
    /// The calculation in lines.
    pub lines: Vec<String>,
}

/// Texts, each once.
#[derive(Default)]
struct Said {
    /// The text; of one said of a load case also itself without its numbers;
    /// how many others are like it.
    all: Vec<(String, Option<String>, usize)>,
}

impl Said {
    fn add(&mut self, text: &str) {
        if !self.has(text) {
            self.all.push((text.to_owned(), None, 0));
        }
    }

    fn has(&self, text: &str) -> bool {
        self.all.iter().any(|(t, ..)| t == text)
    }

    /// What a method says of a load case: where it says the same of others
    /// with other numbers, counted with it. (Of nothing else: a number can be
    /// a clause's or a load case's name.)
    fn add_of_a_case(&mut self, text: &str) {
        if self.has(text) {
            return;
        }
        let like = Some(text.chars().filter(|c| !c.is_ascii_digit()).collect());
        match self.all.iter_mut().find(|(_, l, _)| *l == like) {
            Some((.., more)) => *more += 1,
            None => self.all.push((text.to_owned(), like, 0)),
        }
    }

    fn list(self) -> Vec<String> {
        (self.all.into_iter())
            .map(|(text, _, more)| match more {
                0 => text,
                n => format!("{text} (and {n} times more with other numbers)"),
            })
            .collect()
    }
}

/// The open verdicts, one text for all places it is said of.
fn open_verdicts(verdicts: &[Judged]) -> Vec<String> {
    let mut out: Vec<(&Judged, Vec<&str>)> = Vec::new();
    for v in verdicts.iter().filter(|v| v.kept.is_none()) {
        let same = |o: &Judged| (&o.clause, &o.title, &o.words) == (&v.clause, &v.title, &v.words);
        match out.iter_mut().find(|(o, _)| same(o)) {
            Some((_, places)) => places.push(&v.place),
            None => out.push((v, vec![&v.place])),
        }
    }
    (out.into_iter())
        .map(|(v, places)| {
            let places = places.join(", ");
            format!("{} {}, {places}: {}", v.clause, v.title, v.words)
        })
        .collect()
}

fn methods(r: &Results) -> impl Iterator<Item = &MethodResult> {
    (r.feet.iter().flat_map(|f| &f.methods))
        .chain(&r.whole)
        .chain(&r.movement)
        .chain(&r.frame)
        .chain(r.inside.iter().flat_map(|f| &f.methods))
}

/// What `r` says is NOT ON THE SAFE SIDE, each once.
fn marked(r: &Results, out: &mut Said) {
    for n in r.notes.iter().chain(&r.not_calculated) {
        if n.contains(UNSAFE) {
            out.add(n);
        }
    }
    // (What several methods leave out alike stands once, with all of them.)
    let mut shared: Vec<(&str, Vec<&str>)> = Vec::new();
    for m in methods(r) {
        for a in m.assumptions.iter().filter(|a| a.side == Side::NotSafe) {
            match shared.iter_mut().find(|(t, _)| *t == a.text) {
                Some((_, of)) if of.contains(&m.title) => {}
                Some((_, of)) => of.push(m.title),
                None => shared.push((&a.text, vec![m.title])),
            }
        }
    }
    for (text, of) in shared {
        let of = of.join("; ");
        out.add(&if text.contains(UNSAFE) {
            format!("{of}: {text}")
        } else {
            format!("{UNSAFE}: {of}: {text}")
        });
    }
    for m in methods(r) {
        for n in m.cases.iter().flat_map(|c| &c.notes) {
            if n.contains(UNSAFE) {
                out.add_of_a_case(&format!("{}: {n}", m.title));
            }
        }
    }
}

impl Shown {
    pub fn new(answer: Answer) -> Self {
        let (r, loads) = (&answer.results, &answer.loads);
        let (mut open, mut not_safe) = (Said::default(), Said::default());
        if let Some(c) = &answer.checked {
            c.not_judged.iter().for_each(|n| open.add(n));
            open_verdicts(&c.verdicts).iter().for_each(|n| open.add(n));
            let of_verdicts = c.verdicts.iter().filter_map(|v| v.not_safe.as_ref());
            let of_situations =
                (c.situations.iter().flat_map(|s| &s.notes)).filter(|n| n.contains(UNSAFE));
            (c.not_safe.iter().chain(of_verdicts).chain(of_situations))
                .for_each(|n| not_safe.add(n));
        } else {
            // (Tests to compare with are nothing that has to be shown.)
            for m in methods(r).filter(|m| !m.missing.is_empty() && m.id != FACE) {
                open.add(&format!("{}: {}", m.title, m.missing.join("; ")));
            }
            r.not_calculated.iter().for_each(|n| open.add(n));
            // (A check lists them itself.)
            for f in &loads.failed {
                open.add(&format!("load case {}: {}", f.case, f.why));
            }
        }
        for c in &loads.cases {
            for i in &c.incomplete {
                open.add(&format!("load case {}: {i}", c.title()));
            }
        }
        let of_loads = (loads.notes.iter()).chain(loads.cases.iter().flat_map(|c| &c.notes));
        of_loads
            .filter(|n| n.contains(UNSAFE))
            .for_each(|n| not_safe.add(n));
        marked(r, &mut not_safe);
        let situations = (answer.checked.iter()).flat_map(|c| &c.situations);
        for s in situations.filter_map(|s| s.results.as_ref()) {
            marked(s, &mut not_safe);
        }
        Self {
            outcome: match &answer.checked {
                Some(c) => format!("{} ({})", outcome(c), c.title),
                None => "Calculated, not checked: no design code asked".into(),
            },
            came_to: answer.checked.as_ref().map(|c| c.outcome),
            beside: (answer.checked.as_ref()).is_some_and(|c| !c.beside.is_empty()),
            rows: rows(&answer).into_iter().chain(inside(&answer)).collect(),
            disagree: (r.feet.iter())
                .filter_map(|f| Some(format!("foot {}: {}", f.foot, disagree(f)?)))
                .collect(),
            lines: summary(r),
            // (Those not on the safe side have their own list.)
            notes: (r.notes.iter())
                .filter(|n| !n.contains(UNSAFE))
                .cloned()
                .collect(),
            confirm: r.to_confirm.clone(),
            open: open.list(),
            not_safe: not_safe.list(),
            answer,
        }
    }

    /// The loads of load case `title`, per foot.
    pub fn loads(&self, title: &str) -> &[FootLoad] {
        let loads = (self.answer.checked.as_ref()).map_or(&self.answer.loads, |c| &c.loads);
        let at_limit = self.answer.giving.iter().flat_map(|g| &g.at_limit);
        (loads.cases.iter().chain(at_limit))
            .find(|c| c.title() == title)
            .map_or(&[], |c| &c.feet)
    }

    /// Where the ground uphill pushes the foundation `row` is about: the
    /// structure's loads on its feet and that push, each its own line.
    pub fn apart(&self, row: &Row) -> Vec<String> {
        let mut out = Vec::new();
        // (It does not reach the steel that holds the leg in the concrete.)
        if row.of_hold {
            return out;
        }
        let loads = self.loads(&row.case);
        for k in &row.feet {
            let Some(id) = self.answer.loads.feet.get(*k).map(|f| &f.id) else {
                continue;
            };
            let all = &self.answer.results.from_uphill;
            let (Some(p), Some(l)) = (all.iter().find(|p| p.foot == *id), loads.get(*k)) else {
                continue;
            };
            let [right, ahead, up] = l.force.map(|v| v / 1e3);
            out.push(format!(
                "foot {id}, from the structure: {right:.1} kN right, {ahead:.1} kN ahead, {up:.1} \
                 kN up"
            ));
            let way = p.way.map_or_else(
                || "the way the load case pushes (its direction is not given)".to_owned(),
                |[x, y]| {
                    format!(
                        "{:.1} right, {:.1} ahead",
                        p.force * x / 1e3,
                        p.force * y / 1e3
                    )
                },
            );
            out.push(format!(
                "foot {id}, from the ground uphill: {:.1} kN downhill, {way}, {:.2} m above the \
                 underside",
                p.force / 1e3,
                p.above
            ));
        }
        out
    }

    /// The feet as the loads have them.
    pub fn feet(&self) -> Vec<[f64; 3]> {
        (self.answer.loads.feet.iter())
            .map(|f| f.position)
            .collect()
    }
}

/// What is inside the concrete, a row per foot and method, and one per method
/// of a frame's beams: of each method the foot with the most first.
fn inside(a: &Answer) -> Vec<Row> {
    let of_feet = (a.results.inside.iter().enumerate())
        .flat_map(|(k, f)| f.methods.iter().map(move |m| (Some((k, &f.foot)), m)));
    let of_beams = (a.results.frame.iter())
        .filter(|m| m.id.starts_with(BEAM))
        .map(|m| (None, m));
    let mut order: Vec<&str> = Vec::new();
    let mut out: Vec<(usize, f64, Row)> = Vec::new();
    for (foot, m) in of_feet.chain(of_beams) {
        let n = order.iter().position(|id| *id == m.id).unwrap_or_else(|| {
            order.push(m.id);
            order.len() - 1
        });
        let c = m.governing.map(|k| &m.cases[k]);
        let mut words = vec![m.source.to_owned()];
        words.extend(m.missing.iter().map(|t| format!("not calculated: {t}")));
        if let Some(c) = c {
            words.extend(c.values.iter().map(|v| format!("{}: {}", v.name, shown(v))));
            words.extend(c.notes.iter().cloned());
        }
        let first = c.and_then(|c| c.values.first());
        let row = Row {
            place: foot.map_or("the frame".into(), |(_, id)| format!("foot {id}")),
            what: m.title.to_owned(),
            case: c.map_or(String::new(), |c| c.title.clone()),
            usage: if m.missing.is_empty() {
                largest(m)
            } else {
                "not calculated".into()
            },
            verdict: "",
            kept: None,
            words: words.join("\n"),
            feet: foot.iter().map(|(k, _)| *k).collect(),
            inside: Some(first.map_or(String::new(), |v| v.name.clone())),
            of_hold: of_hold(m),
            pieces: c.map_or(Vec::new(), most),
        };
        out.push((n, first.map_or(0.0, |v| v.value), row));
    }
    out.sort_by(|a, b| a.0.cmp(&b.0).then(b.1.total_cmp(&a.1)));
    out.into_iter().map(|(.., row)| row).collect()
}

/// The rows, the worst first: not kept, open, then by usage.
fn rows(a: &Answer) -> Vec<Row> {
    let feet = &a.loads.feet;
    let all: Vec<usize> = (0..feet.len()).collect();
    let Some(c) = &a.checked else {
        return (a.results.feet.iter())
            .filter_map(|f| {
                let (m, c) = f.governing?;
                let (m, c) = (&f.methods[m], &f.methods[m].cases[c]);
                let open = f.open_beside(c.case);
                let mut words = vec![m.source.to_owned()];
                words.extend(c.notes.iter().cloned());
                words.extend(open.iter().map(|t| format!("no answer: {t}")));
                Some(Row {
                    place: format!("foot {}", f.foot),
                    what: m.title.to_owned(),
                    case: c.title.clone(),
                    usage: match open.len() {
                        0 => ratio(c),
                        n => format!("{}, {n} open", ratio(c)),
                    },
                    verdict: "",
                    kept: None,
                    words: words.join("\n"),
                    feet: (feet.iter().position(|p| p.id == f.foot))
                        .into_iter()
                        .collect(),
                    inside: None,
                    of_hold: false,
                    pieces: Vec::new(),
                })
            })
            .collect();
    };
    let mut verdicts: Vec<&Judged> = c.verdicts.iter().collect();
    let worst = |v: &Judged| {
        let first = match v.kept {
            Some(false) => 0,
            None => 1,
            Some(true) => 2,
        };
        let used = if v.no_resistance {
            f64::INFINITY
        } else {
            v.usage.unwrap_or(-1.0)
        };
        (first, -used)
    };
    verdicts.sort_by(|a, b| {
        let (a, b) = (worst(a), worst(b));
        a.0.cmp(&b.0).then(a.1.total_cmp(&b.1))
    });
    (verdicts.into_iter())
        .map(|v| {
            let mut words = vec![v.words.clone()];
            if v.demand.is_some() || v.limit.is_some() {
                let [d, l] = [v.demand, v.limit].map(|x| amount(x, &v.unit));
                words.push(format!("{d} of {l}"));
            }
            words.extend(v.situation.iter().map(|s| format!("situation: {s}")));
            words.extend(v.not_safe.clone());
            let of = of_inside(&c.situations, v);
            Row {
                place: v.place.clone(),
                what: format!("{} {}", v.clause, v.title),
                // (With a foot at its resistance: by its own loads.)
                case: of.map_or(v.case.clone().unwrap_or_default(), |(_, c)| c.title.clone()),
                usage: usage(v),
                verdict: kept(v),
                kept: Some(v.kept),
                words: words.join("\n"),
                feet: match feet
                    .iter()
                    .position(|f| v.place == format!("foot {}", f.id))
                {
                    Some(k) => vec![k],
                    None => all.clone(),
                },
                inside: None,
                of_hold: of.is_some_and(|(m, _)| of_hold(m)),
                pieces: of.map_or(Vec::new(), |(_, c)| most(c)),
            }
        })
        .collect()
}

/// Whether `m` is of how the leg or the pole is held in the concrete.
fn of_hold(m: &MethodResult) -> bool {
    m.id.starts_with("hold-")
}

/// The result inside the concrete the verdict `v` is of: the method its
/// title names, the load case it names in its words or as its own.
fn of_inside<'a>(
    situations: &'a [Calculated],
    v: &Judged,
) -> Option<(&'a MethodResult, &'a CaseResult)> {
    let r = (situations
        .iter()
        .find(|s| Some(&s.name) == v.situation.as_ref()))?;
    let r = r.results.as_ref()?;
    let at = (r.inside.iter()).filter(|f| v.place == format!("foot {}", f.foot));
    let m = (at.flat_map(|f| &f.methods).chain(&r.frame)).find(|m| v.title.contains(m.title))?;
    (m.cases.iter().filter(|c| Some(&c.title) != v.case.as_ref()))
        .find(|c| v.words.contains(&c.title))
        .or_else(|| (m.cases.iter()).find(|c| Some(&c.title) == v.case.as_ref()))
        .map(|c| (m, c))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_said_of_many_load_cases_stands_once() {
        let mut s = Said::default();
        for t in ["over 80 %", "over 72 %", "over 80 %", "over 9 %"] {
            s.add_of_a_case(t);
        }
        // Two clauses are two things open.
        for t in ["no load case for E 6", "no load case for E 7"] {
            s.add(t);
            s.add(t);
        }
        assert_eq!(
            s.list(),
            [
                "over 80 % (and 2 times more with other numbers)",
                "no load case for E 6",
                "no load case for E 7"
            ]
        );
    }
}
