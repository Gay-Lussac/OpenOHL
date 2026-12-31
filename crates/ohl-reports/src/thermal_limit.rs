// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The report of the temperature limited by the clearances (roadmap O34
//! part 9): per section the highest conductor temperature at which its
//! wires keep every ground and point rule (Checks › Thermal rating ›
//! Clearance, `ohl thermal clearance-limit`), the clearance that fails just
//! above it, the ampacity at the limit in each ambient case, and per
//! section a **cross-section** to scale at that clearance.
//!
//! The limits are the search's own ([`ohl_thermal::limit`]); each
//! cross-section needs one more solve of its section at the temperature its
//! clearance was found at ([`drawn`]).

use ohl_cables::Library;
use ohl_clearance::wire_cut;
use ohl_clearance::written::decimals;
use ohl_clearance::zone_cut::MAX_CUTS;
use ohl_clearance::{Rule, Target};
use ohl_core::budget::Budget;
use ohl_document::{Column, Document, Flag, Judgement, Table};
use ohl_line::Line;
use ohl_terrain::Terrain;
use ohl_thermal::limit::{Governing, Limit, LimitOptions, SectionLimit};
use ohl_thermal::{Ambient, Method};
use ohl_weather::WeatherCase;

use crate::wire_clearances::{self, Finding};
use crate::{Report, fmt, gis, out_of_date, warns};

/// The clearance that fails just above a section's limit, with its
/// cross-section.
#[derive(Debug, Clone)]
pub struct Drawn {
    /// It, as the wire clearance report draws one.
    pub finding: Finding,
    /// To a point (else to the ground).
    pub to_point: bool,
}

/// The order the limits are drawn in: the lowest first.
fn order(limits: &[SectionLimit]) -> Vec<usize> {
    let mut out: Vec<usize> = (0..limits.len())
        .filter(|&k| limits[k].governing.is_some())
        .collect();
    let at = |k: &usize| limits[*k].governing.as_ref().map_or(0.0, |g| g.temperature);
    out.sort_by(|a, b| at(a).total_cmp(&at(b)));
    out
}

/// The governing clearances of `limits` with their cross-sections, one per
/// section (none: nothing fails, or past the [`MAX_CUTS`] lowest): the
/// section solved in weather case `base` at the temperature the clearance
/// was found at, the ground along the plane from the surface its rule
/// measures to (`surfaces`, else `ground`).
///
/// Expected cost: one solve per section drawn (the search takes about 20).
#[allow(clippy::too_many_arguments)]
pub fn drawn(
    line: &Line,
    library: &Library,
    base: &WeatherCase,
    rules: &[Rule],
    limits: &[SectionLimit],
    ground: Option<&Terrain>,
    surfaces: &[(String, &Terrain)],
    budget: &Budget,
) -> Result<Vec<Option<Drawn>>, String> {
    let mut taken = order(limits);
    taken.truncate(MAX_CUTS);
    let at: Vec<(&SectionLimit, f64)> = (taken.iter())
        .filter_map(|&k| Some((&limits[k], limits[k].governing.as_ref()?.temperature)))
        .collect();
    // (Each as the version of its wire the limit is of.)
    let wires = ohl_thermal::limit::wires_of_limits(line, library, base, &at, budget)?;
    let of: std::collections::HashMap<(&str, usize), &ohl_clearance::Wire> = (wires.iter())
        .map(|w| ((w.section.as_str(), w.span), w))
        .collect();
    let mut out: Vec<Option<Drawn>> = vec![None; limits.len()];
    for k in taken {
        let (l, Some(g)) = (&limits[k], &limits[k].governing) else {
            continue;
        };
        let wire = of.get(&(l.section.as_str(), g.span));
        let rule = rules.iter().find(|r| {
            r.name == g.rule && matches!(r.target, Target::Ground | Target::Points { .. })
        });
        if let (Some(wire), Some(rule)) = (wire, rule) {
            out[k] = Some(draw(&base.name, g, l, wire, rule, ground, surfaces));
        }
    }
    Ok(out)
}

