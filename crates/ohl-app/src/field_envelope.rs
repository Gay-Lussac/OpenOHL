// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The fields' envelope over the parameter sets (roadmap O17, C3's
//! question 18, decided 2026-12-10), without a change of the field
//! engine: on a line whose routes carry parameters of their own, the
//! field computed once more per set the line's sections take beside the
//! line's own (the line preferring that set, [`ohl_line::Line::preferring`]:
//! its wires for every section whose routes carry it and its electrical
//! settings for every span), and per span, cut and volume the largest of
//! the field as before and under each set of the span's own routes kept
//! and named. A line of one set computes exactly as before (nothing here
//! runs).

use std::collections::{BTreeMap, BTreeSet};

use ohl_electrical::{electric, magnetic};
use ohl_line::Line;

/// The sets a field is computed again under, and the sets of each span's
/// own routes.
pub struct Variants {
    /// Per set computed again: its words and the line preferring it.
    pub runs: Vec<(String, Line)>,
    /// Per span (its structures, in either order), the runs (indices into
    /// `runs`) of its sections' own routes' sets.
    spans: BTreeMap<(String, String), BTreeSet<usize>>,
    /// The sets' electrical settings differ.
    electrical_differ: bool,
    /// Sections solved together with a section of another route's set
    /// (their wires taken under their own routes' sets only).
    together: Vec<String>,
}

/// The sets the field of `line` is computed again under; none: one set for
/// every section (the field as before, alone).
pub fn variants(line: &Line) -> Option<Variants> {
    if !line.has_route_parameters() {
        return None;
    }
    let sets = line.parameter_sets();
    if sets.is_trivial() {
        return None;
    }
    let mut run_of: BTreeMap<usize, usize> = BTreeMap::new();
    let mut runs = Vec::new();
    for i in 1..sets.sets.len() {
        if sets.own.iter().any(|o| o.contains(&i)) {
            run_of.insert(i, runs.len());
            runs.push((sets.words(i), line.preferring(&sets, i)));
        }
    }
    if runs.is_empty() {
        return None;
    }
    let mut spans: BTreeMap<(String, String), BTreeSet<usize>> = BTreeMap::new();
    for (k, s) in line.sections.iter().enumerate() {
        let of: BTreeSet<usize> = sets.own[k]
            .iter()
            .filter_map(|i| run_of.get(i).copied())
            .collect();
        for w in s.points.windows(2) {
            let (a, b) = (&w[0].structure, &w[1].structure);
            if a == b {
                continue;
            }
            let key = if a < b {
                (a.clone(), b.clone())
            } else {
                (b.clone(), a.clone())
            };
            spans.entry(key).or_default().extend(of.iter().copied());
        }
    }
    let first = &sets.sets[0].0.electrical;
    let electrical_differ = sets.sets.iter().any(|(p, _)| p.electrical != *first);
    let together = (0..line.sections.len())
        .filter(|&k| sets.of_section[k].len() > sets.own[k].len())
        .map(|k| line.sections[k].id.clone())
        .collect();
    Some(Variants {
        runs,
        spans,
        electrical_differ,
        together,
    })
}

impl Variants {
    /// Whether run `r` is one of the sets of span `from`–`to`'s own routes
    /// (an output on no span of the line: every run).
    fn of_span(&self, from: &str, to: &str, r: usize) -> bool {
        let key = if from < to {
            (from.to_owned(), to.to_owned())
        } else {
            (to.to_owned(), from.to_owned())
        };
        self.spans.get(&key).is_none_or(|s| s.contains(&r))
    }

    /// The notes of the envelope: how many outputs were taken under
    /// another set (the first named), and NOT ON THE SAFE SIDE what it
    /// still leaves out, with why it can be unsafe and what makes it safe.
    pub fn notes(&self, what: &str, taken: &[String]) -> Vec<String> {
        let mut out = vec![format!(
            "Parameters per route: {what} computed as before (the line's settings) and again \
             under each of {} other set(s) of its routes (each the line preferring that set: its \
             wires where its routes carry it, its electrical settings for every span: {}); per \
             span, cut and volume the largest of the field as before and under each set of the \
             span's own routes kept (the safe side; C3's question 18). {}",
            self.runs.len(),
            self.runs
                .iter()
                .map(|r| r.0.as_str())
                .collect::<Vec<_>>()
                .join("; "),
            if taken.is_empty() {
                "None larger than as before.".to_owned()
            } else {
                let mut first: Vec<&str> = taken.iter().take(10).map(String::as_str).collect();
                if taken.len() > 10 {
                    first.push("…");
                }
                format!(
                    "{} output(s) taken under another set: {}.",
                    taken.len(),
                    first.join("; ")
                )
            }
        )];
        if self.electrical_differ {
            out.push(
                "NOT ON THE SAFE SIDE: each computation takes one set's electrical settings for \
                 every span — what is left out: the field where wires of routes of different \
                 electrical settings both reach a span (routes running near each other, shared \
                 towers) with each route's wires under its own settings at once; why it can be \
                 unsafe: the field there adds up from both, each of which may be larger under its \
                 own route's settings; what makes it safe: the same electrical settings on the \
                 routes running near each other (Project › Criteria › Parameters per route)."
                    .to_owned(),
            );
        }
        if !self.together.is_empty() {
            let mut first: Vec<&str> = self.together.iter().take(10).map(String::as_str).collect();
            if self.together.len() > 10 {
                first.push("…");
            }
            out.push(format!(
                "NOT ON THE SAFE SIDE: section(s) {} are solved together with a section of \
                 another route's parameters (a shared assembly, a spacer, a jumper) and their \
                 wires are taken here under their own routes' set(s) only — what is left out: \
                 their wires under the other set; why it can be unsafe: they may sag lower or lie \
                 otherwise under it; what makes it safe: the same parameters on those routes (Project \
                 › Criteria › Parameters per route), or the wire clearances, which check such \
                 sections under each set.",
                first.join(", ")
            ));
        }
        out
    }
}

