// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The internal clearance report (roadmap O34 part 3, question e): the
//! rows of the internal clearance check — the conductors, jumpers and
//! strings' live parts at each structure against its members and grounded
//! shapes (Checks › Internal clearances, `ohl report internal`) — as one
//! printable page: the rules, every row in a table (those below their
//! requirement flagged), and at the worst rows and each rule's lowest a
//! **view to scale** looking along the line: the structure's members
//! round the part (the nearest flagged), the wires and strings there in
//! the row's case, the part's point, the nearest point of the structure,
//! the required distance as a circle and the distance found.
//!
//! Nothing is computed again: the rows are the check's, as its window and
//! `ohl internal` list them; the views are the check's own
//! ([`ohl_clearance::internal_view`]).

use std::fmt::Write as _;

use ohl_clearance::internal::{InternalReport, InternalRow, InternalRule};
use ohl_clearance::internal_view::InternalView;
use ohl_clearance::written::decimals;
use ohl_clearance::zone_cut::MAX_CUTS;
use ohl_document::{Column, Document, Judgement, Table};

use crate::figure::{Anchor, Frame, Labels, Style, ZONE_STYLE, around, found_words};
use crate::fmt;

/// What the report is made from.
#[derive(Clone, Copy)]
pub struct Inputs<'a> {
    /// The line checked (its structures rigid: said).
    pub line: &'a ohl_line::Line,
    /// The check's result.
    pub report: &'a InternalReport,
    /// The rules checked.
    pub rules: &'a [InternalRule],
    /// The views at its rows.
    pub views: &'a [InternalView],
    /// Where the check comes from, in words.
    pub source: &'a str,
}

/// A row's key: one row per rule, case, structure and part.
type Key<'a> = (usize, &'a str, &'a str, &'a ohl_clearance::internal::Part);

fn key(r: &InternalRow) -> Key<'_> {
    (r.rule, &r.case, &r.structure, &r.part)
}

/// Each row's view (its number from 1 and the view; none: not drawn), in
/// the rows' order.
///
/// Expected cost: the views by their rows' keys, then each row looked up
/// once (a logarithm).
pub fn drawings<'a>(inp: &Inputs<'a>) -> Vec<Option<(usize, &'a InternalView)>> {
    let by_row: std::collections::BTreeMap<Key<'a>, &'a InternalView> =
        inp.views.iter().map(|v| (key(&v.row), v)).collect();
    let mut n = 0;
    inp.report
        .rows
        .iter()
        .map(|r| {
            by_row.get(&key(r)).map(|v| {
                n += 1;
                (n, *v)
            })
        })
        .collect()
}

/// The rows' table (those below their requirement flagged).
pub fn table(inp: &Inputs<'_>, drawings: &[Option<(usize, &InternalView)>]) -> Table {
    let mut t = Table::new(vec![
        Column::num("Drawing"),
        Column::text("Status"),
        Column::text("Rule"),
        Column::text("Case"),
        Column::text("Structure"),
        Column::text("Part"),
        Column::text("Nearest"),
        Column::num("Found (m)"),
        Column::num("Required (m)"),
        Column::num("Margin (m)"),
        Column::text("To"),
        Column::num("Part X (m)"),
        Column::num("Part Y (m)"),
        Column::num("Part Z (m)"),
        Column::num("Member X (m)"),
        Column::num("Member Y (m)"),
        Column::num("Member Z (m)"),
    ])
    .saying();
    for (r, d) in inp.report.rows.iter().zip(drawings) {
        let k = decimals(r.distance, r.required, 3);
        t.row_flagged(
            vec![
                d.map_or(String::new(), |(k, _)| k.to_string()),
                if r.pass() { "keeps" } else { "below" }.into(),
                inp.rules
                    .get(r.rule)
                    .map_or(String::new(), InternalRule::label),
                r.case_words(),
                r.structure.clone(),
                r.part.to_string(),
                r.against(),
                fmt(r.distance, k),
                fmt(r.required, k),
                format!("{:+.k$}", r.distance - r.required),
                if r.to_surface {
                    "surface"
                } else {
                    "centre line"
                }
                .into(),
                fmt(r.at[0], 3),
                fmt(r.at[1], 3),
                fmt(r.at[2], 2),
                fmt(r.on_member[0], 3),
                fmt(r.on_member[1], 3),
                fmt(r.on_member[2], 2),
            ],
            !r.pass(),
        );
    }
    t
}

