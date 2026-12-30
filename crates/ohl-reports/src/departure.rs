// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Departure angles and the largest blowout (roadmap O34).
//!
//! At each wire point of each structure, for the wire leaving it back and
//! the wire leaving it ahead, from the direction \\( \mathbf t \\) of the
//! wire's pull there as solved (a unit vector along the wire, away from the
//! point), with \\( \mathbf r \\) and \\( \mathbf a \\) the structure's
//! right and ahead axes in plan:
//!
//! - the **vertical angle** \\( \beta = \operatorname{atan2}(-t_z,
//!   \sqrt{t_x^2+t_y^2}) \\): below the horizontal positive, above it
//!   negative;
//! - the **horizontal angle** \\( \varphi = \operatorname{atan2}(\mathbf
//!   t\cdot\mathbf r,\ \pm\mathbf t\cdot\mathbf a) \\) between the wire in
//!   plan and the structure's axis on its side (ahead: \\( +\mathbf a \\),
//!   back: \\( -\mathbf a \\)), to the right of the line positive on both
//!   sides: on a structure turned along the bisector of a line angle
//!   \\( \alpha \\) to the right each side is \\( \alpha/2 \\) in still air,
//!   and back + ahead is the angle turned in plan;
//! - the **angle turned** in space \\( \gamma = 180^\circ -
//!   \angle(\mathbf t_{back}, \mathbf t_{ahead}) \\): 0 for a wire going
//!   straight through the clamp.
//!
//! The blowout is the one of the right-of-way check
//! ([`ohl_clearance::blowout::row_check`]) with no width allowed: how far
//! each span reaches to the right and to the left of its alignment.
//!
//! The angles are compared with the limits of the project's rule files
//! ([`against()`]); none given: not checked, said.

use std::collections::{BTreeMap, BTreeSet};

use ohl_clearance::calculation::{Calc, label, line_for};
use ohl_document::{Column, Document, Judgement, Table};
use ohl_line::{Line, Point};
use ohl_weather::{WeatherCase, WindSide};

use crate::sides::Sides;
use crate::warns;
use crate::{Report, Run, fmt, gis, opt};

mod against;
pub use against::{Against, LimitRow, Limits, against, limits_table};

/// What the report is made from.
pub struct Inputs<'a> {
    /// The line solved (its structures' local conditions on its spans when
    /// they are taken; only the part worked on where not the whole line
    /// is).
    pub line: &'a Line,
    /// The whole line (its alignments, its structures).
    pub whole: &'a Line,
    /// The wire types.
    pub library: &'a ohl_cables::Library,
    /// The weather cases taken.
    pub cases: &'a [WeatherCase],
    /// The calculations taken (none: each section's own).
    pub calculations: &'a [Calc],
    /// The sections taken (none: every one).
    pub sections: Option<&'a BTreeSet<String>>,
    /// What to say of the solve besides (local conditions taken or not).
    pub notes: &'a [String],
}

/// One side of a wire point.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Leaving {
    /// Below the horizontal, degrees (above: negative).
    pub vertical: f64,
    /// Between the wire in plan and the structure's axis on that side,
    /// degrees (to the right of the line positive).
    pub horizontal: f64,
}

/// A wire point in one solve.
#[derive(Debug, Clone, PartialEq)]
pub struct AngleRow {
    /// The section, and its point there (0 = its first).
    pub at: (String, usize),
    /// The structure.
    pub structure: String,
    /// The weather case.
    pub weather: String,
    /// The weather case with its calculation, in words.
    pub case: String,
    /// The wind, in words (empty: none).
    pub wind: &'static str,
    /// The wire leaving back, ahead (none: the section ends there).
    pub sides: [Option<Leaving>; 2],
    /// The angle turned in space, degrees (none: only one side).
    pub turned: Option<f64>,
}

/// How far a span reaches beside the alignment in one solve.
#[derive(Debug, Clone, PartialEq)]
pub struct BlowoutRow {
    /// The section, and the span in it (0 = its first).
    pub at: (String, usize),
    /// The weather case with its calculation, in words.
    pub case: String,
    /// The wind, in words (empty: none).
    pub wind: &'static str,
    /// To the right of the alignment, m (negative: it stays to the left of
    /// it), and where.
    pub right: (f64, Point),
    /// To the left, m, and where.
    pub left: (f64, Point),
}

/// The departure angles and the blowout.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Departure {
    /// Every wire point in every solve.
    pub angles: Vec<AngleRow>,
    /// Every span in every solve.
    pub blowout: Vec<BlowoutRow>,
    /// The weather cases taken.
    pub cases: Vec<String>,
    /// What did not solve, with its case.
    pub failed: Vec<String>,
    /// Stopped before every case was made.
    pub stopped: bool,
    /// Whether the line has an alignment to measure the blowout from.
    pub alignments: bool,
    /// The most a wire lies off the points it is measured at, m.
    pub polyline_error: f64,
    /// What the solves say.
    pub notes: Vec<String>,
}

/// The wind of a solve: which case and in which words.
fn winds(case: &WeatherCase) -> Vec<(WeatherCase, &'static str)> {
    if case.wind_pressure.si() <= 0.0 {
        return vec![(case.clone(), "")];
    }
    if case.oblique().is_some() {
        return vec![(case.clone(), "at the case's own angle")];
    }
    let words = |s: WindSide| match s {
        WindSide::Right => "from the right",
        WindSide::Left => "from the left",
    };
    if let Some(s) = case.own_side() {
        return vec![(case.clone(), words(s))];
    }
    [WindSide::Right, WindSide::Left]
        .into_iter()
        .map(|s| {
            let c = WeatherCase {
                wind_from: s,
                ..case.clone()
            };
            (c, words(s))
        })
        .collect()
}

