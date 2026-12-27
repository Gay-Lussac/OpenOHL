// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! A load case's own weather on single spans, relative to the structure
//! the loads are for (`[[case.spans]]`, file version 8; decided
//! 2026-11-29: "go ahead with the ice and wind on a single span").
//!
//! The design codes' unbalanced cases put ice (or wind, or a fictitious
//! overload) on the spans on one side of a support only, or on the wires
//! on one side of its centre line, or reduced on some and full on the
//! others: a support loaded along the line and in torsion. One weather
//! case on the whole line cannot say that. A case's rules ([`SpanRule`])
//! give, for the structure whose loads are computed, the spans behind it
//! or ahead of it (or both), optionally only the `spans` next to it and
//! only some of its wires, each with a factor on the weather case's ice
//! load and wind pressure and an added weight (a multiple of each wire's
//! own weight). The first rule matching a span of a wire gives it; a span
//! no rule matches keeps the weather case as it is.
//!
//! **Each structure its own solve.** The spans "behind" one structure are
//! "ahead" of the one behind it, so every structure takes the line solved
//! with the rules relative to itself, and keeps only its own loads. At
//! calculation level 2 (rigid structures) the loads on a structure come
//! only from the sections through it (and those sharing strings, spacers
//! or a jumper with them): structures whose such sections are apart are
//! solved in one line solve (coloured, about as many line solves as the
//! longest section has structures: [`line_solves`]). At level 3 and 4 every
//! structure's deflection moves the others: one coupled line solve per
//! structure.
//!
//! **Both ways.** A code that says "one side" means either side: with
//! `mirror` (the default) a case whose rules name back and ahead is also
//! solved with them swapped, and with left and right swapped when the
//! rules name a side of the wires, each its own case
//! ([`expand_mirrors`]); the checks keep the worst, naming it.

use std::collections::{BTreeMap, BTreeSet};

use serde::Deserialize;

use ohl_line::{CaseSpan, Line};

use crate::LoadCase;

/// Which spans a rule takes, relative to the structure the loads are for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SpanSide {
    /// The spans behind the structure (towards the line's start).
    Back,
    /// The spans ahead of it.
    Ahead,
    /// Both.
    #[default]
    Both,
}

impl SpanSide {
    /// As files write it.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Back => "back",
            Self::Ahead => "ahead",
            Self::Both => "both",
        }
    }

    /// Back and ahead swapped.
    pub fn swapped(self) -> Self {
        match self {
            Self::Back => Self::Ahead,
            Self::Ahead => Self::Back,
            Self::Both => Self::Both,
        }
    }
}

/// Which kind of wire a rule takes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum WireSelect {
    /// Every wire.
    #[default]
    All,
    /// The phase conductors: wires whose conductor path has an electrical
    /// system.
    Phases,
    /// The earth wires: wires whose conductor path has none (earthed).
    Earth,
}

impl WireSelect {
    /// As files write it.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::All => "all",
            Self::Phases => "phases",
            Self::Earth => "earth",
        }
    }
}

/// A side of the structure's centre line (its axes: right of the line
/// looking ahead).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum WireSide {
    /// Wires attached left of the centre line.
    Left,
    /// Wires attached right of it.
    Right,
}

impl WireSide {
    /// As files write it.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Left => "left",
            Self::Right => "right",
        }
    }

    /// The other side.
    pub fn swapped(self) -> Self {
        match self {
            Self::Left => Self::Right,
            Self::Right => Self::Left,
        }
    }
}

/// Wires attached within this distance of a structure's centre line, m,
/// are on neither side (a peak's earth wire, a vertical arrangement).
pub const CENTRE_TOLERANCE: f64 = 0.01;

/// The largest factor a rule may give (as the line's local factors).
pub const MAX_SPAN_FACTOR: f64 = 10.0;

fn one() -> f64 {
    1.0
}