/// The report's verdict in one line, with how many notes below are not on
/// the safe side.
pub fn verdict(inp: &Inputs<'_>) -> String {
    crate::head_line(&in_words(inp), &not_safe(inp))
}

/// The verdict without its notes.
fn in_words(inp: &Inputs<'_>) -> String {
    let below = inp.report.failures().count();
    let structures = {
        let mut s: Vec<&str> = inp
            .report
            .rows
            .iter()
            .map(|r| r.structure.as_str())
            .collect();
        s.sort_unstable();
        s.dedup();
        s.len()
    };
    let drawn = inp.views.len();
    let incomplete = if inp.report.left_out() == 0 {
        ""
    } else {
        " (NOT ALL CHECKED: see below)"
    };
    if inp.report.rows.is_empty() {
        format!("no part with a rule at any structure: nothing compared{incomplete}")
    } else if below == 0 {
        format!(
            "every part keeps its distance at {structures} structure{} — {drawn} view{} drawn{incomplete}",
            if structures == 1 { "" } else { "s" },
            if drawn == 1 { "" } else { "s" }
        )
    } else {
        format!(
            "{below} part{} below a rule at {structures} structure{} checked — {drawn} view{} \
             drawn{incomplete}",
            if below == 1 { "" } else { "s" },
            if structures == 1 { "" } else { "s" },
            if drawn == 1 { "" } else { "s" }
        )
    }
}

/// How it is judged: it holds only where the check left nothing out.
pub fn judged(inp: &Inputs<'_>) -> Judgement {
    let said = not_safe(inp).into_iter().chain([verdict(inp)]);
    Judgement::of(
        inp.report.failures().next().is_some(),
        !inp.report.rows.is_empty(),
        said,
    )
}

/// How the report's values are defined (said in every report).
pub fn definitions(inp: &Inputs<'_>) -> Vec<String> {
    let mut out = vec![
        format!("Check: {}.", inp.source),
        "Found, required, margin: the check's own values, as its window and `ohl internal` list \
         them — the smallest distance of each part (a conductor near the structure, a jumper, a \
         string's wire point, a string's electrified shape) to the structure's members and the \
         grounded shapes, to their surfaces where known (To: surface), else to the member's \
         centre line (To: centre line — on the unsafe side, see below), less the wire's radius \
         (iced in a case with ice) and the most it lies off its polyline."
            .into(),
        "Status: below — under the rule's distance; keeps — at or above it.".into(),
        "Views: drawn to scale looking along the line's wire nearest the part (right is right) \
         inside a box round the part's point found: the structure's members there (grey; the \
         nearest orange), the wires (the part's own red) and strings (green) as solved in the \
         row's case, the part's point (red), the nearest point of the structure (×), the \
         distance between them (in space: drawn as seen) and the required distance as a circle \
         round the part's point — the sphere seen along the line: a member drawn inside it may \
         lie in front of or behind it."
            .into(),
    ];
    let below = inp.report.failures().count();
    if below > MAX_CUTS {
        out.push(format!(
            "Views drawn for the {MAX_CUTS} worst of the {below} rows below a rule (the most a \
             check keeps) and each rule's lowest; the table lists every row."
        ));
    }
    out
}