fn draw(
    base: &str,
    g: &Governing,
    l: &SectionLimit,
    wire: &ohl_clearance::Wire,
    rule: &Rule,
    ground: Option<&Terrain>,
    surfaces: &[(String, &Terrain)],
) -> Drawn {
    let vertical = g.measure == "vertical";
    // (A screen's band, as the check takes it at the wire's highest point.)
    let highest = (wire.points.iter().map(|p| p[2])).fold(g.target[2], f64::max);
    let kv = wire.potential.as_ref().map(|p| p.nominal_kv);
    let band = (vertical && rule.screen)
        .then(|| rule.required(kv, highest).band)
        .flatten();
    let zone = vertical.then(|| band.unwrap_or(rule.vertical_band));
    let mut cut = wire_cut::cut(wire, None, g.at, g.target, g.required, zone);
    let surface = match &rule.surface {
        Some(name) => surfaces.iter().find(|s| s.0 == *name).map(|s| s.1),
        None => ground,
    };
    if let Some(t) = surface {
        wire_cut::add_ground(&mut cut, t);
    }
    Drawn {
        finding: Finding {
            rule: g.rule.clone(),
            measure: g.measure.to_owned(),
            wire: (l.section.clone(), g.span),
            other: None,
            case: format!("{base} at {} °C", fmt(g.temperature, 1)),
            distance: g.clearance,
            required: g.required,
            at: if vertical {
                ohl_clearance::checks::vertical_mark(g.at, g.target)
            } else {
                g.at
            },
            target: g.target,
            class: None,
            count: None,
            band,
            positions: 1,
            cut: Some(cut),
        },
        to_point: rule.target != Target::Ground,
    }
}

/// What the report is made from.
#[derive(Clone, Copy)]
pub struct Inputs<'a> {
    /// The line.
    pub line: &'a Line,
    /// Its wire types.
    pub library: &'a Library,
    /// The search's limits, in the line's order.
    pub limits: &'a [SectionLimit],
    /// Their cross-sections ([`drawn`]; one per limit).
    pub drawn: &'a [Option<Drawn>],
    /// The range searched.
    pub options: &'a LimitOptions,
    /// The weather case heated.
    pub base: &'a str,
    /// How the ampacities are computed.
    pub method: Method,
    /// The ambient cases of the ampacities at the limits (none: none
    /// given).
    pub ambient: &'a [Ambient],
    /// What else the run says (its ground, its scope).
    pub notes: &'a [String],
    /// Where the search comes from, in words.
    pub source: &'a str,
    /// What changed since it ran (none: nothing).
    pub stale: Option<&'a str>,
}

/// The limit of `l` in words.
fn limit_words(l: &SectionLimit, o: &LimitOptions) -> String {
    match &l.result {
        Ok(Limit::At(t)) => fmt(*t, 1),
        Ok(Limit::AboveRange) => format!("above {}", o.max_temperature),
        Ok(Limit::BelowRange) => format!("below {}", o.min_temperature),
        Ok(Limit::NotChecked) => "NOT CHECKED".into(),
        Err(e) => format!("NOT CHECKED: {e}"),
    }
}

/// No limit is known, or it can be lower: something was not checked.
fn open(l: &SectionLimit) -> bool {
    matches!(l.result, Ok(Limit::NotChecked) | Err(_)) || l.not_checked.can_lower()
}

/// The ampacity per phase at the limit of `l` in `a`, A: at the top of the
/// range where nothing fails (`true`: a lower bound).
fn ampacity(inp: &Inputs<'_>, l: &SectionLimit, a: &Ambient) -> Result<(f64, bool), String> {
    let t = temperature(l, inp.options).ok_or("no limit")?;
    let least = matches!(l.result, Ok(Limit::AboveRange));
    let c = ohl_thermal::sections::conductors_of(inp.library, &l.wires)?;
    let bundle = (inp.line.section_by_id(&l.section)).map_or(1, |s| s.bundle.max(1));
    let (b, _) = c.ampacity(inp.method, a, t)?;
    Ok((b.current * f64::from(bundle), least))
}