/// One rule of a case's `[[case.spans]]` (file version 8).
///
/// ```toml
/// [[case.spans]]
/// side = "back"        # back, ahead or both (default)
/// spans = 3            # optional: the 3 spans next to the structure
/// wires = "phases"     # optional: all (default), phases or earth
/// wire_side = "left"   # optional: the wires left (right) of its centre line
/// sets = [1, 2]        # optional: its wire points of these sets
/// circuit = "A"        # optional: the wires of this circuit
/// ice = 0.4            # factor on the weather case's ice load (default 1)
/// wind = 1.0           # factor on its wind pressure (default 1)
/// weight = 0.0         # added load, times each wire's own weight (default 0)
/// ```
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SpanRule {
    /// The spans behind, ahead or both.
    #[serde(default)]
    pub side: SpanSide,
    /// Only the spans next to the structure, this many on each side it
    /// takes, counted along each section through it, at calculation level
    /// 3 and 4 on along the route through the strain structures (none: all
    /// of them).
    #[serde(default)]
    pub spans: Option<u32>,
    /// The kind of wire.
    #[serde(default)]
    pub wires: WireSelect,
    /// Only the wires attached on this side of the structure's centre
    /// line ([`CENTRE_TOLERANCE`]).
    #[serde(default)]
    pub wire_side: Option<WireSide>,
    /// Only the wires at the structure's wire points of these sets (empty:
    /// every set).
    #[serde(default)]
    pub sets: Vec<u32>,
    /// Only the wires of this circuit (a section's `circuit_name`).
    #[serde(default)]
    pub circuit: Option<String>,
    /// The factor on the weather case's ice **load** (weight per metre;
    /// a thickness is turned into the one weighing that much on the wire
    /// at the same density, so the iced diameter follows).
    #[serde(default = "one")]
    pub ice: f64,
    /// The factor on the weather case's wind pressure on the wires.
    #[serde(default = "one")]
    pub wind: f64,
    /// An added downward load on each wire, times its own weight per
    /// metre (no wind area): a code's fictitious overload.
    #[serde(default)]
    pub weight: f64,
}

impl Default for SpanRule {
    fn default() -> Self {
        Self {
            side: SpanSide::Both,
            spans: None,
            wires: WireSelect::All,
            wire_side: None,
            sets: Vec::new(),
            circuit: None,
            ice: 1.0,
            wind: 1.0,
            weight: 0.0,
        }
    }
}

impl SpanRule {
    /// Checks its values.
    pub fn check(&self) -> Result<(), String> {
        for (what, f) in [
            ("ice", self.ice),
            ("wind", self.wind),
            ("weight", self.weight),
        ] {
            if !(f.is_finite() && (0.0..=MAX_SPAN_FACTOR).contains(&f)) {
                return Err(format!("spans rule: {what} = {f} (0 to {MAX_SPAN_FACTOR})"));
            }
        }
        if self.spans == Some(0) {
            return Err("spans rule: spans = 0 (1 or more; none given: all of them)".into());
        }
        if self.circuit.as_deref().is_some_and(|c| c.trim().is_empty()) {
            return Err("spans rule: an empty circuit name".into());
        }
        Ok(())
    }

    /// In words, for names and notes: `back 3 span(s), phases, wires left:
    /// ice × 0.4, wind × 1`.
    pub fn describe(&self) -> String {
        let mut which = vec![match (self.side, self.spans) {
            (SpanSide::Both, None) => "every span".to_owned(),
            (SpanSide::Both, Some(n)) => format!("{n} span(s) each side"),
            (s, None) => format!("{} spans", s.as_str()),
            (s, Some(n)) => format!("{} {n} span(s)", s.as_str()),
        }];
        if self.wires != WireSelect::All {
            which.push(self.wires.as_str().to_owned());
        }
        if let Some(w) = self.wire_side {
            which.push(format!("wires {}", w.as_str()));
        }
        if !self.sets.is_empty() {
            let sets: Vec<String> = self.sets.iter().map(u32::to_string).collect();
            which.push(format!("sets {}", sets.join(", ")));
        }
        if let Some(c) = &self.circuit {
            which.push(format!("circuit {c}"));
        }
        let mut what = vec![
            format!("ice × {}", self.ice),
            format!("wind × {}", self.wind),
        ];
        if self.weight != 0.0 {
            what.push(format!("+ {} × own weight", self.weight));
        }
        format!("{}: {}", which.join(", "), what.join(", "))
    }

    /// The rule with back and ahead (`along`) and left and right (`across`)
    /// swapped.
    pub fn swapped(&self, along: bool, across: bool) -> Self {
        Self {
            side: if along {
                self.side.swapped()
            } else {
                self.side
            },
            wire_side: self.wire_side.map(|w| if across { w.swapped() } else { w }),
            ..self.clone()
        }
    }
}

