// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! A stringing chart ([`crate::chart`]) and a pull's clipping offsets
//! ([`crate::pull`]) as CSV, as text (the command line) and as one
//! printable HTML page — no external resources: styles inline, no
//! scripts, no images, no fonts. Each says which state every column is
//! in and what is not on the safe side.

use std::fmt::Write as _;

use ohl_core::text::csv_field;

use crate::chart::{Chart, ChartState};
use crate::pull::Pull;

/// The warning on every report.
pub const WARNING: &str = "Pre-alpha software: results must be verified by a qualified engineer.";

/// How the chart's values are defined (said in every report).
pub fn chart_definitions(chart: &Chart) -> Vec<String> {
    let [a, b] = chart.options.waves;
    vec![
        "Bare wire, still air; tensions per wire (one wire of a bundle).".into(),
        "Sag: the largest vertical distance below the chord between the clamps. H: the \
         horizontal tension. C = H / w, w the bare wire's weight per metre as strung."
            .into(),
        format!(
            "Return waves: a pulse struck at one clamp seen back n times, t_n = 2n ∫ ds / c with \
             c = √(T/μ) the wave's speed along the wire (T the tension there, μ its mass per \
             metre); for a taut level span about 2n √(8 D / g). Given for n = {a} and n = {b}."
        ),
        "Ruling span: √(Σ S³ / Σ S) of the horizontal spans between the clamps as they hang \
         in still air at stringing (the spans listed)."
            .into(),
        format!("In the blocks: {}.", blocks_words(chart.blocks)),
    ]
}

/// How the sections lie in the blocks, in words.
fn blocks_words(blocks: ohl_line::InTheBlocks) -> &'static str {
    match blocks {
        ohl_line::InTheBlocks::Sheaves => {
            "over frictionless sheaves, the wire's tension the same on both sides of each \
             (each span its own horizontal tension)"
        }
        ohl_line::InTheBlocks::EqualH => {
            "simplified, one horizontal tension in every span (Calculation options)"
        }
    }
}

/// What is not on the safe side in a chart: what is left out, why it can
/// be unsafe, what makes it safe.
pub fn chart_not_safe(chart: &Chart) -> Vec<String> {
    let mut out = Vec::new();
    if chart.options.states.contains(&ChartState::Blocks) {
        out.push(FRICTION.to_owned());
    }
    out.push(
        "NOT ON THE SAFE SIDE — return waves. Left out: the wire's bending stiffness and the \
         coupling of the sag with the wave (the wave speed of a taut string, as the field \
         method takes it). Why it can be unsafe: stiffness makes the wave run a little faster, \
         so at the chart's sag the stopwatch reads a little less than the chart, and a crew \
         waiting for the chart's time lets the wire sag a little more. What makes it safe: \
         check the sag of a control span by sight (transit or target) as well, and keep the \
         clearance margins of the design."
            .into(),
    );
    out
}

/// Sheave friction, left out in the blocks.
const FRICTION: &str = "NOT ON THE SAFE SIDE — sheave friction. Left out: the sheaves are \
    frictionless; real sheaves hold back a little of the tension, so it falls from the pulling \
    end through the section. Why it can be unsafe: a span far from the pulling end can be \
    sagged with less tension than the chart's, and hang lower after clipping in: less \
    clearance. What makes it safe: sag the section on control spans near both of its ends, \
    check the sags after clipping in (e.g. Checks › As-built wires), and keep the clearance \
    margins of the design.";

