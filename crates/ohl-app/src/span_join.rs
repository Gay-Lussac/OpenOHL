// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! A structure put into a strung span joins its wires (roadmap O27.2):
//! Place by station, its copies and a move by station onto a strung span
//! ([`crate::station_place`]).
//!
//! Where a place falls: between two structures standing one after the
//! other along the alignment ([`Spans::neighbours`]) whose sections run
//! from one to the other, within [`NEAR_ALIGNMENT`] of the straight line
//! between their bases in plan ([`fall`]). Each section through that span
//! is matched to a wire point of the structure put in as Replace
//! structure proposes ([`crate::replace::propose`]): the same set (of the
//! span's first or second structure), else the same side in the same
//! height order. Two dead-end wire points hanging from the same structure
//! point (the two sides of a tension structure) are one place for one
//! wire: the part behind ends at the one facing back, the part ahead
//! starts at the other, and a jumper joins them.
//!
//! - A **suspension** wire point (no strain string to it): the section
//!   keeps its ends and its tension rule; the structure's point is put
//!   into its points (clamped in).
//! - A **dead-end** wire point (a strain string to it): the section is
//!   split in two there, each part keeping the section's cable, rule,
//!   weather and every other setting ([`joined`]).
//!
//! Nothing is joined at a place where one section cannot be matched, or
//! has span points on the span the structure goes into, or is sagged in
//! that span: the window says why. Everything is one command (one undo)
//! with the structures placed: existing commands only (puts in a batch).

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

use ohl_line::route::{self, AlignmentView, NEAR_ALIGNMENT};
use ohl_line::{Line, Section, SectionPoint, SpanPointRef, SpanWind, Stringing, Structure};
use ohl_session::{Command, Kind};

use crate::replace::Side;

/// A place this close to the span's ends along it (as a share of its
/// length) is not in the span.
const AT_END: f64 = 1e-6;

/// A wire point of the structure put in that one wire is joined at: one
/// wire point, or the two dead-end ones hanging from the same structure
/// point (the two sides of a tension structure).
#[derive(Debug, Clone, PartialEq)]
struct Attachment {
    /// Its wire points: set and where it hangs.
    wires: Vec<(u32, [f64; 3])>,
    /// A strain (dead-end) string goes to it.
    dead_end: bool,
    /// Its side looking ahead (the structure's axes).
    side: Side,
    /// Its height above the structure's base, m.
    height: f64,
}

/// The side and height of `at` on structure `s` (its axes).
fn side_height(s: &Structure, at: [f64; 3]) -> (Side, f64) {
    let ([c, n], _) = ohl_line::links::axes(s.orientation_deg);
    let x = (at[0] - s.position[0]) * c + (at[1] - s.position[1]) * n;
    let side = if x > 0.05 {
        Side::Right
    } else if x < -0.05 {
        Side::Left
    } else {
        Side::Middle
    };
    (side, at[2] - s.position[2])
}

/// The wire points with a set of `s` (resolved), dead-end ones hanging
/// from the same structure point taken together.
fn attachments(s: &Structure) -> Vec<Attachment> {
    let mut out: Vec<Attachment> = Vec::new();
    let mut by_top: HashMap<String, usize> = HashMap::new();
    for w in &s.wires {
        let Some(set) = w.set else { continue };
        let dead_end = s.strings_to(&w.label).any(|x| x.strain);
        let top = s.strings_to(&w.label).next().map(|x| x.top.clone());
        if dead_end
            && let Some(k) = top.as_ref().and_then(|t| by_top.get(t)).copied()
            && out[k].wires.len() == 1
        {
            out[k].wires.push((set, w.position));
            let n = out[k].wires.len() as f64;
            let z = out[k].wires.iter().map(|w| w.1[2]).sum::<f64>() / n;
            out[k].height = z - s.position[2];
            continue;
        }
        let (side, height) = side_height(s, w.position);
        if dead_end && let Some(t) = top {
            by_top.insert(t, out.len());
        }
        out.push(Attachment {
            wires: vec![(set, w.position)],
            dead_end,
            side,
            height,
        });
    }
    out
}

/// The structures standing along an alignment and the sections' spans
/// between them, found by their two structures (made once for a window's
/// places).
#[derive(Debug, Clone, Default)]
pub struct Spans {
    /// The structures in the run of the alignment: station, id.
    run: Vec<(f64, String)>,
    /// The spans between two of them, by their two ids (the smaller
    /// first): section index, span index.
    by_pair: HashMap<(String, String), Vec<(usize, usize)>>,
}

