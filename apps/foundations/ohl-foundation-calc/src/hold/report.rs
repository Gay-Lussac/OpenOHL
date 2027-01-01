// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! What is inside the concrete in the summary and the report: how the leg is
//! held, and what the concrete and its bars take ([`crate::sections`]).

use ohl_document::{Column, Document, Table};

use crate::report::{FOOT, LoadCases, UNSAFE, assumed, shown, values};
use crate::result::{CaseResult, InsideResult, MethodResult, Value};
use crate::{hold, sections};

/// What governs `m`, in words: its first value, and the load cases without an
/// answer.
pub fn largest(m: &MethodResult) -> String {
    let open = m.cases.iter().filter(|c| c.open.is_some()).count();
    let open = match open {
        0 => String::new(),
        n => format!("no answer in {n} load cases"),
    };
    let first = (m.governing).and_then(|k| m.cases[k].values.first());
    match (first, open.is_empty()) {
        (Some(v), true) => shown(v),
        (Some(v), false) => format!("{}; {open}", shown(v)),
        (None, true) => "in no load case".into(),
        (None, false) => open,
    }
}

/// One line per foot and method.
pub(crate) fn summary(all: &[InsideResult]) -> Vec<String> {
    let several = all.len() > 1;
    (all.iter())
        .flat_map(|f| f.methods.iter().map(move |m| (f, m)))
        .map(|(f, m)| {
            if several {
                format!("foot {}: {}", f.foot, line(m))
            } else {
                line(m)
            }
        })
        .collect()
}

/// What governs `m`, with its title and the load case.
pub(crate) fn line(m: &MethodResult) -> String {
    if !m.missing.is_empty() {
        return format!("{}: not calculated: {}", m.title, m.missing.join("; "));
    }
    let Some(c) = m.governing.map(|k| &m.cases[k]) else {
        return format!("{}: {}", m.title, largest(m));
    };
    let what = c.values.first().map_or("", |v| &v.name);
    let mut out = format!("{}: {}: {what} {}", m.title, c.title, largest(m));
    // (Why it is so high, beside it.)
    if c.notes.iter().any(|n| n == sections::UNLIKE)
        && let Some(mean) = c.values.iter().find(|v| v.symbol == "τ_m")
    {
        out += &format!(
            "; {} in the mean over the section: some of its piles push, others pull",
            shown(mean)
        );
    }
    out
}

/// Each note of the load cases of `feet` once, with where it is said; those
/// said everywhere, or where there is one place only, without.
fn notes(feet: &[(&str, &MethodResult)]) -> Vec<String> {
    let all = || (feet.iter()).flat_map(|(f, m)| m.cases.iter().map(move |c| (*f, c)));
    let places = all().count();
    let mut out: Vec<(&str, String, usize)> = Vec::new();
    for (foot, c) in all() {
        for n in c.open.iter().chain(&c.notes) {
            match out.iter_mut().find(|(of, ..)| of == n) {
                Some((.., more)) => *more += 1,
                None if feet.len() > 1 => {
                    out.push((n.as_str(), format!("foot {foot}, {}", c.title), 1));
                }
                None => out.push((n.as_str(), c.title.clone(), 1)),
            }
        }
    }
    (out.into_iter())
        .map(|(n, first, times)| {
            let at = match times {
                k if k >= places => return n.to_owned(),
                1 => first,
                k => format!("{first} and {} more", k - 1),
            };
            match n.strip_prefix(UNSAFE).and_then(|r| r.strip_prefix(": ")) {
                Some(rest) => format!("{UNSAFE}: {at}: {rest}"),
                None => format!("{at}: {n}"),
            }
        })
        .collect()
}

/// Every method once, all feet below each other.
pub(crate) fn section(doc: &mut Document, all: &[InsideResult], which: LoadCases) {
    let two = [
        (hold::TITLE, "How the leg is held in the concrete"),
        (sections::TITLE, "What the concrete and its bars take"),
    ];
    for (title, heading) in two {
        chapter(doc, all, title, heading, which);
    }
}

