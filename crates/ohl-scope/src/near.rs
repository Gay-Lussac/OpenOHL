// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The sections of a line whose wires can come near those of some of its
//! sections, before any of them is solved (by the bounds of their spans,
//! [`crate::bound`]): what a check of some routes reads of the others, or
//! says it left out (moved here from OHL-Design 2026-12-30).

use std::collections::{BTreeMap, BTreeSet, HashMap};

use ohl_clearance::{Rule, Target};
use ohl_line::electrical::Potential;
use ohl_line::index::LineIndex;
use ohl_line::{Jumper, JumperEnd, Line, Section, Tap};

use crate::bound::{Extent, extent_of};

/// A cell of the grid the other routes' sections are looked up in, m.
const CHORD_CELL: f64 = 500.0;

/// The sections that can come near those checked, by the bounds of their
/// spans before they are solved ([`crate::bound`]: a wire within its
/// margin of its chord, however it swings and sags).
pub struct Near {
    grid: crate::bound::SegmentGrid,
    /// The largest margin of a checked span.
    margin: f64,
    /// The highest a wire of any of them can be, m.
    pub top: f64,
    checked: BTreeMap<String, Vec<crate::SpanChord>>,
    others: Vec<(String, Vec<crate::SpanChord>)>,
}

impl Near {
    /// Those of `line`: the sections `checked`, and the `others` looked
    /// for.
    pub fn of(
        line: &Line,
        checked: &dyn Fn(&Section) -> bool,
        others: &dyn Fn(&Section) -> bool,
    ) -> Self {
        let by_id: HashMap<&str, &ohl_line::Structure> =
            line.structures.iter().map(|s| (s.id.as_str(), s)).collect();
        let chords = |s: &Section| crate::bound::chords_of(s, |id| by_id.get(id).copied());
        let mut out = Self {
            grid: crate::bound::SegmentGrid::new(CHORD_CELL),
            margin: 0.0,
            top: 0.0,
            checked: BTreeMap::new(),
            others: Vec::new(),
        };
        for s in line.sections.iter().filter(|s| checked(s)) {
            let cs = chords(s);
            for c in &cs {
                out.grid.add(c.a, c.b);
                out.margin = out.margin.max(c.margin);
                out.top = out.top.max(c.top);
            }
            out.checked.insert(s.id.clone(), cs);
        }
        for s in line.sections.iter().filter(|s| others(s)) {
            let cs = chords(s);
            out.top = cs.iter().map(|c| c.top).fold(out.top, f64::max);
            out.others.push((s.id.clone(), cs));
        }
        out
    }

    /// With the jumpers of `line` (by `index`) too, `jumper:ID` among the
    /// names found and the bounds: a jumper within its bound as a span's wire
    /// between the structures it hangs at, a tap being anywhere its span's
    /// wire can be.
    pub fn with_jumpers(
        mut self,
        line: &Line,
        index: &LineIndex,
        checked: &dyn Fn(&Jumper) -> bool,
        others: &dyn Fn(&Jumper) -> bool,
    ) -> Self {
        for j in &line.jumpers {
            let is_checked = checked(j);
            if !is_checked && !others(j) {
                continue;
            }
            let end = |e| end_extent(line, index, e, 0);
            let (Some(a), Some(b)) = (end(&j.from), end(&j.to)) else {
                continue;
            };
            let c = crate::SpanChord::new(0, &a, &b);
            let id = format!("jumper:{}", j.id);
            self.top = self.top.max(c.top);
            if is_checked {
                self.grid.add(c.a, c.b);
                self.margin = self.margin.max(c.margin);
                self.checked.insert(id, vec![c]);
            } else {
                self.others.push((id, vec![c]));
            }
        }
        self
    }