/// What is not on the safe side: the check's own notes so marked, the
/// rows measured to a member's centre line, the structures not checked.
pub fn not_safe(inp: &Inputs<'_>) -> Vec<String> {
    let r = inp.report;
    let mut out: Vec<String> = r
        .notes
        .iter()
        .filter(|n| crate::warns(n))
        .cloned()
        .collect();
    let centre = r
        .rows
        .iter()
        .filter(|x| !x.to_surface && !x.equipment)
        .count();
    if centre > 0 {
        out.push(format!(
            "NOT ON THE SAFE SIDE — {centre} row(s) measured to a member's centre line. Left \
             out: the member's size (its section has no profile in the section library). Why it \
             can be unsafe: the member's surface is nearer than its centre line, by up to half \
             its width. What makes it safe: give the members' sections a profile (the section \
             library), or keep a margin of half the widest member's width."
        ));
    }
    if !r.not_checked.is_empty() {
        out.push(format!(
            "NOT CHECKED: {} structure(s) — {}.",
            r.not_checked.len(),
            r.not_checked
                .iter()
                .take(20)
                .map(|(s, why)| format!("{s} ({why})"))
                .collect::<Vec<_>>()
                .join(", ")
                + if r.not_checked.len() > 20 {
                    ", …"
                } else {
                    ""
                }
        ));
    }
    out
}

/// The check's other notes.
pub fn notes(inp: &Inputs<'_>) -> Vec<String> {
    inp.report
        .notes
        .iter()
        .filter(|n| !crate::warns(n))
        .cloned()
        .collect()
}

/// The rules checked.
pub fn rules_table(rules: &[InternalRule]) -> Table {
    let mut t = Table::new(vec![
        Column::text("Rule"),
        Column::text("Weather cases"),
        Column::text("Voltages (kV)"),
        Column::text("Parts"),
        Column::num("Reach (m)"),
    ]);
    for r in rules {
        t.row(vec![
            r.label(),
            if r.cases.is_empty() {
                "every case".into()
            } else {
                r.cases.join(", ")
            },
            if r.voltages.is_empty() {
                "any".into()
            } else {
                r.voltages
                    .iter()
                    .map(|v| format!("{v}"))
                    .collect::<Vec<_>>()
                    .join(", ")
            },
            r.describe_parts(),
            fmt(r.reach, 1),
        ]);
    }
    t
}

/// The report as one printable document.
pub fn document(inp: &Inputs<'_>, title: &str, date: &str) -> Document {
    let drawings = drawings(inp);
    let mut d = Document::new("Internal clearance report", title, date);
    d.h2("What it holds");
    crate::head(&mut d, judged(inp), verdict(inp), &not_safe(inp));
    d.list(crate::without_marks(definitions(inp), inp.source));
    d.h2("Rules");
    d.table(rules_table(inp.rules));
    d.h2("Parts measured");
    d.table(table(inp, &drawings));
    let other = notes(inp);
    if !other.is_empty() {
        d.h2("Notes");
        d.list(other);
    }
    if !inp.views.is_empty() {
        d.h2("Views");
    }
    for (row, n) in inp.report.rows.iter().zip(&drawings) {
        let Some((n, view)) = n else {
            continue;
        };
        let rule = inp
            .rules
            .get(row.rule)
            .map_or(String::new(), InternalRule::label);
        let k = decimals(row.distance, row.required, 3);
        d.h3(format!(
            "{n}. {} {} — {rule}: {} m, required {} m ({:+.k$} m){}",
            row.structure,
            row.part,
            fmt(row.distance, k),
            fmt(row.required, k),
            row.distance - row.required,
            if view.below {
                ""
            } else {
                " — the rule's lowest"
            }
        ));
        d.para(caption(row));
        d.figure(svg(view), legend(view));
    }
    d
}

/// The words over a view.
fn caption(row: &InternalRow) -> String {
    let against = match row.against() {
        a if a.is_empty() => "the structure's body".to_owned(),
        a if row.equipment => a,
        a => format!("member {a}"),
    };
    format!(
        "Structure {}, {} in case {}: nearest {against}, to its {}. Part point ({}, {}, {}), \
         structure point ({}, {}, {}).",
        row.structure,
        row.part,
        row.case_words(),
        if row.to_surface {
            "surface"
        } else {
            "centre line (its size not counted: on the unsafe side)"
        },
        fmt(row.at[0], 2),
        fmt(row.at[1], 2),
        fmt(row.at[2], 2),
        fmt(row.on_member[0], 2),
        fmt(row.on_member[1], 2),
        fmt(row.on_member[2], 2),
    )
}

