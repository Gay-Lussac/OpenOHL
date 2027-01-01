// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Checks by norm plugins in words, and in the report before the
//! calculation. What is not judged and what is not on the safe side stands
//! before the verdicts, never behind them.

use std::path::Path;

use ohl_document::{Column, Document, Flag, Table, Typed};
use ohl_foundation_calc::Input;
use ohl_foundation_calc::feet::Places;
use ohl_foundation_calc::report::{
    LoadCases, NO_DESIGN_CODE, begin, calculation, places_of, shown, shown_beside, summary,
    with_places,
};
use ohl_foundation_calc::result::{Results, Value};

use crate::Structure;
use crate::check::{Calculated, Checked, Judged, Norm, Outcome, UNSAFE};
use crate::open::{Open, open};
use crate::parts::SLOPE;
use crate::stands::{CREEP, MOST_CHANGED, MemberChange, OnGiving, short_state};

/// Said over a calculation with checks beside it.
const CALCULATOR: &str = "The methods below the checks are the calculator's: their ratios are \
                          demand over the resistance a published method gives, without a factor \
                          except those already in the inputs, and no verdict. The verdicts are \
                          the norm plugins', each on its own calculation with its own factors.";

/// What a check came to, in words, and what it does not cover: "KEPT, every
/// clause judged; not judged by this code: the leg's hold in the concrete".
pub fn outcome(c: &Checked) -> String {
    // (The slope is of the ground too.)
    let any = |all: &[String]| all.iter().any(|p| p != SLOPE);
    let came_to = match c.outcome {
        Outcome::Kept if any(&c.beside) && !any(&c.inside) => {
            "KEPT for the ground, every clause judged"
        }
        Outcome::Kept => "KEPT, every clause judged",
        Outcome::NotKept => "NOT KEPT",
        Outcome::NotJudged => "NOT JUDGED: something is open, no pass",
    };
    if c.beside.is_empty() {
        came_to.into()
    } else {
        format!(
            "{came_to}; not judged by this code: {}",
            c.beside.join(", ")
        )
    }
}

/// Whether a verdict's clause is kept, in words.
pub fn kept(v: &Judged) -> &'static str {
    match v.kept {
        Some(true) => "kept",
        Some(false) => "NOT KEPT",
        None => "NOT JUDGED",
    }
}

/// How much of what is allowed a verdict's clause uses, in words.
pub fn usage(v: &Judged) -> String {
    match (v.no_resistance, v.usage) {
        (true, _) => "no resistance".into(),
        (_, Some(u)) => format!("{} %", ohl_document::limit::percent(u, 1)),
        (_, None) => "–".into(),
    }
}

/// A value of a plugin in a unit the reports know; none: another.
fn known(value: f64, unit: &str) -> Option<Value> {
    const UNITS: [&str; 8] = ["N", "N·m", "Pa", "N/m", "N/m³", "rad", "m", ""];
    Some(Value {
        name: String::new(),
        symbol: String::new(),
        value,
        unit: UNITS.iter().find(|u| **u == unit)?,
    })
}

/// A value of a plugin in the unit it is read in.
pub fn amount(v: Option<f64>, unit: &str) -> String {
    let Some(value) = v else {
        return "–".into();
    };
    known(value, unit).map_or_else(|| format!("{value} {unit}"), |v| shown(&v))
}

/// What a verdict's clause finds and what it allows, each as [`amount`]
/// writes it; of a clause not kept with the digits that show it.
pub fn amounts(v: &Judged) -> [String; 2] {
    let of = |x: Option<f64>| x.and_then(|x| known(x, &v.unit));
    match (of(v.demand), of(v.limit)) {
        (Some(d), Some(l)) => shown_beside(&d, &l, v.kept != Some(false)),
        _ => [v.demand, v.limit].map(|x| amount(x, &v.unit)),
    }
}

/// Of `s`: "1.23 (own weight × 1)".
fn factors(s: &Calculated) -> Vec<String> {
    let mut out: Vec<(String, Vec<&str>)> = Vec::new();
    for c in &s.cases {
        let by = if c.factor == c.weight_factor {
            format!("× {}", c.factor)
        } else {
            format!(
                "× {}, the structure's own weight × {}",
                c.factor, c.weight_factor
            )
        };
        let by = if c.source.is_empty() {
            by
        } else {
            format!("{by} ({})", c.source)
        };
        match out.iter_mut().find(|(b, _)| *b == by) {
            Some((_, cases)) => cases.push(&c.case),
            None => out.push((by, vec![&c.case])),
        }
    }
    out.into_iter()
        .map(|(by, cases)| format!("loads {by}: {}", cases.join(", ")))
        .collect()
}

