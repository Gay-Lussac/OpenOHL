// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The galloping report (roadmap O34 part 8): the ellipses of the wires of
//! each span and the clearance between them (Checks › Galloping ellipses,
//! `ohl clearance galloping`) as one printable page: the methods of the
//! parameter file with their lowest clearance, the pairs of wires below the
//! requirement, and per pair a **cross-section** to scale where the two
//! ellipses are nearest: both wires at rest, their ellipses, the required
//! distance round the first one, the other wires crossing there, the
//! distance and the required value written.
//!
//! Nothing is computed again: the pairs, distances and ellipses are the
//! check's ([`ohl_clearance::galloping::check`]), kept by [`checked`], which
//! the window and the command line run.

use std::fmt::Write as _;

use ohl_clearance::galloping::{self, AxisFormula, Ellipse, GallopingParams, GallopingWire};
use ohl_clearance::wire_cut::{WireCut, WireIndex};
use ohl_clearance::written::decimals;
use ohl_clearance::zone_cut::{MAX_CUTS, MAX_HALF_WIDTH};
use ohl_core::budget::Budget;
use ohl_document::{Column, Document, Judgement, Table};
use ohl_line::Line;

use crate::figure::{Frame, Labels, Style, ZONE_STYLE, around, found_words, not_drawn};
use crate::wire_clearances::wire_name;
use crate::{Report, fmt, gis, out_of_date, warns};

/// The least half width of a cross-section, m.
const LEAST_HALF_WIDTH: f64 = 8.0;

/// One pair of wires by one method, as the check gives it.
#[derive(Debug, Clone)]
pub struct Pair {
    /// Method name.
    pub method: String,
    /// First wire's section and span.
    pub a: (String, usize),
    /// Second wire's.
    pub b: (String, usize),
    /// Smallest distance between the ellipses, m, less both wires' outer
    /// radii (0: they overlap).
    pub distance: f64,
    /// Required, m (none: the file gives none).
    pub required: Option<f64>,
    /// Where, fraction of the first wire's span.
    pub at: f64,
    /// Both ellipses' axes at their largest (major, minor), m.
    pub axes: [[f64; 2]; 2],
    /// Both wires at rest there.
    pub rest: [[f64; 3]; 2],
    /// The ellipses there, in the plane square to the first wire's span:
    /// (right, up) from its position at rest.
    pub ellipses: [Ellipse; 2],
    /// Both wires' outer radii together, m (taken off the distance).
    pub radii: f64,
    /// Its cross-section (none: not drawn).
    pub cut: Option<Box<WireCut>>,
}

impl Pair {
    /// Below its requirement.
    pub fn short(&self) -> bool {
        self.required.is_some_and(|q| self.distance < q)
    }

    /// The distance less the requirement (none: 0), m: what the pairs are
    /// sorted by.
    fn margin(&self) -> f64 {
        self.distance - self.required.unwrap_or(0.0)
    }
}

/// What the check found in one weather case.
#[derive(Debug, Clone)]
pub struct Checked {
    /// Weather case.
    pub case: String,
    /// The parameters checked with.
    pub params: GallopingParams,
    /// The pairs, worst first.
    pub rows: Vec<Pair>,
    /// Notes (the parameters' cases, what the wires' solve leaves out).
    pub notes: Vec<String>,
    /// What was not checked ([`galloping::notes`], sections not solved).
    pub safety: Vec<String>,
    /// How many pairs × methods were not checked
    /// ([`galloping::unchecked`]).
    pub unchecked: usize,
    /// How many sections did not solve: their wires are paired with none.
    pub not_solved: usize,
    /// Only some routes or circuits were checked: other wires of the line
    /// can cross a cross-section without being in it (set by who chose
    /// them; [`checked`] knows only the wires it is given).
    pub part: bool,
}

impl Checked {
    /// Something was left out: it is never a pass.
    pub fn incomplete(&self) -> bool {
        self.unchecked > 0 || self.not_solved > 0
    }

    /// What its cross-sections leave out, in a sentence.
    fn not_drawn(&self) -> String {
        not_drawn(&[
            ("jumpers", true),
            ("wires of the routes and circuits not checked", self.part),
            ("wires of sections not solved", self.not_solved > 0),
        ])
    }

    /// How many pairs × methods are below the requirement.
    pub fn below(&self) -> usize {
        self.rows.iter().filter(|r| r.short()).count()
    }
}