/// The two angles of a wire leaving along `t` (any length): `right` and
/// `out` the structure's right axis and its axis on that side. None: no
/// pull there.
pub fn leaving(t: Point, right: [f64; 2], out: [f64; 2]) -> Option<Leaving> {
    let plan = t[0].hypot(t[1]);
    if plan.hypot(t[2]) <= 0.0 {
        return None;
    }
    let dot = |v: [f64; 2]| t[0] * v[0] + t[1] * v[1];
    Some(Leaving {
        vertical: (-t[2]).atan2(plan).to_degrees(),
        horizontal: dot(right).atan2(dot(out)).to_degrees(),
    })
}

/// The angle a wire turns at a clamp it leaves along `a` and along `b`,
/// degrees: 0 straight through.
pub fn turned(a: Point, b: Point) -> Option<f64> {
    let cross = [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ];
    let norm = |v: Point| v[0].hypot(v[1]).hypot(v[2]);
    let dot = a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
    (norm(a) > 0.0 && norm(b) > 0.0).then(|| 180.0 - norm(cross).atan2(dot).to_degrees())
}

/// The departure angles and the blowout of `inp`.
///
/// Expected cost: one solve of the line per weather case, wind side and
/// calculation, those side by side on `run`'s threads; `run.progress`
/// counts the weather cases with their calculations.
pub fn departure(inp: &Inputs<'_>, run: &Run<'_>) -> Departure {
    let sides = Sides::of(inp.whole);
    let centres = ohl_clearance::blowout::centrelines(inp.whole);
    let solves: Vec<(&WeatherCase, Calc)> = inp
        .cases
        .iter()
        .flat_map(|c| inp.calculations.iter().map(move |k| (c, *k)))
        .collect();
    let stopped = || run.cancel.as_ref().is_some_and(|c| c.is_cancelled());
    let budget = {
        let b = ohl_loads::default_budget();
        match &run.cancel {
            Some(c) => b.cancel_token(c.clone()),
            None => b,
        }
    };
    let taken = |id: &str| inp.sections.is_none_or(|on| on.contains(id));
    let made: Vec<Option<Departure>> = ohl_construction::parallel(
        &solves,
        run.threads,
        &|f| f(),
        &|&(case, calc)| {
            let line = line_for(inp.line, calc);
            let line = &*line;
            let words = label(&case.name, calc);
            let mut out = Departure::default();
            ohl_line::lookups::indexed(line, Some(inp.library), || {
                for (c, wind) in winds(case) {
                    if stopped() {
                        return None;
                    }
                    let mut shapes = Vec::new();
                    let solved = ohl_line::solve::solve_line_with(line, inp.library, &c, &budget);
                    let solved = ohl_loads::implausible::as_solved(line, inp.library, &c, solved);
                    for (s, r) in line.sections.iter().zip(solved) {
                        match r {
                            Ok(shape) if taken(&s.id) => shapes.push(shape),
                            Err(e) if taken(&s.id) => {
                                out.failed.push(format!("{words}: section {}: {e}", s.id));
                            }
                            _ => {}
                        }
                    }
                    for shape in &shapes {
                        angles_of(
                            line,
                            &sides,
                            shape,
                            (&case.name, &words, wind),
                            &mut out.angles,
                        );
                    }
                    blowout_of(line, &centres, &shapes, &words, wind, &mut out);
                    ohl_clearance::solve_notes::add(
                        &mut out.notes,
                        ohl_clearance::solve_notes::of(line, Some(inp.library), &shapes, NOTES),
                    );
                }
                Some(out)
            })
        },
        run.progress,
    );
    let mut out = Departure {
        cases: inp.cases.iter().map(|c| c.name.clone()).collect(),
        alignments: !centres.is_empty(),
        notes: inp.notes.to_vec(),
        ..Departure::default()
    };
    for m in made {
        let Some(m) = m else {
            out.stopped = true;
            continue;
        };
        out.angles.extend(m.angles);
        out.blowout.extend(m.blowout);
        out.failed.extend(m.failed);
        out.polyline_error = out.polyline_error.max(m.polyline_error);
        ohl_clearance::solve_notes::add(&mut out.notes, m.notes);
    }
    out.stopped |= stopped();
    out
}