    /// The others with a wire that can come within `reach`, m, of one
    /// checked; and the bounds of those checked and found.
    pub fn within(
        mut self,
        reach: f64,
    ) -> (BTreeSet<String>, BTreeMap<String, Vec<crate::SpanChord>>) {
        let mut found = BTreeSet::new();
        for (id, cs) in self.others {
            // Any point of either wire lies within its margin of its chord.
            if cs.iter().any(|c| {
                self.grid
                    .nearest(c.a, c.b, reach + c.margin + self.margin)
                    .is_some()
            }) {
                found.insert(id.clone());
                self.checked.insert(id, cs);
            }
        }
        (found, self.checked)
    }
}

/// The first wire of `wires` outside its span's bound (`bounds`): the others
/// were picked by those bounds, so one farther away may have been left out.
pub fn outside_bound<'a>(
    wires: impl IntoIterator<Item = &'a ohl_clearance::Wire>,
    bounds: &BTreeMap<String, Vec<crate::SpanChord>>,
) -> Option<&'a ohl_clearance::Wire> {
    wires.into_iter().find(|w| {
        let span = |c: &&crate::SpanChord| c.span == w.span;
        (bounds.get(&w.section))
            .and_then(|of| of.iter().find(span))
            .is_some_and(|c| !c.holds(&w.points))
    })
}

/// How far from where a jumper's end can be; none: its structure or its
/// span's is not in the line.
fn end_extent(line: &Line, index: &LineIndex, end: &JumperEnd, depth: usize) -> Option<Extent> {
    let at = |structure: &str| index.structure(line, structure).map(extent_of);
    match end {
        JumperEnd::Wire(p) => at(&p.structure),
        JumperEnd::Tap {
            tap: Tap::Span(host),
        } => {
            let s = index.section(line, &host.section)?;
            let span = (s.span_points.iter().find(|p| p.label == host.point))?.span;
            let (a, b) = (s.points.get(span)?, s.points.get(span + 1)?);
            let (a, b) = (at(&a.structure)?, at(&b.structure)?);
            let c = crate::SpanChord::new(span, &a, &b);
            let [x, y] = c.mid();
            let low = a.position[2].min(b.position[2]);
            Some(Extent {
                position: [x, y, low],
                radius: c.margin,
                height: c.top - low,
            })
        }
        JumperEnd::Tap {
            tap: Tap::Jumper { jumper, .. },
        } => {
            // (Somewhere on that one: as far as either of its ends.)
            let host = index.jumper(line, jumper).filter(|_| depth < 16)?;
            let end = |e| end_extent(line, index, e, depth + 1);
            let (a, b) = (end(&host.from)?, end(&host.to)?);
            let c = crate::SpanChord::new(0, &a, &b);
            let [x, y] = c.mid();
            let low = a.position[2].min(b.position[2]);
            Some(Extent {
                position: [x, y, low],
                radius: c.margin,
                height: c.top - low,
            })
        }
    }
}

/// The wires of a line that a check of some of them reads: those the rules
/// between the wires of one line compare them with.
#[derive(Debug, Clone, Default)]
pub struct Beside {
    /// The other sections: with a wire that can come within the rules' reach
    /// of one checked, and those the jumpers checked and read hang from.
    pub sections: BTreeSet<String>,
    /// The other jumpers: near enough themselves, or at a section checked or
    /// near.
    pub jumpers: BTreeSet<String>,
    /// The rules' reach, m; none: no such rule applies, and the sections are
    /// those of the jumpers checked alone.
    pub reach: Option<f64>,
    /// The bounds of the wires checked and found near, by section and
    /// `jumper:ID`: to be held by the wires solved ([`outside_bound`]).
    pub bounds: BTreeMap<String, Vec<crate::SpanChord>>,
}

