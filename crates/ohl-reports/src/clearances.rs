// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The clearance report (roadmap O24 item 3, O34 part 2): the findings of
//! a vertical or radial clearance check ([`ohl_clearance::zone`], as
//! Checks › Ground clearances and `ohl zones` run it) as one printable
//! page — the rules, the findings below their requirement and each rule's
//! lowest clearance in a table, and per finding a **cross-section** at its
//! place drawn to scale: the wires crossing there in the finding's wind
//! position, the wire point checked, the target, the ground, the required
//! zone, the distance and the required value written.
//!
//! Nothing is computed again: the findings, distances and required values
//! are the check's, as its window and `ohl zones` list them; the drawings
//! are the check's own cross-sections ([`ohl_clearance::zone_cut`]).

use std::fmt::Write as _;

use ohl_clearance::written::decimals;
use ohl_clearance::zone::{Measure, ZoneCheckResult, ZoneFinding};
use ohl_clearance::zone_cut::{CutWire, MAX_CUTS, ZoneCut};
use ohl_document::{Column, Document, Flag, Judgement, Table};
use ohl_line::Line;

use crate::figure::{Frame, Labels, NOT_SOLVED, Style, ZONE_STYLE, around, found_words, not_drawn};
use crate::fmt;

/// What the report is made from.
#[derive(Clone, Copy)]
pub struct Inputs<'a> {
    /// The line checked.
    pub line: &'a Line,
    /// The check's result.
    pub result: &'a ZoneCheckResult,
    /// The vertical or radial check.
    pub measure: Measure,
    /// The LiDAR classes' names: (class, name).
    pub classes: &'a [(u8, String)],
    /// Where the check comes from, in words (`Checks › Ground clearances
    /// › Vertical clearances, run at 12:31`).
    pub source: &'a str,
}

/// A row of the findings' table.
#[derive(Debug, Clone, PartialEq)]
pub struct Row {
    /// The number of its cross-section (none: not drawn).
    pub drawing: Option<usize>,
    /// Below its requirement (else a rule's lowest clearance).
    pub below: bool,
    /// The rule's name.
    pub rule: String,
    /// `S1 span 2`, `jumper J1`.
    pub span: String,
    /// The section (`jumper:<id>`) and the span index.
    pub section: String,
    /// See `section`.
    pub span_index: usize,
    /// The structures at its ends.
    pub from: String,
    /// See `from`.
    pub to: String,
    /// The circuit and the phase.
    pub circuit: String,
    /// See `circuit`.
    pub phase: String,
    /// The weather case.
    pub case: String,
    /// The case and the wind position in words.
    pub position: String,
    /// The target in words.
    pub target: String,
    /// The clearance found, m (a screen: the distance in plan).
    pub found: f64,
    /// The clearance required, m (a screen: its band).
    pub required: f64,
    /// A screen rule (the found and required in plan).
    pub screen: bool,
    /// Pieces or points too close, in words.
    pub count: String,
    /// The wire point and the target.
    pub wire: [f64; 3],
    /// See `wire`.
    pub target_point: [f64; 3],
    /// The segment drawn: its end at the wire (vertical: straight over
    /// the target) and at the target.
    pub drawn: ([f64; 3], [f64; 3]),
}

impl Row {
    /// The margin, m: found less required.
    pub fn margin(&self) -> f64 {
        self.found - self.required
    }
}

/// "ground", "class 5 High Vegetation".
pub fn target_name(class: Option<u8>, classes: &[(u8, String)]) -> String {
    match class {
        None => "ground".into(),
        Some(c) => match classes.iter().find(|(k, _)| *k == c) {
            Some((_, n)) if !n.is_empty() => format!("class {c} {n}"),
            _ => format!("class {c}"),
        },
    }
}

/// "S1 span 2", "jumper J1".
pub fn span_name(f: &ZoneFinding) -> String {
    match f.section.strip_prefix("jumper:") {
        Some(j) => format!("jumper {j}"),
        None => format!("{} span {}", f.section, f.span + 1),
    }
}