/// The angles at the points of one solved section.
fn angles_of(
    line: &Line,
    sides: &Sides<'_>,
    shape: &ohl_line::solve::SectionShape,
    (weather, case, wind): (&str, &str, &'static str),
    out: &mut Vec<AngleRow>,
) {
    let Some(section) = line.section_by_id(&shape.section) else {
        return;
    };
    for (k, p) in section.points.iter().enumerate() {
        let Some(structure) = line.structure(&p.structure) else {
            continue;
        };
        let (right, ahead) = sides.axes(&structure.id, structure.orientation_deg);
        // The spans held there with the wire's pull on the clamp: into the
        // span, along the wire.
        let before = k.checked_sub(1).and_then(|j| {
            Some((
                section.points[j].structure.as_str(),
                shape.spans.get(j)?.end_pulls[1],
            ))
        });
        let after = section
            .points
            .get(k + 1)
            .and_then(|q| Some((q.structure.as_str(), shape.spans.get(k)?.end_pulls[0])));
        let mut found = [None, None];
        for (other, t) in [before, after].into_iter().flatten() {
            let on = usize::from(sides.is_ahead(&structure.id, other));
            // (Both on one side, a wire turning back: the second put on
            // the other.)
            let on = if found[on].is_some() { 1 - on } else { on };
            let axis = if on == 1 {
                ahead
            } else {
                [-ahead[0], -ahead[1]]
            };
            found[on] = leaving(t, right, axis).map(|a| (a, t));
        }
        if found == [None, None] {
            continue;
        }
        out.push(AngleRow {
            at: (section.id.clone(), k),
            structure: structure.id.clone(),
            weather: weather.to_owned(),
            case: case.to_owned(),
            wind,
            sides: found.map(|f| f.map(|f| f.0)),
            turned: match found {
                [Some((_, a)), Some((_, b))] => turned(a, b),
                _ => None,
            },
        });
    }
}

/// How far the spans of `shapes` reach beside the alignments.
fn blowout_of(
    line: &Line,
    centres: &[ohl_clearance::blowout::Centreline],
    shapes: &[ohl_line::solve::SectionShape],
    case: &str,
    wind: &'static str,
    out: &mut Departure,
) {
    if centres.is_empty() {
        return;
    }
    let wires = ohl_clearance::checks::wires_of(line, shapes, &[]);
    for r in ohl_clearance::blowout::row_check(&wires, centres, 0.0, 0.0) {
        let w = &wires[r.wire];
        out.polyline_error = out.polyline_error.max(w.polyline_error);
        out.blowout.push(BlowoutRow {
            at: (w.section.clone(), w.span),
            case: case.to_owned(),
            wind,
            right: r.right,
            left: r.left,
        });
    }
}

/// A value and the solve giving it.
type Most<'a> = Option<(f64, &'a str, &'static str)>;

/// Keeps in `e` the larger (`sign` 1) or smaller (−1) of it and `v`.
fn keep<'a>(e: &mut Most<'a>, v: f64, sign: f64, case: &'a str, wind: &'static str) {
    if e.is_none_or(|(b, ..)| sign * v > sign * b) {
        *e = Some((v, case, wind));
    }
}

/// `glaze ice, wind from the left`.
fn solve_words(m: &Most<'_>) -> String {
    m.map_or(String::new(), |(_, case, wind)| {
        if wind.is_empty() {
            case.to_owned()
        } else {
            format!("{case}, wind {wind}")
        }
    })
}

/// The section's circuit and phase.
fn circuit_phase(line: &Line, section: &str) -> [String; 2] {
    line.section_by_id(section)
        .map_or_else(Default::default, |s| {
            [s.circuit_name.clone(), s.phase_label.clone()]
        })
}

/// One side of a wire point over every solve.
#[derive(Debug, Clone, Default)]
struct Extremes<'a> {
    structure: &'a str,
    /// Vertical least and largest, horizontal least and largest.
    of: [Most<'a>; 4],
    turned: Most<'a>,
}

/// Which side of which wire point: its structure's place in the line, the
/// section, its point there, ahead (1) or back (0).
type SideOf<'a> = (usize, &'a str, usize, usize);

/// Each side of each wire point over every solve, by structure in the
/// line's order.
fn extremes<'a>(line: &Line, d: &'a Departure) -> BTreeMap<SideOf<'a>, Extremes<'a>> {
    let mut by: BTreeMap<SideOf<'a>, Extremes<'a>> = BTreeMap::new();
    let place: BTreeMap<&str, usize> = line
        .structures
        .iter()
        .enumerate()
        .map(|(k, s)| (s.id.as_str(), k))
        .collect();
    for r in &d.angles {
        for (on, a) in r.sides.iter().enumerate() {
            let Some(a) = a else { continue };
            let at = place
                .get(r.structure.as_str())
                .copied()
                .unwrap_or(usize::MAX);
            let e = by.entry((at, &r.at.0, r.at.1, on)).or_default();
            e.structure = &r.structure;
            let values = [a.vertical, a.vertical, a.horizontal, a.horizontal];
            for ((m, v), sign) in e.of.iter_mut().zip(values).zip([1.0, -1.0, 1.0, -1.0]) {
                keep(m, v, sign, &r.case, r.wind);
            }
            if let Some(v) = r.turned {
                keep(&mut e.turned, v, 1.0, &r.case, r.wind);
            }
        }
    }
    by
}

/// `back`, `ahead`.
fn side_words(on: usize) -> &'static str {
    if on == 1 { "ahead" } else { "back" }
}

/// One of [`largest`].
pub type Largest<'a> = ((&'a str, usize), &'static str, [Option<f64>; 5]);

/// Each side of each wire point: the section and its point there, the
/// side, and over every solve the vertical angle's largest and least, the
/// horizontal one's most to the right and most to the left, the largest
/// angle turned (degrees).
pub fn largest<'a>(line: &Line, d: &'a Departure) -> Vec<Largest<'a>> {
    extremes(line, d)
        .into_iter()
        .map(|((_, section, point, on), e)| {
            let [a, b, c, f] = e.of.map(|m| m.map(|m| m.0));
            let values = [a, b, c, f, e.turned.map(|m| m.0)];
            ((section, point), side_words(on), values)
        })
        .collect()
}

