// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The line summary (roadmap O34): the line's statistics, its structures,
//! per span the attachment points, the mid-span and low points in one
//! weather case and the ground under them, the sections with their
//! sagging data, the wire lengths and the circuits.
//!
//! Every number is the line's own as the program shows it elsewhere: the
//! spans' points and tensions are the solved weather case's
//! ([`ohl_line::solve::SpanShape`], as `ohl line --spans-csv` and a span's
//! properties give them); the sagging data are the section window's
//! Sagging panel's at the section's stringing temperature (through
//! [`ohl_construction::chart::section_chart`], equal to it to the bit);
//! the wire lengths are the bill of materials' cut lengths (the same
//! [`ohl_line::solve::clip_lengths`], or the lengths a clipped-in section
//! is given).

use ohl_cables::Library;
use ohl_construction::chart::{ChartOptions, ChartState, Run, section_chart};
use ohl_document::{Column, Document, Judgement, Table};
use ohl_line::solve::SectionShape;
use ohl_line::{Line, Point, Stringing};
use ohl_weather::WeatherCase;

use crate::{Ground, fmt, opt};

/// What the summary holds besides what it always holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SummaryOptions {
    /// Each section's sagging data (one Sagging panel table per section).
    pub sagging: bool,
    /// Each section's wire length (one still-air solve per section in the
    /// blocks).
    pub wire_lengths: bool,
}

impl Default for SummaryOptions {
    fn default() -> Self {
        Self {
            sagging: true,
            wire_lengths: true,
        }
    }
}

/// The weather case of the spans' points, solved.
#[derive(Clone, Copy)]
pub struct CaseShapes<'a> {
    /// The case.
    pub case: &'a WeatherCase,
    /// Its solved sections (those not solved left out).
    pub shapes: &'a [SectionShape],
    /// Why the others did not solve: section, why.
    pub failed: &'a [(String, String)],
}

impl CaseShapes<'_> {
    /// The sections of `asked` that have no shape in the case, each with
    /// why.
    pub fn not_solved<'s>(&self, asked: impl Iterator<Item = &'s str>) -> Vec<(String, String)> {
        let there: std::collections::HashSet<&str> =
            self.shapes.iter().map(|s| s.section.as_str()).collect();
        asked
            .filter(|id| !there.contains(id))
            .map(|id| {
                let why = self.failed.iter().find(|f| f.0 == id);
                let why = why.map_or("no solution in this case", |f| f.1.as_str());
                (id.to_owned(), why.to_owned())
            })
            .collect()
    }
}

/// How many sections not solved are named before "and n more".
const NAMED: usize = 20;

/// What a report says of the sections `failed` (id, why) whose wires are not
/// in it because they did not solve in `case`; `unsafe_because`: what can be
/// missed so. None: nothing.
pub fn not_solved_words(
    failed: &[(String, String)],
    case: &str,
    unsafe_because: &str,
) -> Option<String> {
    let more = failed.len().saturating_sub(NAMED);
    let named: Vec<String> = failed
        .iter()
        .take(NAMED)
        .map(|(id, why)| format!("{id}: {why}"))
        .collect();
    (!failed.is_empty()).then(|| {
        format!(
            "NOT CHECKED, NOT ON THE SAFE SIDE — {} section(s) not solved in {case}. Left out: \
             their wires ({}{}). Why it can be unsafe: {unsafe_because}. What makes it safe: \
             correct what the reason names and make the report again.",
            failed.len(),
            named.join("; "),
            if more > 0 {
                format!("; and {more} more")
            } else {
                String::new()
            }
        )
    })
}

/// What the summary is made from.
#[derive(Clone, Copy)]
pub struct Inputs<'a> {
    /// The line (structure types resolved).
    pub line: &'a Line,
    /// Its wire library.
    pub library: &'a Library,
    /// The sections of the summary, by id (in any order; the line's order
    /// kept).
    pub sections: &'a [String],
    /// The weather case of the spans' points (none: no points).
    pub case: Option<CaseShapes<'a>>,
    /// The ground (none: no heights of the ground).
    pub ground: Option<Ground<'a>>,
}

/// A structure of the summary.
#[derive(Debug, Clone, PartialEq)]
pub struct StructureRow {
    /// Its id.
    pub id: String,
    /// Its type and extension (empty: none).
    pub structure_type: String,
    /// Its extension.
    pub extension: String,
    /// Its position (the base), line coordinates.
    pub position: Point,
    /// The ground under its centre.
    pub ground: Option<f64>,
    /// Its routes.
    pub routes: String,
}

/// A span of the summary, in the weather case of the points.
#[derive(Debug, Clone, PartialEq)]
pub struct SpanRow {
    /// Its section.
    pub section: String,
    /// Its number in the section (1 = the first).
    pub span: usize,
    /// The structures at its ends.
    pub from: String,
    /// See `from`.
    pub to: String,
    /// The section's circuit and phase.
    pub circuit: String,
    /// See `circuit`.
    pub phase: String,
    /// The section's state (its calculation: Initial, Creep, Load, Max
    /// Sag; RS or FE).
    pub state: String,
    /// The attachment points (the clamps as solved in the case), back
    /// and ahead.
    pub attachments: [Point; 2],
    /// The wire at half the horizontal distance between the clamps.
    pub mid: Point,
    /// The wire's lowest point.
    pub low: Point,
    /// The ground under the attachment points, the mid point and the low
    /// point.
    pub ground: [Option<f64>; 4],
    /// The sag, m: the largest vertical distance below the chord.
    pub sag: f64,
    /// The horizontal tension and the largest tension, N (per wire).
    pub horizontal_tension: f64,
    /// See `horizontal_tension`.
    pub max_tension: f64,
    /// The wire as solved, back to ahead (for the GIS layers).
    pub wire: Vec<Point>,
}