/// The number of each limit's cross-section, the lowest limit first.
fn numbers(inp: &Inputs<'_>) -> Vec<Option<usize>> {
    let mut out = vec![None; inp.limits.len()];
    let with = order(inp.limits)
        .into_iter()
        .filter(|&k| inp.drawn.get(k).is_some_and(Option::is_some));
    for (n, k) in with.enumerate() {
        out[k] = Some(n + 1);
    }
    out
}

/// The sections with their limits, in the line's order.
fn table(inp: &Inputs<'_>, numbers: &[Option<usize>]) -> Table {
    let mut columns = vec![
        Column::text("Section"),
        Column::num("Drawing"),
        Column::text("Circuit"),
        Column::text("Phase"),
        Column::text("Wire type"),
        Column::num("Limit (°C)"),
        Column::text("Rule"),
        Column::num("Span"),
        Column::text("From"),
        Column::text("To"),
        Column::text("Measure"),
        Column::num("Found (m)"),
        Column::num("Required (m)"),
        Column::num("At (°C)"),
    ];
    let each = inp.ambient.iter();
    columns.extend(each.map(|a| Column::num(format!("{}: at the limit (A)", a.name))));
    let mut t = Table::new(columns);
    for (l, n) in inp.limits.iter().zip(numbers) {
        let (circuit, phase) = (inp.line.section_by_id(&l.section))
            .map_or_else(Default::default, |s| {
                (s.circuit_name.clone(), s.phase_label.clone())
            });
        let mut cells = vec![
            l.section.clone(),
            n.map_or(String::new(), |n| n.to_string()),
            circuit,
            phase,
            ohl_thermal::sections::named(&l.cable, l.under.as_deref()),
            limit_words(l, inp.options),
        ];
        match &l.governing {
            Some(g) => {
                let [from, to] = inp.line.span_structures(&l.section, g.span);
                let d = decimals(g.clearance, g.required, 2);
                cells.extend([
                    g.rule.clone(),
                    (g.span + 1).to_string(),
                    from,
                    to,
                    g.measure.to_owned(),
                    fmt(g.clearance, d),
                    fmt(g.required, d),
                    fmt(g.temperature, 1),
                ]);
            }
            None => cells.extend(std::iter::repeat_n(String::new(), 8)),
        }
        cells.extend(inp.ambient.iter().map(|a| match ampacity(inp, l, a) {
            Ok((i, false)) => fmt(i, 0),
            Ok((i, true)) => format!("at least {}", fmt(i, 0)),
            Err(_) => "—".into(),
        }));
        t.row_flagged(
            cells,
            Flag::of(matches!(l.result, Ok(Limit::BelowRange)), open(l)),
        );
    }
    t
}

/// The ambient cases of the ampacities.
fn ambient_table(inp: &Inputs<'_>) -> Table {
    let mut t = Table::new(vec![
        Column::text("Ambient case"),
        Column::num("Air (°C)"),
        Column::num("Wind (m/s)"),
        Column::num("Wind to the wire (°)"),
        Column::num("Elevation (m)"),
    ]);
    for a in inp.ambient {
        t.row(vec![
            a.name.clone(),
            format!("{}", a.air_temperature),
            format!("{}", a.wind_speed),
            format!("{}", a.wind_angle),
            fmt(a.elevation, 0),
        ]);
    }
    t
}