/// Checks `wires` in weather case `case` by `params`: every pair, worst
/// first, with the cross-sections of those below their requirement and of
/// each method's nearest (at most [`MAX_CUTS`]). `failed`: the sections that
/// did not solve, each with why (`S1: why`); `notes`: what else is said.
///
/// Expected cost: the check's ([`galloping::check`]) and, per cross-section,
/// the few wires crossing it.
pub fn checked(
    params: &GallopingParams,
    wires: &[GallopingWire],
    case: &str,
    failed: &[String],
    notes: Vec<String>,
    budget: &Budget,
) -> Result<Checked, String> {
    let mut found = galloping::check(params, wires, budget)?;
    let margin = |p: &galloping::GallopingPair| p.distance - p.required.unwrap_or(0.0);
    found.sort_by(|a, b| margin(a).total_cmp(&margin(b)));
    let mut seen = vec![false; params.methods.len()];
    let mut drawn = 0;
    let index = WireIndex::new(wires.iter().map(|w| &w.wire));
    let name = |k: usize| (wires[k].wire.section.clone(), wires[k].wire.span);
    let rows = found
        .into_iter()
        .map(|p| {
            let radii = wires[p.a].wire.outer_radius() + wires[p.b].wire.outer_radius();
            let first = !std::mem::replace(&mut seen[p.method], true);
            let draw = (p.violates() || first) && drawn < MAX_CUTS;
            let mut row = Pair {
                method: params.methods[p.method].name.clone(),
                a: name(p.a),
                b: name(p.b),
                distance: p.distance,
                required: p.required,
                at: p.at,
                axes: p.axes,
                rest: p.rest,
                ellipses: p.ellipses,
                radii,
                cut: None,
            };
            if draw {
                drawn += 1;
                row.cut = cut(&row, &wires[p.a].wire.points).map(|mut c| {
                    index.add_wires(&mut c);
                    Box::new(c)
                });
            }
            row
        })
        .collect();
    let mut safety: Vec<String> = failed
        .iter()
        .map(|f| {
            format!("NOT CHECKED: section {f} — not solved in \"{case}\", its wires are in no pair")
        })
        .collect();
    safety.extend(galloping::notes(params, wires));
    let mut notes = notes;
    if !wires.is_empty() {
        notes.insert(0, galloping::NOT_THE_STRUCTURES.to_owned());
    }
    Ok(Checked {
        case: case.to_owned(),
        params: params.clone(),
        rows,
        notes,
        safety,
        unchecked: galloping::unchecked(params, wires).len(),
        not_solved: failed.len(),
        part: false,
    })
}

/// The plane of a pair's cross-section: square to the first wire's span
/// (`points`) from end to end, as the check compares the ellipses, through
/// its position at rest.
fn cut(p: &Pair, points: &[[f64; 3]]) -> Option<WireCut> {
    let (f, l) = (points.first()?, points.last()?);
    let d = [l[0] - f[0], l[1] - f[1]];
    let n = d[0].hypot(d[1]);
    if n <= 0.0 {
        return None;
    }
    let zone = p.required.unwrap_or(0.0) + p.radii;
    let reach = (p.ellipses.iter().zip([zone, 0.0]))
        .flat_map(|(e, by)| outline(e, by, 72))
        .map(|q| q[0].abs())
        .fold(0.0, f64::max);
    Some(WireCut {
        origin: p.rest[0],
        along: [d[0] / n, d[1] / n],
        half_width: (reach + 3.0).clamp(LEAST_HALF_WIDTH, MAX_HALF_WIDTH),
        target: p.rest[1],
        other: None,
        wires: Vec::new(),
        surroundings: false,
        part: false,
        swing: false,
        ground: Vec::new(),
        zone_width: None,
    })
}

/// `n` points of the ellipse, each moved outwards (square to it) by `by`
/// m.
fn outline(e: &Ellipse, by: f64, n: usize) -> Vec<[f64; 2]> {
    let (s, c) = e.tilt.sin_cos();
    (0..n)
        .map(|k| {
            let t = std::f64::consts::TAU * k as f64 / n as f64;
            let p = e.point(t);
            let (a, b) = (e.semi_minor * t.cos(), e.semi_major * t.sin());
            // (Nothing or a line: straight out from its centre line.)
            let (a, b) = match a.hypot(b) {
                l if l > 1e-12 => (a / l, b / l),
                _ => (t.cos(), t.sin()),
            };
            [p[0] + by * (a * s + b * c), p[1] + by * (a * c - b * s)]
        })
        .collect()
}