/// A span of a section's sagging data.
#[derive(Debug, Clone, PartialEq)]
pub struct SagRow {
    /// The structures at its ends.
    pub from: String,
    /// See `from`.
    pub to: String,
    /// Horizontal span between the clamps as strung, m.
    pub span: f64,
    /// Sag, m.
    pub sag: f64,
    /// Horizontal tension, N.
    pub horizontal_tension: f64,
    /// Catenary constant, m.
    pub catenary_constant: f64,
    /// Return time of [`RETURN_WAVES`] waves, s.
    pub waves: f64,
}

/// The waves timed in the sagging data (the Sagging panel's default).
pub const RETURN_WAVES: u32 = 3;

/// A section's wire length.
#[derive(Debug, Clone, PartialEq)]
pub struct WireLength {
    /// Each span's unstressed length per wire, m.
    pub spans: Vec<f64>,
    /// Their temperature, °C.
    pub temperature: f64,
    /// `given` (clipped in) or `stringing` (worked out from it).
    pub method: &'static str,
    /// Per wire, m.
    pub per_wire: f64,
    /// Every subconductor, m.
    pub total: f64,
}

/// A section of the summary.
#[derive(Debug, Clone, PartialEq)]
pub struct SectionRow {
    /// Its id, circuit, phase, wire type.
    pub id: String,
    /// See `id`.
    pub circuit: String,
    /// See `id`.
    pub phase: String,
    /// See `id`.
    pub wire: String,
    /// Conductor, earth wire, or wire (no electrical systems).
    pub role: String,
    /// Subconductors.
    pub bundle: u32,
    /// Its first and last structures.
    pub from: String,
    /// See `from`.
    pub to: String,
    /// Its spans.
    pub spans: usize,
    /// Its calculation (state and method).
    pub state: String,
    /// How it is strung, in words.
    pub stringing: String,
    /// Its stringing temperature, °C.
    pub temperature: f64,
    /// Its ruling span, m (with the sagging data).
    pub ruling_span: Option<f64>,
    /// The sagging data at the stringing temperature (none: not asked).
    pub sagging: Option<Result<Vec<SagRow>, String>>,
    /// Warnings of the sagging data.
    pub warnings: Vec<String>,
    /// The wire length (none: not asked).
    pub length: Option<Result<WireLength, String>>,
}

/// A circuit of the summary.
#[derive(Debug, Clone, PartialEq)]
pub struct CircuitRow {
    /// Its name, system, nominal voltage (kV).
    pub name: String,
    /// See `name`.
    pub system: String,
    /// See `name`.
    pub voltage_kv: Option<f64>,
    /// Its sections in the summary.
    pub sections: usize,
    /// Its description.
    pub description: String,
}

/// The line summary.
#[derive(Debug, Clone, PartialEq)]
pub struct LineSummary {
    /// The line's coordinate system (empty: not given).
    pub crs: String,
    /// The weather case of the points, and its summary (none: no points).
    pub case: Option<(String, String)>,
    /// Where the ground comes from (none: no ground).
    pub ground: Option<String>,
    /// Statistics: what, value.
    pub statistics: Vec<(String, String)>,
    /// The structures holding a section of the summary.
    pub structures: Vec<StructureRow>,
    /// The sections.
    pub sections: Vec<SectionRow>,
    /// The spans in the weather case of the points.
    pub spans: Vec<SpanRow>,
    /// Sections of the summary not solved in that case: id, why.
    pub not_solved: Vec<(String, String)>,
    /// What the wires' solve leaves out or says of itself in that case, of the
    /// sections of the summary ([`ohl_clearance::solve_notes::of`]): with the
    /// suspension strings the wire lifts
    /// ([`ohl_line::solve::LiftedStrings`]) and the clamps whose jumpers'
    /// loads are estimated ([`ohl_loads::jumper_notes`]).
    pub solve_notes: Vec<String>,
    /// The circuits.
    pub circuits: Vec<CircuitRow>,
    /// Wire lengths by wire type and role: type, role, total m, sections.
    pub cables: Vec<(String, String, f64, usize)>,
    /// What was asked.
    pub options: SummaryOptions,
    /// Stopped before every section was made.
    pub stopped: bool,
}

/// How a section is strung, in words (as the Sections table).
pub fn stringing_words(s: &Stringing) -> String {
    let value = match s {
        Stringing::Tension {
            horizontal_tension, ..
        } => format!("tension {} kN", fmt(horizontal_tension / 1000.0, 2)),
        Stringing::CatenaryConstant { constant, .. } => {
            format!("catenary constant {} m", fmt(*constant, 1))
        }
        Stringing::Sag { sag, span, .. } => match span {
            Some(k) => format!("sag {} m in span {}", fmt(*sag, 3), k + 1),
            None => format!("sag {} m in the ruling span", fmt(*sag, 3)),
        },
        Stringing::UnstressedLengths { lengths, .. } => {
            format!("clipped in ({} lengths)", lengths.len())
        }
    };
    let held = match s.condition() {
        ohl_line::StrungAt::Initial => String::new(),
        c => format!(", {}", c.label()),
    };
    format!("{value}{held} at {} °C", fmt(s.temperature(), 1))
}

/// Horizontal distance of two points.
fn plan(a: Point, b: Point) -> f64 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}

/// What the solve of the sections `wanted` in the case of `solved` leaves out
/// or says of itself, each once: what the points and the sags of the summary
/// rest on.
fn solve_notes(
    line: &ohl_line::Line,
    library: &ohl_cables::Library,
    wanted: &std::collections::HashSet<&str>,
    solved: CaseShapes<'_>,
) -> Vec<String> {
    use ohl_clearance::solve_notes::{Check, Computed, add, of, wire_note};
    let on = |id: &str| wanted.contains(id);
    let shapes: Vec<&SectionShape> = (solved.shapes.iter()).filter(|s| on(&s.section)).collect();
    let mut lifted = ohl_line::solve::LiftedStrings::default();
    for s in &shapes {
        lifted.add(&solved.case.name, s);
    }
    let every = line.sections.iter().all(|s| on(&s.id));
    let part = (!every).then(|| crate::only(line, &on));
    let taken = part.as_ref().unwrap_or(line);
    let mut out = lifted.notes();
    // (The clamps whose jumpers' loads are estimated: where the points hang.
    // Of the whole line: a jumper of the sections taken can also hang on
    // another one.)
    out.extend(wire_note(line, Computed::Wires, &|s, _| on(s)));
    add(
        &mut out,
        of(taken, Some(library), shapes.iter().copied(), Check::FORCES),
    );
    out
}