/// How the pull's offsets are defined (said in every report).
pub fn pull_definitions(pull: &Pull) -> Vec<String> {
    vec![
        format!(
            "Each section sagged in the blocks at {} °C and dead-ended, then clipped in at {} \
             °C (the wire's temperature); initial state, bare wire, still air.",
            fmt(pull.options.sag_temperature, 1),
            fmt(pull.options.clip_temperature, 1)
        ),
        "Clipping offset: at each suspension structure, the distance along the wire from the \
         mark made at the block to the point to clamp. Positive: ahead (towards the span \
         ahead; wire is taken out of the span ahead into the span behind). Negative: back. \
         Zero at every dead-end, and everywhere when clipped at the sagging temperature: the \
         wire is then clamped as it lies in the blocks."
            .into(),
        "Along the unstressed wire; along the stretched wire about one part in a thousand \
         longer (micrometres)."
            .into(),
        "The strings are not made plumb: the wire is clipped in as it lies, and the strings \
         hang as the line's solve has them (over sheaves they swing a little along the line, \
         towards the span of the larger horizontal tension); every result of the line is \
         computed for that state."
            .into(),
        format!("In the blocks: {}.", blocks_words(pull.blocks)),
        "Total: the offsets' sizes added up (the wire moved at all the clamps).".into(),
    ]
}

/// What is not on the safe side in a pull's offsets.
pub fn pull_not_safe() -> Vec<String> {
    vec![
        FRICTION.to_owned(),
        "NOT ON THE SAFE SIDE — one temperature along the pull. Left out: the wire's \
         temperature varying along it (sun and shade, wind). Why it can be unsafe: where the \
         wire is warmer than taken at sagging it is sagged too tight there and too slack \
         elsewhere, and the offsets are off by as much. What makes it safe: sag and clip in \
         when the wire's temperature is even (overcast, little wind), measure it in more than \
         one place, and give the temperatures measured."
            .into(),
    ]
}

/// `v` with `d` decimals.
fn fmt(v: f64, d: usize) -> String {
    format!("{v:.d$}")
}

/// The chart as CSV: one row per section, state, temperature and span;
/// a section or state that could not be made one row with its note.
pub fn chart_csv(chart: &Chart) -> String {
    let [a, b] = chart.options.waves;
    let mut out = format!(
        "section,circuit,phase,wire,state,temperature_c,ruling_span_m,span,from,to,span_m,\
         rise_m,sag_m,horizontal_tension_n,catenary_constant_m,wave_{a}_s,wave_{b}_s,note\n"
    );
    for s in &chart.sections {
        let head = format!(
            "{},{},{},{}",
            csv_field(&s.section),
            csv_field(&s.circuit),
            csv_field(&s.phase),
            csv_field(&s.wire)
        );
        let rs = s.ruling_span.map_or(String::new(), |r| fmt(r, 3));
        if let Some(e) = &s.error {
            let _ = writeln!(out, "{head},,,{rs},,,,,,,,,,,{}", csv_field(e));
            continue;
        }
        for p in &s.states {
            match &p.values {
                Err(e) => {
                    let _ = writeln!(
                        out,
                        "{head},{},,{rs},,,,,,,,,,,{}",
                        p.state.key(),
                        csv_field(e)
                    );
                }
                Ok(values) => {
                    for (t, row) in chart.options.temperatures.iter().zip(values) {
                        for (k, (v, sp)) in row.iter().zip(&s.spans).enumerate() {
                            let _ = writeln!(
                                out,
                                "{head},{},{},{rs},{},{},{},{},{},{},{},{},{},{},",
                                p.state.key(),
                                t,
                                k + 1,
                                csv_field(&sp.from),
                                csv_field(&sp.to),
                                fmt(sp.span, 3),
                                fmt(sp.rise, 3),
                                fmt(v.sag, 4),
                                fmt(v.horizontal_tension, 1),
                                fmt(v.catenary_constant, 2),
                                fmt(v.waves[0], 3),
                                fmt(v.waves[1], 3),
                            );
                        }
                    }
                }
            }
        }
    }
    out
}