/// The largest and the least angles of each side of each wire point.
pub fn table(line: &Line, d: &Departure) -> Table {
    let mut t = Table::new(vec![
        Column::text("Structure"),
        Column::text("Circuit"),
        Column::text("Phase"),
        Column::text("Section"),
        Column::text("Side"),
        Column::text("Towards"),
        Column::num("Vertical, largest (°)"),
        Column::text("In"),
        Column::num("Vertical, least (°)"),
        Column::text("In"),
        Column::num("Horizontal, most to the right (°)"),
        Column::text("In"),
        Column::num("Horizontal, most to the left (°)"),
        Column::text("In"),
        Column::num("Turned, largest (°)"),
        Column::text("In"),
    ]);
    let sides = Sides::of(line);
    for ((_, section, point, on), e) in extremes(line, d) {
        let [circuit, phase] = circuit_phase(line, section);
        let mut cells = vec![
            e.structure.to_owned(),
            circuit,
            phase,
            section.to_owned(),
            side_words(on).to_owned(),
            towards(line, &sides, section, point, on == 1),
        ];
        for m in e.of.iter().chain([&e.turned]) {
            cells.push(opt(m.map(|m| m.0), 2));
            cells.push(solve_words(m));
        }
        t.row(cells);
    }
    t
}

/// The structure a section's wire goes to on one side of its point.
fn towards(line: &Line, sides: &Sides<'_>, section: &str, point: usize, ahead: bool) -> String {
    let Some(s) = line.section_by_id(section) else {
        return String::new();
    };
    let Some(here) = s.points.get(point) else {
        return String::new();
    };
    let around: Vec<&str> = [point.checked_sub(1), Some(point + 1)]
        .into_iter()
        .flatten()
        .filter_map(|k| s.points.get(k))
        .map(|p| p.structure.as_str())
        .collect();
    around
        .iter()
        .find(|o| sides.is_ahead(&here.structure, o) == ahead)
        .or(around.last())
        .map_or(String::new(), |o| (*o).to_owned())
}

/// Every wire point in every solve.
pub fn cases_table(line: &Line, d: &Departure) -> Table {
    let mut t = Table::new(vec![
        Column::text("Structure"),
        Column::text("Circuit"),
        Column::text("Phase"),
        Column::text("Section"),
        Column::text("Weather case"),
        Column::text("Wind"),
        Column::num("Vertical back (°)"),
        Column::num("Vertical ahead (°)"),
        Column::num("Horizontal back (°)"),
        Column::num("Horizontal ahead (°)"),
        Column::num("Turned (°)"),
    ]);
    for r in &d.angles {
        let [circuit, phase] = circuit_phase(line, &r.at.0);
        let of = |f: fn(Leaving) -> f64, k: usize| opt(r.sides[k].map(f), 2);
        t.row(vec![
            r.structure.clone(),
            circuit,
            phase,
            r.at.0.clone(),
            r.case.clone(),
            r.wind.to_owned(),
            of(|a| a.vertical, 0),
            of(|a| a.vertical, 1),
            of(|a| a.horizontal, 0),
            of(|a| a.horizontal, 1),
            opt(r.turned, 2),
        ]);
    }
    t
}

/// A span's largest blowout over every solve.
#[derive(Debug, Clone, Copy)]
pub struct SpanBlowout<'a> {
    /// The section.
    pub section: &'a str,
    /// The span in it (0 = its first).
    pub span: usize,
    /// To the right: the solve giving it.
    pub right: &'a BlowoutRow,
    /// To the left.
    pub left: &'a BlowoutRow,
}

/// Each span's largest blowout, in the sections' order.
pub fn largest_blowout<'a>(line: &Line, d: &'a Departure) -> Vec<SpanBlowout<'a>> {
    let place: BTreeMap<&str, usize> = line
        .sections
        .iter()
        .enumerate()
        .map(|(k, s)| (s.id.as_str(), k))
        .collect();
    let mut by: BTreeMap<(Option<usize>, usize), SpanBlowout<'a>> = BTreeMap::new();
    for r in &d.blowout {
        let e = by
            .entry((place.get(r.at.0.as_str()).copied(), r.at.1))
            .or_insert(SpanBlowout {
                section: &r.at.0,
                span: r.at.1,
                right: r,
                left: r,
            });
        if r.right.0 > e.right.right.0 {
            e.right = r;
        }
        if r.left.0 > e.left.left.0 {
            e.left = r;
        }
    }
    by.into_values().collect()
}

/// Each span's largest blowout.
pub fn blowout_table(line: &Line, d: &Departure) -> Table {
    let mut t = Table::new(vec![
        Column::text("Section"),
        Column::num("Span"),
        Column::text("From"),
        Column::text("To"),
        Column::text("Circuit"),
        Column::text("Phase"),
        Column::num("Right (m)"),
        Column::num("X (m)"),
        Column::num("Y (m)"),
        Column::num("Z (m)"),
        Column::text("In"),
        Column::num("Left (m)"),
        Column::num("X (m)"),
        Column::num("Y (m)"),
        Column::num("Z (m)"),
        Column::text("In"),
    ]);
    for s in largest_blowout(line, d) {
        let [from, to] = line.span_structures(s.section, s.span);
        let [circuit, phase] = circuit_phase(line, s.section);
        let mut cells = vec![
            s.section.to_owned(),
            (s.span + 1).to_string(),
            from,
            to,
            circuit,
            phase,
        ];
        for ((v, p), r) in [(s.right.right, s.right), (s.left.left, s.left)] {
            cells.extend([
                fmt(v, 2),
                fmt(p[0], 3),
                fmt(p[1], 3),
                fmt(p[2], 2),
                solve_words(&Some((v, &r.case, r.wind))),
            ]);
        }
        t.row(cells);
    }
    t
}