/// The findings as `ohl zones` lists them: those below their requirement
/// (worst first), then each rule's lowest clearance that keeps it — each
/// with whether it is below.
pub fn findings(r: &ZoneCheckResult) -> Vec<(bool, &ZoneFinding)> {
    r.zone
        .findings
        .iter()
        .map(|f| (true, f))
        .chain(
            r.zone
                .lowest
                .iter()
                .flatten()
                .filter(|f| f.distance >= f.required)
                .map(|f| (false, f)),
        )
        .collect()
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
    let r = inp.result;
    let mut next = 0;
    findings(r)
        .into_iter()
        .map(|(below, f)| {
            // Its drawing: the cuts come in the same order (some may be
            // missing: a finding past the most drawn).
            let drawing = r.cuts[next..]
                .iter()
                .position(|c| c.below == below && &c.finding == f)
                .map(|k| {
                    next += k + 1;
                    next
                });
            let (from, to, circuit, phase) = match f.section.strip_prefix("jumper:") {
                Some(_) => Default::default(),
                None => {
                    let [a, b] = inp.line.span_structures(&f.section, f.span);
                    let (c, p) = inp
                        .line
                        .section_by_id(&f.section)
                        .map_or_else(Default::default, |s| {
                            (s.circuit_name.clone(), s.phase_label.clone())
                        });
                    (a, b, c, p)
                }
            };
            let unit = match (f.class, f.count) {
                (None, 1) => "piece",
                (None, _) => "pieces",
                (Some(_), 1) => "point",
                (Some(_), _) => "points",
            };
            let (found, required) = match f.band {
                Some(b) => ((f.wire[0] - f.target[0]).hypot(f.wire[1] - f.target[1]), b),
                None => (f.distance, f.required),
            };
            Row {
                drawing,
                below,
                rule: r
                    .rules
                    .get(f.rule)
                    .map_or(String::new(), |x| x.name.clone()),
                span: span_name(f),
                section: f.section.clone(),
                span_index: f.span,
                from,
                to,
                circuit,
                phase,
                case: r
                    .states
                    .get(f.state)
                    .map_or(String::new(), |s| s.name.clone()),
                position: if f.state < r.states.len() {
                    f.position(&r.states)
                } else {
                    String::new()
                },
                target: target_name(f.class, inp.classes),
                found,
                required,
                screen: f.band.is_some(),
                count: if below {
                    format!("{} {unit}", f.count)
                } else {
                    String::new()
                },
                wire: f.wire,
                target_point: f.target,
                drawn: f.drawn(inp.measure),
            }
        })
        .collect()
}

/// The findings' table (those below their requirement flagged).
pub fn table(rows: &[Row]) -> Table {
    let mut t = Table::new(vec![
        Column::num("Drawing"),
        Column::text("Status"),
        Column::text("Rule"),
        Column::text("Span"),
        Column::text("From"),
        Column::text("To"),
        Column::text("Circuit"),
        Column::text("Phase"),
        Column::text("Case and wind"),
        Column::text("Target"),
        Column::num("Found (m)"),
        Column::num("Required (m)"),
        Column::num("Margin (m)"),
        Column::text("Too close"),
        Column::num("Wire X (m)"),
        Column::num("Wire Y (m)"),
        Column::num("Wire Z (m)"),
        Column::num("Target X (m)"),
        Column::num("Target Y (m)"),
        Column::num("Target Z (m)"),
    ])
    .saying();
    for r in rows {
        let d = decimals(r.found, r.required, 2);
        t.row_flagged(
            vec![
                r.drawing.map_or(String::new(), |k| k.to_string()),
                if r.below { "below" } else { "lowest" }.into(),
                r.rule.clone(),
                r.span.clone(),
                r.from.clone(),
                r.to.clone(),
                r.circuit.clone(),
                r.phase.clone(),
                r.position.clone(),
                r.target.clone(),
                fmt(r.found, d),
                fmt(r.required, d),
                format!("{:+.d$}", r.margin()),
                r.count.clone(),
                fmt(r.wire[0], 3),
                fmt(r.wire[1], 3),
                fmt(r.wire[2], 2),
                fmt(r.target_point[0], 3),
                fmt(r.target_point[1], 3),
                fmt(r.target_point[2], 2),
            ],
            r.below,
        );
    }
    t
}