/// The chart as text: the definitions, then per section and state a
/// table (temperature × span: sag, H, C, the two wave times).
pub fn chart_text(chart: &Chart) -> String {
    let [a, b] = chart.options.waves;
    let mut out = String::new();
    for d in chart_definitions(chart) {
        let _ = writeln!(out, "{d}");
    }
    for s in &chart.sections {
        let _ = writeln!(
            out,
            "\nSection {}{}{} — {}; ruling span {} m",
            s.section,
            if s.circuit.is_empty() {
                String::new()
            } else {
                format!(", {}", s.circuit)
            },
            if s.phase.is_empty() {
                String::new()
            } else {
                format!(" {}", s.phase)
            },
            s.wire,
            s.ruling_span.map_or("-".into(), |r| fmt(r, 1))
        );
        if let Some(e) = &s.error {
            let _ = writeln!(out, "  not made: {e}");
            continue;
        }
        for p in &s.states {
            let _ = writeln!(out, "  {}:", p.state.name());
            match &p.values {
                Err(e) => {
                    let _ = writeln!(out, "    not made: {e}");
                }
                Ok(values) => {
                    let _ = writeln!(
                        out,
                        "    {:>7} {:>4} {:>16} {:>9} {:>8} {:>10} {:>9} {:>8} {:>8}",
                        "°C",
                        "span",
                        "from–to",
                        "length m",
                        "sag m",
                        "H kN",
                        "C m",
                        format!("{a} w. s"),
                        format!("{b} w. s")
                    );
                    for (t, row) in chart.options.temperatures.iter().zip(values) {
                        for (k, (v, sp)) in row.iter().zip(&s.spans).enumerate() {
                            let _ = writeln!(
                                out,
                                "    {:>7.1} {:>4} {:>16} {:>9.2} {:>8.3} {:>10.3} {:>9.1} {:>8.2} {:>8.2}",
                                t,
                                k + 1,
                                format!("{}–{}", sp.from, sp.to),
                                sp.span,
                                v.sag,
                                v.horizontal_tension / 1000.0,
                                v.catenary_constant,
                                v.waves[0],
                                v.waves[1]
                            );
                        }
                    }
                }
            }
            for w in &p.warnings {
                let _ = writeln!(out, "    warning: {w}");
            }
        }
    }
    for n in chart_not_safe(chart) {
        let _ = writeln!(out, "\n{n}");
    }
    if chart.stopped {
        let _ = writeln!(out, "\nStopped: the sections not made are left out.");
    }
    out
}

/// HTML-escaped `s`.
fn esc(s: &str) -> String {
    let mut o = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => o.push_str("&amp;"),
            '<' => o.push_str("&lt;"),
            '>' => o.push_str("&gt;"),
            '"' => o.push_str("&quot;"),
            '\'' => o.push_str("&#39;"),
            c => o.push(c),
        }
    }
    o
}

const STYLE: &str = "body{font-family:-apple-system,'Segoe UI',Helvetica,Arial,sans-serif;\
font-size:10pt;color:#111;background:#fff;margin:16px auto;max-width:1000px;padding:0 16px}\
h1{font-size:16pt;margin:0 0 4px}h2{font-size:12pt;margin:18px 0 6px;border-bottom:1px solid #999}\
h3{font-size:10.5pt;margin:12px 0 4px}\
table{border-collapse:collapse;margin:4px 0 8px}\
th,td{border:1px solid #bbb;padding:2px 6px;text-align:left;vertical-align:top}\
th{background:#eee}td.n{text-align:right;font-variant-numeric:tabular-nums;white-space:nowrap}\
.warn{border:2px solid #b00;background:#fee;color:#600;padding:6px 10px;font-weight:bold;margin:8px 0}\
.notsafe{color:#808}.note{color:#555}ul{margin:4px 0 8px 18px;padding:0}\
@media print{body{margin:0;max-width:none}h2{break-after:avoid}tr{break-inside:avoid}\
section{break-before:page}}";

/// The page's head and title.
fn head(h: &mut String, title: &str, what: &str, date: &str) {
    let _ = write!(
        h,
        "<!DOCTYPE html>\n<html lang=\"en\"><head><meta charset=\"utf-8\">\
         <meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\
         <title>{what} — {}</title><style>{STYLE}</style></head><body>\n",
        esc(title)
    );
    let _ = writeln!(h, "<h1>{what} — {}</h1>", esc(title));
    let _ = writeln!(
        h,
        "<p class=\"note\">{} · OpenOHL {}</p>",
        esc(date),
        ohl_core::VERSION
    );
    let _ = writeln!(h, "<p class=\"warn\">{}</p>", esc(WARNING));
}