fn pair(a: &str, b: &str) -> (String, String) {
    if a <= b {
        (a.to_owned(), b.to_owned())
    } else {
        (b.to_owned(), a.to_owned())
    }
}

impl Spans {
    /// The structures along `view` (its run) and the spans of `line`'s
    /// sections between two of them.
    pub fn new(line: &Line, view: &AlignmentView) -> Self {
        let centre = route::positions(&view.alignment);
        let mut run: Vec<(f64, String)> = view
            .run()
            .filter_map(|id| {
                let s = line.structure(id)?;
                Some((route::project(&centre, s.position).0, id.clone()))
            })
            .collect();
        run.sort_by(|a, b| a.0.total_cmp(&b.0));
        let on: HashSet<&str> = run.iter().map(|r| r.1.as_str()).collect();
        let mut by_pair: HashMap<(String, String), Vec<(usize, usize)>> = HashMap::new();
        for (k, s) in line.sections.iter().enumerate() {
            for (j, w) in s.points.windows(2).enumerate() {
                let (a, b) = (w[0].structure.as_str(), w[1].structure.as_str());
                if a != b && on.contains(a) && on.contains(b) {
                    by_pair.entry(pair(a, b)).or_default().push((k, j));
                }
            }
        }
        Self { run, by_pair }
    }

    /// The structures standing just before and just after `station`
    /// along the alignment, but `but` (the structure moved).
    pub fn neighbours(&self, station: f64, but: Option<&str>) -> Option<(&str, &str)> {
        let k = self.run.partition_point(|r| r.0 <= station);
        let back = self.run[..k]
            .iter()
            .rev()
            .find(|r| Some(r.1.as_str()) != but)?;
        let ahead = self.run[k..].iter().find(|r| Some(r.1.as_str()) != but)?;
        Some((back.1.as_str(), ahead.1.as_str()))
    }
}

/// How one section is joined at a structure put into one of its spans.
#[derive(Debug, Clone, PartialEq)]
pub struct Joint {
    /// The section.
    pub section: String,
    /// The span it goes into (0 = the section's first, as it is).
    pub span: usize,
    /// How far from the span's first structure, in plan, m (the order of
    /// several in one span).
    pub at: f64,
    /// The structure put in.
    pub structure: String,
    /// The set the section (or its part behind) ends at there.
    pub back: u32,
    /// The set its part ahead starts at (the same unless two dead-end
    /// wire points take the two sides).
    pub ahead: u32,
    /// A dead-end: the section split in two there.
    pub dead_end: bool,
    /// The two wire points where they hang (back, ahead): a jumper's
    /// ends when they differ.
    pub ends: [[f64; 3]; 2],
}

/// Where a place falls: the strung span (its two structures, in station
/// order), how each section through it is joined, or why nothing is.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Fall {
    /// The span: the structures before and after the place.
    pub span: Option<(String, String)>,
    /// In it (within [`NEAR_ALIGNMENT`] of it), not beside it.
    pub inside: bool,
    /// The sections joined.
    pub joints: Vec<Joint>,
    /// Nothing joined: why (also beside a span, more than
    /// [`NEAR_ALIGNMENT`] off it).
    pub why: Option<String>,
}