/// The summary of `inputs`. Sections side by side on `run.threads`
/// (their sagging data and wire lengths), the line's lookups made once
/// per thread; `run.progress` called with the sections done; stopped by
/// `run.cancel` (the sections made kept, said).
///
/// Expected cost: per section, with the sagging data one Sagging panel
/// table in the blocks (about 1.5 ms on the synthetic country) and with
/// the wire lengths one still-air solve in the blocks (a few ms); the
/// spans' points read from the solved case (no solve).
pub fn summary(inputs: &Inputs<'_>, options: SummaryOptions, run: &Run<'_>) -> LineSummary {
    let line = inputs.line;
    let wanted: std::collections::HashSet<&str> =
        inputs.sections.iter().map(String::as_str).collect();
    let sections: Vec<&ohl_line::Section> = line
        .sections
        .iter()
        .filter(|s| wanted.contains(s.id.as_str()))
        .collect();
    // The wires as the bill of materials reads them (each route's own
    // wire library).
    let read = line.reading_wires();
    let wires = ohl_construction::pick::wires_of(line);
    let roles = if line.systems.is_empty() {
        None
    } else {
        line.section_phases().ok()
    };
    let role = |id: &str| match &roles {
        None => "wire",
        Some(p) => match p.get(id) {
            Some(Some(_)) => "conductor",
            _ => "earth wire",
        },
    };
    let stopped = || run.cancel.as_ref().is_some_and(|t| t.is_cancelled());
    let strung = ohl_clearance::implausible::Strung::of(&read);
    let made: Vec<Option<SectionRow>> = ohl_construction::parallel(
        &sections,
        run.threads,
        &|f| ohl_line::lookups::indexed(line, Some(inputs.library), f),
        &|s: &&ohl_line::Section| {
            (!stopped()).then(|| {
                section_row(
                    (line, &read, &wires),
                    &strung,
                    inputs.library,
                    s,
                    options,
                    run,
                    role(&s.id),
                )
            })
        },
        run.progress,
    );
    let all = made.len();
    let section_rows: Vec<SectionRow> = made.into_iter().flatten().collect();
    let stopped = section_rows.len() < all || stopped();

    // The structures holding a section of the summary, in the line's order.
    let mut holding = std::collections::HashSet::new();
    for s in &sections {
        for p in &s.points {
            holding.insert(p.structure.as_str());
        }
    }
    let ground_at = |p: Point| inputs.ground.and_then(|g| g.at(p));
    let structures: Vec<StructureRow> = line
        .structures
        .iter()
        .filter(|s| holding.contains(s.id.as_str()))
        .map(|s| StructureRow {
            id: s.id.clone(),
            structure_type: s.structure_type.clone().unwrap_or_default(),
            extension: s.extension.clone().unwrap_or_default(),
            position: s.position,
            ground: ground_at(s.position),
            routes: s.routes.join(" "),
        })
        .collect();

    // The spans in the case of the points.
    let mut spans = Vec::new();
    let mut not_solved: Vec<(String, String)> = Vec::new();
    let solve_notes = inputs
        .case
        .map(|c| solve_notes(line, inputs.library, &wanted, c))
        .unwrap_or_default();
    if let Some(c) = inputs.case {
        not_solved = c.not_solved(sections.iter().map(|s| s.id.as_str()));
        let shapes: std::collections::HashMap<&str, &SectionShape> =
            c.shapes.iter().map(|x| (x.section.as_str(), x)).collect();
        for s in &sections {
            let Some(shape) = shapes.get(s.id.as_str()) else {
                continue;
            };
            let why = ohl_clearance::implausible::section(line, s, inputs.library, c.case, shape);
            if let Some(why) = why {
                not_solved.push((s.id.clone(), why));
                continue;
            }
            for (k, sp) in shape.spans.iter().enumerate() {
                let (Some(&a), Some(&b)) = (sp.points.first(), sp.points.last()) else {
                    continue;
                };
                let end = |j: usize| {
                    s.points
                        .get(j)
                        .map_or(String::new(), |p| p.structure.clone())
                };
                spans.push(SpanRow {
                    section: s.id.clone(),
                    span: k + 1,
                    from: end(k),
                    to: end(k + 1),
                    circuit: s.circuit_name.clone(),
                    phase: s.phase_label.clone(),
                    state: s.calculation.label(),
                    attachments: [a, b],
                    mid: sp.mid_point,
                    low: sp.low_point,
                    ground: [
                        ground_at(a),
                        ground_at(b),
                        ground_at(sp.mid_point),
                        ground_at(sp.low_point),
                    ],
                    sag: sp.sag,
                    horizontal_tension: sp.horizontal_tension,
                    max_tension: sp.max_tension,
                    wire: sp.points.clone(),
                });
            }
        }
    }

    // The circuits of the sections.
    let mut circuits: Vec<CircuitRow> = Vec::new();
    for s in &sections {
        let name = &s.circuit_name;
        if let Some(c) = circuits.iter_mut().find(|c| &c.name == name) {
            c.sections += 1;
            continue;
        }
        let known = line.circuits.iter().find(|c| &c.name == name);
        let system = known
            .and_then(|c| c.system.clone())
            .or_else(|| s.system.clone())
            .unwrap_or_default();
        let voltage_kv = line
            .systems
            .iter()
            .find(|y| y.id == system)
            .map(|y| y.voltage_kv);
        circuits.push(CircuitRow {
            name: name.clone(),
            system,
            voltage_kv,
            sections: 1,
            description: known.map(|c| c.description.clone()).unwrap_or_default(),
        });
    }

    // Wire lengths by type and role.
    let mut cables: Vec<(String, String, f64, usize)> = Vec::new();
    for r in &section_rows {
        if let Some(Ok(l)) = &r.length {
            match cables.iter_mut().find(|c| c.0 == r.wire && c.1 == r.role) {
                Some(c) => {
                    c.2 += l.total;
                    c.3 += 1;
                }
                None => cables.push((r.wire.clone(), r.role.clone(), l.total, 1)),
            }
        }
    }
    cables.sort_by(|a, b| (&a.0, &a.1).cmp(&(&b.0, &b.1)));

    let statistics = statistics(line, &sections, &structures, inputs.case.is_some(), &spans);
    LineSummary {
        crs: line.crs.clone(),
        case: inputs.case.map(|c| (c.case.name.clone(), c.case.summary())),
        ground: inputs.ground.map(|g| g.words.to_owned()),
        statistics,
        structures,
        sections: section_rows,
        spans,
        not_solved,
        solve_notes,
        circuits,
        cables,
        options,
        stopped,
    }
}