/// A list of `items`, those starting with NOT ON THE SAFE SIDE marked.
fn list(h: &mut String, items: &[String]) {
    h.push_str("<ul>\n");
    for i in items {
        if i.starts_with("NOT ON THE SAFE SIDE") {
            let _ = writeln!(h, "<li class=\"notsafe\">{}</li>", esc(i));
        } else {
            let _ = writeln!(h, "<li>{}</li>", esc(i));
        }
    }
    h.push_str("</ul>\n");
}

/// The chart as one printable HTML page: the definitions and the states,
/// what is not on the safe side, then per section its spans and per
/// state a table of every temperature and span. `title` names the line,
/// `date` the day it was made.
pub fn chart_html(chart: &Chart, title: &str, date: &str) -> String {
    let [a, b] = chart.options.waves;
    let mut h = String::new();
    head(&mut h, title, "Stringing chart", date);
    h.push_str("<h2>What it holds</h2>\n");
    let mut what = chart_definitions(chart);
    for s in &chart.options.states {
        what.push(format!("{}: {}.", s.name(), s.words()));
    }
    let t = &chart.options.temperatures;
    if let (Some(first), Some(last)) = (t.first(), t.last()) {
        what.push(format!(
            "{} temperatures from {} °C to {} °C; {} sections.",
            t.len(),
            fmt(*first, 1),
            fmt(*last, 1),
            chart.sections.len()
        ));
    }
    list(&mut h, &what);
    h.push_str("<h2>Not on the safe side</h2>\n");
    list(&mut h, &chart_not_safe(chart));
    let failures = chart.failures();
    if !failures.is_empty() {
        h.push_str("<h2>Not made</h2>\n");
        list(&mut h, &failures);
    }
    if chart.stopped {
        h.push_str("<p class=\"warn\">Stopped: the sections not made are left out.</p>\n");
    }
    for s in &chart.sections {
        let _ = writeln!(
            h,
            "<section><h2>Section {}</h2>\n<p>Circuit {} · phase {} · wire {} · ruling span {} m \
             · w = {} N/m</p>",
            esc(&s.section),
            esc(if s.circuit.is_empty() {
                "—"
            } else {
                &s.circuit
            }),
            esc(if s.phase.is_empty() { "—" } else { &s.phase }),
            esc(&s.wire),
            s.ruling_span.map_or("—".into(), |r| fmt(r, 2)),
            fmt(s.weight, 3)
        );
        if let Some(e) = &s.error {
            let _ = writeln!(h, "<p class=\"warn\">Not made: {}</p></section>", esc(e));
            continue;
        }
        h.push_str(
            "<table><tr><th>Span</th><th>From</th><th>To</th><th>Length (m)</th>\
             <th>Rise (m)</th></tr>\n",
        );
        for (k, sp) in s.spans.iter().enumerate() {
            let _ = writeln!(
                h,
                "<tr><td class=\"n\">{}</td><td>{}</td><td>{}</td><td class=\"n\">{}</td>\
                 <td class=\"n\">{}</td></tr>",
                k + 1,
                esc(&sp.from),
                esc(&sp.to),
                fmt(sp.span, 2),
                fmt(sp.rise, 2)
            );
        }
        h.push_str("</table>\n");
        for p in &s.states {
            let _ = writeln!(
                h,
                "<h3>{}</h3>\n<p class=\"note\">{}.</p>",
                esc(p.state.name()),
                esc(p.state.words())
            );
            match &p.values {
                Err(e) => {
                    let _ = writeln!(h, "<p class=\"warn\">Not made: {}</p>", esc(e));
                }
                Ok(values) => {
                    let _ = writeln!(
                        h,
                        "<table><tr><th>°C</th><th>Span</th><th>Sag (m)</th><th>H (kN)</th>\
                         <th>C (m)</th><th>{a} waves (s)</th><th>{b} waves (s)</th></tr>"
                    );
                    for (t, row) in chart.options.temperatures.iter().zip(values) {
                        for (k, v) in row.iter().enumerate() {
                            let _ = writeln!(
                                h,
                                "<tr><td class=\"n\">{}</td><td class=\"n\">{}</td>\
                                 <td class=\"n\">{}</td><td class=\"n\">{}</td>\
                                 <td class=\"n\">{}</td><td class=\"n\">{}</td>\
                                 <td class=\"n\">{}</td></tr>",
                                if k == 0 { fmt(*t, 1) } else { String::new() },
                                k + 1,
                                fmt(v.sag, 3),
                                fmt(v.horizontal_tension / 1000.0, 3),
                                fmt(v.catenary_constant, 1),
                                fmt(v.waves[0], 2),
                                fmt(v.waves[1], 2)
                            );
                        }
                    }
                    h.push_str("</table>\n");
                }
            }
            if !p.warnings.is_empty() {
                list(&mut h, &p.warnings);
            }
        }
        h.push_str("</section>\n");
    }
    h.push_str("</body></html>\n");
    h
}

