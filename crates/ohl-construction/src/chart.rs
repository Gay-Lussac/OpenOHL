// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Stringing charts (roadmap O30.1): for chosen sections, over a range of
//! temperatures, in the states asked, per span the sag, the horizontal
//! tension, the catenary constant and the return times of two numbers of
//! waves, with each section's ruling span. Bare wire, still air.
//!
//! The states ([`ChartState`]):
//!
//! - **Initial, in the blocks**: the section as the stringing crew sags it
//!   — exactly the section window's Sagging panel
//!   ([`ohl_line::sagging::sagging_table`]) at each temperature: the clamps
//!   where they hang in still air at stringing, over frictionless sheaves
//!   or one horizontal tension as the line's calculation options say.
//! - **Initial, as solved**, **Final after creep**, **Final after load**:
//!   the section as the line's solve has it in still air at each
//!   temperature ([`ohl_line::solve::solve_section`]), its own method
//!   (finite elements or ruling span) and stringing (in the blocks or
//!   clipped in), with only its condition set to the state's.
//!
//! The catenary constant is \\( C = H / w \\), \\( w \\) the bare wire's
//! weight per metre as strung; the return time of \\( n \\) waves is
//! [`ohl_sagtension::sagging::stopwatch_time`]. Post-processing only.

use std::time::Duration;

use ohl_cables::Library;
use ohl_core::budget::{Budget, CancelToken};
use ohl_core::units::{Force, ForcePerLength, Length, Temperature};
use ohl_line::condition::Condition;
use ohl_line::sagging::SaggingOptions;
use ohl_line::{Line, Section};
use ohl_sagtension::{Catenary, SpanGeometry};
use ohl_weather::WeatherCase;

/// A state of the wire a chart is made in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum ChartState {
    /// Initial, in the blocks: the Sagging panel's state.
    Blocks,
    /// Initial, as the line is solved.
    Initial,
    /// Final after creep, as the line is solved.
    Creep,
    /// Final after load, as the line is solved.
    Load,
}

impl ChartState {
    /// Every state, in the order of the lists.
    pub const ALL: [ChartState; 4] = [
        ChartState::Blocks,
        ChartState::Initial,
        ChartState::Creep,
        ChartState::Load,
    ];

    /// Its name as shown.
    pub fn name(self) -> &'static str {
        match self {
            ChartState::Blocks => "Initial, in the blocks",
            ChartState::Initial => "Initial, as solved",
            ChartState::Creep => "Final after creep",
            ChartState::Load => "Final after load",
        }
    }

    /// Its key in files and on the command line.
    pub fn key(self) -> &'static str {
        match self {
            ChartState::Blocks => "blocks",
            ChartState::Initial => "initial",
            ChartState::Creep => "creep",
            ChartState::Load => "load",
        }
    }

    /// The state of `key` ([`ChartState::key`]).
    pub fn parse(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|s| s.key() == key.trim())
    }

    /// What it is, in one sentence (the reports say it for every column).
    pub fn words(self) -> &'static str {
        match self {
            ChartState::Blocks => {
                "initial (as strung), the wire in the blocks before clipping in, as the section \
                 window's Sagging panel gives it: the clamps where they hang in still air at \
                 stringing, over frictionless sheaves or one horizontal tension as the \
                 calculation options say"
            }
            ChartState::Initial => {
                "initial (as strung), the section as the line is solved: its method and its \
                 stringing (in the blocks or clipped in), the strings swinging as solved"
            }
            ChartState::Creep => {
                "final after creep (the permanent stretch of the creep case, Criteria › \
                 Creep-Stretch), the section as the line is solved"
            }
            ChartState::Load => {
                "final after load (the permanent stretch of the heaviest load case, Criteria › \
                 Creep-Stretch), the section as the line is solved"
            }
        }
    }

    /// The section's condition in this state (none: in the blocks).
    fn condition(self) -> Option<Condition> {
        match self {
            ChartState::Blocks => None,
            ChartState::Initial => Some(Condition::Initial),
            ChartState::Creep => Some(Condition::Creep),
            ChartState::Load => Some(Condition::Load),
        }
    }
}