/// How the reason begins why a section whose solve lost wire has neither
/// sagging data nor a wire length.
const NOT_ALL_WIRE: &str = ohl_clearance::not_checked::MARK;

/// The sag over the span from which on a section's wire is compared with what
/// it is strung with, where its length is not asked for: half of the least at
/// which any was lost ([`ohl_clearance::implausible`]).
const VERY_SLACK: f64 = 0.1;

/// One section's row: its sagging data and its wire length as asked. Where
/// its solve lost wire, neither: why in their place. The line, the line with
/// its routes' wires, and these by section.
fn section_row(
    (line, read, wires): (&Line, &Line, &std::collections::HashMap<&str, String>),
    strung: &ohl_clearance::implausible::Strung<'_>,
    library: &Library,
    s: &ohl_line::Section,
    options: SummaryOptions,
    run: &Run<'_>,
    role: &str,
) -> SectionRow {
    let end = |p: Option<&ohl_line::SectionPoint>| p.map_or(String::new(), |p| p.structure.clone());
    let t = s.stringing.temperature();
    let mut row = SectionRow {
        id: s.id.clone(),
        circuit: s.circuit_name.clone(),
        phase: s.phase_label.clone(),
        wire: wires[s.id.as_str()].clone(),
        role: role.to_owned(),
        bundle: s.bundle.max(1),
        from: end(s.points.first()),
        to: end(s.points.last()),
        spans: s.points.len().saturating_sub(1),
        state: s.calculation.label(),
        stringing: stringing_words(&s.stringing),
        temperature: t,
        ruling_span: None,
        sagging: None,
        warnings: Vec::new(),
        length: None,
    };
    if options.sagging {
        let chart = section_chart(
            line,
            library,
            wires,
            &s.id,
            &ChartOptions {
                temperatures: vec![t],
                states: vec![ChartState::Blocks],
                waves: [RETURN_WAVES, RETURN_WAVES],
            },
            &run.cancel,
        );
        row.ruling_span = chart.ruling_span;
        row.sagging = Some(match (&chart.error, chart.states.first()) {
            (Some(e), _) => Err(e.clone()),
            (None, None) => Err("not made".into()),
            (None, Some(p)) => {
                row.warnings.clone_from(&p.warnings);
                match &p.values {
                    Err(e) => Err(e.clone()),
                    Ok(v) => Ok(v
                        .first()
                        .map(|values| {
                            values
                                .iter()
                                .zip(&chart.spans)
                                .map(|(v, sp)| SagRow {
                                    from: sp.from.clone(),
                                    to: sp.to.clone(),
                                    span: sp.span,
                                    sag: v.sag,
                                    horizontal_tension: v.horizontal_tension,
                                    catenary_constant: v.catenary_constant,
                                    waves: v.waves[0],
                                })
                                .collect()
                        })
                        .unwrap_or_default()),
                }
            }
        });
    }
    let slack = row
        .sagging
        .as_ref()
        .is_some_and(|r| (r.as_ref()).is_ok_and(|r| r.iter().any(|s| s.sag > VERY_SLACK * s.span)));
    if options.wire_lengths || slack {
        // As the bill of materials: the section as the route's wire
        // library reads it.
        let s = read.sections.iter().find(|x| x.id == s.id).unwrap_or(s);
        let lengths = match &s.stringing {
            Stringing::UnstressedLengths {
                lengths,
                temperature,
                ..
            } => Ok((lengths.clone(), *temperature, "given")),
            _ => library
                .get(&s.cable)
                .ok_or_else(|| format!("wire type {} not in the wire library", s.cable))
                .and_then(|c| ohl_line::solve::clip_lengths(read, s, c).map_err(|e| e.to_string()))
                .map(|(l, t)| (l, t, "stringing"))
                .and_then(|l| {
                    strung
                        .missing(s, library, &l.0)
                        .map_or(Ok(l), |why| Err(format!("{NOT_ALL_WIRE}: {why}")))
                }),
        };
        if let Err(why) = &lengths
            && why.starts_with(NOT_ALL_WIRE)
            && row.sagging.is_some()
        {
            row.sagging = Some(Err(why.clone()));
        }
        row.length = options.wire_lengths.then(|| {
            lengths.map(|(spans, temperature, method)| {
                let per_wire: f64 = spans.iter().sum();
                WireLength {
                    total: per_wire * f64::from(s.bundle.max(1)),
                    spans,
                    temperature,
                    method,
                    per_wire,
                }
            })
        });
    }
    row
}