/// The cases with `mirror` and rules naming a side ([`LoadCase::spans`]) as
/// one case per way: as written, `<case> (back and ahead swapped)`,
/// `<case> (left and right swapped)`, `<case> (back and ahead, left and
/// right swapped)` — [`LoadCase::of_set`] the case's set name,
/// [`LoadCase::mirrored`] which way. The other cases as they are.
pub fn expand_mirrors(cases: Vec<LoadCase>) -> Vec<LoadCase> {
    let mut out = Vec::with_capacity(cases.len());
    for c in cases {
        let open = c.mirror && c.mirrored.is_none();
        let along = open && c.spans.iter().any(|r| r.side != SpanSide::Both);
        let across = open && c.spans.iter().any(|r| r.wire_side.is_some());
        if !along && !across {
            out.push(c);
            continue;
        }
        let mut ways = vec![(false, false, "as written")];
        if along {
            ways.push((true, false, "back and ahead swapped"));
        }
        if across {
            ways.push((false, true, "left and right swapped"));
        }
        if along && across {
            ways.push((true, true, "back and ahead, left and right swapped"));
        }
        for (a, x, words) in ways {
            let mut one = c.clone();
            one.name = format!("{} ({words})", c.name);
            one.of_set = Some(c.set_name().to_owned());
            one.spans = c.spans.iter().map(|r| r.swapped(a, x)).collect();
            one.mirrored = Some((a, x));
            out.push(one);
        }
    }
    out
}

/// The wire of a section at a structure, as the rules see it.
struct WireAt {
    /// The section's index in the line.
    section: usize,
    /// Its point at the structure.
    point: usize,
    /// Its set there.
    set: u32,
    /// Left (−1), right (+1) or on the centre line (0).
    side: i8,
}

/// The line's facts the rules look up, worked out once.
pub(crate) struct Facts {
    /// Per section: runs against the line (its first point ahead).
    against: Vec<bool>,
    /// Per section: earthed (its conductor path has no system).
    earth: Vec<bool>,
    /// Per section: each wire's own weight per metre (one subconductor),
    /// N/m (0 when its wire type is not in the library: the solve fails
    /// there anyway).
    own_weight: Vec<f64>,
    /// Per structure: the wires at it.
    wires: BTreeMap<String, Vec<WireAt>>,
    /// Per structure: the sections whose loads reach it (through it, and
    /// those sharing strings, spacers or a jumper with them), by index.
    reach: BTreeMap<String, BTreeSet<usize>>,
    /// Per wire point (structure, set): the sections with a point there.
    at: BTreeMap<(String, u32), Vec<usize>>,
    /// Per wire point: the wire points a jumper joins it to.
    joined: BTreeMap<(String, u32), Vec<(String, u32)>>,
}

