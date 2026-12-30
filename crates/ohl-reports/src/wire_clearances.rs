// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The wire clearance report (roadmap O34 part 3, question e): the
//! findings of the wire clearance check — between the wires of the line
//! (crossings, parallel circuits), to other lines' wires, to the ground,
//! LiDAR points and exclusion zones by the rules of a rule file (Checks ›
//! Wire clearances, `ohl report wires`) — as one printable page: the
//! rules with their lowest clearance, the findings below their
//! requirement in a table, and per finding a **cross-section** at its
//! place drawn to scale: the wire found square to its plane, the other
//! wire of a pair in its own case and wind (where it crosses the plane and
//! its piece near it), the other wires crossing there, the ground, the
//! required zone, the distance and the required value written.
//!
//! Nothing is computed again: the findings, distances and required values
//! are the check's, as its window lists them; the drawings are the
//! check's own cross-sections ([`ohl_clearance::wire_cut`]).

use std::fmt::Write as _;

use ohl_clearance::wire_cut::WireCut;
use ohl_clearance::written::decimals;
use ohl_clearance::zone_cut::MAX_CUTS;
use ohl_document::{Column, Document, Judgement, Table};
use ohl_line::Line;

use crate::clearances::target_name;
use crate::figure::{Frame, Labels, NOT_SOLVED, Style, ZONE_STYLE, around, found_words, not_drawn};
use crate::fmt;

/// One finding as the check gives it.
#[derive(Debug, Clone, PartialEq)]
pub struct Finding {
    /// The rule's name.
    pub rule: String,
    /// `vertical` or `radial`.
    pub measure: String,
    /// The wire: its section (`jumper:<id>` for a jumper) and span.
    pub wire: (String, usize),
    /// The other wire of a pair (its section, `<line>:<section>` for
    /// another line's, and span).
    pub other: Option<(String, usize)>,
    /// Where it was found: the case and its wind, a case pair.
    pub case: String,
    /// The clearance found, m.
    pub distance: f64,
    /// The clearance required, m.
    pub required: f64,
    /// The wire's end of the distance drawn (a vertical clearance:
    /// straight over the target).
    pub at: [f64; 3],
    /// The target point (on the other wire for a pair).
    pub target: [f64; 3],
    /// The LiDAR class of a point target.
    pub class: Option<u8>,
    /// Pieces (or points) below the rule, at the position that governs
    /// (none: not counted, `ohl line`'s envelope).
    pub count: Option<u64>,
    /// A screen rule's band in plan, m.
    pub band: Option<f64>,
    /// The wind positions (and case pairs) below the rule.
    pub positions: usize,
    /// Its cross-section (none: past the most drawn).
    pub cut: Option<WireCut>,
}

/// What the report is made from.
#[derive(Clone, Copy)]
pub struct Inputs<'a> {
    /// The line checked.
    pub line: &'a Line,
    /// The findings, worst first (as the check lists them).
    pub findings: &'a [Finding],
    /// Per rule its lowest clearances in words.
    pub rules: &'a [(String, String)],
    /// The check's notes (those marked NOT ON THE SAFE SIDE or NOT
    /// CHECKED among them).
    pub notes: &'a [String],
    /// Why it is not complete ("NOT ALL CHECKED: …").
    pub not_all_checked: &'a [String],
    /// The LiDAR classes' names: (class, name).
    pub classes: &'a [(u8, String)],
    /// The weather cases checked, in words.
    pub cases: &'a str,
    /// Where the check comes from, in words.
    pub source: &'a str,
}

/// A row of the findings' table.
#[derive(Debug, Clone, PartialEq)]
pub struct Row {
    /// The number of its cross-section (none: not drawn).
    pub drawing: Option<usize>,
    /// The rule's name.
    pub rule: String,
    /// `vertical` or `radial`.
    pub measure: String,
    /// `S1 span 2`, `jumper J1`.
    pub wire: String,
    /// The structures at its ends.
    pub from: String,
    /// See `from`.
    pub to: String,
    /// Its circuit and phase.
    pub circuit: String,
    /// See `circuit`.
    pub phase: String,
    /// The target in words: the other wire, the ground, a LiDAR class.
    pub target: String,
    /// Where it was found.
    pub case: String,
    /// Found, m.
    pub found: f64,
    /// Required, m.
    pub required: f64,
    /// Pieces or points too close, in words.
    pub count: String,
    /// The wind positions below the rule.
    pub positions: usize,
    /// The wire's end of the distance and the target.
    pub at: [f64; 3],
    /// See `at`.
    pub target_point: [f64; 3],
}