/// The nearest points of the two ellipses drawn (none: they meet).
fn nearest(a: &Ellipse, b: &Ellipse) -> Option<[[f64; 2]; 2]> {
    if galloping::ellipse_distance(a, b) <= 0.0 {
        return None;
    }
    let (pa, pb) = (outline(a, 0.0, 180), outline(b, 0.0, 180));
    let mut best = (f64::INFINITY, [pa[0], pb[0]]);
    for p in &pa {
        for q in &pb {
            let d = (p[0] - q[0]).hypot(p[1] - q[1]);
            if d < best.0 {
                best = (d, [*p, *q]);
            }
        }
    }
    Some(best.1)
}

/// An axis of a method in words: its terms (`1.2 D + 0.3 m`, `0.4 A`;
/// none: `0`).
pub fn axis_words(a: &AxisFormula) -> String {
    let num = |x: f64| format!("{}", (x * 1e6).round() / 1e6);
    let mut terms = Vec::new();
    for (k, what) in [
        (a.sag, "D"),
        (a.span, "L"),
        (a.sqrt_sag, "√D"),
        (a.diameter, "d"),
        (a.major, "A"),
    ] {
        if k != 0.0 {
            terms.push(format!("{} {what}", num(k)));
        }
    }
    if a.log_factor != 0.0 {
        terms.push(format!(
            "{} n d ln({} D / (n² d))",
            num(a.log_factor),
            num(a.log_scale)
        ));
    }
    if a.constant != 0.0 {
        terms.push(format!("{} m", num(a.constant)));
    }
    if terms.is_empty() {
        "0".to_owned()
    } else {
        terms.join(" + ")
    }
}

/// What the report is made from.
#[derive(Clone, Copy)]
pub struct Inputs<'a> {
    /// The line checked.
    pub line: &'a Line,
    /// Per weather case what the check found (each with the same
    /// parameters).
    pub cases: &'a [Checked],
    /// Where the check comes from (`Checks › Galloping ellipses`).
    pub source: &'a str,
    /// What changed since it ran (none: nothing).
    pub stale: Option<&'a str>,
}

/// A row of the report's tables.
#[derive(Debug, Clone)]
pub struct Row<'a> {
    /// The number of its cross-section (none: not drawn).
    pub drawing: Option<usize>,
    /// The weather case.
    pub case: &'a str,
    /// What was found in it.
    pub of: &'a Checked,
    /// The pair.
    pub pair: &'a Pair,
}

/// Every pair, worst first over the weather cases, its cross-section
/// numbered.
pub fn rows<'a>(inp: &Inputs<'a>) -> Vec<Row<'a>> {
    let mut out: Vec<Row<'a>> = (inp.cases.iter())
        .flat_map(|c| {
            c.rows.iter().map(|pair| Row {
                drawing: None,
                case: &c.case,
                of: c,
                pair,
            })
        })
        .collect();
    out.sort_by(|a, b| a.pair.margin().total_cmp(&b.pair.margin()));
    let drawn = out.iter_mut().filter(|r| r.pair.cut.is_some());
    for (k, r) in drawn.take(MAX_CUTS).enumerate() {
        r.drawing = Some(k + 1);
    }
    out
}

/// The rows of the page's table: the pairs below their requirement and
/// those drawn (each method's nearest).
fn listed<'r, 'a>(rows: &'r [Row<'a>]) -> impl Iterator<Item = &'r Row<'a>> {
    (rows.iter()).filter(|r| r.pair.short() || r.drawing.is_some())
}

