// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The wire ends at a placed structure (line-values file version 13,
//! 2026-12-22): one entry per wire and side, from the line — where it
//! goes, in which direction, how it is held, how many subconductors it
//! has, its pull in every case. `back` and `ahead` of a wire set cannot
//! say it alone: a line that branches has three directions and more, and
//! a branch may be drawn towards the structure.

use std::collections::BTreeMap;

use ohl_line::Line;
use ohl_loads::CaseLoads;
use ohl_structure_loads::{EndPull, SpanSide, StringArea, WireAttachment, WireEnd};

/// The wire ends at placed structure `structure` of `line`, their pulls in
/// the cases `loads` (unfactored, of the whole bundle; the part of
/// `ohl_loads::AttachmentLoad::pulls_by_set` of the wire's set and side).
/// In the order of the line's sections, a wire's back end first.
///
/// The direction is the wire's own, in plan, from its wire point here to
/// its wire point at the next structure (at rest): never the route's. Two
/// ends of one set on the same side (two sections beginning at one wire
/// point) share one pull in the line's results: their pulls are left out,
/// said in [`WireEnd::no_pulls`].
pub fn wire_ends(loads: &[CaseLoads], line: &Line, structure: &str) -> Vec<WireEnd> {
    let Some(placed) = line.structure(structure) else {
        return Vec::new();
    };
    let against = ohl_line::solve::sections_against_the_line(line);
    // Per wire point here: the ends on each side.
    let mut count: BTreeMap<(u32, SpanSide), usize> = BTreeMap::new();
    let mut out: Vec<WireEnd> = Vec::new();
    for sec in &line.sections {
        let last = sec.points.len().saturating_sub(1);
        for (k, p) in sec.points.iter().enumerate() {
            if p.structure != structure {
                continue;
            }
            let ends = [
                (SpanSide::Back, k.checked_sub(1)),
                (SpanSide::Ahead, (k < last).then_some(k + 1)),
            ];
            for (side, next) in ends {
                let Some(next) = next.and_then(|n| sec.points.get(n)) else {
                    continue;
                };
                *count.entry((p.set, side)).or_default() += 1;
                let here = wire_position(line, structure, p.set);
                let there = wire_position(line, &next.structure, next.set);
                let d = [0, 1, 2].map(|j| there[j] - here[j]);
                let span = d[0].hypot(d[1]);
                let d = ohl_line::links::to_structure_axes(placed.orientation_deg, d);
                let direction = if span > 0.0 {
                    [d[0] / span, d[1] / span]
                } else {
                    [0.0; 2]
                };
                // Square to the wire, towards the left of the way the
                // section is solved on: its points' order, turned round
                // when they run against the line.
                let along =
                    (side == SpanSide::Ahead) != against.get(&sec.id).copied().unwrap_or(false);
                let s = if along { 1.0 } else { -1.0 };
                let from = [0, 1, 2].map(|j| here[j] - placed.position[j]);
                out.push(WireEnd {
                    section: sec.id.clone(),
                    set: p.set,
                    points: Vec::new(),
                    at: ohl_line::links::to_structure_axes(placed.orientation_deg, from),
                    side,
                    to: next.structure.clone(),
                    direction,
                    wind_from_right: [-s * direction[1], s * direction[0]],
                    span,
                    section_length: section_length(line, sec),
                    attachment: if k == 0 || k == last {
                        WireAttachment::DeadEnded
                    } else {
                        WireAttachment::Suspended
                    },
                    earth: false,
                    system: sec.system.clone(),
                    circuit: sec.circuit_name.clone(),
                    phase: sec.phase_label.clone(),
                    wire_type: sec.cable.clone(),
                    subconductors: sec.bundle.max(1),
                    pulls: Vec::new(),
                    no_pulls: None,
                });
            }
        }
    }
    mark_earth_wires(line, &mut out);
    mark_ending(line, structure, &mut out);
    for e in &mut out {
        // The structure points holding the wire: those the line's loads of
        // its set act at.
        for l in at_structure(loads, structure) {
            if l.sets.contains(&e.set) && !e.points.contains(&l.point) {
                e.points.push(l.point.clone());
            }
        }
        if count[&(e.set, e.side)] > 1 {
            e.no_pulls = Some(format!(
                "several wires leave set {} on the {} side: the line gives their pulls together",
                e.set,
                e.side.as_str()
            ));
            continue;
        }
        for case in loads {
            // Its section did not solve: no pull, not a zero one.
            if case
                .missing_at(structure)
                .any(|m| m.kind.as_str() == "section" && m.id == e.section)
            {
                continue;
            }
            let mut pull = [0.0; 2];
            for l in at_structure(std::slice::from_ref(case), structure) {
                for p in l.pulls_by_set.iter().filter(|p| p.set == e.set) {
                    let part = match e.side {
                        SpanSide::Back => p.back,
                        SpanSide::Ahead => p.ahead,
                    };
                    pull[0] += part[0];
                    pull[1] += part[1];
                }
            }
            e.pulls.push(EndPull {
                case: case.case.name.clone(),
                pull,
            });
        }
    }
    out
}