/// Where structure `newcomer` (resolved, standing where it goes, at
/// `station` along the alignment of `spans`) falls, and how the sections
/// of the strung span there are joined at it. `but`: the structure moved
/// (not a span's end). `line`: the line resolved.
pub fn fall(
    line: &Line,
    spans: &Spans,
    station: f64,
    newcomer: &Structure,
    but: Option<&str>,
) -> Fall {
    let Some((a, b)) = spans.neighbours(station, but) else {
        return Fall::default();
    };
    let Some(list) = spans.by_pair.get(&pair(a, b)) else {
        return Fall::default();
    };
    let (Some(sa), Some(sb)) = (line.structure(a), line.structure(b)) else {
        return Fall::default();
    };
    // Within the span: between its ends, near the line joining them.
    let p = newcomer.position;
    let (dx, dy) = (
        sb.position[0] - sa.position[0],
        sb.position[1] - sa.position[1],
    );
    let len = dx.hypot(dy);
    if len <= 0.0 {
        return Fall::default();
    }
    let t = ((p[0] - sa.position[0]) * dx + (p[1] - sa.position[1]) * dy) / (len * len);
    let off = ((p[0] - sa.position[0]) * dy - (p[1] - sa.position[1]) * dx).abs() / len;
    let span = Some((a.to_owned(), b.to_owned()));
    if t <= AT_END || t >= 1.0 - AT_END {
        return Fall::default();
    }
    if off > NEAR_ALIGNMENT {
        return Fall {
            span,
            inside: false,
            joints: Vec::new(),
            why: Some(format!(
                "{off:.1} m beside the span {a}–{b} (more than {NEAR_ALIGNMENT} m): not in it"
            )),
        };
    }
    let refused = |why: String| Fall {
        span: span.clone(),
        inside: true,
        joints: Vec::new(),
        why: Some(why),
    };
    let atts = attachments(newcomer);
    let id = newcomer.id.as_str();
    if atts.is_empty() {
        return refused(format!("{id} has no wire point with a set"));
    }
    // Each section's first point in the span: its structure's wire point
    // there, its side and height.
    struct Through<'l> {
        section: &'l Section,
        span: usize,
        first: &'l SectionPoint,
        second: &'l SectionPoint,
        side: Side,
        height: f64,
        wire: [f64; 3],
    }
    let mut through: Vec<Through> = Vec::with_capacity(list.len());
    for &(k, j) in list {
        let s = &line.sections[k];
        let (first, second) = (&s.points[j], &s.points[j + 1]);
        let Some(st) = line.structure(&first.structure) else {
            continue;
        };
        let Some(w) = st.wire_at_set(first.set) else {
            return refused(format!(
                "{}: no wire point with set {} on {}",
                s.id, first.set, first.structure
            ));
        };
        let (side, height) = side_height(st, w.position);
        through.push(Through {
            section: s,
            span: j,
            first,
            second,
            side,
            height,
            wire: w.position,
        });
    }
    // Each section's own refusals: what would lose its span.
    for t in &through {
        let s = t.section;
        let on: Vec<&str> = s
            .span_points
            .iter()
            .filter(|p| p.span == t.span)
            .map(|p| p.label.as_str())
            .collect();
        if !on.is_empty() {
            return refused(format!(
                "section {} has span points on the span {a}–{b} ({}): move or delete them first",
                s.id,
                on.join(", ")
            ));
        }
        if let Stringing::Sag { span: Some(k), .. } = &s.stringing
            && *k == t.span
        {
            return refused(format!(
                "section {} is sagged in the span {a}–{b}: give it its sag in another span, or a \
                 tension, first",
                s.id
            ));
        }
    }
    // Matched as Replace structure proposes: the same set, else the same
    // side in the same height order.
    let mut taken = vec![false; atts.len()];
    let mut chosen: Vec<Option<usize>> = vec![None; through.len()];
    for (i, t) in through.iter().enumerate() {
        let found = [t.first.set, t.second.set].into_iter().find_map(|set| {
            atts.iter()
                .enumerate()
                .find(|(k, x)| !taken[*k] && x.wires.iter().any(|w| w.0 == set))
                .map(|(k, _)| k)
        });
        if let Some(k) = found {
            taken[k] = true;
            chosen[i] = Some(k);
        }
    }
    for side in [Side::Left, Side::Middle, Side::Right] {
        let mut open: Vec<usize> = (0..through.len())
            .filter(|&i| chosen[i].is_none() && through[i].side == side)
            .collect();
        open.sort_by(|x, y| through[*y].height.total_cmp(&through[*x].height));
        let mut free: Vec<usize> = (0..atts.len())
            .filter(|&k| !taken[k] && atts[k].side == side)
            .collect();
        free.sort_by(|x, y| atts[*y].height.total_cmp(&atts[*x].height));
        for (i, k) in open.into_iter().zip(free) {
            taken[k] = true;
            chosen[i] = Some(k);
        }
    }
    if let Some(i) = chosen.iter().position(Option::is_none) {
        let t = &through[i];
        return refused(format!(
            "{id} has no wire point for section {} (set {} of {}, {}, {:.1} m up)",
            t.section.id,
            t.first.set,
            t.first.structure,
            t.side.name(),
            t.height
        ));
    }
    let start = |t: &Through| {
        line.structure(&t.first.structure)
            .map_or(sa.position, |s| s.position)
    };
    let joints = through
        .iter()
        .zip(&chosen)
        .map(|(t, k)| {
            let att = &atts[k.expect("checked")];
            let near = |w: &(u32, [f64; 3])| (w.1[0] - t.wire[0]).hypot(w.1[1] - t.wire[1]);
            let mut wires = att.wires.clone();
            wires.sort_by(|x, y| near(x).total_cmp(&near(y)));
            let (back, ahead) = (wires[0], *wires.last().expect("one at least"));
            let s0 = start(t);
            Joint {
                section: t.section.id.clone(),
                span: t.span,
                at: (p[0] - s0[0]).hypot(p[1] - s0[1]),
                structure: id.to_owned(),
                back: back.0,
                ahead: ahead.0,
                dead_end: att.dead_end,
                ends: [back.1, ahead.1],
            }
        })
        .collect();
    Fall {
        span,
        inside: true,
        joints,
        why: None,
    }
}