/// The check in lines for the terminal.
pub fn lines(c: &Checked) -> Vec<String> {
    let places = Places::of(&c.loads.feet);
    let mut out = vec![format!(
        "{} (plugin {} {}, {}): {}",
        c.title,
        c.plugin,
        c.version,
        c.method,
        outcome(c)
    )];
    for (title, all) in open(None, &c.loads, Some(c)).lists(false) {
        out.push(format!("  {title}: {}", all.len()));
        out.extend(all.iter().map(|l| format!("    {l}")));
    }
    for v in &c.verdicts {
        let of = [&v.situation, &v.case];
        let of: Vec<&str> = of.into_iter().flatten().map(String::as_str).collect();
        let limit = match (v.demand, v.limit) {
            (None, None) => String::new(),
            _ => {
                let [found, allowed] = amounts(v);
                format!(" ({found} of {allowed})")
            }
        };
        out.push(places.said(&format!(
            "  {} {}, {}: {}{}{limit}{}: {}",
            v.clause,
            v.title,
            v.place,
            kept(v),
            if v.usage.is_some() || v.no_resistance {
                format!(", {}", usage(v))
            } else {
                String::new()
            },
            if of.is_empty() {
                String::new()
            } else {
                format!(", {}", of.join(", "))
            },
            v.words
        )));
    }
    for s in &c.situations {
        for n in s.notes.iter().filter(|n| !n.contains(UNSAFE)) {
            let n = places.said(&format!("  {n}"));
            if !out.contains(&n) {
                out.push(n);
            }
        }
    }
    out
}

/// What is open, each thing once with where and when: what keeps it from
/// passing first.
fn what_is_open(doc: &mut Document, o: &Open) {
    if o.is_empty() {
        return;
    }
    if o.gaps.is_empty() {
        doc.para("Nothing is left open; what is said below stands all the same.");
    }
    let told = o.told().into_iter();
    doc.noted(told.map(|(c, p)| (c, o.to_settle(p, true))).collect());
}

fn section(doc: &mut Document, c: &Checked, o: &Open) {
    doc.h2(format!("Check by {}", c.title));
    doc.para(format!(
        "{}. Plugin {} {}, method {}.",
        outcome(c),
        c.plugin,
        c.version,
        c.method
    ));
    what_is_open(doc, o);
    let mut t = Table::new(vec![
        Column::text("Clause"),
        Column::text("What"),
        Column::text("Of"),
        Column::text("Situation"),
        Column::text("Load case"),
        Column::num("Demand"),
        Column::num("Limit"),
        Column::num("Usage"),
        Column::text("Verdict"),
        Column::text("How"),
    ])
    .saying();
    for v in &c.verdicts {
        let mut how = v.words.clone();
        if let Some(n) = &v.not_safe {
            how += &format!(". {n}");
        }
        let [found, allowed] = amounts(v);
        t.row_flagged(
            vec![
                v.clause.clone(),
                v.title.clone(),
                v.place.clone(),
                v.situation.clone().unwrap_or_default(),
                v.case.clone().unwrap_or_default(),
                found,
                allowed,
                usage(v),
                kept(v).into(),
                how,
            ],
            Flag::of(v.kept == Some(false), v.kept.is_none()),
        );
    }
    doc.table(t);
    for s in &c.situations {
        doc.h3(format!("Situation: {}", s.name));
        let mut said = vec![format!("For {}.", s.purpose)];
        said.extend(factors(s));
        if let Some(l) = s.rotation_limit {
            said.push(format!("largest rotation tan α = {l}"));
        }
        if s.resistance_divide_by != 1.0 {
            said.push(format!(
                "resistances ÷ {}: put on by the plugin when it judges, not in the results below",
                s.resistance_divide_by
            ));
        }
        said.extend(s.notes.iter().cloned());
        doc.list(said);
        if !s.changes.is_empty() {
            let mut t = Table::new(vec![
                Column::text("Of"),
                Column::text("Value"),
                Column::num("Given"),
                Column::num("Divided by"),
                Column::num("Calculated with"),
                Column::text("Clause"),
            ]);
            for x in &s.changes {
                t.row(vec![
                    x.of.clone(),
                    x.what.clone(),
                    x.given.clone(),
                    x.divided_by.to_string(),
                    x.taken.clone(),
                    x.source.clone(),
                ]);
            }
            doc.table(t);
        }
        match (&s.results, &s.not_calculated) {
            (Some(r), _) => doc.list(summary(r)),
            (None, why) => doc.para(format!(
                "Not calculated: {}.",
                why.as_deref().unwrap_or("no result")
            )),
        }
    }
}

