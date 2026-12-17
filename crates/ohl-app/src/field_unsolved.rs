// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! **A wire a field could not take is said in the result itself.**
//!
//! A run of the magnetic or the electric field takes every wire of the line
//! in its weather case, whatever routes are worked on: a case the display
//! solved for those routes only is solved whole first
//! ([`crate::model::Solved::solved_as_shown`]). What is left is a section
//! or a jumper that has no solution in the case. Its wires are missing from
//! the field, which may then be far too low near them: **NOT ON THE SAFE
//! SIDE**, first in the results, with the sections by name (the nearest to
//! the places computed first), why each has no solution, why the field can
//! be too low and what makes it safe (2026-12-17; before, a small grey
//! "not solved in this case, left out" among the notes).

use std::collections::{BTreeMap, HashSet};

use eframe::egui;
use ohl_core::geometry::{distance_to_segment, segments_cross};
use ohl_line::Line;
use ohl_line::jumper::JumperShape;
use ohl_line::solve::SectionShape;

/// What the note starts with: the results show it first.
pub(crate) const MARK: &str = "NOT ON THE SAFE SIDE: wires are missing from the field";

/// How many sections the note names; the rest counted.
const NAMED: usize = 10;

/// A place a field is computed at, in plan: a span's or a run of spans'
/// two ends (a point: both the same).
pub(crate) type Place = [[f64; 2]; 2];

/// What a run took, to say what it could not.
pub(crate) struct Taken<'a> {
    pub line: &'a Line,
    /// The sections solved.
    pub shapes: &'a [SectionShape],
    /// The jumpers solved; none: the run takes none (said elsewhere).
    pub jumpers: Option<&'a [JumperShape]>,
    /// The failures of the solves, `id: why` each.
    pub failed: &'a [String],
    /// The routes of each section, to name them.
    pub routes: &'a BTreeMap<String, Vec<String>>,
    /// Where the field was computed.
    pub places: &'a [Place],
    /// The weather case, in words.
    pub case: &'a str,
}

/// The places of a field's outputs: the spans `spans` (from, to) and the
/// points `points`.
pub(crate) fn places<'a>(
    line: &Line,
    spans: impl Iterator<Item = (&'a str, &'a str)>,
    points: impl Iterator<Item = [f64; 2]>,
) -> Vec<Place> {
    let at = |id: &str| line.structure(id).map(|s| [s.position[0], s.position[1]]);
    let mut seen = HashSet::new();
    let mut out: Vec<Place> = spans
        .filter(|s| seen.insert(*s))
        .filter_map(|(a, b)| Some([at(a)?, at(b)?]))
        .collect();
    out.extend(points.map(|p| [p, p]));
    out
}

/// The distance in plan between two pieces of straight line, m.
fn apart(a: &Place, b: &Place) -> f64 {
    if segments_cross(a[0], a[1], b[0], b[1]) {
        return 0.0;
    }
    [
        distance_to_segment(a[0], b[0], b[1]),
        distance_to_segment(a[1], b[0], b[1]),
        distance_to_segment(b[0], a[0], a[1]),
        distance_to_segment(b[1], a[0], a[1]),
    ]
    .into_iter()
    .fold(f64::INFINITY, f64::min)
}