/// What was not checked, row by row, in words: what (a span or its rule),
/// its structures, the rule, why (2026-12-24).
pub fn not_checked_rows(inp: &Inputs<'_>) -> Vec<[String; 5]> {
    ohl_line::lookups::indexed(inp.line, None, || {
        let not = &inp.result.zone.not_checked;
        not.rows()
            .iter()
            .map(|row| {
                let (span, [from, to]) = row.span.map_or_else(Default::default, |s| {
                    let ends = match s.section.starts_with("jumper:") {
                        true => Default::default(),
                        false => inp.line.span_structures(&s.section, s.span),
                    };
                    (s.name(), ends)
                });
                [span, from, to, row.entry.rule.clone(), row.why()]
            })
            .collect()
    })
}

/// The table of what was not checked (none: everything was).
pub fn not_checked_table(inp: &Inputs<'_>) -> Option<Table> {
    let rows = not_checked_rows(inp);
    if rows.is_empty() {
        return None;
    }
    let mut t = Table::new(vec![
        Column::text("Span"),
        Column::text("From"),
        Column::text("To"),
        Column::text("Rule"),
        Column::text("Why not checked"),
    ])
    .saying();
    for r in rows {
        t.row_flagged(r.to_vec(), Flag::NotChecked);
    }
    Some(t)
}

/// The report's verdict in one line, with how many notes below are not on
/// the safe side.
pub fn verdict(inp: &Inputs<'_>) -> String {
    crate::head_line(&said_of(inp), &not_safe(inp))
}

/// The verdict without its notes.
fn said_of(inp: &Inputs<'_>) -> String {
    let said = verdict_checked(inp);
    match inp.result.zone.not_checked.summary() {
        None => said,
        Some(s) => format!("NOT ALL CHECKED: {s} (see below) — of what was checked, {said}"),
    }
}

/// The verdict on what was checked.
fn verdict_checked(inp: &Inputs<'_>) -> String {
    let r = inp.result;
    let n = r.zone.findings.len();
    let what = match inp.measure {
        Measure::Vertical => "vertical",
        Measure::Radial => "radial",
    };
    let drawn = r.cuts.len();
    if n == 0 && !measured(inp) {
        "nothing within reach of the rules: no distance compared".to_owned()
    } else if n == 0 {
        format!(
            "every span keeps its {what} clearance — {} rule{} lowest drawn",
            drawn,
            if drawn == 1 { "'s" } else { "s'" }
        )
    } else {
        format!(
            "{n} span{} below a {what} rule — {drawn} cross-section{} drawn",
            if n == 1 { "" } else { "s" },
            if drawn == 1 { "" } else { "s" }
        )
    }
}

/// Whether a distance was compared with a rule: with nothing within reach
/// none was.
fn measured(inp: &Inputs<'_>) -> bool {
    let zone = &inp.result.zone;
    !zone.findings.is_empty() || zone.lowest.iter().any(Option::is_some)
}

/// How it is judged: it holds only where the check left nothing out.
pub fn judged(inp: &Inputs<'_>) -> Judgement {
    let said = not_safe(inp).into_iter().chain([verdict(inp)]);
    Judgement::of(!inp.result.zone.findings.is_empty(), measured(inp), said)
}