/// How the structure and the ground settled together.
fn on_giving(doc: &mut Document, g: &OnGiving) {
    doc.h2("The structure on giving feet");
    doc.list(g.short());
    doc.para(CREEP);
    if !g.members.is_empty() {
        doc.para(format!(
            "Members used more than on feet that do not move: {}{}.",
            g.members.len(),
            if g.members.len() > MOST_CHANGED {
                format!(", the {MOST_CHANGED} changed most below")
            } else {
                String::new()
            }
        ));
        let mut t = Table::new(vec![
            Column::text("Member"),
            Column::num("Feet that do not move"),
            Column::num("Giving feet"),
            Column::text("Load case"),
            Column::text("Feet"),
        ]);
        for m in g.members.iter().take(MOST_CHANGED) {
            let [a, b] = [m.rigid, m.giving].map(MemberChange::percent);
            t.row(vec![
                m.member.clone(),
                a,
                b,
                m.case.clone(),
                short_state(&m.state).to_owned(),
            ]);
        }
        doc.table(t);
    }
    let mut t = Table::new(vec![
        Column::text("Load case"),
        Column::text("Foot"),
        Column::num("Lowest, mm"),
        Column::num("Highest, mm"),
        Column::num("To the side, mm"),
        Column::num("Tilt, °"),
    ]);
    for r in g.reach() {
        t.row(vec![
            r.case.to_owned(),
            r.foot.to_owned(),
            format!("{:.1}", 1e3 * r.up[0]),
            format!("{:.1}", 1e3 * r.up[1]),
            format!("{:.1}", 1e3 * r.aside),
            format!("{:.3}", r.tilt.to_degrees()),
        ]);
    }
    doc.para("How far the feet move, over all states (up is above 0, a settlement below):");
    doc.table(t);
}

/// The date of a report: today (UTC), as 2026-12-22.
pub fn today() -> String {
    let days = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs() / 86400);
    let (y, m, d) = ohl_core::time::civil_from_days(i64::try_from(days).unwrap_or(0));
    format!("{y}-{m:02}-{d:02}")
}

/// The report of a calculation with the checks before it; without any it
/// says that nothing is checked.
pub fn report(input: &Input, r: &Results, checks: &[Checked], date: &str) -> Document {
    report_headed(input, r, checks, date, &Head::default())
}

/// What a report has beside the calculation, and how much of that.
#[derive(Clone, Copy, Default)]
pub struct Head<'a> {
    /// What has to be known of its inputs first: files that say something
    /// else, …
    pub first: &'a [String],
    /// What came of the structure on giving feet, where it was solved on them.
    pub giving: Option<&'a OnGiving>,
    /// Its ground, where nobody confirmed it for the structure.
    pub not_confirmed: Option<&'a str>,
    /// The load cases it has.
    pub cases: LoadCases,
}

/// What somebody typed of what a report is made from: it stays as typed in it
/// ([`Document::take_marks_out`]). `structure`: the one behind the loads;
/// without it the names in their notes are not known, and those notes stay as
/// they are whole.
pub fn typed<'a>(
    input: &Input,
    structure: Option<&Structure>,
    norms: impl IntoIterator<Item = &'a Norm>,
) -> Typed {
    let mut out = Typed::default();
    out.add(input.foundation);
    out.add(input.ground);
    out.add(&input.rotation_limit);
    let Some(s) = structure else {
        out.add(input.loads);
        return out;
    };
    let l = input.loads;
    out.add(&l.structure);
    l.feet.iter().for_each(|f| out.add(&f.id));
    l.failed.iter().for_each(|f| out.add(&f.case));
    l.cases
        .iter()
        .for_each(|c| out.add(&[&c.case, &c.solve, &c.clause]));
    out.add_file(s.ask.text);
    out.add(&s.ask.table);
    out.add(&s.ask.behind.as_ref().map(|b| (b.recipes, b.line)));
    out.add(&s.ask.made.as_ref().map(|m| m.line));
    norms.into_iter().for_each(|n| out.add_file(&n.parameters));
    out
}

