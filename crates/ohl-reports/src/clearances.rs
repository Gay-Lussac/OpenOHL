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

use ohl_clearance::zone::{Measure, ZoneCheckResult, ZoneFinding};
use ohl_clearance::zone_cut::{CutWire, MAX_CUTS, ZoneCut};
use ohl_document::{Column, Document, Table, esc};
use ohl_line::Line;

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
    ]);
    for r in rows {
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
                fmt(r.found, 2),
                fmt(r.required, 2),
                format!("{:+.2}", r.margin()),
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

/// The report's verdict in one line.
pub fn verdict(inp: &Inputs<'_>) -> String {
    let r = inp.result;
    let n = r.zone.findings.len();
    let what = match inp.measure {
        Measure::Vertical => "vertical",
        Measure::Radial => "radial",
    };
    let drawn = r.cuts.len();
    if n == 0 {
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
/// structures rigid in the wire solve, the sections not solved.
pub fn not_safe(inp: &Inputs<'_>) -> Vec<String> {
    let r = inp.result;
    let mut out: Vec<String> = r
        .zone
        .notes
        .iter()
        .filter(|n| n.starts_with("NOT ON THE SAFE SIDE"))
        .cloned()
        .collect();
    let rigid = ohl_clearance::rigid_structures(inp.line);
    if !out.contains(&rigid) {
        out.push(rigid);
    }
    if !r.failed.is_empty() {
        out.push(format!(
            "NOT ON THE SAFE SIDE — sections not solved. Left out: {} section(s) the check \
             could not solve ({}). Why it can be unsafe: their wires were not checked. What \
             makes it safe: correct them (the notes say why) and run the check again.",
            r.failed.len(),
            r.failed.join("; ")
        ));
    }
    out
}

/// The check's other notes.
pub fn notes(inp: &Inputs<'_>) -> Vec<String> {
    inp.result
        .zone
        .notes
        .iter()
        .filter(|n| !n.starts_with("NOT ON THE SAFE SIDE"))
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
    d.para(verdict(inp));
    d.list(definitions(inp));
    d.list(not_safe(inp));
    d.h2("Rules");
    d.table(rules_table(inp));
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
    for row in &rows {
        let Some(cut) = row.drawing.and_then(|n| r.cuts.get(n - 1)) else {
            continue;
        };
        d.h3(heading(row));
        d.para(caption(row, cut));
        d.figure(svg(cut, inp.measure, row), legend(cut, inp.measure));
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
    format!(
        "{}. {} — {}: {} m, required {} m ({:+.2} m){}",
        row.drawing.unwrap_or(0),
        row.span,
        row.rule,
        fmt(row.found, 2),
        fmt(row.required, 2),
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

/// The words under a cross-section.
fn legend(cut: &ZoneCut, measure: Measure) -> String {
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
    format!(
        "Looking along the span, to scale, ±{} m across. Dots: the wires crossing here; \
         red/blue: the wire point checked; ×: the target; brown: the ground; red area: {zone}{band}.",
        fmt(cut.half_width, 0)
    )
}

/// A grid step of about a tenth of `span`.
fn grid_step(span: f64) -> f64 {
    [0.5, 1.0, 2.0, 5.0, 10.0, 20.0, 50.0, 100.0, 200.0]
        .into_iter()
        .find(|s| span / s <= 10.0)
        .unwrap_or(500.0)
}

/// A short label of a wire crossing.
fn wire_label(w: &CutWire) -> String {
    match w.section.strip_prefix("jumper:") {
        Some(j) => format!("jumper {j}"),
        None => format!("{}/{}", w.section, w.span + 1),
    }
}

/// The cross-section as an SVG element (to scale, no external reference).
pub fn svg(cut: &ZoneCut, measure: Measure, row: &Row) -> String {
    let f = &cut.finding;
    let hw = cut.half_width;
    let w = cut.uz(f.wire);
    let t = cut.uz(f.target);
    let (drawn_w, drawn_t) = (cut.uz(row.drawn.0), cut.uz(row.drawn.1));
    // The heights shown: the ground near the wire, every wire, the
    // target, the zone and the band.
    let mut zs: Vec<f64> = vec![w[1], t[1]];
    let below = t[1] <= w[1];
    match (measure, cut.zone_width) {
        (Measure::Radial, _) | (_, None) => {
            zs.push(w[1] - f.required);
            zs.push(w[1] + f.required);
        }
        (Measure::Vertical, Some(_)) => {
            zs.push(if below {
                w[1] - f.required
            } else {
                w[1] + f.required
            });
        }
    }
    zs.extend(cut.wires.iter().map(|x| x.at[2]));
    if let Some(b) = &cut.band {
        zs.extend(b.outline.iter().map(|p| p[2]));
    }
    let ground: Vec<Vec<[f64; 2]>> = cut
        .ground
        .iter()
        .map(|piece| piece.iter().map(|p| cut.uz(*p)).collect())
        .collect();
    let ground_low = ground
        .iter()
        .flatten()
        .map(|p| p[1])
        .fold(f64::INFINITY, f64::min);
    if ground_low.is_finite() {
        zs.push(ground_low);
    }
    let (mut z0, mut z1) = zs
        .iter()
        .fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), z| {
            (a.min(*z), b.max(*z))
        });
    z0 -= 2.0;
    z1 += 3.0;
    let (u0, u1) = (-hw, hw);
    // One scale both ways (to scale), at most 640 × 440 px of drawing.
    let s = (640.0 / (u1 - u0)).min(440.0 / (z1 - z0));
    let (left, top, bottom, right) = (48.0, 10.0, 34.0, 12.0);
    let width = (u1 - u0) * s + left + right;
    let height = (z1 - z0) * s + top + bottom;
    let x = |u: f64| left + (u - u0) * s;
    let y = |z: f64| top + (z1 - z) * s;
    let mut o = String::new();
    let _ = write!(
        o,
        "<svg viewBox=\"0 0 {width:.0} {height:.0}\" width=\"{width:.0}\" height=\"{height:.0}\" \
         font-family=\"sans-serif\" font-size=\"10\" role=\"img\">"
    );
    // The grid, every few metres, labelled.
    let step = grid_step((u1 - u0).max(z1 - z0));
    o.push_str("<g stroke=\"#e2e2e2\" stroke-width=\"1\">");
    let mut u = (u0 / step).ceil() * step;
    while u <= u1 + 1e-9 {
        let _ = write!(
            o,
            "<line x1=\"{0:.1}\" y1=\"{1:.1}\" x2=\"{0:.1}\" y2=\"{2:.1}\"/>",
            x(u),
            y(z1),
            y(z0)
        );
        u += step;
    }
    let mut z = (z0 / step).ceil() * step;
    while z <= z1 + 1e-9 {
        let _ = write!(
            o,
            "<line x1=\"{1:.1}\" y1=\"{0:.1}\" x2=\"{2:.1}\" y2=\"{0:.1}\"/>",
            y(z),
            x(u0),
            x(u1)
        );
        z += step;
    }
    o.push_str("</g><g fill=\"#666\">");
    let mut u = (u0 / step).ceil() * step;
    while u <= u1 + 1e-9 {
        let _ = write!(
            o,
            "<text x=\"{:.1}\" y=\"{:.1}\" text-anchor=\"middle\">{}</text>",
            x(u),
            y(z0) + 12.0,
            fmt(u, if step < 1.0 { 1 } else { 0 })
        );
        u += step;
    }
    let mut z = (z0 / step).ceil() * step;
    while z <= z1 + 1e-9 {
        let _ = write!(
            o,
            "<text x=\"{:.1}\" y=\"{:.1}\" text-anchor=\"end\">{}</text>",
            left - 4.0,
            y(z) + 3.5,
            fmt(z, if step < 1.0 { 1 } else { 0 })
        );
        z += step;
    }
    let _ = write!(
        o,
        "<text x=\"{:.1}\" y=\"{:.1}\" text-anchor=\"middle\">across (m), right looking along \
         the span</text></g>",
        x(0.0),
        height - 4.0
    );
    // The ground: filled down to the bottom.
    for piece in &ground {
        let mut pts = String::new();
        for p in piece {
            let _ = write!(pts, "{:.1},{:.1} ", x(p[0]), y(p[1]));
        }
        let (a, b) = (piece[0], piece[piece.len() - 1]);
        let _ = write!(
            o,
            "<polygon points=\"{pts}{:.1},{:.1} {:.1},{:.1}\" fill=\"#efe4d0\" stroke=\"none\"/>\
             <polyline points=\"{pts}\" fill=\"none\" stroke=\"#7a5a2a\" stroke-width=\"1.5\"/>",
            x(b[0]),
            y(z0),
            x(a[0]),
            y(z0)
        );
    }
    // The required zone.
    let zone_style = "fill=\"#e53935\" fill-opacity=\"0.18\" stroke=\"#c62828\" \
                      stroke-dasharray=\"4 3\" stroke-width=\"1\"";
    match (cut.zone_width, f.band, measure) {
        (Some(b), Some(_), _) => {
            let _ = write!(
                o,
                "<rect x=\"{:.1}\" y=\"{:.1}\" width=\"{:.1}\" height=\"{:.1}\" {zone_style}/>",
                x(-b),
                y(z1),
                2.0 * b * s,
                (z1 - z0) * s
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
                (hi - lo) * s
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
        for p in &b.outline {
            let q = cut.uz(*p);
            let _ = write!(pts, "{:.1},{:.1} ", x(q[0]), y(q[1]));
        }
        let c = cut.uz(b.centre);
        let _ = write!(
            o,
            "<polygon points=\"{pts}\" fill=\"#90b8e8\" fill-opacity=\"0.35\" stroke=\"#3a6ea8\" \
             stroke-width=\"1\"/><circle cx=\"{:.1}\" cy=\"{:.1}\" r=\"2\" fill=\"#3a6ea8\"/>",
            x(c[0]),
            y(c[1])
        );
    }
    // The wires crossing here.
    let label_all = cut.wires.len() <= 16;
    for wire in &cut.wires {
        let q = cut.uz(wire.at);
        let own = wire.section == f.section && wire.span == f.span;
        let _ = write!(
            o,
            "<circle cx=\"{:.1}\" cy=\"{:.1}\" r=\"3\" fill=\"{}\"/>",
            x(q[0]),
            y(q[1]),
            if own { "#555" } else { "#222" }
        );
        if label_all && !own {
            let _ = write!(
                o,
                "<text x=\"{:.1}\" y=\"{:.1}\" fill=\"#333\" font-size=\"9\">{}</text>",
                x(q[0]) + 5.0,
                y(q[1]) - 4.0,
                esc(&wire_label(wire))
            );
        }
    }
    // The distance as measured: from the wire to the target (vertical:
    // straight over the target, the wire's height carried across dotted).
    let (dw, dt) = (
        [x(drawn_w[0]), y(drawn_w[1])],
        [x(drawn_t[0]), y(drawn_t[1])],
    );
    if measure == Measure::Vertical && (drawn_w[0] - w[0]).abs() > 1e-6 {
        let _ = write!(
            o,
            "<line x1=\"{:.1}\" y1=\"{:.1}\" x2=\"{:.1}\" y2=\"{:.1}\" stroke=\"#000\" \
             stroke-dasharray=\"2 2\"/>",
            x(w[0]),
            y(w[1]),
            dw[0],
            dw[1]
        );
    }
    let _ = write!(
        o,
        "<line x1=\"{:.1}\" y1=\"{:.1}\" x2=\"{:.1}\" y2=\"{:.1}\" stroke=\"#000\" \
         stroke-width=\"1.5\"/>",
        dw[0], dw[1], dt[0], dt[1]
    );
    let mid = [(dw[0] + dt[0]) / 2.0, (dw[1] + dt[1]) / 2.0];
    let words = if row.below {
        format!("{} m < {} m", fmt(row.found, 2), fmt(row.required, 2))
    } else {
        format!("{} m ≥ {} m", fmt(row.found, 2), fmt(row.required, 2))
    };
    let _ = write!(
        o,
        "<text x=\"{:.1}\" y=\"{:.1}\" font-weight=\"bold\" fill=\"{}\" stroke=\"#fff\" \
         stroke-width=\"3\" paint-order=\"stroke\">{}</text>",
        mid[0] + 6.0,
        mid[1],
        if row.below { "#b00" } else { "#14529a" },
        esc(&words)
    );
    // The target.
    let (tx, ty) = (x(t[0]), y(t[1]));
    let colour = if f.class.is_some() {
        "#6a1b9a"
    } else {
        "#5d4037"
    };
    let _ = write!(
        o,
        "<path d=\"M{:.1} {:.1}L{:.1} {:.1}M{:.1} {:.1}L{:.1} {:.1}\" stroke=\"{colour}\" \
         stroke-width=\"2\"/><text x=\"{:.1}\" y=\"{:.1}\" fill=\"{colour}\">{}</text>",
        tx - 5.0,
        ty - 5.0,
        tx + 5.0,
        ty + 5.0,
        tx - 5.0,
        ty + 5.0,
        tx + 5.0,
        ty - 5.0,
        tx + 7.0,
        ty + 12.0,
        esc(&row.target)
    );
    // The wire point checked.
    let _ = write!(
        o,
        "<circle cx=\"{:.1}\" cy=\"{:.1}\" r=\"4.5\" fill=\"{}\" stroke=\"#fff\" \
         stroke-width=\"1\"/><text x=\"{:.1}\" y=\"{:.1}\" font-weight=\"bold\">{}</text>",
        x(w[0]),
        y(w[1]),
        if row.below { "#d32f2f" } else { "#1e63b4" },
        x(w[0]) + 7.0,
        y(w[1]) - 6.0,
        esc(&row.span)
    );
    o.push_str("</svg>");
    o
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
                assert_eq!(t.rows.iter().filter(|x| x.1).count(), r.zone.findings.len());
                let d = document(&inp, "Example", "2026-12-12");
                let html = d.html();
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