impl Facts {
    /// Worked out for `line` (its structures resolved).
    ///
    /// Expected cost: linear in the sections' points and the jumpers.
    pub(crate) fn of(line: &Line, library: Option<&ohl_cables::Library>) -> Self {
        let against_by = ohl_line::solve::sections_against_the_line(line);
        let against = line
            .sections
            .iter()
            .map(|s| against_by.get(&s.id).copied().unwrap_or(false))
            .collect();
        let index: BTreeMap<&str, usize> = line
            .sections
            .iter()
            .enumerate()
            .map(|(k, s)| (s.id.as_str(), k))
            .collect();
        let mut earth = vec![false; line.sections.len()];
        for path in ohl_line::electrical::conductor_paths(line) {
            let ks: Vec<usize> = path
                .iter()
                .filter_map(|id| index.get(id.as_str()).copied())
                .collect();
            let earthed = ks.iter().all(|&k| line.sections[k].system.is_none());
            for k in ks {
                earth[k] = earthed;
            }
        }
        let own_weight = line
            .sections
            .iter()
            .map(|s| {
                library
                    .and_then(|l| l.get(&s.cable))
                    .map_or(0.0, |c| c.weight().si())
            })
            .collect();
        let mut wires: BTreeMap<String, Vec<WireAt>> = BTreeMap::new();
        let mut at: BTreeMap<(&str, u32), Vec<usize>> = BTreeMap::new();
        for (k, s) in line.sections.iter().enumerate() {
            for (i, p) in s.points.iter().enumerate() {
                at.entry((p.structure.as_str(), p.set)).or_default().push(k);
                let list = wires.entry(p.structure.clone()).or_default();
                // A section twice at one structure: its first point there.
                if list.iter().any(|w| w.section == k) {
                    continue;
                }
                let side = line
                    .structure(&p.structure)
                    .and_then(|st| {
                        let w = st.wire_at_set(p.set)?;
                        let d = [0, 1, 2].map(|j| w.position[j] - st.position[j]);
                        Some(ohl_line::links::to_structure_axes(st.orientation_deg, d)[0])
                    })
                    .map_or(0, |x| {
                        if x > CENTRE_TOLERANCE {
                            1
                        } else if x < -CENTRE_TOLERANCE {
                            -1
                        } else {
                            0
                        }
                    });
                list.push(WireAt {
                    section: k,
                    point: i,
                    set: p.set,
                    side,
                });
            }
        }
        // The sections each structure's loads come from: through it, the
        // sections at the ends of a jumper at it, then every section
        // solved together with one of those (shared strings, spacers).
        let groups: Vec<Vec<usize>> = ohl_line::solve::coupled_groups(line)
            .into_iter()
            .chain(ohl_line::solve::spacer_groups(line))
            .collect();
        let mut reach: BTreeMap<String, BTreeSet<usize>> = BTreeMap::new();
        for st in &line.structures {
            let mut set: BTreeSet<usize> = wires
                .get(&st.id)
                .map(|w| w.iter().map(|w| w.section).collect())
                .unwrap_or_default();
            for j in &line.jumpers {
                let ends = [&j.from, &j.to];
                let touches = ends.iter().any(|e| e.structure() == Some(st.id.as_str()))
                    || j.supports()
                        .iter()
                        .any(|c| c.structure.as_deref() == Some(st.id.as_str()));
                if !touches {
                    continue;
                }
                for e in ends {
                    match e {
                        ohl_line::JumperEnd::Wire(p) => {
                            set.extend(
                                at.get(&(p.structure.as_str(), p.set)).into_iter().flatten(),
                            );
                        }
                        ohl_line::JumperEnd::Tap {
                            tap: ohl_line::Tap::Span(r),
                        } => set.extend(index.get(r.section.as_str())),
                        ohl_line::JumperEnd::Tap { .. } => {}
                    }
                }
            }
            loop {
                let before = set.len();
                for g in &groups {
                    if g.iter().any(|k| set.contains(k)) {
                        set.extend(g.iter().copied());
                    }
                }
                if set.len() == before {
                    break;
                }
            }
            reach.insert(st.id.clone(), set);
        }
        let at = at
            .into_iter()
            .map(|((st, set), ks)| ((st.to_owned(), set), ks))
            .collect();
        let mut joined: BTreeMap<(String, u32), Vec<(String, u32)>> = BTreeMap::new();
        for j in &line.jumpers {
            if let (ohl_line::JumperEnd::Wire(a), ohl_line::JumperEnd::Wire(b)) = (&j.from, &j.to) {
                let (a, b) = ((a.structure.clone(), a.set), (b.structure.clone(), b.set));
                joined.entry(a.clone()).or_default().push(b.clone());
                joined.entry(b).or_default().push(a);
            }
        }
        Self {
            against,
            earth,
            own_weight,
            wires,
            reach,
            at,
            joined,
        }
    }
}

/// The rule of `case` giving the span `rank` spans from the structure on
/// side `back` of wire `w` (of section `section`, as at the structure).
fn rule_of<'a>(
    case: &'a LoadCase,
    facts: &Facts,
    section: &ohl_line::Section,
    w: &WireAt,
    back: bool,
    rank: usize,
) -> Option<&'a SpanRule> {
    case.spans.iter().find(|r| {
        let side = match r.side {
            SpanSide::Both => true,
            SpanSide::Back => back,
            SpanSide::Ahead => !back,
        };
        side && r.spans.is_none_or(|m| rank <= m as usize)
            && match r.wires {
                WireSelect::All => true,
                WireSelect::Phases => !facts.earth[w.section],
                WireSelect::Earth => facts.earth[w.section],
            }
            && r.wire_side.is_none_or(|x| match x {
                WireSide::Left => w.side < 0,
                WireSide::Right => w.side > 0,
            })
            && (r.sets.is_empty() || r.sets.contains(&w.set))
            && r.circuit
                .as_ref()
                .is_none_or(|c| *c == section.circuit_name)
    })
}