/// The most temperatures a chart takes.
pub const MOST_TEMPERATURES: usize = 401;

/// The temperatures from `from` to `to` every `step` °C, both ends
/// included (the last step shorter when it does not divide the range).
pub fn temperatures(from: f64, to: f64, step: f64) -> Result<Vec<f64>, String> {
    if !(from.is_finite() && to.is_finite() && step.is_finite()) {
        return Err("the temperatures must be numbers".into());
    }
    if to < from {
        return Err(format!(
            "from {from} °C to {to} °C: the second is the higher"
        ));
    }
    if step <= 0.0 {
        return Err("the step must be more than 0 °C".into());
    }
    let n = ((to - from) / step + 1e-9).floor() as usize;
    if n + 2 > MOST_TEMPERATURES {
        return Err(format!(
            "{} temperatures: at most {MOST_TEMPERATURES} (a larger step)",
            n + 1
        ));
    }
    let mut out: Vec<f64> = (0..=n).map(|k| from + k as f64 * step).collect();
    if to - out[n] > 1e-9 {
        out.push(to);
    }
    Ok(out)
}

/// What a chart is made of.
#[derive(Debug, Clone, PartialEq)]
pub struct ChartOptions {
    /// Wire temperatures, °C, in order.
    pub temperatures: Vec<f64>,
    /// The states, each its own part of the chart.
    pub states: Vec<ChartState>,
    /// The numbers of waves timed (two columns).
    pub waves: [u32; 2],
}

impl Default for ChartOptions {
    /// −20 to +80 °C every 5 °C, initial in the blocks, 3 and 5 waves.
    fn default() -> Self {
        Self {
            temperatures: temperatures(-20.0, 80.0, 5.0).expect("valid"),
            states: vec![ChartState::Blocks],
            waves: [3, 5],
        }
    }
}

impl ChartOptions {
    /// Solves one section needs (a Sagging panel's table or a section
    /// solve each): the run's size, for its estimate.
    pub fn solves_per_section(&self) -> usize {
        self.temperatures.len() * self.states.len()
    }
}

/// A span of a section as strung: between the clamps hanging in still
/// air at the stringing temperature.
#[derive(Debug, Clone, PartialEq)]
pub struct ChartSpan {
    /// The structure at its back.
    pub from: String,
    /// The structure ahead.
    pub to: String,
    /// Horizontal span, m.
    pub span: f64,
    /// Rise of the ahead clamp over the back one, m.
    pub rise: f64,
}

/// One span at one temperature.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ChartValue {
    /// Horizontal tension, N (per wire of a bundle).
    pub horizontal_tension: f64,
    /// Sag, m: the largest vertical distance below the clamp-to-clamp
    /// chord.
    pub sag: f64,
    /// Catenary constant \\( H / w \\), m.
    pub catenary_constant: f64,
    /// Return times of [`ChartOptions::waves`] waves, s.
    pub waves: [f64; 2],
}

/// A section's chart in one state.
#[derive(Debug, Clone, PartialEq)]
pub struct StateChart {
    /// The state.
    pub state: ChartState,
    /// Per temperature (as [`ChartOptions::temperatures`]) the spans'
    /// values; or why it could not be made.
    pub values: Result<Vec<Vec<ChartValue>>, String>,
    /// What to look at (states beyond the stress-strain curves' range).
    pub warnings: Vec<String>,
}

/// One section's chart.
#[derive(Debug, Clone, PartialEq)]
pub struct SectionChart {
    /// Section id.
    pub section: String,
    /// Its circuit's name (empty: none).
    pub circuit: String,
    /// Its phase label.
    pub phase: String,
    /// Its wire type.
    pub wire: String,
    /// The bare wire's weight per metre as strung, N/m.
    pub weight: f64,
    /// Its ruling span \\( \sqrt{\sum S^3 / \sum S} \\), m.
    pub ruling_span: Option<f64>,
    /// Its spans as strung.
    pub spans: Vec<ChartSpan>,
    /// One part per state asked.
    pub states: Vec<StateChart>,
    /// Why nothing could be made (no wire, no span), if so.
    pub error: Option<String>,
}