/// A table of pairs: those below their requirement flagged.
fn table<'r, 'a: 'r>(line: &Line, rows: impl Iterator<Item = &'r Row<'a>>) -> Table {
    let mut t = Table::new(vec![
        Column::num("Drawing"),
        Column::text("Case"),
        Column::text("Method"),
        Column::text("Wire"),
        Column::text("From"),
        Column::text("To"),
        Column::text("Circuit"),
        Column::text("Phase"),
        Column::text("Other wire"),
        Column::text("Its circuit"),
        Column::text("Its phase"),
        Column::num("Distance (m)"),
        Column::num("Required (m)"),
        Column::num("Margin (m)"),
        Column::num("Along the span (%)"),
        Column::text("Ellipse A × B (m)"),
        Column::text("Other ellipse A × B (m)"),
        Column::num("Wire X (m)"),
        Column::num("Wire Y (m)"),
        Column::num("Wire Z (m)"),
        Column::num("Other X (m)"),
        Column::num("Other Y (m)"),
        Column::num("Other Z (m)"),
    ]);
    ohl_line::lookups::indexed(line, None, || {
        for r in rows {
            let p = r.pair;
            let of = |s: &str| {
                line.section_by_id(s).map_or_else(Default::default, |s| {
                    (s.circuit_name.clone(), s.phase_label.clone())
                })
            };
            let [from, to] = line.span_structures(&p.a.0, p.a.1);
            let ((circuit, phase), (other_circuit, other_phase)) = (of(&p.a.0), of(&p.b.0));
            let axes = |x: [f64; 2]| format!("{} × {}", fmt(x[0], 2), fmt(x[1], 2));
            let d = (p.required).map_or(2, |q| decimals(p.distance, q, 2));
            let mut cells = vec![
                r.drawing.map_or(String::new(), |k| k.to_string()),
                r.case.to_owned(),
                p.method.clone(),
                wire_name(&p.a),
                from,
                to,
                circuit,
                phase,
                wire_name(&p.b),
                other_circuit,
                other_phase,
                fmt(p.distance, d),
                crate::opt(p.required, d),
                (p.required).map_or(String::new(), |q| format!("{:+.d$}", p.distance - q)),
                fmt(p.at * 100.0, 0),
                axes(p.axes[0]),
                axes(p.axes[1]),
            ];
            for x in p.rest {
                cells.extend([fmt(x[0], 3), fmt(x[1], 3), fmt(x[2], 2)]);
            }
            t.row_flagged(cells, p.short());
        }
    });
    t
}

/// The methods: their ellipses and what each found.
fn methods_table(inp: &Inputs<'_>) -> Table {
    let mut t = Table::new(vec![
        Column::text("Case"),
        Column::text("Method"),
        Column::num("Loops n"),
        Column::text("Major axis A (m)"),
        Column::text("Minor axis B (m)"),
        Column::num("Tilt (°)"),
        Column::num("Centre above the wire (× A)"),
        Column::text("Along the span"),
        Column::num("Pairs"),
        Column::num("Below"),
        Column::num("Smallest distance (m)"),
    ]);
    for c in inp.cases {
        for m in &c.params.methods {
            let of = || c.rows.iter().filter(|r| r.method == m.name);
            let below = of().filter(|r| r.short()).count();
            t.row_flagged(
                vec![
                    c.case.clone(),
                    m.name.clone(),
                    m.loops.to_string(),
                    axis_words(&m.major),
                    axis_words(&m.minor),
                    format!("{}", m.tilt_deg),
                    format!("{}", m.centre_above_rest),
                    match m.along {
                        galloping::Along::Sine => "sine".into(),
                        galloping::Along::Constant => "constant".into(),
                    },
                    of().count().to_string(),
                    below.to_string(),
                    crate::opt(of().map(|r| r.distance).reduce(f64::min), 2),
                ],
                below > 0,
            );
        }
    }
    t
}

/// Whether a requirement was compared.
fn compared(inp: &Inputs<'_>) -> bool {
    (inp.cases.iter().flat_map(|c| &c.rows)).any(|r| r.required.is_some())
}

/// The report's verdict in one line.
pub fn verdict(inp: &Inputs<'_>) -> String {
    let pairs: usize = inp.cases.iter().map(|c| c.rows.len()).sum();
    let below: usize = inp.cases.iter().map(Checked::below).sum();
    let open = if inp.cases.iter().any(Checked::incomplete) || inp.stale.is_some() {
        " (NOT ALL CHECKED: see below)"
    } else {
        ""
    };
    let least = (inp.cases.iter().flat_map(|c| &c.rows))
        .map(|r| r.distance)
        .reduce(f64::min);
    let cases: Vec<String> = (inp.cases.iter())
        .map(|c| format!("\"{}\"", c.case))
        .collect();
    let cases = cases.join(", ");
    match (least, compared(inp)) {
        (None, _) => format!("NOT CHECKED: no two wires of a span to compare in {cases}{open}"),
        (Some(d), false) => format!(
            "distances only, the parameters give no requirement: the smallest {} m of {pairs} \
             pairs of wires × methods in {cases}{open}",
            fmt(d, 2)
        ),
        (Some(_), true) if below > 0 => format!(
            "{below} of {pairs} pairs of wires × methods below the requirement in {cases}{open}"
        ),
        (Some(d), true) => format!(
            "every one of {pairs} pairs of wires × methods keeps the requirement in {cases}, the \
             smallest distance {} m{open}",
            fmt(d, 2)
        ),
    }
}