/// A span's own weather by `rule` (none where it changes nothing), on a
/// wire of section `k`.
fn case_span(facts: &Facts, rule: Option<&SpanRule>, k: usize, span: usize) -> Option<CaseSpan> {
    rule.filter(|r| r.ice != 1.0 || r.wind != 1.0 || r.weight != 0.0)
        .map(|r| CaseSpan {
            span,
            ice: r.ice,
            wind: r.wind,
            weight: r.weight * facts.own_weight[k],
        })
}

/// The spans' weather of the sections through structure `structure` in
/// case `case` ([`LoadCase::spans`]): per section index its spans the rules
/// give (others: none — the weather case as it is).
///
/// `along_route` (calculation level 3 and 4, decided 2026-11-30: "You can
/// fix the small things already"): the spans are counted on along the
/// route through the strain structures — each wire at the structure on
/// into the sections continuing it at the far end of its section (at the
/// same wire point, or joined to it by a jumper: its conductor path),
/// end to end, the side (back or ahead) and the count running on, the
/// rules taking the wire as it is at the structure (its side of the
/// centre line, its set, phase or earth, circuit). Else (level 2) the
/// sections through the structure only: exact with rigid structures.
///
/// Expected cost: linear in the sections' points the rules reach.
pub(crate) fn spans_at(
    line: &Line,
    facts: &Facts,
    case: &LoadCase,
    structure: &str,
    along_route: bool,
) -> Vec<(usize, Vec<CaseSpan>)> {
    let mut out = Vec::new();
    let wires = facts.wires.get(structure).map_or(&[][..], Vec::as_slice);
    // The sections given their spans' weather (through the structure:
    // by their own wire there).
    let mut done: BTreeSet<usize> = wires.iter().map(|w| w.section).collect();
    // How far along the route the rules reach (none: to the line's ends).
    let reach = case
        .spans
        .iter()
        .map(|r| r.spans.map(|m| m as usize))
        .try_fold(0, |a, m| m.map(|m| a.max(m)));
    for w in wires {
        let s = &line.sections[w.section];
        let n = s.points.len().saturating_sub(1);
        let mut spans = Vec::new();
        for j in 0..n {
            // Before the point in the section's order: its start side.
            let start = j < w.point;
            let back = start != facts.against[w.section];
            let rank = if start { w.point - j } else { j - w.point + 1 };
            let rule = rule_of(case, facts, s, w, back, rank);
            spans.extend(case_span(facts, rule, w.section, j));
        }
        if !spans.is_empty() {
            out.push((w.section, spans));
        }
        if !along_route {
            continue;
        }
        // On along the route from each far end of its section: (the end,
        // back, the spans counted to it).
        let mut todo: Vec<(&ohl_line::SectionPoint, bool, usize)> = Vec::new();
        if w.point > 0 {
            todo.push((&s.points[0], !facts.against[w.section], w.point));
        }
        if w.point < n {
            todo.push((&s.points[n], facts.against[w.section], n - w.point));
        }
        while let Some((end, back, counted)) = todo.pop() {
            if reach.is_some_and(|m| counted >= m) {
                continue;
            }
            let here = (end.structure.clone(), end.set);
            let joined = facts.joined.get(&here).map_or(&[][..], Vec::as_slice);
            // The wire points it continues at: its own, and those a jumper
            // joins to it.
            let continues = |p: &ohl_line::SectionPoint| {
                *p == *end
                    || joined
                        .iter()
                        .any(|(st, set)| *st == p.structure && *set == p.set)
            };
            let next: Vec<usize> = std::iter::once(&here)
                .chain(joined)
                .flat_map(|p| facts.at.get(p).into_iter().flatten().copied())
                .collect();
            for c in next {
                let sc = &line.sections[c];
                let m = sc.points.len().saturating_sub(1);
                // It continues the wire where it ends there (a section
                // passing through the point is no continuation).
                let first = m > 0 && continues(&sc.points[0]);
                let last = m > 0 && !first && continues(&sc.points[m]);
                if !(first || last) || !done.insert(c) {
                    continue;
                }
                let mut spans = Vec::new();
                for j in 0..m {
                    let rank = counted + if first { j + 1 } else { m - j };
                    let rule = rule_of(case, facts, s, w, back, rank);
                    spans.extend(case_span(facts, rule, c, j));
                }
                if !spans.is_empty() {
                    out.push((c, spans));
                }
                let far = if first { &sc.points[m] } else { &sc.points[0] };
                todo.push((far, back, counted + m));
            }
        }
    }
    out
}