/// A stringing chart.
#[derive(Debug, Clone, PartialEq)]
pub struct Chart {
    /// What it was made of.
    pub options: ChartOptions,
    /// How the sections lie in the blocks (the line's calculation
    /// options).
    pub blocks: ohl_line::InTheBlocks,
    /// The sections, in the order asked.
    pub sections: Vec<SectionChart>,
    /// Stopped before the end (the sections not made are left out).
    pub stopped: bool,
}

impl Chart {
    /// The sections or states that could not be made, with why.
    pub fn failures(&self) -> Vec<String> {
        let mut out = Vec::new();
        for s in &self.sections {
            if let Some(e) = &s.error {
                out.push(format!("section {}: {e}", s.section));
            }
            for p in &s.states {
                if let Err(e) = &p.values {
                    out.push(format!("section {} ({}): {e}", s.section, p.state.name()));
                }
            }
        }
        out
    }

    /// The warnings of every section, with where.
    pub fn warnings(&self) -> Vec<String> {
        self.sections
            .iter()
            .flat_map(|s| {
                s.states.iter().flat_map(move |p| {
                    p.warnings
                        .iter()
                        .map(move |w| format!("section {} ({}): {w}", s.section, p.state.name()))
                })
            })
            .collect()
    }
}

/// How a run goes: its threads, its Stop, its progress.
pub struct Run<'a> {
    /// Threads (sections are made side by side; 1: one after the other).
    pub threads: usize,
    /// Stop: the sections not begun are left out, a solve under way ends
    /// at its next step.
    pub cancel: Option<CancelToken>,
    /// Called with the sections done so far.
    pub progress: &'a (dyn Fn(usize) + Sync),
}

impl Default for Run<'_> {
    fn default() -> Self {
        Self {
            threads: 1,
            cancel: None,
            progress: &|_| {},
        }
    }
}

/// The budget of one Sagging panel table: as the panel's.
fn sagging_budget(cancel: &Option<CancelToken>) -> Budget {
    let b = Budget::new()
        .max_iterations(200)
        .time_limit(Duration::from_secs(60));
    match cancel {
        Some(t) => b.cancel_token(t.clone()),
        None => b,
    }
}

/// The budget of one section solve: the line solve's.
fn solve_budget(cancel: &Option<CancelToken>) -> Budget {
    let b = ohl_wirefe::default_fe_budget();
    match cancel {
        Some(t) => b.cancel_token(t.clone()),
        None => b,
    }
}

/// The chart of the sections `ids` of `line` (wires from `library`).
///
/// Expected cost: per section and temperature, one Sagging panel table
/// in the blocks (about 1.5 ms on the synthetic country) and one section
/// solve per other state (about 33 ms there); sections side by side on
/// `run.threads`, the line's lookups ([`ohl_line::lookups::indexed`])
/// made once per thread.
pub fn chart(
    line: &Line,
    library: &Library,
    ids: &[String],
    options: &ChartOptions,
    run: &Run<'_>,
) -> Chart {
    let stopped = || run.cancel.as_ref().is_some_and(|t| t.is_cancelled());
    let wires = crate::pick::wires_of(line);
    let made: Vec<Option<SectionChart>> = crate::parallel(
        ids,
        run.threads,
        // The line's lookups (its ids, the jumpers' loads…) made once per
        // thread: the same answers bit for bit, without searching the
        // whole line for every section and temperature.
        &|f| ohl_line::lookups::indexed(line, Some(library), f),
        &|id: &String| {
            (!stopped()).then(|| section_chart(line, library, &wires, id, options, &run.cancel))
        },
        run.progress,
    );
    let all = made.len();
    let sections: Vec<SectionChart> = made.into_iter().flatten().collect();
    Chart {
        options: options.clone(),
        blocks: crate::blocks_of(line, ids),
        stopped: sections.len() < all || stopped(),
        sections,
    }
}