impl Row {
    /// The margin, m: found less required.
    pub fn margin(&self) -> f64 {
        self.found - self.required
    }
}

/// "S1 span 2", "jumper J1", "other:S3 span 1".
pub fn wire_name((section, span): &(String, usize)) -> String {
    match section.strip_prefix("jumper:") {
        Some(j) => format!("jumper {j}"),
        None => format!("{section} span {}", span + 1),
    }
}

/// The table's rows, with the number of each one's cross-section.
///
/// Expected cost: linear in the findings (the line's sections looked up
/// by id through its indexed lookups).
pub fn rows(inp: &Inputs<'_>) -> Vec<Row> {
    ohl_line::lookups::indexed(inp.line, None, || rows_in(inp))
}

/// [`rows`], the line's lookups open.
fn rows_in(inp: &Inputs<'_>) -> Vec<Row> {
    let mut drawn = 0;
    inp.findings
        .iter()
        .map(|f| {
            let drawing = f.cut.as_ref().map(|_| {
                drawn += 1;
                drawn
            });
            row(inp.line, f, drawing, inp.classes)
        })
        .collect()
}

/// Finding `f` of `line` as a row, `drawing` the number of its
/// cross-section.
pub(crate) fn row(
    line: &Line,
    f: &Finding,
    drawing: Option<usize>,
    classes: &[(u8, String)],
) -> Row {
    let (section, span) = (&f.wire.0, f.wire.1);
    let (from, to, circuit, phase) = match section.strip_prefix("jumper:") {
        Some(_) => Default::default(),
        None => {
            let [a, b] = line.span_structures(section, span);
            let (c, p) = (line.section_by_id(section)).map_or_else(Default::default, |s| {
                (s.circuit_name.clone(), s.phase_label.clone())
            });
            (a, b, c, p)
        }
    };
    let count = f.count.map_or(String::new(), |n| {
        let unit = match (f.class, n) {
            (Some(_), 1) => "point",
            (Some(_), _) => "points",
            (None, 1) => "piece",
            (None, _) => "pieces",
        };
        format!("{n} {unit}")
    });
    Row {
        drawing,
        rule: f.rule.clone(),
        measure: f.measure.clone(),
        wire: wire_name(&f.wire),
        from,
        to,
        circuit,
        phase,
        target: match &f.other {
            Some(o) => wire_name(o),
            None => target_name(f.class, classes),
        },
        case: f.case.clone(),
        found: f.distance,
        required: f.required,
        count,
        positions: f.positions,
        at: f.at,
        target_point: f.target,
    }
}