/// The note of `taken`; none: every section and jumper has a solution.
pub(crate) fn note(taken: &Taken<'_>) -> Option<String> {
    let line = taken.line;
    let solved: HashSet<&str> = taken.shapes.iter().map(|s| s.section.as_str()).collect();
    // How far each is from the places computed, in plan between its
    // structures (the chords of its spans).
    let far = |chords: &[Place]| -> Option<f64> {
        let d = chords
            .iter()
            .flat_map(|c| taken.places.iter().map(move |p| apart(c, p)))
            .fold(f64::INFINITY, f64::min);
        d.is_finite().then_some(d)
    };
    let at = |id: &str| line.structure(id).map(|s| [s.position[0], s.position[1]]);
    let mut missing: Vec<(Option<f64>, &str, &'static str)> = line
        .sections
        .iter()
        .filter(|s| !solved.contains(s.id.as_str()))
        .map(|s| {
            let ends: Vec<[f64; 2]> = s.points.iter().filter_map(|p| at(&p.structure)).collect();
            let chords: Vec<Place> = ends.windows(2).map(|w| [w[0], w[1]]).collect();
            (far(&chords), s.id.as_str(), "section")
        })
        .collect();
    if let Some(jumpers) = taken.jumpers {
        let solved: HashSet<&str> = jumpers.iter().map(|j| j.jumper.as_str()).collect();
        missing.extend(
            line.jumpers
                .iter()
                .filter(|j| !solved.contains(j.id.as_str()))
                .map(|j| (None, j.id.as_str(), "jumper")),
        );
    }
    if missing.is_empty() {
        return None;
    }
    // The nearest first; no distance known (a jumper): after them.
    missing.sort_by(|a, b| {
        let d = |m: &Option<f64>| m.unwrap_or(f64::INFINITY);
        (a.2 != "section", d(&a.0))
            .partial_cmp(&(b.2 != "section", d(&b.0)))
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    let count = |of: &str| missing.iter().filter(|m| m.2 == of).count();
    let counted: Vec<String> = ["section", "jumper"]
        .into_iter()
        .filter(|of| count(of) > 0)
        .map(|of| crate::check_ui::count(count(of), of))
        .collect();
    let mut named: Vec<String> = missing
        .iter()
        .take(NAMED)
        .map(|(d, id, what)| {
            let mut words: Vec<String> = Vec::new();
            match taken.routes.get(*id).filter(|r| !r.is_empty()) {
                Some(r) if r.len() == 1 => words.push(format!("route {}", r[0])),
                Some(r) => words.push(format!("routes {}", r.join(", "))),
                None => {}
            }
            if let Some(d) = d {
                words.push(format!("{d:.0} m in plan from the places computed"));
            }
            let start = format!("{id}: ");
            words.extend(
                taken
                    .failed
                    .iter()
                    .find_map(|f| f.strip_prefix(&start))
                    .map(|why| format!("no solution: {}", why.trim_end_matches('.'))),
            );
            let what = if *what == "jumper" { "jumper " } else { "" };
            if words.is_empty() {
                format!("{what}{id}")
            } else {
                format!("{what}{id} ({})", words.join("; "))
            }
        })
        .collect();
    if missing.len() > NAMED {
        named.push(format!("{} more", missing.len() - NAMED));
    }
    Some(format!(
        "{MARK}: {} of the line not solved in \"{}\": {}. What is left out: these wires, wherever \
         they hang. Why it can be unsafe: near them the field is larger than the values here, \
         which can be far too low. What makes it safe: a solution for them — correct what is \
         said of each (its stringing, its wire, its attachment points) or take a weather case \
         they are solved in, then run again.",
        counted.join(" and "),
        taken.case,
        named.join(", "),
    ))
}

/// Whether `n` is such a note.
pub(crate) fn is(n: &str) -> bool {
    n.starts_with(MARK)
}

/// The notes of `notes` that are, drawn before anything else of a result.
pub(crate) fn first(ui: &mut egui::Ui, notes: &[String]) {
    for n in notes.iter().filter(|n| is(n)) {
        // (Wrapped to the window: the results scroll both ways.)
        ui.add(
            egui::Label::new(egui::RichText::new(n).color(ui.visuals().warn_fg_color))
                .wrap_mode(egui::TextWrapMode::Wrap),
        );
    }
}

/// What a saved run's summary adds.
pub(crate) fn summary(notes: &[String]) -> &'static str {
    if notes.iter().any(|n| is(n)) {
        "; NOT ON THE SAFE SIDE: wires not solved are missing from it (its notes)"
    } else {
        ""
    }
}