/// The words under a view.
fn legend(v: &InternalView) -> String {
    format!(
        "Looking along the line, to scale, a box ±{} m round the part's point. Grey: the \
         structure's members (orange: the nearest); red line: the part's wire; dark lines: \
         the other wires; green: the strings; red dot: the part's point; ×: the structure's \
         nearest point; red circle: the required distance round the part's point.",
        fmt(v.half, 0)
    )
}

/// The view as an SVG element (to scale, no external reference); its
/// labels clear of each other and of the lines ([`Labels`]).
pub fn svg(v: &InternalView) -> String {
    let row = &v.row;
    let (h, z) = (v.half, row.at[2]);
    let frame = Frame::new((-h, h), (z - h, z + h));
    let (x, y) = (|u: f64| frame.x(u), |z: f64| frame.y(z));
    let px = |p: [f64; 2]| [x(p[0]), y(p[1])];
    let mut o = String::new();
    let mut labels = Labels::new(&frame);
    frame.open(&mut o, "across (m), right looking along the line");
    let mut line = |o: &mut String, a: [f64; 2], b: [f64; 2], style: &str| {
        let (a, b) = (px(a), px(b));
        let _ = write!(
            o,
            "<line x1=\"{:.1}\" y1=\"{:.1}\" x2=\"{:.1}\" y2=\"{:.1}\" {style}/>",
            a[0], a[1], b[0], b[1]
        );
        labels.line(a, b);
    };
    // The members, the nearest last (on top).
    for nearest in [false, true] {
        let style = if nearest {
            "stroke=\"#e67e22\" stroke-width=\"3\""
        } else {
            "stroke=\"#8a8a8a\" stroke-width=\"1.2\""
        };
        for (s, _) in v.members.iter().filter(|(_, n)| *n == nearest) {
            line(&mut o, v.uz(s[0]), v.uz(s[1]), style);
        }
    }
    // The strings, the wires (the part's own last).
    for s in &v.strings {
        line(
            &mut o,
            v.uz(s[0]),
            v.uz(s[1]),
            "stroke=\"#2e7d32\" stroke-width=\"2\"",
        );
    }
    for own in [false, true] {
        let style = if own {
            "stroke=\"#d32f2f\" stroke-width=\"2\""
        } else {
            "stroke=\"#333\" stroke-width=\"1.2\""
        };
        for (points, _) in v.wires.iter().filter(|(_, m)| *m == own) {
            let pts: Vec<[f64; 2]> = points.iter().map(|p| px(v.uz(*p))).collect();
            let mut text = String::new();
            for p in &pts {
                let _ = write!(text, "{:.1},{:.1} ", p[0], p[1]);
            }
            let _ = write!(o, "<polyline points=\"{text}\" fill=\"none\" {style}/>");
            labels.polyline(&pts);
        }
    }
    // The required distance round the part's point.
    let a = v.uz(row.at);
    let _ = write!(
        o,
        "<circle cx=\"{:.1}\" cy=\"{:.1}\" r=\"{:.1}\" {ZONE_STYLE}/>",
        x(a[0]),
        y(a[1]),
        row.required.max(0.0) * frame.s
    );
    // The structure's nearest point and the part's point: their marks
    // before the words.
    let m = v.uz(row.on_member);
    let (tp, ap) = (px(m), px(a));
    labels.mark(tp, 5.0);
    labels.mark(ap, 4.5);
    let _ = write!(
        o,
        "<path d=\"M{:.1} {:.1}L{:.1} {:.1}M{:.1} {:.1}L{:.1} {:.1}\" stroke=\"#6a1b9a\" \
         stroke-width=\"2\"/><circle cx=\"{:.1}\" cy=\"{:.1}\" r=\"4.5\" fill=\"{}\" \
         stroke=\"#fff\" stroke-width=\"1\"/>",
        tp[0] - 5.0,
        tp[1] - 5.0,
        tp[0] + 5.0,
        tp[1] + 5.0,
        tp[0] - 5.0,
        tp[1] + 5.0,
        tp[0] + 5.0,
        tp[1] - 5.0,
        ap[0],
        ap[1],
        if row.pass() { "#1e63b4" } else { "#d32f2f" },
    );
    frame.distance(
        &mut o,
        &mut labels,
        a,
        m,
        &found_words(row.distance, row.required),
        !row.pass(),
        row.required.max(0.0),
    );
    let mut spots = around(ap, 7.0);
    // Below left first, as before the labels were placed.
    spots.insert(0, (ap[0] - 7.0, ap[1] + 14.0, Anchor::End));
    labels.place(
        &mut o,
        &spots,
        &row.part.to_string(),
        Style {
            bold: true,
            fill: "#000",
            size: 10.0,
        },
    );
    o.push_str("</svg>");
    o
}