/// How the report's values are defined (said in every report).
pub fn definitions(inp: &Inputs<'_>) -> Vec<String> {
    let r = inp.result;
    let mut out = vec![
        format!("Check: {} ({}).", inp.source, measure_words(inp.measure)),
        format!(
            "{} sections solved in {} wind positions{}; {} LiDAR points of the rules' classes \
             read.",
            r.sections.len(),
            r.states.len(),
            if r.arc_spans > 0 {
                format!(", {} swing arcs", r.arc_spans)
            } else {
                String::new()
            },
            r.zone.points
        ),
        "Found, required, margin: the check's own values, as its window and `ohl zones` list \
         them — to the wire's surface (its radius, iced in a case with ice, and the most it \
         lies off its polyline taken off); a screen rule: the distance in plan and its band."
            .into(),
        "Status: below — under the rule's requirement (worst first); lowest — a rule's lowest \
         clearance found within reach, keeping its requirement."
            .into(),
        "Cross-sections: drawn to scale in the vertical plane through the wire point found, \
         square to the span in plan, looking along the span (from its back structure to its \
         ahead one; right is right): the wires crossing that plane in the finding's wind \
         position (their centre lines; on a swing arc, the band between the blowouts), the \
         wire point checked (red: below, blue: lowest), the target (×), the ground along the \
         plane (the surface the rule checks), the required zone (red, drawn from the wire's \
         centre line: a vertical rule's zone across, a radial rule's circle, a screen's band) \
         and the distance as the check measured it."
            .into(),
    ];
    if r.zone.findings.len() > MAX_CUTS {
        out.push(format!(
            "Cross-sections drawn for the {MAX_CUTS} worst of the {} findings below a rule \
             (the most a check keeps); the table lists every finding.",
            r.zone.findings.len()
        ));
    }
    out
}

/// "vertical: straight under (or over) the wire", "radial: …".
fn measure_words(m: Measure) -> &'static str {
    match m {
        Measure::Vertical => "vertical clearances: straight under (or over) the wire",
        Measure::Radial => "radial clearances: the shortest distance in any direction",
    }
}

/// What is not on the safe side: the check's own notes so marked, the
/// structures rigid in the wire solve; first, what was not checked.
pub fn not_safe(inp: &Inputs<'_>) -> Vec<String> {
    let r = inp.result;
    let mut out: Vec<String> = r
        .zone
        .notes
        .iter()
        .filter(|n| crate::warns(n))
        .cloned()
        .collect();
    let rigid = ohl_clearance::rigid_structures(inp.line);
    if !out.contains(&rigid) {
        out.push(rigid);
    }
    out.splice(0..0, r.zone.not_checked.notes());
    out
}

/// The check's other notes.
pub fn notes(inp: &Inputs<'_>) -> Vec<String> {
    inp.result
        .zone
        .notes
        .iter()
        .filter(|n| !crate::warns(n))
        .cloned()
        .collect()
}

/// The report as one printable document.
pub fn document(inp: &Inputs<'_>, title: &str, date: &str) -> Document {
    let r = inp.result;
    let rows = rows(inp);
    let what = match inp.measure {
        Measure::Vertical => "Vertical clearances",
        Measure::Radial => "Radial clearances",
    };
    let mut d = Document::new(&format!("{what} report"), title, date);
    d.h2("What it holds");
    crate::head(&mut d, judged(inp), verdict(inp), &not_safe(inp));
    d.list(crate::without_marks(definitions(inp), inp.source));
    d.h2("Rules");
    d.table(rules_table(inp));
    if let Some(t) = not_checked_table(inp) {
        d.h2("Not checked");
        d.table(t);
    }
    d.h2("Findings");
    d.table(table(&rows));
    let other = notes(inp);
    if !other.is_empty() {
        d.h2("Notes");
        d.list(other);
    }
    if !r.cuts.is_empty() {
        d.h2("Cross-sections");
    }
    // (Of routes and circuits not checked, of voltages no rule takes, or
    // without a solution.)
    let solved: std::collections::HashSet<&String> = r.sections.iter().collect();
    let part = !r.failed.is_empty() || (inp.line.sections.iter()).any(|s| !solved.contains(&s.id));
    for row in &rows {
        let Some(cut) = row.drawing.and_then(|n| r.cuts.get(n - 1)) else {
            continue;
        };
        d.h3(heading(row));
        d.para(caption(row, cut));
        let (drawing, words) = figure(cut, inp.measure, row, part);
        d.figure(drawing, words);
    }
    d
}