/// The pull as CSV: one row per structure.
pub fn pull_csv(pull: &Pull) -> String {
    let mut out = String::from(
        "structure,section,kind,clipping_offset_m,span_ahead_m,horizontal_tension_ahead_n,\
         sag_ahead_m\n",
    );
    let opt = |v: Option<f64>, d: usize| v.map_or(String::new(), |v| fmt(v, d));
    for r in &pull.rows {
        let _ = writeln!(
            out,
            "{},{},{},{},{},{},{}",
            csv_field(&r.structure),
            csv_field(&r.section),
            csv_field(r.point.name()),
            fmt(r.offset, 4),
            opt(r.span_ahead, 3),
            opt(r.tension_ahead, 1),
            opt(r.sag_ahead, 4)
        );
    }
    out
}

/// The pull as text.
pub fn pull_text(pull: &Pull) -> String {
    let mut out = String::new();
    let _ = writeln!(
        out,
        "Clipping offsets of one pull: {} ({} sections), wire {}",
        pull.sections.join(", "),
        pull.sections.len(),
        pull.wire
    );
    for d in pull_definitions(pull) {
        let _ = writeln!(out, "{d}");
    }
    let _ = writeln!(
        out,
        "\n  {:>12} {:>26} {:>12} {:>10} {:>10} {:>9}",
        "structure", "kind", "offset m", "span m", "H kN", "sag m"
    );
    for r in &pull.rows {
        let _ = writeln!(
            out,
            "  {:>12} {:>26} {:>+12.4} {:>10} {:>10} {:>9}",
            r.structure,
            r.point.name(),
            r.offset,
            r.span_ahead.map_or("".into(), |v| fmt(v, 2)),
            r.tension_ahead.map_or("".into(), |v| fmt(v / 1000.0, 3)),
            r.sag_ahead.map_or("".into(), |v| fmt(v, 3))
        );
    }
    let _ = writeln!(out, "\nTotal: {} m", fmt(pull.total, 4));
    if let Some((at, o)) = &pull.largest {
        let _ = writeln!(out, "Largest: {o:+.4} m at {at}");
    }
    for w in &pull.warnings {
        let _ = writeln!(out, "warning: {w}");
    }
    for n in pull_not_safe() {
        let _ = writeln!(out, "\n{n}");
    }
    out
}