/// How the angles and the blowout are defined.
pub fn definitions(d: &Departure) -> Vec<String> {
    vec![
        format!(
            "Weather cases: {}. A case with wind across the line is taken with the wind from the \
             right and from the left; one with a direction of its own as it is given.",
            d.cases.join(", ")
        ),
        "Vertical angle: between the wire where it leaves the wire point and the horizontal; \
         below it positive, above it negative (the wire pulls up)."
            .into(),
        "Horizontal angle: in plan, between the wire where it leaves the wire point and the \
         structure's axis along the line on that side; to the right of the line positive, on \
         the back side too. On a structure standing on the bisector of a line angle to the \
         right each side has half of it in still air (the wires parallel to the line), and \
         back + ahead is the angle the wire turns in plan."
            .into(),
        "Turned: the angle between the wire coming in and the wire going out at a clamp, in \
         space; 0 where it goes straight through. None where the wire ends."
            .into(),
        "Back and ahead: along the first alignment the structure stands on (on none: along its \
         own axis), whatever the order of a section's points."
            .into(),
        if d.alignments {
            "Blowout: how far a span reaches to the right and to the left of the alignment of \
             its structures, the wire's surface and the bundle with it; negative: the whole \
             span stays on the other side. The strings swing with the wires. The values of the \
             right-of-way check."
                .to_owned()
        } else {
            "Blowout: not in it (the line has no alignment to measure it from).".to_owned()
        },
    ]
}

/// What the solves say here: every note of theirs but the clearance checks'
/// on the structures (its words are of a clearance: [`RIGID`] says what it
/// means for an angle and the blowout); of the jumpers' estimated loads what
/// they change of the angles.
const NOTES: ohl_clearance::solve_notes::Check<'static> = ohl_clearance::solve_notes::Check {
    rigid: false,
    finds: ohl_clearance::solve_notes::Computed::Angles,
    ..ohl_clearance::solve_notes::Check::BETWEEN
};

/// The wires are solved with the structures rigid, at every calculation
/// level.
pub const RIGID: &str = "NOT ON THE SAFE SIDE — the structures rigid in the wire solve, at every \
     calculation level. Left out: that they give, lean and turn under the wires' pull and the \
     wind. Why it can be unsafe: where a structure gives, the wire is slacker, leaves its point \
     steeper and swings out further; where it leans across the line, its wires are carried out \
     with it; where it turns, the horizontal angles change by as much. So an angle and the \
     blowout can be larger than shown. Safe: keep a margin to a clamp's limit and to the edge of \
     the right of way, the more the softer the structures (wood and slender steel poles, long \
     crossarms).";

/// What is not on the safe side or not checked.
pub fn not_safe(d: &Departure, a: &Against) -> Vec<String> {
    let mut out = Vec::new();
    if d.stopped {
        out.push(
            "NOT CHECKED — stopped before every weather case was made: the cases missing are not \
             in the tables, and one of them can govern. Safe: make the report again and let it \
             finish."
                .to_owned(),
        );
    }
    out.extend(d.failed.iter().map(|f| {
        format!(
            "NOT CHECKED — not solved: {f}. Left out: its angles and its blowout. Safe: correct \
             the section (Setup › Model check) and make the report again."
        )
    }));
    if !d.alignments {
        out.push(
            "NOT CHECKED — the blowout: the line has no alignment to measure it from. Safe: lay \
             out the line's alignment and make the report again."
                .to_owned(),
        );
    }
    out.extend(a.not_checked.iter().cloned());
    out.push(RIGID.to_owned());
    out.push(
        "NOT ON THE SAFE SIDE — only the weather cases named here, every wire whole. Left out: \
         every other one, and what a broken wire turns. Why it can be unsafe: the largest \
         vertical angle is often the one of the case with the most ice or the hottest wire, the \
         least the one of the coldest, the largest blowout the one of the strongest wind on a \
         warm wire. Safe: take every weather case."
            .to_owned(),
    );
    if d.polyline_error > 5e-4 {
        out.push(format!(
            "NOT ON THE SAFE SIDE — the blowout is measured at the points the wire is drawn by. \
             Left out: between two of them the wire lies up to {:.0} mm further out. Safe: add \
             that to the blowout.",
            (d.polyline_error * 1000.0).ceil()
        ));
    }
    out.extend(d.notes.iter().filter(|n| warns(n)).cloned());
    out
}