/// `factors` (of spans of the section as it is) for the spans of a part
/// whose span `j` comes from span `from[j]`: each keeps its span's
/// factor, the two halves of a span split both.
fn factors_of(factors: &[SpanWind], from: &[usize]) -> Vec<SpanWind> {
    from.iter()
        .enumerate()
        .filter_map(|(j, k)| {
            factors.iter().find(|w| w.span == *k).map(|w| SpanWind {
                span: j,
                factor: w.factor,
            })
        })
        .collect()
}

/// A part of a section being joined: its points and, for each of its
/// spans, the span of the section as it was.
#[derive(Debug, Default)]
struct Part {
    points: Vec<SectionPoint>,
    from: Vec<usize>,
}

/// Section `s` with the structures of `joints` (its own, any order) put
/// into its spans: clamped in at a suspension set; split at a dead-end
/// into parts, the first keeping its id, the next ones `ids()` (called
/// once per part). Each part keeps its cable, rule, weather and every
/// other setting; its span points, spreads and local wind and ice on the
/// spans they were (the two halves of a span split both keep its local
/// wind and ice); a sag in a span outside a part is taken in that part's
/// ruling span. `unclipped`: the rule a clipped section goes back to the
/// blocks with (its spans change). Refused when a span holding points is
/// split or the sagged span is.
pub fn joined(
    s: &Section,
    joints: &[&Joint],
    ids: &mut dyn FnMut() -> String,
    unclipped: &dyn Fn() -> Stringing,
) -> Result<Vec<Section>, String> {
    let mut by_span: BTreeMap<usize, Vec<&Joint>> = BTreeMap::new();
    for j in joints {
        by_span.entry(j.span).or_default().push(j);
    }
    for list in by_span.values_mut() {
        list.sort_by(|a, b| a.at.total_cmp(&b.at));
    }
    for k in by_span.keys() {
        if let Some(p) = s.span_points.iter().find(|p| p.span == *k) {
            return Err(format!(
                "section {}: span point {} is on span {} the structure goes into",
                s.id,
                p.label,
                k + 1
            ));
        }
        if matches!(s.stringing, Stringing::Sag { span: Some(m), .. } if m == *k) {
            return Err(format!(
                "section {}: sagged in span {}, the one the structure goes into",
                s.id,
                k + 1
            ));
        }
    }
    let mut parts = vec![Part::default()];
    for (k, p) in s.points.iter().enumerate() {
        let part = parts.last_mut().expect("one at least");
        if k > 0 {
            part.from.push(k - 1);
        }
        part.points.push(p.clone());
        for j in by_span.get(&k).into_iter().flatten() {
            let part = parts.last_mut().expect("one at least");
            part.points
                .push(SectionPoint::new(j.structure.clone(), j.back));
            part.from.push(k);
            if j.dead_end {
                parts.push(Part {
                    points: vec![SectionPoint::new(j.structure.clone(), j.ahead)],
                    from: Vec::new(),
                });
            }
        }
    }
    let clipped = s.stringing.clipped() && !by_span.is_empty();
    let rule = if clipped {
        unclipped()
    } else {
        s.stringing.clone()
    };
    let mut out = Vec::with_capacity(parts.len());
    for (n, part) in parts.into_iter().enumerate() {
        let mut x = s.clone();
        if n > 0 {
            x.id = ids();
        }
        // Span points of the spans kept whole, at their new index.
        x.span_points = s
            .span_points
            .iter()
            .filter_map(|p| {
                let j = part.from.iter().position(|k| *k == p.span)?;
                let mut p = p.clone();
                p.span = j;
                Some(p)
            })
            .collect();
        let labels: BTreeSet<&str> = x.span_points.iter().map(|p| p.label.as_str()).collect();
        x.spreads = s
            .spreads
            .iter()
            .filter(|o| labels.contains(o.from.as_str()) && labels.contains(o.to.as_str()))
            .cloned()
            .collect();
        x.wind_factors = factors_of(&s.wind_factors, &part.from);
        x.ice_factors = factors_of(&s.ice_factors, &part.from);
        x.stringing = match &rule {
            Stringing::Sag {
                sag,
                temperature,
                span,
                condition,
            } => Stringing::Sag {
                sag: *sag,
                temperature: *temperature,
                condition: *condition,
                span: span.and_then(|k| part.from.iter().position(|m| *m == k)),
            },
            r => r.clone(),
        };
        x.case_spans = Vec::new();
        x.points = part.points;
        out.push(x);
    }
    Ok(out)
}