/// The pull as one printable HTML page.
pub fn pull_html(pull: &Pull, title: &str, date: &str) -> String {
    let mut h = String::new();
    head(&mut h, title, "Clipping offsets", date);
    let _ = writeln!(
        h,
        "<p>One pull: sections {} · wire {}</p>",
        esc(&pull.sections.join(", ")),
        esc(&pull.wire)
    );
    h.push_str("<h2>What it holds</h2>\n");
    list(&mut h, &pull_definitions(pull));
    h.push_str("<h2>Not on the safe side</h2>\n");
    list(&mut h, &pull_not_safe());
    if !pull.warnings.is_empty() {
        h.push_str("<h2>To look at</h2>\n");
        list(&mut h, &pull.warnings);
    }
    h.push_str(
        "<h2>Offsets</h2>\n<table><tr><th>Structure</th><th>Section</th><th>Kind</th>\
         <th>Clipping offset (m)</th><th>Span ahead (m)</th><th>H ahead (kN)</th>\
         <th>Sag ahead (m)</th></tr>\n",
    );
    let opt = |v: Option<f64>, d: usize| v.map_or(String::new(), |v| fmt(v, d));
    for r in &pull.rows {
        let _ = writeln!(
            h,
            "<tr><td>{}</td><td>{}</td><td>{}</td><td class=\"n\">{:+.4}</td>\
             <td class=\"n\">{}</td><td class=\"n\">{}</td><td class=\"n\">{}</td></tr>",
            esc(&r.structure),
            esc(&r.section),
            esc(r.point.name()),
            r.offset,
            opt(r.span_ahead, 2),
            opt(r.tension_ahead.map(|t| t / 1000.0), 3),
            opt(r.sag_ahead, 3)
        );
    }
    h.push_str("</table>\n");
    let _ = writeln!(h, "<p><b>Total:</b> {} m", fmt(pull.total, 4));
    if let Some((at, o)) = &pull.largest {
        let _ = write!(h, " · <b>largest:</b> {o:+.4} m at {}", esc(at));
    }
    h.push_str("</p>\n</body></html>\n");
    h
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chart::{ChartOptions, Run, chart};
    use crate::pull::{PullOptions, pull};

    #[test]
    fn the_chart_reports_say_the_states_and_what_is_not_safe() {
        let (line, library) = crate::tests::example();
        let options = ChartOptions {
            temperatures: vec![0.0, 40.0],
            states: vec![ChartState::Blocks, ChartState::Creep],
            waves: [3, 5],
        };
        let c = chart(
            &line,
            &library,
            &["S1".to_owned()],
            &options,
            &Run::default(),
        );
        let csv = chart_csv(&c);
        let rows: Vec<&str> = csv.lines().collect();
        assert!(rows[0].ends_with("wave_3_s,wave_5_s,note"));
        // 2 states × 2 temperatures × 4 spans, each row as many fields.
        assert_eq!(rows.len(), 1 + 16, "{csv}");
        let fields = rows[0].split(',').count();
        assert!(rows.iter().all(|r| r.split(',').count() == fields));
        assert!(rows[1].starts_with("S1,Example 1,L1,acsr-drake-26-7,blocks,0,"));
        let html = chart_html(&c, "Example", "2026-12-12");
        assert!(html.contains("Initial, in the blocks") && html.contains("Final after creep"));
        assert!(html.contains("NOT ON THE SAFE SIDE — sheave friction"));
        assert!(html.contains(WARNING));
        assert!(!html.contains("http"), "no external resources");
        let text = chart_text(&c);
        assert!(text.contains("ruling span") && text.contains("Final after creep:"));
    }

    #[test]
    fn the_pull_reports_say_the_sign() {
        let (line, library) = crate::tests::example();
        let p = pull(
            &line,
            &library,
            &["S1".to_owned()],
            &PullOptions {
                sag_temperature: 15.0,
                clip_temperature: 35.0,
            },
            None,
        )
        .unwrap();
        let csv = pull_csv(&p);
        assert_eq!(csv.lines().count(), 1 + 5);
        assert!(
            csv.lines()
                .nth(1)
                .unwrap()
                .starts_with("T1,S1,\"dead-end, start\",0.0000,")
        );
        let html = pull_html(&p, "Example", "2026-12-12");
        assert!(html.contains("Positive: ahead"));
        assert!(html.contains("NOT ON THE SAFE SIDE — one temperature"));
        assert!(pull_text(&p).contains("Total:"));
    }
}