impl Beside {
    /// Those `rules` of the weather cases `cases` need beside the `sections`
    /// and `jumpers` of `line` checked, looked for among the sections
    /// `others`; `voltages`: the line's
    /// ([`ohl_clearance::voltages_of`]). A rule between two cases counts
    /// whatever the cases are.
    ///
    /// Expected cost: a pass over the line's spans and jumpers.
    #[allow(clippy::type_complexity)]
    pub fn of(
        line: &Line,
        (sections, jumpers): (&dyn Fn(&str) -> bool, &dyn Fn(&str) -> bool),
        others: &dyn Fn(&str) -> bool,
        rules: &[Rule],
        cases: &[&str],
        voltages: &[Option<Potential>],
    ) -> Self {
        let rules: Vec<&Rule> = between_wires(rules, cases).collect();
        let index = LineIndex::of(line);
        let ends = crate::part::jumper_ends(line, &index);
        let known = |id: &str| sections(id) || others(id);
        let mut out = Self::default();
        let mut near_jumpers = BTreeSet::new();
        if !rules.is_empty() {
            let at_known: BTreeSet<&str> = (line.jumpers.iter().zip(&ends))
                .filter(|(_, at)| at.iter().any(|&k| known(&line.sections[k].id)))
                .map(|(j, _)| j.id.as_str())
                .collect();
            let near = Near::of(line, &|s| sections(&s.id), &|s| {
                !sections(&s.id) && others(&s.id)
            })
            .with_jumpers(line, &index, &|j| jumpers(&j.id), &|j| {
                at_known.contains(j.id.as_str())
            });
            let reach = (rules.iter())
                .map(|r| r.reach_in_plan(voltages, voltages, near.top))
                .fold(0.0, f64::max);
            // (The wires' axes; a bundle's subconductors beside them.)
            let (found, bounds) = near.within(reach + 2.0 * crate::bound::BUNDLE_ALLOWANCE);
            for id in found {
                match id.strip_prefix("jumper:") {
                    Some(j) => near_jumpers.insert(j.to_owned()),
                    None => out.sections.insert(id),
                };
            }
            (out.reach, out.bounds) = (Some(reach), bounds);
        }
        // A jumper is solved only with every section at its ends.
        let mut along = BTreeSet::new();
        for (j, at) in line.jumpers.iter().zip(&ends) {
            let mut at = at.iter().map(|&k| line.sections[k].id.as_str());
            let read = !jumpers(&j.id)
                && !rules.is_empty()
                && (near_jumpers.contains(&j.id)
                    || at.clone().any(|s| sections(s) || out.sections.contains(s)));
            if read {
                out.jumpers.insert(j.id.clone());
            }
            if read || jumpers(&j.id) {
                along.extend(at.by_ref().filter(|s| !sections(s)).map(str::to_owned));
            }
        }
        out.sections.extend(along);
        out
    }
}

/// The rules of `rules` between the wires of one line that apply to one of
/// the weather cases `cases`, or across two.
pub fn between_wires<'a>(
    rules: &'a [Rule],
    cases: &'a [&'a str],
) -> impl Iterator<Item = &'a Rule> {
    (rules.iter())
        .filter(|r| matches!(r.target, Target::SameLine { .. }))
        .filter(|r| !r.case_pairs.is_empty() || cases.iter().any(|c| ohl_clearance::applies(r, c)))
}

/// [`outside_bound`] in words, with what makes it `safe`.
pub fn outside_words<'a>(
    wires: impl IntoIterator<Item = &'a ohl_clearance::Wire>,
    bounds: &BTreeMap<String, Vec<crate::SpanChord>>,
    safe: &str,
) -> Option<String> {
    outside_bound(wires, bounds).map(|w| {
        let wire = match w.section.strip_prefix("jumper:") {
            Some(j) => format!("of jumper {j}"),
            None => format!("of section {} span {}", w.section, w.span + 1),
        };
        format!(
            "NOT ON THE SAFE SIDE: the wire {wire} lies outside its assumed bound (a wire at most \
             {} times its ends' distance): by these bounds the other routes' sections were picked \
             as targets. A wire of another route farther away may have been left out, so a \
             distance can be smaller than shown. What makes it safe: {safe}",
            crate::bound::WIRE_LENGTH_FACTOR
        )
    })
}