/// What is not on the safe side or not checked, out of date first.
pub fn not_safe(inp: &Inputs<'_>) -> Vec<String> {
    let mut out: Vec<String> = (inp.stale)
        .map(|what| out_of_date("the galloping ellipses", inp.source, what))
        .into_iter()
        .collect();
    for c in inp.cases {
        let warned = c.notes.iter().filter(|n| warns(n));
        ohl_clearance::solve_notes::add(&mut out, c.safety.iter().chain(warned).cloned());
    }
    out
}

/// How the report's values are defined, and the check's other notes.
pub fn definitions(inp: &Inputs<'_>) -> Vec<String> {
    let mut out = vec![format!("Check: {}.", inp.source)];
    if let Some(p) = inp.cases.first().map(|c| &c.params) {
        let requirement = match &p.required {
            None => "no requirement: distances only".to_owned(),
            Some(ohl_clearance::rules::Requirement::Fixed(d)) => {
                format!("required {} m", fmt(*d, 2))
            }
            Some(_) => "required by the pair's voltage".to_owned(),
        };
        let name = if p.name.is_empty() {
            "the parameter file"
        } else {
            &p.name
        };
        out.push(format!(
            "Parameters: {name}, {requirement}; {} stations along the span and the middle of \
             each loop; the wires solved by {}. The coefficients are the file's: OpenOHL gives \
             none.",
            p.stations.saturating_sub(1),
            p.calculation
                .map_or("each section's own calculation".to_owned(), |c| c.label())
        ));
    }
    out.push(
        "Ellipse: the space an iced wire may sweep when it gallops, in the plane square to the \
         span; its axes A and B from the wire's sag D in the weather case, the span L, the \
         conductor's diameter d and the loops n, at their largest in the tables."
            .into(),
    );
    out.push(
        "Distance: the smallest between the two ellipses along the span, less both wires' outer \
         radii (bundle, conductor, ice): the check's own value, as its window lists it; 0: they \
         overlap."
            .into(),
    );
    out.push(
        "Compared: every two wires hanging between the same two structures. Not part of this \
         check: the ellipses against structures, the ground, jumpers and wires of other spans \
         or lines."
            .into(),
    );
    out.push(
        "Cross-sections: to scale, where the two ellipses are nearest, looking along the first \
         wire's span from its first structure: the first wire at rest and its ellipse (red), the \
         other's (blue), the required distance with both wires' outer radii round the first \
         ellipse (red, dashed), the other wires there at rest (dots)."
            .into(),
    );
    let all = rows(inp);
    let (below, drawn) = (
        all.iter().filter(|r| r.pair.short()).count(),
        all.iter().filter(|r| r.drawing.is_some()).count(),
    );
    if below > MAX_CUTS {
        out.push(format!(
            "Cross-sections of the {drawn} worst pairs (at most {MAX_CUTS}); the table lists \
             every pair below the requirement."
        ));
    }
    let mut other = Vec::new();
    for c in inp.cases {
        let quiet = c.notes.iter().filter(|n| !warns(n));
        ohl_clearance::solve_notes::add(&mut other, quiet.cloned());
    }
    out.extend(other);
    out
}