/// The note for a set the field could not be computed under (`error`: the
/// step that failed and why): the envelope leaves that set out.
pub fn left_out(name: &str, error: &str) -> String {
    format!(
        "NOT ON THE SAFE SIDE: the field under {name} not computed ({error}) — what is left \
         out: every output under that set; why it can be unsafe: the field may be larger under \
         its wires and electrical settings than the values shown; what makes it safe: removing \
         the cause given and computing again (the outputs above are the largest of the others)."
    )
}

/// A field whose outputs can be enveloped: per output its span and size
/// (the larger kept).
pub trait Enveloped: Sized {
    /// Keeps, of each output of `self` and of `other` (computed under run
    /// `r` of `v`, named `name`), the larger where `r` is a set of the
    /// output's span; the outputs taken from `other`, in words.
    fn take_larger(&mut self, other: Self, v: &Variants, r: usize, name: &str) -> Vec<String>;
}

/// The size of a volume's surfaces: the shares of its box at or above
/// each level (larger: a larger field).
fn volume_size(v: &magnetic::FieldVolume) -> f64 {
    v.values.above.iter().sum()
}

/// The largest value of a cut.
fn cut_size(c: &magnetic::FieldCut) -> f64 {
    c.values
        .values
        .iter()
        .copied()
        .fold(f64::NEG_INFINITY, f64::max)
}

/// Each of `mine` replaced by the same output of `theirs` (by place) where
/// it is larger and run `r` is of its span.
#[allow(clippy::too_many_arguments)]
fn larger<T>(
    mine: &mut [T],
    theirs: Vec<T>,
    v: &Variants,
    r: usize,
    name: &str,
    span: impl Fn(&T) -> (&str, &str),
    size: impl Fn(&T) -> f64,
    words: impl Fn(&T) -> String,
    out: &mut Vec<String>,
) {
    for (m, t) in mine.iter_mut().zip(theirs) {
        let (a, b) = span(m);
        if span(&t) != (a, b) || !v.of_span(a, b, r) {
            continue;
        }
        if size(&t) > size(m) {
            out.push(format!("{} ({name})", words(&t)));
            *m = t;
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn cuts_and_volumes(
    cuts: &mut [magnetic::FieldCut],
    volumes: &mut [magnetic::FieldVolume],
    other_cuts: Vec<magnetic::FieldCut>,
    other_volumes: Vec<magnetic::FieldVolume>,
    v: &Variants,
    r: usize,
    name: &str,
    out: &mut Vec<String>,
) {
    larger(
        cuts,
        other_cuts,
        v,
        r,
        name,
        |c| (c.from.as_str(), c.to.as_str()),
        cut_size,
        |c| format!("the cut at {:.1} m on {}", c.station, c.alignment),
        out,
    );
    larger(
        volumes,
        other_volumes,
        v,
        r,
        name,
        |x| (x.from.as_str(), x.to.as_str()),
        volume_size,
        |x| format!("the volume over {}–{}", x.from, x.to),
        out,
    );
}

impl Enveloped for magnetic::MagneticField {
    fn take_larger(&mut self, other: Self, v: &Variants, r: usize, name: &str) -> Vec<String> {
        let mut out = Vec::new();
        larger(
            &mut self.profiles,
            other.profiles,
            v,
            r,
            name,
            |p| (p.from.as_str(), p.to.as_str()),
            |p| p.max_ut,
            |p| format!("the profile {}–{} at {:.1} m", p.from, p.to, p.at),
            &mut out,
        );
        larger(
            &mut self.grids,
            other.grids,
            v,
            r,
            name,
            |g| (g.from.as_str(), g.to.as_str()),
            |g| {
                g.points
                    .iter()
                    .map(|p| p.b_ut)
                    .fold(f64::NEG_INFINITY, f64::max)
            },
            |g| format!("the grid over {}–{}", g.from, g.to),
            &mut out,
        );
        larger(
            &mut self.points,
            other.points,
            v,
            r,
            name,
            |_| ("", ""),
            |p| p.b_ut,
            |p| format!("the point {}", p.name),
            &mut out,
        );
        cuts_and_volumes(
            &mut self.cuts,
            &mut self.volumes,
            other.cuts,
            other.volumes,
            v,
            r,
            name,
            &mut out,
        );
        out
    }
}

impl Enveloped for electric::ElectricField {
    fn take_larger(&mut self, other: Self, v: &Variants, r: usize, name: &str) -> Vec<String> {
        let mut out = Vec::new();
        larger(
            &mut self.profiles,
            other.profiles,
            v,
            r,
            name,
            |p| (p.from.as_str(), p.to.as_str()),
            |p| p.max_kv_m,
            |p| format!("the profile {}–{} at {:.1} m", p.from, p.to, p.at),
            &mut out,
        );
        larger(
            &mut self.points,
            other.points,
            v,
            r,
            name,
            |_| ("", ""),
            |p| p.e_kv_m,
            |p| format!("the point {}", p.name),
            &mut out,
        );
        cuts_and_volumes(
            &mut self.cuts,
            &mut self.volumes,
            other.cuts,
            other.volumes,
            v,
            r,
            name,
            &mut out,
        );
        out
    }
}