/// The line solves of an unbalanced case: each a group of structures
/// whose loads it gives, the sections reaching them set by the rules
/// relative to each. `one_each` (calculation level 3 and 4: the
/// structures' deflection couples every section): one structure per solve
/// (the structures no section reaches with the first). Else (level 2)
/// structures coloured: no two of a group reached by one section, so each
/// takes exactly its own rules.
///
/// Expected cost: linear in the structures times the groups (small).
pub(crate) fn plan(
    line: &Line,
    facts: &Facts,
    case: &LoadCase,
    one_each: bool,
) -> Vec<(Line, BTreeSet<String>)> {
    groups(line, facts, one_each)
        .into_iter()
        .map(|structures| {
            let mut l = line.clone();
            for st in &structures {
                for (k, spans) in spans_at(line, facts, case, st, one_each) {
                    l.sections[k].case_spans = spans;
                }
            }
            (l, structures)
        })
        .collect()
}

/// The groups of structures of [`plan`], in order.
pub(crate) fn groups(line: &Line, facts: &Facts, one_each: bool) -> Vec<BTreeSet<String>> {
    let mut groups: Vec<(BTreeSet<String>, BTreeSet<usize>)> = Vec::new();
    for st in &line.structures {
        let reach = facts.reach.get(&st.id).cloned().unwrap_or_default();
        let fits = |g: &(BTreeSet<String>, BTreeSet<usize>)| {
            reach.is_empty()
                || if one_each {
                    g.1.is_empty()
                } else {
                    g.1.is_disjoint(&reach)
                }
        };
        match groups.iter_mut().find(|g| fits(g)) {
            Some(g) => {
                g.0.insert(st.id.clone());
                g.1.extend(reach);
            }
            None => groups.push((BTreeSet::from([st.id.clone()]), reach)),
        }
    }
    groups.into_iter().map(|g| g.0).collect()
}

/// How many line solves one way of a case with spans' rules takes on
/// `line` (its structures resolved): (at calculation level 2, at level 3
/// and 4). A case without rules takes one.
///
/// Expected cost: linear in the sections' points and the jumpers.
pub fn line_solves(line: &Line) -> (usize, usize) {
    let facts = Facts::of(line, None);
    (
        groups(line, &facts, false).len(),
        groups(line, &facts, true).len(),
    )
}

/// What a case's notes say of the structures `takes` picks that hold a jumper
/// or a string and that no span passes through (a post support under a
/// jumper): the rules are relative to a structure's own spans, so none of
/// them reaches such a structure (measured 2026-12-27). None without such a
/// structure, or without a rule that changes the ice or the wind.
///
/// Expected cost: linear in the structures and the jumpers.
pub(crate) fn unreached_note(
    line: &Line,
    facts: &Facts,
    case: &LoadCase,
    takes: impl Fn(&str) -> bool,
) -> Option<String> {
    if !case.spans.iter().any(|r| r.ice != 1.0 || r.wind != 1.0) {
        return None;
    }
    let mut on_jumpers: BTreeSet<String> = BTreeSet::new();
    for j in &line.jumpers {
        let ends = [&j.from, &j.to].into_iter().filter_map(|e| e.structure());
        on_jumpers.extend(ends.map(str::to_owned));
        let supports = j.supports();
        on_jumpers.extend(supports.iter().map(|c| c.structure_id(j).to_owned()));
    }
    let ids: Vec<&str> = line
        .structures
        .iter()
        .filter(|s| facts.wires.get(&s.id).is_none_or(Vec::is_empty))
        .filter(|s| !s.strings.is_empty() || on_jumpers.contains(s.id.as_str()))
        .map(|s| s.id.as_str())
        .filter(|id| takes(id))
        .collect();
    let more = match ids.len() {
        0 => return None,
        n if n > 10 => format!(" and {} more", n - 10),
        _ => String::new(),
    };
    Some(format!(
        "NOT ON THE SAFE SIDE on the structures no span passes through ({}{more}): the spans' \
         rules are relative to a structure's own spans, so none takes effect there. What is left \
         out: the rules' ice and wind factors on the jumpers, strings and posts these structures \
         hold (they take the weather case as it is); why it can be unsafe: with a factor above 1 \
         their loads can be larger than shown, and with unequal factors the jumpers on either \
         side of such a structure can pull it more to one side; what makes it safe: check these \
         structures also in a load case without rules whose weather case has the largest ice and \
         wind of the rules",
        ids[..ids.len().min(10)].join(", ")
    ))
}