/// The report.
///
/// Expected cost: linear in the pairs; at most [`MAX_CUTS`] drawings of
/// about a millisecond.
pub fn report(inp: &Inputs<'_>, title: &str, date: &str) -> Report {
    let rows = rows(inp);
    let not_safe = not_safe(inp);
    let words = crate::head_line(&verdict(inp), &not_safe);
    let notes = definitions(inp);
    let below = rows.iter().any(|r| r.pair.short());
    let judged = Judgement::of(
        below,
        compared(inp),
        std::iter::once(&words).chain(&not_safe),
    );
    let main = table(inp.line, listed(&rows));
    let methods = methods_table(inp);
    let mut d = Document::new("Galloping report", title, date);
    d.h2("What it holds");
    crate::head(&mut d, judged, words.clone(), &not_safe);
    d.list(notes.clone());
    d.h2("Methods");
    d.table(methods.clone());
    d.h2("Pairs of wires");
    if main.rows.len() < rows.len() {
        d.para(format!(
            "The pairs below the requirement and each method's nearest: {} of {}. The table \
             \"every pair\" beside this page (CSV) lists them all.",
            main.rows.len(),
            rows.len()
        ));
    }
    d.table(main.clone());
    if rows.iter().any(|r| r.drawing.is_some()) {
        d.h2("Cross-sections");
    }
    for r in &rows {
        let (Some(n), Some(cut)) = (r.drawing, r.pair.cut.as_deref()) else {
            continue;
        };
        let p = r.pair;
        d.h3(format!(
            "{n}. {} and {}, {}: {}",
            wire_name(&p.a),
            wire_name(&p.b),
            p.method,
            words_of(p)
        ));
        d.para(caption(inp.line, r));
        let frame = frame(cut, p);
        d.figure(svg(cut, p, &frame), legend(cut, r, &frame));
    }
    Report {
        document: d,
        layers: Some(gis::galloping_layers(&rows).into()),
        others: vec![
            ("every pair", table(inp.line, rows.iter()).into()),
            ("methods", methods.into()),
        ],
        table: main,
        verdict: words,
        not_safe,
        notes,
    }
}

/// The distance against the requirement, in words.
fn words_of(p: &Pair) -> String {
    match p.required {
        Some(q) => found_words(p.distance, q),
        None => format!("{} m", fmt(p.distance, 2)),
    }
}

/// The words over a cross-section: where, in which case, how large.
fn caption(line: &Line, r: &Row<'_>) -> String {
    let p = r.pair;
    let [from, to] = line.span_structures(&p.a.0, p.a.1);
    let e = |k: usize| {
        format!(
            "{} × {} m",
            fmt(2.0 * p.ellipses[k].semi_major, 2),
            fmt(2.0 * p.ellipses[k].semi_minor, 2)
        )
    };
    let at = |k: usize| {
        let x = p.rest[k];
        format!("({}, {}, {})", fmt(x[0], 2), fmt(x[1], 2), fmt(x[2], 2))
    };
    format!(
        "Between {from} and {to}, at {} % of the span, in {}. Ellipses here: {} {} and {} {}. \
         Wires at rest: {} and {}. Both wires' outer radii, taken off the distance: {} m.",
        fmt(p.at * 100.0, 0),
        r.case,
        wire_name(&p.a),
        e(0),
        wire_name(&p.b),
        e(1),
        at(0),
        at(1),
        fmt(p.radii, 3)
    )
}

/// The words under a cross-section.
fn legend(cut: &WireCut, r: &Row<'_>, frame: &Frame) -> String {
    let p = r.pair;
    let zone = if p.required.is_some() {
        "; dashed: the required distance and both wires' outer radii round it"
    } else {
        ""
    };
    let left_out = (frame.break_words()).map_or(String::new(), |w| format!(" {w}"));
    format!(
        "Looking along the span, to scale, ±{} m across. Red: {} at rest and its ellipse{zone}; \
         blue: {} at rest and its ellipse; dots: the other wires at rest.{}{left_out}",
        fmt(cut.half_width, 0),
        wire_name(&p.a),
        wire_name(&p.b),
        r.of.not_drawn()
    )
}

/// The frame: the ellipses, the zone and the wires there.
fn frame(cut: &WireCut, p: &Pair) -> Frame {
    let z = p.rest[0][2];
    let zone = p.required.unwrap_or(0.0) + p.radii;
    let mut parts: Vec<(f64, f64)> = (p.ellipses.iter().zip([zone, 0.0]))
        .map(|(e, by)| {
            let up = || outline(e, by, 72).into_iter().map(|q| z + q[1]);
            (
                up().fold(f64::INFINITY, f64::min),
                up().fold(f64::NEG_INFINITY, f64::max),
            )
        })
        .collect();
    parts.extend(p.rest.iter().map(|x| (x[2], x[2])));
    parts.extend(cut.wires.iter().map(|w| (w.at[2], w.at[2])));
    Frame::fitted((-cut.half_width, cut.half_width), &parts)
}