/// What it holds, in one line.
pub fn verdict(line: &Line, d: &Departure) -> String {
    let up_to = |f: &dyn Fn(&Leaving) -> f64| {
        d.angles
            .iter()
            .flat_map(|r| r.sides.iter().flatten())
            .map(f)
            .fold(0.0, f64::max)
    };
    let points: BTreeSet<&(String, usize)> = d.angles.iter().map(|r| &r.at).collect();
    let spans = largest_blowout(line, d);
    let side = |v: Option<f64>| v.map_or("—".to_owned(), |v| format!("{v:.2} m"));
    let most = |f: &dyn Fn(&SpanBlowout<'_>) -> f64| spans.iter().map(f).max_by(f64::total_cmp);
    format!(
        "{} wire points, {} weather cases: vertical up to {:.1}°, horizontal up to {:.1}° to \
         either side; {} spans blown out up to {} right and {} left of the alignment{}{}.",
        points.len(),
        d.cases.len(),
        up_to(&|a| a.vertical),
        up_to(&|a| a.horizontal.abs()),
        spans.len(),
        side(most(&|s| s.right.right.0)),
        side(most(&|s| s.left.left.0)),
        if d.failed.is_empty() {
            String::new()
        } else {
            format!("; {} not solved", d.failed.len())
        },
        if d.stopped { "; stopped" } else { "" }
    )
}

/// The report of `d` on `line` (the whole one), its angles against
/// `limits`.
///
/// Expected cost: linear in the angles and the spans.
pub fn report(line: &Line, d: &Departure, limits: &Limits, title: &str, date: &str) -> Report {
    ohl_line::lookups::indexed(line, None, || report_in(line, d, limits, title, date))
}

fn report_in(line: &Line, d: &Departure, limits: &Limits, title: &str, date: &str) -> Report {
    let mut doc = Document::new("Departure angles and blowout", title, date);
    let a = against(line, d, limits);
    let not_safe = not_safe(d, &a);
    let mut notes = definitions(d);
    notes.extend(d.notes.iter().filter(|n| !warns(n)).cloned());
    let mut verdict = verdict(line, d);
    if limits.given.is_empty() {
        verdict.push_str(" No limit of the angles given: NOT CHECKED against one.");
    } else {
        verdict.push_str(&format!(
            " {} of {} angles over their limit{}.",
            a.over(),
            a.rows.len(),
            if a.not_checked.is_empty() {
                ""
            } else {
                "; NOT ALL CHECKED"
            }
        ));
    }
    let verdict = crate::head_line(&verdict, &not_safe);
    let judged = Judgement::of(a.over() > 0, true, not_safe.iter().chain([&verdict]));
    doc.h2("What it holds");
    crate::head(&mut doc, judged, verdict.clone(), &not_safe);
    doc.list(notes.clone());
    let (table, blowout, cases) = (table(line, d), blowout_table(line, d), cases_table(line, d));
    let limited = limits_table(line, limits, &a);
    if !limits.given.is_empty() {
        doc.h2("Departure angles against their limits");
        doc.table(limited.clone());
    }
    doc.h2("Departure angles: the largest and the least");
    doc.table(table.clone());
    if d.alignments {
        doc.h2("Largest blowout of each span");
        doc.table(blowout.clone());
    }
    doc.h2("Departure angles in every case");
    doc.table(cases.clone());
    let mut others = vec![("blowout", blowout.into()), ("every case", cases.into())];
    if !limits.given.is_empty() {
        others.insert(0, ("limits", limited.into()));
    }
    Report {
        document: doc,
        table,
        others,
        layers: Some(gis::departure_layers(line, d).into()),
        verdict,
        not_safe,
        notes,
    }
}

#[cfg(test)]
mod tests {
    use ohl_clearance::departure_limits::Angle;

    use super::*;
    use crate::tests::example;

    /// By hand. A wire leaving 5° below the horizontal on both sides of a
    /// straight structure turns 10°. On a structure on the bisector of a
    /// line angle of 30° to the right each side is 15° to the right.
    #[test]
    fn the_angles_by_hand() {
        let (right, ahead) = ([1.0, 0.0], [0.0, 1.0]);
        let back = [0.0, -1.0];
        let d5 = 5.0_f64.to_radians();
        let a = [0.0, d5.cos(), -d5.sin()];
        let b = [0.0, -d5.cos(), -d5.sin()];
        for (t, out) in [(a, ahead), (b, back)] {
            let l = leaving(t, right, out).unwrap();
            assert!((l.vertical - 5.0).abs() < 1e-9 && l.horizontal.abs() < 1e-9);
        }
        assert!((turned(a, b).unwrap() - 10.0).abs() < 1e-9);
        // Coming in from 15° left of the axis, going out 15° right of it.
        let h = 15.0_f64.to_radians();
        let (out, back_wire) = ([h.sin(), h.cos(), 0.0], [h.sin(), -h.cos(), 0.0]);
        let l = leaving(out, right, ahead).unwrap();
        let m = leaving(back_wire, right, back).unwrap();
        assert!((l.horizontal - 15.0).abs() < 1e-9 && (m.horizontal - 15.0).abs() < 1e-9);
        assert!((turned(out, back_wire).unwrap() - 30.0).abs() < 1e-9);
        // Straight through; no pull: no angle; up: negative.
        assert!(turned([1.0, 0.0, 0.0], [-1.0, 0.0, 0.0]).unwrap().abs() < 1e-9);
        assert_eq!(leaving([0.0; 3], right, ahead), None);
        assert!(leaving([0.0, 1.0, 1.0], right, ahead).unwrap().vertical < -44.9);
    }

    fn made() -> (Line, Departure) {
        let (line, library, cases) = example();
        let d = departure(
            &Inputs {
                line: &line,
                whole: &line,
                library: &library,
                cases: &cases,
                calculations: &[None],
                sections: None,
                notes: &[],
            },
            &Run {
                threads: 4,
                ..Run::default()
            },
        );
        (line, d)
    }

    /// A section on routes of different parameters is solved under the
    /// first route's only: said in both reports solved here.
    #[test]
    fn one_set_of_parameters_only_is_said() {
        let (mut line, library, cases) = example();
        assert!(line.routes.len() > 1);
        let mut other = line.parameters();
        other.defaults.insulator_stiffness *= 0.25;
        line.routes[1].parameters = Some(other);
        assert!(!line.parameter_sets().several().is_empty());
        let run = Run::default();
        let d = departure(
            &Inputs {
                line: &line,
                whole: &line,
                library: &library,
                cases: &cases[..1],
                calculations: &[None],
                sections: None,
                notes: &[],
            },
            &run,
        );
        let w = crate::span_report::wind_weight(
            &crate::span_report::Inputs {
                line: &line,
                whole: &line,
                library: &library,
                weather: &cases,
                cases: &[cases[0].name.clone()],
                conditions: &[ohl_loads::WireCondition::Initial],
                sections: None,
                notes: &[],
            },
            &run,
        );
        for notes in [&d.notes, &w.notes] {
            assert!(
                notes.iter().any(|n| n.starts_with("NOT ON THE SAFE SIDE")
                    && n.contains("are on routes of different parameters")),
                "{notes:?}"
            );
        }
    }

    /// On the example: in still air back + ahead is the line angle, in the
    /// wind from the right the wires leave to the left, and the parabola's
    /// slope stands behind the vertical angle.
    #[test]
    fn the_angles_of_the_example() {
        let (line, d) = made();
        assert!(d.failed.is_empty() && !d.stopped, "{:?}", d.failed);
        let of = |structure: &str, case: &str, wind: &str| {
            d.angles
                .iter()
                .find(|r| {
                    r.structure == structure
                        && r.at.0 == "S1"
                        && r.case == case
                        && r.wind.contains(wind)
                })
                .unwrap()
                .clone()
        };
        // The chord's fall and four times the sag over the span.
        let (library, cases) = {
            let (_, l, c) = example();
            (l, c)
        };
        let everyday = cases.iter().find(|c| c.name == "everyday").unwrap();
        let shape = ohl_line::solve::solve_line(&line, &library, everyday)[0]
            .clone()
            .unwrap();
        // In still air each span hangs in the vertical plane through its
        // clamps: back + ahead is the angle between the two planes.
        let still = of("T3", "everyday", "");
        let [Some(b), Some(a)] = still.sides else {
            panic!("both sides at T3");
        };
        let bearing = |k: usize| {
            let (p, q) = (shape.clamps[k], shape.clamps[k + 1]);
            (q[0] - p[0]).atan2(q[1] - p[1]).to_degrees()
        };
        let angle = bearing(2) - bearing(1);
        assert!(
            (angle + 10.0).abs() < 1.0,
            "the line turns 10° left: {angle}"
        );
        assert!(
            (b.horizontal + a.horizontal - angle).abs() < 0.01,
            "{still:?} {angle}"
        );
        let (p, q, sag) = (shape.clamps[2], shape.clamps[3], shape.spans[2].sag);
        let l = (q[0] - p[0]).hypot(q[1] - p[1]);
        let slope = (4.0 * sag / l - (q[2] - p[2]) / l).atan().to_degrees();
        assert!((a.vertical - slope).abs() < 0.1, "{} {slope}", a.vertical);
        // The wind: blown to the left from the right, the other way from
        // the left.
        let from_right = of("T2", "high wind", "right").sides;
        let from_left = of("T2", "high wind", "left").sides;
        for k in 0..2 {
            assert!(from_right[k].unwrap().horizontal < -1.0);
            assert!(from_left[k].unwrap().horizontal > 1.0);
        }
        // An end of the section: one side only.
        let end = of("T1", "everyday", "");
        assert!(end.sides[0].is_none() && end.sides[1].is_some() && end.turned.is_none());
    }

    /// A section whose solve lost some of its wire (2026-12-30: its angles and
    /// its blowout were given, of too little wire): NOT CHECKED, no value of
    /// it; by the simplified model it has them.
    #[test]
    fn a_section_that_lost_wire_is_not_checked() {
        let (mut line, library, cases) = example();
        line.sections[0].stringing = ohl_line::Stringing::tension(2000.0, 15.0);
        for blocks in [
            ohl_line::InTheBlocks::Sheaves,
            ohl_line::InTheBlocks::EqualH,
        ] {
            line.solver.blocks = blocks;
            let d = departure(
                &Inputs {
                    line: &line,
                    whole: &line,
                    library: &library,
                    cases: &cases[..1],
                    calculations: &[None],
                    sections: None,
                    notes: &[],
                },
                &Run::default(),
            );
            let lost = blocks == ohl_line::InTheBlocks::Sheaves;
            assert_eq!(d.failed.len(), usize::from(lost), "{:?}", d.failed);
            assert_ne!(d.angles.iter().any(|r| r.at.0 == "S1"), lost);
            assert_ne!(d.blowout.iter().any(|r| r.at.0 == "S1"), lost);
            if lost {
                let notes = not_safe(&d, &against(&line, &d, &Limits::default()));
                let said = notes.iter().find(|n| n.contains("section S1")).unwrap();
                assert!(said.starts_with("NOT CHECKED"), "{said}");
                assert!(said.contains("Simplified (equal H) solves it"), "{said}");
            }
        }
    }

    /// The blowout is the right-of-way check's with no width allowed.
    #[test]
    fn the_blowout_is_the_right_of_way_checks() {
        let (line, d) = made();
        let (_, library, cases) = example();
        let wind = cases.iter().find(|c| c.name == "high wind").unwrap();
        let shapes: Vec<_> = ohl_line::solve::solve_line(&line, &library, wind)
            .into_iter()
            .map(Result::unwrap)
            .collect();
        let wires = ohl_clearance::checks::wires_of(&line, &shapes, &[]);
        let centres = ohl_clearance::blowout::centrelines(&line);
        let side = match wind.wind_from {
            WindSide::Right => "from the right",
            WindSide::Left => "from the left",
        };
        let ours: Vec<&BlowoutRow> = d
            .blowout
            .iter()
            .filter(|r| r.case == "high wind" && r.wind == side)
            .collect();
        let row = ohl_clearance::blowout::row_check(&wires, &centres, 0.0, 0.0);
        assert_eq!(row.len(), ours.len());
        for (a, b) in row.iter().zip(&ours) {
            assert_eq!((a.right, a.left), (b.right, b.left));
        }
        // The largest of each span is no less than any solve's.
        for s in largest_blowout(&line, &d) {
            for r in d
                .blowout
                .iter()
                .filter(|r| r.at.0 == s.section && r.at.1 == s.span)
            {
                assert!(r.right.0 <= s.right.right.0 && r.left.0 <= s.left.left.0);
            }
        }
        let r = report(&line, &d, &Limits::default(), "Example", "2026-12-25");
        assert_eq!(r.others[0].1.len(), wires.len());
        assert!(!r.table.rows.is_empty() && !r.layers.unwrap().get().is_empty());
        assert!(r.document.html().contains("the angles against a limit"));
    }

    /// The angles against limits of a rule file: each the largest of the
    /// tables above, compared; over it red; what has no limit, a case or a
    /// wire point not taken: said.
    #[test]
    fn the_angles_against_their_limits() {
        let (line, d) = made();
        let none = against(&line, &d, &Limits::default());
        assert!(none.rows.is_empty() && none.not_checked.len() == 1);
        let most = largest(&line, &d);
        // The largest vertical angle of all, less a tenth: over at one wire
        // point at least.
        let down = most.iter().filter_map(|(_, _, v)| v[0]).fold(0.0, f64::max);
        let limit = |name: &str| ohl_clearance::departure_limits::DepartureLimit {
            name: name.into(),
            ..Default::default()
        };
        let mut limits = Limits::default();
        let mut a = limit("clamp A");
        a.max_down_deg = Some(down - 0.1);
        a.max_turned_deg = Some(90.0);
        limits.add("a.ohlr", std::slice::from_ref(&a));
        limits.add("b.ohlr", std::slice::from_ref(&a));
        assert_eq!(limits.given.len(), 1, "the same limit in two files: once");
        let r = against(&line, &d, &limits);
        let over: Vec<&LimitRow> = r.rows.iter().filter(|r| !r.pass()).collect();
        let by_hand = most
            .iter()
            .filter(|(_, _, v)| v[0].is_some_and(|v| v > down - 0.1))
            .count();
        assert_eq!((over.len(), r.over()), (by_hand, by_hand));
        assert_eq!(r.rows[0].value, down);
        assert!(r.rows[0].usage() > 1.0);
        for row in &r.rows {
            let of = |(at, side, v): &((&str, usize), &str, [Option<f64>; 5])| {
                let k = match row.angle {
                    Angle::Down => 0,
                    _ => 4,
                };
                (*at == (row.at.0.as_str(), row.at.1) && (*side == row.side || k == 4))
                    .then_some(v[k])
                    .flatten()
            };
            let v = most.iter().find_map(of).unwrap();
            assert_eq!(row.value, v.max(0.0));
        }
        assert!(r.not_checked[0].contains("above the horizontal; horizontal"));
        let made = report(&line, &d, &limits, "Example", "2026-12-25");
        assert_eq!(made.document.judgement(), Judgement::Over);
        assert!(made.verdict.contains("NOT ALL CHECKED"));
        assert_eq!(made.others[0].0, "limits");
        assert!(made.document.html().contains("a.ohlr, b.ohlr"));
        // Only a case the report has not, or a wire the line has not.
        for (cases, wires, words) in [
            (
                vec!["no such case".to_owned()],
                Vec::new(),
                "not in this report: no such case",
            ),
            (
                Vec::new(),
                vec!["no such wire".to_owned()],
                "takes no wire point",
            ),
        ] {
            let mut b = a.clone();
            (b.cases, b.wires) = (cases, wires);
            let mut limits = Limits::default();
            limits.add("b.ohlr", &[b]);
            let r = against(&line, &d, &limits);
            assert!(r.rows.is_empty(), "{words}");
            assert!(
                r.not_checked.iter().any(|n| n.contains(words)),
                "{:?}",
                r.not_checked
            );
        }
        // No uplift allowed at all: 0 is within, anything above it not.
        let mut b = limit("no uplift");
        b.max_up_deg = Some(0.0);
        let mut limits = Limits::default();
        limits.add("b.ohlr", &[b]);
        for row in &against(&line, &d, &limits).rows {
            assert_eq!(row.pass(), row.value == 0.0);
            assert_eq!(row.usage() == 0.0, row.pass());
        }
        // A file that does not read may hold a limit.
        limits.not_read.push("c.ohlr: no".into());
        let made = report(&line, &d, &limits, "Example", "2026-12-25");
        assert_eq!(made.document.judgement(), Judgement::NotAllChecked);
        assert!(made.not_safe.iter().any(|n| n.contains("c.ohlr: no")));
    }
}