#[cfg(test)]
mod tests {
    use super::*;
    use ohl_clearance::internal::Part;

    fn row(rule: usize, structure: &str, distance: f64) -> InternalRow {
        InternalRow {
            rule,
            case: "everyday".into(),
            structure: structure.into(),
            part: Part::Conductor {
                section: "S1".into(),
                span: 0,
            },
            member: Some("M7".into()),
            equipment: false,
            grounded: None,
            distance,
            required: 1.5,
            to_surface: true,
            at: [10.0, 0.0, 30.0],
            on_member: [10.0, 0.8, 31.0],
            under: None,
        }
    }

    /// The table holds every row as the check gives it, the views numbered
    /// in the rows' order; the page draws each view once.
    #[test]
    fn the_report_holds_the_checks_rows_as_they_are() {
        let (line, _, _) = crate::tests::example();
        let report = InternalReport {
            rows: vec![row(0, "T2", 1.2), row(0, "T3", 1.9), row(1, "T2", 2.5)],
            not_checked: vec![("T1".into(), "level 1: no body".into())],
            notes: Vec::new(),
        };
        let rules = vec![InternalRule::blank("Tight"), InternalRule::blank("Loose")];
        let view = |r: &InternalRow, below: bool| InternalView {
            row: r.clone(),
            below,
            along: [1.0, 0.0],
            half: 6.0,
            members: vec![([[9.0, 0.8, 25.0], [11.0, 0.8, 35.0]], true)],
            wires: vec![(vec![[4.0, 0.0, 30.0], [16.0, 0.0, 30.0]], true)],
            strings: Vec::new(),
        };
        // As internal_view::wanted picks them: the row below, rule 1's
        // lowest.
        let views = vec![view(&report.rows[0], true), view(&report.rows[2], false)];
        let inp = Inputs {
            line: &line,
            report: &report,
            rules: &rules,
            views: &views,
            source: "test",
        };
        let d = drawings(&inp);
        assert_eq!(
            d.iter().map(|x| x.map(|(n, _)| n)).collect::<Vec<_>>(),
            vec![Some(1), None, Some(2)]
        );
        let t = table(&inp, &d);
        assert_eq!(t.rows.len(), 3);
        assert_eq!(t.rows.iter().filter(|x| x.1.is_set()).count(), 1);
        let html = document(&inp, "Example", "2026-12-12").html();
        assert_eq!(html.matches("<svg ").count(), 2);
        assert!(html.contains("1.20 m &lt; 1.50 m"), "the view's words");
        assert!(html.contains("NOT CHECKED: 1 structure(s)"));
        assert!(!html.contains("http"));
        assert!(verdict(&inp).starts_with("1 part below a rule at 2 structures"));
    }
}