/// The chart of section `id`, `wires` the line's ([`crate::pick::wires_of`]).
pub fn section_chart(
    line: &Line,
    library: &Library,
    wires: &std::collections::HashMap<&str, String>,
    id: &str,
    options: &ChartOptions,
    cancel: &Option<CancelToken>,
) -> SectionChart {
    let section = line.sections.iter().find(|s| s.id == id);
    let mut out = SectionChart {
        section: id.to_owned(),
        circuit: section.map(|s| s.circuit_name.clone()).unwrap_or_default(),
        phase: section.map(|s| s.phase_label.clone()).unwrap_or_default(),
        wire: wires.get(id).cloned().unwrap_or_default(),
        weight: 0.0,
        ruling_span: None,
        spans: Vec::new(),
        states: Vec::new(),
        error: None,
    };
    let Some(section) = section else {
        out.error = Some("no such section".into());
        return out;
    };
    let Some(cable) = library.get(&out.wire) else {
        out.error = Some(format!("wire type {} not in the wire library", out.wire));
        return out;
    };
    // Under the section's own routes' parameters, as it is drawn.
    let own = line.for_section_alone(section);
    let line = own.as_deref().unwrap_or(line);
    // The weight per metre as strung (the catenary constant's w).
    match ohl_line::solve::strung_cable(section, &line.bimetallic.apply(cable)) {
        Ok(c) => out.weight = c.weight().si(),
        Err(e) => {
            out.error = Some(e.to_string());
            return out;
        }
    }
    let blocks_at = |t: Option<f64>| {
        ohl_loads::implausible::sagging_table(
            line,
            section,
            cable,
            &SaggingOptions {
                temperature: t,
                waves: options.waves[0].max(1),
                ..SaggingOptions::default()
            },
            &sagging_budget(cancel),
        )
    };
    // The spans as strung: from the first table in the blocks (at the
    // stringing temperature when that state is not asked).
    let mut blocks: Option<Result<Vec<Vec<ChartValue>>, String>> = None;
    let mut blocks_warnings = Vec::new();
    if options.states.contains(&ChartState::Blocks) {
        let mut rows = Vec::with_capacity(options.temperatures.len());
        let mut failed = None;
        for &t in &options.temperatures {
            match blocks_at(Some(t)) {
                Ok(table) => {
                    if out.spans.is_empty() {
                        out.spans = spans_of(section, &table);
                    }
                    for w in table.warnings {
                        let w = format!("at {t} °C: {w}");
                        if !blocks_warnings.contains(&w) {
                            blocks_warnings.push(w);
                        }
                    }
                    rows.push(
                        table
                            .spans
                            .iter()
                            .map(|s| {
                                let n = options.waves[0].max(1) as f64;
                                ChartValue {
                                    horizontal_tension: s.horizontal_tension,
                                    sag: s.sag,
                                    catenary_constant: s.horizontal_tension / out.weight,
                                    // t_n = n t_1 exactly (the formula is
                                    // linear in n).
                                    waves: [
                                        s.stopwatch,
                                        s.stopwatch / n * options.waves[1].max(1) as f64,
                                    ],
                                }
                            })
                            .collect(),
                    );
                }
                Err(e) => {
                    failed = Some(format!("at {t} °C: {e}"));
                    break;
                }
            }
        }
        blocks = Some(match failed {
            Some(e) => Err(e),
            None => Ok(rows),
        });
    }
    if out.spans.is_empty() {
        match blocks_at(None) {
            Ok(table) => out.spans = spans_of(section, &table),
            Err(e) => {
                out.error = Some(e);
                return out;
            }
        }
    }
    let geometry: Vec<SpanGeometry> = out
        .spans
        .iter()
        .map(|s| SpanGeometry::inclined(Length::from_si(s.span), Length::from_si(s.rise)))
        .collect();
    out.ruling_span = ohl_sagtension::ruling_span(&geometry).ok().map(|r| r.si());
    for &state in &options.states {
        let part = match state.condition() {
            None => StateChart {
                state,
                values: blocks.take().unwrap_or_else(|| Err("not made".into())),
                warnings: std::mem::take(&mut blocks_warnings),
            },
            Some(condition) => StateChart {
                state,
                values: as_solved(
                    (line, library),
                    section,
                    cable,
                    condition,
                    options,
                    out.weight,
                    cancel,
                ),
                warnings: Vec::new(),
            },
        };
        out.states.push(part);
    }
    out
}