/// What the joins of one window's places make: the commands (after the
/// structures' own) and, per section changed, its parts in words.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Joins {
    /// The commands: the new parts, the references to their span points
    /// moved, the jumpers at two-sided dead-ends, the sections changed.
    pub commands: Vec<Command>,
    /// Per section joined: its id and what it becomes, in words.
    pub sections: Vec<(String, String)>,
    /// What else changes, in words (a clipped section back in the
    /// blocks, a sag taken in a ruling span).
    pub notes: Vec<String>,
}

/// The structures (`first`…`last`) of a part, in words.
fn ends_text(s: &Section) -> String {
    match (s.points.first(), s.points.last()) {
        (Some(a), Some(b)) => format!("{} … {}", a.structure, b.structure),
        _ => String::new(),
    }
}

fn put<T: serde::Serialize>(kind: Kind, id: &str, value: &T) -> Result<Command, String> {
    Ok(Command::Put {
        kind,
        id: id.to_owned(),
        value: serde_json::to_value(value).map_err(|e| e.to_string())?,
        ord: None,
    })
}

/// The commands joining the sections of `stored` at the structures of
/// `joints` (every place's): sections changed in their place, new parts
/// after the line's last ids, jumpers between the two sides of a
/// dead-end on two wire points (a sag of 15 % of their distance, 0.3–3 m,
/// as Add jumper makes one), the jumpers and spacers on span points moved
/// into a new part following it. `unclipped(id)`: the rule a clipped
/// section goes back to the blocks with.
pub fn commands(
    stored: &Line,
    joints: &[&Joint],
    unclipped: &dyn Fn(&str) -> Stringing,
) -> Result<Joins, String> {
    let mut by_section: BTreeMap<&str, Vec<&Joint>> = BTreeMap::new();
    for j in joints {
        by_section.entry(j.section.as_str()).or_default().push(j);
    }
    let mut out = Joins::default();
    if by_section.is_empty() {
        return Ok(out);
    }
    let mut taken: HashSet<String> = stored.sections.iter().map(|s| s.id.clone()).collect();
    let mut like = stored
        .sections
        .last()
        .map_or("S0".to_owned(), |s| s.id.clone());
    let mut jumpers_taken: HashSet<String> = stored.jumpers.iter().map(|j| j.id.clone()).collect();
    let mut jumper_like = stored
        .jumpers
        .last()
        .map_or("J0".to_owned(), |j| j.id.clone());
    // Span points moved into a new part: (section, label) → its new id.
    let mut moved: HashMap<(String, String), String> = HashMap::new();
    let mut changed: Vec<Command> = Vec::new();
    let mut jumpers: Vec<Command> = Vec::new();
    // In the line's order.
    for s in &stored.sections {
        let Some(list) = by_section.get(s.id.as_str()) else {
            continue;
        };
        let mut ids = || {
            let mut id = crate::editors::next_id(std::iter::empty(), &like);
            while taken.contains(&id) {
                id = crate::editors::next_id(std::iter::empty(), &id);
            }
            taken.insert(id.clone());
            like.clone_from(&id);
            id
        };
        let parts = joined(s, list, &mut ids, &|| unclipped(&s.id))?;
        if s.stringing.clipped() {
            out.notes.push(format!(
                "{} was clipped in: back in the blocks at {} (clip it in again)",
                s.id,
                crate::editors::describe(&parts[0].stringing)
            ));
        }
        if parts.len() > 1
            && let Stringing::Sag { span: Some(_), .. } = &s.stringing
            && parts
                .iter()
                .any(|p| matches!(p.stringing, Stringing::Sag { span: None, .. }))
        {
            out.notes.push(format!(
                "{}: its sag is given in one span; the other parts take it in their ruling span",
                s.id
            ));
        }
        for p in parts.iter().skip(1) {
            for q in &p.span_points {
                moved.insert((s.id.clone(), q.label.clone()), p.id.clone());
            }
        }
        let words = if parts.len() == 1 {
            let n = list.len();
            format!(
                "{} structure{} clamped in, {} spans now ({}: {})",
                n,
                if n == 1 { "" } else { "s" },
                parts[0].points.len() - 1,
                if s.stringing.clipped() {
                    "its ends kept, its rule now"
                } else {
                    "its ends and its rule kept"
                },
                crate::editors::describe(&parts[0].stringing)
            )
        } else {
            format!(
                "split in {}: {} (each with {}'s cable, rule, weather and settings)",
                parts.len(),
                parts
                    .iter()
                    .map(|p| format!("{} ({})", p.id, ends_text(p)))
                    .collect::<Vec<_>>()
                    .join(", "),
                s.id
            )
        };
        out.sections.push((s.id.clone(), words));
        for j in list.iter().filter(|j| j.dead_end && j.back != j.ahead) {
            let mut id = crate::editors::next_id(std::iter::empty(), &jumper_like);
            while jumpers_taken.contains(&id) {
                id = crate::editors::next_id(std::iter::empty(), &id);
            }
            jumpers_taken.insert(id.clone());
            jumper_like.clone_from(&id);
            let [a, b] = j.ends;
            let chord = (0..3).map(|k| (a[k] - b[k]).powi(2)).sum::<f64>().sqrt();
            let jumper: ohl_line::Jumper = serde_json::from_value(serde_json::json!({
                "id": id,
                "cable": s.cable,
                "from": SectionPoint::new(j.structure.clone(), j.back),
                "to": SectionPoint::new(j.structure.clone(), j.ahead),
                "sag": ((0.15 * chord).clamp(0.3, 3.0) * 100.0).round() / 100.0,
                "temperature": ohl_line::DEFAULT_STRINGING_TEMPERATURE,
            }))
            .map_err(|e| e.to_string())?;
            out.notes.push(format!(
                "jumper {id} added on {} between sets {} and {} ({}'s two sides)",
                j.structure, j.back, j.ahead, s.id
            ));
            jumpers.push(put(Kind::Jumper, &id, &jumper)?);
        }
        // The new parts first, then what refers to their points, then the
        // section kept (its points no longer there).
        for p in parts.iter().skip(1) {
            out.commands.push(put(Kind::Section, &p.id, p)?);
        }
        changed.push(put(Kind::Section, &s.id, &parts[0])?);
    }
    // Jumpers tapped and spacers on span points now in a new part.
    let follow = |r: &mut SpanPointRef| -> bool {
        match moved.get(&(r.section.clone(), r.point.clone())) {
            Some(id) => {
                r.section.clone_from(id);
                true
            }
            None => false,
        }
    };
    if !moved.is_empty() {
        for j in &stored.jumpers {
            let mut j = j.clone();
            let mut any = false;
            for e in [&mut j.from, &mut j.to] {
                if let ohl_line::JumperEnd::Tap {
                    tap: ohl_line::Tap::Span(r),
                } = e
                {
                    any |= follow(r);
                }
            }
            if any {
                out.commands.push(put(Kind::Jumper, &j.id, &j)?);
            }
        }
        for sp in &stored.spacers {
            let mut sp = sp.clone();
            let a = follow(&mut sp.a);
            let b = follow(&mut sp.b);
            if a || b {
                out.commands.push(put(Kind::Spacer, &sp.id, &sp)?);
            }
        }
    }
    out.commands.extend(jumpers);
    out.commands.extend(changed);
    Ok(out)
}

#[cfg(test)]
#[path = "span_join_tests.rs"]
mod tests;