/// The findings' table (every row below its requirement: flagged).
pub fn table(rows: &[Row]) -> Table {
    let mut t = Table::new(vec![
        Column::num("Drawing"),
        Column::text("Rule"),
        Column::text("Measure"),
        Column::text("Wire"),
        Column::text("From"),
        Column::text("To"),
        Column::text("Circuit"),
        Column::text("Phase"),
        Column::text("Target"),
        Column::text("Case and wind"),
        Column::num("Found (m)"),
        Column::num("Required (m)"),
        Column::num("Margin (m)"),
        Column::text("Too close"),
        Column::num("Positions below"),
        Column::num("Wire X (m)"),
        Column::num("Wire Y (m)"),
        Column::num("Wire Z (m)"),
        Column::num("Target X (m)"),
        Column::num("Target Y (m)"),
        Column::num("Target Z (m)"),
    ]);
    for r in rows {
        let d = decimals(r.found, r.required, 2);
        t.row_flagged(
            vec![
                r.drawing.map_or(String::new(), |k| k.to_string()),
                r.rule.clone(),
                r.measure.clone(),
                r.wire.clone(),
                r.from.clone(),
                r.to.clone(),
                r.circuit.clone(),
                r.phase.clone(),
                r.target.clone(),
                r.case.clone(),
                fmt(r.found, d),
                fmt(r.required, d),
                format!("{:+.d$}", r.margin()),
                r.count.clone(),
                r.positions.to_string(),
                fmt(r.at[0], 3),
                fmt(r.at[1], 3),
                fmt(r.at[2], 2),
                fmt(r.target_point[0], 3),
                fmt(r.target_point[1], 3),
                fmt(r.target_point[2], 2),
            ],
            r.found < r.required,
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
    let n = inp.findings.len();
    let drawn = inp.findings.iter().filter(|f| f.cut.is_some()).count();
    let incomplete = if inp.not_all_checked.is_empty() {
        ""
    } else {
        " (not all checked: see below)"
    };
    if n == 0 && inp.rules.is_empty() {
        format!("nothing within reach of the rules: no distance compared{incomplete}")
    } else if n == 0 {
        format!("every wire keeps its rules' clearances{incomplete}")
    } else {
        format!(
            "{n} clearance{} below a rule — {drawn} cross-section{} drawn{incomplete}",
            if n == 1 { "" } else { "s" },
            if drawn == 1 { "" } else { "s" }
        )
    }
}

/// How it is judged: it holds only where the check left nothing out.
pub fn judged(inp: &Inputs<'_>) -> Judgement {
    let said = not_safe(inp).into_iter().chain([verdict(inp)]);
    // (No distance within reach of a rule: none was compared.)
    Judgement::of(!inp.findings.is_empty(), !inp.rules.is_empty(), said)
}

/// How the report's values are defined (said in every report).
pub fn definitions(inp: &Inputs<'_>) -> Vec<String> {
    let mut out = vec![
        format!("Check: {}, {}.", inp.source, inp.cases),
        "Found, required, margin: the check's own values, as its window lists them — the \
         lowest over the wind positions (and case pairs) of each rule, measure and wire (pair), \
         to the wires' surfaces (their radius, iced in a case with ice, and the most each lies \
         off its polyline taken off); a screen rule: the distance in plan and its band."
            .into(),
        "Cross-sections: drawn to scale in the vertical plane through the wire point found, \
         square to the wire there in plan, looking along it (right is right): the wire found \
         (red), the other wire of a pair in its own case and wind (blue: its piece within 10 m \
         of the plane, seen along the wire, and a dot where it crosses the plane), the other \
         wires crossing the plane in the finding's wind position (dots), the target (×), the \
         ground along the plane, the required zone (red, drawn from the wire's centre line: a \
         vertical rule's zone across, a radial rule's circle, a screen's band) and the distance \
         as the check measured it (in space: drawn between the two points as seen along the \
         wire)."
            .into(),
    ];
    let drawn = inp.findings.iter().filter(|f| f.cut.is_some()).count();
    if inp.findings.len() > drawn {
        out.push(format!(
            "Cross-sections drawn for the {drawn} worst of the {} findings (at most {MAX_CUTS}, \
             the most a check keeps); the table lists every finding.",
            inp.findings.len()
        ));
    }
    if inp
        .findings
        .iter()
        .any(|f| f.cut.as_ref().is_some_and(|c| c.swing))
    {
        out.push(
            "A finding on the swing arc between the blowouts: its two wires drawn at the swing \
             found; the other wires' positions at that swing are not kept (not drawn)."
                .into(),
        );
    }
    out
}

/// What is not on the safe side or not checked: the check's own notes so
/// marked, the structures rigid in the wire solve.
pub fn not_safe(inp: &Inputs<'_>) -> Vec<String> {
    let mut out: Vec<String> = inp.not_all_checked.to_vec();
    out.extend(inp.notes.iter().filter(|n| crate::warns(n)).cloned());
    let rigid = ohl_clearance::rigid_structures(inp.line);
    if !out.contains(&rigid) {
        out.push(rigid);
    }
    out
}

/// The check's other notes.
pub fn notes(inp: &Inputs<'_>) -> Vec<String> {
    inp.notes
        .iter()
        .filter(|n| !crate::warns(n))
        .cloned()
        .collect()
}

/// The rules with their lowest clearances.
pub fn rules_table(inp: &Inputs<'_>) -> Table {
    let mut t = Table::new(vec![Column::text("Rule"), Column::text("Lowest found")]);
    for (name, words) in inp.rules {
        t.row(vec![name.clone(), words.clone()]);
    }
    t
}

/// The report as one printable document.
pub fn document(inp: &Inputs<'_>, title: &str, date: &str) -> Document {
    let rows = rows(inp);
    let mut d = Document::new("Wire clearance report", title, date);
    d.h2("What it holds");
    crate::head(&mut d, judged(inp), verdict(inp), &not_safe(inp));
    d.list(definitions(inp));
    d.h2("Rules");
    d.table(rules_table(inp));
    d.h2("Findings");
    d.table(table(&rows));
    let other = notes(inp);
    if !other.is_empty() {
        d.h2("Notes");
        d.list(other);
    }
    if rows.iter().any(|r| r.drawing.is_some()) {
        d.h2("Cross-sections");
    }
    for (row, f) in rows.iter().zip(inp.findings) {
        let (Some(n), Some(cut)) = (row.drawing, f.cut.as_ref()) else {
            continue;
        };
        let k = decimals(row.found, row.required, 2);
        d.h3(format!(
            "{n}. {} — {}: {} m, required {} m ({:+.k$} m)",
            row.wire,
            row.rule,
            fmt(row.found, k),
            fmt(row.required, k),
            row.margin()
        ));
        d.para(caption(row, cut));
        let (drawing, words) = figure(cut, f, row);
        d.figure(drawing, words);
    }
    d
}

/// The words over a cross-section: where, in which case, to what.
pub(crate) fn caption(row: &Row, cut: &WireCut) -> String {
    let ends = if row.from.is_empty() {
        String::new()
    } else {
        format!(" between {} and {}", row.from, row.to)
    };
    let circuit = if row.circuit.is_empty() {
        String::new()
    } else {
        format!(", circuit {} phase {}", row.circuit, row.phase)
    };
    let off = cut.off(row.target_point);
    let off = if off.abs() >= 0.05 {
        format!(
            " The target lies {} m {} the plane drawn.",
            fmt(off.abs(), 2),
            if off > 0.0 { "ahead of" } else { "behind" }
        )
    } else {
        String::new()
    };
    format!(
        "{}{ends}{circuit}: {} clearance to {}. {}. Wire point ({}, {}, {}), target ({}, {}, \
         {}).{off}",
        row.wire,
        row.measure,
        row.target,
        row.case,
        fmt(cut.origin[0], 2),
        fmt(cut.origin[1], 2),
        fmt(cut.origin[2], 2),
        fmt(row.target_point[0], 2),
        fmt(row.target_point[1], 2),
        fmt(row.target_point[2], 2),
    )
}

/// The words under a cross-section (drawn in `frame`).
fn legend(cut: &WireCut, f: &Finding, frame: &Frame) -> String {
    let zone = match (cut.zone_width, f.band) {
        (Some(b), Some(_)) => format!("the screen's band ±{} m in plan", fmt(b, 2)),
        (Some(w), None) => format!(
            "the vertical zone: ±{} m across, the required distance deep",
            fmt(w, 2)
        ),
        (None, _) => "the radial zone: the required distance round the wire".into(),
    };
    let other = if f.other.is_some() {
        "; blue: the other wire (its piece near the plane, a dot where it crosses it)"
    } else {
        ""
    };
    // (Not kept for every finding: [`WireCut::surroundings`].)
    let crossing = if cut.surroundings {
        "; dots: the wires of this line crossing here"
    } else {
        ""
    };
    let ground = if cut.ground.is_empty() {
        ""
    } else {
        "; brown: the ground"
    };
    let left_out = frame
        .break_words()
        .map_or(String::new(), |w| format!(" {w}"));
    let not = not_drawn(&[
        ("other wires", !cut.surroundings),
        (NOT_SOLVED, cut.surroundings && cut.part),
    ]);
    format!(
        "Looking along the wire, to scale, ±{} m across. Red dot: the wire point \
         found{crossing}{other}; ×: the target{ground}; red area: {zone}.{not}{left_out}",
        fmt(cut.half_width, 0)
    )
}

/// The frame of a cross-section: across its half width; up, the heights
/// of the wire point, the target, the required zone, the wires crossing,
/// the other wire's piece and the ground's top 40 m (lower ground along
/// the frame's bottom) — a long empty height between them left out
/// ([`Frame::fitted`]).
fn frame(cut: &WireCut, f: &Finding) -> Frame {
    let w = cut.uz(cut.origin)[1];
    let t = cut.uz(f.target)[1];
    let mut parts: Vec<(f64, f64)> = vec![(w, w), (t, t)];
    parts.push(match (f.measure == "vertical", cut.zone_width) {
        (true, Some(_)) if t <= w => (w - f.required, w),
        (true, Some(_)) => (w, w + f.required),
        _ => (w - f.required, w + f.required),
    });
    parts.extend(cut.wires.iter().map(|x| (x.at[2], x.at[2])));
    if let Some(o) = cut.other.as_ref().filter(|o| !o.near.is_empty()) {
        let z = o.near.iter().map(|p| p[2]);
        parts.push((
            z.clone().fold(f64::INFINITY, f64::min),
            z.fold(f64::NEG_INFINITY, f64::max),
        ));
    }
    let gz = cut.ground.iter().flatten().map(|p| p[2]);
    let (low, high) = (
        gz.clone().fold(f64::INFINITY, f64::min),
        gz.fold(f64::NEG_INFINITY, f64::max),
    );
    if high.is_finite() {
        parts.push((low.max(high - 40.0), high));
    }
    Frame::fitted((-cut.half_width, cut.half_width), &parts)
}

/// The cross-section as an SVG element (to scale but for a break in the
/// heights, said under it; no external reference), drawn in `frame`; its
/// labels clear of each other and of the lines ([`Labels`]).
fn svg(cut: &WireCut, f: &Finding, row: &Row, frame: &Frame) -> String {
    let w = cut.uz(cut.origin);
    let t = cut.uz(f.target);
    let vertical = f.measure == "vertical";
    let below_target = t[1] <= w[1];
    let ground: Vec<Vec<[f64; 2]>> = cut
        .ground
        .iter()
        .map(|piece| piece.iter().map(|p| cut.uz(*p)).collect())
        .collect();
    let (z0, z1) = frame.heights();
    let (x, y, s) = (|u: f64| frame.x(u), |z: f64| frame.y(z), frame.s);
    let mut o = String::new();
    let mut labels = Labels::new(frame);
    frame.open(&mut o, "across (m), right looking along the wire");
    frame.ground(&mut o, &ground);
    for piece in frame.ground_px(&ground) {
        labels.polyline(&piece);
    }
    // The required zone, from the wire's centre line.
    match (cut.zone_width, f.band, vertical) {
        (Some(b), Some(_), _) => {
            let _ = write!(
                o,
                "<rect x=\"{:.1}\" y=\"{:.1}\" width=\"{:.1}\" height=\"{:.1}\" {ZONE_STYLE}/>",
                x(-b),
                y(z1),
                2.0 * b * s,
                y(z0) - y(z1)
            );
        }
        (Some(zw), None, true) => {
            let (lo, hi) = if below_target {
                (w[1] - f.required, w[1])
            } else {
                (w[1], w[1] + f.required)
            };
            let _ = write!(
                o,
                "<rect x=\"{:.1}\" y=\"{:.1}\" width=\"{:.1}\" height=\"{:.1}\" {ZONE_STYLE}/>",
                x(-zw),
                y(hi),
                2.0 * zw * s,
                y(lo) - y(hi)
            );
        }
        _ => {
            let _ = write!(
                o,
                "<circle cx=\"{:.1}\" cy=\"{:.1}\" r=\"{:.1}\" {ZONE_STYLE}/>",
                x(w[0]),
                y(w[1]),
                f.required * s
            );
        }
    }
    // The other wire near the plane, seen along the wire.
    if let Some(other) = &cut.other {
        let pts: Vec<[f64; 2]> = other
            .near
            .iter()
            .map(|p| {
                let q = cut.uz(*p);
                [x(q[0]), y(q[1])]
            })
            .collect();
        let mut line = String::new();
        for p in &pts {
            let _ = write!(line, "{:.1},{:.1} ", p[0], p[1]);
        }
        let _ = write!(
            o,
            "<polyline points=\"{line}\" fill=\"none\" stroke=\"#3a6ea8\" stroke-width=\"2\" \
             stroke-opacity=\"0.6\"/>"
        );
        labels.polyline(&pts);
        if let Some(at) = other.at {
            let q = cut.uz(at);
            let _ = write!(
                o,
                "<circle cx=\"{:.1}\" cy=\"{:.1}\" r=\"4\" fill=\"#1e63b4\"/>",
                x(q[0]),
                y(q[1])
            );
            labels.mark([x(q[0]), y(q[1])], 4.0);
        }
    }
    // The wires crossing here (their names written last).
    let label_all = cut.wires.len() <= 16;
    let mut names: Vec<([f64; 2], String)> = Vec::new();
    for wire in &cut.wires {
        let q = cut.uz(wire.at);
        let p = [x(q[0]), y(q[1])];
        let own = (&wire.section, wire.span) == (&f.wire.0, f.wire.1);
        let _ = write!(
            o,
            "<circle cx=\"{:.1}\" cy=\"{:.1}\" r=\"3\" fill=\"#222\"/>",
            p[0], p[1]
        );
        labels.mark(p, 3.0);
        if label_all && !own {
            names.push((p, wire_name(&(wire.section.clone(), wire.span))));
        }
    }
    // The target and the wire point found: their marks first, so that no
    // words go over them.
    let (tp, wp) = ([x(t[0]), y(t[1])], [x(w[0]), y(w[1])]);
    labels.mark(tp, 5.0);
    labels.mark(wp, 4.5);
    // The distance as measured (a vertical one: straight over the target,
    // the wire's height carried across dotted).
    let a = cut.uz(f.at);
    if vertical && (a[0] - w[0]).abs() > 1e-6 {
        let _ = write!(
            o,
            "<line x1=\"{:.1}\" y1=\"{:.1}\" x2=\"{:.1}\" y2=\"{:.1}\" stroke=\"#000\" \
             stroke-dasharray=\"2 2\"/>",
            wp[0],
            wp[1],
            x(a[0]),
            y(a[1])
        );
        labels.line(wp, [x(a[0]), y(a[1])]);
    }
    // Clear of the zone round the wire point (the distance's own end
    // may stand off it).
    let clear = (w[0] - a[0]).abs()
        + match (cut.zone_width, vertical) {
            (Some(zw), true) => zw,
            _ => f.required,
        };
    // The target's cross and the wire point's dot, under the words.
    let _ = write!(
        o,
        "<path d=\"M{:.1} {:.1}L{:.1} {:.1}M{:.1} {:.1}L{:.1} {:.1}\" stroke=\"#6a1b9a\" \
         stroke-width=\"2\"/><circle cx=\"{:.1}\" cy=\"{:.1}\" r=\"4.5\" fill=\"#d32f2f\" \
         stroke=\"#fff\" stroke-width=\"1\"/>",
        tp[0] - 5.0,
        tp[1] - 5.0,
        tp[0] + 5.0,
        tp[1] + 5.0,
        tp[0] - 5.0,
        tp[1] + 5.0,
        tp[0] + 5.0,
        tp[1] - 5.0,
        wp[0],
        wp[1]
    );
    // The words: the distance, the wire found, the target, the others.
    frame.distance(
        &mut o,
        &mut labels,
        a,
        t,
        &found_words(row.found, row.required),
        true,
        clear,
    );
    labels.place(
        &mut o,
        &around(wp, 7.0),
        &row.wire,
        Style {
            bold: true,
            fill: "#000",
            size: 10.0,
        },
    );
    labels.place(
        &mut o,
        &around(tp, 8.0),
        &row.target,
        Style {
            bold: false,
            fill: "#6a1b9a",
            size: 10.0,
        },
    );
    for (p, name) in &names {
        labels.place(
            &mut o,
            &around(*p, 5.0),
            name,
            Style {
                bold: false,
                fill: "#333",
                size: 9.0,
            },
        );
    }
    o.push_str("</svg>");
    o
}

/// A finding's cross-section and the words under it.
pub fn figure(cut: &WireCut, f: &Finding, row: &Row) -> (String, String) {
    let frame = frame(cut, f);
    (svg(cut, f, row, &frame), legend(cut, f, &frame))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::{example, survey};
    use ohl_clearance::{CaseTargets, Outcome, RuleSet, wires_of};

    /// The example's wires against each other (radial, `required` m) in
    /// its first case, as findings with their cuts — the way the wire
    /// clearance window records them.
    fn check(required: f64) -> (Line, Vec<Finding>) {
        let (line, library, cases) = example();
        let case = &cases[0];
        let shapes: Vec<_> = ohl_line::solve::solve_line(&line, &library, case)
            .into_iter()
            .map(Result::unwrap)
            .collect();
        let wires = wires_of(&line, &shapes, &[]);
        let rules = RuleSet::parse(&format!(
            "[[rule]]\nname = \"Phases\"\ntarget = \"same_line\"\nradial = {required}\n"
        ))
        .unwrap()
        .rules;
        let voltages = ohl_clearance::voltages_of(&line).unwrap();
        let checks = ohl_clearance::check_case(
            &rules,
            &case.name,
            &wires,
            CaseTargets {
                voltages: &voltages,
                other_voltages: &[],
                ground: None,
                surfaces: &[],
                point_classes: &[],
                points: None,
                other_wires: &[],
                min_reach: 0.0,
            },
        )
        .unwrap();
        let terrain = survey();
        let mut out = Vec::new();
        for c in &checks {
            let Outcome::Pairs(pairs) = &c.outcome else {
                continue;
            };
            for p in pairs {
                let (Some(h), Some(req)) = (p.result.radial, p.result.required.radial) else {
                    continue;
                };
                if h.distance >= req {
                    continue;
                }
                let (a, b) = (&c.wires[p.a], &c.wires[p.b]);
                let mut cut = ohl_clearance::wire_cut::cut(a, Some(b), h.wire, h.target, req, None);
                ohl_clearance::wire_cut::WireIndex::new(&c.wires)
                    .of_line(&line)
                    .add_wires(&mut cut);
                ohl_clearance::wire_cut::add_ground(&mut cut, &terrain);
                out.push(Finding {
                    rule: rules[c.rule].name.clone(),
                    measure: "radial".into(),
                    wire: (a.section.clone(), a.span),
                    other: Some((b.section.clone(), b.span)),
                    case: case.name.clone(),
                    distance: h.distance,
                    required: req,
                    at: h.wire,
                    target: h.target,
                    class: None,
                    count: Some(p.result.radial_violations),
                    band: None,
                    positions: 1,
                    cut: Some(cut),
                });
            }
        }
        out.sort_by(|a, b| (a.distance - a.required).total_cmp(&(b.distance - b.required)));
        (line, out)
    }

    /// The report holds the check's findings as they are — the same
    /// wires, rules, distances and required values in the same order —
    /// and a cross-section at each with both wires of the pair.
    #[test]
    fn the_report_holds_the_checks_findings_as_they_are() {
        let (line, findings) = check(30.0);
        assert!(!findings.is_empty(), "phases closer than 30 m");
        let rules = [("Phases".to_owned(), "lowest 5.0 m".to_owned())];
        let inp = Inputs {
            line: &line,
            findings: &findings,
            rules: &rules,
            notes: &[],
            not_all_checked: &[],
            classes: &[],
            cases: "case test",
            source: "test",
        };
        let rows = rows(&inp);
        assert_eq!(rows.len(), findings.len());
        for (k, (row, f)) in rows.iter().zip(&findings).enumerate() {
            assert_eq!(row.found, f.distance);
            assert_eq!(row.required, f.required);
            assert_eq!(row.rule, f.rule);
            assert_eq!(row.wire, wire_name(&f.wire));
            assert_eq!(row.target, wire_name(f.other.as_ref().unwrap()));
            assert_eq!(row.drawing, Some(k + 1));
            let cut = f.cut.as_ref().unwrap();
            // The pair's two wires: its own crossing the plane, the other
            // near it.
            assert!(
                cut.wires
                    .iter()
                    .any(|w| (&w.section, w.span) == (&f.wire.0, f.wire.1))
            );
            assert!(!cut.other.as_ref().unwrap().near.is_empty());
        }
        let t = table(&rows);
        assert_eq!(
            t.rows.iter().filter(|x| x.1.is_set()).count(),
            findings.len()
        );
        let html = document(&inp, "Example", "2026-12-12").html();
        assert_eq!(html.matches("<svg ").count(), findings.len());
        assert!(!html.contains("http"), "no external resources");
        assert!(html.contains("NOT ON THE SAFE SIDE"));
        assert!(html.contains(" m &lt; 30.00 m"));
        // Of a part of the line: said under its drawing.
        let words = format!("Not drawn: {NOT_SOLVED}.");
        let mut part = findings.clone();
        for (k, f) in part.iter_mut().enumerate() {
            f.cut.as_mut().unwrap().part = k == 0;
        }
        let some = Inputs {
            findings: &part,
            ..inp
        };
        let said = document(&some, "Example", "2026-12-12").html();
        assert_eq!(said.matches(&words).count(), 1);
        // Nothing below a small distance: the verdict says so.
        let (line, none) = check(0.5);
        let inp = Inputs {
            line: &line,
            findings: &none,
            ..inp
        };
        assert!(verdict(&inp).starts_with("every wire keeps"));
    }
}