/// The report's verdict in one line.
pub fn verdict(inp: &Inputs<'_>) -> String {
    let count = |f: &dyn Fn(&SectionLimit) -> bool| inp.limits.iter().filter(|l| f(l)).count();
    let below = count(&|l| matches!(l.result, Ok(Limit::BelowRange)));
    let above = count(&|l| matches!(l.result, Ok(Limit::AboveRange)));
    let none = count(&|l| matches!(l.result, Ok(Limit::NotChecked) | Err(_)));
    let lowest = (inp.limits.iter())
        .filter_map(|l| match l.result {
            Ok(Limit::At(t)) => Some((t, &l.section)),
            _ => None,
        })
        .min_by(|a, b| a.0.total_cmp(&b.0));
    let mut parts = Vec::new();
    if below > 0 {
        parts.push(format!(
            "{below} below a clearance at {} °C already",
            inp.options.min_temperature
        ));
    }
    if let Some((t, section)) = lowest {
        parts.push(format!(
            "the lowest limit {} °C (section {section})",
            fmt(t, 1)
        ));
    }
    if above > 0 {
        parts.push(format!(
            "{above} above {} °C, the highest tried",
            inp.options.max_temperature
        ));
    }
    if none > 0 {
        parts.push(format!("{none} NOT CHECKED"));
    }
    let open = if inp.stale.is_some() || inp.limits.iter().any(open) {
        " (NOT ALL CHECKED: see below)"
    } else {
        ""
    };
    let n = inp.limits.len();
    let s = if n == 1 { "" } else { "s" };
    format!("{n} section{s}: {}{open}", parts.join("; "))
}

/// What the run says, each once: the thermal notes, those of the search and
/// what was not checked.
fn said(inp: &Inputs<'_>) -> Vec<String> {
    let mut not = ohl_clearance::NotChecked::default();
    for l in inp.limits {
        not.merge(l.not_checked.clone());
    }
    let mut out = not.notes();
    let on = inp.limits.iter().map(|l| l.section.clone()).collect();
    let of_line = ohl_thermal::limit::line_notes(inp.line, inp.library, Some(&on));
    let height = ohl_thermal::sections::elevation_note(inp.line, inp.ambient);
    let of_limits = inp.limits.iter().flat_map(|l| l.notes.iter().cloned());
    let more =
        (of_line.into_iter().chain(height).chain(of_limits)).chain(inp.notes.iter().cloned());
    ohl_clearance::solve_notes::add(&mut out, more);
    out
}

/// What is not on the safe side or not checked, out of date first.
pub fn not_safe(inp: &Inputs<'_>) -> Vec<String> {
    let mut out: Vec<String> = (inp.stale)
        .map(|what| {
            out_of_date(
                "the temperatures limited by the clearances",
                inp.source,
                what,
            )
        })
        .into_iter()
        .collect();
    out.extend(
        (inp.limits.iter())
            .filter_map(|l| Some((l, l.result.as_ref().err()?)))
            .map(|(l, e)| {
                format!(
                    "NOT CHECKED: section {}, its limit was not found: {e}",
                    l.section
                )
            }),
    );
    out.extend(said(inp).into_iter().filter(|n| warns(n)));
    out
}

/// How the report's values are defined, and what else the run says.
pub fn definitions(inp: &Inputs<'_>) -> Vec<String> {
    let o = inp.options;
    let mut out = vec![
        format!(
            "Search: {}, each section solved alone in weather case \"{}\" with only its \
             temperature changed, from {} °C up to {} °C in steps of {} °C, then between the \
             last that keeps every clearance and the first that does not, to {} °C.",
            inp.source, inp.base, o.min_temperature, o.max_temperature, o.scan_step, o.tolerance
        ),
        "Limit: the highest temperature tried at which the section's wires keep every ground \
         and point rule. Rule, span, found, required: the clearance that fails just above it, \
         at the temperature given."
            .into(),
        "Not part of this search: the rules between wires and to other lines.".into(),
    ];
    if !inp.ambient.is_empty() {
        out.push(format!(
            "At the limit (A): the steady current per phase that heats the wire to the limit in \
             the ambient case, by {}; at least: nothing fails up to {} °C, the current for that.",
            inp.method.title(),
            o.max_temperature
        ));
    }
    if inp.limits.iter().any(|l| l.wires.len() > 1) {
        out.push(
            "Sections on routes of different parameters or library sets (Criteria › Parameters \
             per route): the limit is the lowest of the versions of their wire, the ampacity at \
             it the least with the default values and the version of each."
                .into(),
        );
    }
    if inp.drawn.iter().any(Option::is_some) {
        out.push(
            "Cross-sections: to scale, in the vertical plane through the wire point found, square \
             to the wire in plan, looking along it, the section at the temperature of the \
             clearance that fails: the wire (red), the target (×), the ground, the required zone \
             (red, dashed). The other wires are not drawn: each section is heated on its own."
                .into(),
        );
    }
    let failing = inp.limits.iter().filter(|l| l.governing.is_some()).count();
    if failing > MAX_CUTS {
        out.push(format!(
            "Cross-sections of the {MAX_CUTS} lowest limits; the table lists every section."
        ));
    }
    out.extend(said(inp).into_iter().filter(|n| !warns(n)));
    out
}