/// The statistics of the summary.
fn statistics(
    line: &Line,
    sections: &[&ohl_line::Section],
    structures: &[StructureRow],
    with_case: bool,
    spans: &[SpanRow],
) -> Vec<(String, String)> {
    let mut out = Vec::new();
    let mut add = |what: &str, value: String| out.push((what.to_owned(), value));
    add("Structures", structures.len().to_string());
    let mut types: Vec<&str> = structures
        .iter()
        .filter(|s| !s.structure_type.is_empty())
        .map(|s| s.structure_type.as_str())
        .collect();
    types.sort_unstable();
    types.dedup();
    add("Structure types", types.len().to_string());
    add("Sections", sections.len().to_string());
    // Spans between two structures (a span of several sections once),
    // by the structures' centres in plan.
    let position = |id: &str| {
        line.structures
            .iter()
            .find(|s| s.id == id)
            .map(|s| s.position)
    };
    let positions: std::collections::HashMap<&str, Point> = structures
        .iter()
        .map(|s| (s.id.as_str(), s.position))
        .collect();
    let mut pairs = std::collections::BTreeMap::new();
    for s in sections {
        for w in s.points.windows(2) {
            if w[0].structure == w[1].structure {
                continue;
            }
            let mut pair = [w[0].structure.as_str(), w[1].structure.as_str()];
            pair.sort_unstable();
            let p = |id: &str| positions.get(id).copied().or_else(|| position(id));
            if let (Some(a), Some(b)) = (p(pair[0]), p(pair[1])) {
                pairs.insert(pair, plan(a, b));
            }
        }
    }
    add("Spans (between two structures)", pairs.len().to_string());
    if !pairs.is_empty() {
        let lengths: Vec<f64> = pairs.values().copied().collect();
        let sum: f64 = lengths.iter().sum();
        let min = lengths.iter().copied().fold(f64::INFINITY, f64::min);
        let max = lengths.iter().copied().fold(0.0, f64::max);
        add(
            "Span length, shortest / mean / longest (m)",
            format!(
                "{} / {} / {}",
                fmt(min, 1),
                fmt(sum / lengths.len() as f64, 1),
                fmt(max, 1)
            ),
        );
        add("Spans' lengths added up (m)", fmt(sum, 1));
    }
    let wire_spans: usize = sections
        .iter()
        .map(|s| s.points.len().saturating_sub(1))
        .sum();
    add("Wire spans (every section's)", wire_spans.to_string());
    let mut circuits: Vec<&str> = sections.iter().map(|s| s.circuit_name.as_str()).collect();
    circuits.sort_unstable();
    circuits.dedup();
    add("Circuits", circuits.len().to_string());
    let route_length: f64 = line
        .alignment_views()
        .iter()
        .filter(|v| {
            v.structures
                .iter()
                .any(|id| positions.contains_key(id.as_str()))
        })
        .map(|v| {
            v.centreline(line)
                .windows(2)
                .map(|w| plan(w[0], w[1]))
                .sum::<f64>()
        })
        .sum();
    add("Alignments' centrelines added up (m)", fmt(route_length, 1));
    if with_case {
        let lowest = spans
            .iter()
            .filter_map(|s| s.ground[3].map(|g| (s.low[2] - g, s)))
            .min_by(|a, b| a.0.total_cmp(&b.0));
        if let Some((h, s)) = lowest {
            add(
                "Least height of a low point above the ground under it (m)",
                format!("{} ({} span {})", fmt(h, 2), s.section, s.span),
            );
        }
        let sag = spans.iter().max_by(|a, b| a.sag.total_cmp(&b.sag));
        if let Some(s) = sag {
            add(
                "Largest sag (m)",
                format!("{} ({} span {})", fmt(s.sag, 3), s.section, s.span),
            );
        }
    }
    out
}

/// How the summary's values are defined (said in every summary).
pub fn definitions(s: &LineSummary) -> Vec<String> {
    let mut out = vec![
        format!(
            "Coordinates: the line's ({}); heights as in the line, not corrected to a geoid.",
            if s.crs.is_empty() {
                "no coordinate system given"
            } else {
                &s.crs
            }
        ),
        match &s.case {
            Some((name, summary)) => format!(
                "Spans: in the weather case {name} ({summary}), each section in its own state \
                 (the column State: Initial as strung, Creep after creep, Load after the \
                 heaviest load, Max Sag the larger sag of the two; RS ruling span, FE finite \
                 elements), as the line is solved and drawn. Attachment points: the clamps as \
                 solved in that case (a suspension string swung by the wind moves them). Mid \
                 point: the wire at half the horizontal distance between the clamps. Low point: \
                 the wire's lowest point. Sag: the largest vertical distance below the chord \
                 between the clamps. H: the horizontal tension; T max: the largest tension in \
                 the span; per wire of a bundle."
            ),
            None => "Spans: no weather case given; no attachment, mid or low points.".into(),
        },
        match &s.ground {
            Some(g) => format!(
                "Ground: {g}; the height of the surface straight under each point (empty: no \
                 ground there). Above ground: the point's height minus the ground's."
            ),
            None => "Ground: none loaded; no heights of the ground.".into(),
        },
        "Span length (statistics): horizontal, between the structures' centres.".into(),
    ];
    // (Those that warn: `not_safe`.)
    out.extend(s.solve_notes.iter().filter(|n| !crate::warns(n)).cloned());
    if s.options.sagging {
        out.push(format!(
            "Sagging data: the section window's Sagging panel at the section's stringing \
             temperature — initial, in the blocks, bare wire, still air, per wire of a bundle; \
             C = H / w; return time of {RETURN_WAVES} waves; ruling span √(Σ S³ / Σ S) of the \
             spans as strung."
        ));
    }
    if s.options.wire_lengths {
        out.push(
            "Wire lengths: the cut (unstressed) lengths of the bill of materials, at the \
             stringing temperature — worked out from the stringing (in the blocks) or as given \
             (clipped in); per wire and for every subconductor; no stringing allowance (the \
             bill of materials adds it)."
                .into(),
        );
    }
    out
}