/// The cross-section as an SVG element (no external reference).
fn svg(cut: &WireCut, p: &Pair, frame: &Frame) -> String {
    const COLOURS: [&str; 2] = ["#c62828", "#1e63b4"];
    let z = p.rest[0][2];
    let px = |q: [f64; 2]| [frame.x(q[0]), frame.y(z + q[1])];
    let path = |pts: &[[f64; 2]]| {
        let mut s = String::new();
        for q in pts {
            let _ = write!(s, "{:.1},{:.1} ", q[0], q[1]);
        }
        s
    };
    let mut o = String::new();
    let mut labels = Labels::new(frame);
    frame.open(&mut o, "across (m), right looking along the span");
    if let Some(q) = p.required {
        let zone: Vec<[f64; 2]> = outline(&p.ellipses[0], q + p.radii, 72)
            .into_iter()
            .map(px)
            .collect();
        let _ = write!(o, "<polygon points=\"{}\" {ZONE_STYLE}/>", path(&zone));
    }
    for (e, colour) in p.ellipses.iter().zip(COLOURS) {
        let mut pts: Vec<[f64; 2]> = outline(e, 0.0, 72).into_iter().map(px).collect();
        let _ = write!(
            o,
            "<polygon points=\"{}\" fill=\"{colour}\" fill-opacity=\"0.10\" stroke=\"{colour}\" \
             stroke-width=\"1.5\"/>",
            path(&pts)
        );
        pts.extend(pts.first().copied());
        labels.polyline(&pts);
    }
    // The other wires there: dots, their names written last.
    let own = |w: &ohl_clearance::zone_cut::CutWire| {
        let is = |x: &(String, usize)| w.section == x.0 && w.span == x.1;
        is(&p.a) || is(&p.b)
    };
    let others: Vec<([f64; 2], String)> = (cut.wires.iter())
        .filter(|w| !own(w))
        .map(|w| {
            let u = cut.uz(w.at);
            (
                [frame.x(u[0]), frame.y(u[1])],
                wire_name(&(w.section.clone(), w.span)),
            )
        })
        .collect();
    for (q, _) in &others {
        let _ = write!(
            o,
            "<circle cx=\"{:.1}\" cy=\"{:.1}\" r=\"3\" fill=\"#222\"/>",
            q[0], q[1]
        );
        labels.mark(*q, 3.0);
    }
    let rest = [0, 1].map(|k| {
        let u = cut.uz(p.rest[k]);
        [frame.x(u[0]), frame.y(u[1])]
    });
    for (q, colour) in rest.iter().zip(COLOURS) {
        let _ = write!(
            o,
            "<circle cx=\"{:.1}\" cy=\"{:.1}\" r=\"4\" fill=\"{colour}\" stroke=\"#fff\" \
             stroke-width=\"1\"/>",
            q[0], q[1]
        );
        labels.mark(*q, 4.0);
    }
    // The distance, between the ellipses' nearest points; they overlap: the
    // words alone.
    match nearest(&p.ellipses[0], &p.ellipses[1]) {
        Some([a, b]) => frame.distance(
            &mut o,
            &mut labels,
            [a[0], z + a[1]],
            [b[0], z + b[1]],
            &words_of(p),
            p.short(),
            0.0,
        ),
        None => {
            let [a, b] = p.ellipses.map(|e| px(e.centre));
            let mid = [(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0];
            labels.place(
                &mut o,
                &around(mid, 6.0),
                &format!("they overlap: {}", words_of(p)),
                Style {
                    bold: true,
                    fill: if p.short() { "#b00" } else { "#14529a" },
                    size: 10.0,
                },
            );
        }
    }
    for ((q, colour), name) in rest.iter().zip(COLOURS).zip([&p.a, &p.b]) {
        labels.place(
            &mut o,
            &around(*q, 7.0),
            &wire_name(name),
            Style {
                bold: true,
                fill: colour,
                size: 10.0,
            },
        );
    }
    for (q, name) in others.iter().take(16) {
        labels.place(
            &mut o,
            &around(*q, 5.0),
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

#[cfg(test)]
#[path = "galloping_tests.rs"]
mod tests;