/// The rules checked.
pub fn rules_table(inp: &Inputs<'_>) -> Table {
    let mut t = Table::new(vec![
        Column::text("Rule"),
        Column::text("Voltages (kV)"),
        Column::text("Weather cases"),
        Column::text("Distance"),
        Column::text("Targets"),
        Column::text("Wires"),
    ]);
    for rule in &inp.result.rules {
        let mut targets: Vec<String> = rule
            .classes
            .iter()
            .map(|c| target_name(Some(*c), inp.classes))
            .collect();
        if rule.ground {
            targets.insert(
                0,
                match &rule.surface {
                    Some(s) => format!("ground (surface {s})"),
                    None => "ground".into(),
                },
            );
        }
        t.row(vec![
            rule.name.clone(),
            if rule.voltages.is_empty() {
                "any".into()
            } else {
                rule.voltages
                    .iter()
                    .map(|v| format!("{v}"))
                    .collect::<Vec<_>>()
                    .join(", ")
            },
            if rule.cases.is_empty() {
                "every case".into()
            } else {
                rule.cases.join(", ")
            },
            format!(
                "{}{}",
                rule.distance,
                if rule.screen {
                    " (a screen's band)"
                } else {
                    ""
                }
            ),
            targets.join(", "),
            format!("{:?}", rule.wires).to_lowercase(),
        ]);
    }
    t
}

/// A cross-section's heading.
fn heading(row: &Row) -> String {
    let d = decimals(row.found, row.required, 2);
    format!(
        "{}. {} — {}: {} m, required {} m ({:+.d$} m){}",
        row.drawing.unwrap_or(0),
        row.span,
        row.rule,
        fmt(row.found, d),
        fmt(row.required, d),
        row.margin(),
        if row.below {
            ""
        } else {
            " — the rule's lowest"
        }
    )
}

/// The words over a cross-section: where, in which case, to what.
fn caption(row: &Row, cut: &ZoneCut) -> String {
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
            " The target lies {} m {} the plane drawn (drawn where it stands across).",
            fmt(off.abs(), 2),
            if off > 0.0 { "ahead of" } else { "behind" }
        )
    } else {
        String::new()
    };
    format!(
        "{}{ends}{circuit}. {}. Target: {}. Wire point ({}, {}, {}), target ({}, {}, {}).{off}{}",
        row.span,
        row.position,
        row.target,
        fmt(row.wire[0], 2),
        fmt(row.wire[1], 2),
        fmt(row.wire[2], 2),
        fmt(row.target_point[0], 2),
        fmt(row.target_point[1], 2),
        fmt(row.target_point[2], 2),
        if row.screen {
            " A screen: the distance in plan is compared with its band."
        } else {
            ""
        }
    )
}

/// The words under a cross-section (drawn in `frame`).
fn legend(cut: &ZoneCut, measure: Measure, frame: &Frame, part: bool) -> String {
    let zone = match (cut.zone_width, measure, cut.finding.band) {
        (Some(b), _, Some(_)) => format!("the screen's band ±{} m in plan", fmt(b, 2)),
        (Some(w), Measure::Vertical, None) => format!(
            "the vertical zone: ±{} m across, the required distance deep",
            fmt(w, 2)
        ),
        _ => "the radial zone: the required distance round the wire".into(),
    };
    let band = cut.band.as_ref().map_or(String::new(), |b| {
        format!(
            "; blue: the swing band between the blowouts (widened by {} m)",
            fmt(b.margin, 2)
        )
    });
    let left_out = frame
        .break_words()
        .map_or(String::new(), |w| format!(" {w}"));
    format!(
        "Looking along the span, to scale, ±{} m across. Dots: the wires of this line crossing here; \
         red/blue: the wire point checked; ×: the target; brown: the ground; red area: \
         {zone}{band}.{}{left_out}",
        fmt(cut.half_width, 0),
        not_drawn(&[(NOT_SOLVED, part)])
    )
}

/// A short label of a wire crossing.
fn wire_label(w: &CutWire) -> String {
    match w.section.strip_prefix("jumper:") {
        Some(j) => format!("jumper {j}"),
        None => format!("{}/{}", w.section, w.span + 1),
    }
}

