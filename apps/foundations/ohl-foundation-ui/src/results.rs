// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! An answer as the panel shows it: what is open and what is NOT ON THE SAFE
//! SIDE ([`ohl_foundation_link::open`]), and the rows of the table.

use ohl_document::Document;
use ohl_document::notes::{About, Category};
use ohl_foundation_calc::feet::Places;
use ohl_foundation_calc::hold::report::largest;
use ohl_foundation_calc::report::{LoadCases, disagree, hardly_presses, ratio, shown, summary};
use ohl_foundation_calc::result::{CaseResult, MethodResult};
use ohl_foundation_calc::sections::BEAM;
use ohl_foundation_link::check::{Calculated, Judged, Outcome};
use ohl_foundation_link::check_report::{amount, kept, outcome, today, usage};
use ohl_foundation_link::open::{Lack, Open, Point, open};
use ohl_foundation_link::steel;
use ohl_foundation_model::inside::{Profiles, What};
use ohl_foundation_model::loads::FootLoad;

use ohl_ui::notes::Note;

use crate::notes::{Tone, Words, tone};
use crate::work::Answer;

const UNSAFE: &str = "NOT ON THE SAFE SIDE";

/// A row of the table: a clause judged, or without a norm what governs a
/// foot.
pub(crate) struct Row {
    /// "foot A (behind, left)", "every foot", "the whole structure".
    pub place: String,
    /// The clause and what it asks; without a norm the method.
    pub what: String,
    /// The load case, by its name among the loads.
    pub case: String,
    /// The same as it is shown.
    pub case_said: String,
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
    /// How its words are shown.
    pub words: Words,
    /// What it came to, in words, and by a norm.
    pub outcome: String,
    pub came_to: Option<Outcome>,
    /// The slope as a whole in words, where it was asked for, and whether
    /// something is wrong with it: said beside the outcome, always.
    pub slope: Option<(String, bool)>,
    /// Something is defined that the code asked does not judge.
    pub beside: bool,
    /// What is to settle, and what is not on the safe side.
    pub open: Open,
    /// What is said of the calculation besides.
    pub notes: Vec<String>,
    /// The values the site has still to confirm.
    pub confirm: Vec<String>,
    pub rows: Vec<Row>,
    /// Where the methods do not agree on whether the ground holds, per foot.
    pub disagree: Vec<String>,
    /// The feet with little to press on the base, and what that means.
    pub hardly: Option<String>,
    /// The calculation in lines.
    pub lines: Vec<String>,
}

impl Shown {
    pub fn new(answer: Answer) -> Self {
        let (r, loads) = (&answer.results, &answer.loads);
        let words = Words {
            typed: answer.typed.clone(),
            places: (answer.checked.iter()).fold(
                Places::on(&answer.foundation, &answer.ground, loads),
                |p, c| p.keeping(&c.verdicts),
            ),
        };
        let say = |t: &str| words.of(t);
        let mut rows: Vec<Row> = rows(&answer).into_iter().chain(inside(&answer)).collect();
        for r in &mut rows {
            r.case_said = say(&r.case);
            for t in [&mut r.place, &mut r.what, &mut r.words] {
                *t = say(t);
            }
        }
        let mut open = open(Some(r), loads, answer.checked.as_ref());
        open.in_words(&words.places, say);
        Self {
            outcome: match &answer.checked {
                Some(c) => say(&format!("{} ({})", outcome(c), c.title)),
                None => "Calculated, not checked: no design code asked".into(),
            },
            came_to: answer.checked.as_ref().map(|c| c.outcome),
            slope: (r.slope.as_ref())
                .map(|s| (say(&s.in_short(loads)), s.beside_the_verdict().is_some())),
            beside: (answer.checked.as_ref()).is_some_and(|c| !c.beside.is_empty()),
            rows,
            disagree: (r.feet.iter())
                .filter_map(|f| Some(say(&format!("foot {}: {}", f.foot, disagree(f)?))))
                .collect(),
            hardly: hardly_presses(r).map(|t| say(&t)),
            lines: summary(r).iter().map(|l| say(l)).collect(),
            // (Those not on the safe side have their own list.)
            notes: (r.notes.iter())
                .chain(r.slope.iter().flat_map(|s| &s.notes))
                .filter(|n| !n.contains(UNSAFE))
                .map(|n| say(n))
                .collect(),
            confirm: r.to_confirm.iter().map(|t| say(t)).collect(),
            open,
            words,
            answer,
        }
    }

    /// All that is said of it, for the box under the outcome: what is to
    /// settle (a load above what holds it, or not checked), what is not on
    /// the safe side by where that comes from, where the methods do not agree,
    /// the other notes. `open`: its own ([`Shown::open`]), with the ground
    /// not confirmed.
    pub fn said(&self, open: &Open) -> Vec<Note> {
        let of = |p: &Point, category: Category, by: bool| Note {
            tone: Tone::Red,
            text: open.to_settle(p, true),
            category: Some(category),
            parts: Some([
                // (What is not answered: by which method.)
                match p.methods.as_slice() {
                    [m] if by => m.clone(),
                    [m, more @ ..] if by => format!("{m} and {} more", more.len()),
                    _ => String::new(),
                },
                open.places.said(&p.text),
                open.at(p, false),
            ]),
        };
        let gaps = open.gaps.iter().map(|p| match p.lack {
            Some(Lack::Above) => of(p, Category::Over, true),
            _ => of(p, Category::NotChecked, true),
        });
        let kinds = [
            (&open.here, About::Foundation),
            (&open.structure, About::LoadsGiven),
            (&open.method, About::Methods),
        ];
        let not_safe = kinds
            .into_iter()
            .flat_map(|(all, about)| all.iter().map(move |p| (p, Category::NotSafe(about))));
        let plain = |t: &String, other: Tone| Note {
            tone: tone(t, other),
            text: t.clone(),
            category: None,
            parts: None,
        };
        gaps.chain(not_safe.map(|(p, c)| of(p, c, false)))
            .chain(self.hardly.iter().map(|t| plain(t, Tone::Warning)))
            .chain(self.disagree.iter().map(|t| plain(t, Tone::Warning)))
            .chain(self.notes.iter().map(|t| plain(t, Tone::Plain)))
            .collect()
    }

    /// Its report, a page to print; `first`: what stands at its head;
    /// `not_confirmed`: its ground, where nobody confirmed it for the
    /// structure; `profiles`: those its stubs and cleats are cut from.
    pub fn report(
        &self,
        first: &[String],
        not_confirmed: Option<&str>,
        profiles: &Profiles,
        cases: LoadCases,
    ) -> Document {
        let a = &self.answer;
        let mut doc = a.report(&today(), first, not_confirmed, cases);
        steel::in_report(&mut doc, &a.foundation, &self.feet(), &a.ground, profiles);
        doc.take_marks_out(|| {
            let mut typed = a.typed.clone();
            typed.add(first);
            typed
        });
        doc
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
        let places = &self.words.places;
        for k in &row.feet {
            let Some(id) = self.answer.loads.feet.get(*k).map(|f| &f.id) else {
                continue;
            };
            let all = &self.answer.results.from_uphill;
            let (Some(p), Some(l)) = (all.iter().find(|p| p.foot == *id), loads.get(*k)) else {
                continue;
            };
            let [right, ahead, up] = l.force.map(|v| v / 1e3);
            let id = places.named(id);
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
            case_said: String::new(),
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
                    case_said: String::new(),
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
                case_said: String::new(),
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