/// What a case's notes say of its spans' rules (none without them).
pub(crate) fn notes(case: &LoadCase, solves: usize, level: Option<u8>) -> Vec<String> {
    if case.spans.is_empty() {
        return Vec::new();
    }
    let rules: Vec<String> = case.spans.iter().map(SpanRule::describe).collect();
    let mut out = vec![
        format!(
            "the spans' own weather, relative to each structure (each structure takes the line \
             solved with these rules about itself and keeps only its own loads; a span no rule \
             takes keeps the weather case): {}",
            rules.join("; ")
        ),
        format!(
            "{solves} line solve(s) for this case ({})",
            if level.is_some() {
                "one coupled solve per structure: the structures' deflection couples the sections"
            } else {
                "rigid structures: structures whose sections are apart solved together"
            }
        ),
        "an ice factor acts on the ice load (weight per metre): a thickness is taken as the one \
         weighing that much on each wire at the same density, so the iced diameter the wind \
         meets follows"
            .into(),
        "the strings at a point take the larger wind of its two spans (conservative: they swing \
         at least as far as with either)"
            .into(),
        "a jumper takes, for its ice and for its wind, the larger factor of the spans at its two \
         ends (a span no rule takes counts 1; conservative: at least the weather of either span \
         it joins, above the weather case only where a rule gives a span at its ends more)"
            .into(),
        "the structure bodies take the weather case's ice and wind as it is (or the case's own \
         [case.structure]) — conservative where the rules' factors are 1 or less; NOT ON THE \
         SAFE SIDE where a factor is above 1: what is left out is that factor on the bodies' ice \
         and wind; why it can be unsafe: the wind and ice on the bodies can then be larger than \
         shown; what makes it safe: give the bodies their own values in [case.structure]"
            .into(),
        if level.is_some() {
            "spans are counted along the route: each wire at the structure on through the \
             strain structures into the sections continuing it (at the same wire point or by a \
             jumper), the side and the count running on; a wire beginning beyond a strain \
             structure is not one of the structure's and keeps the weather case"
                .into()
        } else {
            "spans are counted along the sections through the structure (exact with rigid \
             structures: a strain structure keeps a section's loads apart from the next)"
                .into()
        },
        "the allowable spans (wind and weight spans) are not checked in this case: its spans \
         carry different weather; the allowable loads and the analyses check it"
            .into(),
    ];
    if case.spans.iter().any(|r| r.weight != 0.0) {
        out.push(
            "NOT ON THE SAFE SIDE where a rule adds a weight: what is left out is that weight on \
             the jumpers (it acts on the spans' wires only); why it can be unsafe: the jumpers' \
             downward loads on their clamps can then be larger than shown; what makes it safe: \
             a margin on the jumpers' vertical loads (the rule's multiple of their own weight)"
                .into(),
        );
    }
    let sided = case
        .spans
        .iter()
        .any(|r| r.side != SpanSide::Both || r.wire_side.is_some());
    match case.mirrored {
        Some(_) => out.push(
            "one way of the case (mirror): each way the rules name a side of is solved as its \
             own case, the checks keep the worst"
                .into(),
        ),
        None if sided && !case.mirror => out.push(
            "mirror = false: solved as written only; the rules with their sides swapped are not \
             checked by this case (the engineer's choice: give it where the structure is \
             symmetric or the other way is another case)"
                .into(),
        ),
        None => {}
    }
    out
}