fn chapter(doc: &mut Document, all: &[InsideResult], title: &str, heading: &str, which: LoadCases) {
    let Some(first) = all.first() else { return };
    let methods = || (first.methods.iter().enumerate()).filter(|(_, m)| m.title.starts_with(title));
    if methods().next().is_none() {
        return;
    }
    doc.h2(heading);
    doc.para(
        "Forces and stresses for whoever designs these parts: nothing here is compared with a \
         strength.",
    );
    for (k, m) in methods() {
        doc.h3(m.title);
        doc.note(format!("Source: {}.", m.source));
        let feet: Vec<(&str, &MethodResult)> = (all.iter())
            .filter_map(|f| Some((f.foot.as_str(), f.methods.get(k)?)))
            .collect();
        for (foot, m) in &feet {
            if !m.missing.is_empty() {
                doc.para(format!(
                    "Foot {foot}: not calculated: {}.",
                    m.missing.join("; ")
                ));
            } else if !m.inputs.is_empty() {
                doc.para(format!("Foot {foot}: {}.", values(&m.inputs)));
            }
        }
        if let Some(t) = cases(&feet, which) {
            doc.table(t);
        }
        if let Some(t) = pieces(&feet) {
            doc.para("What each piece takes in the load case that governs its foot:");
            doc.table(t);
        }
        if let Some(t) = along(&feet) {
            doc.para("The forces along it in the load case that governs its foot:");
            doc.table(t);
        }
        let notes = notes(&feet);
        if !notes.is_empty() {
            doc.list(notes);
        }
        assumed(doc, m);
    }
}

/// The values of the load cases `which`, a column each.
fn cases(feet: &[(&str, &MethodResult)], which: LoadCases) -> Option<Table> {
    let all = || {
        (feet.iter()).flat_map(|(f, m)| {
            let cases = (m.cases.iter().enumerate()).filter(move |(k, _)| which.has(m, *k));
            cases.map(move |c| (f, m, c))
        })
    };
    let mut heads: Vec<&Value> = Vec::new();
    for v in all().flat_map(|(.., (_, c))| &c.values) {
        if !heads.iter().any(|h| h.symbol == v.symbol) {
            heads.push(v);
        }
    }
    if heads.is_empty() {
        return None;
    }
    let mut columns = vec![Column::text(FOOT), Column::text("Load case")];
    columns.extend((heads.iter()).map(|v| Column::num(format!("{} {}", v.name, v.symbol))));
    columns.push(Column::num("Demand / tests"));
    let compared = all().any(|(.., (_, c))| c.ratio.is_some());
    if !compared {
        columns.pop();
    }
    let mut t = Table::new(columns);
    for (foot, m, (k, c)) in all() {
        let mut title = c.title.clone();
        if m.governing == Some(k) {
            title += " (governs)";
        }
        let mut row = vec![(*foot).to_owned(), title];
        let of = |h: &&Value| c.values.iter().find(|v| v.symbol == h.symbol);
        row.extend(heads.iter().map(|h| of(h).map_or("\u{2013}".into(), shown)));
        if compared {
            row.push(c.ratio.map_or("\u{2013}".into(), crate::report::beside_one));
        }
        t.row(row);
    }
    Some(t)
}

fn pieces(feet: &[(&str, &MethodResult)]) -> Option<Table> {
    let governs = |m: &&MethodResult| -> Option<CaseResult> { Some(m.cases[m.governing?].clone()) };
    let mut t = Table::new(vec![
        Column::text(FOOT),
        Column::text("Piece"),
        Column::num("Pull (kN)"),
        Column::num("Across (kN)"),
        Column::num("On the concrete (MPa)"),
    ]);
    for (foot, m) in feet {
        for p in governs(m).iter().flat_map(|c| &c.parts) {
            let kn = |v: f64| format!("{:.1}", v / 1e3 + 0.0);
            t.row(vec![
                (*foot).to_owned(),
                format!(
                    "{} {}{}",
                    p.what.words(),
                    p.number,
                    if p.governs { " (governs)" } else { "" }
                ),
                kn(p.pull),
                kn(p.shear),
                p.pressure
                    .map_or("\u{2013}".into(), |v| format!("{:.2}", v / 1e6)),
            ]);
        }
    }
    (!t.rows.is_empty()).then_some(t)
}

/// The forces in the sections of what governs.
fn along(feet: &[(&str, &MethodResult)]) -> Option<Table> {
    let mut t = Table::new(vec![
        Column::text(FOOT),
        Column::num("At (m)"),
        Column::num("Axial force N, pulled above 0 (kN)"),
        Column::num("Shear force V (kN)"),
        Column::num("Bending moment M (kN m)"),
    ]);
    for (foot, m) in feet {
        for s in (m.governing.iter()).flat_map(|k| &m.cases[*k].along) {
            let k = |v: f64| format!("{:.1}", v / 1e3 + 0.0);
            t.row(vec![
                (*foot).to_owned(),
                format!("{:.2}", s.at),
                k(s.axial),
                k(s.shear),
                k(s.moment),
            ]);
        }
    }
    (!t.rows.is_empty()).then_some(t)
}