/// What is not on the safe side in the summary: what is left out, why it
/// can be unsafe, what makes it safe.
pub fn not_safe(s: &LineSummary) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    if let Some((case, _)) = &s.case {
        out.extend(not_solved_words(
            &s.not_solved,
            case,
            "the largest sag or the lowest wire of the summary can be theirs",
        ));
        out.push(
            "NOT ON THE SAFE SIDE — one weather case. Left out: the other weather cases; the \
             points are those of the case named. Why it can be unsafe: in a hotter or iced case \
             the wires hang lower, so a low point read here is not the lowest the wire comes. \
             What makes it safe: make the summary in the case of the largest sag (the hottest \
             or the iced one), and take the clearances from Checks › Ground clearances, which \
             go through every case."
                .into(),
        );
        if s.ground.is_some() {
            out.push(
                "NOT ON THE SAFE SIDE — the height above the ground is not a clearance. Left \
                 out: the ground beside and between the points. Why it can be unsafe: on \
                 sloping or uneven ground the wire comes nearest the ground away from its \
                 lowest point and away from straight under it. What makes it safe: take the \
                 clearances from Checks › Ground clearances (the least distance to the ground \
                 along the whole wire)."
                    .into(),
            );
        }
    }
    out.extend(s.solve_notes.iter().filter(|n| crate::warns(n)).cloned());
    if s.options.sagging {
        out.push(ohl_construction::report::FRICTION.to_owned());
    }
    out
}

/// The sections not made in full: not solved, or their sagging data or
/// wire length not made.
fn not_made(s: &LineSummary) -> usize {
    let failed = s
        .sections
        .iter()
        .filter(|r| matches!(r.sagging, Some(Err(_))) || matches!(r.length, Some(Err(_))))
        .count();
    failed + s.not_solved.len()
}

/// What it holds, in one line, with how many notes below are not on the
/// safe side.
pub fn verdict(s: &LineSummary) -> String {
    crate::head_line(&in_words(s), &not_safe(s))
}

/// What it holds, without its notes.
fn in_words(s: &LineSummary) -> String {
    format!(
        "{} structures, {} sections, {} spans{}{}{}",
        s.structures.len(),
        s.sections.len(),
        s.spans.len(),
        s.case
            .as_ref()
            .map_or(String::new(), |c| format!(" in {}", c.0)),
        match not_made(s) {
            0 => String::new(),
            n => format!(" — {n} sections not made in full (Notes)"),
        },
        if s.stopped { " — stopped" } else { "" }
    )
}

/// How it is judged: nothing in it has a limit; what was not made is not
/// all there.
pub fn judged(s: &LineSummary) -> Judgement {
    if s.stopped || not_made(s) > 0 {
        Judgement::NotAllChecked
    } else {
        Judgement::of(false, false, not_safe(s))
    }
}

/// The summary as one printable document; `title` names the line,
/// `date` the day it was made.
pub fn document(s: &LineSummary, title: &str, date: &str) -> Document {
    let mut d = Document::new("Line summary", title, date);
    d.h2("What it holds");
    crate::head(&mut d, judged(s), verdict(s), &not_safe(s));
    d.list(definitions(s));
    if s.stopped {
        d.para("Stopped: only the sections made are in it.");
    }

    d.h2("Statistics");
    let mut t = Table::new(vec![Column::text("What"), Column::num("Value")]);
    for (what, value) in &s.statistics {
        t.row(vec![what.clone(), value.clone()]);
    }
    d.table(t);

    d.h2("Circuits");
    let mut t = Table::new(vec![
        Column::text("Circuit"),
        Column::text("System"),
        Column::num("Voltage (kV)"),
        Column::num("Sections"),
        Column::text("Description"),
    ]);
    for c in &s.circuits {
        t.row(vec![
            c.name.clone(),
            c.system.clone(),
            opt(c.voltage_kv, 1),
            c.sections.to_string(),
            c.description.clone(),
        ]);
    }
    d.table(t);

    d.h2("Structures");
    let mut t = Table::new(vec![
        Column::text("Structure"),
        Column::text("Type"),
        Column::text("Extension"),
        Column::num("X (m)"),
        Column::num("Y (m)"),
        Column::num("Base z (m)"),
        Column::num("Ground (m)"),
        Column::text("Routes"),
    ]);
    for r in &s.structures {
        t.row(vec![
            r.id.clone(),
            r.structure_type.clone(),
            r.extension.clone(),
            fmt(r.position[0], 3),
            fmt(r.position[1], 3),
            fmt(r.position[2], 2),
            opt(r.ground, 2),
            r.routes.clone(),
        ]);
    }
    d.table(t);

    if let Some((name, _)) = &s.case {
        d.h2(format!("Spans in {name}: attachment, mid and low points"));
        for (id, why) in &s.not_solved {
            d.para(format!("{id}: NOT SOLVED in {name}: {why}."));
        }
        d.table(spans_table(s));
    }

    d.h2("Sections");
    d.table(sections_table(s));

    if s.options.sagging {
        d.h2("Sagging data (initial, in the blocks, at each section's stringing temperature)");
        for r in &s.sections {
            d.h3(format!(
                "{} — {} {}, {} at {} °C",
                r.id,
                r.circuit,
                r.phase,
                r.wire,
                fmt(r.temperature, 1)
            ));
            match &r.sagging {
                Some(Ok(rows)) => {
                    let mut t = Table::new(vec![
                        Column::num("Span"),
                        Column::text("From–to"),
                        Column::num("Length (m)"),
                        Column::num("Sag (m)"),
                        Column::num("H (kN)"),
                        Column::num("C (m)"),
                        Column::num(format!("{RETURN_WAVES} waves (s)")),
                    ]);
                    for (k, x) in rows.iter().enumerate() {
                        t.row(vec![
                            (k + 1).to_string(),
                            format!("{}–{}", x.from, x.to),
                            fmt(x.span, 2),
                            fmt(x.sag, 3),
                            fmt(x.horizontal_tension / 1000.0, 3),
                            fmt(x.catenary_constant, 1),
                            fmt(x.waves, 2),
                        ]);
                    }
                    d.table(t);
                }
                Some(Err(e)) => d.para(format!("Not made: {e}")),
                None => {}
            }
            d.list(r.warnings.clone());
        }
    }

    if s.options.wire_lengths {
        d.h2("Wire lengths by wire type");
        let mut t = Table::new(vec![
            Column::text("Wire"),
            Column::text("Role"),
            Column::num("Sections"),
            Column::num("Cut length, all wires (m)"),
        ]);
        for (wire, role, total, n) in &s.cables {
            t.row(vec![
                wire.clone(),
                role.clone(),
                n.to_string(),
                fmt(*total, 1),
            ]);
        }
        d.table(t);
    }
    d
}