/// The frame of a cross-section: across its half width; up, the heights
/// of the wire point, the target, the required zone, every wire crossing,
/// the band and the ground — a long empty height between them left out
/// ([`Frame::fitted`]).
fn frame(cut: &ZoneCut, measure: Measure) -> Frame {
    let f = &cut.finding;
    let w = cut.uz(f.wire)[1];
    let t = cut.uz(f.target)[1];
    let mut parts: Vec<(f64, f64)> = vec![(w, w), (t, t)];
    parts.push(match (measure, cut.zone_width) {
        (Measure::Vertical, Some(_)) if t <= w => (w - f.required, w),
        (Measure::Vertical, Some(_)) => (w, w + f.required),
        _ => (w - f.required, w + f.required),
    });
    parts.extend(cut.wires.iter().map(|x| (x.at[2], x.at[2])));
    if let Some(b) = cut.band.as_ref().filter(|b| !b.outline.is_empty()) {
        let z = b.outline.iter().map(|p| p[2]);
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
        parts.push((low, high));
    }
    Frame::fitted((-cut.half_width, cut.half_width), &parts)
}

/// The cross-section as an SVG element (to scale but for a break in the
/// heights, said under it; no external reference), drawn in `frame`; its
/// labels clear of each other and of the lines ([`Labels`]).
fn svg(cut: &ZoneCut, measure: Measure, row: &Row, frame: &Frame) -> String {
    let f = &cut.finding;
    let w = cut.uz(f.wire);
    let t = cut.uz(f.target);
    let (drawn_w, drawn_t) = (cut.uz(row.drawn.0), cut.uz(row.drawn.1));
    let below = t[1] <= w[1];
    let ground: Vec<Vec<[f64; 2]>> = cut
        .ground
        .iter()
        .map(|piece| piece.iter().map(|p| cut.uz(*p)).collect())
        .collect();
    let (z0, z1) = frame.heights();
    let (x, y) = (|u: f64| frame.x(u), |z: f64| frame.y(z));
    let s = frame.s;
    let mut o = String::new();
    let mut labels = Labels::new(frame);
    frame.open(&mut o, "across (m), right looking along the span");
    // The ground: filled down to the bottom.
    frame.ground(&mut o, &ground);
    for piece in frame.ground_px(&ground) {
        labels.polyline(&piece);
    }
    // The required zone.
    let zone_style = ZONE_STYLE;
    match (cut.zone_width, f.band, measure) {
        (Some(b), Some(_), _) => {
            let _ = write!(
                o,
                "<rect x=\"{:.1}\" y=\"{:.1}\" width=\"{:.1}\" height=\"{:.1}\" {zone_style}/>",
                x(-b),
                y(z1),
                2.0 * b * s,
                y(z0) - y(z1)
            );
        }
        (Some(zw), None, Measure::Vertical) => {
            let (lo, hi) = if below {
                (w[1] - f.required, w[1])
            } else {
                (w[1], w[1] + f.required)
            };
            let _ = write!(
                o,
                "<rect x=\"{:.1}\" y=\"{:.1}\" width=\"{:.1}\" height=\"{:.1}\" {zone_style}/>",
                x(-zw),
                y(hi),
                2.0 * zw * s,
                y(lo) - y(hi)
            );
        }
        _ => {
            let _ = write!(
                o,
                "<circle cx=\"{:.1}\" cy=\"{:.1}\" r=\"{:.1}\" {zone_style}/>",
                x(w[0]),
                y(w[1]),
                f.required * s
            );
        }
    }
    // The swing band.
    if let Some(b) = &cut.band {
        let mut pts = String::new();
        let mut px: Vec<[f64; 2]> = Vec::new();
        for p in &b.outline {
            let q = cut.uz(*p);
            px.push([x(q[0]), y(q[1])]);
            let _ = write!(pts, "{:.1},{:.1} ", x(q[0]), y(q[1]));
        }
        if let Some(&first) = px.first() {
            px.push(first);
        }
        labels.polyline(&px);
        let c = cut.uz(b.centre);
        let _ = write!(
            o,
            "<polygon points=\"{pts}\" fill=\"#90b8e8\" fill-opacity=\"0.35\" stroke=\"#3a6ea8\" \
             stroke-width=\"1\"/><circle cx=\"{:.1}\" cy=\"{:.1}\" r=\"2\" fill=\"#3a6ea8\"/>",
            x(c[0]),
            y(c[1])
        );
    }
    // The wires crossing here (their names written last).
    let label_all = cut.wires.len() <= 16;
    let mut names: Vec<([f64; 2], String)> = Vec::new();
    for wire in &cut.wires {
        let q = cut.uz(wire.at);
        let p = [x(q[0]), y(q[1])];
        let own = wire.section == f.section && wire.span == f.span;
        let _ = write!(
            o,
            "<circle cx=\"{:.1}\" cy=\"{:.1}\" r=\"3\" fill=\"{}\"/>",
            p[0],
            p[1],
            if own { "#555" } else { "#222" }
        );
        labels.mark(p, 3.0);
        if label_all && !own {
            names.push((p, wire_label(wire)));
        }
    }
    // The target and the wire point checked: their marks first, so that
    // no words go over them.
    let (tp, wp) = ([x(t[0]), y(t[1])], [x(w[0]), y(w[1])]);
    labels.mark(tp, 5.0);
    labels.mark(wp, 4.5);
    // The distance as measured: from the wire to the target (vertical:
    // straight over the target, the wire's height carried across dotted).
    if measure == Measure::Vertical && (drawn_w[0] - w[0]).abs() > 1e-6 {
        let dw = [x(drawn_w[0]), y(drawn_w[1])];
        let _ = write!(
            o,
            "<line x1=\"{:.1}\" y1=\"{:.1}\" x2=\"{:.1}\" y2=\"{:.1}\" stroke=\"#000\" \
             stroke-dasharray=\"2 2\"/>",
            wp[0], wp[1], dw[0], dw[1]
        );
        labels.line(wp, dw);
    }
    // The target's cross and the wire point's dot, under the words.
    let colour = if f.class.is_some() {
        "#6a1b9a"
    } else {
        "#5d4037"
    };
    let _ = write!(
        o,
        "<path d=\"M{:.1} {:.1}L{:.1} {:.1}M{:.1} {:.1}L{:.1} {:.1}\" stroke=\"{colour}\" \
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
        wp[0],
        wp[1],
        if row.below { "#d32f2f" } else { "#1e63b4" },
    );
    // The words: the distance, the span, the target, the others.
    // Clear of the zone round the wire point (the distance's own end
    // may stand off it).
    let clear = (w[0] - drawn_w[0]).abs()
        + match (cut.zone_width, measure) {
            (Some(zw), Measure::Vertical) => zw,
            _ => f.required,
        };
    frame.distance(
        &mut o,
        &mut labels,
        drawn_w,
        drawn_t,
        &found_words(row.found, row.required),
        row.below,
        clear,
    );
    labels.place(
        &mut o,
        &around(wp, 7.0),
        &row.span,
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
            fill: colour,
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

/// A cross-section's drawing and the words under it.
///
/// `part`: the check did not solve every wire of the line.
pub fn figure(cut: &ZoneCut, measure: Measure, row: &Row, part: bool) -> (String, String) {
    let frame = frame(cut, measure);
    (
        svg(cut, measure, row, &frame),
        legend(cut, measure, &frame, part),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::{example, survey};
    use ohl_clearance::rules::{Requirement, WindSteps};
    use ohl_clearance::zone::{Zone, ZoneRule, run_zone_check, wind_states};
    use ohl_core::budget::Budget;

    fn ground_rule(required: f64) -> ZoneRule {
        ZoneRule {
            altitude: None,
            name: "Ground".into(),
            voltages: Vec::new(),
            cases: Vec::new(),
            distance: Requirement::Fixed(required),
            classes: Vec::new(),
            ground: true,
            surface: None,
            wires: ohl_clearance::Wires::Both,
            width: None,
            screen: false,
            to_ground: ohl_clearance::rules::ToGround::ByTerrain,
            calculation: None,
        }
    }

    /// The check of the example: `required` m to the ground, every case.
    pub fn check(measure: Measure, required: f64, arc: bool) -> ZoneCheckResult {
        let (line, library, cases) = example();
        let terrain = survey();
        let wind = WindSteps {
            arc,
            ..WindSteps::default()
        };
        let states = wind_states(&cases, |_| true, &wind);
        run_zone_check(
            &line,
            &library,
            Zone::new(measure),
            &Default::default(),
            vec![ground_rule(required)],
            states,
            arc.then_some(wind.margins()),
            None,
            Some(&terrain),
            &[],
            None,
            &Budget::new(),
            &ohl_clearance::zone_progress::ZoneProgress::new(),
            &Default::default(),
        )
        .unwrap()
    }

    /// Four millimetres short of 4 m: the table, the heading and the drawing
    /// say 3.996 against 4.000, never 4.00 against 4.00; the margin too.
    #[test]
    fn a_distance_just_below_its_requirement_is_seen() {
        let (line, _, _) = example();
        let mut r = check(Measure::Vertical, 30.0, false);
        let f = &mut r.zone.findings[0];
        (f.distance, f.required) = (3.9963, 4.0);
        let inp = Inputs {
            line: &line,
            result: &r,
            measure: Measure::Vertical,
            classes: &[],
            source: "test",
        };
        let mut rows = rows(&inp);
        let k = rows.iter().position(|x| x.found == 3.9963).unwrap();
        rows[k].drawing = Some(1);
        let cells = &table(&rows).rows[k].0;
        assert_eq!(cells[10..13], ["3.996", "4.000", "-0.004"]);
        assert!(heading(&rows[k]).contains(": 3.996 m, required 4.000 m (-0.004 m)"));
    }

    /// The report holds the check's findings as they are — the same
    /// spans, rules, cases, distances and required values, in the same
    /// order as `ohl zones` lists them — and one drawing per finding.
    #[test]
    fn the_report_holds_the_checks_findings_as_they_are() {
        let (line, _, _) = example();
        for (measure, arc) in [(Measure::Vertical, false), (Measure::Radial, true)] {
            for required in [30.0, 2.0] {
                let r = check(measure, required, arc);
                let inp = Inputs {
                    line: &line,
                    result: &r,
                    measure,
                    classes: &[],
                    source: "test",
                };
                let rows = rows(&inp);
                let listed = findings(&r);
                assert_eq!(rows.len(), listed.len());
                for (row, (below, f)) in rows.iter().zip(&listed) {
                    assert_eq!(row.below, *below);
                    assert_eq!(row.found, f.distance);
                    assert_eq!(row.required, f.required);
                    assert_eq!(row.rule, r.rules[f.rule].name);
                    assert_eq!(row.span, span_name(f));
                    assert_eq!(row.case, r.states[f.state].name);
                    assert_eq!(row.wire, f.wire);
                    assert!(row.drawing.is_some(), "every finding drawn");
                }
                assert_eq!(
                    rows.iter().filter(|x| x.below).count(),
                    r.zone.findings.len()
                );
                let t = table(&rows);
                assert_eq!(t.rows.len(), rows.len());
                assert_eq!(
                    t.rows.iter().filter(|x| x.1.is_set()).count(),
                    r.zone.findings.len()
                );
                let d = document(&inp, "Example", "2026-12-12");
                let html = d.html();
                // Every section solved: nothing left out of the drawings.
                assert!(!html.contains(NOT_SOLVED));
                let mut some = r.clone();
                some.sections.pop();
                let some = Inputs {
                    result: &some,
                    ..inp
                };
                let words = format!("Not drawn: {NOT_SOLVED}.");
                let said = document(&some, "Example", "2026-12-12").html();
                assert_eq!(said.matches(&words).count(), r.cuts.len());
                assert_eq!(html.matches("<svg ").count(), r.cuts.len());
                assert!(!html.contains("http"), "no external resources");
                assert!(!html.contains("<script"));
                assert!(html.contains("NOT ON THE SAFE SIDE"));
                if required == 30.0 {
                    assert!(!r.zone.findings.is_empty());
                    assert!(html.contains("tr class=\"flag\""));
                    assert!(html.contains(" m &lt; 30.00 m"));
                } else {
                    assert!(r.zone.findings.is_empty());
                    assert!(html.contains("≥ 2.00 m"));
                }
                // The drawing's numbers are the check's.
                for row in rows.iter().take(3) {
                    let words = format!("{} m", fmt(row.found, 2));
                    assert!(html.contains(&words), "{words}");
                }
            }
        }
    }
}