/// `path` for a report, the home folder as `~`: whose it is goes out with no
/// report.
pub fn without_home(path: &Path) -> String {
    let home = std::env::home_dir().filter(|h| h.parent().is_some());
    short_of(path, home.as_deref())
}

fn short_of(path: &Path, home: Option<&Path>) -> String {
    match home.and_then(|h| path.strip_prefix(h).ok()) {
        Some(rest) if rest.as_os_str().is_empty() => "~".into(),
        Some(rest) => Path::new("~").join(rest).display().to_string(),
        None => path.display().to_string(),
    }
}

/// The same with `head`.
pub fn report_headed(
    input: &Input,
    r: &Results,
    checks: &[Checked],
    date: &str,
    head: &Head,
) -> Document {
    let Head {
        first,
        giving,
        not_confirmed,
        cases,
    } = *head;
    let mut doc = begin(r, date);
    for f in first {
        doc.para(f.clone());
    }
    doc.para(if checks.is_empty() {
        NO_DESIGN_CODE
    } else {
        CALCULATOR
    });
    let places = (checks.iter()).fold(places_of(input), |p, c| p.keeping(&c.verdicts));
    places.line().into_iter().for_each(|l| doc.para(l));
    // (Before the verdicts: "kept" does not stand alone over a slope that
    // moves.)
    if let Some(s) = &r.slope {
        doc.para(format!("{}.", s.in_short(input.loads)));
    }
    for c in checks {
        let mut o = open(Some(r), input.loads, Some(c));
        not_confirmed.iter().for_each(|g| o.unconfirmed(g));
        section(&mut doc, c, &o);
    }
    if checks.is_empty() {
        let mut o = open(Some(r), input.loads, None);
        not_confirmed.iter().for_each(|g| o.unconfirmed(g));
        what_is_open(&mut doc, &o);
    }
    if let Some(g) = giving {
        on_giving(&mut doc, g);
    }
    with_places(&mut doc.blocks, &places);
    // (A verdict names its load case: its loads are there too.)
    let judged: Vec<&str> = (checks.iter())
        .flat_map(|c| &c.verdicts)
        .filter_map(|v| v.case.as_deref())
        .collect();
    calculation(&mut doc, input, r, cases, &judged);
    doc
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_path_in_a_report_does_not_say_whose_it_is() {
        let of = |p: &str| short_of(Path::new(p), Some(Path::new("/home/x")));
        assert_eq!(of("/home/x/a/b.ohl"), "~/a/b.ohl");
        assert_eq!(of("/home/x"), "~");
        assert_eq!(of("/home/xy/a"), "/home/xy/a");
        assert_eq!(short_of(Path::new("/a"), None), "/a");
    }

    #[test]
    fn a_clause_not_kept_never_reads_as_kept() {
        let of = |demand: f64, kept| Judged {
            clause: String::new(),
            title: String::new(),
            place: String::new(),
            situation: None,
            case: None,
            usage: Some(demand / 1e5),
            no_resistance: false,
            kept: Some(kept),
            demand: Some(demand),
            limit: Some(1e5),
            unit: "N".into(),
            words: String::new(),
            not_safe: None,
        };
        let over = of(100_020.0, false);
        assert_eq!(usage(&over), "100.02 %");
        assert_eq!(amounts(&over), ["100.02 kN", "100.00 kN"]);
        let held = of(99_980.0, true);
        assert_eq!(usage(&held), "100.0 %");
        assert_eq!(amounts(&held), ["100.0 kN", "100.0 kN"]);
        assert_eq!(MemberChange::percent(1.0002), "100.02 %");
        let none = Judged {
            limit: None,
            ..over
        };
        assert_eq!(amounts(&none), ["100.0 kN", "–"]);
    }
}