/// The sections' table: their stringing, ruling span and wire length.
pub fn sections_table(s: &LineSummary) -> Table {
    let mut t = Table::new(vec![
        Column::text("Section"),
        Column::text("Circuit"),
        Column::text("Phase"),
        Column::text("Wire"),
        Column::num("Bundle"),
        Column::text("From–to"),
        Column::num("Spans"),
        Column::text("State"),
        Column::text("Stringing"),
        Column::num("Ruling span (m)"),
        Column::num("Cut length per wire (m)"),
        Column::num("Cut length, all wires (m)"),
    ]);
    for r in &s.sections {
        let (per_wire, total) = match &r.length {
            Some(Ok(l)) => (fmt(l.per_wire, 2), fmt(l.total, 2)),
            Some(Err(e)) => (e.clone(), String::new()),
            None => Default::default(),
        };
        t.row(vec![
            r.id.clone(),
            r.circuit.clone(),
            r.phase.clone(),
            r.wire.clone(),
            r.bundle.to_string(),
            format!("{}–{}", r.from, r.to),
            r.spans.to_string(),
            r.state.clone(),
            r.stringing.clone(),
            opt(r.ruling_span, 1),
            per_wire,
            total,
        ]);
    }
    t
}

/// The spans' table.
pub fn spans_table(s: &LineSummary) -> Table {
    let mut t = Table::new(vec![
        Column::text("Section"),
        Column::num("Span"),
        Column::text("From–to"),
        Column::text("Circuit / phase"),
        Column::text("State"),
        Column::num("Back x (m)"),
        Column::num("Back y (m)"),
        Column::num("Back z (m)"),
        Column::num("Ahead x (m)"),
        Column::num("Ahead y (m)"),
        Column::num("Ahead z (m)"),
        Column::num("Mid z (m)"),
        Column::num("Mid ground (m)"),
        Column::num("Low x (m)"),
        Column::num("Low y (m)"),
        Column::num("Low z (m)"),
        Column::num("Low ground (m)"),
        Column::num("Low above ground (m)"),
        Column::num("Sag (m)"),
        Column::num("H (kN)"),
        Column::num("T max (kN)"),
    ]);
    for r in &s.spans {
        let [a, b] = r.attachments;
        t.row(vec![
            r.section.clone(),
            r.span.to_string(),
            format!("{}–{}", r.from, r.to),
            format!("{} / {}", r.circuit, r.phase),
            r.state.clone(),
            fmt(a[0], 3),
            fmt(a[1], 3),
            fmt(a[2], 2),
            fmt(b[0], 3),
            fmt(b[1], 3),
            fmt(b[2], 2),
            fmt(r.mid[2], 2),
            opt(r.ground[2], 2),
            fmt(r.low[0], 3),
            fmt(r.low[1], 3),
            fmt(r.low[2], 2),
            opt(r.ground[3], 2),
            opt(r.ground[3].map(|g| r.low[2] - g), 2),
            fmt(r.sag, 3),
            fmt(r.horizontal_tension / 1000.0, 2),
            fmt(r.max_tension / 1000.0, 2),
        ]);
    }
    t
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::{example, survey};

    /// What the solve of the sections taken says of itself is in the summary,
    /// each once; not what another section says.
    #[test]
    fn what_the_solve_leaves_out_is_said_of_the_sections_taken() {
        let (line, library, cases) = example();
        let mut shapes: Vec<SectionShape> = ohl_line::solve::solve_line(&line, &library, &cases[0])
            .into_iter()
            .map(Result::unwrap)
            .collect();
        shapes[0].flags = vec!["span 1: invented A, NOT ON THE SAFE SIDE".into(); 2];
        shapes[1].flags = vec!["invented B, NOT ON THE SAFE SIDE".into()];
        let of = |sections: &[String]| {
            let options = SummaryOptions {
                sagging: false,
                wire_lengths: false,
            };
            let case = CaseShapes {
                case: &cases[0],
                shapes: &shapes,
                failed: &[],
            };
            let inputs = Inputs {
                line: &line,
                library: &library,
                sections,
                case: Some(case),
                ground: None,
            };
            let s = summary(&inputs, options, &Run::default());
            let said = |w: &str| not_safe(&s).iter().filter(|n| n.contains(w)).count();
            [said("invented A"), said("invented B")]
        };
        let ids: Vec<String> = line.sections.iter().map(|s| s.id.clone()).collect();
        assert_eq!(of(&ids), [1, 1]);
        assert_eq!(of(&ids[..1]), [1, 0]);
    }

    /// A section not solved is named with why, and the summary is not all
    /// there.
    #[test]
    fn a_section_not_solved_is_named_with_why() {
        let (line, library, cases) = example();
        let ids: Vec<String> = line.sections.iter().map(|s| s.id.clone()).collect();
        let failed = [("S1".to_owned(), "no balance".to_owned())];
        let s = summary(
            &Inputs {
                line: &line,
                library: &library,
                sections: &ids[..1],
                case: Some(CaseShapes {
                    case: &cases[0],
                    shapes: &[],
                    failed: &failed,
                }),
                ground: None,
            },
            SummaryOptions {
                sagging: false,
                wire_lengths: false,
            },
            &Run {
                threads: 1,
                ..Run::default()
            },
        );
        assert_eq!(s.not_solved, failed);
        let clamps = "the sags, heights and tensions of the wires and jumpers at the clamps below";
        assert!(
            (not_safe(&s).iter()).any(|n| n.contains(clamps) && n.contains("T3 set 1")),
            "{:?}",
            s.solve_notes
        );
        assert_eq!(judged(&s), Judgement::NotAllChecked);
        let words = &not_safe(&s)[0];
        assert!(
            words.starts_with("NOT CHECKED, NOT ON THE SAFE SIDE")
                && words.contains("S1: no balance"),
            "{words}"
        );
        let html = document(&s, "Example", "2026-12-26").html();
        assert!(html.contains("S1: NOT SOLVED in"), "{html}");
        // Many: the first named, the rest counted.
        let many: Vec<_> = (0..25)
            .map(|k| (format!("X{k}"), "why".to_owned()))
            .collect();
        let words = not_solved_words(&many, "hot", "").unwrap();
        assert!(words.contains("X19: why; and 5 more") && !words.contains("X20"));
    }

    /// The summary on the example: its spans are the solve's as `ohl
    /// line --spans-csv` writes them, its sagging data the Sagging
    /// panel's, its wire lengths the bill of materials'.
    #[test]
    fn the_summary_reads_the_line_as_it_is() {
        let (line, library, cases) = example();
        let case = &cases[0];
        let shapes: Vec<SectionShape> = ohl_line::solve::solve_line(&line, &library, case)
            .into_iter()
            .filter_map(Result::ok)
            .collect();
        let terrain = survey();
        let ids: Vec<String> = line.sections.iter().map(|s| s.id.clone()).collect();
        let s = summary(
            &Inputs {
                line: &line,
                library: &library,
                sections: &ids,
                case: Some(CaseShapes {
                    case,
                    shapes: &shapes,
                    failed: &[],
                }),
                ground: Some(Ground {
                    terrain: &terrain,
                    words: "survey file synthetic-survey.csv",
                }),
            },
            SummaryOptions::default(),
            &Run {
                threads: 2,
                ..Run::default()
            },
        );
        assert!(!s.stopped);
        assert_eq!(s.sections.len(), line.sections.len());
        // The spans: the solve's low points, sags and tensions, bit for bit.
        let n: usize = shapes.iter().map(|x| x.spans.len()).sum();
        assert_eq!(s.spans.len(), n);
        let mut k = 0;
        for shape in &shapes {
            for sp in &shape.spans {
                let r = &s.spans[k];
                assert_eq!(r.section, shape.section);
                assert_eq!(r.low, sp.low_point);
                assert_eq!(r.mid, sp.mid_point);
                assert_eq!(r.sag, sp.sag);
                assert_eq!(r.horizontal_tension, sp.horizontal_tension);
                assert_eq!(
                    r.ground[3],
                    terrain.height(sp.low_point[0], sp.low_point[1])
                );
                k += 1;
            }
        }
        // As `ohl line --spans-csv` writes them (the same values, rounded).
        let csv = ohl_line::export::spans_csv(&shapes);
        let first = csv.lines().nth(1).unwrap();
        let low_z: f64 = first.split(',').nth(10).unwrap().parse().unwrap();
        assert!((low_z - s.spans[0].low[2]).abs() < 1e-4);
        // The sagging data: the Sagging panel's at the stringing temperature.
        for (r, sec) in s.sections.iter().zip(&line.sections) {
            let cable = library.get(&sec.cable).unwrap();
            let panel = ohl_line::sagging::sagging_table(
                &line,
                sec,
                cable,
                &ohl_line::sagging::SaggingOptions::default(),
                &ohl_core::budget::Budget::new().max_iterations(200),
            )
            .unwrap();
            let rows = r.sagging.as_ref().unwrap().as_ref().unwrap();
            assert_eq!(rows.len(), panel.spans.len());
            for (x, p) in rows.iter().zip(&panel.spans) {
                assert_eq!(x.sag, p.sag);
                assert_eq!(x.horizontal_tension, p.horizontal_tension);
            }
        }
        // The wire lengths: the bill of materials'.
        let bom = ohl_bom::bill_of_materials(&line, &library, &Default::default());
        for (r, b) in s.sections.iter().zip(&bom.sections) {
            assert_eq!(r.id, b.section);
            let l = r.length.as_ref().unwrap().as_ref().unwrap();
            assert_eq!(l.per_wire, b.length_per_wire_m);
            assert_eq!(l.total, b.length_m);
        }
        let total: f64 = s.cables.iter().map(|c| c.2).sum();
        // (The bill's totals by wire type also hold the jumpers.)
        let bom_total: f64 = bom.sections.iter().map(|c| c.length_m).sum();
        assert!((total - bom_total).abs() < 1e-6, "{total} {bom_total}");
        // The document.
        let d = document(&s, "Example", "2026-12-12");
        let h = d.html();
        assert!(h.contains("NOT ON THE SAFE SIDE — one weather case"));
        assert!(h.contains("NOT ON THE SAFE SIDE — sheave friction"));
        assert!(h.contains(&format!("Spans in {}", case.name)));
        assert!(!h.contains("http"), "no external resources");
    }

    /// Without a case, ground, sagging data or lengths: those parts are
    /// left out and said.
    #[test]
    fn a_bare_summary_says_what_it_leaves_out() {
        let (line, library, _) = example();
        let ids = vec!["S1".to_owned()];
        let s = summary(
            &Inputs {
                line: &line,
                library: &library,
                sections: &ids,
                case: None,
                ground: None,
            },
            SummaryOptions {
                sagging: false,
                wire_lengths: false,
            },
            &Run::default(),
        );
        assert_eq!(s.sections.len(), 1);
        assert!(s.spans.is_empty());
        assert!(s.sections[0].sagging.is_none() && s.sections[0].length.is_none());
        assert!(not_safe(&s).is_empty());
        let words = definitions(&s).join(" ");
        assert!(words.contains("no weather case given") && words.contains("none loaded"));
        // Only the structures holding S1.
        assert!(s.structures.len() < line.structures.len() || line.sections.len() == 1);
    }
}