/// The loads of `loads` acting at points of `structure`.
fn at_structure<'a>(
    loads: &'a [CaseLoads],
    structure: &'a str,
) -> impl Iterator<Item = &'a ohl_loads::AttachmentLoad> {
    loads
        .iter()
        .flat_map(|c| &c.loads)
        .filter(move |l| l.structure == structure && !l.point.is_empty())
}

/// Where the wire of `set` is held at `structure` (line axes, m; the
/// structure's own place when it has no such wire point).
fn wire_position(line: &Line, structure: &str, set: u32) -> [f64; 3] {
    line.structure(structure).map_or([0.0; 3], |s| {
        s.wire_at_set(set).map_or(s.position, |w| w.position)
    })
}

/// The length of a section in plan, dead end to dead end, m.
fn section_length(line: &Line, sec: &ohl_line::Section) -> f64 {
    sec.points
        .windows(2)
        .map(|w| {
            let (a, b) = (
                wire_position(line, &w[0].structure, w[0].set),
                wire_position(line, &w[1].structure, w[1].set),
            );
            (b[0] - a[0]).hypot(b[1] - a[1])
        })
        .sum()
}

/// Marks the earth wires: wires whose whole conductor path (sections
/// joined by jumpers or by a wire point) has no electrical system.
fn mark_earth_wires(line: &Line, ends: &mut [WireEnd]) {
    let system: BTreeMap<&str, bool> = line
        .sections
        .iter()
        .map(|s| (s.id.as_str(), s.system.is_some()))
        .collect();
    for path in ohl_line::electrical::conductor_paths(line) {
        let earthed = !path
            .iter()
            .any(|id| system.get(id.as_str()).copied().unwrap_or(false));
        for e in ends.iter_mut().filter(|e| path.contains(&e.section)) {
            e.earth = earthed;
        }
    }
}

/// Marks the dead ends no other wire end answers here: none at the same
/// wire point, none at a wire point of the structure a jumper joins to
/// it. Their pull stays on the structure for good.
fn mark_ending(line: &Line, structure: &str, ends: &mut [WireEnd]) {
    let mut joined: Vec<(u32, u32)> = Vec::new();
    for j in &line.jumpers {
        if let (ohl_line::JumperEnd::Wire(a), ohl_line::JumperEnd::Wire(b)) = (&j.from, &j.to)
            && a.structure == structure
            && b.structure == structure
        {
            joined.extend([(a.set, b.set), (b.set, a.set)]);
        }
    }
    let all: Vec<(String, u32)> = ends.iter().map(|e| (e.section.clone(), e.set)).collect();
    for e in ends
        .iter_mut()
        .filter(|e| e.attachment == WireAttachment::DeadEnded)
    {
        let answered = all.iter().any(|(section, set)| {
            section != &e.section && (*set == e.set || joined.contains(&(e.set, *set)))
        });
        if !answered {
            e.attachment = WireAttachment::Ending;
        }
    }
}

/// The area the wind blows on of the strings and posts of placed
/// structure `structure`, per structure point they hang on
/// ([`ohl_line::assembly::InsulatorString::wind_area`], a string hung on
/// another one's wire point under that one's top).
pub fn string_areas(line: &Line, structure: &str) -> Vec<StringArea> {
    let Some(placed) = line.structure(structure) else {
        return Vec::new();
    };
    let mut areas: BTreeMap<String, f64> = BTreeMap::new();
    for s in placed.strings.iter().filter(|s| s.wind_area > 0.0) {
        let mut top = s.top.as_str();
        // A string on a string: up to the structure (each step another
        // string, so never more than there are).
        for _ in 0..placed.strings.len() {
            match placed.strings.iter().find(|o| o.wire == top) {
                Some(o) if placed.point(top).is_none() => top = &o.top,
                _ => break,
            }
        }
        *areas.entry(top.to_owned()).or_default() += s.wind_area;
    }
    areas
        .into_iter()
        .map(|(point, area)| StringArea { point, area })
        .collect()
}