/// The spans of a Sagging panel table, with their structures.
fn spans_of(section: &Section, table: &ohl_line::sagging::SaggingTable) -> Vec<ChartSpan> {
    table
        .spans
        .iter()
        .enumerate()
        .map(|(k, s)| ChartSpan {
            from: section
                .points
                .get(k)
                .map(|p| p.structure.clone())
                .unwrap_or_default(),
            to: section
                .points
                .get(k + 1)
                .map(|p| p.structure.clone())
                .unwrap_or_default(),
            span: s.span,
            rise: s.rise,
        })
        .collect()
}

/// The section solved in still air at each temperature in `condition`
/// (its method and stringing kept). An error where a solve lost some of its
/// wire ([`ohl_loads::implausible`]).
fn as_solved(
    (line, library): (&Line, &Library),
    section: &Section,
    cable: &ohl_cables::Cable,
    condition: Condition,
    options: &ChartOptions,
    weight: f64,
    cancel: &Option<CancelToken>,
) -> Result<Vec<Vec<ChartValue>>, String> {
    let mut s = section.clone();
    s.calculation.condition = condition;
    let mut out = Vec::with_capacity(options.temperatures.len());
    for &t in &options.temperatures {
        let case = WeatherCase::still("stringing chart", Temperature::from_celsius(t));
        let shape = ohl_line::solve::solve_section(line, &s, cable, &case, &solve_budget(cancel))
            .map_err(|e| format!("at {t} °C: {e}"))?;
        if let Some(why) = ohl_loads::implausible::section(line, &s, library, &case, &shape) {
            return Err(format!("at {t} °C: {why}"));
        }
        let mut row = Vec::with_capacity(shape.spans.len());
        for sp in &shape.spans {
            let (Some(a), Some(b)) = (sp.points.first(), sp.points.last()) else {
                return Err(format!("at {t} °C: a span without a shape"));
            };
            let span = (b[0] - a[0]).hypot(b[1] - a[1]);
            let rise = b[2] - a[2];
            let h = sp.horizontal_tension;
            let waves = Catenary::new(Force::from_si(h), ForcePerLength::from_si(weight))
                .and_then(|c| {
                    c.solve(SpanGeometry::inclined(
                        Length::from_si(span),
                        Length::from_si(rise),
                    ))
                })
                .map(|sol| {
                    options
                        .waves
                        .map(|n| ohl_sagtension::sagging::stopwatch_time(&sol, n.max(1)))
                })
                .map_err(|e| format!("at {t} °C: {e}"))?;
            row.push(ChartValue {
                horizontal_tension: h,
                sag: sp.sag,
                catenary_constant: h / weight,
                waves,
            });
        }
        out.push(row);
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use ohl_line::sagging::sagging_table;

    #[test]
    fn temperatures_take_both_ends() {
        assert_eq!(
            temperatures(-20.0, 80.0, 5.0).unwrap().len(),
            21,
            "−20…+80 every 5"
        );
        assert_eq!(
            temperatures(0.0, 10.0, 4.0).unwrap(),
            vec![0.0, 4.0, 8.0, 10.0]
        );
        assert_eq!(temperatures(15.0, 15.0, 5.0).unwrap(), vec![15.0]);
        assert!(temperatures(10.0, 0.0, 5.0).is_err());
        assert!(temperatures(0.0, 10.0, 0.0).is_err());
        assert!(temperatures(-1000.0, 1000.0, 0.1).is_err());
    }

    /// The chart in the blocks gives at each temperature the Sagging
    /// panel's numbers, bit for bit; the catenary constant is H/w and the
    /// five waves 5/3 of the three.
    #[test]
    fn in_the_blocks_it_is_the_sagging_panel() {
        let (line, library) = crate::tests::example();
        let options = ChartOptions {
            temperatures: vec![-5.0, 15.0, 40.0],
            states: vec![ChartState::Blocks],
            waves: [3, 5],
        };
        let c = chart(
            &line,
            &library,
            &["S1".to_owned()],
            &options,
            &Run::default(),
        );
        let s = &c.sections[0];
        assert!(s.error.is_none(), "{:?}", s.error);
        let values = s.states[0].values.as_ref().unwrap();
        let cable = library.get("acsr-drake-26-7").unwrap();
        let section = line.sections.iter().find(|x| x.id == "S1").unwrap();
        for (k, &t) in options.temperatures.iter().enumerate() {
            let panel = sagging_table(
                &line,
                section,
                cable,
                &SaggingOptions {
                    temperature: Some(t),
                    ..SaggingOptions::default()
                },
                &sagging_budget(&None),
            )
            .unwrap();
            assert_eq!(values[k].len(), panel.spans.len());
            for (v, p) in values[k].iter().zip(&panel.spans) {
                assert_eq!(v.horizontal_tension, p.horizontal_tension, "{t} °C");
                assert_eq!(v.sag, p.sag, "{t} °C");
                assert_eq!(v.waves[0], p.stopwatch, "{t} °C");
                assert!((v.waves[1] / v.waves[0] - 5.0 / 3.0).abs() < 1e-12);
                assert!((v.catenary_constant * s.weight - v.horizontal_tension).abs() < 1e-6);
            }
        }
        // Warmer: more sag, less tension.
        assert!(values[2][0].sag > values[0][0].sag);
        assert!(values[2][0].horizontal_tension < values[0][0].horizontal_tension);
        // The spans and the ruling span.
        assert_eq!(s.spans.len(), 4);
        assert_eq!(
            (s.spans[0].from.as_str(), s.spans[0].to.as_str()),
            ("T1", "T2")
        );
        let rs = s.ruling_span.unwrap();
        let (min, max) = s
            .spans
            .iter()
            .fold((f64::MAX, 0f64), |(a, b), x| (a.min(x.span), b.max(x.span)));
        assert!(rs > min && rs < max, "{rs}");
    }

    /// As solved, the chart gives the line's solve in still air at the
    /// temperature: the same horizontal tension and sag.
    #[test]
    fn as_solved_it_is_the_line_solve() {
        let (line, library) = crate::tests::example();
        let options = ChartOptions {
            temperatures: vec![10.0, 50.0],
            states: vec![ChartState::Initial, ChartState::Creep],
            waves: [3, 5],
        };
        let ids = vec!["S1".to_owned(), "S2".to_owned()];
        let c = chart(&line, &library, &ids, &options, &Run::default());
        assert!(c.failures().is_empty(), "{:?}", c.failures());
        let cable = library.get("acsr-drake-26-7").unwrap();
        for s in &c.sections {
            let section = line.sections.iter().find(|x| x.id == s.section).unwrap();
            for part in &s.states {
                let mut x = section.clone();
                x.calculation.condition = part.state.condition().unwrap();
                let values = part.values.as_ref().unwrap();
                for (k, &t) in options.temperatures.iter().enumerate() {
                    let shape = ohl_line::solve::solve_section(
                        &line,
                        &x,
                        cable,
                        &WeatherCase::still("x", Temperature::from_celsius(t)),
                        &ohl_wirefe::default_fe_budget(),
                    )
                    .unwrap();
                    for (v, sp) in values[k].iter().zip(&shape.spans) {
                        assert_eq!(v.horizontal_tension, sp.horizontal_tension);
                        assert_eq!(v.sag, sp.sag);
                    }
                }
            }
            // After creep the wire sags at least as much as initially (the
            // example's wire gives no creep: as much).
            let (i, f) = (
                s.states[0].values.as_ref().unwrap(),
                s.states[1].values.as_ref().unwrap(),
            );
            assert!(f[0][0].sag >= i[0][0].sag, "{}", s.section);
            // Warmer: more sag.
            assert!(i[1][0].sag > i[0][0].sag, "{}", s.section);
        }
    }

    /// The chart in the blocks with the simplified model (one horizontal
    /// tension) gives the exact equal-H section of the sag-tension crate
    /// (`ohl sagtension`'s model) strung at the same tension: the same
    /// tension at another temperature.
    #[test]
    fn simplified_it_is_the_equal_h_section() {
        let (mut line, library) = crate::tests::example();
        line.solver.blocks = ohl_line::InTheBlocks::EqualH;
        let options = ChartOptions {
            temperatures: vec![15.0, 45.0],
            states: vec![ChartState::Blocks],
            waves: [3, 5],
        };
        let c = chart(
            &line,
            &library,
            &["S1".to_owned()],
            &options,
            &Run::default(),
        );
        let s = &c.sections[0];
        let v = s.states[0].values.as_ref().unwrap();
        // Equal H in every span.
        for row in v {
            for x in row {
                assert!((x.horizontal_tension - row[0].horizontal_tension).abs() < 1e-6);
            }
        }
        // At the stringing temperature (15 °C) the given 25 kN.
        assert!(
            (v[0][0].horizontal_tension / 25_000.0 - 1.0).abs() < 1e-3,
            "{}",
            v[0][0].horizontal_tension
        );
        // Warmer: as the sag-tension crate's section with these spans.
        let cable = library.get("acsr-drake-26-7").unwrap();
        let spans: Vec<SpanGeometry> = s
            .spans
            .iter()
            .map(|x| SpanGeometry::inclined(Length::from_si(x.span), Length::from_si(x.rise)))
            .collect();
        let mechanics = ohl_cables::mechanics::Mechanics::from_cable(cable).unwrap();
        let section = line.sections.iter().find(|x| x.id == "S1").unwrap();
        let strung = ohl_line::solve::strung_cable(section, cable).unwrap();
        let state = |t: f64| ohl_sagtension::LoadState {
            load: strung.weight(),
            weight: strung.weight(),
            wind: ForcePerLength::from_si(0.0),
            temperature: Temperature::from_celsius(t),
        };
        let ns = ohl_sagtension::nonlinear::NonlinearSection::from_known_state(
            spans,
            mechanics,
            state(15.0),
            Force::from_si(v[0][0].horizontal_tension),
            &ohl_cables::mechanics::MaterialState::Initial,
        )
        .unwrap();
        let warm = ns
            .solve(
                state(45.0),
                &ohl_cables::mechanics::MaterialState::Initial,
                &sagging_budget(&None),
            )
            .unwrap();
        let rel = (warm.horizontal_tension.si() / v[1][0].horizontal_tension - 1.0).abs();
        assert!(rel < 1e-3, "{rel}");
    }

    #[test]
    fn a_missing_creep_case_is_said_and_the_rest_made() {
        let (mut line, library) = crate::tests::example();
        line.condition_cases = Default::default();
        let options = ChartOptions {
            temperatures: vec![15.0],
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
        assert!(c.sections[0].states[0].values.is_ok());
        let f = c.failures();
        assert_eq!(f.len(), 1, "{f:?}");
        assert!(
            f[0].contains("Final after creep") && f[0].contains("creep"),
            "{f:?}"
        );
    }

    #[test]
    fn stopped_leaves_the_rest_out() {
        let (line, library) = crate::tests::example();
        let token = CancelToken::new();
        token.cancel();
        let run = Run {
            cancel: Some(token),
            ..Run::default()
        };
        let c = chart(
            &line,
            &library,
            &["S1".to_owned(), "S2".to_owned()],
            &ChartOptions::default(),
            &run,
        );
        assert!(c.stopped);
        assert!(c.sections.is_empty());
    }
}