/// The report.
///
/// Expected cost: linear in the sections; microseconds per ampacity, at
/// most [`MAX_CUTS`] drawings.
pub fn report(inp: &Inputs<'_>, title: &str, date: &str) -> Report {
    ohl_line::lookups::indexed(inp.line, None, || made(inp, title, date))
}

fn made(inp: &Inputs<'_>, title: &str, date: &str) -> Report {
    let numbers = numbers(inp);
    let (not_safe, notes) = (not_safe(inp), definitions(inp));
    let words = crate::head_line(&verdict(inp), &not_safe);
    let below = (inp.limits.iter()).any(|l| matches!(l.result, Ok(Limit::BelowRange)));
    let judged = Judgement::of(below, false, std::iter::once(&words).chain(&not_safe));
    let main = table(inp, &numbers);
    let mut d = Document::new("Temperature limited by the clearances", title, date);
    d.h2("What it holds");
    crate::head(&mut d, judged, words.clone(), &not_safe);
    d.list(notes.clone());
    if !inp.ambient.is_empty() {
        d.h2("Ambient cases");
        d.table(ambient_table(inp));
    }
    d.h2("Sections");
    d.table(main.clone());
    let mut drawings: Vec<(usize, usize)> = (numbers.iter().enumerate())
        .filter_map(|(k, n)| Some(((*n)?, k)))
        .collect();
    drawings.sort_unstable();
    if !drawings.is_empty() {
        d.h2("Cross-sections");
    }
    for (n, k) in drawings {
        let (Some(Some(x)), l) = (inp.drawn.get(k), &inp.limits[k]) else {
            continue;
        };
        let f = &x.finding;
        let Some(cut) = &f.cut else { continue };
        let limit = match &l.result {
            Ok(Limit::At(t)) => format!("limited to {} °C", fmt(*t, 1)),
            _ => format!("below {} °C", inp.options.min_temperature),
        };
        let k = decimals(f.distance, f.required, 2);
        d.h3(format!(
            "{n}. {} — {limit} by {}: {} m, required {} m",
            l.section,
            f.rule,
            fmt(f.distance, k),
            fmt(f.required, k)
        ));
        let row = row(inp.line, x);
        d.para(wire_clearances::caption(&row, cut));
        let (drawing, words) = wire_clearances::figure(cut, f, &row);
        d.figure(drawing, words);
    }
    Report {
        document: d,
        layers: Some(gis::thermal_limit_layers(inp).into()),
        table: main,
        others: Vec::new(),
        verdict: words,
        not_safe,
        notes,
    }
}

/// `x` as a row of the wire clearance report, for its drawing.
fn row(line: &Line, x: &Drawn) -> wire_clearances::Row {
    let mut row = wire_clearances::row(line, &x.finding, None, &[]);
    if x.to_point {
        row.target = "a point".into();
    }
    row
}

/// The temperature of `l` as a number, °C (none: no limit known).
pub(crate) fn temperature(l: &SectionLimit, o: &LimitOptions) -> Option<f64> {
    match &l.result {
        Ok(Limit::At(t)) => Some(*t),
        Ok(Limit::AboveRange) => Some(o.max_temperature),
        _ => None,
    }
}

#[cfg(test)]
#[path = "thermal_limit_tests.rs"]
mod tests;
